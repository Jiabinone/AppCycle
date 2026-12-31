//! 无头 CLI 与报告共享的开发工具链盘点、生态过滤、Markdown 报告与批量升级引擎。

use serde::{Deserialize, Serialize};

use crate::fs_utils::escape_markdown_cell;
use crate::i18n::{Locale, pick_for};
use crate::models::UpdateItem;
use crate::plist_safe::sanitize_terminal_text;
use crate::toolchain_probe::ToolchainInventory;

/// CLI `--eco` 支持过滤的官方工具链生态列表。
pub const SUPPORTED_TOOLCHAIN_ECOSYSTEMS: &[&str] = &[
    "npm", "pnpm", "bun", "cargo", "rustup", "uv", "pipx", "go", "gh",
];

/// 单个工具链生态的离线纳管统计。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainEcosystemStat {
    pub name: String,
    pub count: usize,
}

/// 可序列化的本机开发工具链离线盘点摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainInventorySummary {
    pub ecosystems: Vec<ToolchainEcosystemStat>,
    pub total_packages: usize,
}

impl ToolchainInventorySummary {
    /// 将 `ToolchainInventory` 转换为可序列化摘要结构。
    pub fn from_inventory(inv: &ToolchainInventory) -> Self {
        let ecosystems = inv
            .ecosystems
            .iter()
            .map(|(name, count)| ToolchainEcosystemStat {
                name: name.clone(),
                count: *count,
            })
            .collect();
        Self {
            ecosystems,
            total_packages: inv.total_packages,
        }
    }
}

/// 单个工具链包的升级执行结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainUpgradeOutcome {
    pub name: String,
    pub package_spec: String,
    pub from_version: String,
    pub to_version: String,
    pub ok: bool,
    pub message: String,
}

/// 工具链批量升级汇总报告。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainBatchUpgradeReport {
    pub upgraded: usize,
    pub failed: usize,
    pub outcomes: Vec<ToolchainUpgradeOutcome>,
}

/// `appcycle toolchain --json` 统一输出载荷。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolchainAuditPayload {
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eco_filter: Option<String>,
    pub inventory: ToolchainInventorySummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updates: Option<Vec<UpdateItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_report: Option<ToolchainBatchUpgradeReport>,
}

/// 规范化工具链生态过滤名称（不区分大小写校验 9 大支持生态，未知名称返回 `None`）。
pub fn normalize_toolchain_ecosystem_filter(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    SUPPORTED_TOOLCHAIN_ECOSYSTEMS
        .iter()
        .find(|&&eco| eco == trimmed)
        .map(|&eco| eco.to_string())
}

fn inventory_label_matches_eco(label: &str, eco: &str) -> bool {
    let norm_eco = eco.trim().to_ascii_lowercase();
    let norm_label = label.trim().to_ascii_lowercase();
    match norm_eco.as_str() {
        "npm" => norm_label == "npm" || norm_label == "node / npm",
        _ => norm_label == norm_eco,
    }
}

/// 按指定生态过滤离线工具链盘点摘要。
pub fn filter_inventory_by_ecosystem(
    inv: &ToolchainInventory,
    eco: &str,
) -> ToolchainInventorySummary {
    let ecosystems: Vec<ToolchainEcosystemStat> = inv
        .ecosystems
        .iter()
        .filter(|(name, _)| inventory_label_matches_eco(name, eco))
        .map(|(name, count)| ToolchainEcosystemStat {
            name: name.clone(),
            count: *count,
        })
        .collect();
    let total_packages = ecosystems.iter().map(|stat| stat.count).sum();
    ToolchainInventorySummary {
        ecosystems,
        total_packages,
    }
}

/// 基于 `UpdateItem::package_name` 的 `<manager>:<pkg>` 前缀精确匹配指定生态的可用更新。
pub fn filter_toolchain_updates_by_ecosystem(updates: &[UpdateItem], eco: &str) -> Vec<UpdateItem> {
    let target = eco.trim().to_ascii_lowercase();
    if target.is_empty() {
        return Vec::new();
    }
    updates
        .iter()
        .filter(|item| {
            item.package_name
                .as_deref()
                .and_then(|spec| spec.split_once(':'))
                .is_some_and(|(manager, pkg)| {
                    !pkg.trim().is_empty() && manager.trim().eq_ignore_ascii_case(&target)
                })
        })
        .cloned()
        .collect()
}

