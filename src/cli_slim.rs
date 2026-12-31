//! 无头 CLI Universal 二进制批量瘦身子命令：`appcycle slim [--min-mb N] [--app <name_or_bundle_id>] [--limit N] [--apply --yes] [--json | --markdown]`。

use std::process::ExitCode;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::slimmer::batch::{
    BatchSlimStatus, BatchSlimSummary, UniversalSlimReport, format_slim_report_markdown,
    scan_universal_apps, slim_apps_batch,
};
use appcycle_core::{AppSettings, format_size, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, parse_u32_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SlimCliOptions {
    pub min_mb: u32,
    pub app_query: Option<String>,
    pub limit: usize,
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
            Locale::ZhHans => format!("slim 子命令不接受位置参数：{}", safe),
            Locale::En => format!(
                "The `slim` subcommand does not accept positional arguments: {}",
                safe
            ),
        });
    }
    Ok(())
}

fn parse_app_query_flag(args: &[String], loc: Locale) -> Result<Option<String>, String> {
    let mut parsed: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == "--app" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| i18n_cli::err_flag_missing_value("--app", loc))?;
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate("--app", loc));
            }
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Err(
                    pick_for(loc, "选项 --app 不能为空", "Option --app cannot be empty")
                        .to_string(),
                );
            }
            parsed = Some(trimmed.to_string());
            i += 2;
            continue;
        }
        if let Some(raw) = cur.strip_prefix("--app=") {
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate("--app", loc));
            }
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(
                    pick_for(loc, "选项 --app 不能为空", "Option --app cannot be empty")
                        .to_string(),
                );
            }
            parsed = Some(trimmed.to_string());
            i += 1;
            continue;
        }
        if cur == "--min-mb" || cur == "--limit" {
            i += 2;
            continue;
        }
        i += 1;
    }
    Ok(parsed)
}

pub(crate) fn parse_slim_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<SlimCliOptions, String> {
    validate_flags(
        rest,
        &["--apply", "--yes", "--json", "--markdown"],
        &["--min-mb", "--app", "--limit"],
    )?;
    reject_unexpected_positionals(rest, &["--min-mb", "--app", "--limit"], loc)?;

    let min_mb = parse_u32_flag(rest, "--min-mb", 10)?;
    let limit = match parse_u32_flag(rest, "--limit", 30)? {
        0 => return Err(i18n_cli::err_limit_must_be_positive(loc).to_string()),
        n => n as usize,
    };
    let app_query = parse_app_query_flag(rest, loc)?;

    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }

    let apply = has_flag(rest, "--apply");
    let yes = has_flag(rest, "--yes");
    if apply && as_markdown {
        return Err(pick_for(
            loc,
            "选项 --apply 与 --markdown 不能同时使用，请使用默认文本或 --json",
            "Options --apply and --markdown cannot be used together; use default text or --json",
        )
        .to_string());
    }
    if apply && !yes {
        return Err(pick_for(
            loc,
            "安全拦截：Universal 瘦身会剥离 x86_64 分片并使用本地 Ad-hoc 签名重签应用（将移除原厂 Developer ID 与公证）。请在核对预览清单后追加 --apply --yes 明确确认执行。",
            "Safety check: Universal binary thinning strips x86_64 slices and re-signs the app with a local Ad-hoc signature (removing original Developer ID and notarization). Review the preview and pass --apply --yes to confirm.",
        )
        .to_string());
    }

    Ok(SlimCliOptions {
        min_mb,
        app_query,
        limit,
        apply,
        yes,
        as_json: json_flag,
        as_markdown,
    })
}

fn format_preview_header(report: &UniversalSlimReport, loc: Locale) -> String {
    let uni = format_size(report.total_universal_bytes);
    let reclaim = format_size(report.total_reclaim_bytes);
    match loc {
        Locale::ZhHans => format!(
            "Universal 瘦身预览（已扫描 {} 款 · 可瘦身 {} 款 · 受限 {} 款 · Universal 总体积 {} · 预计可释放 {}；加 --apply --yes 执行）：",
            report.scanned_apps, report.eligible_count, report.blocked_count, uni, reclaim
        ),
        Locale::En => format!(
            "Universal slim preview ({} scanned · {} eligible · {} blocked · {} Universal total · {} reclaimable; pass --apply --yes to thin):",
            report.scanned_apps, report.eligible_count, report.blocked_count, uni, reclaim
        ),
    }
}

