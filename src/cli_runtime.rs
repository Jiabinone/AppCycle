//! 无头 CLI 运行态治理子命令：`appcycle ps`（应用家族物理内存/CPU/孤儿暗桩）与 `appcycle ports`（零 `lsof` 端口查杀）。

use std::process::ExitCode;
use std::time::Duration;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::proc_ffi::query_pid_live_identity;
use appcycle_core::runtime::{PortKillOutcome, sample_runtime_once, terminate_single_process};
use appcycle_core::{AppSettings, format_size, scan_fast, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, parse_u32_flag, print_json, validate_flags};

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

pub(crate) fn run_cli_ps(rest: &[String], as_json: bool) -> ExitCode {
    if let Err(e) = validate_flags(rest, &["--orphans", "--cpu", "--json"], &["--limit"]) {
        eprintln!("{}", e);
        return ExitCode::FAILURE;
    }
    let limit = match parse_u32_flag(rest, "--limit", 25) {
        Ok(0) => {
            eprintln!("选项 --limit 必须大于 0");
            return ExitCode::FAILURE;
        }
        Ok(n) => n as usize,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    let only_orphans = has_flag(rest, "--orphans");
    let sort_cpu = has_flag(rest, "--cpu");

    let settings = AppSettings::load();
    let fast = scan_fast(&settings);
    let mut snap = sample_runtime_once(&fast.apps, &fast.startup_items, false, true);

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

    if as_json {
        snap.orphans.truncate(limit);
        if only_orphans {
            return print_json(serialize_pretty_json(&snap.orphans));
        }
        snap.families.truncate(limit);
        return print_json(serialize_pretty_json(&snap));
    }

    let mem = snap.memory;
    cli_println!(
        "统一内存压力：{} · 已用 {} / {}（App {} · 联动 {} · 压缩 {}）· Swap {} / {}",
        mem.pressure.label(),
        format_size(mem.used_bytes),
        format_size(mem.total_bytes),
        format_size(mem.app_bytes),
        format_size(mem.wired_bytes),
        format_size(mem.compressed_bytes),
        format_size(mem.swap_used_bytes),
        format_size(mem.swap_total_bytes),
    );

    if only_orphans {
        if snap.orphans.is_empty() {
            cli_println!("当前未检测到孤儿残余进程或第三方后台常驻暗桩。");
            return ExitCode::SUCCESS;
        }
        cli_println!("检测到 {} 项孤儿与后台暗桩进程：", snap.orphans.len());
        for o in snap.orphans.iter().take(limit) {
            let startup_tag = o
                .matched_startup_label
                .as_deref()
                .map(|l| format!(" [自启动: {}]", sanitize_terminal_text(l)))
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
        "活跃应用家族 Top {}（共 {} 款家族 / {} 个进程）：",
        limit.min(snap.families.len()),
        snap.families.len(),
        snap.total_processes
    );
    for f in snap.families.iter().take(limit) {
        let mut tags = Vec::new();
        if f.process_count > 1 {
            tags.push(format!("{}进程", f.process_count));
        }
        if f.has_rosetta {
            tags.push("Intel转译".into());
        }
        if f.is_frozen() {
            tags.push("已冻结".into());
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
    if positional.len() > 1 {
        eprintln!("ports 子命令最多接受一个端口号参数（例如：appcycle ports 3000）");
        return ExitCode::FAILURE;
    }
    let target_port: Option<u16> = match positional.first() {
        Some(raw) => {
            let trimmed = raw.trim_start_matches(':');
            match trimmed.parse::<u16>() {
                Ok(p) if p > 0 => Some(p),
                _ => {
                    eprintln!(
                        "无效端口号 \"{}\"（有效范围 1..=65535）",
                        sanitize_terminal_text(raw)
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
        eprintln!(
            "安全拦截：使用 --kill 或 --force 释放端口时必须显式指定端口号（例如：appcycle ports 3000 --kill）"
        );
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
            cli_println!("端口 :{} 当前无监听进程。", port);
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
                            message: if force {
                                "已发送 SIGKILL 并确认进程退出".into()
                            } else {
                                "已发送 SIGTERM 并确认进程退出".into()
                            },
                        });
                    } else {
                        any_err = true;
                        outcomes.push(PortKillOutcome {
                            port: pt.port,
                            pid: pt.pid,
                            process_name: pt.process_name,
                            released: false,
                            message: "信号已送达但进程尚未退出（可追加 --force 强制释放）".into(),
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
                    "已释放端口 :{} · {} (PID {}) — {}",
                    o.port,
                    sanitize_terminal_text(&o.process_name),
                    o.pid,
                    sanitize_terminal_text(&o.message)
                );
            } else {
                eprintln!(
                    "释放端口 :{} 未完成 · {} (PID {})：{}",
                    o.port,
                    sanitize_terminal_text(&o.process_name),
                    o.pid,
                    sanitize_terminal_text(&o.message)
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
            cli_println!("端口 :{} 当前空闲。", p);
        } else {
            cli_println!("当前未检测到用户态本地监听端口。");
        }
        return ExitCode::SUCCESS;
    }
    cli_println!("检测到 {} 个本地监听端口：", matched.len());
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
}
