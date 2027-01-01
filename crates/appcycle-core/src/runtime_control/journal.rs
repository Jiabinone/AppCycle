use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs::{self, File, Metadata};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{AtFlags, FlockOperation, Mode, OFlags, flock, open, openat, unlinkat};

use crate::fs_utils::bounded;

const LIMIT: u64 = 64 * 1024;

fn parse(raw: &str) -> Option<BTreeMap<u32, u64>> {
    let mut records = BTreeMap::new();
    for line in raw.lines() {
        let (pid, start) = line.split_once('\t')?;
        if !pid.bytes().chain(start.bytes()).all(|b| b.is_ascii_digit()) {
            return None;
        }
        let pid = pid.parse::<u32>().ok()?;
        let start = start.parse::<u64>().ok()?;
        if pid <= 1 || pid > i32::MAX as u32 || start == 0 {
            return None;
        }
        // 正常日志每个 PID 只有一行。重复的相同记录合并，冲突则整份保留。
        if records.insert(pid, start).is_some_and(|old| old != start) {
            return None;
        }
    }
    (!records.is_empty()).then_some(records)
}

fn private_file(meta: &Metadata, uid: u32) -> bool {
    meta.is_file()
        && meta.uid() == uid
        && meta.mode() & 0o077 == 0
        && meta.nlink() == 1
        && (1..=LIMIT).contains(&meta.len())
}

fn unchanged(before: &Metadata, now: &Metadata) -> bool {
    private_file(now, before.uid())
        && before.dev() == now.dev()
        && before.ino() == now.ino()
        && before.len() == now.len()
        && before.mode() == now.mode()
        && before.mtime() == now.mtime()
        && before.mtime_nsec() == now.mtime_nsec()
        && before.ctime() == now.ctime()
        && before.ctime_nsec() == now.ctime_nsec()
}

fn private_parent(path: &Path, uid: u32) -> Option<File> {
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let parent_fd = open(path.parent()?, flags | OFlags::DIRECTORY, Mode::empty()).ok()?;
    let dir = File::from(parent_fd);
    let parent = dir.metadata().ok()?;
    if parent.uid() != uid || parent.mode() & 0o022 != 0 {
        return None;
    }
    Some(dir)
}

// 日志在写入时会被替换，不能仅锁旧文件。固定的锁文件随句柄释放，不删除重建。
fn lock_journal(dir: &File, uid: u32) -> Option<File> {
    let flags = OFlags::RDWR
        | OFlags::CREATE
        | OFlags::CLOEXEC
        | OFlags::NOFOLLOW
        | OFlags::NONBLOCK;
    let mode = Mode::RUSR | Mode::WUSR;
    let lock = File::from(openat(dir, ".frozen_pids.lock", flags, mode).ok()?);
    let meta = lock.metadata().ok()?;
    if !meta.is_file() || meta.uid() != uid || meta.nlink() != 1 || meta.mode() & 0o077 != 0 {
        return None;
    }
    flock(&lock, FlockOperation::NonBlockingLockExclusive).ok()?;
    Some(lock)
}

pub(super) fn persist(path: &Path, uid: u32, records: &HashMap<u32, u64>) -> bool {
    let Some(dir) = private_parent(path, uid) else {
        return false;
    };
    let Some(_lock) = lock_journal(&dir, uid) else {
        return false;
    };
    let Ok(before) = bounded::read(path, LIMIT) else {
        return false;
    };
    if let Some(data) = before.as_deref() {
        if !fs::symlink_metadata(path).is_ok_and(|meta| private_file(&meta, uid))
            || std::str::from_utf8(data).ok().and_then(parse).is_none()
        {
            return false;
        }
        if records.is_empty() {
            return bounded::remove_if_unchanged(path, data).is_ok();
        }
    } else if records.is_empty() {
        return true;
    }
    let mut raw = String::new();
    for (pid, start) in records {
        if writeln!(raw, "{pid}\t{start}").is_err() || raw.len() as u64 > LIMIT {
            return false;
        }
    }
    parse(&raw).is_some()
        && bounded::write_if_unchanged(path, before.as_deref(), raw.as_bytes(), LIMIT).is_ok()
}

