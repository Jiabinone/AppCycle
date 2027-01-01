//! 默认应用列表与单个扩展名、UTI、协议的只读查询。

use std::fmt::Write as _;
use std::process::ExitCode;

use appcycle_core::default_apps::{
    CustomHandlerProbeResult, probe_custom_handler, scan_default_app_slots,
};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::scanner::scan_installed_apps_fast;
use appcycle_core::{AppSettings, scan_local_full, serialize_pretty_json};

use crate::cli::{
    cli_println, find_single_value_flag, print_json, reject_unexpected_positionals, validate_flags,
};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

fn parse_query(rest: &[String], loc: Locale) -> Result<Option<&str>, String> {
    let values = ["--query"];
    validate_flags(rest, &["--json"], &values)?;
    reject_unexpected_positionals(rest, &values, "defaults", loc)?;
    let query = find_single_value_flag(rest, "--query", &values, loc)?.map(str::trim);
    if query == Some("") {
        return Err(i18n_cli::err_flag_missing_value("--query", loc));
    }
    Ok(query)
}

fn format_query(result: &CustomHandlerProbeResult, loc: Locale) -> String {
    // 仅使用探测器归一化后的标签，避免把完整 URL 中的私密内容写入报告。
    let label = sanitize_terminal_text(&result.raw_input);
    let spec = sanitize_terminal_text(&result.resolved_spec);
    let name = sanitize_terminal_text(&result.current_app_name);
    let mut out = if label == spec || result.is_url_scheme {
        format!("{label} → {name}")
    } else {
        format!("{label} ({spec}) → {name}")
    };
    if let Some(id) = &result.current_bundle_id {
        let _ = write!(out, " ({})", sanitize_terminal_text(id));
    }
    let candidates = pick_for(loc, "候选应用", "Candidates");
    let _ = write!(out, "\n{candidates} ({})", result.candidates.len());
    for candidate in &result.candidates {
        let _ = write!(
            out,
            "\n  - {} ({})",
            sanitize_terminal_text(&candidate.display_name),
            sanitize_terminal_text(&candidate.bundle_id)
        );
    }
    out
}

pub(super) fn run_cli_defaults(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let query = match parse_query(rest, loc) {
        Ok(query) => query,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    let settings = AppSettings::load();
    if let Some(raw) = query {
        let apps = scan_installed_apps_fast(settings.scan_system_apps);
        let result = match probe_custom_handler(raw, &apps) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("{}", sanitize_terminal_text(&e));
                return ExitCode::FAILURE;
            }
        };
        if as_json {
            return print_json(serialize_pretty_json(&result));
        }
        cli_println!("{}", format_query(&result, loc));
        return ExitCode::SUCCESS;
    }

    let snap = scan_local_full(&settings);
    let slots = scan_default_app_slots(&snap.apps);
    if as_json {
        return print_json(serialize_pretty_json(&slots));
    }
    for slot in slots {
        cli_println!(
            "  - {:<24} -> {}",
            sanitize_terminal_text(&slot.label),
            sanitize_terminal_text(&slot.current_app_name)
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::default_apps::{DefaultAppCandidate, normalize_probe_input};

    #[test]
    fn defaults_presets_and_query_are_read_only_and_unambiguous() {
        let parse = |raw: &[&str]| {
            let args: Vec<_> = raw.iter().map(|s| s.to_string()).collect();
            parse_query(&args, Locale::En).map(|q| q.map(str::to_owned))
        };
        assert_eq!(parse(&["--json"]), Ok(None));
        assert_eq!(parse(&["--query", ".rs"]), Ok(Some(".rs".into())));
        assert_eq!(
            parse(&["--query=public.json", "--json"]),
            Ok(Some("public.json".into()))
        );
        assert!(parse(&["--query"]).is_err());
        assert!(parse(&["--query", "--json"]).is_err());
        assert!(parse(&["--query= "]).is_err());
        assert!(parse(&["--query=a", "--query", "b"]).is_err());
        assert!(parse(&["--set", "com.example"]).is_err());
        assert!(parse(&["ssh://"]).is_err());
    }

    #[test]
    fn query_report_keeps_only_the_scheme_and_sanitizes_candidate_names() {
        let target = normalize_probe_input("SSH://alice@example.invalid/private").expect("scheme");
        let mut result = CustomHandlerProbeResult {
            raw_input: target.display_label,
            kind: target.kind,
            resolved_spec: target.query_spec,
            is_url_scheme: true,
            current_bundle_id: Some("org.demo".into()),
            current_app_name: "Terminal".into(),
            candidates: Vec::new(),
        };
        assert!(format_query(&result, Locale::En).contains("Candidates (0)"));
        result.candidates.push(DefaultAppCandidate {
            bundle_id: "org.other".into(),
            display_name: "Other\n\x1b[31mApp".into(),
        });
        for loc in [Locale::En, Locale::ZhHans] {
            let text = format_query(&result, loc);
            assert!(text.contains("ssh://") && text.contains("org.demo"));
            assert!(text.contains("Other App") && text.contains("org.other"));
            assert!(!text.contains("private") && !text.contains('\x1b'));
            assert!(text.contains(pick_for(loc, "候选应用", "Candidates")));
        }
        let json = serialize_pretty_json(&result).expect("json");
        assert!(!json.contains("alice") && !json.contains("private"));
    }
}
