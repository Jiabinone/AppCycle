use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat};
use rustix::io::Errno;

use super::{
    CustomSourceEntry, custom_sources_path, default_custom_source_entries, merge_custom_sources_json,
};
use crate::fs_utils::{create_private_file_once, write_file_atomic_nofollow};
use crate::i18n::{Locale, current_locale, pick};
use crate::i18n_verify::{disc_err, disc_io};

const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;

fn source_path() -> Result<PathBuf, String> {
    custom_sources_path().ok_or_else(|| disc_err("no_home"))
}

fn unsafe_source() -> String {
    pick(
        "自定义源需要 4 MiB 以内的普通文件，不能使用符号链接",
        "Custom sources require a regular file up to 4 MiB without symbolic links",
    )
    .into()
}

fn parent_dir(path: &Path) -> Result<&Path, String> {
    if path.components().any(|c| c == Component::ParentDir) || path.file_name().is_none() {
        return Err(unsafe_source());
    }
    Ok(path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new(".")))
}

fn read_error(e: impl std::fmt::Display) -> String {
    crate::i18n_err::err_colon("读取自定义源失败", "Failed to read custom sources", e)
}

/// 仅缺失的目录或文件代表首次使用。损坏、链接和读权限错误都必须保留。
fn read_source(path: &Path) -> Result<Option<String>, String> {
    let parent = parent_dir(path)?;
    let name = path.file_name().ok_or_else(unsafe_source)?;
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let dir = match open(parent, flags | OFlags::DIRECTORY, Mode::empty()) {
        Ok(dir) => dir,
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(read_error(e)),
    };
    let info = match statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(info) => info,
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(read_error(e)),
    };
    if !FileType::from_raw_mode(info.st_mode).is_file() {
        return Err(unsafe_source());
    }
    let fd = openat(&dir, name, flags, Mode::empty()).map_err(read_error)?;
    let file = fs::File::from(fd);
    let meta = file.metadata().map_err(read_error)?;
    if !meta.is_file() || meta.len() > MAX_SOURCE_BYTES {
        return Err(unsafe_source());
    }
    let mut raw = String::with_capacity(meta.len() as usize);
    file.take(MAX_SOURCE_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(read_error)?;
    if raw.len() as u64 > MAX_SOURCE_BYTES {
        return Err(unsafe_source());
    }
    Ok(Some(raw))
}

pub(super) fn decode_entries(raw: &str) -> Result<Vec<CustomSourceEntry>, String> {
    serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| {
        if e.is_eof() {
            return pick(
                "自定义源文件不完整，请检查 JSON 结尾",
                "The custom sources file is incomplete. Check the end of the JSON.",
            )
            .to_string();
        }
        let (line, column) = (e.line(), e.column());
        if column == 0 {
            return match current_locale() {
                Locale::ZhHans => format!("自定义源格式错误（第 {line} 行）"),
                Locale::En => format!("Custom sources format error at line {line}"),
            };
        }
        match current_locale() {
            Locale::ZhHans => format!("自定义源格式错误（第 {line} 行，第 {column} 列）"),
            Locale::En => format!("Custom sources format error at line {line}, column {column}"),
        }
    })
}

fn load_at(path: &Path) -> Result<Vec<CustomSourceEntry>, String> {
    match read_source(path)? {
        Some(raw) => decode_entries(&raw),
        None => Ok(default_custom_source_entries()),
    }
}

pub fn load_custom_source_entries_checked() -> Result<Vec<CustomSourceEntry>, String> {
    load_at(&source_path()?)
}

pub fn load_custom_source_entries() -> Vec<CustomSourceEntry> {
    load_custom_source_entries_checked().unwrap_or_default()
}

fn encoded(entries: &[CustomSourceEntry]) -> Result<Vec<u8>, String> {
    let data = serde_json::to_vec_pretty(entries).map_err(|e| disc_io("ser", e))?;
    if data.len() as u64 > MAX_SOURCE_BYTES {
        return Err(unsafe_source());
    }
    Ok(data)
}

