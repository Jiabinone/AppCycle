//! 无头 CLI 运行态治理子命令：`appcycle ps`（应用家族物理内存/CPU/孤儿暗桩）与 `appcycle ports`（零 `lsof` 端口查杀）。

use std::process::ExitCode;
use std::time::Duration;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::proc_ffi::query_pid_live_identity;
use appcycle_core::runtime::{
    PortKillOutcome, format_runtime_markdown, sample_runtime_once, terminate_single_process,
};
use appcycle_core::{AppSettings, format_size, scan_fast, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, parse_u32_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale};

fn wait_pid_exit_briefly(pid: u32, start_tvsec: u64, max_wait: Duration) -> bool {
    let step = Duration::from_millis(50);
    let mut waited = Duration::ZERO;
    loop {
        match query_pid_live_identity(pid) {
            None => return true,
            Some((live_st, _, _)) if start_tvsec > 0 && live_st != start_tvsec => return true,
            Some(_) => {
                if waited >= max_wait {
                    return false;
                }
                std::thread::sleep(step);
                waited += step;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PsCliOptions {
    pub only_orphans: bool,
    pub sort_cpu: bool,
    pub as_json: bool,
    pub as_markdown: bool,
    pub limit: usize,
}

pub(crate) fn parse_ps_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<PsCliOptions, String> {
    validate_flags(
        rest,
        &["--orphans", "--cpu", "--json", "--markdown"],
        &["--limit"],
    )?;
    let limit = match parse_u32_flag(rest, "--limit", 25)? {
        0 => return Err(i18n_cli::err_limit_must_be_positive(loc).to_string()),
        n => n as usize,
    };
    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }
    Ok(PsCliOptions {
        only_orphans: has_flag(rest, "--orphans"),
        sort_cpu: has_flag(rest, "--cpu"),
        as_json: json_flag,
        as_markdown,
        limit,
    })
}

pub(crate) fn run_cli_ps(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_ps_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    let only_orphans = opts.only_orphans;
    let sort_cpu = opts.sort_cpu;
    let limit = opts.limit;

    let settings = AppSettings::load();
    let fast = scan_fast(&settings);
    let mut snap = sample_runtime_once(&fast.apps, &fast.startup_items, false, true);

    if opts.as_markdown {
        let md = format_runtime_markdown(&snap, sort_cpu, only_orphans, limit, loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        return ExitCode::SUCCESS;
    }

    if sort_cpu {
        snap.families.sort_by(|a, b| {
            b.total_cpu_pct
                .total_cmp(&a.total_cpu_pct)
                .then_with(|| b.total_footprint_bytes.cmp(&a.total_footprint_bytes))
        });
        snap.orphans.sort_by(|a, b| {
            b.cpu_pct
                .total_cmp(&a.cpu_pct)
                .then_with(|| b.footprint_bytes.cmp(&a.footprint_bytes))
        });
    }

    if opts.as_json {
        snap.orphans.truncate(limit);
        if only_orphans {
            return print_json(serialize_pretty_json(&snap.orphans));
        }
        snap.families.truncate(limit);
        return print_json(serialize_pretty_json(&snap));
    }
    let mem = snap.memory;
    cli_println!(
        "{}",
        i18n_cli::ps_memory_summary(
            mem.pressure.label(),
            &format_size(mem.used_bytes),
            &format_size(mem.total_bytes),
            &format_size(mem.app_bytes),
            &format_size(mem.wired_bytes),
            &format_size(mem.compressed_bytes),
            &format_size(mem.swap_used_bytes),
            &format_size(mem.swap_total_bytes),
            loc,
        )
    );

    if only_orphans {
        if snap.orphans.is_empty() {
            cli_println!("{}", i18n_cli::ps_no_orphans(loc));
            return ExitCode::SUCCESS;
        }
        cli_println!("{}", i18n_cli::ps_orphans_header(snap.orphans.len(), loc));
        for o in snap.orphans.iter().take(limit) {
            let startup_tag = o
                .matched_startup_label
                .as_deref()
                .map(|l| i18n_cli::ps_startup_tag(&sanitize_terminal_text(l), loc))
                .unwrap_or_default();
            cli_println!(
                "  - PID {:<6} {:>9}  CPU {:>5.1}%  [{}] {}{} ({})",
                o.pid,
                format_size(o.footprint_bytes),
                o.cpu_pct,
                o.kind.label(),
                sanitize_terminal_text(&o.name),
                startup_tag,
                sanitize_terminal_text(&o.exe_path)
            );
        }
        return ExitCode::SUCCESS;
    }

    cli_println!(
        "{}",
        i18n_cli::ps_families_header(
            limit.min(snap.families.len()),
            snap.families.len(),
            snap.total_processes,
            loc
        )
    );
    for f in snap.families.iter().take(limit) {
        let mut tags = Vec::new();
        if f.process_count > 1 {
            tags.push(i18n_cli::ps_tag_procs(f.process_count, loc));
        }
        if f.has_rosetta {
            tags.push(i18n_cli::ps_tag_rosetta(loc).into());
        }
        if f.is_frozen() {
            tags.push(i18n_cli::ps_tag_frozen(loc).into());
        }
        let suffix = if tags.is_empty() {
            String::new()
        } else {
            format!(" ({})", tags.join(", "))
        };
        cli_println!(
            "  - {:>9}  CPU {:>5.1}%  PID {:<6} {}{}",
            format_size(f.total_footprint_bytes),
            f.total_cpu_pct,
            f.lead_pid,
            sanitize_terminal_text(&f.display_name),
            suffix
        );
    }
    ExitCode::SUCCESS
}

pub(crate) fn run_cli_ports(rest: &[String], as_json: bool) -> ExitCode {
    if let Err(e) = validate_flags(rest, &["--kill", "--force", "--json"], &[]) {
        eprintln!("{}", e);
        return ExitCode::FAILURE;
    }
    let positional: Vec<&str> = rest
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    let loc = current_locale();
    if positional.len() > 1 {
        eprintln!("{}", i18n_cli::err_ports_too_many_args(loc));
        return ExitCode::FAILURE;
    }
    let target_port: Option<u16> = match positional.first() {
        Some(raw) => {
            let trimmed = raw.trim_start_matches(':');
            match trimmed.parse::<u16>() {
                Ok(p) if p > 0 => Some(p),
                _ => {
                    eprintln!(
                        "{}",
                        i18n_cli::err_invalid_port(&sanitize_terminal_text(raw), loc)
                    );
                    return ExitCode::FAILURE;
                }
            }
        }
        None => None,
    };

    let force = has_flag(rest, "--force");
    let do_kill = has_flag(rest, "--kill") || force;
    if do_kill && target_port.is_none() {
        eprintln!("{}", i18n_cli::err_ports_kill_needs_port(loc));
        return ExitCode::FAILURE;
    }

    let settings = AppSettings::load();
    let fast = scan_fast(&settings);
    let snap = sample_runtime_once(&fast.apps, &[], true, false);
    let matched: Vec<_> = snap
        .ports
        .into_iter()
        .filter(|p| target_port.map(|tp| p.port == tp).unwrap_or(true))
        .collect();

    if do_kill {
        let port = target_port.unwrap_or(0);
        if matched.is_empty() {
            if as_json {
                let empty: Vec<PortKillOutcome> = Vec::new();
                return print_json(serialize_pretty_json(&empty));
            }
            cli_println!("{}", i18n_cli::ports_no_listener(port, loc));
            return ExitCode::SUCCESS;
        }
        let mut outcomes = Vec::new();
        let mut any_err = false;
        for pt in matched {
            match terminate_single_process(
                pt.pid,
                Some(pt.start_tvsec),
                &pt.exe_path,
                &pt.process_name,
                force,
            ) {
                Ok(()) => {
                    let exited = wait_pid_exit_briefly(
                        pt.pid,
                        pt.start_tvsec,
                        Duration::from_millis(if force { 150 } else { 350 }),
                    );
                    if exited {
                        outcomes.push(PortKillOutcome {
                            port: pt.port,
                            pid: pt.pid,
                            process_name: pt.process_name,
                            released: true,
                            message: i18n_cli::ports_kill_exited(force, loc),
                        });
                    } else {
                        any_err = true;
                        outcomes.push(PortKillOutcome {
                            port: pt.port,
                            pid: pt.pid,
                            process_name: pt.process_name,
                            released: false,
                            message: i18n_cli::ports_kill_still_running(loc),
                        });
                    }
                }
                Err(e) => {
                    any_err = true;
                    outcomes.push(PortKillOutcome {
                        port: pt.port,
                        pid: pt.pid,
                        process_name: pt.process_name,
                        released: false,
                        message: e,
                    });
                }
            }
        }
        if as_json {
            let code = print_json(serialize_pretty_json(&outcomes));
            return if any_err { ExitCode::FAILURE } else { code };
        }
        for o in &outcomes {
            if o.released {
                cli_println!(
                    "{}",
                    i18n_cli::ports_released_line(
                        o.port,
                        &sanitize_terminal_text(&o.process_name),
                        o.pid,
                        &sanitize_terminal_text(&o.message),
                        loc
                    )
                );
            } else {
                eprintln!(
                    "{}",
                    i18n_cli::ports_release_failed_line(
                        o.port,
                        &sanitize_terminal_text(&o.process_name),
                        o.pid,
                        &sanitize_terminal_text(&o.message),
                        loc
                    )
                );
            }
        }
        return if any_err {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }

    if as_json {
        return print_json(serialize_pretty_json(&matched));
    }
    if matched.is_empty() {
        if let Some(p) = target_port {
            cli_println!("{}", i18n_cli::ports_idle(p, loc));
        } else {
            cli_println!("{}", i18n_cli::ports_none_detected(loc));
        }
        return ExitCode::SUCCESS;
    }
    cli_println!("{}", i18n_cli::ports_found_header(matched.len(), loc));
    for pt in matched {
        let loc = pt.project_cwd.as_deref().unwrap_or(pt.exe_path.as_str());
        cli_println!(
            "  - :{:<6} {:<3} {:<15} PID {:<6} {:>9}  {} ({})",
            pt.port,
            pt.protocol.label(),
            sanitize_terminal_text(&pt.bind_addr),
            pt.pid,
            format_size(pt.footprint_bytes),
            sanitize_terminal_text(&pt.process_name),
            sanitize_terminal_text(loc)
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_string()).collect()
    }

    #[test]
    fn cli_ports_rejects_kill_without_port_and_invalid_port_numbers() {
        assert_eq!(run_cli_ports(&s(&["--kill"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["--force"]), true), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["0"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["99999"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["abc"]), false), ExitCode::FAILURE);
        assert_eq!(
            run_cli_ports(&s(&["3000", "8080"]), false),
            ExitCode::FAILURE
        );
        assert_eq!(run_cli_ports(&s(&["--unknown"]), false), ExitCode::FAILURE);
    }

    #[test]
    fn cli_ps_rejects_zero_limit_and_unknown_flags() {
        assert_eq!(run_cli_ps(&s(&["--limit", "0"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ps(&s(&["--bogus"]), false), ExitCode::FAILURE);
    }

    #[test]
    fn cli_ps_accepts_markdown_and_rejects_json_markdown_conflict() {
        let opts = parse_ps_options(
            &s(&["--orphans", "--cpu", "--markdown", "--limit", "10"]),
            false,
            Locale::En,
        )
        .expect("markdown with orphans, cpu, and limit should parse");
        assert_eq!(
            opts,
            PsCliOptions {
                only_orphans: true,
                sort_cpu: true,
                as_json: false,
                as_markdown: true,
                limit: 10,
            }
        );

        let err_en = parse_ps_options(&s(&["--json", "--markdown"]), true, Locale::En)
            .expect_err("json + markdown must conflict");
        assert_eq!(err_en, i18n_cli::err_doctor_conflicting_formats(Locale::En));

        let err_zh = parse_ps_options(&s(&["--json", "--markdown"]), false, Locale::ZhHans)
            .expect_err("inline --json + --markdown must conflict");
        assert_eq!(
            err_zh,
            i18n_cli::err_doctor_conflicting_formats(Locale::ZhHans)
        );

        assert_eq!(
            run_cli_ps(&s(&["--json", "--markdown"]), true),
            ExitCode::FAILURE
        );
        assert_eq!(
            run_cli_ps(&s(&["--json", "--markdown"]), false),
            ExitCode::FAILURE
        );
    }
}
