//! Homebrew 库存、后台服务与清理预演的中英双语 Markdown 报告生成。

use crate::brew_manage::{BrewCleanupPreview, BrewInventory, BrewServiceEntry};
use crate::fs_utils::escape_markdown_cell;
use crate::i18n::{Locale, pick_for};
use crate::models::format_size;
use crate::plist_safe::sanitize_terminal_text;

fn md_cell(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    escape_markdown_cell(&sanitize_terminal_text(&normalized))
}

fn cell_or_dash(raw: &str) -> String {
    let cleaned = md_cell(raw);
    if cleaned.is_empty() {
        "-".to_string()
    } else {
        cleaned
    }
}

fn append_services_table(lines: &mut Vec<String>, services: &[BrewServiceEntry], loc: Locale) {
    lines.push(
        pick_for(
            loc,
            "| 服务名称 | 状态 | 用户 | Plist 路径 |",
            "| Service | Status | User | Plist Path |",
        )
        .to_string(),
    );
    lines.push("| --- | --- | --- | --- |".to_string());
    for svc in services {
        lines.push(format!(
            "| {} | {} | {} | {} |",
            cell_or_dash(&svc.name),
            cell_or_dash(&svc.status),
            cell_or_dash(&svc.user),
            cell_or_dash(&svc.plist_path),
        ));
    }
}

fn append_item_section(lines: &mut Vec<String>, heading: &str, items: &[String], loc: Locale) {
    if items.is_empty() {
        return;
    }
    lines.push(String::new());
    lines.push(format!("## {} ({})", heading, items.len()));
    lines.push(String::new());
    lines.push(pick_for(loc, "| # | 名称 |", "| # | Name |").to_string());
    lines.push("| ---: | --- |".to_string());
    for (idx, item) in items.iter().enumerate() {
        lines.push(format!("| {} | {} |", idx + 1, cell_or_dash(item)));
    }
}

/// 将 `BrewInventory` 渲染为安全转义的双语 Markdown 全景报告。
pub fn format_brew_inventory_markdown(inv: &BrewInventory, loc: Locale) -> String {
    let mut lines = vec![format!(
        "# {}",
        pick_for(loc, "Homebrew 环境全景报告", "Homebrew Inventory Report")
    )];

    if !inv.available {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "状态", "Status"),
            pick_for(loc, "未检测到 Homebrew", "Homebrew not detected")
        ));
        return lines.join("\n");
    }

    lines.push(format!(
        "- **{}**: `{}`",
        pick_for(loc, "可执行路径", "Brew Path"),
        cell_or_dash(&inv.brew_path)
    ));
    lines.push(format!(
        "- **{}**: `{}` ({})",
        pick_for(loc, "缓存目录", "Cache Directory"),
        cell_or_dash(&inv.cache_dir),
        format_size(inv.cache_bytes)
    ));

    lines.push(String::new());
    lines.push(pick_for(loc, "| 类别 | 数量 |", "| Category | Count |").to_string());
    lines.push("| --- | ---: |".to_string());

    let summary_rows = [
        (
            pick_for(loc, "主动安装 Formula (Leaves)", "Leaves"),
            inv.leaves.len(),
        ),
        (
            pick_for(loc, "自动安装依赖 (Auto-deps)", "Auto-deps"),
            inv.auto_deps.len(),
        ),
        ("Casks", inv.casks.len()),
        (
            pick_for(loc, "已锁定 Formula (Pinned)", "Pinned Formulae"),
            inv.pinned_formulas.len(),
        ),
        ("Taps", inv.taps.len()),
        (
            pick_for(loc, "孤儿依赖候选 (Autoremove)", "Autoremove Candidates"),
            inv.autoremove_candidates.len(),
        ),
        (
            pick_for(loc, "后台服务 (Services)", "Services"),
            inv.services.len(),
        ),
    ];
    for (label, count) in summary_rows {
        lines.push(format!("| {} | {} |", label, count));
    }

    append_item_section(&mut lines, "Taps", &inv.taps, loc);
    append_item_section(
        &mut lines,
        pick_for(loc, "已锁定 Formula (Pinned)", "Pinned Formulae"),
        &inv.pinned_formulas,
        loc,
    );
    append_item_section(
        &mut lines,
        pick_for(loc, "孤儿依赖候选 (Autoremove)", "Autoremove Candidates"),
        &inv.autoremove_candidates,
        loc,
    );
    append_item_section(
        &mut lines,
        pick_for(loc, "主动安装 Formula (Leaves)", "Leaves"),
        &inv.leaves,
        loc,
    );
    append_item_section(&mut lines, "Casks", &inv.casks, loc);
    append_item_section(
        &mut lines,
        pick_for(loc, "自动安装依赖 (Auto-deps)", "Auto-deps"),
        &inv.auto_deps,
        loc,
    );

    if !inv.services.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "## {} ({})",
            pick_for(loc, "后台服务 (Services)", "Services"),
            inv.services.len()
        ));
        lines.push(String::new());
        append_services_table(&mut lines, &inv.services, loc);
    }

    lines.join("\n")
}