fn md_cell(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    escape_markdown_cell(&sanitize_terminal_text(&normalized))
}

/// 生成中英双语 Markdown 工具链盘点与可用更新报告（安全转义表格单元格与控制字符）。
pub fn format_toolchain_report_markdown(
    inventory: &ToolchainInventorySummary,
    updates: Option<&[UpdateItem]>,
    eco_filter: Option<&str>,
    loc: Locale,
) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 开发工具链审计报告\n\n",
        "# AppCycle Toolchain Audit Report\n\n",
    ));

    if let Some(eco) = eco_filter.map(str::trim).filter(|s| !s.is_empty()) {
        match loc {
            Locale::ZhHans => out.push_str(&format!("- 生态筛选：`{}`\n", md_cell(eco))),
            Locale::En => out.push_str(&format!("- Ecosystem filter: `{}`\n", md_cell(eco))),
        }
    }

    match loc {
        Locale::ZhHans => out.push_str(&format!(
            "- 已纳管生态：{} 类 · 工具总数：{}\n\n",
            inventory.ecosystems.len(),
            inventory.total_packages
        )),
        Locale::En => out.push_str(&format!(
            "- Managed ecosystems: {} · Total tools: {}\n\n",
            inventory.ecosystems.len(),
            inventory.total_packages
        )),
    }

    out.push_str(pick_for(
        loc,
        "## 离线盘点摘要\n\n",
        "## Offline Inventory\n\n",
    ));
    if inventory.ecosystems.is_empty() {
        out.push_str(pick_for(
            loc,
            "当前筛选条件下未检测到已纳管的开发工具链。\n",
            "No managed developer toolchains matched the current filter.\n",
        ));
    } else {
        out.push_str(pick_for(
            loc,
            "| 生态 | 已纳管工具数 |\n| --- | ---: |\n",
            "| Ecosystem | Installed Tools |\n| --- | ---: |\n",
        ));
        for eco in &inventory.ecosystems {
            out.push_str(&format!("| {} | {} |\n", md_cell(&eco.name), eco.count));
        }
    }

    if let Some(list) = updates {
        out.push_str(pick_for(
            loc,
            "\n## 可用更新检测\n\n",
            "\n## Outdated Toolchains\n\n",
        ));
        if list.is_empty() {
            out.push_str(pick_for(
                loc,
                "所有已检测工具链均为最新版本。\n",
                "All checked toolchains are up to date.\n",
            ));
        } else {
            match loc {
                Locale::ZhHans => {
                    out.push_str(&format!("共发现 {} 项可升级工具链：\n\n", list.len()));
                }
                Locale::En => {
                    out.push_str(&format!(
                        "Found {} available toolchain updates:\n\n",
                        list.len()
                    ));
                }
            }
            out.push_str(pick_for(
                loc,
                "| 工具 | 升级标识 | 当前版本 | 最新版本 | 说明 |\n| --- | --- | --- | --- | --- |\n",
                "| Tool | Spec | Current | Latest | Notes |\n| --- | --- | --- | --- | --- |\n",
            ));
            for item in list {
                let spec = item.package_name.as_deref().unwrap_or("-");
                out.push_str(&format!(
                    "| {} | `{}` | {} | {} | {} |\n",
                    md_cell(&item.name),
                    md_cell(spec).replace('`', "'"),
                    md_cell(&item.from_version),
                    md_cell(&item.to_version),
                    md_cell(&item.notes),
                ));
            }
        }
    }

    out
}

