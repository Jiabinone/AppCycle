//! 无头 CLI 运行态深度运维扩展：`ports` 暴露面审计/安全批量释放与 `ps --sleep-blockers` 休眠拦截排查。

use std::fmt::Write as _;
use std::process::ExitCode;
use std::time::Duration;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::runtime::ports_exposure::{
    BatchPortTarget, PortExposure, PortExposureFilter, classify_port_exposure,
    filter_ports_by_exposure, plan_batch_release, summarize_port_exposures,
};
use appcycle_core::runtime::sleep_blockers::{
    SleepBlockersSnapshot, filter_sleep_blockers, format_sleep_blockers_markdown,
    scan_sleep_blockers,
};
use appcycle_core::runtime::{
    ListeningPortItem, PortKillOutcome, format_ports_markdown, sample_runtime_once,
    terminate_single_process,
};
use appcycle_core::{AppSettings, format_size, scan_fast, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, print_json, validate_flags};
use crate::cli_runtime::{PsCliOptions, wait_pid_exit_briefly};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PortsCliOptions {
    pub target_port: Option<u16>,
    pub exposure_filter: PortExposureFilter,
    pub as_json: bool,
    pub as_markdown: bool,
    pub kill: bool,
    pub force: bool,
    pub release_dev: bool,
    pub yes: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BatchReleaseOutcomeItem {
    pid: u32,
    process_name: String,
    ports: Vec<u16>,
    released: bool,
    message: String,
}

pub(crate) fn parse_ports_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<PortsCliOptions, String> {
    const ALLOWED: &[&str] = &[
        "--exposed",
        "--loopback",
        "--markdown",
        "--json",
        "--release-dev",
        "--yes",
        "--force",
        "--kill",
    ];
    validate_flags(rest, ALLOWED, &[])?;
    let positional: Vec<&str> = rest
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    if positional.len() > 1 {
        return Err(i18n_cli::err_ports_too_many_args(loc).to_string());
    }
    let target_port = match positional.first() {
        Some(raw) => match raw.trim_start_matches(':').parse::<u16>() {
            Ok(p) if p > 0 => Some(p),
            _ => {
                return Err(i18n_cli::err_invalid_port(
                    &sanitize_terminal_text(raw),
                    loc,
                ));
            }
        },
        None => None,
    };

    let (exposed, loopback) = (has_flag(rest, "--exposed"), has_flag(rest, "--loopback"));
    if exposed && loopback {
        return Err(i18n_cli::err_ports_exposure_conflict(loc).to_string());
    }
    let exposure_filter = if exposed {
        PortExposureFilter::LanExposedOnly
    } else if loopback {
        PortExposureFilter::LoopbackOnly
    } else {
        PortExposureFilter::All
    };

    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }

    let (kill, force) = (has_flag(rest, "--kill"), has_flag(rest, "--force"));
    let (release_dev, yes) = (has_flag(rest, "--release-dev"), has_flag(rest, "--yes"));
    if release_dev {
        if target_port.is_some() || kill {
            return Err(i18n_cli::err_ports_release_dev_conflict(loc).to_string());
        }
        if !yes {
            return Err(i18n_cli::err_ports_release_dev_needs_yes(loc).to_string());
        }
    } else if (kill || force) && target_port.is_none() {
        return Err(i18n_cli::err_ports_kill_needs_port(loc).to_string());
    }

    Ok(PortsCliOptions {
        target_port,
        exposure_filter,
        as_json: json_flag,
        as_markdown,
        kill,
        force,
        release_dev,
        yes,
    })
}

pub(crate) fn port_exposure_tag(exposure: PortExposure) -> &'static str {
    match exposure {
        PortExposure::Loopback => "Loopback",
        PortExposure::LanExposed => "LAN 0.0.0.0",
        PortExposure::InterfaceBound => "LAN Bind",
    }
}

