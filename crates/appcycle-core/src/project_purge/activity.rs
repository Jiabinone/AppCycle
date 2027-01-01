//! 项目活动只看元数据，不打开源码，也不跟随目录中的符号链接。

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use super::{ALLOWED_ARTIFACT_NAMES, should_skip_walk_dir};

const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: usize = 12;

fn source_root(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "src"
            | "source"
            | "sources"
            | "test"
            | "tests"
            | "app"
            | "lib"
            | "include"
            | "scripts"
            | "packages"
            | "crates"
            | "cmd"
            | "internal"
            | "pkg"
    )
}

fn git_activity(dir: &Path, newest: &mut SystemTime) -> Option<()> {
    for marker in ["HEAD", "index"] {
        match fs::symlink_metadata(dir.join(marker)) {
            Ok(meta) if meta.is_file() => *newest = (*newest).max(meta.modified().ok()?),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(())
}

fn visit(dir: &Path, depth: usize, remaining: &mut usize, newest: &mut SystemTime) -> Option<()> {
    if depth > MAX_DEPTH {
        return None;
    }
    for entry in fs::read_dir(dir).ok()? {
        *remaining = remaining.checked_sub(1)?;
        let entry = entry.ok()?;
        // DirEntry::metadata 不跟随链接，只有普通文件和真实目录参与计算。
        let meta = entry.metadata().ok()?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if meta.is_file() {
            // 根目录包含源码、项目清单和锁文件，忽略 Finder 等生成的隐藏文件。
            if depth > 0 || !name.starts_with('.') {
                *newest = (*newest).max(meta.modified().ok()?);
            }
        } else if meta.is_dir() {
            if depth == 0 && name == ".git" {
                git_activity(&entry.path(), newest)?;
                continue;
            }
            if (depth == 0 && !source_root(&name))
                || should_skip_walk_dir(&name)
                || ALLOWED_ARTIFACT_NAMES.contains(&name.as_ref())
            {
                continue;
            }
            *newest = (*newest).max(meta.modified().ok()?);
            visit(&entry.path(), depth + 1, remaining, newest)?;
        }
    }
    Some(())
}

/// 无法完整探测时返回未知，防止将超大或不可读的源码树判为长期闲置。
pub(super) fn project_modified(project: &Path) -> Option<SystemTime> {
    let meta = fs::symlink_metadata(project).ok()?;
    if !meta.is_dir() {
        return None;
    }
    let mut newest = meta.modified().ok()?;
    let mut remaining = MAX_ENTRIES;
    visit(project, 0, &mut remaining, &mut newest)?;
    Some(newest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::time::UNIX_EPOCH;

    fn backdate(path: &Path) {
        fs::File::open(path)
            .expect("open")
            .set_modified(UNIX_EPOCH)
            .expect("backdate");
    }

    #[test]
    fn source_probe_skips_links_and_generated_trees_but_checks_git_and_root_files() {
        let dir = crate::update_verify::create_secure_temp_dir("purge-source").expect("dir");
        let src = dir.join("Sources");
        let cache = src.join("node_modules");
        fs::create_dir_all(&cache).expect("cache");
        let generated = cache.join("new.js");
        fs::write(&generated, "build").expect("output");
        symlink(&generated, src.join("alias")).expect("file link");
        symlink(&cache, src.join("linked")).expect("directory link");
        let git = dir.join(".git");
        fs::create_dir(&git).expect("git");
        let index = git.join("index");
        fs::write(&index, "index").expect("index");
        let code = dir.join("main.py");
        fs::write(&code, "old").expect("source");
        backdate(&code);
        backdate(&src);
        backdate(&dir);
        assert!(project_modified(&dir).is_some_and(|ts| ts > UNIX_EPOCH));
        backdate(&index);
        assert_eq!(project_modified(&dir), Some(UNIX_EPOCH));
        fs::write(&code, "changed").expect("edit root source");
        assert!(project_modified(&dir).is_some_and(|ts| ts > UNIX_EPOCH));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn incomplete_probe_never_counts_as_idle() {
        let dir = crate::update_verify::create_secure_temp_dir("purge-limit").expect("dir");
        fs::create_dir(dir.join("src")).expect("source");
        backdate(&dir);
        let mut remaining = 0;
        let mut newest = UNIX_EPOCH;
        assert!(visit(&dir, 0, &mut remaining, &mut newest).is_none());
        assert_eq!(super::super::project_inactive_days(None, &dir).0, 0);
        let mut nested = dir.join("src");
        for _ in 0..MAX_DEPTH {
            nested.push("nested");
        }
        fs::create_dir_all(nested).expect("deep tree");
        assert_eq!(project_modified(&dir), None);
        let _ = fs::remove_dir_all(dir);
    }
}
