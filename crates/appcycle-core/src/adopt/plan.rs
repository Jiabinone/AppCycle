use std::collections::BTreeMap;

use crate::adopt::AdoptCandidate;
use crate::brew_api::is_valid_cask_token;
use crate::fs_utils::escape_markdown_cell;
use crate::i18n::{Locale, pick_for};
use crate::models::AppEntry;

/// 批量接管弹窗中的策略筛选维度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum AdoptStrategyFilter {
    #[default]
    All = 0,
    Lossless = 1,
    Upgrade = 2,
    Downgrade = 3,
}

impl AdoptStrategyFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Lossless, Self::Upgrade, Self::Downgrade];

    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Lossless,
            2 => Self::Upgrade,
            3 => Self::Downgrade,
            _ => Self::All,
        }
    }
}

/// 批量接管候选项的策略与运行状态汇总。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdoptPlanSummary {
    pub total: usize,
    pub lossless: usize,
    pub upgrade: usize,
    pub downgrade: usize,
    pub running: usize,
}

/// 统计接管候选列表的各类策略数量与运行中数量。
pub fn summarize_adopt_candidates(rows: &[(&AppEntry, &AdoptCandidate)]) -> AdoptPlanSummary {
    let mut summary = AdoptPlanSummary {
        total: rows.len(),
        ..Default::default()
    };
    for (app, cand) in rows {
        if cand.is_same_version {
            summary.lossless += 1;
        }
        if cand.is_upgrade {
            summary.upgrade += 1;
        }
        if cand.is_downgrade {
            summary.downgrade += 1;
        }
        if app.running {
            summary.running += 1;
        }
    }
    summary
}

/// 判断单个接管候选项是否满足给定策略筛选条件。
pub fn matches_adopt_filter(cand: &AdoptCandidate, filter: AdoptStrategyFilter) -> bool {
    match filter {
        AdoptStrategyFilter::All => true,
        AdoptStrategyFilter::Lossless => cand.is_same_version,
        AdoptStrategyFilter::Upgrade => cand.is_upgrade,
        AdoptStrategyFilter::Downgrade => cand.is_downgrade,
    }
}

/// 过滤非法 Cask token 并按 token 升序去重，供 Brewfile 与 CLI 命令导出共用。
fn unique_valid_rows<'a>(
    rows: &[(&'a AppEntry, &'a AdoptCandidate)],
) -> Vec<(&'a AppEntry, &'a AdoptCandidate)> {
    let mut by_token: BTreeMap<&str, (&AppEntry, &AdoptCandidate)> = BTreeMap::new();
    for &(app, cand) in rows {
        if is_valid_cask_token(&cand.token) {
            by_token.entry(cand.token.as_str()).or_insert((app, cand));
        }
    }
    by_token.into_values().collect()
}

