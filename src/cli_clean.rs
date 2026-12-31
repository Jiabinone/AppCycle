//! 无头 CLI 安全清理子命令：`appcycle clean [--kind ...] [--all] [--limit N] [--apply] [--yes] [--json | --markdown]`。

use std::process::ExitCode;

use appcycle_core::cleanup::{
    CleanupApplyReport, CleanupPlan, CleanupPlanOptions, build_cleanup_plan, execute_cleanup_plan,
    format_cleanup_plan_markdown, parse_cleanup_kind_token,
};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::{
    AppSettings, CleanupKind, format_size, scan_local_full, serialize_pretty_json,
};

use crate::cli::{cli_println, has_flag, parse_u32_flag, print_json, validate_flags};
use crate::i18n::{Locale, current_locale, pick_for};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CleanCliOptions {
    pub kinds: Vec<CleanupKind>,
    pub include_all: bool,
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
            Locale::ZhHans => format!("clean 子命令不接受位置参数：{}", safe),
            Locale::En => format!(
                "The `clean` subcommand does not accept positional arguments: {}",
                safe
            ),
        });
    }
    Ok(())
}

fn parse_kind_tokens(
    raw_val: &str,
    kinds: &mut Vec<CleanupKind>,
    loc: Locale,
) -> Result<(), String> {
    for part in raw_val.split(',') {
        let trimmed = part.trim();
        let Some(kind) = parse_cleanup_kind_token(trimmed) else {
            let safe = sanitize_terminal_text(part);
            return Err(match loc {
                Locale::ZhHans => format!(
                    "无效的 --kind 分类 \"{}\"（支持：cache, orphan, installer, xcode, container, ai, ai-model）",
                    safe
                ),
                Locale::En => format!(
                    "Invalid --kind value \"{}\" (supported: cache, orphan, installer, xcode, container, ai, ai-model)",
                    safe
                ),
            });
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    Ok(())
}

fn parse_kinds_from_args(rest: &[String], loc: Locale) -> Result<Vec<CleanupKind>, String> {
    let mut kinds = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let cur = rest[i].as_str();
        if cur == "--kind" {
            let val = rest.get(i + 1).ok_or_else(|| match loc {
                Locale::ZhHans => "选项 --kind 缺少分类参数值".to_string(),
                Locale::En => "Option --kind requires a category value".to_string(),
            })?;
            parse_kind_tokens(val, &mut kinds, loc)?;
            i += 2;
            continue;
        }
        if let Some(raw_val) = cur.strip_prefix("--kind=") {
            parse_kind_tokens(raw_val, &mut kinds, loc)?;
        } else if cur == "--limit" {
            i += 2;
            continue;
        }
        i += 1;
    }
    Ok(kinds)
}

pub(crate) fn parse_clean_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<CleanCliOptions, String> {
    validate_flags(
        rest,
        &["--all", "--apply", "--yes", "--json", "--markdown"],
        &["--kind", "--limit"],
    )?;
    reject_unexpected_positionals(rest, &["--kind", "--limit"], loc)?;

    let kinds = parse_kinds_from_args(rest, loc)?;
    let limit = match parse_u32_flag(rest, "--limit", 50)? {
        0 => {
            return Err(pick_for(
                loc,
                "选项 --limit 必须大于 0",
                "Option --limit must be greater than 0",
            )
            .to_string());
        }
        n => n as usize,
    };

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

    Ok(CleanCliOptions {
        kinds,
        include_all: has_flag(rest, "--all"),
        limit,
        apply: has_flag(rest, "--apply"),
        yes: has_flag(rest, "--yes"),
        as_json: json_flag,
        as_markdown,
    })
}

pub(crate) fn validate_clean_apply_safety(
    opts: &CleanCliOptions,
    use_trash: bool,
    loc: Locale,
) -> Result<(), String> {
    if !opts.apply {
        return Ok(());
    }
    if (opts.include_all || !use_trash) && !opts.yes {
        return Err(match (loc, opts.include_all, !use_trash) {
            (Locale::ZhHans, true, true) => {
                "安全拦截：已开启 --all 且当前为永久删除模式（未启用废纸篓），请在核对预览清单后追加 --yes 明确确认执行。"
            }
            (Locale::ZhHans, true, false) => {
                "安全拦截：已开启 --all（包含高风险分类），请在核对预览清单后追加 --yes 明确确认执行。"
            }
            (Locale::ZhHans, false, true) => {
                "安全拦截：当前已关闭废纸篓保护（将永久删除），请在核对预览清单后追加 --yes 明确确认执行。"
            }
            (Locale::En, true, true) => {
                "Safety check: --all is enabled and Trash protection is disabled (permanent deletion). Review the preview and pass --yes to confirm."
            }
            (Locale::En, true, false) => {
                "Safety check: --all includes higher-risk cleanup categories. Review the preview and pass --yes to confirm."
            }
            (Locale::En, false, true) => {
                "Safety check: Trash protection is disabled (permanent deletion). Review the preview and pass --yes to confirm."
            }
            (_, false, false) => "",
        }
        .to_string());
    }
    Ok(())
}

fn format_preview_header(plan: &CleanupPlan, loc: Locale) -> String {
    let mode = if plan.safe_only {
        pick_for(loc, "安全预览模式", "Safe dry-run mode")
    } else {
        pick_for(loc, "--all 扩展预览模式", "--all extended dry-run mode")
    };
    let size = format_size(plan.matched_bytes);
    match loc {
        Locale::ZhHans => format!(
            "清理预览（{}）：命中 {} 项，预计可释放 {}（运行中跳过 {} · 非法路径拦截 {} · 策略跳过 {}；加 --apply 执行清理）",
            mode,
            plan.matched_count,
            size,
            plan.skipped_running_count,
            plan.skipped_unsafe_count,
            plan.skipped_policy_count
        ),
        Locale::En => format!(
            "Cleanup preview ({}): {} {} matched, {} reclaimable ({} running skipped · {} unsafe blocked · {} policy skipped; pass --apply to execute)",
            mode,
            plan.matched_count,
            if plan.matched_count == 1 {
                "item"
            } else {
                "items"
            },
            size,
            plan.skipped_running_count,
            plan.skipped_unsafe_count,
            plan.skipped_policy_count
        ),
    }
}

fn format_apply_summary(report: &CleanupApplyReport, loc: Locale) -> String {
    let reclaimed = format_size(report.reclaimed_bytes);
    let mode = if report.use_trash {
        pick_for(loc, "已移入废纸篓", "Moved to Trash")
    } else {
        pick_for(loc, "已永久删除", "Permanently deleted")
    };
    match loc {
        Locale::ZhHans => format!(
            "清理完成（{}）：成功处理 {} 项，释放 {}（失败 {} 项）",
            mode,
            report.cleaned_count,
            reclaimed,
            report.errors.len()
        ),
        Locale::En => format!(
            "Cleanup complete ({}): processed {} {}, reclaimed {} ({} failed)",
            mode,
            report.cleaned_count,
            if report.cleaned_count == 1 {
                "item"
            } else {
                "items"
            },
            reclaimed,
            report.errors.len()
        ),
    }
}

fn format_apply_markdown(report: &CleanupApplyReport, loc: Locale) -> String {
    let reclaimed = format_size(report.reclaimed_bytes);
    let mode = if report.use_trash {
        pick_for(loc, "移入废纸篓", "Move to Trash")
    } else {
        pick_for(loc, "永久删除", "Permanent Deletion")
    };
    let mut out = match loc {
        Locale::ZhHans => format!(
            "# AppCycle 清理执行报告\n\n- 删除方式：{}\n- 安全模式：{}\n- 成功清理：{} 项\n- 释放空间：{}\n- 失败项数：{}\n",
            mode,
            if report.safe_only {
                "是"
            } else {
                "否 (--all)"
            },
            report.cleaned_count,
            reclaimed,
            report.errors.len()
        ),
        Locale::En => format!(
            "# AppCycle Cleanup Execution Report\n\n- Deletion mode: {}\n- Safe mode: {}\n- Cleaned items: {}\n- Reclaimed space: {}\n- Errors: {}\n",
            mode,
            if report.safe_only {
                "Yes"
            } else {
                "No (--all)"
            },
            report.cleaned_count,
            reclaimed,
            report.errors.len()
        ),
    };
    if !report.errors.is_empty() {
        out.push_str(pick_for(loc, "\n## 错误明细\n", "\n## Errors\n"));
        for err in &report.errors {
            out.push_str(&format!("- {}\n", sanitize_terminal_text(err)));
        }
    }
    out
}

/// `appcycle clean [--kind cache|orphan|installer|xcode|container|ai] [--all] [--limit N] [--apply] [--yes] [--json | --markdown]`
pub(crate) fn run_cli_clean(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_clean_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    let settings = AppSettings::load();
    if let Err(e) = validate_clean_apply_safety(&opts, settings.use_trash, loc) {
        eprintln!("{}", e);
        return ExitCode::FAILURE;
    }

    let snap = scan_local_full(&settings);
    let running_apps: Vec<(String, String)> = snap
        .apps
        .iter()
        .filter(|a| a.running)
        .map(|a| (a.name.clone(), a.bundle_id.clone()))
        .collect();
    let plan_opts = CleanupPlanOptions {
        kinds: opts.kinds,
        safe_only: !opts.include_all,
        limit: opts.limit,
    };
    let plan = build_cleanup_plan(&snap.cleanup_items, &running_apps, &plan_opts);

    if opts.apply {
        let report = execute_cleanup_plan(&plan, settings.use_trash);
        if opts.as_json {
            let code = print_json(serialize_pretty_json(&report));
            return if !report.errors.is_empty() {
                ExitCode::FAILURE
            } else {
                code
            };
        }
        if opts.as_markdown {
            cli_println!(
                "{}",
                format_apply_markdown(&report, loc).trim_end_matches('\n')
            );
            return if report.errors.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        cli_println!("{}", format_apply_summary(&report, loc));
        for err in &report.errors {
            eprintln!("  ! {}", sanitize_terminal_text(err));
        }
        return if report.errors.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    if opts.as_json {
        return print_json(serialize_pretty_json(&plan));
    }
    if opts.as_markdown {
        cli_println!(
            "{}",
            format_cleanup_plan_markdown(&plan, loc).trim_end_matches('\n')
        );
        return ExitCode::SUCCESS;
    }

    cli_println!("{}", format_preview_header(&plan, loc));
    if plan.targets.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "当前筛选条件下无可清理条目。",
                "No cleanup targets matched the current filter.",
            )
        );
        return ExitCode::SUCCESS;
    }

    for item in &plan.targets {
        cli_println!(
            "  - {:>9}  [{}]  {}  ({})  {}",
            format_size(item.size_bytes),
            sanitize_terminal_text(item.kind.label_for(loc)),
            sanitize_terminal_text(&item.name),
            sanitize_terminal_text(&item.age_label),
            sanitize_terminal_text(&item.path),
        );
    }
    if plan.targets.len() < plan.matched_count {
        cli_println!(
            "{}",
            match loc {
                Locale::ZhHans => format!(
                    "  … 已展示前 {} 项（共 {} 项，使用 --limit N 调整显示数量）",
                    plan.targets.len(),
                    plan.matched_count
                ),
                Locale::En => format!(
                    "  ... showing top {} of {} matched items (use --limit N to adjust)",
                    plan.targets.len(),
                    plan.matched_count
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
    fn parse_clean_options_handles_defaults_kinds_and_flags() {
        let def = parse_clean_options(&vec_s(&[]), false, Locale::En).expect("default options");
        assert_eq!(
            def,
            CleanCliOptions {
                kinds: Vec::new(),
                include_all: false,
                limit: 50,
                apply: false,
                yes: false,
                as_json: false,
                as_markdown: false,
            }
        );

        let multi = parse_clean_options(
            &vec_s(&[
                "--kind",
                "cache,installer",
                "--kind=AI-Model",
                "--kind",
                "cache",
                "--all",
                "--limit",
                "20",
                "--apply",
                "--yes",
                "--markdown",
            ]),
            false,
            Locale::ZhHans,
        )
        .expect("multi flags");
        assert_eq!(
            multi.kinds,
            vec![
                CleanupKind::Cache,
                CleanupKind::Installer,
                CleanupKind::AiModel
            ]
        );
        assert!(multi.include_all);
        assert_eq!(multi.limit, 20);
        assert!(multi.apply);
        assert!(multi.yes);
        assert!(!multi.as_json);
        assert!(multi.as_markdown);
    }

    #[test]
    fn parse_clean_options_rejects_invalid_flags_kinds_limits_and_conflicts() {
        assert!(parse_clean_options(&vec_s(&["--unknown"]), false, Locale::En).is_err());
        assert!(parse_clean_options(&vec_s(&["unexpected"]), false, Locale::ZhHans).is_err());
        assert!(parse_clean_options(&vec_s(&["--kind", "bogus"]), false, Locale::En).is_err());
        assert!(parse_clean_options(&vec_s(&["--kind", "cache,"]), false, Locale::En).is_err());
        assert!(parse_clean_options(&vec_s(&["--kind="]), false, Locale::ZhHans).is_err());
        assert!(parse_clean_options(&vec_s(&["--limit", "0"]), false, Locale::En).is_err());
        assert!(parse_clean_options(&vec_s(&["--limit", "abc"]), false, Locale::En).is_err());
        assert!(parse_clean_options(&vec_s(&["--json", "--markdown"]), false, Locale::En).is_err());
        assert!(parse_clean_options(&vec_s(&["--markdown"]), true, Locale::ZhHans).is_err());
    }

    #[test]
    fn validate_clean_apply_safety_enforces_yes_for_all_or_permanent_delete() {
        let dry = CleanCliOptions {
            kinds: Vec::new(),
            include_all: true,
            limit: 50,
            apply: false,
            yes: false,
            as_json: false,
            as_markdown: false,
        };
        assert!(validate_clean_apply_safety(&dry, false, Locale::En).is_ok());

        let safe_trash_apply = CleanCliOptions {
            apply: true,
            include_all: false,
            yes: false,
            ..dry.clone()
        };
        assert!(validate_clean_apply_safety(&safe_trash_apply, true, Locale::En).is_ok());

        let all_without_yes = CleanCliOptions {
            apply: true,
            include_all: true,
            yes: false,
            ..dry.clone()
        };
        assert!(validate_clean_apply_safety(&all_without_yes, true, Locale::ZhHans).is_err());
        assert!(validate_clean_apply_safety(&all_without_yes, true, Locale::En).is_err());

        let perm_without_yes = CleanCliOptions {
            apply: true,
            include_all: false,
            yes: false,
            ..dry.clone()
        };
        assert!(validate_clean_apply_safety(&perm_without_yes, false, Locale::En).is_err());

        let all_with_yes = CleanCliOptions {
            apply: true,
            include_all: true,
            yes: true,
            ..dry
        };
        assert!(validate_clean_apply_safety(&all_with_yes, false, Locale::En).is_ok());
    }
}
