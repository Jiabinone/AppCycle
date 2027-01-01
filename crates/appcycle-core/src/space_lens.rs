use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

pub mod batch_ops;
pub mod breakdown;

pub use batch_ops::{
    MAX_SPACE_BOOKMARKS, SpaceBatchDeleteReport, SpaceBatchPlan, SpaceBookmark, add_space_bookmark,
    delete_space_entries_batch, load_space_bookmarks, load_space_bookmarks_from,
    normalize_space_bookmark_path, plan_space_batch_delete, remove_space_bookmark,
    save_space_bookmarks, save_space_bookmarks_to, space_bookmarks_path,
};
pub use breakdown::{
    SpaceBreakdown, SpaceCategory, SpaceCategoryBucket, SpaceEntryFilter, SpaceTopFile,
    analyze_space_breakdown, filter_space_entries, scan_dir_top_files,
};

use crate::fs_utils::{
    allocated_file_bytes, compact_local_timestamp_now, dir_size_bounded, escape_markdown_cell,
    expand_home, home_dir, shorten_home, write_unique_export,
};
use crate::i18n::{Locale, pick_for};
use crate::trash::{is_protected_path, move_to_trash, remove_permanently};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub ratio: f32,
    pub protected: bool,
    pub color: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SpaceSnapshot {
    pub root_path: String,
    pub root_label: String,
    pub total_bytes: u64,
    pub entries: Vec<SpaceEntry>,
}

const TREEMAP_PALETTE: &[u32] = &[
    0x2563eb, 0x0ea5e9, 0x8b5cf6, 0x10b981, 0xf59e0b, 0xec4899, 0x06b6d4, 0xf97316, 0x6366f1,
    0x14b8a6,
];

/// 返回空间透视快捷入口目录列表（自动过滤不存在的路径）。
pub fn preset_space_roots() -> Vec<(String, String)> {
    let mut roots = Vec::new();
    if let Some(home) = home_dir() {
        let items = [
            (crate::i18n::pick("主目录 ~", "Home ~"), home.clone()),
            (
                crate::i18n::pick("下载 Downloads", "Downloads"),
                home.join("Downloads"),
            ),
            (
                crate::i18n::pick("资源库 ~/Library", "Library ~/Library"),
                home.join("Library"),
            ),
            (
                crate::i18n::pick("文稿 Documents", "Documents"),
                home.join("Documents"),
            ),
        ];
        for (label, p) in items {
            if p.is_dir() {
                roots.push((label.to_string(), shorten_home(&p)));
            }
        }
    }
    if Path::new("/Applications").is_dir() {
        roots.push((
            crate::i18n::pick("应用程序 /Applications", "Applications /Applications").into(),
            "/Applications".into(),
        ));
    }
    roots
}

/// 保护系统关键目录及用户高敏隐私目录（Keychains / Mail / Messages / 浏览器配置 / .ssh / .gnupg / .aws / .kube 等）。
pub fn is_space_protected_path(path: &Path) -> bool {
    if is_protected_path(path) {
        return true;
    }
    let Some(home) = home_dir() else {
        return false;
    };
    let mut candidate_paths = vec![
        path.to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string(),
    ];
    if let Ok(canon) = path.canonicalize() {
        let c_low = canon
            .to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string();
        if !candidate_paths.contains(&c_low) {
            candidate_paths.push(c_low);
        }
    }
    let mut home_roots = vec![
        home.to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string(),
    ];
    if let Ok(h_canon) = home.canonicalize() {
        let hc_low = h_canon
            .to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string();
        if !home_roots.contains(&hc_low) {
            home_roots.push(hc_low);
        }
    }
    const SENSITIVE_REL: &[&str] = &[
        "library/keychains",
        "library/mail",
        "library/messages",
        "library/accounts",
        "library/cookies",
        "library/safari",
        "library/application support/com.apple.tcc",
        "library/application support/com.appcycle.desktop",
        "library/application support/google/chrome",
        "library/application support/microsoft edge",
        "library/application support/bravesoftware",
        "library/application support/arc",
        "library/caches/ac_r",
        ".ssh",
        ".gnupg",
        ".aws",
        ".kube",
        ".config/appcycle",
    ];
    candidate_paths.iter().any(|low| {
        home_roots.iter().any(|h_low| {
            SENSITIVE_REL.iter().any(|rel| {
                let target = format!("{}/{}", h_low, rel);
                low == &target || low.starts_with(&format!("{}/", target))
            })
        })
    })
}