fn format_batch_summary(summary: &BatchSlimSummary, loc: Locale) -> String {
    let reclaimed = format_size(summary.reclaimed_bytes);
    match loc {
        Locale::ZhHans => format!(
            "Universal 批量瘦身完成：尝试 {} 项 · 成功 {} · 跳过 {} · 失败 {} · 实际释放 {}",
            summary.attempted, summary.succeeded, summary.skipped, summary.failed, reclaimed
        ),
        Locale::En => format!(
            "Universal batch thinning complete: {} attempted · {} succeeded · {} skipped · {} failed · {} reclaimed",
            summary.attempted, summary.succeeded, summary.skipped, summary.failed, reclaimed
        ),
    }
}

pub(crate) fn run_cli_slim(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_slim_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    let settings = AppSettings::load();
    let apps = appcycle_core::scanner::scan_installed_apps_fast(settings.scan_system_apps);
    let min_reclaim_bytes = u64::from(opts.min_mb).saturating_mul(1024 * 1024);
    let mut report = scan_universal_apps(&apps, min_reclaim_bytes, opts.app_query.as_deref());

    if opts.apply {
        let count = report.candidates.len().min(opts.limit);
        let summary = slim_apps_batch(&report.candidates[..count]);
        if opts.as_json {
            let code = print_json(serialize_pretty_json(&summary));
            return if summary.failed > 0 {
                ExitCode::FAILURE
            } else {
                code
            };
        }
        cli_println!("{}", format_batch_summary(&summary, loc));
        for o in &summary.outcomes {
            let status_tag = match o.status {
                BatchSlimStatus::Succeeded => pick_for(loc, "成功", "OK"),
                BatchSlimStatus::Skipped => pick_for(loc, "跳过", "SKIP"),
                BatchSlimStatus::Failed => pick_for(loc, "失败", "FAIL"),
            };
            let size_part = if o.reclaimed_bytes > 0 {
                format!(" ({})", format_size(o.reclaimed_bytes))
            } else {
                String::new()
            };
            let line = format!(
                "  - [{}] {}{} — {}",
                status_tag,
                sanitize_terminal_text(&o.app_name),
                size_part,
                sanitize_terminal_text(&o.message)
            );
            if o.status == BatchSlimStatus::Failed {
                eprintln!("{}", line);
            } else {
                cli_println!("{}", line);
            }
        }
        return if summary.failed == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    if opts.as_markdown {
        let md = format_slim_report_markdown(&report, opts.limit, loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        return ExitCode::SUCCESS;
    }

    if opts.as_json {
        report.candidates.truncate(opts.limit);
        return print_json(serialize_pretty_json(&report));
    }

    cli_println!("{}", format_preview_header(&report, loc));
    if report.candidates.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "当前筛选条件下未发现可瘦身的 Universal 应用。",
                "No Universal (arm64 + x86_64) apps matched the current filter.",
            )
        );
        return ExitCode::SUCCESS;
    }

    let shown = report.candidates.len().min(opts.limit);
    for c in report.candidates.iter().take(opts.limit) {
        let tag = if let Some(reason) = &c.blocked_reason {
            match loc {
                Locale::ZhHans => format!(" [受限: {}]", sanitize_terminal_text(reason)),
                Locale::En => format!(" [Blocked: {}]", sanitize_terminal_text(reason)),
            }
        } else if c.running {
            pick_for(loc, " [运行中·将跳过]", " [Running·skip]").to_string()
        } else {
            String::new()
        };
        cli_println!(
            "  - {:>9} / {:>9}  ({} bin)  {} v{} [{}]{}  {}",
            format_size(c.estimated_reclaim_bytes),
            format_size(c.total_universal_bytes),
            c.binary_count,
            sanitize_terminal_text(&c.app_name),
            sanitize_terminal_text(&c.version),
            sanitize_terminal_text(&c.bundle_id),
            tag,
            sanitize_terminal_text(&c.app_path),
        );
    }
    if shown < report.candidates.len() {
        cli_println!(
            "{}",
            match loc {
                Locale::ZhHans => format!(
                    "  … 已展示前 {} 项（共 {} 项，使用 --limit N 调整显示数量）",
                    shown,
                    report.candidates.len()
                ),
                Locale::En => format!(
                    "  ... showing top {} of {} items (use --limit N to adjust)",
                    shown,
                    report.candidates.len()
                ),
            }
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parse_slim_options_accepts_defaults_and_valid_flags() {
        let def = parse_slim_options(&vec_s(&[]), false, Locale::En).expect("default options");
        assert_eq!(
            def,
            SlimCliOptions {
                min_mb: 10,
                app_query: None,
                limit: 30,
                apply: false,
                yes: false,
                as_json: false,
                as_markdown: false,
            }
        );

        let custom = parse_slim_options(
            &vec_s(&[
                "--min-mb",
                "0",
                "--app",
                "Slack",
                "--limit=15",
                "--markdown",
            ]),
            false,
            Locale::ZhHans,
        )
        .expect("custom preview options");
        assert_eq!(custom.min_mb, 0);
        assert_eq!(custom.app_query.as_deref(), Some("Slack"));
        assert_eq!(custom.limit, 15);
        assert!(!custom.apply);
        assert!(custom.as_markdown);

        let apply_ok = parse_slim_options(
            &vec_s(&[
                "--app=com.tinyspeck.slackmacgap",
                "--apply",
                "--yes",
                "--json",
            ]),
            false,
            Locale::En,
        )
        .expect("apply with yes");
        assert_eq!(
            apply_ok.app_query.as_deref(),
            Some("com.tinyspeck.slackmacgap")
        );
        assert!(apply_ok.apply);
        assert!(apply_ok.yes);
        assert!(apply_ok.as_json);
    }

    #[test]
    fn parse_slim_options_blocks_unsafe_apply_and_invalid_inputs() {
        // --apply 缺 --yes 必须被拦截（中英文均有明确提示）
        let zh_err = parse_slim_options(&vec_s(&["--apply"]), false, Locale::ZhHans)
            .expect_err("apply without yes must fail");
        assert!(zh_err.contains("Ad-hoc") && zh_err.contains("--yes"));
        let en_err = parse_slim_options(&vec_s(&["--apply"]), false, Locale::En)
            .expect_err("apply without yes must fail");
        assert!(en_err.contains("Ad-hoc") && en_err.contains("--yes"));

        // --json 与 --markdown 互斥；--apply 与 --markdown 互斥
        assert!(parse_slim_options(&vec_s(&["--json", "--markdown"]), false, Locale::En).is_err());
        assert!(parse_slim_options(&vec_s(&["--markdown"]), true, Locale::ZhHans).is_err());
        assert!(
            parse_slim_options(
                &vec_s(&["--apply", "--yes", "--markdown"]),
                false,
                Locale::En
            )
            .is_err()
        );

        // --limit 0、非法数字、空 --app、重复 --app、未知选项与多余位置参数均应报错
        assert!(parse_slim_options(&vec_s(&["--limit", "0"]), false, Locale::En).is_err());
        assert!(parse_slim_options(&vec_s(&["--min-mb", "abc"]), false, Locale::En).is_err());
        assert!(parse_slim_options(&vec_s(&["--app", "   "]), false, Locale::ZhHans).is_err());
        assert!(parse_slim_options(&vec_s(&["--app="]), false, Locale::En).is_err());
        assert!(
            parse_slim_options(&vec_s(&["--app", "Foo", "--app=Bar"]), false, Locale::En).is_err()
        );
        assert!(parse_slim_options(&vec_s(&["--unknown"]), false, Locale::En).is_err());
        assert!(parse_slim_options(&vec_s(&["extra"]), false, Locale::ZhHans).is_err());
    }
}