fn prepare_target(path: &Path) -> Result<bool, String> {
    let parent = parent_dir(path)?;
    fs::create_dir_all(parent).map_err(|e| disc_io("mkdir", e))?;
    if !fs::symlink_metadata(parent).is_ok_and(|m| m.is_dir()) {
        return Err(unsafe_source());
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(unsafe_source()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(read_error(e)),
    }
}

fn ensure_template_at(path: &Path) -> Result<(), String> {
    if !prepare_target(path)? {
        let data = encoded(&default_custom_source_entries())?;
        create_private_file_once(path, &data)?;
        if !prepare_target(path)? {
            return Err(unsafe_source());
        }
    }
    Ok(())
}

pub fn ensure_custom_sources_template() -> Result<PathBuf, String> {
    let path = source_path()?;
    ensure_template_at(&path)?;
    Ok(path)
}

fn save_at(path: &Path, entries: &[CustomSourceEntry]) -> Result<(), String> {
    let data = encoded(entries)?;
    if !prepare_target(path)? {
        return if create_private_file_once(path, &data)? {
            Ok(())
        } else {
            Err(pick(
                "自定义源已变化，请重新载入",
                "Custom sources changed. Reload them.",
            )
            .into())
        };
    }
    // 包括换机合并在内的写入都不能覆盖无法解析的本地配置。
    load_at(path)?;
    write_file_atomic_nofollow(path, &data, 0o600)
}

pub fn save_custom_source_entries(entries: &[CustomSourceEntry]) -> Result<PathBuf, String> {
    let path = source_path()?;
    save_at(&path, entries)?;
    Ok(path)
}

pub fn import_custom_sources_from_file(
    path: &Path,
) -> Result<(Vec<CustomSourceEntry>, usize), String> {
    let raw = read_source(path)?.ok_or_else(|| {
        pick("未找到要导入的自定义源文件", "Custom sources file not found").to_string()
    })?;
    let existing = load_custom_source_entries_checked()?;
    let (merged, count) = merge_custom_sources_json(&existing, &raw)?;
    if count == 0 {
        return Err(disc_err("empty_import"));
    }
    save_custom_source_entries(&merged)?;
    Ok((merged, count))
}

fn export_at(path: &Path, entries: &[CustomSourceEntry]) -> Result<(), String> {
    let data = encoded(entries)?;
    let target = parent_dir(path)?.join(path.file_name().ok_or_else(unsafe_source)?);
    prepare_target(path)?;
    write_file_atomic_nofollow(&target, &data, 0o600)
}

pub fn export_custom_sources_to_file(path: &Path) -> Result<usize, String> {
    let entries = load_custom_source_entries_checked()?;
    export_at(path, &entries)?;
    Ok(entries.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn temp_dir() -> PathBuf {
        crate::update_verify::create_secure_temp_dir("appcycle-custom").expect("dir")
    }

    #[test]
    fn end_of_file_explains_truncation_without_pointing_to_column_zero() {
        for raw in ["", "[\n", "[{\"name\":\"hidden\"\n"] {
            let err = decode_entries(raw).expect_err("truncated source");
            assert!(err.contains("不完整") || err.contains("incomplete"));
            assert!(!err.contains("hidden"));
        }
        let err = decode_entries("[?]").expect_err("syntax");
        assert!(err.contains("第 2 列") || err.contains("column 2"));
    }

    #[test]
    fn missing_empty_and_corrupt_sources_are_distinct() {
        let dir = temp_dir();
        let path = dir.join("settings/custom_sources.json");
        assert!(!load_at(&path).expect("defaults").is_empty());
        assert!(!path.exists());
        ensure_template_at(&path).expect("first use");
        assert!(!load_at(&path).expect("template").is_empty());
        save_at(&path, &[]).expect("explicit empty list");
        assert!(load_at(&path).expect("empty").is_empty());
        ensure_template_at(&path).expect("do not replace");
        assert_eq!(fs::read(&path).expect("unchanged"), b"[]");

        let damaged = br#"[{"name":"do-not-echo""#;
        fs::write(&path, damaged).expect("damaged");
        assert!(!load_at(&path).expect_err("broken").contains("do-not-echo"));
        assert!(save_at(&path, &default_custom_source_entries()).is_err());
        ensure_template_at(&path).expect("reveal original");
        assert_eq!(fs::read(&path).expect("original"), damaged);
        fs::File::create(&path)
            .expect("file")
            .set_len(MAX_SOURCE_BYTES + 1)
            .expect("size");
        assert!(load_at(&path).is_err());
        assert!(save_at(&path, &[]).is_err());
        let len = fs::metadata(&path).expect("meta").len();
        assert_eq!(len, MAX_SOURCE_BYTES + 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn writes_are_private_and_never_follow_linked_files_or_directories() {
        let dir = temp_dir();
        let path = dir.join("custom_sources.json");
        let legacy = path.with_extension("json.tmp");
        let other = dir.join("other.json");
        fs::write(&other, "keep").expect("seed");
        symlink(&other, &legacy).expect("old temp link");
        save_at(&path, &default_custom_source_entries()).expect("save");
        let export = dir.join("export.json");
        export_at(&export, &load_at(&path).expect("stored")).expect("export");
        for p in [&path, &export] {
            let permissions = fs::metadata(p).expect("file").permissions();
            assert_eq!(permissions.mode() & 0o777, 0o600);
        }
        let saved = fs::read(&path).expect("saved");
        assert_eq!(saved, fs::read(&export).expect("copy"));
        assert!(load_at(&legacy).is_err());
        assert!(ensure_template_at(&legacy).is_err());
        assert!(save_at(&legacy, &[]).is_err());
        assert!(export_at(&legacy, &[]).is_err());
        let linked_dir = dir.join("alias");
        symlink(&dir, &linked_dir).expect("dir link");
        assert!(load_at(&linked_dir.join("custom_sources.json")).is_err());
        assert!(save_at(&linked_dir.join("new.json"), &[]).is_err());
        assert_eq!(fs::read(&other).expect("untouched"), b"keep");
        assert!(legacy.is_symlink());
        let _ = fs::remove_dir_all(dir);
    }
}
