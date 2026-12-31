//! 无头 CLI 进化功能子命令：`large-files`、`snapshots`、`trend`、`audit`。

use std::process::ExitCode;

use appcycle_core::apfs_snapshots::{
    ApfsSnapshotCreateOutput, create_local_apfs_snapshot, list_local_apfs_snapshots,
};
use appcycle_core::large_files::scan_large_files;
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::security_audit::{detect_duplicate_apps, run_security_audit};
use appcycle_core::storage_trend::{
    build_current_baseline, diff_storage_snapshots, format_elapsed_for, format_signed_bytes,
    load_baselines, record_manual_baseline,
};
use appcycle_core::{AppSettings, format_size, scan_local_full, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, parse_u32_flag, print_json, validate_flags};
use crate::i18n::{Locale, current_locale, pick_for};

fn reject_unexpected_positionals(args: &[String], value_flags: &[&str]) -> Result<(), String> {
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

/// `appcycle large-files [--min-mb N] [--limit N] [--json]`
pub(crate) fn run_cli_large_files(rest: &[String], as_json: bool) -> ExitCode {
    if let Err(e) = validate_flags(rest, &["--json"], &["--min-mb", "--limit"])
        .and_then(|()| reject_unexpected_positionals(rest, &["--min-mb", "--limit"]))
    {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    let min_mb = match parse_u32_flag(rest, "--min-mb", 100) {
        Ok(v) => v as u64,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let limit = match parse_u32_flag(rest, "--limit", 30) {
        Ok(0) => {
            eprintln!(
                "{}",
                crate::i18n::cli::err_limit_must_be_positive(current_locale())
            );
            return ExitCode::FAILURE;
        }
        Ok(v) => (v as usize).min(500),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };

    let report = scan_large_files(min_mb, limit);
    if as_json {
        return print_json(serialize_pretty_json(&report));
    }

    let loc = current_locale();
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "大文件雷达 (>= {} MB): 共发现 {} 个文件，物理总占用 {}",
                min_mb,
                report.items.len(),
                format_size(report.total_bytes)
            ),
            Locale::En => format!(
                "Large Files (>= {} MB): {} files found, {} allocated total",
                min_mb,
                report.items.len(),
                format_size(report.total_bytes)
            ),
        }
    );
    for item in &report.items {
        cli_println!(
            "  - {:>9}  [{}]  {}  ({})",
            format_size(item.size_bytes),
            item.kind.label_for(loc),
            sanitize_terminal_text(&item.path),
            sanitize_terminal_text(&item.age_label)
        );
    }
    ExitCode::SUCCESS
}

/// `appcycle snapshots [--create] [--json]`
pub(crate) fn run_cli_snapshots(rest: &[String], as_json: bool) -> ExitCode {
    if let Err(e) = validate_flags(rest, &["--create", "--json"], &[])
        .and_then(|()| reject_unexpected_positionals(rest, &[]))
    {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }

    let loc = current_locale();
    let created_message = if has_flag(rest, "--create") {
        match create_local_apfs_snapshot() {
            Ok(msg) => Some(msg),
            Err(err) => {
                eprintln!("{}", sanitize_terminal_text(&err));
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };

    let report = list_local_apfs_snapshots();
    if as_json {
        return match created_message {
            Some(msg) => {
                let payload = ApfsSnapshotCreateOutput {
                    created_message: msg,
                    report,
                };
                print_json(serialize_pretty_json(&payload))
            }
            None => print_json(serialize_pretty_json(&report)),
        };
    }

    if let Some(msg) = &created_message {
        cli_println!("{}", sanitize_terminal_text(msg));
    }

    if let Some(err) = &report.error {
        eprintln!("{}", sanitize_terminal_text(err));
        return ExitCode::FAILURE;
    }
    if report.snapshots.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "根卷 / 当前未发现本地 APFS 快照",
                "No local APFS snapshots found on /",
            )
        );
        return ExitCode::SUCCESS;
    }
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "APFS 本地快照 ({} 个 · 根卷可用 {})",
                report.snapshots.len(),
                format_size(report.volume_available_bytes)
            ),
            Locale::En => format!(
                "APFS Local Snapshots ({} found · {} available on /)",
                report.snapshots.len(),
                format_size(report.volume_available_bytes)
            ),
        }
    );
    for snap in &report.snapshots {
        cli_println!(
            "  - {}  [{}]  {}",
            sanitize_terminal_text(&snap.display_time),
            sanitize_terminal_text(&snap.source),
            sanitize_terminal_text(&snap.id)
        );
    }
    ExitCode::SUCCESS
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

    let baselines = load_baselines();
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
                diff.baseline_label,
                format_elapsed_for(diff.elapsed_secs, loc)
            ),
            Locale::En => format!(
                "Storage Trend (baseline {} · {})",
                diff.baseline_label,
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

/// `appcycle audit [--duplicates-only] [--include-system] [--json]`
pub(crate) fn run_cli_audit(rest: &[String], as_json: bool) -> ExitCode {
    if let Err(e) = validate_flags(
        rest,
        &["--duplicates-only", "--include-system", "--json"],
        &[],
    )
    .and_then(|()| reject_unexpected_positionals(rest, &[]))
    {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    let settings = AppSettings::load();
    let snap = scan_local_full(&settings);
    let loc = current_locale();

    if has_flag(rest, "--duplicates-only") {
        let dupes = detect_duplicate_apps(&snap.apps);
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

    let include_sys = has_flag(rest, "--include-system");
    let report = run_security_audit(&snap.apps, include_sys);
    if as_json {
        return print_json(serialize_pretty_json(&report));
    }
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
    for item in report.items.iter().take(20) {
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
    use appcycle_core::apfs_snapshots::ApfsSnapshotsReport;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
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
