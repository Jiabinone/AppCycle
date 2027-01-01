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
use appcycle_core::large_files::LargeFilesReport;
use appcycle_core::large_files::duplicates::total_duplicate_reclaimable_bytes;
use appcycle_core::large_files::filter::{
    LargeFileQueryFilter, parse_large_file_kind_arg, scan_matching_large_files,
};
use appcycle_core::large_files::report::format_large_files_markdown;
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
    let files = report.items.len();
    lines.push(match loc {
        Locale::ZhHans => format!(
            "大文件雷达 (>= {} MB): 共发现 {} 个文件，物理总占用 {}",
            min_mb,
            report.items.len(),
            format_size(report.total_bytes)
        ),
        Locale::En => format!(
            "Large Files (>= {min_mb} MB): {files} {} found, {} allocated total",
            if files == 1 { "file" } else { "files" },
            format_size(report.total_bytes)
        ),
    });

    if !report.duplicate_groups.is_empty() {
        let reclaimable = total_duplicate_reclaimable_bytes(&report.duplicate_groups);
        let groups = report.duplicate_groups.len();
        lines.push(match loc {
            Locale::ZhHans => format!(
                "  精确重复副本：{} 组，可释放冗余空间 {}",
                report.duplicate_groups.len(),
                format_size(reclaimable)
            ),
            Locale::En => format!(
                "  Exact duplicates: {groups} {}, {} reclaimable",
                if groups == 1 { "group" } else { "groups" },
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

    let dir = opts.dir.as_deref().map(expand_home);
    let result = scan_matching_large_files(dir.as_deref(), opts.min_mb, opts.limit, &opts.filter);
    let filtered = match result {
        Ok(report) => report,
        Err(e) => return err_exit(&e),
    };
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

fn snapshot_list_error(report: &ApfsSnapshotsReport, loc: Locale) -> &str {
    report
        .error
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            pick_for(
                loc,
                "无法读取本机 APFS 快照",
                "Unable to read local APFS snapshots",
            )
        })
}

fn snapshot_list_header(report: &ApfsSnapshotsReport, loc: Locale) -> Result<String, String> {
    if !report.has_snapshot_list() {
        return Err(snapshot_list_error(report, loc).to_string());
    }
    let avail = report.available_space_text(loc);
    let n = report.snapshots.len();
    Ok(match (loc, n) {
        (Locale::ZhHans, 0) => format!("根卷 / 当前未发现本地 APFS 快照 · 可用空间 {avail}"),
        (Locale::En, 0) => format!("No local APFS snapshots found on / · Free space {avail}"),
        (Locale::ZhHans, _) => format!("APFS 本地快照 ({n} 个 · 根卷可用 {avail})"),
        (Locale::En, _) => format!("APFS Local Snapshots ({n} found · Free space on / {avail})"),
    })
}

fn print_snapshots_text_list(report: &ApfsSnapshotsReport, loc: Locale) -> ExitCode {
    let header = match snapshot_list_header(report, loc) {
        Ok(text) => text,
        Err(err) => return err_exit(&err),
    };
    cli_println!("{header}");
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
    let listed = report.has_snapshot_list();
    if opts.policy.is_some() && !opts.as_json && !listed {
        return err_exit(snapshot_list_error(&report, loc));
    }
    let snapshots = if listed {
        report.snapshots.as_slice()
    } else {
        &[]
    };
    let plan = opts
        .policy
        .map(|p| plan_apfs_retention(snapshots, p, current_local_epoch_secs()));

    // JSON 仍需输出错误报告，但枚举失败时不能执行或报告一次成功的空裁剪。
    let prune_res = match (&plan, opts.apply && listed) {
        (Some(p), true) if p.delete_tokens.is_empty() => Some(ApfsBatchPruneResult::default()),
        (Some(p), true) => Some(prune_apfs_snapshots_by_tokens(&p.delete_tokens)),
        _ => None,
    };
    let has_failures = !listed || prune_res.as_ref().is_some_and(|r| !r.failed.is_empty());

    if opts.as_json {
        let code = match plan {
            Some(p) => {
                let summary = if listed {
                    format_retention_plan_summary(&p, loc)
                } else {
                    snapshot_list_error(&report, loc).to_string()
                };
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
        return if has_failures {
            ExitCode::FAILURE
        } else {
            code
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
#[path = "cli_evolution_ops/tests.rs"]
mod tests;
