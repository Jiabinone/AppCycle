use crate::i18n::{Locale, pick_for};

fn english_counts(groups: usize, copies: usize) -> (&'static str, &'static str) {
    let group = if groups == 1 { "group" } else { "groups" };
    let copy = if copies == 1 { "copy" } else { "copies" };
    (group, copy)
}

pub fn duplicate_summary(loc: Locale, groups: usize, copies: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{groups} 组重复文件 · {copies} 个冗余副本 · 可释放 {size}"),
        Locale::En => {
            let (group, copy) = english_counts(groups, copies);
            format!("{groups} {group} · {copies} extra {copy} · {size} reclaimable")
        }
    }
}

pub fn duplicate_selection(loc: Locale, groups: usize, copies: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已勾选 {groups} 组共 {copies} 个可见副本，预计可释放 {size}"),
        Locale::En => {
            let (group, copy) = english_counts(groups, copies);
            format!("Selected {copies} {copy} in {groups} {group} · {size} reclaimable")
        }
    }
}

pub fn confirm_remove(
    loc: Locale,
    count: usize,
    size_label: &str,
    use_trash: bool,
) -> (String, String, &'static str, bool) {
    let title = match loc {
        Locale::ZhHans => format!("确认移除 {count} 个大文件（{size_label}）？"),
        Locale::En if count == 1 => format!("Remove 1 large file ({size_label})?"),
        Locale::En => format!("Remove {count} large files ({size_label})?"),
    };
    let desc = if use_trash {
        pick_for(
            loc,
            "选中文件将移入废纸篓，可随时还原。",
            "You can restore the selection from the Trash.",
        )
        .into()
    } else {
        pick_for(
            loc,
            "选中文件将跳过废纸篓，永久删除后无法恢复。",
            "This skips the Trash. Permanent deletion cannot be undone.",
        )
        .into()
    };
    (
        title,
        desc,
        if use_trash {
            pick_for(loc, "移入废纸篓", "Move to Trash")
        } else {
            pick_for(loc, "永久删除", "Delete Permanently")
        },
        !use_trash,
    )
}

pub fn header_title(
    loc: Locale,
    count: usize,
    total_size: &str,
    loading: bool,
    custom_root: Option<&str>,
) -> String {
    if loading {
        return if custom_root.is_some() {
            pick_for(
                loc,
                "正在扫描所选目录中的大文件与 AI 模型权重…",
                "Scanning selected folder for large files and AI models…",
            )
            .into()
        } else {
            pick_for(
                loc,
                "正在扫描个人目录中的大文件与陈旧文件…",
                "Scanning personal folders for large and old files…",
            )
            .into()
        };
    }
    match loc {
        Locale::ZhHans => format!("发现 {count} 个大文件 · 共占 {total_size}"),
        Locale::En if count == 1 => format!("1 large file · {total_size} on disk"),
        Locale::En => format!("{count} large files · {total_size} on disk"),
    }
}

pub fn header_hint(loc: Locale, truncated: bool, custom_root: Option<&str>) -> &'static str {
    if truncated {
        pick_for(
            loc,
            "最多显示 200 项，硬链接只计一次占用。",
            "Up to 200 results. Hard links count once toward disk usage.",
        )
    } else if custom_root.is_some() {
        pick_for(
            loc,
            "仅扫描所选目录，硬链接只计一次占用。",
            "Selected folder only. Hard links count once toward disk usage.",
        )
    } else {
        pick_for(
            loc,
            "扫描下载、桌面、文稿与媒体目录，硬链接只计一次占用。",
            "Personal folders. Hard links count once toward disk usage.",
        )
    }
}

pub fn btn_choose_folder(loc: Locale) -> &'static str {
    pick_for(loc, "选择目录…", "Choose Folder…")
}

pub fn btn_default_folders(loc: Locale) -> &'static str {
    pick_for(loc, "恢复默认目录", "Default Folders")
}