/// 清理单行 Brewfile 注释文本，折叠换行与制表符，防止注释换行注入。
fn sanitize_comment_field(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 生成可复现的标准 Cask Brewfile 文本（按 token 升序去重并严格过滤非法 token）。
pub fn format_adopt_brewfile(rows: &[(&AppEntry, &AdoptCandidate)], loc: Locale) -> String {
    let entries = unique_valid_rows(rows);
    let count = entries.len();
    let mut lines = Vec::with_capacity(count + 3);
    match loc {
        Locale::ZhHans => {
            lines.push(format!(
                "# AppCycle Homebrew Cask 纳管清单（共 {} 项）",
                count
            ));
            lines.push("# 用法：brew bundle --file=-".to_string());
        }
        Locale::En => {
            let noun = if count == 1 { "app" } else { "apps" };
            lines.push(format!(
                "# AppCycle Homebrew Cask Adoption Brewfile ({} {})",
                count, noun
            ));
            lines.push("# Usage: brew bundle --file=-".to_string());
        }
    }
    for (app, cand) in entries {
        let name = sanitize_comment_field(&app.name);
        let local_ver = sanitize_comment_field(&app.version);
        let cask_ver = sanitize_comment_field(&cand.cask_version);
        lines.push(format!(
            "cask \"{}\" # {} ({} -> {})",
            cand.token, name, local_ver, cask_ver
        ));
    }
    lines.join("\n")
}

/// 生成可直接粘贴到终端执行的 `brew install --cask --adopt ...` 命令（无合法 token 时返回 `None`）。
pub fn format_adopt_cli_command(rows: &[(&AppEntry, &AdoptCandidate)]) -> Option<String> {
    let entries = unique_valid_rows(rows);
    if entries.is_empty() {
        return None;
    }
    let tokens: Vec<&str> = entries.iter().map(|(_, c)| c.token.as_str()).collect();
    Some(format!("brew install --cask --adopt {}", tokens.join(" ")))
}

fn format_strategy_status(app: &AppEntry, cand: &AdoptCandidate, loc: Locale) -> String {
    let strategy = if cand.is_same_version {
        pick_for(loc, "无损接管", "Lossless")
    } else if cand.is_upgrade {
        pick_for(loc, "升级接管", "Upgrade")
    } else if cand.is_downgrade {
        pick_for(loc, "降级预警", "Downgrade")
    } else {
        pick_for(loc, "覆盖接管", "Overwrite")
    };
    if app.running {
        match loc {
            Locale::ZhHans => format!("{} · 运行中", strategy),
            Locale::En => format!("{} · Running", strategy),
        }
    } else {
        strategy.to_string()
    }
}

/// 生成含策略概览与 Markdown 表格的纳管评估清单（使用 `escape_markdown_cell` 转义单元格）。
pub fn format_adopt_plan_markdown(rows: &[(&AppEntry, &AdoptCandidate)], loc: Locale) -> String {
    let summary = summarize_adopt_candidates(rows);
    let mut lines = Vec::with_capacity(rows.len() + 6);
    match loc {
        Locale::ZhHans => {
            lines.push("# Homebrew Cask 纳管评估清单".to_string());
            lines.push(String::new());
            lines.push(format!(
                "- 概览：总计 {} 项 · 无损 {} · 有更新 {} · 降级预警 {} · 运行中 {}",
                summary.total,
                summary.lossless,
                summary.upgrade,
                summary.downgrade,
                summary.running
            ));
            lines.push(String::new());
            lines.push("| 应用 | Cask Token | 本地版本 | Cask 版本 | 策略与状态 |".to_string());
        }
        Locale::En => {
            lines.push("# Homebrew Cask Adoption Plan".to_string());
            lines.push(String::new());
            lines.push(format!(
                "- Summary: Total {} · Lossless {} · Upgrade {} · Downgrade {} · Running {}",
                summary.total,
                summary.lossless,
                summary.upgrade,
                summary.downgrade,
                summary.running
            ));
            lines.push(String::new());
            lines.push(
                "| App | Cask Token | Local Version | Cask Version | Strategy & Status |"
                    .to_string(),
            );
        }
    }
    lines.push("| --- | --- | --- | --- | --- |".to_string());
    for (app, cand) in rows {
        let name = escape_markdown_cell(&app.name);
        let token = escape_markdown_cell(&cand.token);
        let local_ver = escape_markdown_cell(&app.version);
        let cask_ver = escape_markdown_cell(&cand.cask_version);
        let status = escape_markdown_cell(&format_strategy_status(app, cand, loc));
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} |",
            name, token, local_ver, cask_ver, status
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSource, Arch};

    fn make_app(id: usize, name: &str, version: &str, running: bool) -> AppEntry {
        AppEntry {
            id,
            name: name.into(),
            icon_text: "AP".into(),
            icon_color: 0x3b82f6,
            icon_png_path: None,
            bundle_id: format!("com.example.app{}", id),
            version: version.into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: "Developer ID".into(),
            path: format!("/Applications/{}.app", name),
            binary_size_bytes: 1024,
            last_opened_days: 0,
            last_opened_label: "Today".into(),
            running,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    fn make_cand(
        token: &str,
        cask_ver: &str,
        is_same_version: bool,
        is_upgrade: bool,
        is_downgrade: bool,
    ) -> AdoptCandidate {
        AdoptCandidate {
            token: token.into(),
            cask_name: token.into(),
            cask_version: cask_ver.into(),
            homepage: None,
            expected_app_name: "App.app".into(),
            is_upgrade,
            is_downgrade,
            is_same_version,
        }
    }

    #[test]
    fn summary_counts_and_filter_match_each_strategy() {
        let a1 = make_app(1, "Raycast", "1.85.0", false);
        let c1 = make_cand("raycast", "1.85.0", true, false, false);

        let a2 = make_app(2, "iTerm", "3.4.0", true);
        let c2 = make_cand("iterm2", "3.5.0", false, true, false);

        let a3 = make_app(3, "BetaTool", "2.1.0", true);
        let c3 = make_cand("betatool", "2.0.0", false, false, true);

        let a4 = make_app(4, "RollingApp", "1.0.0", false);
        let c4 = make_cand("rolling-app", "latest", false, false, false);

        let rows = vec![(&a1, &c1), (&a2, &c2), (&a3, &c3), (&a4, &c4)];
        assert_eq!(
            summarize_adopt_candidates(&rows),
            AdoptPlanSummary {
                total: 4,
                lossless: 1,
                upgrade: 1,
                downgrade: 1,
                running: 2,
            }
        );

        assert!(matches_adopt_filter(&c1, AdoptStrategyFilter::All));
        assert!(matches_adopt_filter(&c1, AdoptStrategyFilter::Lossless));
        assert!(!matches_adopt_filter(&c1, AdoptStrategyFilter::Upgrade));
        assert!(!matches_adopt_filter(&c1, AdoptStrategyFilter::Downgrade));

        assert!(matches_adopt_filter(&c2, AdoptStrategyFilter::Upgrade));
        assert!(!matches_adopt_filter(&c2, AdoptStrategyFilter::Lossless));

        assert!(matches_adopt_filter(&c3, AdoptStrategyFilter::Downgrade));
        assert!(!matches_adopt_filter(&c3, AdoptStrategyFilter::Upgrade));

        assert!(matches_adopt_filter(&c4, AdoptStrategyFilter::All));
        assert!(!matches_adopt_filter(&c4, AdoptStrategyFilter::Lossless));
        assert!(!matches_adopt_filter(&c4, AdoptStrategyFilter::Upgrade));
        assert!(!matches_adopt_filter(&c4, AdoptStrategyFilter::Downgrade));
    }

    #[test]
    fn brewfile_sorts_dedups_skips_invalid_tokens_and_supports_both_locales() {
        let a_z = make_app(1, "Zed\nEditor", "0.170.0", false);
        let c_z = make_cand("zed", "0.170.0", true, false, false);

        let a_r1 = make_app(2, "Raycast", "1.85.0", false);
        let c_r1 = make_cand("raycast", "1.86.0", false, true, false);

        let a_r2 = make_app(3, "Raycast Dup", "1.85.0", false);
        let c_r2 = make_cand("raycast", "1.86.0", false, true, false);

        let a_bad1 = make_app(4, "Injected", "1.0", false);
        let c_bad1 = make_cand("--force", "1.0", true, false, false);

        let a_bad2 = make_app(5, "BadShell", "1.0", false);
        let c_bad2 = make_cand("foo;rm -rf /", "1.0", true, false, false);

        let rows = vec![
            (&a_z, &c_z),
            (&a_r1, &c_r1),
            (&a_r2, &c_r2),
            (&a_bad1, &c_bad1),
            (&a_bad2, &c_bad2),
        ];

        let zh = format_adopt_brewfile(&rows, Locale::ZhHans);
        assert!(zh.contains("共 2 项"));
        let cask_lines: Vec<&str> = zh.lines().filter(|l| l.starts_with("cask ")).collect();
        assert_eq!(
            cask_lines,
            vec![
                "cask \"raycast\" # Raycast (1.85.0 -> 1.86.0)",
                "cask \"zed\" # Zed Editor (0.170.0 -> 0.170.0)",
            ]
        );
        assert!(!zh.contains("--force"));
        assert!(!zh.contains("rm -rf"));

        let en = format_adopt_brewfile(&rows, Locale::En);
        assert!(en.contains("2 apps"));

        let empty_zh = format_adopt_brewfile(&[(&a_bad1, &c_bad1)], Locale::ZhHans);
        assert!(empty_zh.contains("共 0 项"));
        assert!(!empty_zh.contains("cask \""));
    }

    #[test]
    fn cli_command_handles_empty_invalid_and_sorted_unique_tokens() {
        let a_bad = make_app(1, "Bad", "1.0", false);
        let c_bad = make_cand("-bad-flag", "1.0", true, false, false);
        assert_eq!(format_adopt_cli_command(&[]), None);
        assert_eq!(format_adopt_cli_command(&[(&a_bad, &c_bad)]), None);

        let a1 = make_app(2, "Zed", "0.170.0", false);
        let c1 = make_cand("zed", "0.170.0", true, false, false);
        let a2 = make_app(3, "Arc", "1.0.0", true);
        let c2 = make_cand("arc", "1.1.0", false, true, false);
        let a3 = make_app(4, "Arc Dup", "1.0.0", false);
        let c3 = make_cand("arc", "1.1.0", false, true, false);

        let cmd = format_adopt_cli_command(&[(&a1, &c1), (&a2, &c2), (&a_bad, &c_bad), (&a3, &c3)]);
        assert_eq!(cmd, Some("brew install --cask --adopt arc zed".to_string()));
    }

    #[test]
    fn markdown_report_escapes_cells_and_renders_bilingual_summary() {
        let a1 = make_app(1, "App|One\nLine2", "1.0|beta", true);
        let c1 = make_cand("app-one", "2.0|rc1", false, true, false);
        let a2 = make_app(2, "StableApp", "3.0.0", false);
        let c2 = make_cand("stable-app", "3.0.0", true, false, false);

        let rows = vec![(&a1, &c1), (&a2, &c2)];

        let zh = format_adopt_plan_markdown(&rows, Locale::ZhHans);
        assert!(zh.contains("| 应用 | Cask Token | 本地版本 | Cask 版本 | 策略与状态 |"));
        assert!(zh.contains("总计 2"));
        assert!(zh.contains(
            "| App\\|One Line2 | `app-one` | 1.0\\|beta | 2.0\\|rc1 | 升级接管 · 运行中 |"
        ));
        assert!(zh.contains("| StableApp | `stable-app` | 3.0.0 | 3.0.0 | 无损接管 |"));

        let en = format_adopt_plan_markdown(&rows, Locale::En);
        assert!(
            en.contains("| App | Cask Token | Local Version | Cask Version | Strategy & Status |")
        );
        assert!(en.contains("Total 2"));
        assert!(en.contains(
            "| App\\|One Line2 | `app-one` | 1.0\\|beta | 2.0\\|rc1 | Upgrade · Running |"
        ));
        assert!(en.contains("| StableApp | `stable-app` | 3.0.0 | 3.0.0 | Lossless |"));
    }
}
