use crate::i18n::{Locale, pick_for};

pub fn confirm_remove(
    loc: Locale,
    count: usize,
    size_label: &str,
    use_trash: bool,
) -> (String, String, &'static str, bool) {
    let title = match loc {
        Locale::ZhHans => format!("确认移除 {count} 个大文件（{size_label}）？"),
        Locale::En => format!("Remove {count} large files ({size_label})?"),
    };
    let desc = if use_trash {
        pick_for(
            loc,
            "选中文件将移入废纸篓，可随时还原。",
            "Selected files will be moved to Trash and can be restored.",
        )
        .into()
    } else {
        pick_for(
            loc,
            "当前已关闭废纸篓保护，选中文件将被永久删除且无法恢复。",
            "Trash protection is disabled; selected files will be permanently deleted.",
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

pub fn header_title(loc: Locale, count: usize, total_size: &str, loading: bool) -> String {
    if loading {
        return pick_for(
            loc,
            "正在扫描个人目录中的大文件与陈旧文件…",
            "Scanning personal folders for large and old files…",
        )
        .into();
    }
    match loc {
        Locale::ZhHans => format!("发现 {count} 个大文件 · 共占 {total_size}"),
        Locale::En => format!("{count} large files · {total_size} on disk"),
    }
}

pub fn header_hint(loc: Locale, truncated: bool) -> &'static str {
    if truncated {
        pick_for(
            loc,
            "按真实物理占用统计（已自动修正稀疏文件体积），当前展示体积最大的前 200 项。",
            "Sized by true physical disk usage (sparse files accounted for); showing top 200 items.",
        )
    } else {
        pick_for(
            loc,
            "按真实物理占用统计（已自动修正稀疏文件体积），扫描下载、桌面、文稿与媒体目录。",
            "Sized by true physical disk usage (sparse files accounted for) across personal folders.",
        )
    }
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

pub fn filter_kind(label: &str, count: usize) -> String {
    format!("{label} ({count})")
}

pub fn btn_finder(loc: Locale) -> &'static str {
    pick_for(loc, "访达", "Finder")
}

pub fn loading_state(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在扫描 Downloads、Desktop、Documents、Movies 等目录…",
        "Scanning Downloads, Desktop, Documents, Movies, and other personal folders…",
    )
}

pub fn empty_state(loc: Locale, scanned_once: bool, has_kind_filter: bool, min_mb: u64) -> String {
    if !scanned_once {
        return pick_for(
            loc,
            "点击“重新扫描”开始查找占用空间较大的文件。",
            "Click Rescan to find large and old files taking up disk space.",
        )
        .into();
    }
    if has_kind_filter {
        return pick_for(
            loc,
            "当前分类下没有符合条件的大文件。",
            "No matching large files in this category.",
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

pub fn toast_removed(loc: Locale, count: usize, size_label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已移除 {count} 个大文件，释放 {size_label}"),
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
