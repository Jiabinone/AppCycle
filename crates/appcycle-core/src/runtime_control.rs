//! 运行态进程家族信号控制、带启动时间戳防 PID 复用的持久化全局冻结注册表及端口地址格式化。

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use crate::icon::verified_cache_base_dir;
use crate::proc_ffi::{
    RawProcSample, SIG_CONT, SIG_KILL, SIG_STOP, SIG_TERM, current_uid,
    is_critical_protected_process, is_input_method_process, normalize_cryptex_app_path,
    query_pid_live_identity_full, send_signal_checked,
};
use crate::process::quit_app_by_pid;
use crate::runtime::AppFamilyUsage;

/// 全局已冻结进程表：`pid -> start_tvsec`（退出解冻时严格核对 `start_tvsec > 0` 防止向复用 PID 误发信号）。
static FROZEN_REGISTRY: LazyLock<Mutex<HashMap<u32, u64>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn lock_frozen_registry() -> std::sync::MutexGuard<'static, HashMap<u32, u64>> {
    FROZEN_REGISTRY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn frozen_journal_path() -> Option<PathBuf> {
    verified_cache_base_dir().map(|d| d.join("frozen_pids.tsv"))
}

fn persist_frozen_registry(reg: &HashMap<u32, u64>) {
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);
    let Some(path) = frozen_journal_path() else {
        return;
    };
    if reg.is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    let Some(parent) = path.parent() else {
        return;
    };
    for _ in 0..8 {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(".frozen_pids_{}_{}.tmp", std::process::id(), seq));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600).custom_flags(0x0100); // O_NOFOLLOW
        }
        let Ok(mut f) = opts.open(&tmp) else {
            continue;
        };
        let mut ok = true;
        for (&pid, &st) in reg {
            if st > 0 && writeln!(f, "{}\t{}", pid, st).is_err() {
                ok = false;
                break;
            }
        }
        if ok && f.sync_all().is_ok() {
            if std::fs::rename(&tmp, &path).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
        break;
    }
}

/// 启动时自动恢复上次因 `SIGKILL` / 崩溃异常退出遗留的本用户 `SSTOP` 冻结进程（严格核对 `start_tvsec`）。
pub fn recover_stale_frozen_processes_on_startup() -> usize {
    let Some(path) = frozen_journal_path() else {
        return 0;
    };
    let Ok(meta) = std::fs::symlink_metadata(&path) else {
        return 0;
    };
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > 64 * 1024 {
        return 0;
    }
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return 0;
    };
    let mut recovered = 0usize;
    for line in raw.lines() {
        let Some((p_str, s_str)) = line.split_once('\t') else {
            continue;
        };
        if let (Ok(pid), Ok(st)) = (p_str.trim().parse::<u32>(), s_str.trim().parse::<u64>())
            && st > 0
            && send_signal_checked(pid, Some(st), SIG_CONT, "", "").is_ok()
        {
            recovered += 1;
        }
    }
    let _ = std::fs::remove_file(&path);
    recovered
}

/// 每次采样刷新时剔除已在外部退出的陈旧 PID，防止 UI 永久悬挂幽灵「恢复全部冻结」按钮。
pub(crate) fn prune_dead_frozen_pids(alive_by_pid: &HashMap<u32, &RawProcSample>) {
    let mut reg = lock_frozen_registry();
    if reg.is_empty() {
        return;
    }
    let before = reg.len();
    reg.retain(|&pid, st| {
        alive_by_pid
            .get(&pid)
            .is_some_and(|p| p.start_tvsec == *st && p.is_frozen())
    });
    if reg.len() != before {
        persist_frozen_registry(&reg);
    }
}

pub fn registered_frozen_count() -> usize {
    lock_frozen_registry().len()
}

