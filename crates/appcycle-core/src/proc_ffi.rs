//! macOS `libSystem.B.dylib` 原生内核接口封装（物理内存压力、`rusage_info_v4`、XPC `responsibility` 溯源与安全信号控制）。

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryPressure {
    #[default]
    Normal,
    Warning,
    Critical,
}

impl MemoryPressure {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => crate::i18n::pick("正常", "Normal"),
            Self::Warning => crate::i18n::pick("偏高", "Elevated"),
            Self::Critical => crate::i18n::pick("临界", "Critical"),
        }
    }

    pub fn from_kernel_level(level: i32) -> Self {
        if level >= 4 {
            Self::Critical
        } else if level >= 2 {
            Self::Warning
        } else {
            Self::Normal
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct SystemMemorySnapshot {
    pub pressure: MemoryPressure,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub app_bytes: u64,
    pub wired_bytes: u64,
    pub compressed_bytes: u64,
    pub cached_files_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
}

impl SystemMemorySnapshot {
    pub fn used_ratio(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.used_bytes as f64 / self.total_bytes as f64).clamp(0.02, 1.0) as f32
    }

    pub fn swap_ratio(&self) -> f32 {
        if self.swap_total_bytes == 0 {
            return 0.0;
        }
        (self.swap_used_bytes as f64 / self.swap_total_bytes as f64).clamp(0.0, 1.0) as f32
    }
}

#[derive(Clone, Debug)]
pub struct RawProcSample {
    pub pid: u32,
    pub ppid: u32,
    /// macOS `launchd` 代拉起的 XPC 沙盒子进程（如 `WebKit.WebContent`）对应的真实幕后宿主 PID（无则为 `0`）。
    pub responsible_pid: u32,
    pub uid: u32,
    pub status: u32,
    pub start_tvsec: u64,
    pub name: String,
    pub exe_path: String,
    pub phys_footprint_bytes: u64,
    pub resident_bytes: u64,
    pub cpu_time_ns: u64,
    pub disk_read_bytes: u64,
    pub disk_written_bytes: u64,
    pub is_rosetta: bool,
}

impl RawProcSample {
    pub fn is_frozen(&self) -> bool {
        self.status == 4
    }

    pub fn is_zombie(&self) -> bool {
        self.status == 5
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PortProtocol {
    Tcp,
    Udp,
}

impl PortProtocol {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tcp => "TCP",
            Self::Udp => "UDP",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawListeningPort {
    pub port: u16,
    pub protocol: PortProtocol,
    pub bind_addr: String,
    pub pid: u32,
}

pub const SIG_TERM: i32 = 15;
pub const SIG_KILL: i32 = 9;
pub const SIG_STOP: i32 = 17;
pub const SIG_CONT: i32 = 19;

pub use crate::proc_protect::{
    PROTECTED_CORE_NAMES, is_critical_protected_process, is_input_method_process,
    is_protected_bundle_or_app_name, normalize_cryptex_app_path,
};

#[repr(C, align(8))]
pub(crate) struct AlignedBuf<const N: usize>(pub(crate) [u8; N]);

impl<const N: usize> AlignedBuf<N> {
    pub(crate) fn zeroed() -> Self {
        Self([0u8; N])
    }
}

pub(crate) fn read_u32_ne(buf: &[u8], off: usize) -> u32 {
    buf.get(off..off + 4)
        .and_then(|s| <[u8; 4]>::try_from(s).ok())
        .map(u32::from_ne_bytes)
        .unwrap_or(0)
}

pub(crate) fn read_i32_ne(buf: &[u8], off: usize) -> i32 {
    buf.get(off..off + 4)
        .and_then(|s| <[u8; 4]>::try_from(s).ok())
        .map(i32::from_ne_bytes)
        .unwrap_or(0)
}

pub(crate) fn read_u64_ne(buf: &[u8], off: usize) -> u64 {
    buf.get(off..off + 8)
        .and_then(|s| <[u8; 8]>::try_from(s).ok())
        .map(u64::from_ne_bytes)
        .unwrap_or(0)
}

pub(crate) fn read_cstr(buf: &[u8], off: usize, max_len: usize) -> String {
    let Some(slice) = buf.get(off..off + max_len) else {
        return String::new();
    };
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use super::*;
    use std::ffi::{c_char, c_int, c_uint, c_void};
    use std::sync::OnceLock;

    const PROC_PIDTBSDINFO: c_int = 3;
    const RUSAGE_INFO_V4: c_int = 4;
    const PROC_PIDPATHINFO_MAXSIZE: usize = 4096;
    const HOST_VM_INFO64: c_int = 4;
    const HOST_VM_INFO64_COUNT: u32 = 104;
    const CTL_KERN: c_int = 1;
    const KERN_PROC: c_int = 14;
    const KERN_PROC_PID: c_int = 1;
    const P_TRANSLATED: i32 = 0x0002_0000;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct MachTimebaseInfo {
        numer: u32,
        denom: u32,
    }

    unsafe extern "C" {
        static vm_kernel_page_size: usize;
        fn geteuid() -> u32;
        fn getppid() -> c_int;
        fn kill(pid: c_int, sig: c_int) -> c_int;
        fn __error() -> *mut c_int;
        fn mach_host_self() -> c_uint;
        fn host_statistics64(
            host_priv: c_uint,
            flavor: c_int,
            host_info64_out: *mut c_int,
            host_info64_outCnt: *mut c_uint,
        ) -> c_int;
        fn mach_timebase_info(info: *mut MachTimebaseInfo) -> c_int;
        fn sysctl(
            name: *mut c_int,
            namelen: c_uint,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *const c_void,
            newlen: usize,
        ) -> c_int;
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *const c_void,
            newlen: usize,
        ) -> c_int;
        fn proc_listallpids(buffer: *mut c_void, buffersize: c_int) -> c_int;
        fn proc_pidinfo(
            pid: c_int,
            flavor: c_int,
            arg: u64,
            buffer: *mut c_void,
            buffersize: c_int,
        ) -> c_int;
        fn proc_pidpath(pid: c_int, buffer: *mut c_void, buffersize: u32) -> c_int;
        fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut c_void) -> c_int;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    /// 通过 `dlsym(RTLD_DEFAULT, "responsibility_get_pid_responsible_for_pid")` 动态解析 XPC 子进程幕后宿主 PID。
    /// 若未来系统移除该符号则优雅返回 `0` 回退 `ppid`。
    fn query_responsible_pid(pid_i32: c_int) -> u32 {
        type RespFn = unsafe extern "C" fn(c_int) -> c_int;
        static FN_PTR: OnceLock<Option<RespFn>> = OnceLock::new();
        let opt = *FN_PTR.get_or_init(|| {
            const RTLD_DEFAULT: *mut c_void = (-2isize) as *mut c_void;
            let raw = unsafe {
                dlsym(
                    RTLD_DEFAULT,
                    c"responsibility_get_pid_responsible_for_pid".as_ptr(),
                )
            };
            if raw.is_null() {
                None
            } else {
                Some(unsafe { std::mem::transmute::<*mut c_void, RespFn>(raw) })
            }
        });
        let Some(f) = opt else {
            return 0;
        };
        if pid_i32 <= 1 {
            return 0;
        }
        let r = unsafe { f(pid_i32) };
        if r > 1 && r != pid_i32 { r as u32 } else { 0 }
    }

    fn cached_host_port() -> c_uint {
        static HOST_PORT: OnceLock<c_uint> = OnceLock::new();
        *HOST_PORT.get_or_init(|| unsafe { mach_host_self() })
    }

    fn cached_timebase() -> MachTimebaseInfo {
        static TB: OnceLock<MachTimebaseInfo> = OnceLock::new();
        *TB.get_or_init(|| {
            let mut info = MachTimebaseInfo { numer: 1, denom: 1 };
            let rc = unsafe { mach_timebase_info(&mut info) };
            if rc != 0 || info.denom == 0 {
                MachTimebaseInfo { numer: 1, denom: 1 }
            } else {
                info
            }
        })
    }

    fn ticks_to_nanos(ticks: u64) -> u64 {
        let tb = cached_timebase();
        ((ticks as u128).saturating_mul(tb.numer as u128) / (tb.denom.max(1) as u128)) as u64
    }

    fn cached_total_mem_bytes() -> u64 {
        static MEM: OnceLock<u64> = OnceLock::new();
        *MEM.get_or_init(|| {
            let mut val: u64 = 0;
            let mut len = std::mem::size_of::<u64>();
            let rc = unsafe {
                sysctlbyname(
                    c"hw.memsize".as_ptr(),
                    (&mut val as *mut u64).cast::<c_void>(),
                    &mut len,
                    std::ptr::null(),
                    0,
                )
            };
            if rc == 0 && len == std::mem::size_of::<u64>() {
                val
            } else {
                0
            }
        })
    }

    pub fn current_uid() -> u32 {
        unsafe { geteuid() }
    }

    pub fn parent_pid() -> u32 {
        let p = unsafe { getppid() };
        if p > 1 { p as u32 } else { 1 }
    }

    pub fn read_memory_pressure() -> MemoryPressure {
        let mut level: i32 = 1;
        let mut len = std::mem::size_of::<i32>();
        let rc = unsafe {
            sysctlbyname(
                c"kern.memorystatus_vm_pressure_level".as_ptr(),
                (&mut level as *mut i32).cast::<c_void>(),
                &mut len,
                std::ptr::null(),
                0,
            )
        };
        if rc == 0 && len == std::mem::size_of::<i32>() {
            MemoryPressure::from_kernel_level(level)
        } else {
            MemoryPressure::Normal
        }
    }

    pub fn read_system_memory_snapshot() -> SystemMemorySnapshot {
        let pressure = read_memory_pressure();
        let total_bytes = cached_total_mem_bytes();
        let page_size = unsafe { vm_kernel_page_size }.max(4096) as u64;

        let mut vm_buf = AlignedBuf::<416>::zeroed();
        let mut count: c_uint = HOST_VM_INFO64_COUNT;
        let vm_rc = unsafe {
            host_statistics64(
                cached_host_port(),
                HOST_VM_INFO64,
                vm_buf.0.as_mut_ptr().cast::<c_int>(),
                &mut count,
            )
        };

        let (app_bytes, wired_bytes, compressed_bytes, cached_files_bytes, used_bytes) =
            if vm_rc == 0 && count >= 36 {
                let wire = read_u32_ne(&vm_buf.0, 12) as u64;
                let purgeable = read_u32_ne(&vm_buf.0, 88) as u64;
                let compressed = read_u32_ne(&vm_buf.0, 128) as u64;
                let external = read_u32_ne(&vm_buf.0, 136) as u64;
                let internal = read_u32_ne(&vm_buf.0, 140) as u64;

                let app = internal.saturating_sub(purgeable).saturating_mul(page_size);
                let wired = wire.saturating_mul(page_size);
                let comp = compressed.saturating_mul(page_size);
                let cached = purgeable.saturating_add(external).saturating_mul(page_size);
                let used = app.saturating_add(wired).saturating_add(comp);
                (
                    app,
                    wired,
                    comp,
                    cached,
                    if total_bytes > 0 {
                        used.min(total_bytes)
                    } else {
                        used
                    },
                )
            } else {
                (0, 0, 0, 0, 0)
            };

        let mut xsw = AlignedBuf::<32>::zeroed();
        let mut xsw_len = xsw.0.len();
        let swap_rc = unsafe {
            sysctlbyname(
                c"vm.swapusage".as_ptr(),
                xsw.0.as_mut_ptr().cast::<c_void>(),
                &mut xsw_len,
                std::ptr::null(),
                0,
            )
        };
        let (swap_total_bytes, swap_used_bytes) = if swap_rc == 0 && xsw_len >= 24 {
            (read_u64_ne(&xsw.0, 0), read_u64_ne(&xsw.0, 16))
        } else {
            (0, 0)
        };

        SystemMemorySnapshot {
            pressure,
            total_bytes,
            used_bytes,
            app_bytes,
            wired_bytes,
            compressed_bytes,
            cached_files_bytes,
            swap_used_bytes,
            swap_total_bytes,
        }
    }

    pub fn list_all_pids() -> Vec<u32> {
        let est = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
        let cap = if est > 0 {
            (est as usize).saturating_add(256)
        } else {
            2048
        };
        let mut raw = vec![0i32; cap];
        let byte_len = raw
            .len()
            .checked_mul(std::mem::size_of::<i32>())
            .unwrap_or(i32::MAX as usize)
            .min(i32::MAX as usize) as c_int;
        let count = unsafe { proc_listallpids(raw.as_mut_ptr().cast::<c_void>(), byte_len) };
        if count <= 0 {
            return Vec::new();
        }
        let n = (count as usize).min(raw.len());
        let mut out = Vec::with_capacity(n);
        for &pid in &raw[..n] {
            if pid > 0 {
                out.push(pid as u32);
            }
        }
        out
    }

    pub fn query_pid_path(pid: u32) -> String {
        let Ok(pid_i32) = i32::try_from(pid) else {
            return String::new();
        };
        if pid_i32 <= 0 {
            return String::new();
        }
        let mut buf = [0u8; PROC_PIDPATHINFO_MAXSIZE];
        let ret =
            unsafe { proc_pidpath(pid_i32, buf.as_mut_ptr().cast::<c_void>(), buf.len() as u32) };
        if ret <= 0 {
            return String::new();
        }
        let len = (ret as usize).min(buf.len());
        let end = buf[..len].iter().position(|&b| b == 0).unwrap_or(len);
        // 不截掉合法的路径尾部空格，也不用替换字符合并不同的文件名。
        std::str::from_utf8(&buf[..end])
            .unwrap_or_default()
            .to_owned()
    }

    fn decode_bsd_start_stamp(bsd: &[u8]) -> u64 {
        let sec = read_u64_ne(bsd, 120);
        let usec = read_u64_ne(bsd, 128) % 1_000_000;
        sec.saturating_mul(1_000_000).saturating_add(usec)
    }

    /// 内核实时身份复核：返回 `(uid, start_stamp_us, live_exe_path, live_name)`；失败或僵尸态返回 `None`。
    pub fn query_pid_live_identity_full(pid: u32) -> Option<(u32, u64, String, String)> {
        let pid_i32 = i32::try_from(pid).ok()?;
        if pid_i32 <= 0 {
            return None;
        }
        let mut bsd = AlignedBuf::<136>::zeroed();
        let ret = unsafe {
            proc_pidinfo(
                pid_i32,
                PROC_PIDTBSDINFO,
                0,
                bsd.0.as_mut_ptr().cast::<c_void>(),
                bsd.0.len() as c_int,
            )
        };
        if ret <= 0 || (ret as usize) < bsd.0.len() {
            return None;
        }
        let status = read_u32_ne(&bsd.0, 4);
        if status == 5 {
            return None;
        }
        let uid = read_u32_ne(&bsd.0, 20);
        let start_tvsec = decode_bsd_start_stamp(&bsd.0);
        let mut name = read_cstr(&bsd.0, 64, 32);
        if name.is_empty() {
            name = read_cstr(&bsd.0, 48, 16);
        }
        let exe_path = query_pid_path(pid);
        if name.is_empty()
            && let Some(base) = exe_path.rsplit('/').next()
        {
            name = base.to_string();
        }
        Some((uid, start_tvsec, exe_path, name))
    }

    pub fn query_pid_live_identity(pid: u32) -> Option<(u64, String, String)> {
        query_pid_live_identity_full(pid).map(|(_, st, exe, nm)| (st, exe, nm))
    }

    fn is_pid_rosetta_translated(pid_i32: c_int) -> bool {
        if !cfg!(target_arch = "aarch64") || pid_i32 <= 0 {
            return false;
        }
        let mut mib = [CTL_KERN, KERN_PROC, KERN_PROC_PID, pid_i32];
        let mut kinfo = AlignedBuf::<648>::zeroed();
        let mut len = kinfo.0.len();
        let rc = unsafe {
            sysctl(
                mib.as_mut_ptr(),
                4,
                kinfo.0.as_mut_ptr().cast::<c_void>(),
                &mut len,
                std::ptr::null(),
                0,
            )
        };
        if rc == 0 && len >= 36 {
            (read_i32_ne(&kinfo.0, 32) & P_TRANSLATED) != 0
        } else {
            false
        }
    }

    pub fn list_running_app_bundle_paths() -> HashSet<String> {
        let mut set = HashSet::new();
        for pid in list_all_pids() {
            let path = query_pid_path(pid);
            if let Some(idx) = path.find(".app/Contents/") {
                let raw_bundle = &path[..idx + 4];
                set.insert(raw_bundle.to_string());
                let norm = normalize_cryptex_app_path(raw_bundle);
                if norm != raw_bundle {
                    set.insert(norm);
                }
            }
        }
        set
    }

    pub fn sample_all_processes() -> Vec<RawProcSample> {
        let mut empty_cache = HashMap::new();
        sample_all_processes_cached(&mut empty_cache)
    }

    pub fn sample_all_processes_cached(
        rosetta_cache: &mut HashMap<(u32, u64), bool>,
    ) -> Vec<RawProcSample> {
        let pids = list_all_pids();
        let my_uid = current_uid();
        let mut out = Vec::with_capacity(pids.len());
        let mut next_rosetta = HashMap::with_capacity(pids.len().min(512));

        for pid in pids {
            let Ok(pid_i32) = i32::try_from(pid) else {
                continue;
            };
            if pid_i32 <= 0 {
                continue;
            }
            let mut bsd = AlignedBuf::<136>::zeroed();
            let ret = unsafe {
                proc_pidinfo(
                    pid_i32,
                    PROC_PIDTBSDINFO,
                    0,
                    bsd.0.as_mut_ptr().cast::<c_void>(),
                    bsd.0.len() as c_int,
                )
            };
            if ret <= 0 || (ret as usize) < bsd.0.len() {
                continue;
            }
            let status = read_u32_ne(&bsd.0, 4);
            if status == 5 {
                continue;
            }
            let ppid = read_u32_ne(&bsd.0, 16);
            let responsible_pid = if ppid <= 1 {
                query_responsible_pid(pid_i32)
            } else {
                0
            };
            let uid = read_u32_ne(&bsd.0, 20);
            let start_tvsec = decode_bsd_start_stamp(&bsd.0);
            let mut name = read_cstr(&bsd.0, 64, 32);
            if name.is_empty() {
                name = read_cstr(&bsd.0, 48, 16);
            }
            let exe_path = query_pid_path(pid);
            if name.is_empty()
                && let Some(base) = exe_path.rsplit('/').next()
            {
                name = base.to_string();
            }

            let mut rusage = AlignedBuf::<296>::zeroed();
            let ru_rc =
                unsafe { proc_pid_rusage(pid_i32, RUSAGE_INFO_V4, rusage.0.as_mut_ptr().cast()) };
            let (phys_footprint_bytes, resident_bytes, cpu_time_ns, disk_read, disk_written) =
                if ru_rc == 0 {
                    let user_ticks = read_u64_ne(&rusage.0, 16);
                    let sys_ticks = read_u64_ne(&rusage.0, 24);
                    (
                        read_u64_ne(&rusage.0, 72),
                        read_u64_ne(&rusage.0, 64),
                        ticks_to_nanos(user_ticks.saturating_add(sys_ticks)),
                        read_u64_ne(&rusage.0, 144),
                        read_u64_ne(&rusage.0, 152),
                    )
                } else {
                    (0, 0, 0, 0, 0)
                };

            let is_rosetta = if uid == my_uid || exe_path.contains(".app/Contents/") {
                let key = (pid, start_tvsec);
                let val = rosetta_cache
                    .get(&key)
                    .copied()
                    .unwrap_or_else(|| is_pid_rosetta_translated(pid_i32));
                if start_tvsec > 0 {
                    next_rosetta.insert(key, val);
                }
                val
            } else {
                false
            };

            out.push(RawProcSample {
                pid,
                ppid,
                responsible_pid,
                uid,
                status,
                start_tvsec,
                name,
                exe_path,
                phys_footprint_bytes,
                resident_bytes,
                cpu_time_ns,
                disk_read_bytes: disk_read,
                disk_written_bytes: disk_written,
                is_rosetta,
            });
        }
        *rosetta_cache = next_rosetta;
        out
    }

    pub fn send_signal_checked(
        pid: u32,
        expected_start_tvsec: Option<u64>,
        sig: i32,
        exe_path: &str,
        proc_name: &str,
    ) -> Result<(), String> {
        if !matches!(sig, SIG_TERM | SIG_KILL | SIG_STOP | SIG_CONT) {
            return Err(crate::i18n_err::proc_unsupported_sig(sig));
        }
        let Ok(pid_i32) = i32::try_from(pid) else {
            return Err(crate::i18n_err::proc_invalid_pid(pid));
        };
        if pid_i32 <= 1 || pid == std::process::id() || pid == parent_pid() {
            return Err(crate::i18n_err::proc_self_or_root(pid));
        }
        if is_critical_protected_process(pid, exe_path, proc_name) {
            return Err(crate::i18n_err::proc_protected(proc_name, pid));
        }

        let Some((live_uid, live_start, live_exe, live_name)) = query_pid_live_identity_full(pid)
        else {
            // 若无法读取内核身份：检查进程是否确实不存在 (ESRCH)
            let probe = unsafe { kill(pid_i32, 0) };
            let err = unsafe {
                let ptr = __error();
                if ptr.is_null() { 0 } else { *ptr }
            };
            if probe != 0 && err == 3 {
                return Ok(());
            }
            return Err(crate::i18n_err::proc_identity_unverified(pid));
        };

        if live_uid != current_uid() {
            return Err(crate::i18n_err::proc_other_user(&live_name, pid, live_uid));
        }
        if sig == SIG_STOP && is_input_method_process(&live_exe) {
            return Err(crate::i18n_err::proc_input_method_freeze(&live_name));
        }
        if let Some(exp) = expected_start_tvsec
            && (exp == 0 || live_start == 0 || live_start != exp)
        {
            return Err(crate::i18n_err::proc_pid_reused(pid, &live_name));
        }
        if is_critical_protected_process(pid, &live_exe, &live_name) {
            return Err(crate::i18n_err::proc_protected(&live_name, pid));
        }
        // 冻结恢复日志只持有 PID 与微秒级启动标识，前面已复核两者和所属用户。
        let journal_recovery = sig == SIG_CONT
            && expected_start_tvsec.is_some()
            && exe_path.is_empty()
            && proc_name.is_empty();
        if !journal_recovery {
            crate::proc_protect::verify_executable(pid, exe_path, &live_exe)?;
        }

        let rc = unsafe { kill(pid_i32, sig) };
        if rc == 0 {
            return Ok(());
        }
        let err = unsafe {
            let ptr = __error();
            if ptr.is_null() { 0 } else { *ptr }
        };
        match err {
            3 => Ok(()),
            1 => Err(crate::i18n_err::proc_perm_denied(&live_name, pid)),
            _ => Err(crate::i18n_err::proc_signal_failed(&live_name, pid, err)),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod macos_impl {
    use super::*;

    pub fn current_uid() -> u32 {
        0
    }
    pub fn parent_pid() -> u32 {
        1
    }
    pub fn read_memory_pressure() -> MemoryPressure {
        MemoryPressure::Normal
    }
    pub fn read_system_memory_snapshot() -> SystemMemorySnapshot {
        SystemMemorySnapshot::default()
    }
    pub fn list_all_pids() -> Vec<u32> {
        Vec::new()
    }
    pub fn query_pid_path(_pid: u32) -> String {
        String::new()
    }
    pub fn query_pid_live_identity_full(_pid: u32) -> Option<(u32, u64, String, String)> {
        None
    }
    pub fn query_pid_live_identity(_pid: u32) -> Option<(u64, String, String)> {
        None
    }
    pub fn list_running_app_bundle_paths() -> HashSet<String> {
        HashSet::new()
    }
    pub fn sample_all_processes() -> Vec<RawProcSample> {
        Vec::new()
    }
    pub fn sample_all_processes_cached(
        _rosetta_cache: &mut HashMap<(u32, u64), bool>,
    ) -> Vec<RawProcSample> {
        Vec::new()
    }
    pub fn send_signal_checked(
        _pid: u32,
        _expected_start_tvsec: Option<u64>,
        _sig: i32,
        _exe_path: &str,
        _proc_name: &str,
    ) -> Result<(), String> {
        Err(crate::i18n::pick(
            "当前平台不支持 macOS 进程信号控制",
            "macOS process signaling is not supported on this platform",
        )
        .into())
    }
}

pub use crate::proc_ports::{query_proc_cwd, scan_listening_ports_for_pids};
pub use macos_impl::{
    current_uid, list_all_pids, list_running_app_bundle_paths, parent_pid, query_pid_live_identity,
    query_pid_live_identity_full, query_pid_path, read_memory_pressure,
    read_system_memory_snapshot, sample_all_processes, sample_all_processes_cached,
    send_signal_checked,
};