/// 并行统计指定目录下直接子项的真实磁盘占用（基于 `st_blocks * 512`），供 GPUI 空间透视渲染。
pub fn scan_space_directory(root_spec: &str) -> Result<SpaceSnapshot, String> {
    let root = expand_home(root_spec);
    if !root.is_dir() {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("目录不存在或无法访问：{}", root_spec),
            crate::i18n::Locale::En => {
                format!("Directory does not exist or is inaccessible: {}", root_spec)
            }
        });
    }
    let read_dir = std::fs::read_dir(&root).map_err(|e| match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!("读取目录失败：{}", e),
        crate::i18n::Locale::En => format!("Failed to read directory: {}", e),
    })?;
    let mut children: Vec<(String, PathBuf, bool)> = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.is_empty() {
            continue;
        }
        children.push((name, path, meta.is_dir()));
    }

    // 最多 6 路并发统计，避免在 ~/Library 等大目录下串行阻塞
    let workers = 6usize;
    let chunk_size = (children.len() / workers).max(1);
    let mut entries: Vec<SpaceEntry> = std::thread::scope(|s| {
        let mut handles = Vec::new();
        for chunk in children.chunks(chunk_size) {
            handles.push(s.spawn(move || {
                let mut local = Vec::new();
                for (name, path, is_dir) in chunk {
                    let size_bytes = if *is_dir {
                        dir_size_bounded(path, 60_000)
                    } else {
                        std::fs::symlink_metadata(path)
                            .map(|m| allocated_file_bytes(&m))
                            .unwrap_or(0)
                    };
                    if size_bytes == 0 {
                        continue;
                    }
                    let protected = is_space_protected_path(path);
                    local.push(SpaceEntry {
                        name: name.clone(),
                        path: shorten_home(path),
                        is_dir: *is_dir,
                        size_bytes,
                        ratio: 0.0,
                        protected,
                        color: 0x2563eb,
                    });
                }
                local
            }));
        }
        let mut all = Vec::new();
        for h in handles {
            if let Ok(part) = h.join() {
                all.extend(part);
            }
        }
        all
    });

    entries.sort_by_key(|e| std::cmp::Reverse(e.size_bytes));
    let total_bytes: u64 = entries.iter().map(|e| e.size_bytes).sum();
    let denom = total_bytes.max(1) as f64;
    for (idx, item) in entries.iter_mut().enumerate() {
        item.ratio = (item.size_bytes as f64 / denom) as f32;
        item.color = TREEMAP_PALETTE[idx % TREEMAP_PALETTE.len()];
    }

    Ok(SpaceSnapshot {
        root_path: shorten_home(&root),
        root_label: root
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "/".into()),
        total_bytes,
        entries,
    })
}

/// 解析当前空间透视根目录的上一级路径（根目录 `/` 或空路径返回 `None`），返回经 `shorten_home` 缩短的字符串。
pub fn parent_space_root(current_root: &str) -> Option<String> {
    let trimmed = current_root.trim();
    if trimmed.is_empty() {
        return None;
    }
    let full = expand_home(trimmed);
    full.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(shorten_home)
}

/// 返回空间透视的面包屑路径段 `Vec<(显示名, 路径)>`。
pub fn space_breadcrumbs(root_spec: &str) -> Vec<(String, String)> {
    let full = expand_home(root_spec);
    let home = home_dir();
    let mut crumbs = Vec::new();

    if let Some(ref h) = home
        && let Ok(rel) = full.strip_prefix(h)
    {
        crumbs.push(("~".to_string(), "~".to_string()));
        let mut acc = h.clone();
        for comp in rel.components() {
            let seg = comp.as_os_str().to_string_lossy().to_string();
            acc.push(&seg);
            crumbs.push((seg, shorten_home(&acc)));
        }
        return crumbs;
    }

    let mut acc = PathBuf::new();
    for comp in full.components() {
        acc.push(comp.as_os_str());
        let seg = comp.as_os_str().to_string_lossy().to_string();
        crumbs.push((seg, acc.to_string_lossy().to_string()));
    }
    crumbs
}

