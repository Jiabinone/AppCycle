//! 只读操作历史查询。

use std::process::ExitCode;

use appcycle_core::history::query::search_history;
use appcycle_core::history::{
    format_history_entry_summary_for, format_history_json, format_history_markdown,
    load_history_checked, summarize_history,
};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::{HistoryEntry, HistoryKind, format_size};

use crate::cli::{
    cli_println, find_single_value_flag, has_flag, parse_u32_flag, print_json,
    reject_unexpected_positionals, validate_flags,
};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

#[derive(Debug, PartialEq, Eq)]
enum Output {
    Text,
    Json,
    Markdown,
}

struct HistoryOptions {
    kind: Option<HistoryKind>,
    search: String,
    reclaimed: bool,
    limit: usize,
    output: Output,
}

fn parse_options(rest: &[String], loc: Locale) -> Result<HistoryOptions, String> {
    let values = ["--kind", "--search", "--limit"];
    validate_flags(rest, &["--json", "--markdown", "--reclaimed"], &values)?;
    reject_unexpected_positionals(rest, &values, "history", loc)?;
    let output = match (has_flag(rest, "--json"), has_flag(rest, "--markdown")) {
        (true, true) => return Err(i18n_cli::err_doctor_conflicting_formats(loc).into()),
        (true, false) => Output::Json,
        (false, true) => Output::Markdown,
        (false, false) => Output::Text,
    };
    let kind = match find_single_value_flag(rest, "--kind", &values, loc)? {
        None => None,
        Some(raw) => Some(match raw.trim().to_ascii_lowercase().as_str() {
            "install" => HistoryKind::Install,
            "update" => HistoryKind::Update,
            "uninstall" => HistoryKind::Uninstall,
            "clean" => HistoryKind::Clean,
            "config" => HistoryKind::Config,
            _ => {
                return Err(pick_for(
                    loc,
                    "--kind 可选 install、update、uninstall、clean 或 config",
                    "--kind must be install, update, uninstall, clean or config",
                )
                .into());
            }
        }),
    };
    let search = match find_single_value_flag(rest, "--search", &values, loc)?.map(str::trim) {
        Some("") => return Err(i18n_cli::err_flag_missing_value("--search", loc)),
        Some(term) => term.to_owned(),
        None => String::new(),
    };
    let limit = parse_u32_flag(rest, "--limit", u32::MAX)?;
    if limit == 0 {
        return Err(i18n_cli::err_limit_must_be_positive(loc).into());
    }
    Ok(HistoryOptions {
        kind,
        search,
        reclaimed: has_flag(rest, "--reclaimed"),
        limit: limit as usize,
        output,
    })
}

fn text_row(entry: &HistoryEntry, loc: Locale) -> String {
    let summary = format_history_entry_summary_for(entry, loc);
    let kind = entry.kind.label_for(loc);
    let delta = entry.delta_label.as_deref().unwrap_or("-");
    sanitize_terminal_text(&format!("[{kind}] {summary} ({delta})"))
}