/// 生成批量升级结果 Markdown 附加段落（供 `--apply --yes --markdown` 使用）。
pub fn format_toolchain_upgrade_markdown(
    report: &ToolchainBatchUpgradeReport,
    loc: Locale,
) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "\n## 批量升级结果\n\n",
        "\n## Batch Upgrade Results\n\n",
    ));
    match loc {
        Locale::ZhHans => out.push_str(&format!(
            "- 升级成功：{} 项 · 失败：{} 项\n\n",
            report.upgraded, report.failed
        )),
        Locale::En => out.push_str(&format!(
            "- Upgraded: {} · Failed: {}\n\n",
            report.upgraded, report.failed
        )),
    }
    if report.outcomes.is_empty() {
        out.push_str(pick_for(
            loc,
            "无需执行升级操作。\n",
            "No upgrades were required.\n",
        ));
        return out;
    }
    out.push_str(pick_for(
        loc,
        "| 工具 | 升级标识 | 版本变更 | 状态 | 详情 |\n| --- | --- | --- | --- | --- |\n",
        "| Tool | Spec | Version Change | Status | Message |\n| --- | --- | --- | --- | --- |\n",
    ));
    for o in &report.outcomes {
        let status = if o.ok {
            pick_for(loc, "成功", "OK")
        } else {
            pick_for(loc, "失败", "Failed")
        };
        let spec_disp = if o.package_spec.is_empty() {
            "-"
        } else {
            o.package_spec.as_str()
        };
        out.push_str(&format!(
            "| {} | `{}` | {} -> {} | {} | {} |\n",
            md_cell(&o.name),
            md_cell(spec_disp).replace('`', "'"),
            md_cell(&o.from_version),
            md_cell(&o.to_version),
            status,
            md_cell(&o.message),
        ));
    }
    out
}

