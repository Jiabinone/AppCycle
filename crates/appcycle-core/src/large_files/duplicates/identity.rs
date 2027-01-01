use std::collections::HashSet;
use std::fs::{self, File, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{Mode, OFlags, open};

/// 只随本次扫描传递，避免从可变路径重新获取基准。访问时间会因读取改变，故不参与比较。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::large_files) struct FileIdentity {
    pub(super) object: (u64, u64),
    pub(super) len: u64,
    pub(in crate::large_files) links: u64,
    pub(super) modified: (i64, i64),
    changed: (i64, i64),
}

impl From<&Metadata> for FileIdentity {
    fn from(meta: &Metadata) -> Self {
        Self {
            object: (meta.dev(), meta.ino()),
            len: meta.len(),
            links: meta.nlink(),
            modified: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        }
    }
}

impl FileIdentity {
    /// 硬链接的每个路径均可查看，同一批路径的磁盘占用只统计一次。
    pub(in crate::large_files) fn account(
        &self,
        seen: &mut HashSet<(u64, u64)>,
        bytes: u64,
    ) -> u64 {
        if seen.insert(self.object) { bytes } else { 0 }
    }

    pub(super) fn matches_path(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && Self::from(&m) == *self)
    }

    pub(super) fn open(&self, path: &Path) -> io::Result<File> {
        // 文件在检查后仍可能被替换为链接或管道，阻塞打开会卡住扫描。
        if !self.matches_path(path) {
            return Err(changed_file());
        }
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = File::from(open(path, flags, Mode::empty())?);
        self.verify(path, &file)?;
        Ok(file)
    }

    pub(super) fn verify(&self, path: &Path, file: &File) -> io::Result<()> {
        let meta = file.metadata()?;
        if !meta.is_file() || Self::from(&meta) != *self || !self.matches_path(path) {
            return Err(changed_file());
        }
        Ok(())
    }
}

fn changed_file() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        crate::i18n::pick(
            "文件已变化，已跳过比对",
            "The file changed and was skipped during comparison",
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn rejects_replacement_before_open_and_after_read() {
        let dir = crate::update_verify::create_secure_temp_dir("dup-replace").expect("dir");
        let path = dir.join("sample");
        let next = dir.join("next");
        fs::write(&path, b"data").expect("first");
        fs::write(&next, b"data").expect("second");
        let id = FileIdentity::from(&fs::metadata(&path).expect("meta"));
        let file = id.open(&path).expect("initial");
        fs::rename(&next, &path).expect("same-length replacement");
        assert!(id.open(&path).is_err());
        assert!(id.verify(&path, &file).is_err());
        assert!(super::super::compute_sample_fingerprint(&path, &id).is_err());
        let link = dir.join("link");
        symlink(&path, &link).expect("link");
        let now = FileIdentity::from(&fs::metadata(&path).expect("current"));
        assert!(now.open(&link).is_err());
        assert!(!super::super::files_byte_equal(&path, &link).expect("symlink"));
        assert!(!super::super::files_byte_equal(&dir, &dir).expect("directory"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_length_or_link_changes_on_open_handles() {
        let dir = crate::update_verify::create_secure_temp_dir("dup-change").expect("dir");
        let path = dir.join("sample");
        fs::write(&path, b"data").expect("sample");
        for content in [&b"grown data"[..], &b"x"[..]] {
            let id = FileIdentity::from(&fs::metadata(&path).expect("meta"));
            let file = id.open(&path).expect("initial");
            fs::write(&path, content).expect("resize");
            assert!(id.verify(&path, &file).is_err());
            assert!(id.open(&path).is_err());
        }
        let id = FileIdentity::from(&fs::metadata(&path).expect("meta"));
        fs::hard_link(&path, dir.join("alias")).expect("alias");
        assert!(!id.matches_path(&path));
        let _ = fs::remove_dir_all(dir);
    }
}
