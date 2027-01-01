use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat};
use rustix::io::Errno;

use super::{
    CustomSourceEntry, custom_sources_path, default_custom_source_entries, merge_custom_sources_json,
    validate_custom_source_entry,
};
use crate::fs_utils::{create_private_file_once, write_file_atomic_nofollow};
use crate::i18n::{Locale, current_locale, pick};
use crate::i18n_verify::{disc_err, disc_io};

const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;
static SOURCE_WRITER: Mutex<()> = Mutex::new(());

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
    let _guard = SOURCE_WRITER.lock().unwrap_or_else(|e| e.into_inner());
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

fn changed() -> String {
    pick(
        "自定义源已变化，操作已中止。请重新打开列表",
        "Custom sources changed. Operation aborted. Reopen the list.",
    )
    .into()
}

#[derive(Debug, Default)]
struct OpenedSource {
    path: PathBuf,
    original: Option<Vec<u8>>,
    entries: Vec<CustomSourceEntry>,
}

/// 同一列表内只共享一份原文。未落盘的示例和内容相同的真实文件仍然是不同版本。
#[derive(Clone, Debug, Default)]
pub struct CustomSourceSnapshot(Arc<OpenedSource>);

impl std::ops::Deref for CustomSourceSnapshot {
    type Target = [CustomSourceEntry];

    fn deref(&self) -> &Self::Target {
        &self.0.entries
    }
}

impl CustomSourceSnapshot {
    pub fn load() -> Result<Self, String> {
        Self::read(&source_path()?)
    }

    fn read(path: &Path) -> Result<Self, String> {
        let raw = read_source(path)?;
        let entries = match &raw {
            Some(text) => decode_entries(text)?,
            None => default_custom_source_entries(),
        };
        Ok(Self(Arc::new(OpenedSource {
            path: path.to_owned(),
            original: raw.map(String::into_bytes),
            entries,
        })))
    }

