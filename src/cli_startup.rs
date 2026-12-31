//! 无头 CLI 自启动与后台任务审计子命令：`appcycle startup`。

use std::process::ExitCode;

use appcycle_core::models::{StartupItem, StartupScope};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::security_profile::btm_report::{
    BtmAuditSummary, format_btm_audit_markdown, summarize_btm_entries,
};
use appcycle_core::security_profile::{BtmEntry, scan_btm_entries};
use appcycle_core::startup::audit::format_startup_audit_markdown;
use appcycle_core::startup::{is_valid_launchd_label, scan_startup_items, toggle_startup_item};
use appcycle_core::{AppSettings, scan_fast, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StartupCliOpts {
    pub broken: bool,
    pub enabled_only: bool,
    pub disabled_only: bool,
    pub btm: bool,
    pub zombies: bool,
    pub disable_label: Option<String>,
    pub enable_label: Option<String>,
    pub as_json: bool,
    pub as_markdown: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct StartupToggleOutcome {
    label: String,
    action: &'static str,
    changed: bool,
    message: String,
}

fn indent_json_block(block: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces);
    block
        .lines()
        .enumerate()
        .map(|(i, line)| {
            if i == 0 {
                line.to_string()
            } else {
                format!("{pad}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_btm_json_report(
    summary: &BtmAuditSummary,
    entries: &[BtmEntry],
) -> Result<String, String> {
    let summary_json = indent_json_block(&serialize_pretty_json(summary)?, 2);
    let entries_json = indent_json_block(&serialize_pretty_json(&entries)?, 2);
    Ok(format!(
        "{{\n  \"summary\": {summary_json},\n  \"entries\": {entries_json}\n}}"
    ))
}

fn format_toggle_json_report(outcome: &StartupToggleOutcome) -> Result<String, String> {
    let label_json = serialize_pretty_json(&outcome.label)?;
    let action_json = serialize_pretty_json(&outcome.action)?;
    let message_json = serialize_pretty_json(&outcome.message)?;
    Ok(format!(
        "{{\n  \"label\": {label_json},\n  \"action\": {action_json},\n  \"changed\": {},\n  \"message\": {message_json}\n}}",
        outcome.changed
    ))
}

fn reject_unexpected_positionals(
    args: &[String],
    value_flags: &[&str],
    loc: Locale,
) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg
            .split_once('=')
            .is_some_and(|(p, _)| value_flags.contains(&p))
        {
            i += 1;
        } else if value_flags.contains(&arg) {
            i += 2;
        } else if arg.starts_with('-') {
            i += 1;
        } else {
            let safe = sanitize_terminal_text(arg);
            return Err(match loc {
                Locale::ZhHans => format!("startup 子命令不接受位置参数：{safe}"),
                Locale::En => {
                    format!("The `startup` subcommand does not accept positional arguments: {safe}")
                }
            });
        }
    }
    Ok(())
}

fn parse_label_flag(args: &[String], flag: &str, loc: Locale) -> Result<Option<String>, String> {
    let eq_prefix = format!("{flag}=");
    let mut parsed: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        let val_opt = if cur == flag {
            let val = args
                .get(i + 1)
                .ok_or_else(|| i18n_cli::err_flag_missing_value(flag, loc))?;
            i += 2;
            Some(val.as_str())
        } else if let Some(raw) = cur.strip_prefix(&eq_prefix) {
            i += 1;
            Some(raw)
        } else if matches!(cur, "--disable" | "--enable") {
            i += 2;
            None
        } else {
            i += 1;
            None
        };

        if let Some(raw_label) = val_opt {
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate(flag, loc));
            }
            let trimmed = raw_label.trim();
            if !is_valid_launchd_label(trimmed) {
                let safe = sanitize_terminal_text(raw_label);
                return Err(match loc {
                    Locale::ZhHans => format!("选项 {flag} 的 launchd 标签非法：{safe}"),
                    Locale::En => format!("Invalid launchd label for {flag}: {safe}"),
                });
            }
            parsed = Some(trimmed.to_string());
        }
    }
    Ok(parsed)
}

