//! 无头 CLI 开发工具链盘点、过期检测与安全批量升级子命令：
//! `appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]`。

use std::process::ExitCode;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::toolchain::{
    SUPPORTED_TOOLCHAIN_ECOSYSTEMS, ToolchainAuditPayload, ToolchainBatchUpgradeReport,
    ToolchainInventorySummary, check_toolchain_updates, execute_toolchain_upgrades,
    filter_inventory_by_ecosystem, filter_toolchain_updates_by_ecosystem,
    format_toolchain_report_markdown, format_toolchain_upgrade_markdown,
    normalize_toolchain_ecosystem_filter,
};
use appcycle_core::toolchain_probe::inspect_installed_toolchains;
use appcycle_core::{AppSettings, UpdateItem, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ToolchainCliOptions {
    pub outdated: bool,
    pub eco: Option<String>,
    pub apply: bool,
    pub yes: bool,
    pub as_json: bool,
    pub as_markdown: bool,
}

fn reject_unexpected_positionals(
    args: &[String],
    value_flags: &[&str],
    loc: Locale,
) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some((prefix, _)) = arg.split_once('=')
            && value_flags.contains(&prefix)
        {
            i += 1;
            continue;
        }
        if value_flags.contains(&arg) {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        let safe = sanitize_terminal_text(arg);
        return Err(match loc {
            Locale::ZhHans => format!("toolchain 子命令不接受位置参数：{}", safe),
            Locale::En => format!(
                "The `toolchain` subcommand does not accept positional arguments: {}",
                safe
            ),
        });
    }
    Ok(())
}

fn invalid_eco_error(raw: &str, loc: Locale) -> String {
    let safe = sanitize_terminal_text(raw);
    let supported = SUPPORTED_TOOLCHAIN_ECOSYSTEMS.join(", ");
    match loc {
        Locale::ZhHans => format!(
            "不支持的 --eco 生态名称 \"{}\"（支持：{}）",
            safe, supported
        ),
        Locale::En => format!(
            "Unsupported --eco ecosystem \"{}\" (supported: {})",
            safe, supported
        ),
    }
}

fn parse_eco_flag(args: &[String], loc: Locale) -> Result<Option<String>, String> {
    let mut parsed: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == "--eco" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| i18n_cli::err_flag_missing_value("--eco", loc))?;
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate("--eco", loc));
            }
            let norm = normalize_toolchain_ecosystem_filter(val)
                .ok_or_else(|| invalid_eco_error(val, loc))?;
            parsed = Some(norm);
            i += 2;
            continue;
        }
        if let Some(raw) = cur.strip_prefix("--eco=") {
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate("--eco", loc));
            }
            let norm = normalize_toolchain_ecosystem_filter(raw)
                .ok_or_else(|| invalid_eco_error(raw, loc))?;
            parsed = Some(norm);
        }
        i += 1;
    }
    Ok(parsed)
}

pub(crate) fn parse_toolchain_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<ToolchainCliOptions, String> {
    validate_flags(
        rest,
        &["--outdated", "--apply", "--yes", "--json", "--markdown"],
        &["--eco"],
    )?;
    reject_unexpected_positionals(rest, &["--eco"], loc)?;

    let eco = parse_eco_flag(rest, loc)?;
    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }

    let apply = has_flag(rest, "--apply");
    let yes = has_flag(rest, "--yes");
    if apply && !yes {
        return Err(pick_for(
            loc,
            "安全拦截：批量升级全局开发工具链将执行包管理器更新操作，请在核对过期清单后追加 --apply --yes 明确确认执行。",
            "Safety check: batch upgrading global developer toolchains modifies installed CLI tools. Review outdated items and pass --apply --yes to confirm.",
        )
        .to_string());
    }

    Ok(ToolchainCliOptions {
        outdated: has_flag(rest, "--outdated"),
        eco,
        apply,
        yes,
        as_json: json_flag,
        as_markdown,
    })
}

fn print_inventory_text(
    inventory: &ToolchainInventorySummary,
    eco_filter: Option<&str>,
    loc: Locale,
) -> ExitCode {
    let filter_note = eco_filter
        .map(|e| format!(" [{}]", sanitize_terminal_text(e)))
        .unwrap_or_default();
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "离线工具链盘点{}：已纳管 {} 类生态 · 共 {} 项工具",
                filter_note,
                inventory.ecosystems.len(),
                inventory.total_packages
            ),
            Locale::En => format!(
                "Offline toolchain inventory{}: {} ecosystems · {} tools",
                filter_note,
                inventory.ecosystems.len(),
                inventory.total_packages
            ),
        }
    );
    if inventory.ecosystems.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "  当前筛选条件下未检测到已纳管的开发工具链。",
                "  No managed developer toolchains matched the current filter.",
            )
        );
        return ExitCode::SUCCESS;
    }
    for eco in &inventory.ecosystems {
        cli_println!(
            "  - {:<14} {}",
            sanitize_terminal_text(&eco.name),
            eco.count
        );
    }
    ExitCode::SUCCESS
}

