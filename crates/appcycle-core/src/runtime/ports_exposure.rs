//! 本地监听端口安全暴露面审计、筛选、批量释放目标提取与终端排障命令生成。

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::proc_ffi::PortProtocol;
use crate::runtime::ListeningPortItem;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortExposure {
    /// 仅本机回环可达（`127.0.0.1`、`127.*`、`::1`、`localhost`）
    Loopback,
    /// 全网卡/通配监听，局域网设备可直接访问（`0.0.0.0`、`*`、`::`、`[::]`）
    LanExposed,
    /// 绑定到具体非回环网卡地址（如 `192.168.x.x`、`10.x.x.x`、`fe80::...`）
    InterfaceBound,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortExposureFilter {
    #[default]
    All,
    /// 含 `LanExposed` 与 `InterfaceBound`（任何非回环监听）
    LanExposedOnly,
    LoopbackOnly,
}

impl PortExposureFilter {
    pub fn matches(self, exposure: PortExposure) -> bool {
        match self {
            Self::All => true,
            Self::LanExposedOnly => {
                matches!(
                    exposure,
                    PortExposure::LanExposed | PortExposure::InterfaceBound
                )
            }
            Self::LoopbackOnly => exposure == PortExposure::Loopback,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortExposureSummary {
    pub total: usize,
    pub loopback_count: usize,
    pub lan_exposed_count: usize,
    pub interface_bound_count: usize,
    pub releasable_process_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchPortTarget {
    pub pid: u32,
    pub start_tvsec: u64,
    pub exe_path: String,
    pub process_name: String,
    pub ports: Vec<u16>,
}

/// 根据监听绑定地址判断暴露面等级（大小写、空白、IPv6 方括号及 `%zone` 容错）。
pub fn classify_port_exposure(bind_addr: &str) -> PortExposure {
    let trimmed = bind_addr.trim();
    let unwrapped = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed)
        .trim();
    let lower = unwrapped.to_ascii_lowercase();
    let host = lower.split_once('%').map_or(lower.as_str(), |(h, _)| h);

    if matches!(host, "0.0.0.0" | "*" | "::" | "0:0:0:0:0:0:0:0") {
        return PortExposure::LanExposed;
    }
    if matches!(host, "localhost" | "localhost." | "127.*" | "::1") {
        return PortExposure::Loopback;
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                if v4.is_unspecified() {
                    PortExposure::LanExposed
                } else if v4.is_loopback() {
                    PortExposure::Loopback
                } else {
                    PortExposure::InterfaceBound
                }
            }
            IpAddr::V6(v6) => {
                if let Some(v4) = v6.to_ipv4_mapped() {
                    if v4.is_unspecified() {
                        PortExposure::LanExposed
                    } else if v4.is_loopback() {
                        PortExposure::Loopback
                    } else {
                        PortExposure::InterfaceBound
                    }
                } else if v6.is_unspecified() {
                    PortExposure::LanExposed
                } else if v6.is_loopback() {
                    PortExposure::Loopback
                } else {
                    PortExposure::InterfaceBound
                }
            }
        };
    }

    PortExposure::InterfaceBound
}

/// 统计监听端口的暴露面分布与可安全批量释放的非保护进程数（按 `(pid, start_tvsec)` 去重）。
pub fn summarize_port_exposures(ports: &[ListeningPortItem]) -> PortExposureSummary {
    let mut summary = PortExposureSummary {
        total: ports.len(),
        ..PortExposureSummary::default()
    };
    let mut releasable_procs: HashSet<(u32, u64)> = HashSet::new();

    for pt in ports {
        match classify_port_exposure(&pt.bind_addr) {
            PortExposure::Loopback => summary.loopback_count += 1,
            PortExposure::LanExposed => summary.lan_exposed_count += 1,
            PortExposure::InterfaceBound => summary.interface_bound_count += 1,
        }
        if !pt.is_protected && pt.pid > 0 {
            releasable_procs.insert((pt.pid, pt.start_tvsec));
        }
    }
    summary.releasable_process_count = releasable_procs.len();
    summary
}

/// 按暴露面筛选模式过滤监听端口列表。
pub fn filter_ports_by_exposure<'a>(
    ports: &[&'a ListeningPortItem],
    filter: PortExposureFilter,
) -> Vec<&'a ListeningPortItem> {
    ports
        .iter()
        .copied()
        .filter(|pt| filter.matches(classify_port_exposure(&pt.bind_addr)))
        .collect()
}

/// 提取可安全批量释放的目标进程清单：
/// 严格排除受保护进程与 `pid == 0`，并按 `(pid, start_tvsec)` 去重合并同一进程占用的端口（升序去重）。
pub fn select_batch_release_targets(ports: &[&ListeningPortItem]) -> Vec<BatchPortTarget> {
    let mut targets: Vec<BatchPortTarget> = Vec::new();
    let mut index_by_proc: HashMap<(u32, u64), usize> = HashMap::new();

    for &pt in ports {
        if pt.is_protected || pt.pid == 0 {
            continue;
        }
        let key = (pt.pid, pt.start_tvsec);
        if let Some(&idx) = index_by_proc.get(&key) {
            targets[idx].ports.push(pt.port);
        } else {
            let idx = targets.len();
            index_by_proc.insert(key, idx);
            targets.push(BatchPortTarget {
                pid: pt.pid,
                start_tvsec: pt.start_tvsec,
                exe_path: pt.exe_path.clone(),
                process_name: pt.process_name.clone(),
                ports: vec![pt.port],
            });
        }
    }

    for t in &mut targets {
        t.ports.sort_unstable();
        t.ports.dedup();
    }
    targets
}

/// 生成可在终端直接执行的精确 `lsof` 排障命令。
pub fn format_port_lsof_command(port: u16, protocol: PortProtocol) -> String {
    match protocol {
        PortProtocol::Tcp => format!("lsof -nP -iTCP:{port} -sTCP:LISTEN"),
        PortProtocol::Udp => format!("lsof -nP -iUDP:{port}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_port(
        port: u16,
        protocol: PortProtocol,
        bind_addr: &str,
        pid: u32,
        start_tvsec: u64,
        is_protected: bool,
    ) -> ListeningPortItem {
        ListeningPortItem {
            port,
            protocol,
            bind_addr: bind_addr.to_string(),
            pid,
            start_tvsec,
            process_name: format!("proc-{pid}"),
            exe_path: format!("/usr/local/bin/proc-{pid}"),
            icon_png_path: None,
            icon_text: "P".to_string(),
            icon_color: 0x3b82f6,
            project_cwd: None,
            host_family_name: None,
            host_app_id: None,
            footprint_bytes: 1024,
            is_protected,
        }
    }

    #[test]
    fn classify_port_exposure_covers_loopback_wildcard_and_interfaces() {
        assert_eq!(classify_port_exposure("127.0.0.1"), PortExposure::Loopback);
        assert_eq!(
            classify_port_exposure(" 127.0.1.1 "),
            PortExposure::Loopback
        );
        assert_eq!(classify_port_exposure("::1"), PortExposure::Loopback);
        assert_eq!(classify_port_exposure("[::1]"), PortExposure::Loopback);
        assert_eq!(classify_port_exposure("LOCALHOST"), PortExposure::Loopback);
        assert_eq!(classify_port_exposure("127.*"), PortExposure::Loopback);
        assert_eq!(
            classify_port_exposure("::ffff:127.0.0.1"),
            PortExposure::Loopback
        );

        assert_eq!(classify_port_exposure("0.0.0.0"), PortExposure::LanExposed);
        assert_eq!(classify_port_exposure("*"), PortExposure::LanExposed);
        assert_eq!(classify_port_exposure("::"), PortExposure::LanExposed);
        assert_eq!(classify_port_exposure("[::]"), PortExposure::LanExposed);

        assert_eq!(
            classify_port_exposure("192.168.1.42"),
            PortExposure::InterfaceBound
        );
        assert_eq!(
            classify_port_exposure("10.0.0.8"),
            PortExposure::InterfaceBound
        );
        assert_eq!(
            classify_port_exposure("[fe80::1%en0]"),
            PortExposure::InterfaceBound
        );
        assert_eq!(
            classify_port_exposure("fe80::abcd:1234"),
            PortExposure::InterfaceBound
        );
    }

    #[test]
    fn summarize_and_filter_ports_by_exposure_work_consistently() {
        let items = vec![
            mk_port(3000, PortProtocol::Tcp, "127.0.0.1", 101, 10, false),
            mk_port(3001, PortProtocol::Tcp, "::1", 101, 10, false),
            mk_port(5173, PortProtocol::Tcp, "0.0.0.0", 202, 20, false),
            mk_port(8080, PortProtocol::Tcp, "192.168.1.25", 303, 30, false),
            mk_port(5353, PortProtocol::Udp, "*", 404, 40, true),
        ];
        let summary = summarize_port_exposures(&items);
        assert_eq!(
            summary,
            PortExposureSummary {
                total: 5,
                loopback_count: 2,
                lan_exposed_count: 2,
                interface_bound_count: 1,
                releasable_process_count: 3,
            }
        );

        let refs: Vec<&ListeningPortItem> = items.iter().collect();
        let all = filter_ports_by_exposure(&refs, PortExposureFilter::All);
        assert_eq!(all.len(), 5);

        let lan: Vec<u16> = filter_ports_by_exposure(&refs, PortExposureFilter::LanExposedOnly)
            .into_iter()
            .map(|p| p.port)
            .collect();
        assert_eq!(lan, vec![5173, 8080, 5353]);

        let local: Vec<u16> = filter_ports_by_exposure(&refs, PortExposureFilter::LoopbackOnly)
            .into_iter()
            .map(|p| p.port)
            .collect();
        assert_eq!(local, vec![3000, 3001]);
    }

    #[test]
    fn select_batch_release_targets_deduplicates_pid_and_skips_protected() {
        let items = [
            mk_port(5173, PortProtocol::Tcp, "0.0.0.0", 200, 55, false),
            mk_port(3000, PortProtocol::Tcp, "127.0.0.1", 200, 55, false),
            mk_port(3000, PortProtocol::Udp, "127.0.0.1", 200, 55, false),
            // 同一 PID 但不同 start_tvsec（模拟复用/快照差异）应分开跟踪
            mk_port(4000, PortProtocol::Tcp, "0.0.0.0", 200, 99, false),
            // 受保护进程与 pid == 0 必须跳过
            mk_port(88, PortProtocol::Tcp, "0.0.0.0", 1, 1, true),
            mk_port(99, PortProtocol::Tcp, "0.0.0.0", 0, 1, false),
        ];
        let refs: Vec<&ListeningPortItem> = items.iter().collect();
        let targets = select_batch_release_targets(&refs);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].pid, 200);
        assert_eq!(targets[0].start_tvsec, 55);
        assert_eq!(targets[0].ports, vec![3000, 5173]);
        assert_eq!(targets[1].pid, 200);
        assert_eq!(targets[1].start_tvsec, 99);
        assert_eq!(targets[1].ports, vec![4000]);
    }

    #[test]
    fn format_port_lsof_command_matches_tcp_and_udp_specs() {
        assert_eq!(
            format_port_lsof_command(5173, PortProtocol::Tcp),
            "lsof -nP -iTCP:5173 -sTCP:LISTEN"
        );
        assert_eq!(
            format_port_lsof_command(5353, PortProtocol::Udp),
            "lsof -nP -iUDP:5353"
        );
    }
}
