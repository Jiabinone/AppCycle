use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use appcycle_core::adopt::find_adoptable_casks;
use appcycle_core::default_apps::scan_default_app_slots;
use appcycle_core::extensions::scan_all_extensions;
use appcycle_core::homebrew::export_apps_json;
use appcycle_core::icon::run_isolated_icon_extract_worker;
use appcycle_core::migration::build_migration_preview;
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::rollback::list_all_rollbacks;
use appcycle_core::space_lens::scan_space_directory;
use appcycle_core::{
    AppSettings, deduped_total_bytes, format_size, scan_local_full, serialize_pretty_json,
};

use crate::i18n::{Locale, cli as i18n_cli, current_locale};

#[path = "cli_apps.rs"]
mod cli_apps;
#[path = "cli_brew.rs"]
mod cli_brew;
#[path = "cli_clean.rs"]
mod cli_clean;
#[path = "cli_doctor.rs"]
mod cli_doctor;
#[path = "cli_history.rs"]
mod cli_history;
#[path = "cli_purge.rs"]
mod cli_purge;
#[path = "cli_slim.rs"]
mod cli_slim;
#[path = "cli_startup.rs"]
mod cli_startup;
#[path = "cli_toolchain.rs"]
mod cli_toolchain;
#[path = "cli_updates.rs"]
mod cli_updates;

/// 向标准输出安全写入一行：当下游管道提前关闭（`BrokenPipe` / `EPIPE`，例如 `| head -n 5`）时，
/// 干净返回 `Err(ExitCode::SUCCESS)` 终止输出，绝不触发 `println!` 的主线程 Panic。
pub(crate) fn write_stdout_line(args: std::fmt::Arguments<'_>) -> Result<(), ExitCode> {
    let mut out = io::stdout().lock();
    match out.write_fmt(args).and_then(|_| out.write_all(b"\n")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Err(ExitCode::SUCCESS),
        Err(e) => {
            let _ = writeln!(
                io::stderr(),
                "{}",
                i18n_cli::err_write_stdout(e, current_locale())
            );
            Err(ExitCode::FAILURE)
        }
    }
}

macro_rules! cli_println {
    ($($arg:tt)*) => {
        if let Err(code) = $crate::cli::write_stdout_line(format_args!($($arg)*)) {
            return code;
        }
    };
}
pub(crate) use cli_println;

macro_rules! cli_some_println {
    ($($arg:tt)*) => {
        if let Err(code) = $crate::cli::write_stdout_line(format_args!($($arg)*)) {
            return Some(code);
        }
    };
}

pub(crate) fn help_text(locale: Locale) -> String {
    i18n_cli::help_text(env!("CARGO_PKG_VERSION"), locale)
}

fn print_help() -> ExitCode {
    cli_println!("{}", help_text(current_locale()));
    ExitCode::SUCCESS
}

pub(crate) fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

pub(crate) fn reject_unexpected_positionals(
    args: &[String],
    value_flags: &[&str],
    subcommand: &str,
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
            Locale::ZhHans => format!("{} 子命令不接受位置参数：{}", subcommand, safe),
            Locale::En => format!(
                "The `{}` subcommand does not accept positional arguments: {}",
                subcommand, safe
            ),
        });
    }
    Ok(())
}

pub(crate) fn find_single_value_flag<'a>(
    args: &'a [String],
    flag: &str,
    value_flags: &[&str],
    loc: Locale,
) -> Result<Option<&'a str>, String> {
    let eq_prefix = format!("{flag}=");
    let (mut found, mut i) = (None, 0);
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == flag {
            let val = args
                .get(i + 1)
                .ok_or_else(|| i18n_cli::err_flag_missing_value(flag, loc))?;
            if found.is_some() {
                return Err(i18n_cli::err_flag_duplicate(flag, loc));
            }
            found = Some(val.as_str());
            i += 2;
        } else if let Some(raw) = cur.strip_prefix(&eq_prefix) {
            if found.is_some() {
                return Err(i18n_cli::err_flag_duplicate(flag, loc));
            }
            found = Some(raw);
            i += 1;
        } else {
            i += if value_flags.contains(&cur) { 2 } else { 1 };
        }
    }
    Ok(found)
}

fn is_macos_psn_arg(arg: &str) -> bool {
    arg.starts_with("-psn_")
}