pub fn custom_root_label(loc: Locale, root: &str) -> String {
    match loc {
        Locale::ZhHans => format!("自定义目录：{root}"),
        Locale::En => format!("Folder: {root}"),
    }
}

pub fn btn_copy_md(loc: Locale) -> &'static str {
    pick_for(loc, "复制 Markdown", "Copy MD")
}

pub fn btn_export_md(loc: Locale) -> &'static str {
    pick_for(loc, "导出 Markdown", "Export MD")
}

pub fn pick_folder_prompt(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选择要扫描大文件或 AI 模型的目录",
        "Choose a folder to scan for large files or AI models",
    )
}

pub fn threshold_label(loc: Locale) -> &'static str {
    pick_for(loc, "体积阈值", "Threshold")
}

pub fn sort_label(loc: Locale) -> &'static str {
    pick_for(loc, "排序", "Sort")
}

pub fn sort_by_size(loc: Locale) -> &'static str {
    pick_for(loc, "按体积", "By Size")
}

pub fn sort_by_age(loc: Locale) -> &'static str {
    pick_for(loc, "按陈旧度", "By Age")
}

pub fn btn_rescan(loc: Locale, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "扫描中…", "Scanning…")
    } else {
        pick_for(loc, "重新扫描", "Rescan")
    }
}

pub fn btn_select_visible(loc: Locale, all_selected: bool) -> &'static str {
    if all_selected {
        pick_for(loc, "取消选择", "Clear")
    } else {
        pick_for(loc, "全选可见", "Select Visible")
    }
}

pub fn btn_remove(loc: Locale, removing: bool, count: usize, size_label: &str) -> String {
    if removing {
        return pick_for(loc, "移除中…", "Removing…").into();
    }
    if count == 0 {
        return pick_for(loc, "移除选中", "Remove Selected").into();
    }
    match loc {
        Locale::ZhHans => format!("移除选中 ({count} · {size_label})"),
        Locale::En => format!("Remove ({count} · {size_label})"),
    }
}

pub fn filter_all(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("全部 ({count})"),
        Locale::En => format!("All ({count})"),
    }
}

pub fn filter_stale(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("仅看陈旧 (180天+) ({count})"),
        Locale::En => format!("Stale (180d+) ({count})"),
    }
}

pub fn filter_kind(label: &str, count: usize) -> String {
    format!("{label} ({count})")
}

pub fn btn_finder(loc: Locale) -> &'static str {
    pick_for(loc, "访达", "Finder")
}

pub fn loading_state(loc: Locale, custom_root: Option<&str>) -> String {
    match custom_root {
        Some(root) => match loc {
            Locale::ZhHans => format!("正在扫描 {root} 中的大文件与 AI 模型权重…"),
            Locale::En => format!("Scanning {root} for large files and AI models…"),
        },
        None => pick_for(
            loc,
            "正在扫描 Downloads、Desktop、Documents、Movies 等目录…",
            "Scanning Downloads, Desktop, Documents, Movies, and other personal folders…",
        )
        .into(),
    }
}

pub fn empty_state(loc: Locale, scanned_once: bool, has_filter: bool, min_mb: u64) -> String {
    if !scanned_once {
        return pick_for(
            loc,
            "点击“重新扫描”开始查找占用空间较大的文件。",
            "Click Rescan to find large and old files taking up disk space.",
        )
        .into();
    }
    if has_filter {
        return pick_for(
            loc,
            "当前筛选条件下没有符合条件的大文件。",
            "No matching large files under the current filters.",
        )
        .into();
    }
    let threshold = if min_mb >= 1024 {
        "1 GB".to_string()
    } else {
        format!("{min_mb} MB")
    };
    match loc {
        Locale::ZhHans => format!("未发现超过 {threshold} 的大文件，磁盘很清爽。"),
        Locale::En => format!("No files larger than {threshold} found."),
    }
}

