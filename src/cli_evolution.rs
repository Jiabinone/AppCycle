//! 无头 CLI 进化功能子命令：`large-files`、`snapshots`、`trend`、`audit`。

use std::process::ExitCode;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::scanner::scan_installed_apps_with_progress;
use appcycle_core::security_audit::{
    AuditRiskLevel, SecurityAuditReport, detect_duplicate_apps, run_security_audit,
};
use appcycle_core::storage_trend::{
    build_current_baseline, diff_storage_snapshots, format_elapsed_for, format_signed_bytes,
    load_baselines_checked, record_manual_baseline,
};
use appcycle_core::{AppSettings, format_size, scan_local_full, serialize_pretty_json};

use crate::cli::{
    cli_println, find_single_value_flag as find_flag_raw_value, has_flag, print_json,
    validate_flags,
};
use crate::i18n::{Locale, current_locale, pick_for};

#[path = "cli_evolution_ops.rs"]
mod cli_evolution_ops;

pub(super) fn reject_unexpected_positionals(
    args: &[String],
    value_flags: &[&str],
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
        return Err(match current_locale() {
            Locale::ZhHans => format!("未预期的多余参数：{}", sanitize_terminal_text(arg)),
            Locale::En => format!("Unexpected argument: {}", sanitize_terminal_text(arg)),
        });
    }
    Ok(())
}

/// `appcycle large-files [--dir <PATH>] [--min-mb N] [--limit N] [--kind <KIND>] [--stale-days N] [--duplicates] [--markdown] [--json]`
pub(crate) fn run_cli_large_files(rest: &[String], as_json: bool) -> ExitCode {
    cli_evolution_ops::run_cli_large_files(rest, as_json)
}

/// `appcycle snapshots [--create] [--prune-keep N | --prune-older-days N] [--apply] [--yes] [--markdown] [--json]`
pub(crate) fn run_cli_snapshots(rest: &[String], as_json: bool) -> ExitCode {
    cli_evolution_ops::run_cli_snapshots(rest, as_json)
}

/// `appcycle trend [--record] [--json]`
pub(crate) fn run_cli_trend(rest: &[String], as_json: bool) -> ExitCode {
    if let Err(e) = validate_flags(rest, &["--record", "--json"], &[])
        .and_then(|()| reject_unexpected_positionals(rest, &[]))
    {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    let settings = AppSettings::load();
    let snap = scan_local_full(&settings);
    let loc = current_locale();

    if has_flag(rest, "--record") {
        match record_manual_baseline(&snap.apps, &snap.cleanup_items) {
            Ok(baseline) => {
                if as_json {
                    return print_json(serialize_pretty_json(&baseline));
                }
                cli_println!(
                    "{}",
                    match loc {
                        Locale::ZhHans => format!(
                            "已记录存储基线 {}（{} 款应用 · {}）",
                            baseline.timestamp_label,
                            baseline.app_count,
                            format_size(baseline.total_apps_bytes)
                        ),
                        Locale::En => format!(
                            "Recorded storage baseline {} ({} apps · {})",
                            baseline.timestamp_label,
                            baseline.app_count,
                            format_size(baseline.total_apps_bytes)
                        ),
                    }
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("{}", sanitize_terminal_text(&e));
                return ExitCode::FAILURE;
            }
        }
    }

    let baselines = match load_baselines_checked() {
        Ok(baselines) => baselines,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    let Some(base) = baselines.first() else {
        if as_json {
            cli_println!("{{\n  \"has_baseline\": false,\n  \"diff\": null\n}}");
            return ExitCode::SUCCESS;
        }
        cli_println!(
            "{}",
            pick_for(
                loc,
                "尚无历史存储基线，请先运行 `appcycle trend --record` 记录首个基线。",
                "No storage baseline yet. Run `appcycle trend --record` to capture your first baseline.",
            )
        );
        return ExitCode::SUCCESS;
    };

    let current = build_current_baseline(&snap.apps, &snap.cleanup_items);
    let diff = diff_storage_snapshots(base, &current);
    if as_json {
        return print_json(serialize_pretty_json(&diff));
    }

    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "空间趋势对比（基线 {} · 间隔 {}）",
                sanitize_terminal_text(&diff.baseline_label),
                format_elapsed_for(diff.elapsed_secs, loc)
            ),
            Locale::En => format!(
                "Storage Trend (baseline {} · {})",
                sanitize_terminal_text(&diff.baseline_label),
                format_elapsed_for(diff.elapsed_secs, loc)
            ),
        }
    );
    cli_println!(
        "  {} {} | {} {} | {} {}",
        pick_for(loc, "可用空间变化:", "Free Space:"),
        format_signed_bytes(diff.volume_available_delta_bytes),
        pick_for(loc, "托管应用变化:", "Managed Apps:"),
        format_signed_bytes(diff.apps_total_delta_bytes),
        pick_for(loc, "可清理缓存变化:", "Cleanable:"),
        format_signed_bytes(diff.cleanup_total_delta_bytes)
    );
    for item in diff.growing_apps.iter().take(10) {
        cli_println!(
            "  {:>10}  {} ({})",
            format_signed_bytes(item.total_delta_bytes),
            sanitize_terminal_text(&item.name),
            sanitize_terminal_text(&item.bundle_id)
        );
    }
    ExitCode::SUCCESS
}

