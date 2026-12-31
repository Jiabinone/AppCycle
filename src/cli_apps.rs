//! 无头 CLI 应用资产多维盘点与深度检视子命令：`appcycle apps ...`。

use std::process::ExitCode;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::scanner::cli_query::{
    AppArchFilter, AppDeepInspectPayload, AppListQuery, AppListSort, build_app_deep_inspect,
    format_app_deep_inspect_markdown, format_apps_inventory_csv, format_apps_inventory_markdown,
    parse_app_source_filter, query_apps, resolve_app_target,
};
use appcycle_core::scanner::scan_installed_apps_with_progress;
use appcycle_core::{
    AppEntry, AppSettings, AppSource, deduped_total_bytes, format_size, serialize_pretty_json,
};

use crate::cli::{cli_println, has_flag, parse_u32_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

const LIST_BOOL_FLAGS: &[&str] = &["--running", "--json", "--markdown", "--csv", "--help", "-h"];
const LIST_VALUE_FLAGS: &[&str] = &[
    "--search",
    "--arch",
    "--source",
    "--min-mb",
    "--unused-days",
    "--sort",
    "--limit",
];
const INSPECT_BOOL_FLAGS: &[&str] = &["--security", "--json", "--markdown", "--help", "-h"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppsOutputFormat {
    Text,
    Json,
    Markdown,
    Csv,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AppsListOptions {
    pub query: AppListQuery,
    pub include_system_override: bool,
    pub format: AppsOutputFormat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AppsInspectOptions {
    pub target: String,
    pub security: bool,
    pub format: AppsOutputFormat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AppsCliCommand {
    Help,
    List(AppsListOptions),
    Inspect(AppsInspectOptions),
}

fn apps_help_text(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "\
用法:
  appcycle apps [--search <q>] [--arch <arm64|intel|universal>] [--source <brew|mas|direct|system>]
                [--running] [--min-mb <N>] [--unused-days <N>] [--sort <size|name|last-used>]
                [--limit <N>] [--json | --markdown | --csv]
  appcycle apps inspect <name-or-bundle-id> [--security] [--json | --markdown]",
        "\
Usage:
  appcycle apps [--search <q>] [--arch <arm64|intel|universal>] [--source <brew|mas|direct|system>]
                [--running] [--min-mb <N>] [--unused-days <N>] [--sort <size|name|last-used>]
                [--limit <N>] [--json | --markdown | --csv]
  appcycle apps inspect <name-or-bundle-id> [--security] [--json | --markdown]",
    )
}

fn reject_unexpected_positionals(args: &[String], loc: Locale) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some((prefix, _)) = arg.split_once('=')
            && LIST_VALUE_FLAGS.contains(&prefix)
        {
            i += 1;
            continue;
        }
        if LIST_VALUE_FLAGS.contains(&arg) {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        let safe = sanitize_terminal_text(arg);
        return Err(match loc {
            Locale::ZhHans => format!(
                "apps 列表模式不接受位置参数：{}（若要检视单个应用，请使用 `appcycle apps inspect <目标>`）",
                safe
            ),
            Locale::En => format!(
                "Unexpected positional argument in `apps` list mode: {} (use `appcycle apps inspect <target>` to inspect a single app)",
                safe
            ),
        });
    }
    Ok(())
}

fn parse_string_flag(
    args: &[String],
    target_flag: &str,
    loc: Locale,
) -> Result<Option<String>, String> {
    let eq_prefix = format!("{}=", target_flag);
    let mut parsed: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == target_flag {
            let val = args
                .get(i + 1)
                .ok_or_else(|| i18n_cli::err_flag_missing_value(target_flag, loc))?;
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate(target_flag, loc));
            }
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Err(match loc {
                    Locale::ZhHans => format!("选项 {} 的值不能为空", target_flag),
                    Locale::En => format!("Option {} cannot be empty", target_flag),
                });
            }
            parsed = Some(trimmed.to_string());
            i += 2;
            continue;
        }
        if let Some(raw) = cur.strip_prefix(&eq_prefix) {
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate(target_flag, loc));
            }
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(match loc {
                    Locale::ZhHans => format!("选项 {} 的值不能为空", target_flag),
                    Locale::En => format!("Option {} cannot be empty", target_flag),
                });
            }
            parsed = Some(trimmed.to_string());
            i += 1;
            continue;
        }
        if LIST_VALUE_FLAGS.contains(&cur) {
            i += 2;
            continue;
        }
        i += 1;
    }
    Ok(parsed)
}