pub(crate) fn format_ports_text(
    ports: &[ListeningPortItem],
    target_port: Option<u16>,
    filter: PortExposureFilter,
    loc: Locale,
) -> String {
    if ports.is_empty() {
        if let Some(p) = target_port
            && filter == PortExposureFilter::All
        {
            return i18n_cli::ports_idle(p, loc);
        }
        if filter != PortExposureFilter::All {
            return pick_for(
                loc,
                "当前暴露面筛选下无匹配监听端口。",
                "No listening ports match the exposure filter.",
            )
            .to_string();
        }
        return i18n_cli::ports_none_detected(loc).to_string();
    }

    let s = summarize_port_exposures(ports);
    let lan_total = s.lan_exposed_count + s.interface_bound_count;
    let mut out = String::new();
    let _ = writeln!(out, "{}", i18n_cli::ports_found_header(ports.len(), loc));
    let _ = match loc {
        Locale::ZhHans => writeln!(
            out,
            "暴露面汇总：总数 {} · 局域网暴露 {}（通配 {} / 指定网卡 {}）· 本机回环 {} · 可安全释放进程 {}",
            s.total,
            lan_total,
            s.lan_exposed_count,
            s.interface_bound_count,
            s.loopback_count,
            s.releasable_process_count
        ),
        Locale::En => writeln!(
            out,
            "Exposure summary: {} total · {} LAN-exposed ({} wildcard / {} interface) · {} loopback · {} releasable processes",
            s.total,
            lan_total,
            s.lan_exposed_count,
            s.interface_bound_count,
            s.loopback_count,
            s.releasable_process_count
        ),
    };
    for pt in ports {
        let tag = port_exposure_tag(classify_port_exposure(&pt.bind_addr));
        let path_info = pt.project_cwd.as_deref().unwrap_or(pt.exe_path.as_str());
        let _ = writeln!(
            out,
            "  - :{:<6} {:<3} {:<15} [{:<11}] PID {:<6} {:>9}  {} ({})",
            pt.port,
            pt.protocol.label(),
            sanitize_terminal_text(&pt.bind_addr),
            tag,
            pt.pid,
            format_size(pt.footprint_bytes),
            sanitize_terminal_text(&pt.process_name),
            sanitize_terminal_text(path_info)
        );
    }
    out.trim_end_matches('\n').to_string()
}

fn terminate_and_confirm(
    pid: u32,
    start_tvsec: u64,
    exe_path: &str,
    process_name: &str,
    force: bool,
    loc: Locale,
) -> (bool, String) {
    match terminate_single_process(pid, Some(start_tvsec), exe_path, process_name, force) {
        Ok(()) => {
            let wait = Duration::from_millis(if force { 150 } else { 350 });
            if wait_pid_exit_briefly(pid, start_tvsec, wait) {
                (true, i18n_cli::ports_kill_exited(force, loc))
            } else {
                (false, i18n_cli::ports_kill_still_running(loc))
            }
        }
        Err(e) => (false, e),
    }
}