#[derive(Clone, Copy, Debug)]
struct AuditOptions {
    duplicates_only: bool,
    include_system: bool,
    fail_on: Option<AuditRiskLevel>,
}

impl AuditOptions {
    fn scan_system_apps(self, saved: bool) -> bool {
        self.include_system || saved
    }
}

fn parse_audit_options(rest: &[String], loc: Locale) -> Result<AuditOptions, String> {
    let flags = ["--duplicates-only", "--include-system", "--json"];
    let values = ["--fail-on"];
    validate_flags(rest, &flags, &values)?;
    reject_unexpected_positionals(rest, &values)?;
    let duplicates_only = has_flag(rest, "--duplicates-only");
    let value = find_flag_raw_value(rest, "--fail-on", &values, loc)?;
    let fail_on = match value.map(str::trim) {
        None => None,
        Some("high") => Some(AuditRiskLevel::High),
        Some("attention") => Some(AuditRiskLevel::Attention),
        Some(_) => {
            return Err(pick_for(
                loc,
                "--fail-on 仅支持 high 或 attention",
                "--fail-on expects high or attention",
            )
            .into());
        }
    };
    if duplicates_only && fail_on.is_some() {
        return Err(pick_for(
            loc,
            "--duplicates-only 不评估风险，无法与 --fail-on 同用",
            "--duplicates-only does not assess risk and cannot be used with --fail-on",
        )
        .into());
    }
    Ok(AuditOptions {
        duplicates_only,
        include_system: has_flag(rest, "--include-system"),
        fail_on,
    })
}

fn audit_exit(output: ExitCode, matches: usize) -> ExitCode {
    if output == ExitCode::SUCCESS && matches > 0 {
        ExitCode::FAILURE
    } else {
        output
    }
}