pub(crate) fn parse_startup_args_for(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<StartupCliOpts, String> {
    const BOOL_FLAGS: &[&str] = &[
        "--broken",
        "--enabled",
        "--disabled",
        "--btm",
        "--zombies",
        "--json",
        "--markdown",
    ];
    const VALUE_FLAGS: &[&str] = &["--disable", "--enable"];

    validate_flags(rest, BOOL_FLAGS, VALUE_FLAGS)?;
    reject_unexpected_positionals(rest, VALUE_FLAGS, loc)?;

    let disable_label = parse_label_flag(rest, "--disable", loc)?;
    let enable_label = parse_label_flag(rest, "--enable", loc)?;
    let broken = has_flag(rest, "--broken");
    let enabled_only = has_flag(rest, "--enabled");
    let disabled_only = has_flag(rest, "--disabled");
    let btm = has_flag(rest, "--btm");
    let zombies = has_flag(rest, "--zombies");
    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");

    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }
    if enabled_only && disabled_only {
        return Err(pick_for(
            loc,
            "选项 --enabled 与 --disabled 不能同时使用",
            "Options --enabled and --disabled cannot be used together",
        )
        .into());
    }
    if disable_label.is_some() && enable_label.is_some() {
        return Err(pick_for(
            loc,
            "选项 --disable 与 --enable 不能同时使用",
            "Options --disable and --enable cannot be used together",
        )
        .into());
    }
    let has_toggle = disable_label.is_some() || enable_label.is_some();
    if btm && (broken || enabled_only || disabled_only || has_toggle) {
        return Err(pick_for(loc, "选项 --btm 不能与 --broken、--enabled、--disabled、--disable 或 --enable 同时使用", "Option --btm cannot be combined with --broken, --enabled, --disabled, --disable, or --enable").into());
    }
    if zombies && !btm {
        return Err(pick_for(
            loc,
            "选项 --zombies 必须与 --btm 搭配使用",
            "Option --zombies must be used together with --btm",
        )
        .into());
    }
    if has_toggle && (as_markdown || broken || enabled_only || disabled_only) {
        return Err(pick_for(loc, "选项 --disable / --enable 不能与 --markdown 或筛选标志（--broken / --enabled / --disabled）混用", "Options --disable and --enable cannot be combined with --markdown or filter flags (--broken / --enabled / --disabled)").into());
    }

    Ok(StartupCliOpts {
        broken,
        enabled_only,
        disabled_only,
        btm,
        zombies,
        disable_label,
        enable_label,
        as_json: json_flag,
        as_markdown,
    })
}

pub(crate) fn parse_startup_args(rest: &[String], as_json: bool) -> Result<StartupCliOpts, String> {
    parse_startup_args_for(rest, as_json, current_locale())
}

pub(crate) fn filter_startup_items(
    items: Vec<StartupItem>,
    opts: &StartupCliOpts,
) -> Vec<StartupItem> {
    items
        .into_iter()
        .filter(|item| {
            (!opts.broken || item.missing_binary)
                && (!opts.enabled_only || item.enabled)
                && (!opts.disabled_only || !item.enabled)
        })
        .collect()
}

pub(crate) fn filter_btm_entries(entries: Vec<BtmEntry>, only_zombies: bool) -> Vec<BtmEntry> {
    if !only_zombies {
        return entries;
    }
    entries.into_iter().filter(|e| e.is_zombie).collect()
}