/// 串行执行工具链安全批量升级，单包失败不中断后续包并完整记录结果。
pub fn execute_toolchain_upgrades(items: &[UpdateItem]) -> ToolchainBatchUpgradeReport {
    if items.is_empty() {
        return ToolchainBatchUpgradeReport::default();
    }

    let mut upgraded = 0usize;
    let mut failed = 0usize;
    let mut outcomes = Vec::with_capacity(items.len());

    for item in items {
        let Some(spec) = item
            .package_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            failed += 1;
            outcomes.push(ToolchainUpgradeOutcome {
                name: item.name.clone(),
                package_spec: String::new(),
                from_version: item.from_version.clone(),
                to_version: item.to_version.clone(),
                ok: false,
                message: crate::i18n::pick(
                    "缺少工具链升级标识 (package_name)",
                    "Missing toolchain upgrade spec (package_name)",
                )
                .to_string(),
            });
            continue;
        };

        let target_ver = item.to_version.trim();
        let expected = if target_ver.is_empty() {
            None
        } else {
            Some(target_ver)
        };

        match super::upgrade_toolchain_item_to(spec, expected) {
            Ok(msg) => {
                upgraded += 1;
                outcomes.push(ToolchainUpgradeOutcome {
                    name: item.name.clone(),
                    package_spec: spec.to_string(),
                    from_version: item.from_version.clone(),
                    to_version: item.to_version.clone(),
                    ok: true,
                    message: msg,
                });
            }
            Err(err) => {
                failed += 1;
                outcomes.push(ToolchainUpgradeOutcome {
                    name: item.name.clone(),
                    package_spec: spec.to_string(),
                    from_version: item.from_version.clone(),
                    to_version: item.to_version.clone(),
                    ok: false,
                    message: err,
                });
            }
        }
    }

    ToolchainBatchUpgradeReport {
        upgraded,
        failed,
        outcomes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{UpdateSource, icon_color_for_name, icon_fallback_text};

    fn make_update(id: usize, name: &str, package_name: Option<&str>, notes: &str) -> UpdateItem {
        UpdateItem {
            id,
            app_id: None,
            name: name.to_string(),
            package_name: package_name.map(str::to_string),
            icon_text: icon_fallback_text("cargo"),
            icon_color: icon_color_for_name("cargo"),
            from_version: "1.0.0".to_string(),
            to_version: "1.1.0".to_string(),
            source: UpdateSource::Toolchain,
            is_cask: false,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: notes.to_string(),
        }
    }

    #[test]
    fn normalize_toolchain_ecosystem_filter_accepts_known_and_rejects_unknown() {
        for raw in [
            "npm", "NPM", " pnpm ", "BuN", "CARGO", "Rustup", "uv", "PIPX", "Go", "GH",
        ] {
            assert_eq!(
                normalize_toolchain_ecosystem_filter(raw),
                Some(raw.trim().to_ascii_lowercase())
            );
        }
        for invalid in [
            "",
            "   ",
            "brew",
            "homebrew",
            "apt",
            "nvm",
            "cargo-binstall",
        ] {
            assert_eq!(normalize_toolchain_ecosystem_filter(invalid), None);
        }
    }

    #[test]
    fn filter_inventory_by_ecosystem_handles_node_npm_alias_and_counts() {
        let inv = ToolchainInventory {
            ecosystems: vec![
                ("Cargo".to_string(), 4),
                ("Node / npm".to_string(), 7),
                ("Go".to_string(), 2),
                ("Rustup".to_string(), 1),
            ],
            total_packages: 14,
        };

        let npm_only = filter_inventory_by_ecosystem(&inv, "npm");
        assert_eq!(npm_only.total_packages, 7);
        assert_eq!(
            npm_only.ecosystems,
            vec![ToolchainEcosystemStat {
                name: "Node / npm".to_string(),
                count: 7,
            }]
        );

        let cargo_only = filter_inventory_by_ecosystem(&inv, "cargo");
        assert_eq!(cargo_only.total_packages, 4);
        assert_eq!(cargo_only.ecosystems.len(), 1);

        let empty = filter_inventory_by_ecosystem(&inv, "pipx");
        assert_eq!(empty.total_packages, 0);
        assert!(empty.ecosystems.is_empty());
    }

    #[test]
    fn filter_toolchain_updates_by_ecosystem_matches_exact_manager_prefix() {
        let items = vec![
            make_update(1, "gopls (Go)", Some("go:golang.org/x/tools/gopls"), "go"),
            make_update(2, "go-task (Cargo)", Some("cargo:go-task"), "cargo"),
            make_update(
                3,
                "golang-lint (golang)",
                Some("golang:golangci-lint"),
                "fake",
            ),
            make_update(4, "broken (Go)", Some("go:"), "empty pkg"),
            make_update(5, "bare", Some("go"), "missing colon"),
            make_update(6, "none", None, "missing spec"),
            make_update(7, "ripgrep (Cargo)", Some("cargo:ripgrep"), "cargo"),
        ];

        let go_updates = filter_toolchain_updates_by_ecosystem(&items, "go");
        assert_eq!(go_updates.len(), 1);
        assert_eq!(go_updates[0].name, "gopls (Go)");

        let cargo_updates = filter_toolchain_updates_by_ecosystem(&items, "CARGO");
        assert_eq!(cargo_updates.len(), 2);
        assert_eq!(cargo_updates[0].name, "go-task (Cargo)");
        assert_eq!(cargo_updates[1].name, "ripgrep (Cargo)");
    }

    #[test]
    fn format_toolchain_report_markdown_supports_both_locales_and_escapes_cells() {
        let inv = ToolchainInventorySummary {
            ecosystems: vec![ToolchainEcosystemStat {
                name: "Node | npm\nLine2".to_string(),
                count: 3,
            }],
            total_packages: 3,
        };
        let updates = vec![make_update(
            1,
            "evil | pkg\x1b[31m\nnext",
            Some("npm:@scope/pkg|v1"),
            "notes | pipe\r\nline",
        )];

        let zh =
            format_toolchain_report_markdown(&inv, Some(&updates), Some("npm"), Locale::ZhHans);
        assert!(zh.contains("# AppCycle 开发工具链审计报告"));
        assert!(zh.contains("生态筛选：`npm`"));
        assert!(zh.contains("Node \\| npm Line2"));
        assert!(zh.contains("evil \\| pkg next"));
        assert!(zh.contains("notes \\| pipe line"));
        assert!(!zh.contains('\x1b'));

        let en = format_toolchain_report_markdown(&inv, Some(&updates), Some("npm"), Locale::En);
        assert!(en.contains("# AppCycle Toolchain Audit Report"));
        assert!(en.contains("Ecosystem filter: `npm`"));
        assert!(!en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));

        let inv_only = format_toolchain_report_markdown(&inv, None, None, Locale::En);
        assert!(!inv_only.contains("Outdated Toolchains"));
    }

    #[test]
    fn execute_toolchain_upgrades_short_circuits_empty_and_continues_on_errors() {
        let empty = execute_toolchain_upgrades(&[]);
        assert_eq!(empty.upgraded, 0);
        assert_eq!(empty.failed, 0);
        assert!(empty.outcomes.is_empty());

        let invalid_items = vec![
            make_update(1, "missing spec", None, "none"),
            make_update(2, "bad eco", Some("unknown:foo"), "bad"),
        ];
        let report = execute_toolchain_upgrades(&invalid_items);
        assert_eq!(report.upgraded, 0);
        assert_eq!(report.failed, 2);
        assert_eq!(report.outcomes.len(), 2);
        assert!(!report.outcomes[0].ok);
        assert!(!report.outcomes[1].ok);
        assert_eq!(report.outcomes[1].package_spec, "unknown:foo");
    }
}
