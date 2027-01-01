use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat};

use crate::fs_utils::{home_dir, write_file_atomic_nofollow};
use crate::models::SystemSnapshot;

const MAX_CACHE_BYTES: u64 = 64 * 1024 * 1024;

pub fn cache_path() -> Option<PathBuf> {
    let dir = home_dir()?.join("Library/Caches/com.appcycle.desktop");
    Some(dir.join("snapshot_cache.json"))
}

/// 缓存可由扫描重建，异常文件直接沿用无缓存启动流程。
pub fn load_snapshot_cache() -> Option<SystemSnapshot> {
    read_snapshot(&cache_path()?, MAX_CACHE_BYTES)
}

fn read_snapshot(path: &Path, limit: u64) -> Option<SystemSnapshot> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let dir = open(path.parent()?, flags | OFlags::DIRECTORY, Mode::empty()).ok()?;
    let name = path.file_name()?;
    let info = statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
    if !FileType::from_raw_mode(info.st_mode).is_file() {
        return None;
    }
    let file = std::fs::File::from(openat(&dir, name, flags, Mode::empty()).ok()?);
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > limit {
        return None;
    }
    // 读取时文件仍可能被追加，不能只信打开时的长度。
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > limit {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// 将最新完整扫描快照写入本地缓存，供下次秒开使用。
pub fn save_snapshot_cache(snapshot: &SystemSnapshot) {
    if let Some(path) = cache_path() {
        write_snapshot(&path, snapshot, MAX_CACHE_BYTES);
    }
}

struct SnapshotBuffer {
    bytes: Vec<u8>,
    limit: u64,
}

impl Write for SnapshotBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() as u64 > self.limit.saturating_sub(self.bytes.len() as u64) {
            return Err(io::ErrorKind::WriteZero.into());
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_snapshot(path: &Path, snapshot: &SystemSnapshot, limit: u64) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let mut buf = SnapshotBuffer {
        bytes: Vec::new(),
        limit,
    };
    if serde_json::to_writer(&mut buf, snapshot).is_err()
        || std::fs::create_dir_all(parent).is_err()
        || !std::fs::symlink_metadata(parent).is_ok_and(|meta| meta.is_dir())
    {
        return false;
    }
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.nlink() == 1 => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        _ => return false,
    }
    write_file_atomic_nofollow(path, &buf.bytes, 0o600).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn snapshot() -> SystemSnapshot {
        SystemSnapshot {
            apps: Vec::new(),
            updates: Vec::new(),
            cleanup_items: Vec::new(),
            startup_items: Vec::new(),
            fda_granted: true,
        }
    }

    #[test]
    fn startup_cache_has_symmetric_limits_and_never_truncates_a_good_snapshot() {
        let dir = crate::update_verify::create_secure_temp_dir("snapshot-cache").expect("temp");
        let path = dir.join("cache/snapshot.json");
        let data = snapshot();
        let bytes = serde_json::to_vec(&data).expect("encode");
        let limit = bytes.len() as u64;
        assert!(read_snapshot(&path, limit).is_none());
        assert!(write_snapshot(&path, &data, limit));
        let mode = std::fs::metadata(&path)
            .expect("cache")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(read_snapshot(&path, limit).expect("load").fda_granted);
        assert!(read_snapshot(&path, limit - 1).is_none());
        let mut larger = data;
        larger.fda_granted = false;
        assert!(!write_snapshot(&path, &larger, limit));
        assert_eq!(std::fs::read(&path).expect("intact"), bytes);
        std::fs::write(&path, b"{").expect("truncated");
        assert!(read_snapshot(&path, limit).is_none());
        assert!(write_snapshot(&path, &larger, limit + 1));
        assert!(
            !read_snapshot(&path, limit + 1)
                .expect("repaired")
                .fda_granted
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn startup_cache_rejects_links_and_non_regular_targets() {
        use rustix::fs::{CWD, mkfifoat};

        let dir = crate::update_verify::create_secure_temp_dir("snapshot-links").expect("temp");
        let path = dir.join("real/data.json");
        let data = snapshot();
        assert!(write_snapshot(&path, &data, MAX_CACHE_BYTES));
        let bytes = std::fs::read(&path).expect("real");
        let link = dir.join("snapshot.json");
        let linked_dir = dir.join("alias");
        let hard_link = dir.join("second.json");
        let fifo = dir.join("pipe");
        symlink(&path, &link).expect("file link");
        symlink(dir.join("real"), &linked_dir).expect("directory link");
        mkfifoat(CWD, &fifo, Mode::RUSR | Mode::WUSR).expect("fifo");
        let mut changed = data;
        changed.fda_granted = false;
        for target in [link, linked_dir.join("data.json"), fifo, dir.join("real")] {
            assert!(read_snapshot(&target, MAX_CACHE_BYTES).is_none());
            assert!(!write_snapshot(&target, &changed, MAX_CACHE_BYTES));
        }
        std::fs::hard_link(&path, &hard_link).expect("hard link");
        assert!(read_snapshot(&hard_link, MAX_CACHE_BYTES).is_none());
        assert!(!write_snapshot(&hard_link, &changed, MAX_CACHE_BYTES));
        assert_eq!(std::fs::read(path).expect("unchanged"), bytes);
        let _ = std::fs::remove_dir_all(dir);
    }
}
