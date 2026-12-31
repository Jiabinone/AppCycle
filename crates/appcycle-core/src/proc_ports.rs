//! macOS `libproc` 原生监听端口扫描与进程工作目录查询（零 `/usr/sbin/lsof` 子进程开销）。

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, home_dir, now_timestamp_label, shorten_home,
    unique_export_path, write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::proc_ffi::{PortProtocol, RawListeningPort};
use crate::runtime::ListeningPortItem;

#[cfg(target_os = "macos")]
mod macos_ports {
    use super::*;
    use crate::proc_ffi::{AlignedBuf, read_cstr, read_i32_ne, read_u32_ne};
    use std::ffi::{c_int, c_void};
    use std::net::{Ipv4Addr, Ipv6Addr};

    const PROC_PIDLISTFDS: c_int = 1;
    const PROC_PIDFDSOCKETINFO: c_int = 3;
    const PROC_PIDVNODEPATHINFO: c_int = 9;
    const PROX_FDTYPE_SOCKET: u32 = 2;

    const SOCKINFO_IN: i32 = 1;
    const SOCKINFO_TCP: i32 = 2;
    const IPPROTO_UDP: i32 = 17;
    const TCPS_LISTEN: i32 = 1;
    const INI_IPV4: u8 = 1;
    const INI_IPV6: u8 = 2;

    unsafe extern "C" {
        fn proc_pidinfo(
            pid: c_int,
            flavor: c_int,
            arg: u64,
            buffer: *mut c_void,
            buffersize: c_int,
        ) -> c_int;
        fn proc_pidfdinfo(
            pid: c_int,
            fd: c_int,
            flavor: c_int,
            buffer: *mut c_void,
            buffersize: c_int,
        ) -> c_int;
    }

    pub fn query_proc_cwd(pid: u32) -> Option<String> {
        let pid_i32 = i32::try_from(pid).ok()?;
        if pid_i32 <= 0 {
            return None;
        }
        let mut vinfo = AlignedBuf::<2352>::zeroed();
        let ret = unsafe {
            proc_pidinfo(
                pid_i32,
                PROC_PIDVNODEPATHINFO,
                0,
                vinfo.0.as_mut_ptr().cast::<c_void>(),
                vinfo.0.len() as c_int,
            )
        };
        if ret <= 0 || (ret as usize) < vinfo.0.len() {
            return None;
        }
        let cwd = read_cstr(&vinfo.0, 152, 1024);
        if cwd.is_empty() || cwd == "/" {
            None
        } else {
            Some(cwd)
        }
    }

    fn format_bind_addr(in_sock: &[u8]) -> String {
        let vflag = in_sock.get(24).copied().unwrap_or(0);
        if (vflag & INI_IPV4) != 0 {
            if let Some(b) = in_sock.get(60..64) {
                let ip = Ipv4Addr::new(b[0], b[1], b[2], b[3]);
                return if ip.is_unspecified() {
                    "0.0.0.0".into()
                } else {
                    ip.to_string()
                };
            }
        } else if (vflag & INI_IPV6) != 0
            && let Some(b) = in_sock.get(48..64)
            && let Ok(arr) = <[u8; 16]>::try_from(b)
        {
            let ip = Ipv6Addr::from(arr);
            return if ip.is_unspecified() {
                "*".into()
            } else {
                ip.to_string()
            };
        }
        "*".into()
    }

