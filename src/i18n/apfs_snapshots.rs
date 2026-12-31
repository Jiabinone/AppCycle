use crate::i18n::{Locale, pick_for};

pub fn confirm_thin(loc: Locale, gb: u64) -> (String, String, &'static str, bool) {
    let title = match loc {
        Locale::ZhHans => format!("确认安全瘦身 APFS 本地快照（目标释放 {gb} GB）？"),
        Locale::En => format!("Thin local APFS snapshots (target {gb} GB)?"),
    };
    let desc = pick_for(
        loc,
        "将调用 macOS 原生 tmutil thinlocalsnapshots 释放可清除空间，不会删除外部 Time Machine 备份盘上的备份。",
        "Runs native tmutil thinlocalsnapshots to reclaim purgeable space without affecting external Time Machine backups.",
    )
    .into();
    (
        title,
        desc,
        pick_for(loc, "开始瘦身", "Thin Snapshots"),
        false,
    )
}

pub fn confirm_delete(loc: Locale, display_time: &str) -> (String, String, &'static str, bool) {
    let title = match loc {
        Locale::ZhHans => format!("确认删除本地快照 {display_time}？"),
        Locale::En => format!("Delete local snapshot {display_time}?"),
    };
    let desc = pick_for(
        loc,
        "将调用 macOS 原生 tmutil deletelocalsnapshots 删除该本地快照，外部备份盘上的历史备份不受影响。",
        "Runs native tmutil deletelocalsnapshots to remove this local snapshot; external backups are unaffected.",
    )
    .into();
    (
        title,
        desc,
        pick_for(loc, "删除快照", "Delete Snapshot"),
        true,
    )
}

pub fn hero_title(loc: Locale) -> &'static str {
    pick_for(loc, "APFS 本地快照治理", "APFS Local Snapshots")
}

pub fn hero_badge_safe(loc: Locale) -> &'static str {
    pick_for(loc, "不影响外部备份盘", "External backups safe")
}

pub fn hero_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "macOS 会在本机磁盘自动保留时间机器本地快照，并隐藏计入“系统数据”占用。对本地快照执行安全瘦身或删除可快速释放可清除空间，不会影响外接备份硬盘中的历史备份。",
        "macOS keeps local Time Machine snapshots on your internal drive and hides them inside \"System Data\". Thinning or removing local snapshots safely reclaims purgeable space without touching external backup drives.",
    )
}

pub fn metric_available_space(loc: Locale) -> &'static str {
    pick_for(loc, "根卷可用空间", "Root Volume Available")
}

pub fn metric_snapshot_count(loc: Locale) -> &'static str {
    pick_for(loc, "本地快照数量", "Local Snapshots")
}

pub fn metric_latest_snapshot(loc: Locale) -> &'static str {
    pick_for(loc, "最新快照时间", "Latest Snapshot")
}

pub fn metric_none(loc: Locale) -> &'static str {
    pick_for(loc, "暂无", "None")
}

pub fn metric_count_value(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 个"),
        Locale::En => {
            if count == 1 {
                "1 snapshot".to_string()
            } else {
                format!("{count} snapshots")
            }
        }
    }
}

pub fn btn_refresh(loc: Locale, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "读取中…", "Refreshing…")
    } else {
        pick_for(loc, "刷新快照", "Refresh")
    }
}

pub fn btn_create(loc: Locale, busy: bool) -> &'static str {
    if busy {
        pick_for(loc, "处理中…", "Working…")
    } else {
        pick_for(loc, "创建快照", "Create Snapshot")
    }
}

pub fn btn_copy_markdown(loc: Locale) -> &'static str {
    pick_for(loc, "复制 Markdown", "Copy Markdown")
}

pub fn btn_export_json(loc: Locale) -> &'static str {
    pick_for(loc, "导出 JSON", "Export JSON")
}

pub fn btn_thin_10(loc: Locale, busy: bool) -> &'static str {
    if busy {
        pick_for(loc, "处理中…", "Working…")
    } else {
        pick_for(loc, "安全瘦身 10 GB", "Thin 10 GB")
    }
}

pub fn btn_thin_30(loc: Locale, busy: bool) -> &'static str {
    if busy {
        pick_for(loc, "处理中…", "Working…")
    } else {
        pick_for(loc, "深度瘦身 30 GB", "Thin 30 GB")
    }
}

pub fn btn_delete(loc: Locale) -> &'static str {
    pick_for(loc, "删除", "Delete")
}

pub fn unavailable_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "无法读取本机 APFS 快照",
        "Unable to read local APFS snapshots",
    )
}

pub fn unavailable_fallback(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前系统暂不支持读取 APFS 本地快照，或尚未授予所需访问权限。",
        "Local APFS snapshots are currently unavailable on this Mac or require additional permission.",
    )
}

pub fn list_header_title(loc: Locale) -> &'static str {
    pick_for(loc, "已发现的本地快照", "Detected Local Snapshots")
}

pub fn list_header_hint(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("共 {count} 条 · 按时间倒序排列"),
        Locale::En => format!("{count} total · Newest first"),
    }
}

pub fn loading_state(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在读取 APFS 本地快照…",
        "Reading local APFS snapshots…",
    )
}

pub fn busy_banner(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在执行 APFS 本地快照操作，请稍候…",
        "Running APFS local snapshot operation, please wait…",
    )
}

pub fn empty_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前根卷没有隐藏的 APFS 本地快照",
        "No hidden local APFS snapshots found on /",
    )
}

pub fn empty_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "系统当前没有残留的本地时间机器快照，无需额外瘦身。",
        "Your startup volume currently has no local Time Machine snapshots taking up purgeable space.",
    )
}

pub fn source_label(loc: Locale, source: &str) -> &'static str {
    if source == "Time Machine" {
        pick_for(loc, "时间机器", "Time Machine")
    } else {
        pick_for(loc, "APFS 本地", "APFS Local")
    }
}

pub fn history_thin_title(loc: Locale) -> &'static str {
    pick_for(loc, "APFS 本地快照瘦身", "Thin APFS Local Snapshots")
}

pub fn history_thin_detail(loc: Locale, gb: u64) -> String {
    match loc {
        Locale::ZhHans => format!("根卷 / · 目标释放 {gb} GB"),
        Locale::En => format!("Volume / · Target {gb} GB"),
    }
}

pub fn history_thin_meta(loc: Locale, gb: u64) -> String {
    match loc {
        Locale::ZhHans => format!("目标 {gb} GB"),
        Locale::En => format!("Target {gb} GB"),
    }
}

pub fn history_delete_title(loc: Locale) -> &'static str {
    pick_for(loc, "删除 APFS 本地快照", "Delete APFS Local Snapshot")
}

pub fn history_create_title(loc: Locale) -> &'static str {
    pick_for(loc, "创建 APFS 本地快照", "Create APFS Local Snapshot")
}

pub fn history_export_title(loc: Locale) -> &'static str {
    pick_for(loc, "导出 APFS 快照报告", "Export APFS Snapshots Report")
}

pub fn toast_copied_markdown(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已复制 APFS 快照 Markdown 审计清单到剪贴板",
        "Copied APFS snapshots Markdown report to clipboard",
    )
}

pub fn toast_exported_json(loc: Locale, display_path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已导出快照审计报告到 {display_path}"),
        Locale::En => format!("Exported snapshots report to {display_path}"),
    }
}
