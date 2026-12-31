//! 无头 CLI 空间审计与 APFS 快照运维子命令：`large-files` 与 `snapshots`。

use std::collections::HashMap;
use std::process::ExitCode;

use appcycle_core::apfs_snapshots::retention::{
    ApfsBatchPruneResult, ApfsRetentionPlan, ApfsRetentionPolicy, current_local_epoch_secs,
    format_retention_plan_summary, plan_apfs_retention, prune_apfs_snapshots_by_tokens,
};
use appcycle_core::apfs_snapshots::{
    ApfsSnapshotCreateOutput, ApfsSnapshotsReport, create_local_apfs_snapshot,
    format_apfs_snapshots_markdown, list_local_apfs_snapshots,
};
use appcycle_core::fs_utils::{escape_markdown_cell, expand_home};
use appcycle_core::large_files::duplicates::total_duplicate_reclaimable_bytes;
use appcycle_core::large_files::filter::{
    LargeFileQueryFilter, filter_large_files_report, parse_large_file_kind_arg,
};
use appcycle_core::large_files::report::format_large_files_markdown;
use appcycle_core::large_files::{
    LargeFilesReport, scan_large_files, scan_large_files_in_custom_dir,
};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::{format_size, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, parse_u32_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

const LF_BOOL: &[&str] = &["--duplicates", "--markdown", "--json"];
const LF_VAL: &[&str] = &["--dir", "--min-mb", "--limit", "--kind", "--stale-days"];
const SNAP_BOOL: &[&str] = &["--create", "--apply", "--yes", "--markdown", "--json"];
const SNAP_VAL: &[&str] = &["--prune-keep", "--prune-older-days"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LargeFilesCliOptions {
    pub dir: Option<String>,
    pub min_mb: u64,
    pub limit: usize,
    pub filter: LargeFileQueryFilter,
    pub as_markdown: bool,
    pub as_json: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SnapshotsCliOptions {
    pub create: bool,
    pub policy: Option<ApfsRetentionPolicy>,
    pub apply: bool,
    pub yes: bool,
    pub as_markdown: bool,
    pub as_json: bool,
}

fn format_snapshots_ops_json(
    created_message: Option<&str>,
    dry_run: bool,
    report: &ApfsSnapshotsReport,
    plan: &ApfsRetentionPlan,
    plan_summary: &str,
    prune: Option<&ApfsBatchPruneResult>,
) -> Result<String, String> {
    let indent = |s: String| s.replace('\n', "\n  ");
    let mut parts = Vec::new();
    if let Some(msg) = created_message {
        parts.push(format!(
            "  \"created_message\": {}",
            serialize_pretty_json(&msg)?
        ));
    }
    parts.push(format!("  \"dry_run\": {dry_run}"));
    parts.push(format!(
        "  \"report\": {}",
        indent(serialize_pretty_json(report)?)
    ));
    parts.push(format!(
        "  \"plan\": {}",
        indent(serialize_pretty_json(plan)?)
    ));
    parts.push(format!(
        "  \"plan_summary\": {}",
        serialize_pretty_json(&plan_summary)?
    ));
    if let Some(res) = prune {
        let mut failed = Vec::with_capacity(res.failed.len());
        for (tok, err) in &res.failed {
            failed.push(format!(
                "{{\"date_token\": {}, \"error\": {}}}",
                serialize_pretty_json(tok)?,
                serialize_pretty_json(err)?
            ));
        }
        parts.push(format!(
            "  \"prune\": {{\n    \"deleted\": {},\n    \"failed\": [{}]\n  }}",
            res.deleted,
            failed.join(", ")
        ));
    }
    Ok(format!("{{\n{}\n}}", parts.join(",\n")))
}

fn parse_optional_nonempty_flag(
    args: &[String],
    flag: &str,
    value_flags: &[&str],
    loc: Locale,
) -> Result<Option<String>, String> {
    let Some(raw) = super::find_flag_raw_value(args, flag, value_flags, loc)? else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(match loc {
            Locale::ZhHans => format!("选项 {flag} 不能为空"),
            Locale::En => format!("Option {flag} cannot be empty"),
        });
    }
    Ok(Some(trimmed.to_string()))
}

fn parse_optional_u32_flag(
    args: &[String],
    flag: &str,
    value_flags: &[&str],
    loc: Locale,
) -> Result<Option<u32>, String> {
    let Some(raw) = super::find_flag_raw_value(args, flag, value_flags, loc)? else {
        return Ok(None);
    };
    raw.parse::<u32>()
        .map(Some)
        .map_err(|_| i18n_cli::err_flag_invalid_u32(flag, &sanitize_terminal_text(raw), loc))
}

fn err_exit(msg: &str) -> ExitCode {
    eprintln!("{}", sanitize_terminal_text(msg));
    ExitCode::FAILURE
}

fn check_format_flags(rest: &[String], as_json: bool, loc: Locale) -> Result<(bool, bool), String> {
    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(pick_for(
            loc,
            "选项 --json 与 --markdown 不能同时使用，请择一指定",
            "Options --json and --markdown cannot be used together",
        )
        .to_string());
    }
    Ok((json_flag, as_markdown))
}

/// 解析并严格校验 `appcycle large-files` 参数。
pub(crate) fn parse_large_files_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<LargeFilesCliOptions, String> {
    validate_flags(rest, LF_BOOL, LF_VAL)?;
    super::reject_unexpected_positionals(rest, LF_VAL)?;
    let (json_flag, as_markdown) = check_format_flags(rest, as_json, loc)?;

    let dir = parse_optional_nonempty_flag(rest, "--dir", LF_VAL, loc)?;
    let min_mb = parse_u32_flag(rest, "--min-mb", 100)? as u64;
    let limit = match parse_u32_flag(rest, "--limit", 30)? {
        0 => return Err(i18n_cli::err_limit_must_be_positive(loc).to_string()),
        v => (v as usize).min(500),
    };
    let kind = match parse_optional_nonempty_flag(rest, "--kind", LF_VAL, loc)? {
        Some(raw) => Some(parse_large_file_kind_arg(&raw)?),
        None => None,
    };
    let stale_days = parse_optional_u32_flag(rest, "--stale-days", LF_VAL, loc)?;
    Ok(LargeFilesCliOptions {
        dir,
        min_mb,
        limit,
        filter: LargeFileQueryFilter {
            kind,
            stale_days,
            duplicates_only: has_flag(rest, "--duplicates"),
        },
        as_markdown,
        as_json: json_flag,
    })
}

fn check_positive_opt(val: Option<u32>, flag: &str, loc: Locale) -> Result<Option<u32>, String> {
    if val == Some(0) {
        return Err(match loc {
            Locale::ZhHans => format!("选项 {flag} 必须大于 0"),
            Locale::En => format!("Option {flag} must be greater than 0"),
        });
    }
    Ok(val)
}

/// 解析并严格校验 `appcycle snapshots` 参数及安全门禁。
pub(crate) fn parse_snapshots_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<SnapshotsCliOptions, String> {
    validate_flags(rest, SNAP_BOOL, SNAP_VAL)?;
    super::reject_unexpected_positionals(rest, SNAP_VAL)?;
    let (json_flag, as_markdown) = check_format_flags(rest, as_json, loc)?;

    let prune_keep = check_positive_opt(
        parse_optional_u32_flag(rest, "--prune-keep", SNAP_VAL, loc)?,
        "--prune-keep",
        loc,
    )?;
    let prune_older_days = check_positive_opt(
        parse_optional_u32_flag(rest, "--prune-older-days", SNAP_VAL, loc)?,
        "--prune-older-days",
        loc,
    )?;
    if prune_keep.is_some() && prune_older_days.is_some() {
        return Err(pick_for(
            loc,
            "选项 --prune-keep 与 --prune-older-days 互斥，请仅指定一种保留策略",
            "Options --prune-keep and --prune-older-days are mutually exclusive",
        )
        .into());
    }

    let policy = prune_keep
        .map(|n| ApfsRetentionPolicy::KeepLatest(n as usize))
        .or_else(|| {
            prune_older_days
                .map(|d| ApfsRetentionPolicy::KeepWithinHours(u64::from(d).saturating_mul(24)))
        });

    let (apply, yes) = (has_flag(rest, "--apply"), has_flag(rest, "--yes"));
    if apply && policy.is_none() {
        return Err(pick_for(
            loc,
            "选项 --apply 必须搭配 --prune-keep N 或 --prune-older-days N 使用",
            "Option --apply requires --prune-keep N or --prune-older-days N",
        )
        .into());
    }
    if apply && !yes {
        return Err(pick_for(
            loc,
            "安全拦截：批量删除 APFS 本地快照不可撤销，请先预览再追加 --apply --yes 确认执行",
            "Safety check: pruning APFS snapshots is irreversible; review dry-run then pass --apply --yes",
        )
        .into());
    }

    Ok(SnapshotsCliOptions {
        create: has_flag(rest, "--create"),
        policy,
        apply,
        yes,
        as_markdown,
        as_json: json_flag,
    })
}

fn format_large_files_text_lines(
    report: &LargeFilesReport,
    min_mb: u64,
    loc: Locale,
) -> Vec<String> {
    let mut lines = Vec::with_capacity(report.items.len() + 2);
    lines.push(match loc {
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
    });

    if !report.duplicate_groups.is_empty() {
        let reclaimable = total_duplicate_reclaimable_bytes(&report.duplicate_groups);
        lines.push(match loc {
            Locale::ZhHans => format!(
                "  精确重复副本：{} 组，可释放冗余空间 {}",
                report.duplicate_groups.len(),
                format_size(reclaimable)
            ),
            Locale::En => format!(
                "  Exact duplicates: {} groups, {} reclaimable",
                report.duplicate_groups.len(),
                format_size(reclaimable)
            ),
        });
    }

    for item in &report.items {
        lines.push(format!(
            "  - {:>9}  [{}]  {}  ({})",
            format_size(item.size_bytes),
            item.kind.label_for(loc),
            sanitize_terminal_text(&item.path),
            sanitize_terminal_text(&item.age_label)
        ));
    }
    lines
}

/// `appcycle large-files [--dir <PATH>] [--min-mb N] [--limit N] [--kind <KIND>] [--stale-days N] [--duplicates] [--markdown] [--json]`
pub(crate) fn run_cli_large_files(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_large_files_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => return err_exit(&e),
    };

    let raw_report = match opts.dir.as_deref() {
        Some(dir) => {
            match scan_large_files_in_custom_dir(&expand_home(dir), opts.min_mb, opts.limit) {
                Ok(r) => r,
                Err(e) => return err_exit(&e),
            }
        }
        None => scan_large_files(opts.min_mb, opts.limit),
    };

    let filtered = filter_large_files_report(&raw_report, &opts.filter);
    if opts.as_json {
        return print_json(serialize_pretty_json(&filtered));
    }
    if opts.as_markdown {
        let md = format_large_files_markdown(&filtered, &filtered.items, loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        return ExitCode::SUCCESS;
    }
    for line in format_large_files_text_lines(&filtered, opts.min_mb, loc) {
        cli_println!("{}", line);
    }
    ExitCode::SUCCESS
}

fn format_snapshots_markdown_ops(
    report: &ApfsSnapshotsReport,
    created_message: Option<&str>,
    plan: Option<&ApfsRetentionPlan>,
    prune: Option<&ApfsBatchPruneResult>,
    loc: Locale,
) -> String {
    use std::fmt::Write as _;
    let mut md = created_message
        .map(|m| format!("> {}\n\n", escape_markdown_cell(m)))
        .unwrap_or_default();
    md.push_str(&format_apfs_snapshots_markdown(report, loc));
    let join = |toks: &[String]| {
        toks.iter()
            .map(|t| format!("`{}`", escape_markdown_cell(t)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if let Some(p) = plan {
        let hdr = pick_for(
            loc,
            "\n## 保留策略预演摘要\n",
            "\n## Retention Policy Plan\n",
        );
        let _ = writeln!(
            md,
            "{hdr}\n- {}",
            escape_markdown_cell(&format_retention_plan_summary(p, loc))
        );
        if !p.keep_tokens.is_empty() {
            let _ = writeln!(
                md,
                "- {} {}",
                pick_for(loc, "保留令牌：", "Keep tokens:"),
                join(&p.keep_tokens)
            );
        }
        if !p.delete_tokens.is_empty() {
            let _ = writeln!(
                md,
                "- {} {}",
                pick_for(loc, "待清理令牌：", "Prune tokens:"),
                join(&p.delete_tokens)
            );
        }
    }
    if let Some(res) = prune {
        let hdr = pick_for(loc, "\n## 裁剪执行结果\n", "\n## Prune Execution Result\n");
        let _ = writeln!(md, "{hdr}");
        let _ = match loc {
            Locale::ZhHans => writeln!(
                md,
                "- 已清理：{} 份\n- 失败：{} 份",
                res.deleted,
                res.failed.len()
            ),
            Locale::En => writeln!(
                md,
                "- Deleted: {}\n- Failed: {}",
                res.deleted,
                res.failed.len()
            ),
        };
        for (tok, err) in &res.failed {
            let _ = writeln!(
                md,
                "  - `{}`: {}",
                escape_markdown_cell(tok),
                escape_markdown_cell(err)
            );
        }
    }
    md
}

fn format_snapshots_plan_text_lines(
    report: &ApfsSnapshotsReport,
    plan: &ApfsRetentionPlan,
    dry_run: bool,
    loc: Locale,
) -> Vec<String> {
    let by_tok: HashMap<&str, &str> = report
        .snapshots
        .iter()
        .map(|s| (s.date_token.as_str(), s.display_time.as_str()))
        .collect();
    let fmt_tok = |tok: &str| match by_tok.get(tok) {
        Some(d) if !d.trim().is_empty() => format!(
            "{} ({})",
            sanitize_terminal_text(tok),
            sanitize_terminal_text(d)
        ),
        _ => sanitize_terminal_text(tok),
    };
    let prefix = if dry_run {
        pick_for(loc, "[预演] ", "[Dry-run] ")
    } else {
        ""
    };
    let mut lines = vec![format!(
        "{prefix}{}",
        format_retention_plan_summary(plan, loc)
    )];
    if dry_run && !plan.delete_tokens.is_empty() {
        lines.push(
            pick_for(
                loc,
                "  提示：当前仅只读预演，追加 --apply --yes 将执行清理。",
                "  Note: Read-only preview; pass --apply --yes to prune.",
            )
            .into(),
        );
    }
    let keep_tag = pick_for(loc, "保留", "KEEP");
    for tok in &plan.keep_tokens {
        lines.push(format!("  [{keep_tag}] {}", fmt_tok(tok)));
    }
    let del_tag = if dry_run {
        pick_for(loc, "待清理", "PRUNE")
    } else {
        pick_for(loc, "清理目标", "TARGET")
    };
    for tok in &plan.delete_tokens {
        lines.push(format!("  [{del_tag}] {}", fmt_tok(tok)));
    }
    lines
}

fn print_snapshots_text_list(report: &ApfsSnapshotsReport, loc: Locale) -> ExitCode {
    if let Some(err) = &report.error {
        return err_exit(err);
    }
    if report.snapshots.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "根卷 / 当前未发现本地 APFS 快照",
                "No local APFS snapshots found on /"
            )
        );
        return ExitCode::SUCCESS;
    }
    let avail = format_size(report.volume_available_bytes);
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "APFS 本地快照 ({} 个 · 根卷可用 {avail})",
                report.snapshots.len()
            ),
            Locale::En => format!(
                "APFS Local Snapshots ({} found · {avail} available on /)",
                report.snapshots.len()
            ),
        }
    );
    for s in &report.snapshots {
        cli_println!(
            "  - {}  [{}]  {}",
            sanitize_terminal_text(&s.display_time),
            sanitize_terminal_text(&s.source),
            sanitize_terminal_text(&s.id)
        );
    }
    ExitCode::SUCCESS
}