/// 将 `BrewServiceEntry` 列表渲染为安全转义的双语 Markdown 服务清单。
pub fn format_brew_services_markdown(
    services: &[BrewServiceEntry],
    filter_label: Option<&str>,
    loc: Locale,
) -> String {
    let mut lines = vec![format!(
        "# {}",
        pick_for(loc, "Homebrew 后台服务清单", "Homebrew Services Report")
    )];

    if let Some(filter) = filter_label.map(str::trim).filter(|s| !s.is_empty()) {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "筛选条件", "Filter"),
            md_cell(filter)
        ));
    }

    let running_count = services.iter().filter(|s| s.is_running()).count();
    match loc {
        Locale::ZhHans => lines.push(format!(
            "- **总计**: {}（运行中 {}）",
            services.len(),
            running_count
        )),
        Locale::En => lines.push(format!(
            "- **Total**: {} ({} running)",
            services.len(),
            running_count
        )),
    }

    lines.push(String::new());
    if services.is_empty() {
        lines.push(
            pick_for(
                loc,
                "当前筛选条件下无匹配的 Homebrew 后台服务。",
                "No matching Homebrew services found.",
            )
            .to_string(),
        );
    } else {
        append_services_table(&mut lines, services, loc);
    }

    lines.join("\n")
}

