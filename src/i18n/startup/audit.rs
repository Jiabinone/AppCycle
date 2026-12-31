//! launchd plist 解析复制与全量自启动审计报告导出的双语文案。

use crate::app_view::StartupFilter;
use crate::i18n::{Locale, pick_for};

pub fn btn_copy_report(loc: Locale) -> &'static str {
    pick_for(loc, "复制报告", "Copy MD")
}

pub fn btn_export_markdown(loc: Locale) -> &'static str {
    pick_for(loc, "导出 Markdown", "Export MD")
}

pub fn btn_refresh(loc: Locale) -> &'static str {
    pick_for(loc, "刷新状态", "Refresh")
}

pub fn btn_copy_plist(loc: Locale) -> &'static str {
    pick_for(loc, "复制配置", "Copy Plist")
}

pub fn filter_report_label(loc: Locale, filter: StartupFilter) -> &'static str {
    match filter {
        StartupFilter::All => pick_for(loc, "全部", "All"),
        StartupFilter::Enabled => pick_for(loc, "已启用", "Enabled"),
        StartupFilter::Disabled => pick_for(loc, "已禁用", "Disabled"),
        StartupFilter::Running => pick_for(loc, "运行中", "Running"),
        StartupFilter::UserAgent => pick_for(loc, "用户 Agent", "User Agent"),
        StartupFilter::SystemDaemon => pick_for(loc, "系统 Daemon", "System Daemon"),
        StartupFilter::Missing => pick_for(loc, "异常失效", "Broken"),
    }
}

fn preview_command(cmd: &str) -> String {
    const MAX_CHARS: usize = 56;
    let total = cmd.chars().count();
    if total <= MAX_CHARS {
        return cmd.to_string();
    }
    let head: String = cmd.chars().take(MAX_CHARS - 1).collect();
    format!("{head}…")
}

pub fn toast_copied_plist(loc: Locale, label: &str, command_line: Option<&str>) -> String {
    match (loc, command_line.map(str::trim).filter(|s| !s.is_empty())) {
        (Locale::ZhHans, Some(cmd)) => {
            format!("已复制 {label} 启动配置（{}）", preview_command(cmd))
        }
        (Locale::ZhHans, None) => format!("已复制 {label} 启动配置"),
        (Locale::En, Some(cmd)) => format!("Copied {label} plist ({})", preview_command(cmd)),
        (Locale::En, None) => format!("Copied {label} plist"),
    }
}

pub fn toast_inspect_plist_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("解析配置失败：{err}"),
        Locale::En => format!("Failed to inspect plist: {err}"),
    }
}

pub fn toast_copy_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("复制失败：{err}"),
        Locale::En => format!("Copy failed: {err}"),
    }
}

pub fn toast_copied_audit_report(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已复制 {count} 项自启动审计报告到剪贴板"),
        Locale::En => format!("Copied {count}-item startup audit report"),
    }
}

pub fn toast_exported_audit_report(loc: Locale, short_path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已导出自启动审计报告：{short_path}"),
        Locale::En => format!("Exported startup audit report: {short_path}"),
    }
}

pub fn toast_export_audit_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("导出审计报告失败：{err}"),
        Locale::En => format!("Failed to export audit report: {err}"),
    }
}

pub fn history_export_title(loc: Locale) -> String {
    pick_for(
        loc,
        "导出 launchd 自启动审计报告",
        "Exported launchd startup audit report",
    )
    .to_string()
}

pub fn history_export_detail(filter_label: &str, short_path: &str) -> String {
    format!("[{filter_label}] {short_path}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_audit_i18n_covers_both_locales_and_truncates_utf8_command() {
        assert_eq!(btn_copy_report(Locale::ZhHans), "复制报告");
        assert_eq!(btn_copy_report(Locale::En), "Copy MD");
        assert_eq!(btn_export_markdown(Locale::ZhHans), "导出 Markdown");
        assert_eq!(btn_export_markdown(Locale::En), "Export MD");
        assert_eq!(btn_copy_plist(Locale::ZhHans), "复制配置");
        assert_eq!(btn_copy_plist(Locale::En), "Copy Plist");
        assert_eq!(
            filter_report_label(Locale::En, StartupFilter::Missing),
            "Broken"
        );
        assert_eq!(
            filter_report_label(Locale::ZhHans, StartupFilter::SystemDaemon),
            "系统 Daemon"
        );

        let long_cmd = format!("/Applications/{}/worker", "中文应用".repeat(20));
        let toast_zh = toast_copied_plist(Locale::ZhHans, "com.example.app", Some(&long_cmd));
        assert!(toast_zh.contains("com.example.app") && toast_zh.contains('…'));
        let toast_none = toast_copied_plist(Locale::En, "com.example.app", None);
        assert_eq!(toast_none, "Copied com.example.app plist");
    }
}
