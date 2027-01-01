//! 应用私有数据读写。缺失与不可读分开处理，写入失败保留原文件。

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path};
use std::sync::Mutex;

use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat, unlinkat};
use rustix::io::Errno;

use super::{create_private_file_once, home_dir, write_file_atomic_nofollow};
use crate::i18n::pick;

static WRITER: Mutex<()> = Mutex::new(());

fn parent_dir(path: &Path) -> io::Result<&Path> {
    if path.file_name().is_none() || path.components().any(|part| part == Component::ParentDir) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    // 应用数据目录链中的链接不能把历史或配置重定向到另一个目录。
    if let Some(home) = home_dir().filter(|h| h.is_absolute() && parent.starts_with(h)) {
        for dir in parent.ancestors().take_while(|dir| dir.starts_with(&home)) {
            match fs::symlink_metadata(dir) {
                Ok(m) if m.is_dir() => {}
                Ok(_) => return Err(ErrorKind::InvalidInput.into()),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(parent)
}

fn flags() -> OFlags {
    OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC
}

pub(crate) fn read(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let parent = parent_dir(path)?;
    let dir = match open(parent, flags() | OFlags::DIRECTORY, Mode::empty()) {
        Ok(dir) => File::from(dir),
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    read_in(&dir, path, limit)
}

fn read_in(dir: &File, path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let name = path.file_name().ok_or(ErrorKind::InvalidInput)?;
    let info = match statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(info) => info,
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !FileType::from_raw_mode(info.st_mode).is_file() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let file = File::from(openat(dir, name, flags(), Mode::empty())?);
    let before = file.metadata()?;
    if !before.is_file() || before.nlink() != 1 {
        return Err(ErrorKind::InvalidInput.into());
    }
    if before.len() > limit {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut data = Vec::with_capacity(before.len().min(64 * 1024) as usize);
    (&file)
        .take(limit.saturating_add(1))
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err(ErrorKind::InvalidData.into());
    }
    let now = fs::symlink_metadata(path)?;
    if !now.is_file()
        || now.nlink() != 1
        || before.dev() != now.dev()
        || before.ino() != now.ino()
        || before.len() != now.len()
        || before.len() != data.len() as u64
        || before.ctime() != now.ctime()
        || before.ctime_nsec() != now.ctime_nsec()
        || before.mtime() != now.mtime()
        || before.mtime_nsec() != now.mtime_nsec()
    {
        return Err(ErrorKind::Interrupted.into());
    }
    Ok(Some(data))
}

fn changed() -> String {
    pick(
        "文件已变化或无法核实，请重新读取",
        "File changed or could not be verified. Reload it and try again.",
    )
    .into()
}

pub(crate) fn write_if_unchanged(
    path: &Path,
    previous: Option<&[u8]>,
    data: &[u8],
    limit: u64,
) -> Result<(), String> {
    if data.len() as u64 > limit {
        return Err(pick("文件超过保存上限", "File exceeds the save limit").into());
    }
    let _guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let parent = parent_dir(path).map_err(|_| changed())?;
    if previous.is_none() {
        fs::create_dir_all(parent).map_err(|_| changed())?;
    }
    if read(path, limit).map_err(|_| changed())?.as_deref() != previous {
        return Err(changed());
    }
    if previous.is_some() {
        write_file_atomic_nofollow(path, data, 0o600)
    } else if create_private_file_once(path, data)? {
        Ok(())
    } else {
        Err(changed())
    }
}

pub(crate) fn remove_if_unchanged(path: &Path, previous: &[u8]) -> Result<(), String> {
    let _guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let parent = parent_dir(path).map_err(|_| changed())?;
    let name = path.file_name().ok_or_else(changed)?;
    let fd = open(parent, flags() | OFlags::DIRECTORY, Mode::empty()).map_err(|_| changed())?;
    let dir = File::from(fd);
    let current = read_in(&dir, path, previous.len() as u64).map_err(|_| changed())?;
    if current.as_deref() != Some(previous) {
        return Err(changed());
    }
    unlinkat(&dir, name, AtFlags::empty()).map_err(|e| {
        crate::i18n_err::err_colon("删除文件失败", "Failed to remove file", e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn missing_empty_limit_and_non_regular_inputs_are_distinct() {
        let dir = crate::update_verify::create_secure_temp_dir("bounded-read").expect("dir");
        let file = dir.join("data.json");
        assert_eq!(read(&file, 8).expect("absent"), None);
        fs::write(&file, b"").expect("empty");
        assert_eq!(read(&file, 0).expect("empty"), Some(Vec::new()));
        fs::write(&file, b"12345678").expect("exact");
        assert_eq!(read(&file, 8).expect("read"), Some(b"12345678".to_vec()));
        let err = read(&file, 7).expect_err("oversize");
        assert_eq!(err.kind(), ErrorKind::InvalidData);
        assert!(read(&dir, 8).is_err());
        let link = dir.join("alias");
        symlink(&file, &link).expect("file link");
        assert!(read(&link, 8).is_err());
        let parent_link = dir.join("other");
        symlink(&dir, &parent_link).expect("parent link");
        assert!(read(&parent_link.join("data.json"), 8).is_err());
        assert!(read(&dir.join("../data.json"), 8).is_err());
        fs::hard_link(&file, dir.join("also.json")).expect("hard link");
        assert!(read(&file, 8).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn publish_preserves_concurrent_changes_and_private_permissions() {
        let dir = crate::update_verify::create_secure_temp_dir("bounded-write").expect("dir");
        let file = dir.join("child/data.json");
        write_if_unchanged(&file, None, b"one", 4).expect("create");
        assert!(write_if_unchanged(&file, None, b"two", 4).is_err());
        let old = read(&file, 4).expect("old");
        write_if_unchanged(&file, old.as_deref(), b"two", 4).expect("replace");
        assert!(write_if_unchanged(&file, old.as_deref(), b"new", 4).is_err());
        assert!(remove_if_unchanged(&file, b"one").is_err());
        assert!(write_if_unchanged(&file, Some(b"two"), b"large", 4).is_err());
        assert_eq!(fs::read(&file).expect("preserved"), b"two");
        let mode = fs::metadata(&file).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let _ = fs::remove_dir_all(dir);
    }
}
