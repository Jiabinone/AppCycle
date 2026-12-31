//! Bilingual UI copy for Storage Growth Tracker (Feature 3).

use crate::i18n::{Locale, pick_for};

pub fn card_title(loc: Locale) -> &'static str {
    pick_for(loc, "磁盘与软件空间变化趋势", "Storage Growth Tracker")
}

pub fn card_subtitle(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "将当前应用与磁盘占用同历史基线对比，快速定位体积异常增长的软件",
        "Compare current app and disk usage against any saved baseline to spot what ballooned",
    )
}

pub fn btn_record_baseline(loc: Locale, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "记录中…", "Recording…")
    } else {
        pick_for(loc, "记录当前基线", "Record Baseline")
    }
}

pub fn btn_clear_baselines(loc: Locale) -> &'static str {
    pick_for(loc, "清空基线", "Clear Baselines")
}

pub fn btn_copy_report_md(loc: Locale) -> &'static str {
    pick_for(loc, "复制报告 (MD)", "Copy Report (MD)")
}

pub fn btn_export_json(loc: Locale) -> &'static str {
    pick_for(loc, "导出 JSON", "Export JSON")
}

pub fn timeline_title(loc: Locale) -> &'static str {
    pick_for(loc, "基线容量时间轴", "Baseline Capacity Timeline")
}

pub fn timeline_hint(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "点击柱体切换对比基线",
        "Click any bar to switch baseline",
    )
}

pub fn timeline_point_summary(
    loc: Locale,
    label: &str,
    apps_size: &str,
    free_size: &str,
) -> String {
    match loc {
        Locale::ZhHans => format!("{label} · 应用 {apps_size} · 可用 {free_size}"),
        Locale::En => format!("{label} · Apps {apps_size} · Free {free_size}"),
    }
}

pub fn btn_record_first(loc: Locale, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "正在记录…", "Recording…")
    } else {
        pick_for(loc, "立即记录首个基线", "Record First Baseline")
    }
}

pub fn baseline_picker_label(loc: Locale) -> &'static str {
    pick_for(loc, "对比基线：", "Compare against:")
}

pub fn baseline_count_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("共 {count} 个基线"),
        Locale::En => {
            if count == 1 {
                "1 baseline".to_string()
            } else {
                format!("{count} baselines")
            }
        }
    }
}

pub fn kpi_free_space(loc: Locale) -> &'static str {
    pick_for(loc, "可用空间变化", "Free Space Delta")
}

pub fn kpi_managed_apps(loc: Locale) -> &'static str {
    pick_for(loc, "已管应用变化", "Managed Apps Delta")
}

pub fn kpi_cleanup_cache(loc: Locale) -> &'static str {
    pick_for(loc, "可清理缓存变化", "Cleanable Cache Delta")
}

pub fn kpi_elapsed(loc: Locale) -> &'static str {
    pick_for(loc, "距基线时长", "Since Baseline")
}

pub fn kpi_compare_span(loc: Locale) -> &'static str {
    pick_for(loc, "对比区间时长", "Comparison Span")
}

pub fn elapsed_app_changes(loc: Locale, added: usize, removed: usize) -> String {
    match loc {
        Locale::ZhHans => format!("新增 {added} · 移除 {removed}"),
        Locale::En => format!("+{added} added · -{removed} removed"),
    }
}

pub fn empty_title(loc: Locale) -> &'static str {
    pick_for(loc, "尚未记录存储基线", "No Storage Baselines Yet")
}

pub fn empty_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "先保存一份当前磁盘与应用占用快照作为基线；之后随时回到这里即可查看各款软件的体积增减。",
        "Save a snapshot of your current disk and app footprint as a baseline, then return anytime to see which apps grew.",
    )
}

pub fn loading_label(loc: Locale) -> &'static str {
    pick_for(loc, "正在加载历史基线…", "Loading saved baselines…")
}

pub fn growing_section_title(loc: Locale) -> &'static str {
    pick_for(loc, "体积增长排行", "Top Growing Apps")
}

pub fn growing_empty(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "相较所选基线，暂无明显体积增长的应用",
        "No apps have grown compared to the selected baseline",
    )
}

pub fn shrinking_section_title(loc: Locale) -> &'static str {
    pick_for(loc, "体积缩减应用", "Shrinking Apps")
}

pub fn added_removed_section_title(loc: Locale) -> &'static str {
    pick_for(loc, "新增与移除应用", "Added & Removed Apps")
}