fn has_value_flag(args: &[String], target_flag: &str) -> bool {
    let eq_prefix = format!("{}=", target_flag);
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == target_flag || cur.starts_with(&eq_prefix) {
            return true;
        }
        if LIST_VALUE_FLAGS.contains(&cur) {
            i += 2;
            continue;
        }
        i += 1;
    }
    false
}

fn parse_optional_u32_flag(args: &[String], target_flag: &str) -> Result<Option<u32>, String> {
    if !has_value_flag(args, target_flag) {
        return Ok(None);
    }
    parse_u32_flag(args, target_flag, 0).map(Some)
}

fn select_output_format(
    as_json: bool,
    as_markdown: bool,
    as_csv: bool,
    loc: Locale,
) -> Result<AppsOutputFormat, String> {
    let count = usize::from(as_json) + usize::from(as_markdown) + usize::from(as_csv);
    if count > 1 {
        return Err(pick_for(
            loc,
            "输出格式选项 --json、--markdown 与 --csv 互斥，请仅指定其中一种",
            "Output format flags --json, --markdown, and --csv are mutually exclusive",
        )
        .to_string());
    }
    if as_json {
        Ok(AppsOutputFormat::Json)
    } else if as_markdown {
        Ok(AppsOutputFormat::Markdown)
    } else if as_csv {
        Ok(AppsOutputFormat::Csv)
    } else {
        Ok(AppsOutputFormat::Text)
    }
}

fn parse_inspect_options(sub: &[String], loc: Locale) -> Result<AppsCliCommand, String> {
    if has_flag(sub, "--help") || has_flag(sub, "-h") {
        return Ok(AppsCliCommand::Help);
    }
    validate_flags(sub, INSPECT_BOOL_FLAGS, &[])?;
    let format = select_output_format(
        has_flag(sub, "--json"),
        has_flag(sub, "--markdown"),
        false,
        loc,
    )?;

    let positionals: Vec<&str> = sub
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    if positionals.is_empty() {
        return Err(pick_for(
            loc,
            "用法: appcycle apps inspect <name-or-bundle-id> [--security] [--json|--markdown]",
            "Usage: appcycle apps inspect <name-or-bundle-id> [--security] [--json|--markdown]",
        )
        .to_string());
    }
    if positionals.len() > 1 {
        return Err(pick_for(
            loc,
            "inspect 子命令仅接受 1 个应用名称或 Bundle ID",
            "The `inspect` subcommand accepts only 1 app name or Bundle ID",
        )
        .to_string());
    }
    let target = positionals[0].trim();
    if target.is_empty() {
        return Err(pick_for(
            loc,
            "请指定非空的应用名称或 Bundle ID",
            "Please provide a non-empty app name or Bundle ID",
        )
        .to_string());
    }

    Ok(AppsCliCommand::Inspect(AppsInspectOptions {
        target: target.to_string(),
        security: has_flag(sub, "--security"),
        format,
    }))
}