fn print_outdated_text(updates: &[UpdateItem], loc: Locale) -> ExitCode {
    if updates.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "所有已检测开发工具链均为最新版本。",
                "All checked developer toolchains are up to date.",
            )
        );
        return ExitCode::SUCCESS;
    }
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!("发现 {} 项可升级工具链：", updates.len()),
            Locale::En => format!("Found {} outdated toolchain items:", updates.len()),
        }
    );
    for u in updates {
        let spec = u.package_name.as_deref().unwrap_or("-");
        cli_println!(
            "  - [{}] {} : {} -> {}",
            sanitize_terminal_text(spec),
            sanitize_terminal_text(&u.name),
            sanitize_terminal_text(&u.from_version),
            sanitize_terminal_text(&u.to_version),
        );
    }
    ExitCode::SUCCESS
}

fn print_upgrade_text(report: &ToolchainBatchUpgradeReport, loc: Locale) -> ExitCode {
    if report.outcomes.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "所有已检测开发工具链均为最新版本，无需升级。",
                "All checked developer toolchains are up to date; nothing to upgrade.",
            )
        );
        return ExitCode::SUCCESS;
    }
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "工具链批量升级完成：成功 {} 项 · 失败 {} 项",
                report.upgraded, report.failed
            ),
            Locale::En => format!(
                "Toolchain batch upgrade complete: {} upgraded · {} failed",
                report.upgraded, report.failed
            ),
        }
    );
    for o in &report.outcomes {
        let tag = if o.ok {
            pick_for(loc, "成功", "OK")
        } else {
            pick_for(loc, "失败", "FAIL")
        };
        let line = format!(
            "  - [{}] {} ({}) {} -> {} — {}",
            tag,
            sanitize_terminal_text(&o.name),
            sanitize_terminal_text(&o.package_spec),
            sanitize_terminal_text(&o.from_version),
            sanitize_terminal_text(&o.to_version),
            sanitize_terminal_text(&o.message),
        );
        if o.ok {
            cli_println!("{}", line);
        } else {
            eprintln!("{}", line);
        }
    }
    if report.failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// `appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]`
