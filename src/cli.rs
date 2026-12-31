use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use appcycle_core::adopt::find_adoptable_casks;
use appcycle_core::brew_manage::{inspect_brew_inventory, run_brew_autoremove, run_brew_cleanup};
use appcycle_core::default_apps::scan_default_app_slots;
use appcycle_core::extensions::scan_all_extensions;
use appcycle_core::homebrew::export_apps_json;
use appcycle_core::icon::run_isolated_icon_extract_worker;
use appcycle_core::migration::build_migration_preview;
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::project_purge::{
    PurgeApplyReport, clean_purge_artifacts, default_purge_roots, scan_project_artifacts,
};
use appcycle_core::rollback::list_all_rollbacks;
use appcycle_core::space_lens::scan_space_directory;
use appcycle_core::{
    AppSettings, deduped_total_bytes, format_size, scan_local_full,
    scan_updates_for_apps_full_with_progress, serialize_pretty_json,
};

use crate::i18n::{Locale, cli as i18n_cli, current_locale};

#[path = "cli_apps.rs"]
mod cli_apps;
#[path = "cli_clean.rs"]
mod cli_clean;
#[path = "cli_doctor.rs"]
mod cli_doctor;
#[path = "cli_slim.rs"]
mod cli_slim;
#[path = "cli_startup.rs"]
mod cli_startup;
#[path = "cli_toolchain.rs"]
mod cli_toolchain;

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
            if i + 1 >= args.len() {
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
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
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
        "updates" => {
            if let Err(e) = validate_flags(rest, &["--json", "--toolchain"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            if settings.offline_mode {
                eprintln!("{}", i18n_cli::err_offline_mode(current_locale()));
                return Some(ExitCode::FAILURE);
            }
            let snap = scan_local_full(&settings);
            let check_tc = has_flag(rest, "--toolchain") || settings.check_toolchain_updates;
            let (updates, _) = scan_updates_for_apps_full_with_progress(
                snap.apps,
                settings.check_homebrew_updates,
                check_tc,
                |_, _| {},
            );
            if as_json {
                return Some(print_json(serialize_pretty_json(&updates)));
            }
            if updates.is_empty() {
                cli_some_println!("{}", i18n_cli::updates_all_latest(current_locale()));
            } else {
                cli_some_println!(
                    "{}",
                    i18n_cli::updates_found_header(updates.len(), current_locale())
                );
                for u in updates {
                    cli_some_println!(
                        "  - [{}] {} : {} -> {}",
                        u.source.label(),
                        sanitize_terminal_text(&u.name),
                        sanitize_terminal_text(&u.from_version),
                        sanitize_terminal_text(&u.to_version)
                    );
                }
            }
            Some(ExitCode::SUCCESS)
        }
        "adopt" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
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
        "purge" => {
            if let Err(e) = validate_flags(rest, &["--apply", "--yes", "--json"], &["--days"]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let days = match parse_u32_flag(rest, "--days", 14) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}", e);
                    return Some(ExitCode::FAILURE);
                }
            };
            let settings = AppSettings::load();
            let roots = if settings.purge_roots.is_empty() {
                default_purge_roots()
            } else {
                settings.purge_roots
            };
            let items = scan_project_artifacts(&roots, days);
            if has_flag(rest, "--apply") {
                if (days == 0 || !settings.use_trash) && !has_flag(rest, "--yes") {
                    eprintln!(
                        "{}",
                        i18n_cli::err_purge_safety_block(!settings.use_trash, current_locale())
                    );
                    return Some(ExitCode::FAILURE);
                }
                let (cleaned, reclaimed, errors) =
                    clean_purge_artifacts(&items, &roots, settings.use_trash);
                if as_json {
                    let payload = PurgeApplyReport {
                        cleaned,
                        reclaimed_bytes: reclaimed,
                        errors: errors.clone(),
                    };
                    let code = print_json(serialize_pretty_json(&payload));
                    return Some(if !errors.is_empty() {
                        ExitCode::FAILURE
                    } else {
                        code
                    });
                }
                cli_some_println!(
                    "{}",
                    i18n_cli::purge_applied_summary(
                        cleaned,
                        &format_size(reclaimed),
                        errors.len(),
                        current_locale()
                    )
                );
                for err in &errors {
                    eprintln!("  ! {}", sanitize_terminal_text(err));
                }
                return Some(if errors.is_empty() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                });
            }
            if as_json {
                return Some(print_json(serialize_pretty_json(&items)));
            }
            let total: u64 = items.iter().map(|i| i.size_bytes).sum();
            cli_some_println!(
                "{}",
                i18n_cli::purge_preview_header(
                    &roots,
                    items.len(),
                    days,
                    &format_size(total),
                    current_locale()
                )
            );
            for item in items.iter().take(25) {
                cli_some_println!(
                    "  - {:>9}  [{}]  {}  ({})",
                    format_size(item.size_bytes),
                    item.kind.label(),
                    sanitize_terminal_text(&item.artifact_path),
                    sanitize_terminal_text(&item.age_label)
                );
            }
            Some(ExitCode::SUCCESS)
        }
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
        "brew" => {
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
                eprintln!("{}", i18n_cli::err_brew_too_many_args(current_locale()));
                return Some(ExitCode::FAILURE);
            }
            let sub = pos.first().copied().unwrap_or("inventory");
            match sub {
                "autoremove" => match run_brew_autoremove() {
                    Ok(m) => {
                        if as_json {
                            return Some(print_json(serialize_pretty_json(&m)));
                        }
                        cli_some_println!("{}", sanitize_terminal_text(&m));
                        Some(ExitCode::SUCCESS)
                    }
                    Err(e) => {
                        eprintln!("{}", sanitize_terminal_text(&e));
                        Some(ExitCode::FAILURE)
                    }
                },
                "cleanup" => match run_brew_cleanup() {
                    Ok(m) => {
                        if as_json {
                            return Some(print_json(serialize_pretty_json(&m)));
                        }
                        cli_some_println!("{}", sanitize_terminal_text(&m));
                        Some(ExitCode::SUCCESS)
                    }
                    Err(e) => {
                        eprintln!("{}", sanitize_terminal_text(&e));
                        Some(ExitCode::FAILURE)
                    }
                },
                "inventory" => {
                    let inv = inspect_brew_inventory();
                    if as_json {
                        return Some(print_json(serialize_pretty_json(&inv)));
                    }
                    cli_some_println!(
                        "{}",
                        i18n_cli::brew_inventory_summary(
                            &sanitize_terminal_text(&inv.brew_path),
                            inv.leaves.len(),
                            inv.auto_deps.len(),
                            inv.casks.len(),
                            inv.autoremove_candidates.len(),
                            &format_size(inv.cache_bytes),
                            inv.services.len(),
                            current_locale()
                        )
                    );
                    Some(ExitCode::SUCCESS)
                }
                _ => {
                    eprintln!(
                        "{}",
                        i18n_cli::err_brew_unsupported_sub(
                            &sanitize_terminal_text(sub),
                            current_locale()
                        )
                    );
                    Some(ExitCode::FAILURE)
                }
            }
        }
        "extensions" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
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
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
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
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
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
            "appcycle clean",
            "appcycle slim",
            "appcycle startup",
            "appcycle toolchain",
        ] {
            assert!(zh.contains(cmd), "zh help missing {}", cmd);
            assert!(en.contains(cmd), "en help missing {}", cmd);
        }
    }
}