fn format_batch_release_json(items: &[BatchReleaseOutcomeItem]) -> Result<String, String> {
    if items.is_empty() {
        return Ok("[]".to_string());
    }
    let mut blocks = Vec::with_capacity(items.len());
    for item in items {
        let name_json = serialize_pretty_json(&item.process_name)?;
        let ports_json = format!(
            "[{}]",
            item.ports
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
        let msg_json = serialize_pretty_json(&item.message)?;
        blocks.push(format!(
            "  {{\n    \"pid\": {},\n    \"process_name\": {name_json},\n    \"ports\": {ports_json},\n    \"released\": {},\n    \"message\": {msg_json}\n  }}",
            item.pid, item.released
        ));
    }
    Ok(format!("[\n{}\n]", blocks.join(",\n")))
}

fn scoped_ports(
    mut ports: Vec<ListeningPortItem>,
    opts: PortsCliOptions,
) -> Vec<ListeningPortItem> {
    let filter = opts.exposure_filter;
    ports.retain(|pt| {
        opts.target_port.is_none_or(|port| pt.port == port)
            && filter.matches(classify_port_exposure(&pt.bind_addr))
    });
    // 列表保留每个套接字。释放以进程为单位，必须先按绑定地址筛选再去重。
    if opts.kill || opts.force {
        let mut seen = std::collections::HashSet::new();
        ports.retain(|pt| seen.insert((pt.pid, pt.start_tvsec)));
    }
    ports
}

fn run_single_port_kill(
    matched: Vec<ListeningPortItem>,
    opts: PortsCliOptions,
    loc: Locale,
) -> ExitCode {
    if matched.is_empty() {
        if opts.as_json {
            return print_json(serialize_pretty_json(&Vec::<PortKillOutcome>::new()));
        }
        let message = if opts.exposure_filter == PortExposureFilter::All {
            i18n_cli::ports_no_listener(opts.target_port.unwrap_or(0), loc)
        } else {
            format_ports_text(&[], opts.target_port, opts.exposure_filter, loc)
        };
        cli_println!("{}", message);
        return ExitCode::SUCCESS;
    }
    let mut outcomes = Vec::with_capacity(matched.len());
    let mut any_err = false;
    for pt in matched {
        let (released, message) = terminate_and_confirm(
            pt.pid,
            pt.start_tvsec,
            &pt.exe_path,
            &pt.process_name,
            opts.force,
            loc,
        );
        any_err |= !released;
        outcomes.push(PortKillOutcome {
            port: pt.port,
            pid: pt.pid,
            process_name: pt.process_name,
            released,
            message,
        });
    }
    if opts.as_json {
        let code = print_json(serialize_pretty_json(&outcomes));
        return if any_err { ExitCode::FAILURE } else { code };
    }
    for o in &outcomes {
        let (name, msg) = (
            sanitize_terminal_text(&o.process_name),
            sanitize_terminal_text(&o.message),
        );
        if o.released {
            cli_println!(
                failed = any_err,
                "{}",
                i18n_cli::ports_released_line(o.port, &name, o.pid, &msg, loc)
            );
        } else {
            eprintln!(
                "{}",
                i18n_cli::ports_release_failed_line(o.port, &name, o.pid, &msg, loc)
            );
        }
    }
    if any_err {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn batch_release_outcomes(
    scoped: &[&ListeningPortItem],
    loc: Locale,
    mut release: impl FnMut(&BatchPortTarget) -> (bool, String),
) -> Vec<BatchReleaseOutcomeItem> {
    let plan = plan_batch_release(scoped);
    let mut outcomes = Vec::with_capacity(plan.targets.len() + plan.skipped.len());
    for target in plan.skipped {
        outcomes.push(BatchReleaseOutcomeItem {
            pid: target.pid,
            process_name: target.process_name,
            ports: target.ports,
            released: false,
            message: pick_for(
                loc,
                "已跳过，进程身份缺失或不一致",
                "Skipped due to missing or conflicting process identity",
            )
            .to_string(),
        });
    }
    for target in plan.targets {
        let (released, message) = release(&target);
        outcomes.push(BatchReleaseOutcomeItem {
            pid: target.pid,
            process_name: target.process_name,
            ports: target.ports,
            released,
            message,
        });
    }
    outcomes
}

fn batch_exit_code(outcomes: &[BatchReleaseOutcomeItem], output: ExitCode) -> ExitCode {
    if outcomes.iter().any(|item| !item.released) {
        ExitCode::FAILURE
    } else {
        output
    }
}

fn run_batch_release_ports(
    ports: &[ListeningPortItem],
    opts: PortsCliOptions,
    loc: Locale,
) -> ExitCode {
    let refs: Vec<&ListeningPortItem> = ports.iter().collect();
    let scoped = filter_ports_by_exposure(&refs, opts.exposure_filter);
    let outcomes = batch_release_outcomes(&scoped, loc, |target| {
        terminate_and_confirm(
            target.pid,
            target.start_tvsec,
            &target.exe_path,
            &target.process_name,
            opts.force,
            loc,
        )
    });
    if opts.as_json {
        return batch_exit_code(&outcomes, print_json(format_batch_release_json(&outcomes)));
    }
    if outcomes.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "当前筛选下无可安全批量释放的非保护监听进程。",
                "No releasable non-protected listening processes matched."
            )
        );
        return ExitCode::SUCCESS;
    }

    for o in &outcomes {
        let ports_str = o
            .ports
            .iter()
            .map(|p| format!(":{p}"))
            .collect::<Vec<_>>()
            .join(", ");
        let (name, msg) = (
            sanitize_terminal_text(&o.process_name),
            sanitize_terminal_text(&o.message),
        );
        if o.released {
            cli_println!(
                failed = outcomes.iter().any(|item| !item.released),
                "{}",
                match loc {
                    Locale::ZhHans =>
                        format!("已释放 {ports_str} · {name} (PID {}) — {msg}", o.pid),
                    Locale::En => format!("Released {ports_str} · {name} (PID {}) — {msg}", o.pid),
                }
            );
        } else {
            eprintln!(
                "{}",
                match loc {
                    Locale::ZhHans =>
                        format!("释放未完成 {ports_str} · {name} (PID {})：{msg}", o.pid),
                    Locale::En => format!(
                        "Release incomplete {ports_str} · {name} (PID {}): {msg}",
                        o.pid
                    ),
                }
            );
        }
    }
    batch_exit_code(&outcomes, ExitCode::SUCCESS)
}

