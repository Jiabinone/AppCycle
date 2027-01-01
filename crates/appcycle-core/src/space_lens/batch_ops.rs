use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{expand_home, home_dir, shorten_home, write_file_atomic_nofollow};
use crate::i18n::pick;

use super::{
    SpaceEntry, SpaceEntryFilter, SpaceSnapshot, delete_space_entry, filter_space_entries,
    is_space_protected_path,
};

const VISIBLE_ROW_LIMIT: usize = 60;

pub const MAX_SPACE_BOOKMARKS: usize = 8;
const MAX_BOOKMARKS_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpaceBatchPlan {
    pub targets: Vec<(String, u64)>,
    pub skipped_protected: usize,
    pub total_bytes: u64,
}

/// 先筛选再截取，选择、确认和执行均以实际显示的条目为准。
pub fn visible_space_entries(entries: &[SpaceEntry], filter: SpaceEntryFilter) -> Vec<SpaceEntry> {
    let mut visible = filter_space_entries(entries, filter);
    visible.truncate(VISIBLE_ROW_LIMIT);
    visible
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceBatchRequest {
    root: String,
    filter: SpaceEntryFilter,
    pub use_trash: bool,
    pub plan: SpaceBatchPlan,
}

impl SpaceBatchRequest {
    pub fn new(
        snapshot: &SpaceSnapshot,
        selected: &HashSet<String>,
        filter: SpaceEntryFilter,
        use_trash: bool,
    ) -> Self {
        let visible = visible_space_entries(&snapshot.entries, filter);
        Self {
            root: snapshot.root_path.clone(),
            filter,
            use_trash,
            plan: plan_space_batch_delete(&visible, selected),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpaceBatchDeleteReport {
    pub deleted_count: usize,
    pub reclaimed_bytes: u64,
    pub failed: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceBookmark {
    pub label: String,
    pub path: String,
}

/// 根据当前目录快照与已选路径集生成安全批量清理计划，自动过滤受保护目录与高敏路径。
pub fn plan_space_batch_delete(
    entries: &[SpaceEntry],
    selected_paths: &HashSet<String>,
) -> SpaceBatchPlan {
    let mut plan = SpaceBatchPlan::default();
    if selected_paths.is_empty() {
        return plan;
    }

    let mut seen: HashSet<&str> = HashSet::new();
    for entry in entries {
        if !selected_paths.contains(&entry.path) || !seen.insert(entry.path.as_str()) {
            continue;
        }
        let expanded = expand_home(&entry.path);
        if entry.protected || is_space_protected_path(&expanded) {
            plan.skipped_protected += 1;
            continue;
        }
        plan.total_bytes = plan.total_bytes.saturating_add(entry.size_bytes);
        plan.targets.push((entry.path.clone(), entry.size_bytes));
    }
    plan
}

/// 逐项调用 `delete_space_entry` 执行批量清理；单项失败仅记录错误而不中断其余安全目标。
pub fn delete_space_entries_batch(
    targets: &[(String, u64)],
    use_trash: bool,
) -> SpaceBatchDeleteReport {
    let mut report = SpaceBatchDeleteReport::default();
    for (path, size_bytes) in targets {
        match delete_space_entry(path, use_trash) {
            Ok(()) => {
                report.deleted_count += 1;
                report.reclaimed_bytes = report.reclaimed_bytes.saturating_add(*size_bytes);
            }
            Err(err) => {
                report.failed.push((path.clone(), err));
            }
        }
    }
    report
}

/// 返回空间透视自定义书签默认存储路径（`~/.appcycle/space_bookmarks.json`）。
pub fn space_bookmarks_path() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".appcycle").join("space_bookmarks.json"))
}

/// 规范化书签路径：展开/收拢 `~` 前缀并移除末尾多余斜杠（保留 `/`）。
pub fn normalize_space_bookmark_path(raw_dir: &str) -> String {
    let trimmed = raw_dir.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let expanded = expand_home(trimmed);
    let mut short = shorten_home(&expanded);
    while short.len() > 1 && short.ends_with('/') {
        short.pop();
    }
    if short == "~/" {
        short = "~".to_string();
    }
    short
}

fn sanitize_loaded_bookmarks(raw: Vec<SpaceBookmark>) -> Vec<SpaceBookmark> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for item in raw {
        let norm = normalize_space_bookmark_path(&item.path);
        if norm.is_empty() || !seen.insert(norm.clone()) {
            continue;
        }
        let label = if item.label.trim().is_empty() {
            norm.clone()
        } else {
            item.label.trim().to_string()
        };
        out.push(SpaceBookmark { label, path: norm });
        if out.len() >= MAX_SPACE_BOOKMARKS {
            break;
        }
    }
    out
}

/// 从指定路径加载自定义目录书签列表（拒绝软链与畸形 JSON）。
pub fn load_space_bookmarks_from(path: &Path) -> Vec<SpaceBookmark> {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Vec::new();
    };
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > MAX_BOOKMARKS_FILE_BYTES {
        return Vec::new();
    }
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Vec<SpaceBookmark>>(&raw) else {
        return Vec::new();
    };
    sanitize_loaded_bookmarks(parsed)
}