    pub fn scan_listening_ports_for_pids(pids: &[u32]) -> Vec<RawListeningPort> {
        let mut by_key: HashMap<(PortProtocol, u16, u32), String> = HashMap::new();
        let mut fd_buf = vec![0u8; 256 * 8];

        for &pid in pids {
            let Ok(pid_i32) = i32::try_from(pid) else {
                continue;
            };
            if pid_i32 <= 0 {
                continue;
            }
            let needed =
                unsafe { proc_pidinfo(pid_i32, PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
            if needed <= 0 {
                continue;
            }
            const MAX_FD_BUF_BYTES: usize = 131_072 * 8;
            let mut alloc_len = (needed as usize)
                .saturating_add(256 * 8)
                .min(MAX_FD_BUF_BYTES);
            if fd_buf.len() < alloc_len {
                fd_buf.resize(alloc_len, 0);
            }
            let mut written = unsafe {
                proc_pidinfo(
                    pid_i32,
                    PROC_PIDLISTFDS,
                    0,
                    fd_buf.as_mut_ptr().cast::<c_void>(),
                    alloc_len as c_int,
                )
            };
            // 若高并发进程在两次调用间突发打开更多 FD 填满缓冲区，翻倍重试一次防截断漏扫
            if written > 0 && (written as usize) >= alloc_len && alloc_len < MAX_FD_BUF_BYTES {
                alloc_len = (alloc_len.saturating_mul(2)).min(MAX_FD_BUF_BYTES);
                fd_buf.resize(alloc_len, 0);
                written = unsafe {
                    proc_pidinfo(
                        pid_i32,
                        PROC_PIDLISTFDS,
                        0,
                        fd_buf.as_mut_ptr().cast::<c_void>(),
                        alloc_len as c_int,
                    )
                };
            }
            if written <= 0 {
                continue;
            }
            let count = (written as usize).min(alloc_len) / 8;
            for i in 0..count {
                let base = i * 8;
                let fd = read_i32_ne(&fd_buf, base);
                let fdtype = read_u32_ne(&fd_buf, base + 4);
                if fd < 0 || fdtype != PROX_FDTYPE_SOCKET {
                    continue;
                }
                let mut sfi = AlignedBuf::<792>::zeroed();
                let sret = unsafe {
                    proc_pidfdinfo(
                        pid_i32,
                        fd,
                        PROC_PIDFDSOCKETINFO,
                        sfi.0.as_mut_ptr().cast::<c_void>(),
                        sfi.0.len() as c_int,
                    )
                };
                if sret <= 0 || (sret as usize) < sfi.0.len() {
                    continue;
                }
                let protocol_num = read_i32_ne(&sfi.0, 180);
                let soi_kind = read_i32_ne(&sfi.0, 256);
                let Some(in_sock) = sfi.0.get(264..344) else {
                    continue;
                };
                let raw_fport = read_i32_ne(in_sock, 0);
                let raw_lport = read_i32_ne(in_sock, 4);
                let port = u16::from_be(raw_lport as u16);
                if port == 0 {
                    continue;
                }

                let proto = if soi_kind == SOCKINFO_TCP {
                    let tcp_state = read_i32_ne(&sfi.0, 264 + 80);
                    if tcp_state != TCPS_LISTEN {
                        continue;
                    }
                    PortProtocol::Tcp
                } else if soi_kind == SOCKINFO_IN
                    && protocol_num == IPPROTO_UDP
                    && raw_fport == 0
                    && port < 49152
                {
                    // 仅保留非临时端口段 (< 49152) 的固定 UDP 服务端口（如 DNS :53 / HTTP3 :8443），排除客户端随机出站端口
                    PortProtocol::Udp
                } else {
                    continue;
                };

                let addr = format_bind_addr(in_sock);
                by_key
                    .entry((proto, port, pid))
                    .and_modify(|existing| {
                        if existing != &addr
                            && existing != "*"
                            && existing != "0.0.0.0"
                            && (addr == "*" || addr == "0.0.0.0")
                        {
                            *existing = addr.clone();
                        }
                    })
                    .or_insert(addr);
            }
        }

        let mut out: Vec<RawListeningPort> = by_key
            .into_iter()
            .map(|((protocol, port, pid), bind_addr)| RawListeningPort {
                port,
                protocol,
                bind_addr,
                pid,
            })
            .collect();
        out.sort_by_key(|p| (p.port, p.protocol, p.pid));
        out
    }
}

#[cfg(not(target_os = "macos"))]
mod macos_ports {
    use super::*;

    pub fn query_proc_cwd(_pid: u32) -> Option<String> {
        None
    }

    pub fn scan_listening_ports_for_pids(_pids: &[u32]) -> Vec<RawListeningPort> {
        Vec::new()
    }
}

pub use macos_ports::{query_proc_cwd, scan_listening_ports_for_pids};

/// 为可直连的本地 TCP 监听端口构造安全的浏览器 URL；UDP、端口 0 或异常绑定地址返回 `None`。
pub fn port_browser_url(port: u16, protocol: PortProtocol, bind_addr: &str) -> Option<String> {
    if protocol != PortProtocol::Tcp || port == 0 {
        return None;
    }
    let trimmed = bind_addr.trim();
    let scheme = if matches!(port, 443 | 8443) {
        "https"
    } else {
        "http"
    };
    if matches!(trimmed, "0.0.0.0" | "*" | "::" | "127.0.0.1" | "::1") {
        return Some(format!("{scheme}://localhost:{port}"));
    }
    if !trimmed.is_empty()
        && trimmed.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && trimmed.parse::<Ipv4Addr>().is_ok()
    {
        return Some(format!("{scheme}://{trimmed}:{port}"));
    }
    None
}

/// 生成中英双语 Markdown 本地监听端口清单表格。
pub fn format_ports_markdown(ports: &[ListeningPortItem], loc: Locale) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 本地监听端口清单\n\n",
        "# AppCycle Listening Ports Report\n\n",
    ));
    out.push_str(&match loc {
        Locale::ZhHans => format!("- 导出时间：{}\n", now_timestamp_label()),
        Locale::En => format!("- Exported at: {}\n", now_timestamp_label()),
    });
    out.push_str(&match loc {
        Locale::ZhHans => format!("- 活跃端口：{} 个\n\n", ports.len()),
        Locale::En => format!("- Active ports: {}\n\n", ports.len()),
    });

    if ports.is_empty() {
        out.push_str(pick_for(
            loc,
            "当前筛选条件下暂无活跃监听端口。\n",
            "No active listening ports match the current filter.\n",
        ));
        return out;
    }

    out.push_str(pick_for(
        loc,
        "| 端口 | 协议 | 绑定地址 | 进程 | PID | 内存 | 项目目录或路径 |\n| --- | --- | --- | --- | --- | --- | --- |\n",
        "| Port | Protocol | Bind Address | Process | PID | Memory | Project / Path |\n| --- | --- | --- | --- | --- | --- | --- |\n",
    ));

    for pt in ports {
        let location = pt
            .project_cwd
            .clone()
            .unwrap_or_else(|| shorten_home(Path::new(&pt.exe_path)));
        out.push_str(&format!(
            "| :{} | {} | {} | {} | {} | {} | {} |\n",
            pt.port,
            pt.protocol.label(),
            escape_markdown_cell(&pt.bind_addr),
            escape_markdown_cell(&pt.process_name),
            pt.pid,
            crate::format_size(pt.footprint_bytes),
            escape_markdown_cell(&location),
        ));
    }
    out
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortsExportReport {
    pub exported_at: String,
    pub port_count: usize,
    pub ports: Vec<ListeningPortItem>,
}