fn markdown(entries: &[HistoryEntry], loc: Locale) -> String {
    // 逐行净化，保留报告自身的标题、段落与表格边界。
    format_history_markdown(entries, loc)
        .lines()
        .map(sanitize_terminal_text)
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn run_cli_history(rest: &[String]) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_options(rest, loc) {
        Ok(opts) => opts,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    let entries = match load_history_checked() {
        Ok(entries) => search_history(entries, &opts.search, opts.kind, opts.reclaimed, opts.limit),
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    match opts.output {
        Output::Json => return print_json(format_history_json(&entries)),
        Output::Markdown => {
            cli_println!("{}", markdown(&entries, loc));
        }
        Output::Text => {
            let summary = summarize_history(&entries);
            let count = summary.total_entries;
            let size = format_size(summary.total_reclaimed_bytes);
            let header = match loc {
                Locale::ZhHans => format!("操作记录 {count} 条 · 共释放 {size}"),
                Locale::En => format!("Activity records: {count} · Reclaimed {size}"),
            };
            cli_println!("{header}");
            for entry in &entries {
                cli_println!("{}", text_row(entry, loc));
            }
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<HistoryOptions, String> {
        let args: Vec<_> = args.iter().map(|arg| (*arg).to_string()).collect();
        parse_options(&args, Locale::En)
    }

    #[test]
    fn history_accepts_exact_kinds_and_compound_filters() {
        for (name, kind) in [
            ("install", HistoryKind::Install),
            ("update", HistoryKind::Update),
            ("uninstall", HistoryKind::Uninstall),
            ("clean", HistoryKind::Clean),
            ("config", HistoryKind::Config),
        ] {
            let opts = parse(&["--kind", name]).expect("kind");
            assert_eq!(opts.kind, Some(kind));
        }
        let args = ["--kind=CLEAN", "--limit", "5", "--json", "--reclaimed"];
        let opts = parse(&args).expect("compound");
        assert_eq!(opts.kind, Some(HistoryKind::Clean));
        assert_eq!(opts.limit, 5);
        assert_eq!(opts.output, Output::Json);
        assert!(opts.reclaimed);
        assert_eq!(parse(&[]).expect("default").output, Output::Text);
        let md = parse(&["--markdown", "--limit=2"]).expect("markdown");
        assert_eq!(md.output, Output::Markdown);
        assert_eq!(md.limit, 2);
    }

    #[test]
    fn history_search_accepts_one_nonempty_literal_and_documents_both_locales() {
        let args = ["--search", " 中文 Path ", "--kind", "clean", "--limit=2"];
        let opts = parse(&args).expect("search");
        assert_eq!(opts.search, "中文 Path");
        assert_eq!(opts.kind, Some(HistoryKind::Clean));
        assert_eq!(opts.limit, 2);
        let literal = parse(&["--search=--json", "--markdown"]).expect("literal");
        assert_eq!(literal.search, "--json");
        assert_eq!(literal.output, Output::Markdown);
        assert!(parse(&["--search"]).is_err());
        assert!(parse(&["--search", "--reclaimed"]).is_err());
        assert!(parse(&["--search=  "]).is_err());
        assert!(parse(&["--search=a", "--search", "b"]).is_err());
        assert!(parse(&["--search", "a", "b"]).is_err());
        for loc in [Locale::ZhHans, Locale::En] {
            assert!(
                crate::cli::help_text(loc)
                    .lines()
                    .any(|line| line.contains("appcycle history ") && line.contains("--search"))
            );
        }
    }

    #[test]
    fn history_rejects_unexpected_input_before_loading() {
        assert!(parse(&["--apply"]).is_err());
        assert!(parse(&["clean"]).is_err());
        assert!(parse(&["--kind"]).is_err());
        assert!(parse(&["--kind=unknown"]).is_err());
        assert!(parse(&["--kind=clean", "--kind", "install"]).is_err());
        assert!(parse(&["--limit", "0"]).is_err());
        assert!(parse(&["--limit=abc"]).is_err());
        assert!(parse(&["--json", "--markdown"]).is_err());
    }

    #[test]
    fn history_terminal_output_neutralizes_controls_and_keeps_markdown_rows() {
        let entries = [HistoryEntry {
            kind: HistoryKind::Clean,
            title: "Cache | \x1b[31mLogs\x1b[0m".into(),
            detail: "First\nSecond".into(),
            timestamp: "今天 10:00".into(),
            delta_label: Some("-2 MB".into()),
        }];
        let line = text_row(&entries[0], Locale::En);
        assert!(line.contains("Today 10:00"));
        assert!(line.contains("Cache | Logs"));
        assert!(line.contains("-2 MB"));
        assert!(!line.chars().any(char::is_control));
        let md = markdown(&entries, Locale::ZhHans);
        assert!(!md.contains('\x1b'));
        assert!(md.contains("Cache \\| Logs"));
        assert!(md.contains("\n| 今天 10:00 |"));
        assert!(markdown(&[], Locale::En).contains("No activity records"));
    }
}