fn open_private(dir: &File, path: &Path, uid: u32) -> Option<(File, Metadata)> {
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let before = fs::symlink_metadata(path).ok()?;
    if !private_file(&before, uid) {
        return None;
    }
    let file = File::from(openat(dir, path.file_name()?, flags, Mode::empty()).ok()?);
    flock(&file, FlockOperation::NonBlockingLockExclusive).ok()?;
    unchanged(&before, &file.metadata().ok()?).then_some((file, before))
}

pub(super) fn consume(path: &Path, uid: u32, mut resume: impl FnMut(u32, u64) -> bool) -> usize {
    let Some(dir) = private_parent(path, uid) else {
        return 0;
    };
    if !fs::symlink_metadata(path).is_ok_and(|m| private_file(&m, uid)) {
        return 0;
    }
    let Some(_lock) = lock_journal(&dir, uid) else {
        return 0;
    };
    let Some((file, before)) = open_private(&dir, path, uid) else {
        return 0;
    };
    let mut raw = String::with_capacity(before.len() as usize);
    if (&file).take(LIMIT + 1).read_to_string(&mut raw).is_err()
        || raw.len() as u64 != before.len()
    {
        return 0;
    }
    let Some(records) = parse(&raw) else {
        return 0;
    };
    let (Some(parent), Some(name), Ok(pinned)) = (path.parent(), path.file_name(), dir.metadata())
    else {
        return 0;
    };
    let current = || {
        fs::symlink_metadata(parent).is_ok_and(|m| {
            m.is_dir()
                && m.uid() == uid
                && m.mode() & 0o022 == 0
                && m.dev() == pinned.dev()
                && m.ino() == pinned.ino()
        }) && file.metadata().is_ok_and(|m| unchanged(&before, &m))
            && fs::symlink_metadata(path).is_ok_and(|m| unchanged(&before, &m))
    };
    let mut count = 0;
    for (pid, start) in records {
        if !current() {
            return count;
        }
        if resume(pid, start) {
            count += 1;
        }
    }
    if current() {
        let _ = unlinkat(&dir, name, AtFlags::empty());
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;

    fn fixture() -> (PathBuf, PathBuf, u32) {
        let dir = crate::update_verify::create_secure_temp_dir("frozen-log").expect("dir");
        let uid = fs::metadata(&dir).expect("owner").uid();
        let path = dir.join("frozen_pids.tsv");
        (dir, path, uid)
    }

    fn write(path: &Path, text: &str) {
        fs::write(path, text).expect("journal");
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).expect("private");
    }

    #[test]
    fn writers_and_recovery_share_one_lock_across_file_replacement() {
        let (dir, path, uid) = fixture();
        let records = HashMap::from([(42, 99)]);
        assert!(persist(&path, uid, &records));
        let count = consume(&path, uid, |_, _| {
            assert!(!persist(&path, uid, &HashMap::new()));
            assert!(!persist(&path, uid, &HashMap::from([(45, 102)])));
            assert_eq!(fs::read_to_string(&path).expect("pinned"), "42\t99\n");
            true
        });
        assert_eq!(count, 1);
        assert!(!path.exists());
        assert!(persist(&path, uid, &records));
        assert!(persist(&path, uid, &HashMap::new()));
        write(&path, "bad record");
        assert!(!persist(&path, uid, &records));
        assert!(!persist(&path, uid, &HashMap::new()));
        assert_eq!(fs::read_to_string(&path).expect("kept"), "bad record");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_only_complete_unambiguous_identities() {
        let valid = parse("42\t12\r\n42\t12\n10\t34").expect("records");
        assert_eq!(valid.len(), 2);
        assert_eq!(valid.get(&42), Some(&12));
        for invalid in [
            "",
            "1\t42",
            "4294967295\t12",
            "42\t0",
            "42\t12\n42\t13",
            "42\t12\nbroken",
            "42\t12\t13",
            "42\t+12",
            "42\t12\0",
        ] {
            assert!(parse(invalid).is_none());
        }
    }

    #[test]
    fn bounded_private_records_are_consumed_once() {
        let (dir, path, uid) = fixture();
        assert_eq!(consume(&path, uid, |_, _| true), 0);
        let exact = "2\t1\n".repeat(LIMIT as usize / 4);
        write(&path, &exact);
        let mut calls = Vec::new();
        let count = consume(&path, uid, |pid, started| {
            calls.push((pid, started));
            assert_eq!(consume(&path, uid, |_, _| true), 0);
            true
        });
        assert_eq!(count, 1);
        assert_eq!(calls, [(2, 1)]);
        assert!(!path.exists());

        write(&path, &(exact + "3\t2\n"));
        assert_eq!(consume(&path, uid, |_, _| true), 0);
        assert!(path.exists());
        write(&path, "42\t12\n");
        assert_eq!(consume(&path, uid.wrapping_add(1), |_, _| true), 0);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("mode");
        assert_eq!(consume(&path, uid, |_, _| true), 0);
        assert!(path.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_input_and_aliases_do_not_remove_the_record() {
        let (dir, path, uid) = fixture();
        write(&path, "42\t99\nbad data");
        assert_eq!(consume(&path, uid, |_, _| true), 0);
        assert!(path.exists());
        fs::write(&path, [0xff]).expect("invalid UTF-8");
        assert_eq!(consume(&path, uid, |_, _| true), 0);
        assert!(path.exists());
        write(&path, "42\t99\n");
        let alias = dir.join("alias");
        symlink(&path, &alias).expect("link");
        assert_eq!(consume(&alias, uid, |_, _| true), 0);
        assert!(alias.is_symlink());
        fs::hard_link(&path, dir.join("other")).expect("alias");
        assert_eq!(consume(&path, uid, |_, _| true), 0);
        assert_eq!(consume(&dir, uid, |_, _| true), 0);
        assert_eq!(fs::read_to_string(&path).expect("kept"), "42\t99\n");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn linked_directory_after_open_cannot_authorize_cleanup() {
        let (base, _, uid) = fixture();
        let dir = base.join("active");
        fs::create_dir(&dir).expect("dir");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).expect("private");
        let path = dir.join("frozen_pids.tsv");
        write(&path, "42\t99\n");
        let moved = base.join("moved");
        let count = consume(&path, uid, |_, _| {
            fs::rename(&dir, &moved).expect("move parent");
            symlink(&moved, &dir).expect("redirect");
            true
        });
        assert_eq!(count, 1);
        assert_eq!(consume(&path, uid, |_, _| true), 0);
        assert_eq!(fs::read_to_string(&path).expect("kept"), "42\t99\n");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn replacement_or_append_during_processing_is_preserved() {
        for replace in [true, false] {
            let (dir, path, uid) = fixture();
            write(&path, "42\t99\n43\t33\n");
            let count = consume(&path, uid, |_, _| {
                if replace {
                    let next = dir.join("new");
                    write(&next, "45\t88\n46\t22\n");
                    fs::rename(next, &path).expect("replacement");
                } else {
                    use std::io::Write;
                    fs::OpenOptions::new()
                        .append(true)
                        .open(&path)
                        .expect("open")
                        .write_all(b"45\t88\n")
                        .expect("append");
                }
                true
            });
            assert_eq!(count, 1);
            assert!(fs::read_to_string(&path).expect("kept").contains("45\t88"));
            let _ = fs::remove_dir_all(dir);
        }
    }
}