/// 将 `BrewCleanupPreview` 渲染为安全转义的双语 Markdown 清理干跑预演报告。
pub fn format_brew_cleanup_preview_markdown(preview: &BrewCleanupPreview, loc: Locale) -> String {
    let mut lines = vec![format!(
        "# {}",
        pick_for(
            loc,
            "Homebrew 缓存清理预演 (Dry-Run)",
            "Homebrew Cleanup Preview (Dry-Run)"
        )
    )];

    lines.push(format!(
        "- **{}**: {}",
        pick_for(loc, "待清理条目", "Removable Entries"),
        preview.total_count
    ));

    if let Some(hint) = preview
        .summary_hint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "预计释放空间", "Estimated Reclaim"),
            md_cell(hint)
        ));
    }

    lines.push(String::new());
    if preview.entries.is_empty() {
        lines.push(
            pick_for(
                loc,
                "未检测到可清理的 Homebrew 缓存或旧版本。",
                "No stale Homebrew cache or old versions found to clean.",
            )
            .to_string(),
        );
        return lines.join("\n");
    }

    lines.push(pick_for(loc, "| # | 待清理路径 |", "| # | Path to Remove |").to_string());
    lines.push("| ---: | --- |".to_string());
    for (idx, entry) in preview.entries.iter().enumerate() {
        lines.push(format!("| {} | {} |", idx + 1, cell_or_dash(entry)));
    }

    if preview.total_count > preview.entries.len() {
        lines.push(String::new());
        match loc {
            Locale::ZhHans => lines.push(format!(
                "注：仅展示前 {} 条，实际共 {} 条。",
                preview.entries.len(),
                preview.total_count
            )),
            Locale::En => lines.push(format!(
                "Note: showing first {} of {} entries.",
                preview.entries.len(),
                preview.total_count
            )),
        }
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_brew_inventory_markdown_renders_bilingual_and_sanitizes() {
        let inv = BrewInventory {
            available: true,
            brew_path: "/opt/homebrew/bin/brew".to_string(),
            leaves: vec!["ripgrep".to_string(), "fd|bad\x1b[31m".to_string()],
            auto_deps: vec!["pcre2".to_string()],
            casks: vec!["ghostty".to_string()],
            taps: vec!["homebrew/core".to_string(), "oven-sh/bun".to_string()],
            autoremove_candidates: vec!["old-dep".to_string()],
            cache_dir: "~/Library/Caches/Homebrew".to_string(),
            cache_bytes: 2 * 1024 * 1024,
            services: vec![BrewServiceEntry {
                name: "postgresql@16".to_string(),
                status: "started".to_string(),
                user: "alice".to_string(),
                plist_path: "~/Library/LaunchAgents/homebrew.mxcl.postgresql@16.plist".to_string(),
            }],
            pinned_formulas: vec!["node".to_string()],
        };

        let zh = format_brew_inventory_markdown(&inv, Locale::ZhHans);
        let en = format_brew_inventory_markdown(&inv, Locale::En);

        assert!(
            zh.contains("Homebrew") && zh.contains("主动安装 Formula") && zh.contains("2.0 MB")
        );
        assert!(
            en.contains("Homebrew Inventory") && en.contains("Leaves") && en.contains("2.0 MB")
        );
        assert!(zh.contains("ripgrep") && zh.contains("ghostty") && zh.contains("postgresql@16"));
        assert!(en.contains("oven-sh/bun") && en.contains("node") && en.contains("old-dep"));
        assert!(zh.contains(r"fd\|bad"), "should escape pipe in cell: {zh}");
        assert!(!zh.contains('\x1b') && !en.contains('\x1b'));
    }

    #[test]
    fn format_brew_inventory_markdown_handles_unavailable() {
        let inv = BrewInventory::default();
        let zh = format_brew_inventory_markdown(&inv, Locale::ZhHans);
        let en = format_brew_inventory_markdown(&inv, Locale::En);
        assert!(zh.contains("未检测到 Homebrew"));
        assert!(en.contains("Homebrew not detected"));
    }

    #[test]
    fn format_brew_services_markdown_renders_table_filter_and_escapes_cells() {
        let services = vec![
            BrewServiceEntry {
                name: "redis\x07".to_string(),
                status: "started".to_string(),
                user: "alice|dev".to_string(),
                plist_path: "/Users/alice/redis.plist\n--evil".to_string(),
            },
            BrewServiceEntry {
                name: "mysql".to_string(),
                status: "none".to_string(),
                user: String::new(),
                plist_path: String::new(),
            },
        ];

        let zh = format_brew_services_markdown(&services, Some("仅运行中"), Locale::ZhHans);
        let en = format_brew_services_markdown(&services, Some("running"), Locale::En);

        assert!(zh.contains("仅运行中") && zh.contains("| redis | started | alice\\|dev |"));
        assert!(zh.contains("/Users/alice/redis.plist --evil"));
        assert!(!zh.contains('\x07'));
        assert!(en.contains("running") && en.contains("| mysql | none | - | - |"));

        let empty_zh = format_brew_services_markdown(&[], None, Locale::ZhHans);
        let empty_en = format_brew_services_markdown(&[], None, Locale::En);
        assert!(empty_zh.contains("0"));
        assert!(empty_en.contains("No matching Homebrew services"));
    }

    #[test]
    fn format_brew_cleanup_preview_markdown_renders_entries_hint_and_truncation() {
        let preview = BrewCleanupPreview {
            entries: vec![
                "/Users/alice/Library/Caches/Homebrew/downloads/foo|bar\x1b[31m.tar.gz".to_string(),
            ],
            total_count: 5,
            summary_hint: Some(
                "This operation would free approximately 1.2GB of disk space.".to_string(),
            ),
        };

        let zh = format_brew_cleanup_preview_markdown(&preview, Locale::ZhHans);
        let en = format_brew_cleanup_preview_markdown(&preview, Locale::En);

        assert!(zh.contains("1.2GB") && zh.contains("5"));
        assert!(zh.contains(r"foo\|bar.tar.gz") && !zh.contains('\x1b'));
        assert!(zh.contains("仅展示前 1 条"));
        assert!(en.contains("showing first 1 of 5"));

        let empty = BrewCleanupPreview {
            entries: vec![],
            total_count: 0,
            summary_hint: None,
        };
        let empty_zh = format_brew_cleanup_preview_markdown(&empty, Locale::ZhHans);
        let empty_en = format_brew_cleanup_preview_markdown(&empty, Locale::En);
        assert!(empty_zh.contains("未检测到可清理"));
        assert!(empty_en.contains("No stale Homebrew"));
    }
}
