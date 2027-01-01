//! 无头 CLI 更新检测与安全批量升级子命令：
//! `appcycle updates [--source <src>] [--toolchain] [--include-ignored] [--skip-running] [--apply --yes] [--json | --markdown]`。

use std::process::ExitCode;

use appcycle_core::homebrew::{BrewUpgradeOutcome, upgrade_homebrew_package_checked};
use appcycle_core::models::{AppEntry, UpdateItem, UpdateSource};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::toolchain::upgrade_toolchain_item_to;
use appcycle_core::updates_report::format_updates_markdown;
use appcycle_core::updates_report::plan::is_update_app_running;
use appcycle_core::{
    AppSettings, scan_local_full, scan_updates_for_apps_full_with_progress, serialize_pretty_json,
};

use crate::cli::{
    cli_println, find_single_value_flag, has_flag, print_json, reject_unexpected_positionals,
    validate_flags,
};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

const UPDATES_BOOL_FLAGS: &[&str] = &[
    "--json",
    "--markdown",
    "--toolchain",
    "--include-ignored",
    "--skip-running",
    "--apply",
    "--yes",
];
const UPDATES_VAL_FLAGS: &[&str] = &["--source"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UpdatesCliOptions {
    pub source: UpdateSource,
    pub toolchain: bool,
    pub include_ignored: bool,
    pub skip_running: bool,
    pub apply: bool,
    pub yes: bool,
    pub as_json: bool,
    pub as_markdown: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CliUpdateOutcome {
    pub name: String,
    pub source: UpdateSource,
    pub package_spec: String,
    pub from_version: String,
    pub to_version: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CliUpdatesApplyReport {
    pub attempted: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub skipped_running: Vec<String>,
    pub skipped_unsupported: Vec<String>,
    pub outcomes: Vec<CliUpdateOutcome>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CliUpdatesApplyPlan {
    pub runnable: Vec<UpdateItem>,
    pub skipped_running: Vec<String>,
    pub skipped_unsupported: Vec<String>,
}

fn parse_update_source_value(raw: &str, loc: Locale) -> Result<UpdateSource, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "all" => Ok(UpdateSource::All),
        "homebrew" => Ok(UpdateSource::Homebrew),
        "appstore" => Ok(UpdateSource::AppStore),
        "sparkle" => Ok(UpdateSource::Sparkle),
        "toolchain" => Ok(UpdateSource::Toolchain),
        _ => {
            let safe = sanitize_terminal_text(raw);
            Err(match loc {
                Locale::ZhHans => format!(
                    "无效的 --source 来源 \"{}\"（支持：all, homebrew, appstore, sparkle, toolchain）",
                    safe
                ),
                Locale::En => format!(
                    "Invalid --source value \"{}\" (expected: all, homebrew, appstore, sparkle, toolchain)",
                    safe
                ),
            })
        }
    }
}

pub(crate) fn parse_update_source_flag(
    args: &[String],
    loc: Locale,
) -> Result<UpdateSource, String> {
    match find_single_value_flag(args, "--source", UPDATES_VAL_FLAGS, loc)? {
        Some(raw) => parse_update_source_value(raw, loc),
        None => Ok(UpdateSource::All),
    }
}

pub(crate) fn parse_updates_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<UpdatesCliOptions, String> {
    validate_flags(rest, UPDATES_BOOL_FLAGS, UPDATES_VAL_FLAGS)?;
    reject_unexpected_positionals(rest, UPDATES_VAL_FLAGS, "updates", loc)?;
    let source = parse_update_source_flag(rest, loc)?;
    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }
    let (apply, yes) = (has_flag(rest, "--apply"), has_flag(rest, "--yes"));
    if apply && as_markdown {
        return Err(pick_for(
            loc,
            "选项 --apply 与 --markdown 不能同时使用",
            "Options --apply and --markdown cannot be used together",
        )
        .to_string());
    }
    if apply && !yes {
        return Err(pick_for(
            loc,
            "安全拦截：无头批量升级将直接修改已安装应用与开发工具链，请在核对更新清单后追加 --apply --yes 明确确认执行。",
            "Safety check: headless batch upgrade modifies installed apps and developer toolchains. Review pending updates and pass --apply --yes to confirm.",
        )
        .to_string());
    }
    Ok(UpdatesCliOptions {
        source,
        toolchain: has_flag(rest, "--toolchain"),
        include_ignored: has_flag(rest, "--include-ignored"),
        skip_running: has_flag(rest, "--skip-running"),
        apply,
        yes,
        as_json: json_flag,
        as_markdown,
    })
}

fn is_cli_update_ignored(item: &UpdateItem, apps: &[AppEntry], settings: &AppSettings) -> bool {
    let key = item
        .app_id
        .and_then(|aid| apps.iter().find(|a| a.id == aid))
        .map(|a| a.bundle_id.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| item.stable_key());
    settings.is_update_ignored(&key, &item.to_version)
        || item
            .package_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_some_and(|pkg| settings.is_update_ignored(pkg, &item.to_version))
}

pub(crate) fn filter_cli_updates(
    updates: &[UpdateItem],
    apps: &[AppEntry],
    settings: &AppSettings,
    source: UpdateSource,
    include_ignored: bool,
    skip_running: bool,
) -> Vec<UpdateItem> {
    updates
        .iter()
        .filter(|item| {
            (include_ignored || !is_cli_update_ignored(item, apps, settings))
                && (source == UpdateSource::All || item.source == source)
                && (!skip_running || !is_update_app_running(item, apps))
        })
        .cloned()
        .collect()
}

pub(crate) fn plan_cli_updates_apply(
    items: &[UpdateItem],
    apps: &[AppEntry],
    skip_running: bool,
) -> CliUpdatesApplyPlan {
    let mut plan = CliUpdatesApplyPlan::default();
    for item in items {
        if !matches!(
            item.source,
            UpdateSource::Homebrew | UpdateSource::Toolchain
        ) {
            plan.skipped_unsupported.push(item.name.clone());
        } else if skip_running && is_update_app_running(item, apps) {
            plan.skipped_running.push(item.name.clone());
        } else {
            plan.runnable.push(item.clone());
        }
    }
    plan
}

fn execute_cli_updates_apply(
    plan: &CliUpdatesApplyPlan,
    apps: &[AppEntry],
) -> CliUpdatesApplyReport {
    let mut report = CliUpdatesApplyReport {
        attempted: plan.runnable.len(),
        skipped_running: plan.skipped_running.clone(),
        skipped_unsupported: plan.skipped_unsupported.clone(),
        ..CliUpdatesApplyReport::default()
    };
    for item in &plan.runnable {
        let pkg = item
            .package_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(item.name.as_str());
        let app_path = item
            .app_id
            .and_then(|aid| apps.iter().find(|a| a.id == aid))
            .map(|a| std::path::Path::new(a.path.as_str()));
        let res = match item.source {
            UpdateSource::Homebrew => upgrade_homebrew_package_checked(
                pkg,
                item.is_cask,
                app_path,
                Some(&item.to_version),
            )
            .map(BrewUpgradeOutcome::into_message),
            UpdateSource::Toolchain => upgrade_toolchain_item_to(pkg, Some(&item.to_version)),
            UpdateSource::AppStore | UpdateSource::Sparkle | UpdateSource::All => continue,
        };
        let (ok, message) = match res {
            Ok(msg) => {
                report.succeeded += 1;
                (true, msg)
            }
            Err(err) => {
                report.failed += 1;
                (false, err)
            }
        };
        report.outcomes.push(CliUpdateOutcome {
            name: item.name.clone(),
            source: item.source,
            package_spec: pkg.to_string(),
            from_version: item.from_version.clone(),
            to_version: item.to_version.clone(),
            ok,
            message,
        });
    }
    report
}

fn indent2(raw: &str) -> String {
    raw.lines()
        .map(|l| format!("  {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn format_apply_report_json(report: &CliUpdatesApplyReport) -> Result<String, String> {
    let running_json = indent2(&serialize_pretty_json(&report.skipped_running)?);
    let unsupported_json = indent2(&serialize_pretty_json(&report.skipped_unsupported)?);
    let mut blocks = Vec::with_capacity(report.outcomes.len());
    for o in &report.outcomes {
        blocks.push(format!(
            "    {{\n      \"name\": {},\n      \"source\": {},\n      \"package_spec\": {},\n      \"from_version\": {},\n      \"to_version\": {},\n      \"ok\": {},\n      \"message\": {}\n    }}",
            serialize_pretty_json(&o.name)?,
            serialize_pretty_json(&o.source)?,
            serialize_pretty_json(&o.package_spec)?,
            serialize_pretty_json(&o.from_version)?,
            serialize_pretty_json(&o.to_version)?,
            o.ok,
            serialize_pretty_json(&o.message)?,
        ));
    }
    let outcomes = if blocks.is_empty() {
        "[]".into()
    } else {
        format!("[\n{}\n  ]", blocks.join(",\n"))
    };
    Ok(format!(
        "{{\n  \"attempted\": {},\n  \"succeeded\": {},\n  \"failed\": {},\n  \"skipped_running\": {},\n  \"skipped_unsupported\": {},\n  \"outcomes\": {}\n}}",
        report.attempted,
        report.succeeded,
        report.failed,
        running_json.trim_start(),
        unsupported_json.trim_start(),
        outcomes
    ))
}

fn format_source_breakdown(items: &[UpdateItem], loc: Locale) -> String {
    [
        UpdateSource::Homebrew,
        UpdateSource::AppStore,
        UpdateSource::Sparkle,
        UpdateSource::Toolchain,
    ]
    .iter()
    .filter_map(|&src| {
        let cnt = items.iter().filter(|u| u.source == src).count();
        (cnt > 0).then(|| format!("{} {}", src.label_for(loc), cnt))
    })
    .collect::<Vec<_>>()
    .join(" · ")
}

fn print_apply_report_text(report: &CliUpdatesApplyReport, loc: Locale) -> ExitCode {
    let sep = pick_for(loc, "、", ", ");
    let join = |v: &[String]| {
        v.iter()
            .map(|s| sanitize_terminal_text(s))
            .collect::<Vec<_>>()
            .join(sep)
    };
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "批量升级完成：尝试 {} · 成功 {} · 失败 {} · 跳过运行中 {} · 不支持自动升级 {}",
                report.attempted,
                report.succeeded,
                report.failed,
                report.skipped_running.len(),
                report.skipped_unsupported.len(),
            ),
            Locale::En => format!(
                "Batch upgrade complete: {} attempted · {} succeeded · {} failed · {} skipped running · {} unsupported",
                report.attempted,
                report.succeeded,
                report.failed,
                report.skipped_running.len(),
                report.skipped_unsupported.len(),
            ),
        }
    );
    if !report.skipped_running.is_empty() {
        cli_println!(
            "  {}: {}",
            pick_for(loc, "已跳过运行中应用", "Skipped running apps"),
            join(&report.skipped_running)
        );
    }
    if !report.skipped_unsupported.is_empty() {
        cli_println!(
            "  {}: {}",
            pick_for(loc, "跳过不支持免交互升级项", "Skipped unsupported sources"),
            join(&report.skipped_unsupported)
        );
    }
    for o in &report.outcomes {
        let tag = if o.ok {
            pick_for(loc, "成功", "OK")
        } else {
            pick_for(loc, "失败", "FAIL")
        };
        let line = format!(
            "  - [{}] [{}] {} ({}) {} -> {} — {}",
            tag,
            o.source.label_for(loc),
            sanitize_terminal_text(&o.name),
            sanitize_terminal_text(&o.package_spec),
            sanitize_terminal_text(&o.from_version),
            sanitize_terminal_text(&o.to_version),
            sanitize_terminal_text(&o.message),
        );
        if o.ok {
            cli_println!("{}", line);
        } else {
            eprintln!("{}", line);
        }
    }
    if report.failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

pub(crate) fn run_cli_updates(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_updates_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    let settings = AppSettings::load();
    if settings.offline_mode {
        eprintln!("{}", i18n_cli::err_offline_mode(loc));
        return ExitCode::FAILURE;
    }
    let snap = scan_local_full(&settings);
    let check_brew = opts.source == UpdateSource::Homebrew
        || (opts.source != UpdateSource::Toolchain && settings.check_homebrew_updates);
    let check_tc = opts.toolchain
        || opts.source == UpdateSource::Toolchain
        || settings.check_toolchain_updates;
    let (raw, _) = scan_updates_for_apps_full_with_progress(
        snap.apps.clone(),
        check_brew,
        check_tc,
        |_, _| {},
    );

    if opts.apply {
        let cands = filter_cli_updates(
            &raw,
            &snap.apps,
            &settings,
            opts.source,
            opts.include_ignored,
            false,
        );
        let plan = plan_cli_updates_apply(&cands, &snap.apps, opts.skip_running);
        let report = execute_cli_updates_apply(&plan, &snap.apps);
        if opts.as_json {
            let failed = report.failed;
            let code = print_json(format_apply_report_json(&report));
            return if failed > 0 { ExitCode::FAILURE } else { code };
        }
        return print_apply_report_text(&report, loc);
    }

    let filtered = filter_cli_updates(
        &raw,
        &snap.apps,
        &settings,
        opts.source,
        opts.include_ignored,
        opts.skip_running,
    );
    if opts.as_json {
        return print_json(serialize_pretty_json(&filtered));
    }
    if opts.as_markdown {
        cli_println!(
            "{}",
            format_updates_markdown(&filtered, loc).trim_end_matches('\n')
        );
        return ExitCode::SUCCESS;
    }
    if filtered.is_empty() {
        cli_println!("{}", i18n_cli::updates_all_latest(loc));
        return ExitCode::SUCCESS;
    }
    cli_println!(
        "{} ({})",
        i18n_cli::updates_found_header(filtered.len(), loc),
        format_source_breakdown(&filtered, loc)
    );
    for u in filtered {
        cli_println!(
            "  - [{}] {} : {} -> {}",
            u.source.label_for(loc),
            sanitize_terminal_text(&u.name),
            sanitize_terminal_text(&u.from_version),
            sanitize_terminal_text(&u.to_version)
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use UpdateSource::{All, AppStore, Homebrew, Sparkle, Toolchain};
    use appcycle_core::models::{AppSource, Arch};

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn mk_app(id: usize, name: &str, bid: &str, running: bool) -> AppEntry {
        AppEntry {
            id,
            name: name.into(),
            icon_text: "A".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: bid.into(),
            version: "1.0.0".into(),
            build_version: None,
            new_version: Some("1.1.0".into()),
            sparkle_feed: None,
            source: AppSource::Homebrew,
            arch: Arch::Arm64,
            signed_by: String::new(),
            path: format!("/Applications/{name}.app"),
            binary_size_bytes: 1024,
            last_opened_days: 0,
            last_opened_label: "Today".into(),
            running,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    fn mk_upd(
        id: usize,
        app_id: Option<usize>,
        name: &str,
        pkg: &str,
        src: UpdateSource,
    ) -> UpdateItem {
        UpdateItem {
            id,
            app_id,
            name: name.into(),
            package_name: (!pkg.is_empty()).then(|| pkg.into()),
            icon_text: "U".into(),
            icon_color: 0,
            from_version: "1.0.0".into(),
            to_version: "1.8.0".into(),
            source: src,
            is_cask: src == Homebrew,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: String::new(),
        }
    }

    fn sample_fixture() -> (Vec<AppEntry>, Vec<UpdateItem>) {
        let mut slack = mk_app(3, "Slack", "com.tinyspeck.slackmacgap", false);
        slack.source = AppSource::AppStore;
        let apps = vec![
            mk_app(1, "Raycast", "com.raycast.macos", true),
            mk_app(2, "Obsidian", "md.obsidian", false),
            slack,
        ];
        let updates = vec![
            mk_upd(1, Some(1), "Raycast", "raycast", Homebrew),
            mk_upd(2, Some(2), "Obsidian", "obsidian", Homebrew),
            mk_upd(3, Some(3), "Slack", "com.tinyspeck.slackmacgap", AppStore),
            mk_upd(4, None, "IINA", "iina", Sparkle),
            mk_upd(5, None, "typescript", "npm:typescript", Toolchain),
        ];
        (apps, updates)
    }

    #[test]
    fn parse_source_flag_handles_valid_case_insensitive_and_rejects_invalid() {
        assert_eq!(parse_update_source_flag(&vec_s(&[]), Locale::En), Ok(All));
        assert_eq!(
            parse_update_source_flag(&vec_s(&["--source", "Homebrew"]), Locale::En),
            Ok(Homebrew)
        );
        assert_eq!(
            parse_update_source_flag(&vec_s(&["--source=TOOLCHAIN"]), Locale::ZhHans),
            Ok(Toolchain)
        );
        assert_eq!(
            parse_update_source_flag(&vec_s(&["--source=appstore"]), Locale::En),
            Ok(AppStore)
        );
        assert_eq!(
            parse_update_source_flag(&vec_s(&["--source", "sparkle"]), Locale::En),
            Ok(Sparkle)
        );
        let err = parse_update_source_flag(&vec_s(&["--source", "winget"]), Locale::En)
            .expect_err("invalid");
        assert!(err.contains("homebrew") && err.contains("toolchain"));
        assert!(parse_update_source_flag(&vec_s(&["--source"]), Locale::En).is_err());
        assert!(
            parse_update_source_flag(
                &vec_s(&["--source", "homebrew", "--source=all"]),
                Locale::En
            )
            .is_err()
        );
    }

    #[test]
    fn parse_updates_options_enforces_mutual_exclusion_and_apply_safety() {
        assert!(
            parse_updates_options(&vec_s(&["--json", "--markdown"]), false, Locale::En).is_err()
        );
        assert!(
            parse_updates_options(
                &vec_s(&["--apply", "--yes", "--markdown"]),
                false,
                Locale::En
            )
            .is_err()
        );
        let err = parse_updates_options(&vec_s(&["--apply"]), false, Locale::ZhHans)
            .expect_err("needs --yes");
        assert!(err.contains("--yes"));
        assert!(parse_updates_options(&vec_s(&["extra-arg"]), false, Locale::En).is_err());
        assert!(parse_updates_options(&vec_s(&["--unknown"]), false, Locale::En).is_err());
        let ok = parse_updates_options(
            &vec_s(&[
                "--source=homebrew",
                "--skip-running",
                "--apply",
                "--yes",
                "--json",
            ]),
            false,
            Locale::En,
        )
        .expect("ok");
        assert!(ok.source == Homebrew && ok.skip_running && ok.apply && ok.yes && ok.as_json);
    }

    #[test]
    fn filter_cli_updates_applies_ignored_source_and_running_rules() {
        let (apps, updates) = sample_fixture();
        let mut settings = AppSettings::default();
        settings.skip_version("md.obsidian", "1.8.0");
        let f1 = filter_cli_updates(&updates, &apps, &settings, All, false, false);
        assert_eq!(
            f1.iter().map(|u| u.name.as_str()).collect::<Vec<_>>(),
            vec!["Raycast", "Slack", "IINA", "typescript"]
        );
        let f2 = filter_cli_updates(&updates, &apps, &settings, Homebrew, true, true);
        assert_eq!(
            f2.iter().map(|u| u.name.as_str()).collect::<Vec<_>>(),
            vec!["Obsidian"]
        );
        let f3 = filter_cli_updates(&updates, &apps, &settings, Toolchain, false, true);
        assert_eq!(
            f3.iter().map(|u| u.name.as_str()).collect::<Vec<_>>(),
            vec!["typescript"]
        );
    }

    #[test]
    fn skip_running_keeps_the_same_formula_in_preview_and_apply() {
        let apps = [mk_app(1, "Demo", "org.demo.app", true)];
        let cask = mk_upd(1, Some(1), "Demo", "demo", Homebrew);
        let mut formula = mk_upd(2, None, "demo (Formula)", "demo", Homebrew);
        formula.is_cask = false;
        let updates = [cask, formula];
        let settings = AppSettings::default();
        let visible = filter_cli_updates(&updates, &apps, &settings, Homebrew, false, true);
        assert_eq!(visible.len(), 1);
        assert!(!visible[0].is_cask);
        let plan = plan_cli_updates_apply(&updates, &apps, true);
        assert_eq!(plan.skipped_running, ["Demo"]);
        assert_eq!(plan.runnable.len(), 1);
        assert_eq!(plan.runnable[0].stable_key(), visible[0].stable_key());
        let all = plan_cli_updates_apply(&updates, &apps, false);
        assert_eq!(all.runnable.len(), 2);
    }

    #[test]
    fn filter_cli_updates_supports_package_name_ignore_fallback() {
        let apps = vec![mk_app(1, "AppA", "", false)];
        let updates = vec![mk_upd(1, Some(1), "AppA", "appa-cask", Homebrew)];
        let mut settings = AppSettings::default();
        settings.ignore_app("appa-cask");
        assert!(filter_cli_updates(&updates, &apps, &settings, All, false, false).is_empty());
        assert_eq!(
            filter_cli_updates(&updates, &apps, &settings, All, true, false).len(),
            1
        );
    }

    #[test]
    fn plan_cli_updates_apply_classifies_running_and_unsupported() {
        let (apps, updates) = sample_fixture();
        let plan = plan_cli_updates_apply(&updates, &apps, true);
        assert_eq!(
            plan.runnable
                .iter()
                .map(|u| u.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Obsidian", "typescript"]
        );
        assert_eq!(plan.skipped_running, vec!["Raycast"]);
        assert_eq!(plan.skipped_unsupported, vec!["Slack", "IINA"]);
    }

    #[test]
    fn format_apply_report_json_and_breakdown_stay_structured() {
        let report = CliUpdatesApplyReport {
            attempted: 1,
            succeeded: 1,
            failed: 0,
            skipped_running: vec!["Raycast".into()],
            skipped_unsupported: vec!["Slack".into()],
            outcomes: vec![CliUpdateOutcome {
                name: "typescript".into(),
                source: Toolchain,
                package_spec: "npm:typescript".into(),
                from_version: "5.7.0".into(),
                to_version: "5.8.0".into(),
                ok: true,
                message: "upgraded \"cleanly\"".into(),
            }],
        };
        let json = format_apply_report_json(&report).expect("json");
        assert!(json.contains("\"attempted\": 1") && json.contains("\\\"cleanly\\\""));
        assert!(json.contains("\"package_spec\": \"npm:typescript\""));
        let items = vec![
            mk_upd(1, None, "Obsidian", "obsidian", Homebrew),
            mk_upd(2, None, "typescript", "npm:typescript", Toolchain),
        ];
        let summary = format_source_breakdown(&items, Locale::En);
        assert!(
            summary.contains("Homebrew 1")
                && summary.contains("Toolchain 1")
                && !summary.contains("Sparkle")
        );
    }
}