pub(crate) fn validate_toggle_target<'a>(
    items: &'a [StartupItem],
    label: &str,
    loc: Locale,
) -> Result<&'a StartupItem, String> {
    let Some(item) = items.iter().find(|item| item.name == label) else {
        let safe = sanitize_terminal_text(label);
        return Err(match loc {
            Locale::ZhHans => format!("未找到 launchd 启动项：{safe}"),
            Locale::En => format!("Startup item not found: {safe}"),
        });
    };
    if item.scope != StartupScope::UserAgent
        || item.protected
        || item.name.to_ascii_lowercase().starts_with("com.apple.")
    {
        let safe = sanitize_terminal_text(&item.name);
        return Err(match loc {
            Locale::ZhHans => format!(
                "安全拦截：{safe} 属于受保护或系统级服务，CLI 仅允许启停非 Apple 的用户级 LaunchAgent"
            ),
            Locale::En => format!(
                "Safety check: {safe} is protected or system-scoped; CLI only toggles non-Apple user LaunchAgents"
            ),
        });
    }
    Ok(item)
}

fn startup_scope_label(opts: &StartupCliOpts, loc: Locale) -> String {
    let mut parts = Vec::new();
    if opts.broken {
        parts.push(pick_for(loc, "目标已失效", "Broken"));
    }
    if opts.enabled_only {
        parts.push(pick_for(loc, "已启用", "Enabled"));
    }
    if opts.disabled_only {
        parts.push(pick_for(loc, "已禁用", "Disabled"));
    }
    if parts.is_empty() {
        pick_for(loc, "全部", "All").to_string()
    } else {
        parts.join(" + ")
    }
}

fn build_toggle_outcome(
    label: &str,
    enable: bool,
    changed: bool,
    loc: Locale,
) -> StartupToggleOutcome {
    let action = if enable { "enable" } else { "disable" };
    let safe = sanitize_terminal_text(label);
    let message = match (loc, enable, changed) {
        (Locale::ZhHans, true, true) => format!("已启用用户级 LaunchAgent：{safe}"),
        (Locale::ZhHans, false, true) => format!("已禁用用户级 LaunchAgent：{safe}"),
        (Locale::ZhHans, true, false) => format!("启动项 {safe} 已处于启用状态（无需变更）"),
        (Locale::ZhHans, false, false) => format!("启动项 {safe} 已处于禁用状态（无需变更）"),
        (Locale::En, true, true) => format!("Enabled user LaunchAgent: {safe}"),
        (Locale::En, false, true) => format!("Disabled user LaunchAgent: {safe}"),
        (Locale::En, true, false) => format!("Startup item {safe} is already enabled (no change)"),
        (Locale::En, false, false) => {
            format!("Startup item {safe} is already disabled (no change)")
        }
    };
    StartupToggleOutcome {
        label: label.to_string(),
        action,
        changed,
        message,
    }
}