/// 严格校验子命令选项：显式拦截未知 `-*` 选项，防止拼写错误静默退回默认值。
pub(crate) fn validate_flags(
    args: &[String],
    allowed_bool_flags: &[&str],
    allowed_value_flags: &[&str],
) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some((prefix, _)) = arg.split_once('=')
            && allowed_value_flags.contains(&prefix)
        {
            i += 1;
            continue;
        }
        if allowed_value_flags.contains(&arg) {
            // 避免同一参数既被当成路径或名称，又被 has_flag 识别为执行或确认开关。
            // 以双连字符开头的字面值可用 --dir=--apply 这样的显式形式传入。
            if args.get(i + 1).is_none_or(|v| v.starts_with("--")) {
                return Err(i18n_cli::err_flag_missing_value(arg, current_locale()));
            }
            i += 2;
            continue;
        }
        if allowed_bool_flags.contains(&arg) {
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            return Err(i18n_cli::err_unknown_option(
                &sanitize_terminal_text(arg),
                current_locale(),
            ));
        }
        i += 1;
    }
    Ok(())
}

/// 解析非负整数选项：未提供时返回默认值；显式传入但缺值、非法或重复指定均报错退出，绝不静默回退。
pub(crate) fn parse_u32_flag(args: &[String], flag: &str, default_val: u32) -> Result<u32, String> {
    let eq_prefix = format!("{}=", flag);
    let mut parsed: Option<u32> = None;
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == flag {
            let loc = current_locale();
            let val = args
                .get(i + 1)
                .ok_or_else(|| i18n_cli::err_flag_missing_u32(flag, loc))?;
            let n = val.parse::<u32>().map_err(|_| {
                i18n_cli::err_flag_invalid_u32(flag, &sanitize_terminal_text(val), loc)
            })?;
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate(flag, loc));
            }
            parsed = Some(n);
            i += 2;
            continue;
        }
        if let Some(raw) = cur.strip_prefix(&eq_prefix) {
            let loc = current_locale();
            let n = raw.parse::<u32>().map_err(|_| {
                i18n_cli::err_flag_invalid_u32(flag, &sanitize_terminal_text(raw), loc)
            })?;
            if parsed.is_some() {
                return Err(i18n_cli::err_flag_duplicate(flag, loc));
            }
            parsed = Some(n);
        }
        i += 1;
    }
    Ok(parsed.unwrap_or(default_val))
}

pub(crate) fn print_json(res: Result<String, String>) -> ExitCode {
    match res {
        Ok(s) => {
            cli_println!("{}", s);
            ExitCode::SUCCESS
        }
        Err(e) => {
            let _ = writeln!(io::stderr(), "{}", sanitize_terminal_text(&e));
            ExitCode::FAILURE
        }
    }
}

fn validate_json_only(args: &[String], subcommand: &str) -> Result<(), String> {
    validate_flags(args, &["--json"], &[])?;
    reject_unexpected_positionals(args, &[], subcommand, current_locale())
}