/// 冻结指定应用家族的所有当前用户进程（先预登记防并发退出遗漏，再发 `SIGSTOP`；失败自动回滚）。
pub fn freeze_app_family(family: &AppFamilyUsage) -> Result<usize, String> {
    if family.is_protected {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("{} 受系统保护，禁止冻结", family.display_name),
            crate::i18n::Locale::En => format!(
                "{} is system-protected and cannot be frozen",
                family.display_name
            ),
        });
    }
    if family
        .members
        .iter()
        .any(|m| is_input_method_process(&m.exe_path))
    {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!(
                "{} 属于输入法引擎，冻结会导致全局键盘输入阻塞，请改用「退出」或「重启释放」",
                family.display_name
            ),
            crate::i18n::Locale::En => format!(
                "{} is an input method engine; freezing it would block keyboard input globally. Use Quit or Restart instead",
                family.display_name
            ),
        });
    }
    let my_uid = current_uid();
    let mut count = 0usize;
    let mut first_err = None;
    for m in &family.members {
        if m.start_tvsec == 0 {
            continue;
        }
        if let Some((uid, _, _, _)) = query_pid_live_identity_full(m.pid)
            && uid != my_uid
        {
            continue;
        }
        {
            let mut reg = lock_frozen_registry();
            reg.insert(m.pid, m.start_tvsec);
            persist_frozen_registry(&reg);
        }
        match send_signal_checked(m.pid, Some(m.start_tvsec), SIG_STOP, &m.exe_path, &m.name) {
            Ok(()) => count += 1,
            Err(e) => {
                {
                    let mut reg = lock_frozen_registry();
                    reg.remove(&m.pid);
                    persist_frozen_registry(&reg);
                }
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    if count > 0 {
        Ok(count)
    } else {
        Err(first_err.unwrap_or_else(|| {
            crate::i18n::pick(
                "没有可冻结的活跃进程",
                "No active processes available to freeze",
            )
            .into()
        }))
    }
}

/// 恢复（解冻）指定应用家族的所有进程（发送 `SIGCONT` 并移出冻结注册表）。
pub fn thaw_app_family(family: &AppFamilyUsage) -> Result<usize, String> {
    let mut count = 0usize;
    let mut first_err = None;
    for m in &family.members {
        if m.start_tvsec == 0 {
            continue;
        }
        match send_signal_checked(m.pid, Some(m.start_tvsec), SIG_CONT, &m.exe_path, &m.name) {
            Ok(()) => {
                let mut reg = lock_frozen_registry();
                reg.remove(&m.pid);
                persist_frozen_registry(&reg);
                count += 1;
            }
            Err(e) if first_err.is_none() => first_err = Some(e),
            Err(_) => {}
        }
    }
    if count > 0 {
        Ok(count)
    } else {
        Err(first_err.unwrap_or_else(|| {
            crate::i18n::pick("没有需要恢复的已冻结进程", "No frozen processes to resume").into()
        }))
    }
}

/// 在 AppCycle 退出前恢复所有本次会话曾冻结的进程（强制核对 `start_tvsec > 0` 防 PID 复用，锁中毒亦不放弃恢复）。
pub fn thaw_all_frozen_processes() -> usize {
    let entries: Vec<(u32, u64)> = {
        let mut reg = lock_frozen_registry();
        let list: Vec<(u32, u64)> = reg.drain().collect();
        persist_frozen_registry(&reg);
        list
    };
    let mut thawed = 0usize;
    for (pid, start_tvsec) in entries {
        if start_tvsec == 0 {
            continue;
        }
        if send_signal_checked(pid, Some(start_tvsec), SIG_CONT, "", "").is_ok() {
            thawed += 1;
        }
    }
    thawed
}

/// 优雅退出应用家族：
/// - 若为 `.app`：强制通过内核实时复核主进程 `(uid, start_tvsec, live_exe)` 身份与 `.app` 路径归属，
///   随后通过 CoreServices `typeKernelProcessID` 直接向该精确 `PID` 发送 `kAEQuitApplication`（3s 超时），
///   彻底阻断伪造任意系统或第三方 `CFBundleIdentifier` 的跨应用误退，且用户点「取消保存」时绝不回退 `SIGTERM`。
/// - 若为纯命令行进程家族：向当前用户进程成员发送 `SIGTERM`。
pub fn quit_family_graceful(family: &AppFamilyUsage) -> Result<(), String> {
    if family.is_protected {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("{} 受系统保护，禁止退出", family.display_name),
            crate::i18n::Locale::En => format!(
                "{} is system-protected and cannot be quit",
                family.display_name
            ),
        });
    }
    if family.frozen_count > 0 {
        let _ = thaw_app_family(family);
    }
    if let Some(ref raw_app_path) = family.app_path {
        let clean_app_path = normalize_cryptex_app_path(raw_app_path);
        let Some(lead) = family
            .members
            .iter()
            .find(|m| m.pid == family.lead_pid)
            .or_else(|| family.members.first())
        else {
            return Err(crate::i18n::pick(
                "应用家族中无可退出的活跃主进程",
                "No active lead process in app family to quit",
            )
            .into());
        };
        if lead.pid <= 1 || lead.start_tvsec == 0 {
            return Err(crate::i18n::pick(
                "目标应用主进程缺少有效启动身份标识，已安全中止退出请求",
                "Target app lead process lacks a valid start identity; quit request aborted safely",
            )
            .into());
        }
        let Some((live_uid, live_start, live_exe, live_name)) =
            query_pid_live_identity_full(lead.pid)
        else {
            return Err(crate::i18n::pick(
                "无法核实目标应用主进程实时身份（可能已退出或权限受限）",
                "Unable to verify live identity of target app lead process (may have exited or lacks permission)",
            )
            .into());
        };
        if live_uid != current_uid() {
            return Err(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => {
                    format!("已拦截：{} (PID {}) 属于其他系统用户", live_name, lead.pid)
                }
                crate::i18n::Locale::En => format!(
                    "Blocked: {} (PID {}) belongs to another system user",
                    live_name, lead.pid
                ),
            });
        }
        if live_start == 0 || live_start != lead.start_tvsec {
            return Err(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => format!(
                    "目标应用主进程已退出且 PID {} 已被新进程 ({}) 复用，已安全中止",
                    lead.pid, live_name
                ),
                crate::i18n::Locale::En => format!(
                    "Target app lead process exited and PID {} was reused by a new process ({}); aborted safely",
                    lead.pid, live_name
                ),
            });
        }
        if is_critical_protected_process(lead.pid, &live_exe, &live_name) {
            return Err(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => {
                    format!("已拦截：{} 属于系统核心受保护进程", live_name)
                }
                crate::i18n::Locale::En => {
                    format!("Blocked: {} is a core protected system process", live_name)
                }
            });
        }
        crate::proc_protect::verify_executable(lead.pid, &lead.exe_path, &live_exe)?;
        let norm_live_exe = normalize_cryptex_app_path(&live_exe);
        let expected_prefix = format!("{}/", clean_app_path.trim_end_matches('/'));
        if norm_live_exe.is_empty() || !norm_live_exe.starts_with(&expected_prefix) {
            return Err(crate::i18n::pick(
                "目标应用主进程可执行路径与预期应用包不一致，已安全中止",
                "Target app lead executable path does not match expected app bundle; aborted safely",
            )
            .into());
        }
        let is_gui_main_bin = norm_live_exe
            .strip_prefix(clean_app_path.trim_end_matches('/'))
            .and_then(|r| r.strip_prefix("/Contents/MacOS/"))
            .is_some_and(|b| !b.is_empty() && !b.contains('/'));
        if is_gui_main_bin {
            return quit_app_by_pid(lead.pid);
        }
        return send_signal_checked(
            lead.pid,
            Some(lead.start_tvsec),
            SIG_TERM,
            &lead.exe_path,
            &lead.name,
        );
    }

    let mut ok = 0usize;
    let mut last_err = None;
    for m in &family.members {
        if m.start_tvsec == 0 {
            continue;
        }
        match send_signal_checked(m.pid, Some(m.start_tvsec), SIG_TERM, &m.exe_path, &m.name) {
            Ok(()) => ok += 1,
            Err(e) => last_err = Some(e),
        }
    }
    if ok > 0 {
        Ok(())
    } else {
        Err(last_err.unwrap_or_else(|| {
            crate::i18n::pick("未能发送退出信号", "Failed to send quit signal").into()
        }))
    }
}

