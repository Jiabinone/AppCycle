//! macOS `libproc` 原生监听端口扫描与进程工作目录查询（零 `/usr/sbin/lsof` 子进程开销）。

use std::collections::HashMap;

use crate::proc_ffi::{PortProtocol, RawListeningPort};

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