pub fn added_group_label(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("新增安装 ({count})"),
        Locale::En => format!("Newly Installed ({count})"),
    }
}

pub fn removed_group_label(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已移除 ({count})"),
        Locale::En => format!("Removed ({count})"),
    }
}

pub fn split_detail(loc: Locale, binary_delta: &str, data_delta: &str) -> String {
    match loc {
        Locale::ZhHans => format!("本体 {binary_delta} · 数据 {data_delta}"),
        Locale::En => format!("App {binary_delta} · Data {data_delta}"),
    }
}

pub fn count_items(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 款"),
        Locale::En => {
            if count == 1 {
                "1 app".to_string()
            } else {
                format!("{count} apps")
            }
        }
    }
}

pub fn toast_recorded(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已记录当前存储基线",
        "Current storage baseline recorded",
    )
}

pub fn toast_cleared(loc: Locale) -> &'static str {
    pick_for(loc, "已清空所有存储基线", "All storage baselines cleared")
}

pub fn toast_deleted_baseline(loc: Locale, label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已删除基线：{label}"),
        Locale::En => format!("Deleted baseline: {label}"),
    }
}

pub fn toast_baseline_not_found(loc: Locale) -> &'static str {
    pick_for(loc, "未找到该存储基线", "Storage baseline not found")
}

pub fn toast_copied_markdown(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已复制 Markdown 差异报告",
        "Copied Markdown diff report",
    )
}

pub fn toast_copy_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("复制失败：{err}"),
        Locale::En => format!("Copy failed: {err}"),
    }
}

pub fn toast_exported_json(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已导出差异报告：{path}"),
        Locale::En => format!("Exported diff report: {path}"),
    }
}

pub fn toast_export_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("导出失败：{err}"),
        Locale::En => format!("Export failed: {err}"),
    }
}

pub fn history_recorded_title(loc: Locale) -> &'static str {
    pick_for(loc, "记录存储基线", "Recorded Storage Baseline")
}

pub fn history_recorded_detail(loc: Locale, app_count: usize, total_size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已快照 {app_count} 款应用 · 总占用 {total_size}"),
        Locale::En => format!("Snapshotted {app_count} apps · {total_size} total"),
    }
}

pub const EVOLUTION_CMD_TEXTS: [crate::i18n::runtime::GlobalCmdText; 4] = [
    crate::i18n::runtime::cmd(
        "大文件雷达 (Large Files)",
        "Large & Old Files Radar",
        "扫描个人目录中隐藏的超大视频、压缩包、镜像与陈旧文件",
        "Scan personal folders for oversized videos, archives, and disk images",
        "清理",
        "Clean",
        "large big old files radar video archive dmg iso 大文件 雷达 体积",
    ),
    crate::i18n::runtime::cmd(
        "APFS 本地快照治理",
        "APFS Local Snapshots",
        "查看并安全瘦身隐藏在「系统数据」中的 Time Machine 本地快照",
        "Inspect and safely thin Time Machine local APFS snapshots",
        "快照",
        "APFS",
        "apfs snapshot snapshots tmutil timemachine thin system data 快照 时间机器 瘦身",
    ),
    crate::i18n::runtime::cmd(
        "磁盘与软件空间增长趋势",
        "Storage Growth Trend",
        "对比历史基线，精准定位体积极速膨胀的应用与磁盘变化",
        "Compare storage baselines to spot ballooning apps and disk changes",
        "趋势",
        "Trend",
        "storage trend growth diff baseline disk history 空间 趋势 增长 基线 对比",
    ),
    crate::i18n::runtime::cmd(
        "全机安全与隐私权限审计",
        "Security & Privacy Audit",
        "并发审计应用签名、Apple 公证、隐私权限声明与重复安装副本",
        "Audit app signatures, notarization, privacy entitlements, and duplicate installs",
        "安全",
        "Audit",
        "security privacy audit codesign notarize sandbox duplicate tcc 安全 隐私 审计 公证 重复",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kpi_elapsed_and_compare_span_are_bilingual() {
        assert_eq!(kpi_elapsed(Locale::ZhHans), "距基线时长");
        assert_eq!(kpi_elapsed(Locale::En), "Since Baseline");
        assert_eq!(kpi_compare_span(Locale::ZhHans), "对比区间时长");
        assert_eq!(kpi_compare_span(Locale::En), "Comparison Span");
    }
}
