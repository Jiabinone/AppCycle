//! 无头 CLI 运行态深度运维扩展：`ports` 暴露面审计/安全批量释放与 `ps --sleep-blockers` 休眠拦截排查。

use std::fmt::Write as _;
use std::process::ExitCode;
use std::time::Duration;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::runtime::ports_exposure::{
    PortExposure, PortExposureFilter, classify_port_exposure, filter_ports_by_exposure,
    select_batch_release_targets, summarize_port_exposures,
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

fn run_batch_release_ports(
    ports: &[ListeningPortItem],
    opts: PortsCliOptions,
    loc: Locale,
) -> ExitCode {
    let refs: Vec<&ListeningPortItem> = ports.iter().collect();
    let scoped = filter_ports_by_exposure(&refs, opts.exposure_filter);
    let targets = select_batch_release_targets(&scoped);
    if targets.is_empty() {
        if opts.as_json {
            return print_json(Ok("[]".to_string()));
        }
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

    let mut outcomes = Vec::with_capacity(targets.len());
    let mut any_err = false;
    for target in targets {
        if target.pid <= 1 || target.start_tvsec == 0 || target.exe_path.trim().is_empty() {
            outcomes.push(BatchReleaseOutcomeItem {
                pid: target.pid,
                process_name: target.process_name,
                ports: target.ports,
                released: false,
                message: pick_for(
                    loc,
                    "已跳过：缺少有效进程启动标识",
                    "Skipped: missing valid process identity",
                )
                .to_string(),
            });
            continue;
        }
        let (released, message) = terminate_and_confirm(
            target.pid,
            target.start_tvsec,
            &target.exe_path,
            &target.process_name,
            opts.force,
            loc,
        );
        any_err |= !released;
        outcomes.push(BatchReleaseOutcomeItem {
            pid: target.pid,
            process_name: target.process_name,
            ports: target.ports,
            released,
            message,
        });
    }
    if opts.as_json {
        let code = print_json(format_batch_release_json(&outcomes));
        return if any_err { ExitCode::FAILURE } else { code };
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
    if any_err {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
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
mod tests {
    use super::*;
    use appcycle_core::proc_ffi::PortProtocol;
    use appcycle_core::runtime::sleep_blockers::{SleepBlockerCategory, SleepBlockerItem};

    fn s(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_string()).collect()
    }

    fn mk_port(port: u16, bind_addr: &str, pid: u32, is_protected: bool) -> ListeningPortItem {
        ListeningPortItem {
            port,
            protocol: PortProtocol::Tcp,
            bind_addr: bind_addr.to_string(),
            pid,
            start_tvsec: 100,
            process_name: format!("dev-{pid}"),
            exe_path: format!("/usr/local/bin/dev-{pid}"),
            icon_png_path: None,
            icon_text: "D".to_string(),
            icon_color: 0,
            project_cwd: Some("/tmp/proj".to_string()),
            host_family_name: None,
            host_app_id: None,
            footprint_bytes: 4096,
            is_protected,
        }
    }

    #[test]
    fn single_port_release_uses_preview_scope_and_selects_each_process_once() {
        let ports = vec![
            mk_port(3000, "127.0.0.1", 101, false),
            mk_port(3000, "::1", 101, false),
            mk_port(3000, "0.0.0.0", 202, false),
            mk_port(3000, "192.168.1.10", 303, false),
            mk_port(8080, "::", 404, false),
        ];
        let pids = |args: &[&str]| {
            let opts = parse_ports_options(&s(args), false, Locale::En).expect("valid args");
            scoped_ports(ports.clone(), opts)
                .into_iter()
                .map(|item| item.pid)
                .collect::<Vec<_>>()
        };
        assert_eq!(pids(&["3000", "--loopback"]), [101, 101]);
        assert_eq!(pids(&["3000", "--loopback", "--force"]), [101]);
        assert_eq!(pids(&["3000", "--exposed", "--kill"]), [202, 303]);
        assert_eq!(pids(&[":3000", "--kill"]), [101, 202, 303]);
        assert!(pids(&["8080", "--loopback", "--kill"]).is_empty());
    }

    #[test]
    fn single_port_filters_bindings_before_grouping_by_process_identity() {
        let opts = parse_ports_options(&s(&["80", "--exposed", "--kill"]), false, Locale::En)
            .expect("valid release");
        let mut reused = mk_port(80, "::", 202, false);
        reused.start_tvsec = 200;
        let ports = vec![
            mk_port(80, "::1", 202, false),
            mk_port(80, "0.0.0.0", 202, false),
            reused,
        ];
        let selected = scoped_ports(ports, opts);
        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].bind_addr, "0.0.0.0");
        assert_eq!(selected[1].start_tvsec, 200);
    }

    #[test]
    fn parse_ports_options_covers_exposure_markdown_and_release_dev() {
        let exposed = parse_ports_options(&s(&["--exposed", "--markdown"]), false, Locale::En)
            .expect("exposed+markdown");
        assert_eq!(exposed.exposure_filter, PortExposureFilter::LanExposedOnly);
        assert!(exposed.as_markdown);

        let loopback = parse_ports_options(
            &s(&[":3000", "--loopback", "--json"]),
            false,
            Locale::ZhHans,
        )
        .expect("loopback+port");
        assert_eq!(loopback.target_port, Some(3000));
        assert_eq!(loopback.exposure_filter, PortExposureFilter::LoopbackOnly);
        assert!(loopback.as_json);

        let batch = parse_ports_options(
            &s(&["--release-dev", "--yes", "--force", "--exposed"]),
            false,
            Locale::En,
        )
        .expect("release-dev");
        assert!(batch.release_dev && batch.yes && batch.force);
        assert_eq!(batch.exposure_filter, PortExposureFilter::LanExposedOnly);
    }

    #[test]
    fn parse_ports_options_rejects_conflicts_and_unsafe_release_dev() {
        assert_eq!(
            parse_ports_options(&s(&["--exposed", "--loopback"]), false, Locale::En).unwrap_err(),
            i18n_cli::err_ports_exposure_conflict(Locale::En)
        );
        assert_eq!(
            parse_ports_options(&s(&["--json", "--markdown"]), false, Locale::ZhHans).unwrap_err(),
            i18n_cli::err_doctor_conflicting_formats(Locale::ZhHans)
        );
        assert_eq!(
            parse_ports_options(&s(&["--markdown"]), true, Locale::En).unwrap_err(),
            i18n_cli::err_doctor_conflicting_formats(Locale::En)
        );
        assert_eq!(
            parse_ports_options(&s(&["--release-dev"]), false, Locale::En).unwrap_err(),
            i18n_cli::err_ports_release_dev_needs_yes(Locale::En)
        );
        assert_eq!(
            parse_ports_options(&s(&["--release-dev", "--yes", "3000"]), false, Locale::En)
                .unwrap_err(),
            i18n_cli::err_ports_release_dev_conflict(Locale::En)
        );
        assert_eq!(
            parse_ports_options(
                &s(&["--release-dev", "--yes", "--kill"]),
                false,
                Locale::ZhHans
            )
            .unwrap_err(),
            i18n_cli::err_ports_release_dev_conflict(Locale::ZhHans)
        );
        assert_eq!(
            parse_ports_options(&s(&["--kill"]), false, Locale::En).unwrap_err(),
            i18n_cli::err_ports_kill_needs_port(Locale::En)
        );
        assert_eq!(
            run_cli_ports_ext(&s(&["--release-dev"]), false),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn format_ports_text_and_markdown_render_exposure_tags_and_summaries() {
        let ports = vec![
            mk_port(3000, "127.0.0.1", 101, false),
            mk_port(5173, "0.0.0.0", 202, false),
            mk_port(8080, "192.168.1.10", 303, true),
        ];
        let zh = format_ports_text(&ports, None, PortExposureFilter::All, Locale::ZhHans);
        assert!(zh.contains("Loopback") && zh.contains("LAN 0.0.0.0") && zh.contains("LAN Bind"));
        assert!(
            zh.contains("总数 3") && zh.contains("局域网暴露 2") && zh.contains("可安全释放进程 2")
        );

        let en = format_ports_text(&ports, None, PortExposureFilter::All, Locale::En);
        assert!(
            en.contains("3 total")
                && en.contains("2 LAN-exposed")
                && en.contains("2 releasable processes")
        );
        assert!(
            format_ports_text(&[], None, PortExposureFilter::LanExposedOnly, Locale::En)
                .contains("exposure filter")
        );
        assert!(format_ports_markdown(&ports, Locale::En).contains("| :5173 |"));
    }

    #[test]
    fn format_sleep_blockers_text_and_batch_json_work_in_both_locales() {
        let snap = SleepBlockersSnapshot {
            system_sleep_blocked: true,
            display_sleep_blocked: false,
            prevent_system_sleep_count: 1,
            prevent_user_idle_system_sleep_count: 1,
            prevent_user_idle_display_sleep_count: 0,
            items: vec![SleepBlockerItem {
                pid: 8888,
                process_name: "caffeinate".to_string(),
                assertion_type: "PreventUserIdleSystemSleep".to_string(),
                category: SleepBlockerCategory::SystemSleep,
                reason: "stay awake".to_string(),
                duration_secs: 60,
                duration_label: "00:01:00".to_string(),
                details: Some("for PID 777".to_string()),
                created_for_pid: Some(777),
                protected: false,
            }],
        };
        let zh = format_sleep_blockers_text(&snap, 2, true, Locale::ZhHans);
        assert!(
            zh.contains("8888")
                && zh.contains("caffeinate")
                && zh.contains("代持 PID 777")
                && zh.contains("可治理")
                && zh.contains("显示 1/2 条")
        );
        let en = format_sleep_blockers_text(&SleepBlockersSnapshot::default(), 2, true, Locale::En);
        assert!(en.contains("system-protected"));
        assert!(format_sleep_blockers_markdown(&snap, Locale::En).contains("| 8888 |"));

        let json = format_batch_release_json(&[BatchReleaseOutcomeItem {
            pid: 101,
            process_name: "node".to_string(),
            ports: vec![3000, 3001],
            released: true,
            message: "ok".to_string(),
        }])
        .expect("batch json");
        assert!(json.contains("\"pid\": 101") && json.contains("[3000, 3001]"));
    }
}
