//! macOS Unix Domain Socket 内核级对端身份（`LOCAL_PEERCRED` / `LOCAL_PEERPID`）与进程树溯源校验。

use std::collections::HashMap;
use std::os::unix::net::UnixStream;

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_int, c_uint, c_void};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;

    const SOL_LOCAL: c_int = 0;
    const LOCAL_PEERCRED: c_int = 0x001;
    const LOCAL_PEERPID: c_int = 0x002;
    const XUCRED_VERSION: u32 = 0;

    unsafe extern "C" {
        fn getsockopt(
            socket: c_int,
            level: c_int,
            option_name: c_int,
            option_value: *mut c_void,
            option_len: *mut c_uint,
        ) -> c_int;
    }

    pub(super) fn peer_uid(stream: &UnixStream) -> Option<u32> {
        // macOS `struct xucred` 为 76 字节：offset 0 为 `cr_version: u32`，offset 4 为 `cr_uid: u32`
        let mut raw = [0u8; 76];
        let mut len = raw.len() as c_uint;
        let rc = unsafe {
            getsockopt(
                stream.as_raw_fd(),
                SOL_LOCAL,
                LOCAL_PEERCRED,
                raw.as_mut_ptr().cast::<c_void>(),
                &mut len,
            )
        };
        if rc != 0 || (len as usize) < 8 {
            return None;
        }
        let ver = u32::from_ne_bytes([raw[0], raw[1], raw[2], raw[3]]);
        if ver != XUCRED_VERSION {
            return None;
        }
        Some(u32::from_ne_bytes([raw[4], raw[5], raw[6], raw[7]]))
    }

    pub(super) fn peer_pid(stream: &UnixStream) -> Option<u32> {
        let mut pid: c_int = 0;
        let mut len = std::mem::size_of::<c_int>() as c_uint;
        let rc = unsafe {
            getsockopt(
                stream.as_raw_fd(),
                SOL_LOCAL,
                LOCAL_PEERPID,
                (&mut pid as *mut c_int).cast::<c_void>(),
                &mut len,
            )
        };
        if rc != 0 || (len as usize) != std::mem::size_of::<c_int>() || pid <= 1 {
            return None;
        }
        Some(pid as u32)
    }
}

/// 获取 Unix Domain Socket 连接对端由内核担保的有效 UID（`LOCAL_PEERCRED`）。
pub(crate) fn unix_peer_uid(stream: &UnixStream) -> Option<u32> {
    #[cfg(target_os = "macos")]
    {
        imp::peer_uid(stream)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = stream;
        None
    }
}

/// 获取 Unix Domain Socket 连接对端由内核担保的进程 PID（`LOCAL_PEERPID`）。
pub(crate) fn unix_peer_pid(stream: &UnixStream) -> Option<u32> {
    #[cfg(target_os = "macos")]
    {
        imp::peer_pid(stream)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = stream;
        None
    }
}

/// 验证 `peer_pid` 是否为 `ancestor_pid` 本身或其派生的子孙进程（沿 `ppid` 最多回溯 24 层，防环路）。
pub(crate) fn is_pid_in_ancestor_tree(peer_pid: u32, ancestor_pid: u32) -> bool {
    if peer_pid == 0 || ancestor_pid == 0 {
        return false;
    }
    if peer_pid == ancestor_pid {
        return true;
    }
    let procs = crate::proc_ffi::sample_all_processes();
    let ppid_map: HashMap<u32, u32> = procs.into_iter().map(|p| (p.pid, p.ppid)).collect();
    let mut cur = peer_pid;
    for _ in 0..24 {
        let Some(&parent) = ppid_map.get(&cur) else {
            return false;
        };
        if parent == ancestor_pid {
            return true;
        }
        if parent <= 1 || parent == cur {
            return false;
        }
        cur = parent;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn verifies_local_unix_socket_peer_uid_pid_and_ancestry() {
        // 短前缀避免 macOS 默认长 TMPDIR 叠加后超出 Unix socket SUN_LEN (104 字节) 限制
        let dir = crate::update_verify::create_secure_temp_dir("ac-peer").unwrap();
        let sock = dir.join("p.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        let client = UnixStream::connect(&sock).unwrap();
        let (server, _) = listener.accept().unwrap();

        let my_uid = crate::proc_ffi::current_uid();
        let my_pid = std::process::id();
        assert_eq!(unix_peer_uid(&server), Some(my_uid));
        assert_eq!(unix_peer_pid(&server), Some(my_pid));
        assert!(is_pid_in_ancestor_tree(my_pid, my_pid));
        assert!(!is_pid_in_ancestor_tree(1, my_pid));

        drop(client);
        drop(server);
        drop(listener);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
