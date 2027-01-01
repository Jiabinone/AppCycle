//! 本地监听端口安全暴露面审计、筛选、批量释放目标提取与终端排障命令生成。

use std::collections::BTreeMap;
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

impl BatchPortTarget {
    pub fn has_valid_identity(&self) -> bool {
        self.pid > 1
            && i32::try_from(self.pid).is_ok()
            && self.start_tvsec > 0
            && std::path::Path::new(&self.exe_path).is_absolute()
            && !self.process_name.trim().is_empty()
    }
}

#[derive(Debug, Default)]
pub struct BatchReleasePlan {
    pub targets: Vec<BatchPortTarget>,
    pub skipped: Vec<BatchPortTarget>,
}

impl BatchReleasePlan {
    /// 单行操作与批量按钮使用同一次筛选生成的有序清单。
    pub fn permits(&self, item: &ListeningPortItem) -> bool {
        let key = (item.pid, item.start_tvsec);
        !item.is_protected
            && self
                .targets
                .binary_search_by_key(&key, |t| (t.pid, t.start_tvsec))
                .ok()
                .and_then(|i| self.targets.get(i))
                .is_some_and(|t| {
                    t.exe_path == item.exe_path
                        && t.process_name == item.process_name
                        && t.ports.binary_search(&item.port).is_ok()
                })
    }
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

    for pt in ports {
        match classify_port_exposure(&pt.bind_addr) {
            PortExposure::Loopback => summary.loopback_count += 1,
            PortExposure::LanExposed => summary.lan_exposed_count += 1,
            PortExposure::InterfaceBound => summary.interface_bound_count += 1,
        }
    }
    summary.releasable_process_count = group_release_targets(ports.iter()).targets.len();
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

/// 同一身份只要有一条受保护记录就整体排除。路径或名称冲突时不猜测哪个进程可信。
fn group_release_targets<'a>(
    ports: impl Iterator<Item = &'a ListeningPortItem>,
) -> BatchReleasePlan {
    let mut groups: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for pt in ports {
        groups.entry((pt.pid, pt.start_tvsec)).or_default().push(pt);
    }
    let mut plan = BatchReleasePlan::default();
    for ((pid, start_tvsec), group) in groups {
        let Some(&first) = group.first() else {
            continue;
        };
        if group.iter().any(|pt| pt.is_protected) {
            continue;
        }
        let mut ports: Vec<_> = group.iter().map(|pt| pt.port).collect();
        ports.sort_unstable();
        ports.dedup();
        let target = BatchPortTarget {
            pid,
            start_tvsec,
            exe_path: first.exe_path.clone(),
            process_name: first.process_name.clone(),
            ports,
        };
        if target.has_valid_identity()
            && group
                .iter()
                .all(|pt| pt.exe_path == first.exe_path && pt.process_name == first.process_name)
        {
            plan.targets.push(target);
        } else {
            plan.skipped.push(target);
        }
    }
    plan
}

/// 调用方先筛选监听范围，计划按进程身份与端口升序排列，采样顺序变化不影响确认。
pub fn plan_batch_release(ports: &[&ListeningPortItem]) -> BatchReleasePlan {
    group_release_targets(ports.iter().copied())
}

pub fn select_batch_release_targets(ports: &[&ListeningPortItem]) -> Vec<BatchPortTarget> {
    plan_batch_release(ports).targets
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
    fn batch_plan_excludes_incomplete_conflicting_and_protected_identities() {
        let mk = |pid| mk_port(3000, PortProtocol::Tcp, "::1", pid, 50, false);
        let mut empty = mk(2);
        empty.exe_path.clear();
        let mut conflict = mk(3);
        conflict.exe_path = "/opt/other".into();
        let mut protected = mk(4);
        protected.is_protected = true;
        let mut unknown = mk(5);
        unknown.start_tvsec = 0;
        let items = [
            mk(0),
            mk(1),
            empty,
            mk(3),
            conflict,
            mk(4),
            protected,
            unknown,
            mk(6),
        ];
        let refs: Vec<_> = items.iter().collect();
        let plan = plan_batch_release(&refs);
        assert_eq!(plan.targets.len(), 1);
        assert_eq!(plan.targets[0].pid, 6);
        assert_eq!(plan.skipped.len(), 5);
        for item in &items {
            assert_eq!(plan.permits(item), item.pid == 6);
        }
        let mut replacement = mk(6);
        replacement.port = 8080;
        assert!(!plan.permits(&replacement));
        replacement.port = 3000;
        replacement.start_tvsec += 1;
        assert!(!plan.permits(&replacement));
        assert_eq!(summarize_port_exposures(&items).releasable_process_count, 1);
        assert_eq!(select_batch_release_targets(&refs), plan.targets);
    }

    #[test]
    fn batch_target_comparison_ignores_order_but_tracks_identity_and_ports() {
        let a = mk_port(3000, PortProtocol::Tcp, "::", 55, 10, false);
        let b = mk_port(4000, PortProtocol::Tcp, "::", 22, 20, false);
        let plan = select_batch_release_targets(&[&a, &b]);
        assert_eq!(plan, select_batch_release_targets(&[&b, &a]));
        let mut changed = a.clone();
        changed.port += 1;
        assert_ne!(plan, select_batch_release_targets(&[&changed, &b]));
        changed = a.clone();
        changed.start_tvsec += 1;
        assert_ne!(plan, select_batch_release_targets(&[&changed, &b]));
        changed = a;
        changed.exe_path = "/opt/other".into();
        assert_ne!(plan, select_batch_release_targets(&[&changed, &b]));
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