/// 从 `~/.appcycle/space_bookmarks.json` 加载自定义目录书签。
pub fn load_space_bookmarks() -> Vec<SpaceBookmark> {
    let Some(path) = space_bookmarks_path() else {
        return Vec::new();
    };
    load_space_bookmarks_from(&path)
}

/// 原子写入自定义目录书签到指定路径（严格 `0o600` 权限与拒软链）。
pub fn save_space_bookmarks_to(path: &Path, bookmarks: &[SpaceBookmark]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        if let Ok(meta) = std::fs::symlink_metadata(parent) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(pick(
                    "书签配置目录无效或为符号链接",
                    "Bookmark config directory is invalid or a symbolic link",
                )
                .into());
            }
        } else {
            std::fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "{}: {}",
                    pick("创建书签目录失败", "Failed to create bookmark directory"),
                    e
                )
            })?;
        }
    }
    let sanitized = sanitize_loaded_bookmarks(bookmarks.to_vec());
    let json = serde_json::to_string_pretty(&sanitized).map_err(|e| {
        format!(
            "{}: {}",
            pick("序列化书签失败", "Failed to serialize bookmarks"),
            e
        )
    })?;
    write_file_atomic_nofollow(path, json.as_bytes(), 0o600)
}

/// 保存自定义目录书签到 `~/.appcycle/space_bookmarks.json`。
pub fn save_space_bookmarks(bookmarks: &[SpaceBookmark]) -> Result<(), String> {
    let path = space_bookmarks_path()
        .ok_or_else(|| pick("无法定位用户主目录", "Unable to locate home directory").to_string())?;
    save_space_bookmarks_to(&path, bookmarks)
}

/// 向书签列表新增目录（自动规范化、去重、校验真实目录与上限 8 条）。
/// 返回 `Ok(true)` 表示新增成功，`Ok(false)` 表示已在列表中。
pub fn add_space_bookmark(
    bookmarks: &mut Vec<SpaceBookmark>,
    raw_dir: &str,
) -> Result<bool, String> {
    let trimmed = raw_dir.trim();
    if trimmed.is_empty()
        || Path::new(trimmed)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(pick("无效的目录路径", "Invalid directory path").into());
    }
    let norm = normalize_space_bookmark_path(trimmed);
    if norm.is_empty() {
        return Err(pick("无效的目录路径", "Invalid directory path").into());
    }
    let expanded = expand_home(&norm);
    if !expanded.is_dir() {
        return Err(pick(
            "目录不存在或无法访问",
            "Directory does not exist or is inaccessible",
        )
        .into());
    }
    if bookmarks
        .iter()
        .any(|bm| normalize_space_bookmark_path(&bm.path) == norm)
    {
        return Ok(false);
    }
    if bookmarks.len() >= MAX_SPACE_BOOKMARKS {
        return Err(pick(
            "最多支持收藏 8 个常用目录，请先移除旧书签",
            "Up to 8 folder bookmarks are supported; remove one first",
        )
        .into());
    }
    bookmarks.push(SpaceBookmark {
        label: norm.clone(),
        path: norm,
    });
    Ok(true)
}