pub(crate) fn run_cli_audit(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_audit_options(rest, loc) {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let settings = AppSettings::load();
    let apps = scan_installed_apps_with_progress(
        opts.scan_system_apps(settings.scan_system_apps),
        settings.deep_pro_mode,
        |_, _, _| {},
    );

    if opts.duplicates_only {
        let dupes = detect_duplicate_apps(&apps);
        if as_json {
            return print_json(serialize_pretty_json(&dupes));
        }
        if dupes.is_empty() {
            cli_println!(
                "{}",
                pick_for(
                    loc,
                    "未检测到重复安装的应用副本",
                    "No duplicate app installations detected",
                )
            );
            return ExitCode::SUCCESS;
        }
        cli_println!(
            "{}",
            match loc {
                Locale::ZhHans => format!("检测到 {} 组重复安装应用：", dupes.len()),
                Locale::En => format!("Detected {} duplicate app groups:", dupes.len()),
            }
        );
        for g in &dupes {
            cli_println!(
                "  - {} ({}) · ~{}",
                sanitize_terminal_text(&g.display_name),
                sanitize_terminal_text(&g.bundle_id),
                format_size(g.reclaimable_bytes)
            );
            for copy in &g.copies {
                cli_println!(
                    "      * v{}  {:>9}  {}",
                    sanitize_terminal_text(&copy.version),
                    format_size(copy.total_bytes),
                    sanitize_terminal_text(&copy.path)
                );
            }
        }
        return ExitCode::SUCCESS;
    }

    let report = run_security_audit(&apps, opts.include_system);
    let matches = opts
        .fail_on
        .map_or(0, |level| report.count_at_or_above(level));
    // 输出函数可能因下游管道关闭提前结束，仍须返回已确定的风险状态。
    let output = if as_json {
        print_json(serialize_pretty_json(&report))
    } else {
        print_audit_text(&report, opts.fail_on, matches, loc)
    };
    audit_exit(output, matches)
}

fn print_audit_text(
    report: &SecurityAuditReport,
    threshold: Option<AuditRiskLevel>,
    matches: usize,
    loc: Locale,
) -> ExitCode {
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "安全与隐私审计完成：共审计 {} 款应用（已公证 {} · 未签名/Ad-hoc {} · 未公证 {} · 系统扩展 {} · 重复副本 {} 组）",
                report.audited_apps,
                report.notarized_count,
                report.unsigned_or_adhoc_count,
                report.not_notarized_count,
                report.system_extension_count,
                report.duplicates.len()
            ),
            Locale::En => format!(
                "Security Audit complete: {} apps audited ({} notarized · {} unsigned/ad-hoc · {} unnotarized · {} system ext · {} duplicate groups)",
                report.audited_apps,
                report.notarized_count,
                report.unsigned_or_adhoc_count,
                report.not_notarized_count,
                report.system_extension_count,
                report.duplicates.len()
            ),
        }
    );
    let limit = if let Some(level) = threshold {
        let label = level.label_for(loc);
        let summary = match loc {
            Locale::ZhHans => format!("{label}及以上共 {matches} 项"),
            Locale::En => format!("{matches} at or above {label}"),
        };
        cli_println!("{summary}");
        report.items.len()
    } else {
        20
    };
    for item in report.items.iter().take(limit) {
        cli_println!(
            "  - [{}] {} ({}) · {}",
            item.risk_level.label_for(loc),
            sanitize_terminal_text(&item.name),
            sanitize_terminal_text(&item.bundle_id),
            sanitize_terminal_text(&item.notarized_status)
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::apfs_snapshots::{ApfsSnapshotCreateOutput, ApfsSnapshotsReport};

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn audit_threshold_is_checked_before_scanning_and_preserves_saved_scope() {
        for loc in [Locale::ZhHans, Locale::En] {
            let plain = parse_audit_options(&[], loc).expect("defaults");
            assert_eq!(plain.fail_on, None);
            assert!(!plain.scan_system_apps(false));
            assert!(plain.scan_system_apps(true));
            let high = parse_audit_options(
                &vec_s(&["--fail-on", "high", "--include-system", "--json"]),
                loc,
            )
            .expect("explicit system scan");
            assert!(high.scan_system_apps(false) && high.include_system);
            assert_eq!(high.fail_on, Some(AuditRiskLevel::High));
            let attention = parse_audit_options(&vec_s(&["--fail-on=attention"]), loc)
                .expect("attention threshold");
            assert_eq!(attention.fail_on, Some(AuditRiskLevel::Attention));
            assert!(crate::cli::help_text(loc).contains("--fail-on <high|attention>"));
            for args in [
                vec_s(&["--fail-on", "clean"]),
                vec_s(&["--fail-on=unknown"]),
                vec_s(&["--fail-on="]),
                vec_s(&["--fail-on", "--json"]),
                vec_s(&["--fail-on=attention", "--fail-on", "high"]),
                vec_s(&["--fail-on=high", "--duplicates-only"]),
                vec_s(&["--fail-on=high", "extra"]),
            ] {
                assert!(parse_audit_options(&args, loc).is_err());
            }
        }
    }

    #[test]
    fn audit_exit_keeps_output_errors_and_threshold_failures() {
        assert_eq!(audit_exit(ExitCode::SUCCESS, 0), ExitCode::SUCCESS);
        assert_eq!(audit_exit(ExitCode::SUCCESS, 1), ExitCode::FAILURE);
        assert_eq!(audit_exit(ExitCode::FAILURE, 0), ExitCode::FAILURE);
        assert_eq!(audit_exit(ExitCode::from(3u8), 2), ExitCode::from(3u8));
    }

    #[test]
    fn evolution_cli_flag_validation_rejects_unknown_flags() {
        assert!(
            validate_flags(
                &vec_s(&["--min-mb", "50", "--limit", "10", "--json"]),
                &["--json"],
                &["--min-mb", "--limit"]
            )
            .is_ok()
        );
        assert!(
            validate_flags(&vec_s(&["--bogus"]), &["--json"], &["--min-mb", "--limit"]).is_err()
        );
        assert!(
            validate_flags(
                &vec_s(&["--record", "--json"]),
                &["--record", "--json"],
                &[]
            )
            .is_ok()
        );
        assert!(
            validate_flags(
                &vec_s(&["--duplicates-only", "--include-system", "--json"]),
                &["--duplicates-only", "--include-system", "--json"],
                &[]
            )
            .is_ok()
        );
        assert!(
            validate_flags(
                &vec_s(&["--create", "--json"]),
                &["--create", "--json"],
                &[]
            )
            .is_ok()
        );
        assert!(validate_flags(&vec_s(&["--unknown"]), &["--create", "--json"], &[]).is_err());
    }

    #[test]
    fn snapshots_create_cli_output_serializes_created_message_and_report() {
        let payload = ApfsSnapshotCreateOutput {
            created_message: "Created local APFS snapshot: 2026-12-31 20:45:00".to_string(),
            report: ApfsSnapshotsReport {
                volume: "/".to_string(),
                available: true,
                snapshots: Vec::new(),
                volume_total_bytes: 1000,
                volume_available_bytes: 500,
                error: None,
            },
        };
        let json = serialize_pretty_json(&payload).expect("serialize");
        assert!(json.contains("\"created_message\""));
        assert!(json.contains("Created local APFS snapshot: 2026-12-31 20:45:00"));
        assert!(json.contains("\"report\""));
        assert!(json.contains("\"volume\": \"/\""));
    }
}
