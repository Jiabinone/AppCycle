//! 系统扩展与插件的只读筛选及审计报告。

use std::process::ExitCode;

use appcycle_core::extensions::{ExtensionItem, scan_all_extensions};
use appcycle_core::extensions_clean::{format_extensions_markdown, matches_extension_query};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::{AppSettings, scan_local_full, serialize_pretty_json};

use crate::cli::{
    cli_println, find_single_value_flag, has_flag, print_json, reject_unexpected_positionals,
    validate_flags,
};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

const PREVIEW_LIMIT: usize = 40;

struct ExtensionOptions {
    query: String,
    orphans: bool,
    json: bool,
    markdown: bool,
}

fn parse_options(rest: &[String], loc: Locale) -> Result<ExtensionOptions, String> {
    let values = ["--search"];
    validate_flags(rest, &["--orphans", "--json", "--markdown"], &values)?;
    reject_unexpected_positionals(rest, &values, "extensions", loc)?;
    let json = has_flag(rest, "--json");
    let markdown = has_flag(rest, "--markdown");
    if json && markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).into());
    }
    let query = match find_single_value_flag(rest, "--search", &values, loc)? {
        Some(raw) if raw.trim().is_empty() => {
            return Err(pick_for(loc, "搜索词不能为空", "Search query cannot be empty").into());
        }
        Some(raw) => raw.trim().to_string(),
        None => String::new(),
    };
    Ok(ExtensionOptions {
        query,
        orphans: has_flag(rest, "--orphans"),
        json,
        markdown,
    })
}

fn filtered(mut items: Vec<ExtensionItem>, opts: &ExtensionOptions) -> Vec<ExtensionItem> {
    items.retain(|item| {
        (!opts.orphans || item.orphan_residual)
            && (opts.query.is_empty() || matches_extension_query(item, &opts.query))
    });
    items
}

fn preview_notice(count: usize, loc: Locale) -> Option<String> {
    let left = count.saturating_sub(PREVIEW_LIMIT);
    (left > 0).then(|| match loc {
        Locale::ZhHans => format!("另有 {left} 项，使用 --json 或 --markdown 查看全部"),
        Locale::En => format!("{left} more. Use --json or --markdown to see all results."),
    })
}

pub(super) fn run_cli_extensions(rest: &[String]) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_options(rest, loc) {
        Ok(opts) => opts,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    let snap = scan_local_full(&AppSettings::load());
    let items = filtered(scan_all_extensions(&snap.apps), &opts);
    if opts.json {
        return print_json(serialize_pretty_json(&items));
    }
    if opts.markdown {
        for line in format_extensions_markdown(&items, loc).lines() {
            cli_println!("{}", sanitize_terminal_text(line));
        }
        return ExitCode::SUCCESS;
    }
    cli_println!("{}", i18n_cli::extensions_found_header(items.len(), loc));
    for item in items.iter().take(PREVIEW_LIMIT) {
        cli_println!(
            "  - [{}] {} ({})",
            item.kind.label_for(loc),
            sanitize_terminal_text(&item.name),
            sanitize_terminal_text(&item.identifier)
        );
    }
    if let Some(notice) = preview_notice(items.len(), loc) {
        cli_println!("{notice}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::extensions::ExtensionKind;

    fn parse(args: &[&str]) -> Result<ExtensionOptions, String> {
        let args: Vec<_> = args.iter().map(|arg| (*arg).to_string()).collect();
        parse_options(&args, Locale::En)
    }

    fn items() -> Vec<ExtensionItem> {
        let matched = ExtensionItem {
            id: 1,
            kind: ExtensionKind::SystemExtension,
            name: "Network".into(),
            identifier: "org.example.network".into(),
            version: "1".into(),
            state: "activated enabled".into(),
            host_app: Some("Workspace".into()),
            host_bundle_id: Some("org.example".into()),
            path: None,
            icon_png_path: None,
            orphan_residual: false,
        };
        let orphan = ExtensionItem {
            id: 2,
            identifier: "org.example.legacy".into(),
            host_app: None,
            host_bundle_id: None,
            orphan_residual: true,
            ..matched.clone()
        };
        vec![matched, orphan]
    }

    #[test]
    fn extension_search_intersects_host_status_and_semantic_filters() {
        let all = parse(&[]).expect("default");
        assert_eq!(filtered(items(), &all), items());
        let host = parse(&["--search=workspace", "--json"]).expect("host");
        assert!(host.json);
        assert_eq!(filtered(items(), &host), vec![items()[0].clone()]);
        let args = ["--orphans", "--search", "system:EXAMPLE", "--markdown"];
        let opts = parse(&args).expect("combination");
        let matches = filtered(items(), &opts);
        assert!(opts.markdown);
        assert_eq!(matches, vec![items()[1].clone()]);
        let md = format_extensions_markdown(&matches, Locale::En);
        assert!(md.contains("org.example.legacy"));
        assert!(!md.contains("org.example.network"));
        let none = parse(&["--orphans", "--search", "Workspace"]).expect("empty");
        let empty = filtered(items(), &none);
        assert_eq!(serialize_pretty_json(&empty).expect("json"), "[]");
    }

    #[test]
    fn extension_options_reject_invalid_or_mutating_arguments() {
        assert!(parse(&["--search"]).is_err());
        assert!(parse(&["--search", " "]).is_err());
        assert!(parse(&["--search=a", "--search", "b"]).is_err());
        assert!(parse(&["--json", "--markdown"]).is_err());
        assert!(parse(&["--remove"]).is_err());
        assert!(parse(&["extra"]).is_err());
        assert!(preview_notice(40, Locale::En).is_none());
        for loc in [Locale::En, Locale::ZhHans] {
            let notice = preview_notice(47, loc).expect("truncated");
            assert!(notice.contains('7') && notice.contains("--json"));
        }
    }
}