fn export_ports_json_to_dir_at(
    ports: &[ListeningPortItem],
    dir: &Path,
    loc: Locale,
    stamp: &str,
) -> Result<PathBuf, String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            format!(
                "{}: {}",
                pick_for(loc, "创建导出目录失败", "Failed to create export directory"),
                e
            )
        })?;
        let meta = std::fs::symlink_metadata(dir).map_err(|e| {
            format!(
                "{}: {}",
                pick_for(
                    loc,
                    "校验导出目录失败",
                    "Failed to inspect export directory"
                ),
                e
            )
        })?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    }

    let payload = PortsExportReport {
        exported_at: now_timestamp_label(),
        port_count: ports.len(),
        ports: ports.to_vec(),
    };
    let json = serde_json::to_string_pretty(&payload).map_err(|e| {
        format!(
            "{}: {}",
            pick_for(loc, "序列化 JSON 失败", "Failed to serialize JSON"),
            e
        )
    })?;
    let path = unique_export_path(dir, &format!("AppCycle-Ports-{stamp}"), "json");
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将当前监听端口清单以格式化 JSON 原子写入指定目录（`0o600` 权限，拒绝符号链接）。
pub fn export_ports_json_to_dir(
    ports: &[ListeningPortItem],
    dir: &Path,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp_now();
    export_ports_json_to_dir_at(ports, dir, current_locale(), &stamp)
}