/// 在空间透视中安全移除选中目录或文件（严格受 `is_protected_path` 与拒软链保护）。
pub fn delete_space_entry(path_spec: &str, use_trash: bool) -> Result<(), String> {
    if path_spec.trim().is_empty()
        || Path::new(path_spec)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(crate::i18n::pick("无效路径", "Invalid path").into());
    }
    let full = expand_home(path_spec);
    let meta =
        std::fs::symlink_metadata(&full).map_err(|e| match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("无法访问目标：{}", e),
            crate::i18n::Locale::En => format!("Unable to access target: {}", e),
        })?;
    if meta.file_type().is_symlink() {
        return Err(
            crate::i18n::pick("拒绝删除符号链接", "Refusing to delete symbolic link").into(),
        );
    }
    if is_space_protected_path(&full) {
        return Err(crate::i18n::pick(
            "目标属于受保护的系统或敏感隐私目录，已拒绝删除",
            "Target is a protected system or sensitive privacy directory; deletion denied",
        )
        .into());
    }
    let canon = full
        .canonicalize()
        .map_err(|e| match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("规范化路径失败：{}", e),
            crate::i18n::Locale::En => format!("Failed to canonicalize path: {}", e),
        })?;
    if is_space_protected_path(&canon) {
        return Err(crate::i18n::pick(
            "规范化路径命中受保护目录，已拒绝删除",
            "Resolved path points to a protected directory; deletion denied",
        )
        .into());
    }
    let canon_str = canon.to_string_lossy().to_string();
    if use_trash {
        move_to_trash(&canon_str)
    } else {
        remove_permanently(&canon_str)
    }
}

/// 生成规范的双语 Markdown 目录占用报告（含目录路径、物理总占用、条目总数及 Top 50 子项表）。
pub fn format_space_snapshot_markdown(snapshot: &SpaceSnapshot, loc: Locale) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 空间透视目录占用报告\n\n",
        "# AppCycle Space Lens Disk Usage Report\n\n",
    ));
    let root_display = escape_markdown_cell(&snapshot.root_path);
    let total_display = crate::format_size(snapshot.total_bytes);
    let total_items = snapshot.entries.len();
    match loc {
        Locale::ZhHans => {
            out.push_str(&format!(
                "- 目录路径：`{root_display}`\n- 物理总占用：{total_display}\n- 条目总数：{total_items}\n\n"
            ));
        }
        Locale::En => {
            out.push_str(&format!(
                "- Directory: `{root_display}`\n- Total physical size: {total_display}\n- Total items: {total_items}\n\n"
            ));
        }
    }
    if snapshot.entries.is_empty() {
        out.push_str(pick_for(
            loc,
            "当前目录下暂无非空子项。\n",
            "No non-empty items in this directory.\n",
        ));
        return out;
    }

    out.push_str(pick_for(
        loc,
        "| # | 名称 | 类型 | 物理大小 | 占比 |\n| --- | --- | --- | --- | --- |\n",
        "| # | Name | Type | Physical Size | Share |\n| --- | --- | --- | --- | --- |\n",
    ));
    for (idx, entry) in snapshot.entries.iter().take(50).enumerate() {
        let kind = if entry.is_dir {
            pick_for(loc, "目录", "Folder")
        } else {
            pick_for(loc, "文件", "File")
        };
        let pct = if snapshot.total_bytes > 0 {
            (entry.size_bytes as f64 / snapshot.total_bytes as f64) * 100.0
        } else {
            (entry.ratio as f64).clamp(0.0, 1.0) * 100.0
        };
        out.push_str(&format!(
            "| {} | {} | {} | {} | {:.1}% |\n",
            idx + 1,
            escape_markdown_cell(&entry.name),
            kind,
            crate::format_size(entry.size_bytes),
            pct,
        ));
    }
    out
}

fn export_space_snapshot_markdown_to_dir_at(
    snapshot: &SpaceSnapshot,
    dir: &Path,
    loc: Locale,
    stamp: &str,
) -> Result<PathBuf, String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            format!(
                "{}: {}",
                pick_for(loc, "创建导出目录失败", "Failed to create export directory"),
                e
            )
        })?;
        let meta = std::fs::symlink_metadata(dir).map_err(|e| {
            format!(
                "{}: {}",
                pick_for(
                    loc,
                    "校验导出目录失败",
                    "Failed to inspect export directory"
                ),
                e
            )
        })?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    }
    let content = format_space_snapshot_markdown(snapshot, loc);
    let stem = format!("AppCycle-SpaceLens-{stamp}");
    write_unique_export(dir, &stem, "md", content.as_bytes())
}