fn run_startup_toggle(label: &str, enable: bool, as_json: bool, loc: Locale) -> ExitCode {
    let items = scan_startup_items();
    let target = match validate_toggle_target(&items, label, loc) {
        Ok(item) => item,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };

    let outcome = if target.enabled == enable {
        build_toggle_outcome(&target.name, enable, false, loc)
    } else {
        if let Err(e) = toggle_startup_item(&target.path, &target.name, enable) {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
        build_toggle_outcome(&target.name, enable, true, loc)
    };

    if as_json {
        return print_json(format_toggle_json_report(&outcome));
    }
    cli_println!("{}", sanitize_terminal_text(&outcome.message));
    ExitCode::SUCCESS
}

fn run_btm_audit(opts: &StartupCliOpts, loc: Locale) -> ExitCode {
    let settings = AppSettings::load();
    let fast = scan_fast(&settings);
    let entries = filter_btm_entries(
        scan_btm_entries(&fast.apps, &fast.startup_items),
        opts.zombies,
    );
    let summary = summarize_btm_entries(&entries);

    if opts.as_json {
        return print_json(format_btm_json_report(&summary, &entries));
    }

    let scope_label = if opts.zombies {
        pick_for(loc, "仅僵尸残留", "Zombies Only")
    } else {
        pick_for(loc, "全部 BTM 后台任务", "All BTM Tasks")
    };
    if opts.as_markdown {
        let md = format_btm_audit_markdown(&entries, scope_label, loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        return ExitCode::SUCCESS;
    }

    let header = match loc {
        Locale::ZhHans => format!(
            "BTM 后台任务审计（{}）：共 {} 项 · 已允许 {} · 已禁用 {} · 僵尸残留 {}",
            scope_label,
            summary.total,
            summary.allowed_count,
            summary.disabled_count,
            summary.zombie_count
        ),
        Locale::En => format!(
            "BTM Background Task Audit ({}): {} total · {} allowed · {} disabled · {} zombies",
            scope_label,
            summary.total,
            summary.allowed_count,
            summary.disabled_count,
            summary.zombie_count
        ),
    };
    cli_println!("{}", header);

    if entries.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "当前筛选条件下无 BTM 后台任务记录。",
                "No BTM background task entries match the current filter."
            )
        );
        return ExitCode::SUCCESS;
    }

    for entry in &entries {
        let status = if entry.is_zombie {
            pick_for(loc, "僵尸残留", "Zombie")
        } else if entry.is_enabled {
            pick_for(loc, "已允许", "Allowed")
        } else {
            pick_for(loc, "已禁用", "Disabled")
        };
        let detail = if !entry.url_path.trim().is_empty() {
            sanitize_terminal_text(&entry.url_path)
        } else if let Some(lbl) = entry.linked_launchd.as_deref() {
            format!("launchd: {}", sanitize_terminal_text(lbl))
        } else {
            "-".to_string()
        };
        cli_println!(
            "  - [{}] {} ({}) · {}",
            status,
            sanitize_terminal_text(&entry.name),
            entry.item_type_label_for(loc),
            detail
        );
    }
    ExitCode::SUCCESS
}

fn run_startup_list(opts: &StartupCliOpts, loc: Locale) -> ExitCode {
    let items = filter_startup_items(scan_startup_items(), opts);
    if opts.as_json {
        return print_json(serialize_pretty_json(&items));
    }

    let scope_label = startup_scope_label(opts, loc);
    if opts.as_markdown {
        let refs: Vec<&StartupItem> = items.iter().collect();
        let md = format_startup_audit_markdown(&refs, &scope_label, loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        return ExitCode::SUCCESS;
    }

    let total = items.len();
    let enabled_count = items.iter().filter(|i| i.enabled).count();
    let broken_count = items.iter().filter(|i| i.missing_binary).count();
    let header = match loc {
        Locale::ZhHans => format!(
            "launchd 自启动项（{scope_label}）：共 {total} 项 · 已启用 {enabled_count} · 目标失效 {broken_count}"
        ),
        Locale::En => format!(
            "launchd Startup Items ({scope_label}): {total} total · {enabled_count} enabled · {broken_count} broken"
        ),
    };
    cli_println!("{}", header);

    if items.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "当前筛选条件下无自启动项。",
                "No startup items match the current filter."
            )
        );
        return ExitCode::SUCCESS;
    }

    for item in &items {
        let mut status = if item.enabled {
            pick_for(loc, "已启用", "enabled").to_string()
        } else {
            pick_for(loc, "已禁用", "disabled").to_string()
        };
        if item.missing_binary {
            status.push_str(pick_for(loc, "·失效", "·broken"));
        }
        if let Some(pid) = item.running_pid {
            status.push_str(&format!("·PID {pid}"));
        }
        let prog = item
            .program_path
            .as_deref()
            .map(sanitize_terminal_text)
            .unwrap_or_else(|| "-".to_string());
        cli_println!(
            "  - [{} | {}] {} -> {}",
            status,
            item.scope.label_for(loc),
            sanitize_terminal_text(&item.name),
            prog
        );
    }
    ExitCode::SUCCESS
}