/// `appcycle snapshots [--create] [--prune-keep N | --prune-older-days N] [--apply] [--yes] [--markdown] [--json]`
pub(crate) fn run_cli_snapshots(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_snapshots_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => return err_exit(&e),
    };
    let created_message = if opts.create {
        match create_local_apfs_snapshot() {
            Ok(msg) => Some(msg),
            Err(err) => return err_exit(&err),
        }
    } else {
        None
    };

    let report = list_local_apfs_snapshots();
    let plan = opts
        .policy
        .map(|p| plan_apfs_retention(&report.snapshots, p, current_local_epoch_secs()));
    if plan.is_some()
        && let Some(err) = report
            .error
            .as_deref()
            .filter(|_| report.snapshots.is_empty() && !opts.as_json)
    {
        return err_exit(err);
    }

    let prune_res = match (&plan, opts.apply) {
        (Some(p), true) if p.delete_tokens.is_empty() => Some(ApfsBatchPruneResult::default()),
        (Some(p), true) => Some(prune_apfs_snapshots_by_tokens(&p.delete_tokens)),
        _ => None,
    };
    let prune_failed = prune_res.as_ref().is_some_and(|r| !r.failed.is_empty());
    let has_failures = prune_failed || (plan.is_none() && report.error.is_some());

    if opts.as_json {
        let code = match plan {
            Some(p) => {
                let summary = format_retention_plan_summary(&p, loc);
                print_json(format_snapshots_ops_json(
                    created_message.as_deref(),
                    !opts.apply,
                    &report,
                    &p,
                    &summary,
                    prune_res.as_ref(),
                ))
            }
            None => match created_message {
                Some(msg) => print_json(serialize_pretty_json(&ApfsSnapshotCreateOutput {
                    created_message: msg,
                    report,
                })),
                None => print_json(serialize_pretty_json(&report)),
            },
        };
        return if code != ExitCode::SUCCESS || prune_failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    if opts.as_markdown {
        let md = format_snapshots_markdown_ops(
            &report,
            created_message.as_deref(),
            plan.as_ref(),
            prune_res.as_ref(),
            loc,
        );
        cli_println!("{}", md.trim_end_matches('\n'));
        return if has_failures {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    if let Some(msg) = &created_message {
        cli_println!("{}", sanitize_terminal_text(msg));
    }
    let Some(p) = &plan else {
        return print_snapshots_text_list(&report, loc);
    };
    for line in format_snapshots_plan_text_lines(&report, p, !opts.apply, loc) {
        cli_println!("{}", line);
    }
    if let Some(res) = &prune_res {
        cli_println!(
            "{}",
            match loc {
                Locale::ZhHans => format!(
                    "APFS 快照清理完成：已删除 {} 份，失败 {} 份",
                    res.deleted,
                    res.failed.len()
                ),
                Locale::En => format!(
                    "APFS snapshot prune complete: {} deleted, {} failed",
                    res.deleted,
                    res.failed.len()
                ),
            }
        );
        for (tok, err) in &res.failed {
            eprintln!(
                "  [FAILED] {}: {}",
                sanitize_terminal_text(tok),
                sanitize_terminal_text(err)
            );
        }
    }
    if has_failures {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::apfs_snapshots::ApfsSnapshot;
    use appcycle_core::large_files::duplicates::DuplicateFileGroup;
    use appcycle_core::large_files::{LargeFileItem, LargeFileKind};

    fn sample_snap(token: &str) -> ApfsSnapshot {
        ApfsSnapshot {
            id: format!("com.apple.TimeMachine.{token}.local"),
            date_token: token.into(),
            display_time: format!("{} 20:00:00", &token[0..10]),
            age_label: "1h ago".into(),
            volume: "/".into(),
            source: "Time Machine".into(),
        }
    }

    fn make_lf_item(id: usize, name: &str, size_bytes: u64, age_days: u32) -> LargeFileItem {
        LargeFileItem {
            id,
            name: name.into(),
            path: format!("~/Downloads/{name}"),
            abs_path: format!("/tmp/{name}"),
            kind: LargeFileKind::AiModel,
            size_bytes,
            age_days,
            age_label: format!("{age_days} days ago"),
            selected: false,
        }
    }

    fn parse_lf(cmdline: &str, as_json: bool) -> Result<LargeFilesCliOptions, String> {
        let args: Vec<String> = cmdline.split_whitespace().map(str::to_string).collect();
        parse_large_files_options(&args, as_json, Locale::En)
    }

    fn parse_snap(cmdline: &str, as_json: bool) -> Result<SnapshotsCliOptions, String> {
        let args: Vec<String> = cmdline.split_whitespace().map(str::to_string).collect();
        parse_snapshots_options(&args, as_json, Locale::En)
    }

    #[test]
    fn parse_options_validates_large_files_and_snapshots_flags() {
        let opts = parse_lf(
            "--dir ~/Downloads --min-mb 250 --limit=40 --kind AI-Model --stale-days 30 --duplicates --markdown",
            false,
        )
        .expect("valid options");
        assert_eq!(
            (opts.dir.as_deref(), opts.min_mb, opts.limit),
            (Some("~/Downloads"), 250, 40)
        );
        assert_eq!(
            (opts.filter.kind, opts.filter.stale_days),
            (Some(LargeFileKind::AiModel), Some(30))
        );
        assert!(opts.filter.duplicates_only && opts.as_markdown && !opts.as_json);

        for bad in [
            "--json --markdown",
            "--limit 0",
            "--kind bogus",
            "/tmp/extra",
            "--bogus",
            "--stale-days abc",
            "--dir /tmp --dir=/var",
        ] {
            assert!(parse_lf(bad, false).is_err(), "{bad}");
        }
        assert!(
            parse_large_files_options(&["--dir".into(), "  ".into()], false, Locale::En).is_err()
        );

        let dry = parse_snap("--create --prune-keep 3 --markdown", false).expect("dry");
        assert!(dry.create && !dry.apply && dry.as_markdown);
        assert_eq!(dry.policy, Some(ApfsRetentionPolicy::KeepLatest(3)));

        let apply = parse_snap("--prune-older-days=7 --apply --yes --json", true).expect("apply");
        assert!(apply.apply && apply.yes && apply.as_json);
        assert_eq!(
            apply.policy,
            Some(ApfsRetentionPolicy::KeepWithinHours(168))
        );

        for bad in [
            "--prune-keep 3 --prune-older-days 7",
            "--json --markdown",
            "--prune-keep 0",
            "--prune-older-days 0",
            "--apply --yes",
            "--prune-keep 2 --apply",
            "extra",
            "--unknown",
        ] {
            assert!(parse_snap(bad, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn large_files_markdown_and_text_formatting_include_filtered_summary_and_duplicates() {
        let sz = 200 * 1024 * 1024;
        let report = LargeFilesReport {
            roots: vec!["~/Downloads".into()],
            min_bytes: 100 * 1024 * 1024,
            total_bytes: sz * 2,
            items: vec![
                make_lf_item(1, "a.gguf", sz, 40),
                make_lf_item(2, "b.gguf", sz, 40),
            ],
            duplicate_groups: vec![DuplicateFileGroup {
                group_id: 1,
                size_bytes: sz,
                paths: vec!["/tmp/a.gguf".into(), "/tmp/b.gguf".into()],
                keep_path: "/tmp/a.gguf".into(),
                redundant_paths: vec!["/tmp/b.gguf".into()],
                reclaimable_bytes: sz,
            }],
            ..Default::default()
        };
        let md = format_large_files_markdown(&report, &report.items, Locale::En);
        assert!(md.contains("# AppCycle Large Files Radar Report") && md.contains("a.gguf"));
        let zh = format_large_files_text_lines(&report, 100, Locale::ZhHans);
        let en = format_large_files_text_lines(&report, 100, Locale::En);
        assert!(zh.iter().any(|l| l.contains("精确重复副本：1 组")));
        assert!(en.iter().any(|l| l.contains("Exact duplicates: 1 groups")));
    }

    #[test]
    fn snapshots_plan_json_and_markdown_render_dry_run_and_apply_states() {
        let report = ApfsSnapshotsReport {
            volume: "/".into(),
            available: true,
            snapshots: vec![
                sample_snap("2026-12-31-200000"),
                sample_snap("2026-12-30-200000"),
            ],
            ..Default::default()
        };
        let plan = plan_apfs_retention(&report.snapshots, ApfsRetentionPolicy::KeepLatest(1), 0);
        let summary = format_retention_plan_summary(&plan, Locale::En);
        let md = format_snapshots_markdown_ops(&report, None, Some(&plan), None, Locale::En);
        assert!(
            md.contains("# APFS Local Snapshots Audit Report")
                && md.contains("## Retention Policy Plan")
        );
        assert!(md.contains("2026-12-31-200000") && md.contains("2026-12-30-200000"));

        let lines = format_snapshots_plan_text_lines(&report, &plan, true, Locale::ZhHans);
        assert!(
            lines[0].starts_with("[预演] ")
                && lines.iter().any(|l| l.contains("[保留]"))
                && lines.iter().any(|l| l.contains("[待清理]"))
        );

        let prune = ApfsBatchPruneResult {
            deleted: 1,
            failed: vec![("2026-12-30-200000".into(), "denied".into())],
        };
        let json = format_snapshots_ops_json(None, false, &report, &plan, &summary, Some(&prune))
            .expect("json");
        assert!(
            json.contains("\"dry_run\": false")
                && json.contains("\"delete_tokens\"")
                && json.contains("\"deleted\": 1")
                && json.contains("\"date_token\": \"2026-12-30-200000\"")
        );
    }
}
