//! 清理项只读目录透视（Peek）与双语 Markdown 审计清单生成（与 GPUI 完全解耦）。

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::fs_utils::{
    allocated_file_bytes, dir_size_bounded, escape_markdown_cell, expand_home, shorten_home,
};
use crate::i18n::{Locale, current_locale, pick, pick_for};
use crate::models::{CleanupItem, CleanupKind, format_size};
use crate::plist_safe::sanitize_terminal_text;

const MAX_PEEK_DIRECT_ENTRIES: usize = 512;
const PEEK_DIR_SIZE_ENTRY_LIMIT: usize = 8_000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CleanupChildEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size_bytes: u64,
    pub share_pct: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CleanupPeekSnapshot {
    pub target_path: String,
    pub exists: bool,
    pub is_dir: bool,
    pub total_bytes: u64,
    pub direct_entries: usize,
    pub file_count: usize,
    pub dir_count: usize,
    pub truncated: bool,
    pub top_children: Vec<CleanupChildEntry>,
}

/// 展开 `~` 并只读透视目标清理路径（严格不跟随符号链接，受直接子项与递归条目上限保护）。
pub fn peek_cleanup_target(
    raw_path: &str,
    max_children: usize,
) -> Result<CleanupPeekSnapshot, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(pick("清理目标路径为空", "Cleanup target path is empty").into());
    }
    let expanded = expand_home(trimmed);
    peek_cleanup_path(&expanded, max_children)
}