/// 将当前监听端口清单以格式化 JSON 原子写入 `~/Downloads/AppCycle-Ports-<YYYYMMDD-HHMMSS>.json`。
pub fn export_ports_json(ports: &[ListeningPortItem]) -> Result<PathBuf, String> {
    let loc = current_locale();
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| crate::i18n_core::err_no_home_dir(loc))?;
    export_ports_json_to_dir(ports, &downloads)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_port(
        port: u16,
        protocol: PortProtocol,
        bind_addr: &str,
        process_name: &str,
        project_cwd: Option<&str>,
    ) -> ListeningPortItem {
        ListeningPortItem {
            port,
            protocol,
            bind_addr: bind_addr.to_string(),
            pid: 4242,
            start_tvsec: 100,
            process_name: process_name.to_string(),
            exe_path: "/opt/homebrew/bin/node".to_string(),
            icon_png_path: None,
            icon_text: "NO".to_string(),
            icon_color: 0x16a34a,
            project_cwd: project_cwd.map(str::to_string),
            host_family_name: None,
            host_app_id: None,
            footprint_bytes: 64 * 1024 * 1024,
            is_protected: false,
        }
    }

    #[test]
    fn port_browser_url_maps_tcp_wildcards_https_ipv4_and_rejects_unsafe() {
        assert_eq!(
            port_browser_url(3000, PortProtocol::Tcp, "0.0.0.0").as_deref(),
            Some("http://localhost:3000")
        );
        assert_eq!(
            port_browser_url(5173, PortProtocol::Tcp, "*").as_deref(),
            Some("http://localhost:5173")
        );
        assert_eq!(
            port_browser_url(8080, PortProtocol::Tcp, "::").as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(
            port_browser_url(3000, PortProtocol::Tcp, "127.0.0.1").as_deref(),
            Some("http://localhost:3000")
        );
        assert_eq!(
            port_browser_url(3000, PortProtocol::Tcp, "::1").as_deref(),
            Some("http://localhost:3000")
        );
        assert_eq!(
            port_browser_url(443, PortProtocol::Tcp, "0.0.0.0").as_deref(),
            Some("https://localhost:443")
        );
        assert_eq!(
            port_browser_url(8443, PortProtocol::Tcp, "127.0.0.1").as_deref(),
            Some("https://localhost:8443")
        );
        assert_eq!(
            port_browser_url(5173, PortProtocol::Tcp, "192.168.1.25").as_deref(),
            Some("http://192.168.1.25:5173")
        );

        assert_eq!(port_browser_url(3000, PortProtocol::Udp, "0.0.0.0"), None);
        assert_eq!(port_browser_url(0, PortProtocol::Tcp, "127.0.0.1"), None);
        assert_eq!(port_browser_url(3000, PortProtocol::Tcp, ""), None);
        assert_eq!(port_browser_url(3000, PortProtocol::Tcp, "fe80::1"), None);
        assert_eq!(
            port_browser_url(3000, PortProtocol::Tcp, "127.0.0.1;rm -rf /"),
            None
        );
        assert_eq!(
            port_browser_url(3000, PortProtocol::Tcp, "evil.com/path"),
            None
        );
        assert_eq!(port_browser_url(3000, PortProtocol::Tcp, "999.1.1.1"), None);
    }

    #[test]
    fn format_ports_markdown_renders_bilingual_tables_and_empty_states() {
        let empty_zh = format_ports_markdown(&[], Locale::ZhHans);
        assert!(empty_zh.contains("AppCycle 本地监听端口清单"));
        assert!(empty_zh.contains("暂无活跃监听端口"));

        let empty_en = format_ports_markdown(&[], Locale::En);
        assert!(empty_en.contains("AppCycle Listening Ports Report"));
        assert!(empty_en.contains("No active listening ports"));

        let ports = vec![
            sample_port(
                3000,
                PortProtocol::Tcp,
                "0.0.0.0",
                "next|dev",
                Some("~/Code/web"),
            ),
            sample_port(5353, PortProtocol::Udp, "*", "mDNSResponder", None),
        ];
        let md_zh = format_ports_markdown(&ports, Locale::ZhHans);
        assert!(md_zh.contains("| 端口 | 协议 | 绑定地址 | 进程 | PID | 内存 | 项目目录或路径 |"));
        assert!(md_zh.contains("| :3000 | TCP | 0.0.0.0 | next\\|dev | 4242 |"));
        assert!(md_zh.contains("~/Code/web"));
        assert!(md_zh.contains("| :5353 | UDP | * | mDNSResponder | 4242 |"));

        let md_en = format_ports_markdown(&ports, Locale::En);
        assert!(md_en.contains(
            "| Port | Protocol | Bind Address | Process | PID | Memory | Project / Path |"
        ));
        assert!(md_en.contains("Active ports: 2"));
    }

    #[test]
    fn export_ports_json_to_dir_writes_0600_roundtrips_and_rejects_symlinks() {
        let base =
            std::env::temp_dir().join(format!("appcycle-ports-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let export_dir = base.join("out");

        let ports = vec![sample_port(
            5173,
            PortProtocol::Tcp,
            "127.0.0.1",
            "vite",
            Some("~/Code/site"),
        )];
        let path = export_ports_json_to_dir_at(&ports, &export_dir, Locale::En, "20261231-205000")
            .expect("export json must succeed");
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-Ports-20261231-205000.json")
        );

        let raw = std::fs::read_to_string(&path).expect("read exported json");
        let parsed: PortsExportReport = serde_json::from_str(&raw).expect("parse exported json");
        assert_eq!(parsed.port_count, 1);
        assert_eq!(parsed.ports[0].port, 5173);
        assert_eq!(parsed.ports[0].process_name, "vite");

        // Same-second repeated export creates -2.json without overwriting first file
        let ports_second = vec![sample_port(
            8080,
            PortProtocol::Tcp,
            "127.0.0.1",
            "cargo",
            Some("~/Code/api"),
        )];
        let second_path =
            export_ports_json_to_dir_at(&ports_second, &export_dir, Locale::En, "20261231-205000")
                .expect("second same-second export must succeed");
        assert_eq!(
            second_path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-Ports-20261231-205000-2.json")
        );
        let parsed_first_after: PortsExportReport =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read first"))
                .expect("parse first");
        let parsed_second: PortsExportReport =
            serde_json::from_str(&std::fs::read_to_string(&second_path).expect("read second"))
                .expect("parse second");
        assert_eq!(parsed_first_after.ports[0].port, 5173);
        assert_eq!(parsed_second.ports[0].port, 8080);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("stat exported json")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);

            let sym_dir = base.join("sym_out");
            std::os::unix::fs::symlink(&export_dir, &sym_dir).expect("create symlink dir");
            assert!(
                export_ports_json_to_dir_at(&ports, &sym_dir, Locale::En, "20261231-205001")
                    .is_err()
            );
        }

        let _ = std::fs::remove_dir_all(&base);
    }
}