    pub fn same_view(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn commit(&self, entries: Vec<CustomSourceEntry>) -> Result<Self, String> {
        let path = &self.0.path;
        let data = encoded(&entries)?;
        let _guard = SOURCE_WRITER.lock().unwrap_or_else(|e| e.into_inner());
        let exists = prepare_target(path)?;
        let raw = read_source(path)?;
        if exists != raw.is_some()
            || raw.as_ref().map(String::as_bytes) != self.0.original.as_deref()
        {
            return Err(changed());
        }
        publish(path, &data, exists)?;
        Ok(Self(Arc::new(OpenedSource {
            path: path.clone(),
            original: Some(data),
            entries,
        })))
    }

    pub fn upsert(&self, index: Option<usize>, entry: CustomSourceEntry) -> Result<Self, String> {
        let clean = validate_custom_source_entry(&entry)?;
        let mut next = self.to_vec();
        if let Some(idx) = index {
            *next.get_mut(idx).ok_or_else(|| disc_err("oob"))? = clean;
        } else {
            next.push(clean);
        }
        self.commit(next)
    }

    pub fn delete(&self, index: usize) -> Result<Self, String> {
        if index >= self.len() {
            return Err(disc_err("oob"));
        }
        let mut next = self.to_vec();
        next.remove(index);
        self.commit(next)
    }

    pub fn import_from(&self, path: &Path) -> Result<(Self, usize), String> {
        let raw = read_source(path)?.ok_or_else(|| {
            pick("未找到要导入的自定义源文件", "Custom sources file not found").to_string()
        })?;
        let (merged, count) = merge_custom_sources_json(self, &raw)?;
        if count == 0 {
            return Err(disc_err("empty_import"));
        }
        Ok((self.commit(merged)?, count))
    }
}

fn publish(path: &Path, data: &[u8], exists: bool) -> Result<(), String> {
    if exists {
        write_file_atomic_nofollow(path, data, 0o600)
    } else if create_private_file_once(path, data)? {
        Ok(())
    } else {
        Err(changed())
    }
}

fn save_at(path: &Path, entries: &[CustomSourceEntry]) -> Result<(), String> {
    let data = encoded(entries)?;
    let _guard = SOURCE_WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let exists = prepare_target(path)?;
    // 换机合并也不能覆盖无法解析的本地配置。
    if exists {
        let raw = read_source(path)?.ok_or_else(changed)?;
        decode_entries(&raw)?;
    }
    publish(path, &data, exists)
}

pub fn save_custom_source_entries(entries: &[CustomSourceEntry]) -> Result<PathBuf, String> {
    let path = source_path()?;
    save_at(&path, entries)?;
    Ok(path)
}

fn export_at(path: &Path, entries: &[CustomSourceEntry]) -> Result<(), String> {
    let data = encoded(entries)?;
    let target = parent_dir(path)?.join(path.file_name().ok_or_else(unsafe_source)?);
    prepare_target(path)?;
    write_file_atomic_nofollow(&target, &data, 0o600)
}

pub fn export_custom_sources_to_file(path: &Path) -> Result<usize, String> {
    let _guard = SOURCE_WRITER.lock().unwrap_or_else(|e| e.into_inner());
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

    fn sample(name: &str) -> CustomSourceEntry {
        CustomSourceEntry {
            name: name.into(),
            desc: String::new(),
            version: "1".into(),
            url: Some(format!("https://example.invalid/{name}")),
            cask: None,
        }
    }

    #[test]
    fn stale_edits_deletes_and_imports_preserve_reordered_or_changed_rows() {
        let dir = temp_dir();
        let path = dir.join("custom_sources.json");
        let incoming = dir.join("import.json");
        save_at(&incoming, &[sample("third")]).expect("source");
        save_at(&path, &[sample("first"), sample("second")]).expect("seed");
        let list = CustomSourceSnapshot::read(&path).expect("snapshot");
        let mut changed = sample("first");
        changed.url = Some("https://example.invalid/moved".into());
        for external in [
            vec![sample("second"), sample("first")],
            vec![changed, sample("second")],
            Vec::new(),
        ] {
            save_at(&path, &external).expect("external edit");
            let bytes = fs::read(&path).expect("before");
            assert!(list.upsert(Some(0), sample("new")).is_err());
            assert!(list.delete(0).is_err());
            assert!(list.import_from(&incoming).is_err());
            assert_eq!(fs::read(&path).expect("after"), bytes);
        }
        fs::remove_file(&path).expect("external removal");
        assert!(list.upsert(None, sample("new")).is_err());
        assert!(!path.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn first_use_and_successive_writes_have_distinct_revisions() {
        let dir = temp_dir();
        let path = dir.join("custom_sources.json");
        let list = CustomSourceSnapshot::read(&path).expect("first");
        assert!(list.same_view(&list.clone()));
        assert!(!list.same_view(&CustomSourceSnapshot::read(&path).expect("reopened")));
        assert!(!path.exists());
        let added = list.upsert(None, sample("new")).expect("add");
        assert!(!list.same_view(&added));
        assert!(list.delete(0).is_err());
        let idx = added.len() - 1;
        let edited = added.upsert(Some(idx), sample("changed")).expect("edit");
        assert_eq!(edited[idx].name, "changed");
        assert!(edited.delete(edited.len()).is_err());
        assert!(edited.upsert(Some(edited.len()), sample("oops")).is_err());
        let removed = edited.delete(idx).expect("delete");
        assert_eq!(removed.len(), list.len());
        let source = dir.join("in.json");
        save_at(&source, &[sample("new")]).expect("source");
        let (imported, count) = removed.import_from(&source).expect("import");
        assert_eq!(count, 1);
        assert_eq!(imported[idx].name, "new");
        assert_eq!(load_at(&path).expect("disk")[idx].name, "new");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn only_one_writer_can_commit_the_same_revision() {
        let dir = temp_dir();
        let path = dir.join("custom_sources.json");
        save_at(&path, &[]).expect("empty");
        let list = CustomSourceSnapshot::read(&path).expect("read");
        let (first, second) = std::thread::scope(|scope| {
            let worker = scope.spawn(|| list.upsert(None, sample("first")));
            let second = list.upsert(None, sample("second"));
            (worker.join().expect("join"), second)
        });
        assert_ne!(first.is_ok(), second.is_ok());
        assert_eq!(load_at(&path).expect("final").len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn creating_or_removing_the_template_invalidates_a_draft() {
        let dir = temp_dir();
        let path = dir.join("custom_sources.json");
        let first = CustomSourceSnapshot::read(&path).expect("first");
        ensure_template_at(&path).expect("create");
        assert!(first.delete(0).is_err());
        let actual = CustomSourceSnapshot::read(&path).expect("fresh");
        fs::remove_file(&path).expect("remove");
        assert!(actual.delete(0).is_err());
        assert!(!path.exists());
        let _ = fs::remove_dir_all(dir);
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