pub(crate) fn run_cli_ports_ext(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_ports_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let settings = AppSettings::load();
    let fast = scan_fast(&settings);
    let snap = sample_runtime_once(&fast.apps, &[], true, false);
    if opts.release_dev {
        return run_batch_release_ports(&snap.ports, opts, loc);
    }
    let filtered = scoped_ports(snap.ports, opts);
    if opts.kill || opts.force {
        return run_single_port_kill(filtered, opts, loc);
    }
    if opts.as_json {
        return print_json(serialize_pretty_json(&filtered));
    }
    if opts.as_markdown {
        cli_println!(
            "{}",
            format_ports_markdown(&filtered, loc).trim_end_matches('\n')
        );
        return ExitCode::SUCCESS;
    }
    cli_println!(
        "{}",
        format_ports_text(&filtered, opts.target_port, opts.exposure_filter, loc)
    );
    ExitCode::SUCCESS
}

pub(crate) fn format_sleep_blockers_text(
    snap: &SleepBlockersSnapshot,
    total_before_filter: usize,
    actionable_only: bool,
    loc: Locale,
) -> String {
    let mut out = String::new();
    let status = if snap.system_sleep_blocked || snap.display_sleep_blocked {
        pick_for(loc, "存在活跃休眠拦截", "Sleep blockers active")
    } else {
        pick_for(
            loc,
            "无活跃休眠拦截，可正常休眠",
            "No active sleep blockers",
        )
    };
    let _ = match loc {
        Locale::ZhHans => writeln!(
            out,
            "休眠拦截态势：{status}（PreventSystemSleep={} · PreventUserIdleSystemSleep={} · PreventUserIdleDisplaySleep={} · 显示 {}/{} 条）",
            snap.prevent_system_sleep_count,
            snap.prevent_user_idle_system_sleep_count,
            snap.prevent_user_idle_display_sleep_count,
            snap.items.len(),
            total_before_filter
        ),
        Locale::En => writeln!(
            out,
            "Sleep Blockers: {status} (PreventSystemSleep={} · PreventUserIdleSystemSleep={} · PreventUserIdleDisplaySleep={} · showing {}/{})",
            snap.prevent_system_sleep_count,
            snap.prevent_user_idle_system_sleep_count,
            snap.prevent_user_idle_display_sleep_count,
            snap.items.len(),
            total_before_filter
        ),
    };
    if snap.items.is_empty() {
        let msg = if actionable_only && total_before_filter > 0 {
            pick_for(
                loc,
                "当前仅存在受系统保护的电源断言，无安全可终止的非系统进程。",
                "Only system-protected power assertions remain; no actionable user processes found.",
            )
        } else {
            pick_for(
                loc,
                "当前无活跃的进程级电源断言。",
                "No active process-level power assertions found.",
            )
        };
        out.push_str(msg);
        return out;
    }
    for item in &snap.items {
        let prot = if item.protected {
            pick_for(loc, "受保护", "Protected")
        } else {
            pick_for(loc, "可治理", "Actionable")
        };
        let mut reason = sanitize_terminal_text(&item.reason);
        if let Some(cpid) = item.created_for_pid {
            let label = pick_for(loc, "代持 PID ", "Created for PID: ");
            let _ = write!(reason, " [{label}{cpid}]");
        }
        if let Some(ref det) = item.details {
            let _ = write!(reason, " — {}", sanitize_terminal_text(det));
        }
        let _ = writeln!(
            out,
            "  - [{}] PID {:<6} {:<18} {:<28} {:<9} [{}] {}",
            item.category.label_for(loc),
            item.pid,
            sanitize_terminal_text(&item.process_name),
            sanitize_terminal_text(&item.assertion_type),
            sanitize_terminal_text(&item.duration_label),
            prot,
            reason
        );
    }
    out.trim_end_matches('\n').to_string()
}

pub(crate) fn run_cli_ps_sleep_blockers(opts: &PsCliOptions, loc: Locale) -> ExitCode {
    let snap = match scan_sleep_blockers() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    let total_before_filter = snap.items.len();
    let filter = opts.sleep_filter();
    let items = filter_sleep_blockers(&snap.items, filter, &opts.search)
        .into_iter()
        .take(opts.limit)
        .cloned()
        .collect();
    let filtered = SleepBlockersSnapshot { items, ..snap };
    if opts.as_json {
        return print_json(serialize_pretty_json(&filtered));
    }
    if !opts.search.is_empty() && filtered.items.is_empty() {
        cli_println!("{}", opts.empty_sleep_search(loc));
        return ExitCode::SUCCESS;
    }
    if opts.as_markdown {
        cli_println!(
            "{}",
            format_sleep_blockers_markdown(&filtered, loc).trim_end_matches('\n')
        );
        return ExitCode::SUCCESS;
    }
    cli_println!(
        "{}",
        format_sleep_blockers_text(&filtered, total_before_filter, opts.actionable_only, loc)
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
#[path = "cli_runtime_ext/tests.rs"]
mod tests;