/// 若命令行传入了无头 CLI 子命令，则直接执行并返回退出码；否则返回 `None` 启动 GUI。
pub fn try_run_cli() -> Option<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first()?.as_str();
    if is_macos_psn_arg(first) || crate::launch_opts::is_gui_launch_flag(first) {
        return None;
    }

    let rest = &args[1..];
    // 内部主线程 AppKit 图标提取短命隔离子进程入口
    if first == "__extract-icon" {
        if rest.len() == 2
            && run_isolated_icon_extract_worker(Path::new(&rest[0]), Path::new(&rest[1]))
        {
            return Some(ExitCode::SUCCESS);
        }
        return Some(ExitCode::FAILURE);
    }

    let as_json = has_flag(rest, "--json");

    match first {
        "-h" | "--help" | "help" => Some(print_help()),
        "-V" | "--version" | "version" => {
            cli_some_println!("AppCycle {}", env!("CARGO_PKG_VERSION"));
            Some(ExitCode::SUCCESS)
        }
        "scan" => {
            if let Err(e) = validate_json_only(rest, first) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            if as_json {
                return Some(print_json(serialize_pretty_json(&snap)));
            }
            let refs: Vec<_> = snap.apps.iter().collect();
            let total_app_bytes = deduped_total_bytes(&refs);
            let clean_bytes: u64 = snap.cleanup_items.iter().map(|i| i.size_bytes).sum();
            cli_some_println!(
                "{}",
                i18n_cli::scan_summary(
                    snap.apps.len(),
                    &format_size(total_app_bytes),
                    snap.cleanup_items.len(),
                    &format_size(clean_bytes),
                    snap.startup_items.len(),
                    current_locale()
                )
            );
            Some(ExitCode::SUCCESS)
        }
        "updates" => Some(cli_updates::run_cli_updates(rest, as_json)),
        "adopt" => {
            if let Err(e) = validate_json_only(rest, first) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            let candidates = find_adoptable_casks(&snap.apps);
            if as_json {
                return Some(print_json(serialize_pretty_json(&candidates)));
            }
            cli_some_println!(
                "{}",
                i18n_cli::adopt_found_header(candidates.len(), current_locale())
            );
            for (aid, c) in candidates {
                let (name, ver) = snap
                    .apps
                    .iter()
                    .find(|a| a.id == aid)
                    .map(|a| (a.name.as_str(), a.version.as_str()))
                    .unwrap_or((c.cask_name.as_str(), "?"));
                cli_some_println!(
                    "  - {} -> brew cask {} ({} -> {})",
                    sanitize_terminal_text(name),
                    sanitize_terminal_text(&c.token),
                    sanitize_terminal_text(ver),
                    sanitize_terminal_text(&c.cask_version)
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "purge" => Some(cli_purge::run_cli_purge(rest, as_json)),
        "export" => {
            if let Err(e) = validate_flags(rest, &[], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            if rest.len() > 1 {
                eprintln!("{}", i18n_cli::err_export_too_many_args(current_locale()));
                return Some(ExitCode::FAILURE);
            }
            let fmt = rest.first().map(|s| s.as_str()).unwrap_or("brewfile");
            if fmt != "brewfile" && fmt != "json" {
                eprintln!(
                    "{}",
                    i18n_cli::err_export_unsupported_format(
                        &sanitize_terminal_text(fmt),
                        current_locale()
                    )
                );
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            match fmt {
                "json" => Some(print_json(export_apps_json(&snap.apps))),
                "brewfile" => {
                    let preview = build_migration_preview(&snap.apps);
                    cli_some_println!("{}", preview.brewfile_text);
                    Some(ExitCode::SUCCESS)
                }
                _ => Some(ExitCode::FAILURE),
            }
        }
        "brew" => Some(cli_brew::run_cli_brew(rest, as_json)),
        "extensions" => {
            if let Err(e) = validate_json_only(rest, first) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            let exts = scan_all_extensions(&snap.apps);
            if as_json {
                return Some(print_json(serialize_pretty_json(&exts)));
            }
            cli_some_println!(
                "{}",
                i18n_cli::extensions_found_header(exts.len(), current_locale())
            );
            for e in exts.iter().take(40) {
                cli_some_println!(
                    "  - [{}] {} ({})",
                    e.kind.label(),
                    sanitize_terminal_text(&e.name),
                    sanitize_terminal_text(&e.identifier)
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "space" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let pos: Vec<&str> = rest
                .iter()
                .filter(|a| !a.starts_with('-'))
                .map(String::as_str)
                .collect();
            if pos.len() > 1 {
                eprintln!("{}", i18n_cli::err_space_too_many_args(current_locale()));
                return Some(ExitCode::FAILURE);
            }
            let target = pos.first().copied().unwrap_or("~");
            match scan_space_directory(target) {
                Ok(snap) => {
                    if as_json {
                        return Some(print_json(serialize_pretty_json(&snap)));
                    }
                    cli_some_println!(
                        "{}",
                        i18n_cli::space_header(
                            &sanitize_terminal_text(&snap.root_path),
                            &format_size(snap.total_bytes),
                            current_locale()
                        )
                    );
                    for e in snap.entries.iter().take(20) {
                        cli_some_println!(
                            "  - {:>9} ({:>4.1}%)  {}",
                            format_size(e.size_bytes),
                            e.ratio * 100.0,
                            sanitize_terminal_text(&e.name)
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(e) => {
                    eprintln!("{}", sanitize_terminal_text(&e));
                    Some(ExitCode::FAILURE)
                }
            }
        }
        "rollbacks" => {
            if let Err(e) = validate_json_only(rest, first) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let snaps = list_all_rollbacks();
            if as_json {
                return Some(print_json(serialize_pretty_json(&snaps)));
            }
            if snaps.is_empty() {
                cli_some_println!("{}", i18n_cli::rollbacks_empty(current_locale()));
            } else {
                for s in snaps {
                    cli_some_println!(
                        "  - {} v{} ({}, {})",
                        sanitize_terminal_text(&s.app_name),
                        sanitize_terminal_text(&s.version),
                        sanitize_terminal_text(&s.created_label),
                        format_size(s.size_bytes)
                    );
                }
            }
            Some(ExitCode::SUCCESS)
        }
        "defaults" => {
            if let Err(e) = validate_json_only(rest, first) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            let slots = scan_default_app_slots(&snap.apps);
            if as_json {
                return Some(print_json(serialize_pretty_json(&slots)));
            }
            for s in slots {
                cli_some_println!(
                    "  - {:<24} -> {}",
                    s.label,
                    sanitize_terminal_text(&s.current_app_name)
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "ps" => Some(crate::cli_runtime::run_cli_ps(rest, as_json)),
        "apps" => Some(cli_apps::run_apps_cli(rest)),
        "ports" => Some(crate::cli_runtime::run_cli_ports(rest, as_json)),
        "large-files" => Some(crate::cli_evolution::run_cli_large_files(rest, as_json)),
        "snapshots" => Some(crate::cli_evolution::run_cli_snapshots(rest, as_json)),
        "trend" => Some(crate::cli_evolution::run_cli_trend(rest, as_json)),
        "audit" => Some(crate::cli_evolution::run_cli_audit(rest, as_json)),
        "clean" => Some(cli_clean::run_cli_clean(rest, as_json)),
        "doctor" => Some(cli_doctor::run_cli_doctor(rest, as_json)),
        "history" => Some(cli_history::run_cli_history(rest)),
        "slim" => Some(cli_slim::run_cli_slim(rest, as_json)),
        "startup" => Some(cli_startup::run_cli_startup(rest, as_json)),
        "toolchain" => Some(cli_toolchain::run_cli_toolchain(rest, as_json)),
        _ => {
            eprintln!(
                "{}",
                i18n_cli::err_unknown_subcommand(&sanitize_terminal_text(first), current_locale())
            );
            Some(ExitCode::FAILURE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parse_u32_flag_rejects_missing_or_invalid_values() {
        assert_eq!(parse_u32_flag(&vec_s(&[]), "--days", 14), Ok(14));
        assert_eq!(
            parse_u32_flag(&vec_s(&["--days", "30"]), "--days", 14),
            Ok(30)
        );
        assert_eq!(parse_u32_flag(&vec_s(&["--days=0"]), "--days", 14), Ok(0));
        assert!(parse_u32_flag(&vec_s(&["--days"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "abc"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "-5"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days=xyz"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "7", "--days", "abc"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "7", "--days=14"]), "--days", 14).is_err());
    }

    #[test]
    fn validate_flags_blocks_unknown_options_and_accepts_known() {
        assert!(
            validate_flags(
                &vec_s(&["--days", "7", "--apply", "--yes", "--json"]),
                &["--apply", "--yes", "--json"],
                &["--days"]
            )
            .is_ok()
        );
        assert!(
            validate_flags(
                &vec_s(&["--days=7", "--json"]),
                &["--apply", "--yes", "--json"],
                &["--days"]
            )
            .is_ok()
        );
        assert!(validate_flags(&vec_s(&["--day", "7"]), &["--json"], &["--days"]).is_err());
        assert!(validate_flags(&vec_s(&["--days"]), &["--json"], &["--days"]).is_err());
        assert!(is_macos_psn_arg("-psn_0_12345"));
        assert!(!is_macos_psn_arg("--help"));
    }

    #[test]
    fn separate_values_cannot_consume_another_long_option() {
        let flags = ["--apply", "--yes", "--json"];
        let values = ["--dir", "--days"];
        for next in ["--apply", "--yes", "--json", "--days=0", "--typo", "--"] {
            let args = vec_s(&["--dir", next]);
            let error = validate_flags(&args, &flags, &values).expect_err("missing value");
            assert!(error.contains("--dir"));
        }
        let explicit = vec_s(&["--dir=--apply", "--days", "0"]);
        assert!(validate_flags(&explicit, &flags, &values).is_ok());
        assert!(!has_flag(&explicit, "--apply"));
    }

    #[test]
    fn json_only_commands_reject_unexpected_targets() {
        assert!(validate_json_only(&[], "scan").is_ok());
        assert!(validate_json_only(&vec_s(&["--json"]), "scan").is_ok());
        assert!(validate_json_only(&vec_s(&["/tmp", "--json"]), "scan").is_err());
        assert!(validate_json_only(&vec_s(&["--json", "Demo"]), "rollbacks").is_err());
    }

    #[test]
    fn help_text_switches_between_locales_and_lists_core_commands() {
        let zh = help_text(Locale::ZhHans);
        let en = help_text(Locale::En);
        assert!(zh.contains("用法:"));
        assert!(en.contains("Usage:"));
        assert!(!en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        for cmd in [
            "appcycle scan",
            "appcycle updates",
            "appcycle adopt",
            "appcycle purge",
            "appcycle export",
            "appcycle apps",
            "appcycle brew",
            "appcycle extensions",
            "appcycle space",
            "appcycle rollbacks",
            "appcycle defaults",
            "appcycle ps",
            "appcycle ports",
            "appcycle large-files",
            "appcycle snapshots",
            "appcycle trend",
            "appcycle audit",
            "appcycle doctor",
            "appcycle history",
            "appcycle clean",
            "appcycle slim",
            "appcycle startup",
            "appcycle toolchain",
        ] {
            assert!(zh.contains(cmd), "zh help missing {}", cmd);
            assert!(en.contains(cmd), "en help missing {}", cmd);
        }
        for flag in [
            "--reclaimed",
            "--source <all|homebrew|appstore|sparkle|toolchain>",
            "--include-ignored",
            "--skip-running",
            "--dir <PATH>",
            "--kind <KIND>",
            "--min-mb N",
            "--markdown",
        ] {
            assert!(zh.contains(flag), "zh help missing {}", flag);
            assert!(en.contains(flag), "en help missing {}", flag);
        }
    }
}