pub(crate) fn run_cli_toolchain(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_toolchain_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    let settings = AppSettings::load();
    if (opts.outdated || opts.apply) && settings.offline_mode {
        eprintln!("{}", i18n_cli::err_offline_mode(loc));
        return ExitCode::FAILURE;
    }

    let raw_inv = inspect_installed_toolchains();
    let inventory = match opts.eco.as_deref() {
        Some(eco) => filter_inventory_by_ecosystem(&raw_inv, eco),
        None => ToolchainInventorySummary::from_inventory(&raw_inv),
    };

    if !opts.outdated && !opts.apply {
        if opts.as_json {
            let payload = ToolchainAuditPayload {
                mode: "inventory".to_string(),
                eco_filter: opts.eco,
                inventory,
                updates: None,
                upgrade_report: None,
            };
            return print_json(serialize_pretty_json(&payload));
        }
        if opts.as_markdown {
            let md = format_toolchain_report_markdown(&inventory, None, opts.eco.as_deref(), loc);
            cli_println!("{}", md.trim_end_matches('\n'));
            return ExitCode::SUCCESS;
        }
        return print_inventory_text(&inventory, opts.eco.as_deref(), loc);
    }

    let all_updates = check_toolchain_updates(1);
    let updates = match opts.eco.as_deref() {
        Some(eco) => filter_toolchain_updates_by_ecosystem(&all_updates, eco),
        None => all_updates,
    };

    if opts.apply {
        let report = execute_toolchain_upgrades(&updates);
        if opts.as_json {
            let failed = report.failed;
            let payload = ToolchainAuditPayload {
                mode: "apply".to_string(),
                eco_filter: opts.eco,
                inventory,
                updates: Some(updates),
                upgrade_report: Some(report),
            };
            let code = print_json(serialize_pretty_json(&payload));
            return if failed > 0 { ExitCode::FAILURE } else { code };
        }
        if opts.as_markdown {
            let mut md = format_toolchain_report_markdown(
                &inventory,
                Some(&updates),
                opts.eco.as_deref(),
                loc,
            );
            md.push_str(&format_toolchain_upgrade_markdown(&report, loc));
            cli_println!("{}", md.trim_end_matches('\n'));
            return if report.failed > 0 {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            };
        }
        return print_upgrade_text(&report, loc);
    }

    if opts.as_json {
        let payload = ToolchainAuditPayload {
            mode: "outdated".to_string(),
            eco_filter: opts.eco,
            inventory,
            updates: Some(updates),
            upgrade_report: None,
        };
        return print_json(serialize_pretty_json(&payload));
    }
    if opts.as_markdown {
        let md =
            format_toolchain_report_markdown(&inventory, Some(&updates), opts.eco.as_deref(), loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        return ExitCode::SUCCESS;
    }

    let inv_code = print_inventory_text(&inventory, opts.eco.as_deref(), loc);
    if inv_code != ExitCode::SUCCESS {
        return inv_code;
    }
    print_outdated_text(&updates, loc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parse_toolchain_options_accepts_defaults_and_eco_variants() {
        let def = parse_toolchain_options(&vec_s(&[]), false, Locale::En).expect("default options");
        assert_eq!(
            def,
            ToolchainCliOptions {
                outdated: false,
                eco: None,
                apply: false,
                yes: false,
                as_json: false,
                as_markdown: false,
            }
        );

        let spaced = parse_toolchain_options(
            &vec_s(&["--outdated", "--eco", "CARGO", "--markdown"]),
            false,
            Locale::ZhHans,
        )
        .expect("spaced eco");
        assert!(spaced.outdated);
        assert_eq!(spaced.eco.as_deref(), Some("cargo"));
        assert!(spaced.as_markdown);

        let eq = parse_toolchain_options(
            &vec_s(&["--eco=Npm", "--apply", "--yes", "--json"]),
            false,
            Locale::En,
        )
        .expect("equals eco");
        assert_eq!(eq.eco.as_deref(), Some("npm"));
        assert!(eq.apply);
        assert!(eq.yes);
        assert!(eq.as_json);
    }

    #[test]
    fn parse_toolchain_options_requires_yes_for_apply() {
        let zh_err = parse_toolchain_options(&vec_s(&["--apply"]), false, Locale::ZhHans)
            .expect_err("apply without yes must fail in zh");
        assert!(zh_err.contains("--yes"));

        let en_err =
            parse_toolchain_options(&vec_s(&["--apply", "--eco", "go"]), false, Locale::En)
                .expect_err("apply without yes must fail in en");
        assert!(en_err.contains("--yes"));
    }

    #[test]
    fn parse_toolchain_options_rejects_json_and_markdown_conflict() {
        assert!(
            parse_toolchain_options(&vec_s(&["--json", "--markdown"]), false, Locale::En).is_err()
        );
        assert!(parse_toolchain_options(&vec_s(&["--markdown"]), true, Locale::ZhHans).is_err());
    }

    #[test]
    fn parse_toolchain_options_rejects_unknown_flags_and_positionals() {
        assert!(parse_toolchain_options(&vec_s(&["--unknown"]), false, Locale::En).is_err());
        assert!(parse_toolchain_options(&vec_s(&["extra"]), false, Locale::ZhHans).is_err());
        assert!(parse_toolchain_options(&vec_s(&["--eco"]), false, Locale::En).is_err());
    }

    #[test]
    fn parse_toolchain_options_rejects_duplicate_and_invalid_eco_with_supported_list() {
        assert!(
            parse_toolchain_options(&vec_s(&["--eco", "cargo", "--eco=npm"]), false, Locale::En)
                .is_err()
        );
        let invalid = parse_toolchain_options(&vec_s(&["--eco", "brew"]), false, Locale::En)
            .expect_err("unknown eco must fail");
        assert!(invalid.contains("cargo") && invalid.contains("npm") && invalid.contains("go"));

        assert!(parse_toolchain_options(&vec_s(&["--eco="]), false, Locale::ZhHans).is_err());
    }

    #[test]
    fn parse_toolchain_options_accepts_all_supported_ecosystems() {
        for eco in SUPPORTED_TOOLCHAIN_ECOSYSTEMS {
            let parsed = parse_toolchain_options(&vec_s(&["--eco", eco]), false, Locale::En)
                .expect("supported eco must pass");
            assert_eq!(parsed.eco.as_deref(), Some(*eco));
        }
    }
}