fn parse_list_options(rest: &[String], loc: Locale) -> Result<AppsCliCommand, String> {
    if has_flag(rest, "--help") || has_flag(rest, "-h") {
        return Ok(AppsCliCommand::Help);
    }
    validate_flags(rest, LIST_BOOL_FLAGS, LIST_VALUE_FLAGS)?;
    reject_unexpected_positionals(rest, loc)?;

    let format = select_output_format(
        has_flag(rest, "--json"),
        has_flag(rest, "--markdown"),
        has_flag(rest, "--csv"),
        loc,
    )?;

    let search = parse_string_flag(rest, "--search", loc)?;
    let arch = match parse_string_flag(rest, "--arch", loc)? {
        Some(raw) => AppArchFilter::parse(&raw).ok_or_else(|| {
            let safe = sanitize_terminal_text(&raw);
            match loc {
                Locale::ZhHans => format!(
                    "无效的 --arch 取值 \"{}\"（可选：arm64 | intel | universal）",
                    safe
                ),
                Locale::En => format!(
                    "Invalid --arch value \"{}\" (expected: arm64 | intel | universal)",
                    safe
                ),
            }
        })?,
        None => AppArchFilter::Any,
    };

    let source_raw = parse_string_flag(rest, "--source", loc)?;
    let mut include_system_override = false;
    if let Some(ref raw) = source_raw {
        let parsed = parse_app_source_filter(raw).ok_or_else(|| {
            let safe = sanitize_terminal_text(raw);
            match loc {
                Locale::ZhHans => format!(
                    "无效的 --source 取值 \"{}\"（可选：brew | mas | direct | system）",
                    safe
                ),
                Locale::En => format!(
                    "Invalid --source value \"{}\" (expected: brew | mas | direct | system)",
                    safe
                ),
            }
        })?;
        include_system_override = parsed == AppSource::System;
    }

    let sort = match parse_string_flag(rest, "--sort", loc)? {
        Some(raw) => AppListSort::parse(&raw).ok_or_else(|| {
            let safe = sanitize_terminal_text(&raw);
            match loc {
                Locale::ZhHans => format!(
                    "无效的 --sort 取值 \"{}\"（可选：size | name | last-used）",
                    safe
                ),
                Locale::En => format!(
                    "Invalid --sort value \"{}\" (expected: size | name | last-used)",
                    safe
                ),
            }
        })?,
        None => AppListSort::SizeDesc,
    };

    let min_size_mb = parse_optional_u32_flag(rest, "--min-mb")?.map(u64::from);
    let unused_days = parse_optional_u32_flag(rest, "--unused-days")?;
    let limit = match parse_optional_u32_flag(rest, "--limit")? {
        Some(0) => return Err(i18n_cli::err_limit_must_be_positive(loc).to_string()),
        Some(n) => Some(n as usize),
        None => None,
    };

    Ok(AppsCliCommand::List(AppsListOptions {
        query: AppListQuery {
            search,
            arch,
            source: source_raw,
            running_only: has_flag(rest, "--running"),
            min_size_mb,
            unused_days,
            sort,
            limit,
        },
        include_system_override,
        format,
    }))
}

pub(crate) fn parse_apps_cli_command(
    rest: &[String],
    loc: Locale,
) -> Result<AppsCliCommand, String> {
    if rest.first().map(String::as_str) == Some("inspect") {
        parse_inspect_options(&rest[1..], loc)
    } else {
        parse_list_options(rest, loc)
    }
}

fn format_scope_label(q: &AppListQuery, loc: Locale) -> String {
    let mut parts = Vec::new();
    if let Some(ref s) = q.search {
        parts.push(format!("search={}", s));
    }
    match q.arch {
        AppArchFilter::Any => {}
        AppArchFilter::AppleSilicon => parts.push("arch=arm64".into()),
        AppArchFilter::Intel => parts.push("arch=intel".into()),
        AppArchFilter::Universal => parts.push("arch=universal".into()),
    }
    if let Some(ref src) = q.source {
        parts.push(format!("source={}", src));
    }
    if q.running_only {
        parts.push("running=true".into());
    }
    if let Some(mb) = q.min_size_mb {
        parts.push(format!("min_mb={}", mb));
    }
    if let Some(days) = q.unused_days {
        parts.push(format!("unused_days={}", days));
    }
    if parts.is_empty() {
        pick_for(loc, "全部", "All").to_string()
    } else {
        parts.join(", ")
    }
}