/// 从书签列表中按规范化路径移除对应项，返回是否有项被移除。
pub fn remove_space_bookmark(bookmarks: &mut Vec<SpaceBookmark>, dir: &str) -> bool {
    let norm = normalize_space_bookmark_path(dir);
    if norm.is_empty() {
        return false;
    }
    let before = bookmarks.len();
    bookmarks.retain(|bm| normalize_space_bookmark_path(&bm.path) != norm);
    bookmarks.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(name: &str, path: &str, size_bytes: u64, protected: bool) -> SpaceEntry {
        SpaceEntry {
            name: name.into(),
            path: path.into(),
            is_dir: true,
            size_bytes,
            ratio: 0.25,
            protected,
            color: 0x2563eb,
        }
    }

    #[test]
    fn visible_batch_filters_before_cutoff_and_seals_the_confirmed_request() {
        let mut entries = Vec::new();
        for i in 0..60 {
            entries.push(mk_entry("dir", &format!("~/Projects/{i}"), 100, false));
        }
        let mut file = mk_entry("a", "~/Projects/a.txt", 33, false);
        file.is_dir = false;
        entries.push(file.clone());
        let mut other = file.clone();
        other.path = "~/Projects/b.txt".into();
        entries.push(other.clone());
        let mut snap = SpaceSnapshot {
            root_path: "~/Projects".into(),
            entries,
            ..Default::default()
        };
        let selected = HashSet::from(["~/Projects/0".into(), file.path.clone()]);
        let all = SpaceBatchRequest::new(&snap, &selected, SpaceEntryFilter::All, true);
        assert_eq!(all.plan.targets, vec![("~/Projects/0".to_string(), 100)]);
        let files = SpaceBatchRequest::new(&snap, &selected, SpaceEntryFilter::FilesOnly, true);
        assert_eq!(files.plan.targets, vec![(file.path.clone(), 33)]);
        assert_eq!(files.plan.total_bytes, 33);
        assert_ne!(all, files);
        let only_file = HashSet::from([file.path.clone()]);
        let ready = |filter, trash| SpaceBatchRequest::new(&snap, &only_file, filter, trash);
        assert_eq!(files, ready(SpaceEntryFilter::FilesOnly, true));
        assert_ne!(files, ready(SpaceEntryFilter::FilesOnly, false));
        assert_ne!(
            all,
            SpaceBatchRequest::new(&snap, &selected, SpaceEntryFilter::DirsOnly, true)
        );
        let changed = HashSet::from([other.path]);
        let replaced = SpaceBatchRequest::new(&snap, &changed, SpaceEntryFilter::FilesOnly, true);
        assert_eq!(files.plan.total_bytes, replaced.plan.total_bytes);
        assert_ne!(files, replaced);
        snap.entries[60].protected = true;
        let blocked = SpaceBatchRequest::new(&snap, &selected, SpaceEntryFilter::FilesOnly, true);
        assert!(blocked.plan.targets.is_empty());
        assert_eq!(blocked.plan.skipped_protected, 1);
    }

    #[test]
    fn plan_space_batch_delete_filters_protected_missing_and_sums_bytes() {
        let mut selected = HashSet::new();
        selected.insert("~/Downloads/build-cache".into());
        selected.insert("~/Downloads/old.dmg".into());
        selected.insert("~/.ssh".into());
        selected.insert("/System".into());
        selected.insert("~/Downloads/not-in-snapshot".into());

        let entries = vec![
            mk_entry("build-cache", "~/Downloads/build-cache", 1_500, false),
            mk_entry("old.dmg", "~/Downloads/old.dmg", 2_500, false),
            mk_entry(".ssh", "~/.ssh", 9_999, false),
            mk_entry("System", "/System", 8_888, true),
            mk_entry("unselected", "~/Downloads/keep", 4_000, false),
        ];

        let plan = plan_space_batch_delete(&entries, &selected);
        assert_eq!(plan.skipped_protected, 2);
        assert_eq!(plan.total_bytes, 4_000);
        assert_eq!(
            plan.targets,
            vec![
                ("~/Downloads/build-cache".to_string(), 1_500),
                ("~/Downloads/old.dmg".to_string(), 2_500),
            ]
        );
    }

    #[test]
    fn delete_space_entries_batch_deletes_valid_and_collects_failures() {
        use std::os::unix::fs::symlink;

        let base = crate::update_verify::create_secure_temp_dir("appcycle-space-batch")
            .expect("create temp dir");
        let dir_a = base.join("cache-a");
        let file_b = base.join("dump.bin");
        let sym_target = base.join("real-keep");
        let sym_path = base.join("bad-link");

        std::fs::create_dir_all(&dir_a).expect("mkdir a");
        std::fs::write(dir_a.join("a.txt"), "hello").expect("write a");
        std::fs::write(&file_b, "world").expect("write b");
        std::fs::write(&sym_target, "keep").expect("write target");
        symlink(&sym_target, &sym_path).expect("symlink");

        let missing = base.join("missing-item");
        let targets = vec![
            (dir_a.to_string_lossy().to_string(), 100),
            (missing.to_string_lossy().to_string(), 200),
            (sym_path.to_string_lossy().to_string(), 300),
            (file_b.to_string_lossy().to_string(), 400),
        ];

        let report = delete_space_entries_batch(&targets, false);
        assert_eq!(report.deleted_count, 2);
        assert_eq!(report.reclaimed_bytes, 500);
        assert_eq!(report.failed.len(), 2);
        assert!(!dir_a.exists());
        assert!(!file_b.exists());
        assert!(sym_target.exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn bookmarks_add_dedup_limit_remove_and_atomic_roundtrip() {
        use std::os::unix::fs::symlink;

        let base = crate::update_verify::create_secure_temp_dir("appcycle-space-bm")
            .expect("create temp dir");
        let mut dirs = Vec::new();
        for i in 0..9 {
            let d = base.join(format!("proj-{i}"));
            std::fs::create_dir_all(&d).expect("mkdir proj");
            dirs.push(d);
        }
        let regular_file = base.join("not-a-dir.txt");
        std::fs::write(&regular_file, "x").expect("write file");

        let mut list = Vec::new();
        assert!(add_space_bookmark(&mut list, "").is_err());
        assert!(add_space_bookmark(&mut list, "../escape").is_err());
        assert!(add_space_bookmark(&mut list, &regular_file.to_string_lossy()).is_err());
        assert!(add_space_bookmark(&mut list, &base.join("missing").to_string_lossy()).is_err());

        let first = dirs[0].to_string_lossy().to_string();
        assert_eq!(
            add_space_bookmark(&mut list, &format!("{first}/")),
            Ok(true)
        );
        // Duplicate with different trailing slash
        assert_eq!(add_space_bookmark(&mut list, &first), Ok(false));
        assert_eq!(list.len(), 1);
        assert!(!list[0].path.ends_with('/'));

        for d in dirs.iter().take(8).skip(1) {
            assert_eq!(
                add_space_bookmark(&mut list, &d.to_string_lossy()),
                Ok(true)
            );
        }
        assert_eq!(list.len(), MAX_SPACE_BOOKMARKS);
        // 9th distinct bookmark hits cap
        assert!(add_space_bookmark(&mut list, &dirs[8].to_string_lossy()).is_err());

        // Atomic save and load round-trip
        let store_path = base.join("cfg").join("space_bookmarks.json");
        save_space_bookmarks_to(&store_path, &list).expect("save bookmarks");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&store_path)
                .expect("meta")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        let loaded = load_space_bookmarks_from(&store_path);
        assert_eq!(loaded, list);

        // Symlink store path must be rejected on both load and save
        let victim = base.join("victim.json");
        std::fs::write(&victim, "[]").expect("write victim");
        let sym_store = base.join("sym_bookmarks.json");
        symlink(&victim, &sym_store).expect("symlink store");
        assert!(save_space_bookmarks_to(&sym_store, &list).is_err());
        assert!(load_space_bookmarks_from(&sym_store).is_empty());

        // Remove works with trailing slash normalization
        assert!(remove_space_bookmark(&mut list, &format!("{first}/")));
        assert!(!remove_space_bookmark(&mut list, &first));
        assert_eq!(list.len(), MAX_SPACE_BOOKMARKS - 1);

        let _ = std::fs::remove_dir_all(&base);
    }
}