pub fn toast_select_first(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "请先勾选需要移除的大文件。",
        "Select at least one file to remove first.",
    )
}

pub fn toast_revealed_in_finder(loc: Locale) -> &'static str {
    pick_for(loc, "已在访达中定位该文件", "Revealed file in Finder")
}

pub fn toast_scan_first(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "请先完成一次扫描再导出清单。",
        "Run a scan before exporting a report.",
    )
}

pub fn toast_copied_md(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已复制大文件清单 (Markdown) 到剪贴板",
        "Copied large files Markdown report to clipboard",
    )
}

pub fn toast_copy_md_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("复制大文件清单失败：{err}"),
        Locale::En => format!("Failed to copy large files report: {err}"),
    }
}

pub fn toast_exported_md(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已导出大文件清单至 {path}"),
        Locale::En => format!("Exported large files report to {path}"),
    }
}

pub fn toast_export_md_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("导出大文件清单失败：{err}"),
        Locale::En => format!("Failed to export large files report: {err}"),
    }
}

pub fn toast_removed(loc: Locale, count: usize, size_label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已移除 {count} 个大文件，释放 {size_label}"),
        Locale::En if count == 1 => format!("Removed 1 large file, reclaimed {size_label}"),
        Locale::En => format!("Removed {count} large files, reclaimed {size_label}"),
    }
}

pub fn toast_partial(
    loc: Locale,
    removed: usize,
    size_label: &str,
    failed: usize,
    first_err: &str,
) -> String {
    match loc {
        Locale::ZhHans => {
            format!("已移除 {removed} 项（释放 {size_label}），{failed} 项失败：{first_err}")
        }
        Locale::En => {
            format!("Removed {removed} ({size_label}), {failed} failed: {first_err}")
        }
    }
}

pub fn history_title(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("大文件清理（{count} 项）"),
        Locale::En if count == 1 => "Large Files Cleanup (1 item)".into(),
        Locale::En => format!("Large Files Cleanup ({count} items)"),
    }
}

pub fn history_detail(loc: Locale, use_trash: bool, size_label: &str) -> String {
    let mode = if use_trash {
        pick_for(loc, "已移入废纸篓", "Moved to Trash")
    } else {
        pick_for(loc, "已永久删除", "Permanently deleted")
    };
    match loc {
        Locale::ZhHans => format!("{mode}，释放 {size_label}"),
        Locale::En => format!("{mode}, reclaimed {size_label}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_counts_change_independently() {
        let en = Locale::En;
        assert_eq!(
            duplicate_summary(en, 1, 1, "52 MB"),
            "1 group · 1 extra copy · 52 MB reclaimable"
        );
        assert!(duplicate_summary(en, 1, 2, "2 GB").starts_with("1 group · 2 extra copies"));
        assert!(duplicate_selection(en, 1, 1, "52 MB").starts_with("Selected 1 copy in 1 group"));
        assert!(duplicate_selection(en, 2, 3, "2 GB").starts_with("Selected 3 copies in 2 groups"));
        assert!(duplicate_summary(Locale::ZhHans, 1, 2, "2 GB").contains("2 个"));
        assert!(header_title(en, 1, "52 MB", false, None).contains("1 large file ·"));
    }

    #[test]
    fn removal_uses_the_correct_count_and_destination() {
        let (one, _, action, danger) = confirm_remove(Locale::En, 1, "52 MB", true);
        assert_eq!(one, "Remove 1 large file (52 MB)?");
        assert_eq!(action, "Move to Trash");
        assert!(!danger);
        let (two, _, action, danger) = confirm_remove(Locale::En, 2, "51 MB", false);
        assert_eq!(two, "Remove 2 large files (51 MB)?");
        assert_eq!(action, "Delete Permanently");
        assert!(danger);
        assert!(header_hint(Locale::En, false, None).contains("Hard links"));
        assert!(header_hint(Locale::ZhHans, true, None).contains("硬链接"));
    }
}