fn print_apps_list_text(matched: &[&AppEntry], loc: Locale) -> ExitCode {
    if matched.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "当前筛选条件下未找到匹配的已安装应用。",
                "No installed applications matched the current filters.",
            )
        );
        return ExitCode::SUCCESS;
    }
    let total = format_size(deduped_total_bytes(matched));
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!("共匹配 {} 款应用（去重总占用 {}）：", matched.len(), total),
            Locale::En => format!(
                "Matched {} {} ({} deduplicated total):",
                matched.len(),
                if matched.len() == 1 { "app" } else { "apps" },
                total
            ),
        }
    );
    for app in matched {
        let running_tag = if app.running {
            pick_for(loc, " [运行中]", " [running]")
        } else {
            ""
        };
        cli_println!(
            "  - {:>9}  [{:<9} · {:<10}]  {} {} ({}) — {}{}",
            format_size(app.total_size_bytes()),
            sanitize_terminal_text(app.arch_short_label_for(loc)),
            sanitize_terminal_text(app.source_label_for(loc)),
            sanitize_terminal_text(&app.name),
            sanitize_terminal_text(&app.version),
            sanitize_terminal_text(&app.last_opened_label),
            sanitize_terminal_text(&app.bundle_id),
            running_tag,
        );
    }
    ExitCode::SUCCESS
}