pub(crate) fn run_cli_startup(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_startup_args(rest, as_json) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };

    if let Some(label) = opts.disable_label.as_deref() {
        return run_startup_toggle(label, false, opts.as_json, loc);
    }
    if let Some(label) = opts.enable_label.as_deref() {
        return run_startup_toggle(label, true, opts.as_json, loc);
    }
    if opts.btm {
        return run_btm_audit(&opts, loc);
    }
    run_startup_list(&opts, loc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn mk_startup(
        label: &str,
        scope: StartupScope,
        enabled: bool,
        protected: bool,
        missing_binary: bool,
    ) -> StartupItem {
        StartupItem {
            id: 1,
            name: label.to_string(),
            publisher: "Example".to_string(),
            path: match scope {
                StartupScope::UserAgent => format!("~/Library/LaunchAgents/{label}.plist"),
                StartupScope::SystemDaemon => format!("/Library/LaunchDaemons/{label}.plist"),
                StartupScope::LoginItem => label.to_string(),
            },
            scope,
            enabled,
            protected,
            description: "Test".to_string(),
            program_path: Some("/Applications/Example.app/Contents/MacOS/Example".to_string()),
            missing_binary,
            running_pid: (enabled && !missing_binary).then_some(4242),
        }
    }

    fn mk_btm(name: &str, is_zombie: bool) -> BtmEntry {
        BtmEntry {
            name: name.to_string(),
            developer_name: "Example".to_string(),
            team_id: "TEAM123456".to_string(),
            item_type: "background tasks (0x2000)".to_string(),
            disposition: "[enabled, allowed]".to_string(),
            url_path: "/Applications/Example.app".to_string(),
            is_enabled: true,
            is_zombie,
            linked_launchd: None,
            host_app: None,
            host_bundle_id: None,
            linked_startup_path: None,
            linked_startup_enabled: None,
            path_exists: !is_zombie,
            icon_png_path: None,
        }
    }

    #[test]
    fn parse_startup_args_accepts_valid_modes_and_rejects_conflicts() {
        assert_eq!(
            parse_startup_args(&vec_s(&[]), false),
            Ok(StartupCliOpts::default())
        );
        let broken_en = parse_startup_args_for(
            &vec_s(&["--broken", "--enabled", "--json"]),
            true,
            Locale::En,
        )
        .unwrap();
        assert!(broken_en.broken && broken_en.enabled_only && broken_en.as_json);
        let btm_md = parse_startup_args_for(
            &vec_s(&["--btm", "--zombies", "--markdown"]),
            false,
            Locale::ZhHans,
        )
        .unwrap();
        assert!(btm_md.btm && btm_md.zombies && btm_md.as_markdown && !btm_md.as_json);
        let dis = parse_startup_args_for(
            &vec_s(&["--disable", "com.example.agent"]),
            false,
            Locale::En,
        )
        .unwrap();
        assert_eq!(dis.disable_label.as_deref(), Some("com.example.agent"));
        let en = parse_startup_args_for(
            &vec_s(&["--enable=com.example.agent", "--json"]),
            true,
            Locale::En,
        )
        .unwrap();
        assert_eq!(en.enable_label.as_deref(), Some("com.example.agent"));
        assert!(en.as_json);

        let invalid_cases: &[&[&str]] = &[
            &["--json", "--markdown"],
            &["--enabled", "--disabled"],
            &["--disable", "com.a", "--enable", "com.b"],
            &["--disable", "com.a", "--disable", "com.b"],
            &["--btm", "--broken"],
            &["--btm", "--enabled"],
            &["--btm", "--disabled"],
            &["--btm", "--disable", "com.a"],
            &["--btm", "--enable", "com.a"],
            &["--zombies"],
            &["--zombies", "--broken"],
            &["--disable", "com.a", "--markdown"],
            &["--enable", "com.a", "--broken"],
            &["--disable", "-bad.label"],
            &["--enable", "bad label with space"],
            &["--disable=", "--json"],
            &["--disable"],
            &["--unknown"],
            &["unexpected-positional"],
        ];
        for case in invalid_cases {
            assert!(
                parse_startup_args_for(&vec_s(case), false, Locale::En).is_err(),
                "expected err: {:?}",
                case
            );
        }
    }

    #[test]
    fn filter_startup_items_applies_broken_enabled_and_disabled_flags() {
        use StartupScope::*;
        let items = vec![
            mk_startup("com.ok.enabled", UserAgent, true, false, false),
            mk_startup("com.ok.disabled", UserAgent, false, false, false),
            mk_startup("com.broken.enabled", UserAgent, true, false, true),
            mk_startup("com.broken.disabled", SystemDaemon, false, false, true),
        ];
        let run = |broken: bool, enabled_only: bool, disabled_only: bool| {
            let opts = StartupCliOpts {
                broken,
                enabled_only,
                disabled_only,
                ..Default::default()
            };
            filter_startup_items(items.clone(), &opts)
                .into_iter()
                .map(|i| i.name)
                .collect::<Vec<_>>()
        };

        assert_eq!(run(false, false, false).len(), 4);
        assert_eq!(
            run(true, false, false),
            vec!["com.broken.enabled", "com.broken.disabled"]
        );
        assert_eq!(
            run(false, true, false),
            vec!["com.ok.enabled", "com.broken.enabled"]
        );
        assert_eq!(
            run(false, false, true),
            vec!["com.ok.disabled", "com.broken.disabled"]
        );
        assert_eq!(run(true, true, false), vec!["com.broken.enabled"]);
    }

    #[test]
    fn filter_btm_entries_respects_zombies_flag() {
        let entries = vec![mk_btm("LiveAgent", false), mk_btm("GhostAgent", true)];
        assert_eq!(filter_btm_entries(entries.clone(), false).len(), 2);
        let zombies = filter_btm_entries(entries, true);
        assert_eq!(zombies.len(), 1);
        assert_eq!(zombies[0].name, "GhostAgent");
    }

    #[test]
    fn validate_toggle_target_enforces_user_agent_and_apple_protection() {
        use StartupScope::*;
        let items = vec![
            mk_startup("com.example.user", UserAgent, true, false, false),
            mk_startup("com.apple.useragent", UserAgent, true, true, false),
            mk_startup("com.apple.UserUnflagged", UserAgent, true, false, false),
            mk_startup("com.example.daemon", SystemDaemon, true, false, false),
            mk_startup("com.example.login", LoginItem, true, false, false),
        ];

        let ok = validate_toggle_target(&items, "com.example.user", Locale::En);
        assert_eq!(ok.map(|i| i.name.as_str()), Ok("com.example.user"));

        for blocked in [
            "com.example.missing",
            "com.apple.useragent",
            "com.apple.UserUnflagged",
            "com.example.daemon",
            "com.example.login",
        ] {
            assert!(validate_toggle_target(&items, blocked, Locale::En).is_err());
            assert!(validate_toggle_target(&items, blocked, Locale::ZhHans).is_err());
        }
    }

    #[test]
    fn toggle_and_btm_json_formats_contain_expected_fields() {
        let noop = build_toggle_outcome("com.example.user", false, false, Locale::En);
        assert_eq!(noop.action, "disable");
        assert!(!noop.changed);
        let toggle_json = format_toggle_json_report(&noop).unwrap();
        assert!(toggle_json.contains("\"label\": \"com.example.user\""));
        assert!(toggle_json.contains("\"action\": \"disable\""));
        assert!(toggle_json.contains("\"changed\": false"));

        let entries = vec![mk_btm("GhostAgent", true)];
        let summary = summarize_btm_entries(&entries);
        let btm_json = format_btm_json_report(&summary, &entries).unwrap();
        assert!(btm_json.contains("\"summary\": {"));
        assert!(btm_json.contains("\"entries\": ["));
        assert!(btm_json.contains("\"GhostAgent\""));
    }
}