/// 对绝对或相对路径执行只读目录透视（供核心逻辑与单元测试直接调用）。
pub fn peek_cleanup_path(path: &Path, max_children: usize) -> Result<CleanupPeekSnapshot, String> {
    let target_path = shorten_home(path);
    let safe_display = sanitize_terminal_text(&target_path);
    let meta = std::fs::symlink_metadata(path).map_err(|err| {
        let loc = current_locale();
        match loc {
            Locale::ZhHans => format!("目标路径不存在或无法访问（{}）：{}", safe_display, err),
            Locale::En => format!(
                "Target path does not exist or is inaccessible ({}): {}",
                safe_display, err
            ),
        }
    })?;

    if meta.file_type().is_symlink() {
        let size_bytes = allocated_file_bytes(&meta);
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&target_path)
            .to_string();
        let mut top_children = Vec::new();
        if max_children > 0 {
            top_children.push(CleanupChildEntry {
                name,
                path: target_path.clone(),
                is_dir: false,
                is_symlink: true,
                size_bytes,
                share_pct: if size_bytes > 0 { 100.0 } else { 0.0 },
            });
        }
        return Ok(CleanupPeekSnapshot {
            target_path,
            exists: true,
            is_dir: false,
            total_bytes: size_bytes,
            direct_entries: 0,
            file_count: 0,
            dir_count: 0,
            truncated: false,
            top_children,
        });
    }

    if !meta.is_dir() {
        let total_bytes = allocated_file_bytes(&meta);
        return Ok(CleanupPeekSnapshot {
            target_path,
            exists: true,
            is_dir: false,
            total_bytes,
            direct_entries: 0,
            file_count: usize::from(meta.is_file()),
            dir_count: 0,
            truncated: false,
            top_children: Vec::new(),
        });
    }

    let entries = std::fs::read_dir(path).map_err(|err| {
        let loc = current_locale();
        match loc {
            Locale::ZhHans => format!("读取目录失败（{}）：{}", safe_display, err),
            Locale::En => format!("Failed to read directory ({}): {}", safe_display, err),
        }
    })?;

    let mut direct_entries = 0usize;
    let mut file_count = 0usize;
    let mut dir_count = 0usize;
    let mut total_bytes = 0u64;
    let mut truncated = false;
    let mut children = Vec::new();

    for entry in entries.flatten() {
        if direct_entries >= MAX_PEEK_DIRECT_ENTRIES {
            truncated = true;
            break;
        }
        let child_path = entry.path();
        let Ok(child_meta) = std::fs::symlink_metadata(&child_path) else {
            continue;
        };
        direct_entries += 1;

        let is_symlink = child_meta.file_type().is_symlink();
        let is_dir = !is_symlink && child_meta.is_dir();
        let size_bytes = if is_symlink {
            allocated_file_bytes(&child_meta)
        } else if is_dir {
            dir_count += 1;
            dir_size_bounded(&child_path, PEEK_DIR_SIZE_ENTRY_LIMIT)
        } else if child_meta.is_file() {
            file_count += 1;
            allocated_file_bytes(&child_meta)
        } else {
            0
        };

        total_bytes = total_bytes.saturating_add(size_bytes);
        children.push(CleanupChildEntry {
            name: entry.file_name().to_string_lossy().to_string(),
            path: shorten_home(&child_path),
            is_dir,
            is_symlink,
            size_bytes,
            share_pct: 0.0,
        });
    }

    children.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.name.cmp(&b.name))
    });

    if total_bytes > 0 {
        for child in &mut children {
            child.share_pct =
                ((child.size_bytes as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32;
        }
    }
    children.truncate(max_children);

    Ok(CleanupPeekSnapshot {
        target_path,
        exists: true,
        is_dir: true,
        total_bytes,
        direct_entries,
        file_count,
        dir_count,
        truncated,
        top_children: children,
    })
}

fn md_cell(raw: &str) -> String {
    escape_markdown_cell(&sanitize_terminal_text(raw))
}

fn kind_sort_rank(kind: CleanupKind) -> usize {
    match kind {
        CleanupKind::Cache => 0,
        CleanupKind::Orphan => 1,
        CleanupKind::Installer => 2,
        CleanupKind::AiModel => 3,
        CleanupKind::Xcode => 4,
        CleanupKind::Container => 5,
    }
}

/// 生成结构化双语 Markdown 清理审计报告（顶部汇总、按分类统计表与按体积降序明细表）。
pub fn format_cleanup_report_markdown(
    items: &[CleanupItem],
    scope_label: &str,
    loc: Locale,
) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 系统清理审计清单\n\n",
        "# AppCycle System Cleanup Audit Report\n\n",
    ));

    let total_count = items.len();
    let total_bytes: u64 = items
        .iter()
        .map(|i| i.size_bytes)
        .fold(0u64, u64::saturating_add);
    let selected_count = items.iter().filter(|i| i.selected).count();
    let selected_bytes: u64 = items
        .iter()
        .filter(|i| i.selected)
        .map(|i| i.size_bytes)
        .fold(0u64, u64::saturating_add);
    let clean_scope = md_cell(scope_label);

    match loc {
        Locale::ZhHans => {
            out.push_str(&format!("- 筛选范围：{clean_scope}\n"));
            out.push_str(&format!(
                "- 清单总项数：{} 项（总可释放：{}）\n",
                total_count,
                format_size(total_bytes)
            ));
            out.push_str(&format!(
                "- 当前已勾选：{} 项（预计释放：{}）\n\n",
                selected_count,
                format_size(selected_bytes)
            ));
        }
        Locale::En => {
            out.push_str(&format!("- Scope: {clean_scope}\n"));
            out.push_str(&format!(
                "- Total items: {} (total reclaimable: {})\n",
                total_count,
                format_size(total_bytes)
            ));
            out.push_str(&format!(
                "- Selected: {} (selected reclaimable: {})\n\n",
                selected_count,
                format_size(selected_bytes)
            ));
        }
    }

    if items.is_empty() {
        out.push_str(pick_for(
            loc,
            "当前筛选范围暂无可清理条目。\n",
            "No cleanup items in the current scope.\n",
        ));
        return out;
    }

    let mut kind_stats: HashMap<usize, (CleanupKind, usize, usize, u64)> = HashMap::new();
    for item in items {
        let entry = kind_stats
            .entry(kind_sort_rank(item.kind))
            .or_insert((item.kind, 0, 0, 0));
        entry.1 += 1;
        if item.selected {
            entry.2 += 1;
        }
        entry.3 = entry.3.saturating_add(item.size_bytes);
    }
    let mut grouped: Vec<(CleanupKind, usize, usize, u64)> = kind_stats.into_values().collect();
    grouped.sort_by(|a, b| {
        b.3.cmp(&a.3)
            .then_with(|| kind_sort_rank(a.0).cmp(&kind_sort_rank(b.0)))
    });

    out.push_str(pick_for(
        loc,
        "## 分类统计\n\n| 分类 | 项数 | 已勾选 | 合计大小 |\n| --- | --- | --- | --- |\n",
        "## Summary by Category\n\n| Category | Items | Selected | Total Size |\n| --- | --- | --- | --- |\n",
    ));
    for (kind, count, sel_count, bytes) in grouped {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            md_cell(kind.label_for(loc)),
            count,
            sel_count,
            format_size(bytes)
        ));
    }

    let mut sorted_items: Vec<&CleanupItem> = items.iter().collect();
    sorted_items.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.id.cmp(&b.id))
    });

    out.push_str(pick_for(
        loc,
        "\n## 清理明细（按体积降序）\n\n| # | 状态 | 名称 | 分类 | 大小 | 时效 | 路径 |\n| --- | --- | --- | --- | --- | --- | --- |\n",
        "\n## Cleanup Items (by Size Desc)\n\n| # | Status | Name | Category | Size | Age | Path |\n| --- | --- | --- | --- | --- | --- | --- |\n",
    ));
    for (idx, item) in sorted_items.iter().enumerate() {
        let status = if item.selected {
            pick_for(loc, "已勾选", "Selected")
        } else {
            pick_for(loc, "未勾选", "Unselected")
        };
        let path_code = md_cell(&item.path).replace('`', "'");
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | `{}` |\n",
            idx + 1,
            status,
            md_cell(&item.name),
            md_cell(item.kind.label_for(loc)),
            format_size(item.size_bytes),
            md_cell(&item.age_label),
            path_code
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct TempGuard(PathBuf);
    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_bytes(path: &Path, len: usize) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(path, vec![b'a'; len]).expect("write test bytes");
    }

    #[test]
    fn peek_cleanup_path_sorts_children_desc_and_computes_share() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-peek-dir").expect("temp");
        let _guard = TempGuard(dir.clone());

        write_bytes(&dir.join("big_dir/payload.bin"), 64 * 1024);
        write_bytes(&dir.join("mid_file.log"), 16 * 1024);
        write_bytes(&dir.join("small_dir/tiny.txt"), 4 * 1024);

        let snap = peek_cleanup_path(&dir, 8).expect("peek dir");
        assert!(snap.exists);
        assert!(snap.is_dir);
        assert_eq!(snap.direct_entries, 3);
        assert_eq!(snap.dir_count, 2);
        assert_eq!(snap.file_count, 1);
        assert!(!snap.truncated);
        assert_eq!(snap.top_children.len(), 3);

        assert_eq!(snap.top_children[0].name, "big_dir");
        assert!(snap.top_children[0].is_dir);
        assert!(!snap.top_children[0].is_symlink);

        assert_eq!(snap.top_children[1].name, "mid_file.log");
        assert!(!snap.top_children[1].is_dir);

        assert_eq!(snap.top_children[2].name, "small_dir");
        assert!(snap.top_children[2].is_dir);

        assert!(snap.top_children[0].size_bytes > snap.top_children[1].size_bytes);
        assert!(snap.top_children[1].size_bytes > snap.top_children[2].size_bytes);

        let share_sum: f32 = snap.top_children.iter().map(|c| c.share_pct).sum();
        assert!((share_sum - 100.0).abs() < 0.2);

        let limited = peek_cleanup_path(&dir, 2).expect("peek dir truncated top");
        assert_eq!(limited.top_children.len(), 2);
        assert_eq!(limited.direct_entries, 3);
    }

    #[test]
    fn peek_cleanup_path_handles_single_file_target() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-peek-file").expect("temp");
        let _guard = TempGuard(dir.clone());

        let file_path = dir.join("installer.dmg");
        write_bytes(&file_path, 32 * 1024);

        let snap = peek_cleanup_path(&file_path, 8).expect("peek file");
        assert!(snap.exists);
        assert!(!snap.is_dir);
        assert_eq!(snap.file_count, 1);
        assert_eq!(snap.dir_count, 0);
        assert_eq!(snap.direct_entries, 0);
        assert!(snap.total_bytes >= 32 * 1024);
        assert!(snap.top_children.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn peek_cleanup_path_never_follows_symlinks() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-peek-sym").expect("temp");
        let _guard = TempGuard(dir.clone());

        let secret_dir = dir.join("secret_target");
        write_bytes(&secret_dir.join("secret_blob.bin"), 64 * 1024);
        let root_link = dir.join("symlink_target");
        std::os::unix::fs::symlink(&secret_dir, &root_link).expect("create symlink");

        let link_snap = peek_cleanup_path(&root_link, 8).expect("peek symlink itself");
        assert!(link_snap.exists);
        assert!(!link_snap.is_dir);
        assert_eq!(link_snap.dir_count, 0);
        assert_eq!(link_snap.top_children.len(), 1);
        assert!(link_snap.top_children[0].is_symlink);
        assert_ne!(link_snap.top_children[0].name, "secret_blob.bin");

        let container_dir = dir.join("container");
        std::fs::create_dir_all(&container_dir).expect("create container");
        write_bytes(&container_dir.join("real.bin"), 16 * 1024);
        std::os::unix::fs::symlink(&secret_dir, container_dir.join("escape_link"))
            .expect("create child symlink");

        let container_snap = peek_cleanup_path(&container_dir, 8).expect("peek dir with symlink");
        assert!(container_snap.is_dir);
        assert_eq!(container_snap.direct_entries, 2);
        assert_eq!(container_snap.dir_count, 0);
        assert_eq!(container_snap.file_count, 1);
        let link_child = container_snap
            .top_children
            .iter()
            .find(|c| c.name == "escape_link")
            .expect("escape_link listed");
        assert!(link_child.is_symlink);
        assert!(!link_child.is_dir);
        assert!(link_child.size_bytes < 64 * 1024);
    }

    #[test]
    fn peek_cleanup_path_errors_for_missing_path() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-peek-miss").expect("temp");
        let _guard = TempGuard(dir.clone());
        let missing = dir.join("does-not-exist");

        let err = peek_cleanup_path(&missing, 8).expect_err("missing path must error");
        assert!(!err.is_empty());
    }

    #[test]
    fn format_cleanup_report_markdown_supports_both_locales_and_escapes_cells() {
        let items = vec![
            CleanupItem {
                id: 1,
                name: "Bad|Name\nLine2\x1b[31m".into(),
                path: "~/Library/Caches/com.foo|bar".into(),
                kind: CleanupKind::Cache,
                size_bytes: 512 * 1024 * 1024,
                age_label: "Today".into(),
                selected: true,
            },
            CleanupItem {
                id: 2,
                name: "Xcode DerivedData".into(),
                path: "~/Library/Developer/Xcode/DerivedData".into(),
                kind: CleanupKind::Xcode,
                size_bytes: 2 * 1024 * 1024 * 1024,
                age_label: "3 days ago".into(),
                selected: false,
            },
        ];

        let zh = format_cleanup_report_markdown(&items, "全部 | 清理项\n测试", Locale::ZhHans);
        assert!(zh.contains("# AppCycle 系统清理审计清单"));
        assert!(zh.contains("筛选范围：全部 \\| 清理项 测试"));
        assert!(zh.contains("清单总项数：2 项（总可释放：2.50 GB）"));
        assert!(zh.contains("当前已勾选：1 项（预计释放：512.0 MB）"));
        assert!(zh.contains("## 分类统计"));
        assert!(zh.contains("## 清理明细（按体积降序）"));
        assert!(zh.contains("Bad\\|Name Line2"));
        assert!(!zh.contains('\x1b'));

        let xcode_pos = zh.find("Xcode DerivedData").expect("xcode row");
        let cache_pos = zh.find("Bad\\|Name Line2").expect("cache row");
        assert!(xcode_pos < cache_pos);

        let en = format_cleanup_report_markdown(&items, "All Items", Locale::En);
        assert!(en.contains("# AppCycle System Cleanup Audit Report"));
        assert!(en.contains("- Scope: All Items"));
        assert!(en.contains("- Total items: 2 (total reclaimable: 2.50 GB)"));
        assert!(en.contains("- Selected: 1 (selected reclaimable: 512.0 MB)"));
        assert!(en.contains("## Summary by Category"));
        assert!(en.contains("## Cleanup Items (by Size Desc)"));
        assert!(en.contains("| 1 | Unselected | Xcode DerivedData |"));
        assert!(en.contains("| 2 | Selected | Bad\\|Name Line2 |"));

        let empty_zh = format_cleanup_report_markdown(&[], "全部", Locale::ZhHans);
        assert!(empty_zh.contains("当前筛选范围暂无可清理条目。"));
    }
}