fn print_app_inspect_text(payload: &AppDeepInspectPayload, loc: Locale) -> ExitCode {
    cli_println!(
        "{} ({})",
        sanitize_terminal_text(&payload.name),
        sanitize_terminal_text(&payload.bundle_id)
    );
    cli_println!(
        "  {} {}  |  {}  |  {}  |  {}",
        pick_for(loc, "版本", "Version"),
        sanitize_terminal_text(&payload.version),
        payload.arch.label_for(loc),
        payload.source.label_for(loc),
        if payload.running {
            pick_for(loc, "运行中", "Running")
        } else {
            pick_for(loc, "未运行", "Idle")
        }
    );
    cli_println!(
        "  {}: {} ({} {} + {} {})",
        pick_for(loc, "体积", "Size"),
        format_size(payload.total_size_bytes),
        pick_for(loc, "本体", "App"),
        format_size(payload.app_size_bytes),
        pick_for(loc, "数据", "Data"),
        format_size(payload.residual_size_bytes)
    );
    cli_println!(
        "  {}: {}",
        pick_for(loc, "路径", "Path"),
        sanitize_terminal_text(&payload.path)
    );

    if let Some(ref anatomy) = payload.anatomy {
        cli_println!(
            "  {}: {} · {} {} ({} {})",
            pick_for(loc, "包体解剖", "Bundle Anatomy"),
            sanitize_terminal_text(&anatomy.framework.label_for(loc)),
            format_size(anatomy.total_bytes),
            pick_for(loc, "包内占用", "inside bundle"),
            anatomy.total_files,
            pick_for(loc, "个文件", "files")
        );
        for sec in anatomy.sections.iter().take(5) {
            cli_println!(
                "    - {:<12} {:>9} ({:.1}%)",
                sanitize_terminal_text(&sec.name),
                format_size(sec.bytes),
                sec.ratio * 100.0
            );
        }
    }
    if let Some(ref caps) = payload.capabilities {
        let schemes = if caps.url_schemes.is_empty() {
            pick_for(loc, "无", "None").to_string()
        } else {
            caps.url_schemes
                .iter()
                .map(|u| format!("{}://", sanitize_terminal_text(&u.scheme)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let exts = if caps.documents.extensions.is_empty() {
            pick_for(loc, "无", "None").to_string()
        } else {
            caps.documents
                .extensions
                .iter()
                .take(12)
                .map(|e| format!(".{}", sanitize_terminal_text(e)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        cli_println!("  URL Schemes: {}", schemes);
        cli_println!("  {}: {}", pick_for(loc, "支持扩展名", "Extensions"), exts);
    }
    if let Some(ref sec) = payload.security {
        let auth = if sec.authority.trim().is_empty() {
            "-".to_string()
        } else {
            sanitize_terminal_text(&sec.authority)
        };
        let team = if sec.team_id.trim().is_empty() {
            "-".to_string()
        } else {
            sanitize_terminal_text(&sec.team_id)
        };
        cli_println!(
            "  {}: {} | Team {} | {} | Hardened={} | Sandbox={}",
            pick_for(loc, "安全画像", "Security"),
            auth,
            team,
            sanitize_terminal_text(&sec.notarized_status),
            sec.hardened_runtime,
            sec.sandboxed
        );
    }
    ExitCode::SUCCESS
}

/// `appcycle apps ...` 无头 CLI 主入口。
pub(crate) fn run_apps_cli(rest: &[String]) -> ExitCode {
    let loc = current_locale();
    let cmd = match parse_apps_cli_command(rest, loc) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    match cmd {
        AppsCliCommand::Help => {
            cli_println!("{}", apps_help_text(loc));
            ExitCode::SUCCESS
        }
        AppsCliCommand::List(opts) => {
            let settings = AppSettings::load();
            let include_system = settings.scan_system_apps || opts.include_system_override;
            let apps = scan_installed_apps_with_progress(
                include_system,
                settings.deep_pro_mode,
                |_, _, _| {},
            );
            let matched = query_apps(&apps, &opts.query);
            match opts.format {
                AppsOutputFormat::Json => print_json(serialize_pretty_json(&matched)),
                AppsOutputFormat::Markdown => {
                    let scope = format_scope_label(&opts.query, loc);
                    cli_println!(
                        "{}",
                        format_apps_inventory_markdown(&matched, &scope, loc)
                            .trim_end_matches('\n')
                    );
                    ExitCode::SUCCESS
                }
                AppsOutputFormat::Csv => {
                    cli_println!(
                        "{}",
                        format_apps_inventory_csv(&matched, loc).trim_end_matches('\n')
                    );
                    ExitCode::SUCCESS
                }
                AppsOutputFormat::Text => print_apps_list_text(&matched, loc),
            }
        }
        AppsCliCommand::Inspect(opts) => {
            let settings = AppSettings::load();
            let apps =
                scan_installed_apps_with_progress(true, settings.deep_pro_mode, |_, _, _| {});
            let target = match resolve_app_target(&apps, &opts.target, loc) {
                Ok(app) => app,
                Err(e) => {
                    eprintln!("{}", e);
                    return ExitCode::FAILURE;
                }
            };
            let payload = build_app_deep_inspect(target, opts.security);
            match opts.format {
                AppsOutputFormat::Json => print_json(serialize_pretty_json(&payload)),
                AppsOutputFormat::Markdown => {
                    cli_println!(
                        "{}",
                        format_app_deep_inspect_markdown(&payload, loc).trim_end_matches('\n')
                    );
                    ExitCode::SUCCESS
                }
                AppsOutputFormat::Csv => ExitCode::FAILURE,
                AppsOutputFormat::Text => print_app_inspect_text(&payload, loc),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_list_filters_sort_limit_and_output_formats() {
        let cmd = parse_apps_cli_command(
            &vec_s(&[
                "--search",
                "Xcode",
                "--arch=arm64",
                "--source",
                "brew",
                "--running",
                "--min-mb",
                "500",
                "--unused-days=30",
                "--sort",
                "last-used",
                "--limit",
                "15",
                "--csv",
            ]),
            Locale::En,
        )
        .unwrap();

        match cmd {
            AppsCliCommand::List(opts) => {
                assert_eq!(opts.query.search.as_deref(), Some("Xcode"));
                assert_eq!(opts.query.arch, AppArchFilter::AppleSilicon);
                assert_eq!(opts.query.source.as_deref(), Some("brew"));
                assert!(opts.query.running_only);
                assert_eq!(opts.query.min_size_mb, Some(500));
                assert_eq!(opts.query.unused_days, Some(30));
                assert_eq!(opts.query.sort, AppListSort::LastUsedAsc);
                assert_eq!(opts.query.limit, Some(15));
                assert_eq!(opts.format, AppsOutputFormat::Csv);
                assert!(!opts.include_system_override);
            }
            other => panic!("unexpected command: {:?}", other),
        }

        let sys = parse_apps_cli_command(&vec_s(&["--source", "system"]), Locale::ZhHans).unwrap();
        match sys {
            AppsCliCommand::List(opts) => assert!(opts.include_system_override),
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn rejects_conflicting_formats_and_invalid_enums_or_limits() {
        let err_jm =
            parse_apps_cli_command(&vec_s(&["--json", "--markdown"]), Locale::ZhHans).unwrap_err();
        assert!(err_jm.contains("互斥"));

        let err_jc = parse_apps_cli_command(&vec_s(&["--json", "--csv"]), Locale::En).unwrap_err();
        assert!(err_jc.contains("mutually exclusive"));

        let err_mc =
            parse_apps_cli_command(&vec_s(&["--markdown", "--csv"]), Locale::En).unwrap_err();
        assert!(err_mc.contains("mutually exclusive"));

        let err_arch = parse_apps_cli_command(&vec_s(&["--arch", "mips"]), Locale::En).unwrap_err();
        assert!(err_arch.contains("--arch"));
        assert!(err_arch.contains("mips"));

        let err_sort =
            parse_apps_cli_command(&vec_s(&["--sort", "random"]), Locale::ZhHans).unwrap_err();
        assert!(err_sort.contains("--sort"));

        let err_src =
            parse_apps_cli_command(&vec_s(&["--source", "snap"]), Locale::En).unwrap_err();
        assert!(err_src.contains("--source"));

        assert!(parse_apps_cli_command(&vec_s(&["--limit", "0"]), Locale::En).is_err());
        assert!(parse_apps_cli_command(&vec_s(&["--min-mb", "-1"]), Locale::En).is_err());
        assert!(parse_apps_cli_command(&vec_s(&["--unknown-flag"]), Locale::En).is_err());

        let err_pos =
            parse_apps_cli_command(&vec_s(&["unexpected-pos"]), Locale::ZhHans).unwrap_err();
        assert!(err_pos.contains("inspect"));
    }

    #[test]
    fn parses_inspect_subcommand_and_validates_target_and_flags() {
        let cmd = parse_apps_cli_command(
            &vec_s(&["inspect", "--security", "Slack", "--markdown"]),
            Locale::ZhHans,
        )
        .unwrap();
        match cmd {
            AppsCliCommand::Inspect(opts) => {
                assert_eq!(opts.target, "Slack");
                assert!(opts.security);
                assert_eq!(opts.format, AppsOutputFormat::Markdown);
            }
            other => panic!("unexpected command: {:?}", other),
        }

        let missing = parse_apps_cli_command(&vec_s(&["inspect"]), Locale::En).unwrap_err();
        assert!(missing.contains("appcycle apps inspect"));

        let missing_with_flag =
            parse_apps_cli_command(&vec_s(&["inspect", "--security"]), Locale::ZhHans).unwrap_err();
        assert!(missing_with_flag.contains("appcycle apps inspect"));

        assert!(
            parse_apps_cli_command(&vec_s(&["inspect", "Slack", "--csv"]), Locale::En).is_err()
        );
        assert!(
            parse_apps_cli_command(
                &vec_s(&["inspect", "Slack", "--json", "--markdown"]),
                Locale::En
            )
            .is_err()
        );
        assert!(
            parse_apps_cli_command(&vec_s(&["inspect", "Slack", "Extra"]), Locale::En).is_err()
        );
    }
}