/// 强制终止应用家族的所有当前用户进程（发送 `SIGKILL`，并清理冻结注册表）。
pub fn force_kill_family(family: &AppFamilyUsage) -> Result<usize, String> {
    if family.is_protected {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => {
                format!("{} 受系统保护，禁止强制终止", family.display_name)
            }
            crate::i18n::Locale::En => format!(
                "{} is system-protected and cannot be force-killed",
                family.display_name
            ),
        });
    }
    let my_uid = current_uid();
    let mut killed = 0usize;
    let mut first_err = None;
    for m in &family.members {
        if m.start_tvsec == 0 {
            continue;
        }
        if let Some((uid, _, _, _)) = query_pid_live_identity_full(m.pid)
            && uid != my_uid
        {
            continue;
        }
        match send_signal_checked(m.pid, Some(m.start_tvsec), SIG_KILL, &m.exe_path, &m.name) {
            Ok(()) => {
                let mut reg = lock_frozen_registry();
                reg.remove(&m.pid);
                persist_frozen_registry(&reg);
                killed += 1;
            }
            Err(e) if first_err.is_none() => first_err = Some(e),
            Err(_) => {}
        }
    }
    if killed > 0 {
        Ok(killed)
    } else {
        Err(first_err.unwrap_or_else(|| {
            crate::i18n::pick(
                "没有可强制终止的进程",
                "No processes available to force quit",
            )
            .into()
        }))
    }
}

/// 终止单个进程（用于孤儿后台暗桩清理或监听端口释放，强制要求核对 `expected_start_tvsec` 防 PID 复用）。
pub fn terminate_single_process(
    pid: u32,
    expected_start_tvsec: Option<u64>,
    exe_path: &str,
    name: &str,
    force: bool,
) -> Result<(), String> {
    let sig = if force { SIG_KILL } else { SIG_TERM };
    let res = send_signal_checked(pid, expected_start_tvsec, sig, exe_path, name);
    if res.is_ok() {
        let mut reg = lock_frozen_registry();
        if reg.remove(&pid).is_some() {
            persist_frozen_registry(&reg);
        }
    }
    res
}

/// 根据监听绑定地址生成准确的可复制连接端点（处理通配符 `0.0.0.0`/`*`、IPv6 `[addr]:port` 与指定网卡 IPv4）。
pub fn format_port_endpoint(bind_addr: &str, port: u16) -> String {
    let b = bind_addr.trim();
    if b.is_empty() || b == "0.0.0.0" || b == "*" {
        format!("127.0.0.1:{}", port)
    } else if b == "::" || b == "::1" {
        format!("[::1]:{}", port)
    } else if b.contains(':') {
        format!("[{}]:{}", b.trim_matches(['[', ']']), port)
    } else {
        format!("{}:{}", b, port)
    }
}