/// 将空间透视 Markdown 清单原子导出至指定目录（`0o600` 权限，拒绝符号链接）。
pub fn export_space_snapshot_markdown_to_dir(
    snapshot: &SpaceSnapshot,
    dir: &Path,
    loc: Locale,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp_now();
    export_space_snapshot_markdown_to_dir_at(snapshot, dir, loc, &stamp)
}

/// 将空间透视 Markdown 清单导出至用户 `~/Downloads` 目录。
pub fn export_space_snapshot_markdown(
    snapshot: &SpaceSnapshot,
    loc: Locale,
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| crate::i18n_core::err_no_home_dir(loc))?;
    export_space_snapshot_markdown_to_dir(snapshot, &downloads, loc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_space_root_resolves_home_absolute_root_and_empty_paths() {
        assert_eq!(parent_space_root("~/Downloads").as_deref(), Some("~"));
        assert_eq!(parent_space_root("~/Downloads/").as_deref(), Some("~"));
        assert_eq!(parent_space_root("/Applications").as_deref(), Some("/"));
        assert_eq!(parent_space_root("/"), None);
        assert_eq!(parent_space_root(""), None);
        assert_eq!(parent_space_root("   "), None);
        if let Some(home) = home_dir()
            && let Some(home_parent) = home.parent()
        {
            assert_eq!(parent_space_root("~"), Some(shorten_home(home_parent)));
        }
    }

    #[test]
    fn format_space_snapshot_markdown_renders_bilingual_table_and_empty_state() {
        let empty = SpaceSnapshot {
            root_path: "~/EmptyDir".into(),
            root_label: "EmptyDir".into(),
            total_bytes: 0,
            entries: Vec::new(),
        };
        let zh_empty = format_space_snapshot_markdown(&empty, crate::i18n::Locale::ZhHans);
        assert!(zh_empty.contains("~/EmptyDir"));
        assert!(zh_empty.contains("0 B"));
        assert!(zh_empty.contains("条目总数：0"));
        assert!(zh_empty.contains("暂无"));
        assert!(!zh_empty.contains("| # | 名称 |"));

        let en_empty = format_space_snapshot_markdown(&empty, crate::i18n::Locale::En);
        assert!(en_empty.contains("~/EmptyDir"));
        assert!(en_empty.contains("Total items: 0"));
        assert!(!en_empty.contains("| # | Name |"));

        let mut entries = Vec::new();
        for i in 0..55 {
            entries.push(SpaceEntry {
                name: if i == 0 {
                    "cache|dir".into()
                } else {
                    format!("item-{i:02}")
                },
                path: format!("~/Downloads/item-{i:02}"),
                is_dir: i % 2 == 0,
                size_bytes: if i == 0 { 500 } else { 10 },
                ratio: if i == 0 { 0.5 } else { 0.01 },
                protected: i == 1,
                color: 0x2563eb,
            });
        }
        let snap = SpaceSnapshot {
            root_path: "~/Downloads".into(),
            root_label: "Downloads".into(),
            total_bytes: 1000,
            entries,
        };

        let zh = format_space_snapshot_markdown(&snap, crate::i18n::Locale::ZhHans);
        assert!(zh.contains("| # | 名称 | 类型 | 物理大小 | 占比 |"));
        assert!(zh.contains("| 1 | cache\\|dir | 目录 | 500 B | 50.0% |"));
        assert!(zh.contains("| 2 | item-01 | 文件 | 10 B | 1.0% |"));
        assert!(zh.contains("条目总数：55"));
        assert!(zh.contains("| 50 |"));
        assert!(!zh.contains("| 51 |"));

        let en = format_space_snapshot_markdown(&snap, crate::i18n::Locale::En);
        assert!(en.contains("| # | Name | Type | Physical Size | Share |"));
        assert!(en.contains("| 1 | cache\\|dir | Folder | 500 B | 50.0% |"));
        assert!(en.contains("| 2 | item-01 | File | 10 B | 1.0% |"));
        assert!(en.contains("Total items: 55"));
        assert!(en.contains("| 50 |"));
        assert!(!en.contains("| 51 |"));
    }

    #[test]
    fn export_space_snapshot_markdown_to_dir_round_trips_and_rejects_symlinks() {
        use std::os::unix::fs::symlink;

        let base = crate::update_verify::create_secure_temp_dir("appcycle-space-export")
            .expect("create temp dir");
        let export_dir = base.join("out");
        let snap = SpaceSnapshot {
            root_path: "~/Downloads".into(),
            root_label: "Downloads".into(),
            total_bytes: 2048,
            entries: vec![SpaceEntry {
                name: "archive.zip".into(),
                path: "~/Downloads/archive.zip".into(),
                is_dir: false,
                size_bytes: 2048,
                ratio: 1.0,
                protected: false,
                color: 0x2563eb,
            }],
        };

        let out_path = export_space_snapshot_markdown_to_dir(&snap, &export_dir, Locale::ZhHans)
            .expect("export markdown to dir");
        let fname = out_path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("filename");
        assert!(fname.starts_with("AppCycle-SpaceLens-"));
        assert!(fname.ends_with(".md"));
        assert_eq!(fname.len(), "AppCycle-SpaceLens-YYYYMMDD-HHMMSS.md".len());
        let content = std::fs::read_to_string(&out_path).expect("read exported markdown");
        assert!(content.contains("archive.zip"));
        assert!(content.contains("100.0%"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&out_path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Reject symlink directory
        let real_dir = base.join("real-dir");
        std::fs::create_dir_all(&real_dir).expect("create real dir");
        let sym_dir = base.join("sym-dir");
        symlink(&real_dir, &sym_dir).expect("create symlink dir");
        assert!(export_space_snapshot_markdown_to_dir(&snap, &sym_dir, Locale::En).is_err());

        // Existing symlink target file is skipped to -2.md without touching victim
        let target_file = base.join("victim.md");
        std::fs::write(&target_file, "untouched").expect("write victim");
        let sym_file = export_dir.join("AppCycle-SpaceLens-20261231-120000.md");
        symlink(&target_file, &sym_file).expect("create symlink file");
        let dedup_path = export_space_snapshot_markdown_to_dir_at(
            &snap,
            &export_dir,
            Locale::En,
            "20261231-120000",
        )
        .expect("export skips symlink and writes -2.md");
        assert_eq!(
            dedup_path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-SpaceLens-20261231-120000-2.md")
        );
        assert_eq!(
            std::fs::read_to_string(&target_file).expect("read victim"),
            "untouched"
        );

        // Same-second repeated export creates -2.md without overwriting first file
        let first_path = export_space_snapshot_markdown_to_dir_at(
            &snap,
            &export_dir,
            Locale::ZhHans,
            "20261231-120001",
        )
        .expect("first export");
        assert_eq!(
            first_path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-SpaceLens-20261231-120001.md")
        );
        let second_snap = SpaceSnapshot {
            root_path: "~/Documents".into(),
            root_label: "Documents".into(),
            total_bytes: 512,
            entries: Vec::new(),
        };
        let second_path = export_space_snapshot_markdown_to_dir_at(
            &second_snap,
            &export_dir,
            Locale::En,
            "20261231-120001",
        )
        .expect("second same-second export");
        assert_eq!(
            second_path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-SpaceLens-20261231-120001-2.md")
        );
        assert!(
            std::fs::read_to_string(&first_path)
                .expect("read first")
                .contains("archive.zip")
        );
        assert!(
            std::fs::read_to_string(&second_path)
                .expect("read second")
                .contains("~/Documents")
        );

        let export = |loc| {
            export_space_snapshot_markdown_to_dir_at(&snap, &export_dir, loc, "20270101-020304")
        };
        let (zh, en) = std::thread::scope(|scope| {
            let other = scope.spawn(|| export(Locale::ZhHans));
            let en = export(Locale::En).expect("English");
            (other.join().expect("thread").expect("Chinese"), en)
        });
        assert_ne!(zh, en);
        for (path, loc) in [(zh, Locale::ZhHans), (en, Locale::En)] {
            assert_eq!(
                std::fs::read_to_string(path).expect("read"),
                format_space_snapshot_markdown(&snap, loc)
            );
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
