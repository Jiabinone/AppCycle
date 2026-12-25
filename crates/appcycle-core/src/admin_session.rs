use std::fs::DirBuilder;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::admin_helper_script::helper_perl_source;
use crate::fs_utils::{decode_base64, encode_base64, escape_applescript_string, home_dir};

/// 会话级临时管理员授权默认有效期：5 分钟（300 秒无操作自动过期并销毁）。
pub const ADMIN_SESSION_TTL_SECS: u64 = 300;
/// macOS `sockaddr_un.sun_path` 上限 104 字节（保留 NUL 与余量，硬限 <= 100 字节）。
const MAX_UNIX_SOCK_BYTES: usize = 100;

static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);
/// 单调时钟基准与无锁过期时间戳（相对毫秒，0 表示无活跃会话），
/// 供 GPUI 主线程零锁读取倒计时，避免后台提权持锁期间阻塞 UI。
static PROCESS_EPOCH: OnceLock<Instant> = OnceLock::new();
static EXPIRES_AT_MS: AtomicU64 = AtomicU64::new(0);

fn process_epoch() -> Instant {
    *PROCESS_EPOCH.get_or_init(Instant::now)
}

fn now_rel_ms() -> u64 {
    Instant::now()
        .saturating_duration_since(process_epoch())
        .as_millis()
        .max(1) as u64
}

fn publish_expires_at(expires_at: Instant) {
    let ms = expires_at
        .saturating_duration_since(process_epoch())
        .as_millis()
        .max(1) as u64;
    EXPIRES_AT_MS.store(ms, Ordering::Release);
}

fn clear_expires_at() {
    EXPIRES_AT_MS.store(0, Ordering::Release);
}

struct ActiveAdminSession {
    dir: PathBuf,
    sock_path: PathBuf,
    token: String,
    expires_at: Instant,
}

fn session_slot() -> &'static Mutex<Option<ActiveAdminSession>> {
    static SLOT: OnceLock<Mutex<Option<ActiveAdminSession>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn current_uid_gid() -> Result<(u32, u32), String> {
    let uid_out = Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .map_err(|e| format!("获取当前 UID 失败：{}", e))?;
    let gid_out = Command::new("/usr/bin/id")
        .arg("-g")
        .output()
        .map_err(|e| format!("获取当前 GID 失败：{}", e))?;
    let uid = String::from_utf8_lossy(&uid_out.stdout)
        .trim()
        .parse::<u32>()
        .map_err(|_| "解析当前 UID 失败".to_string())?;
    let gid = String::from_utf8_lossy(&gid_out.stdout)
        .trim()
        .parse::<u32>()
        .map_err(|_| "解析当前 GID 失败".to_string())?;
    Ok((uid, gid))
}

fn verify_safe_owned_dir(path: &Path, expected_uid: u32, require_0700: bool) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| format!("无法校验目录 {}：{}", path.display(), e))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(format!("拒绝符号链接或非目录路径：{}", path.display()));
    }
    if meta.uid() != expected_uid {
        return Err(format!("目录属主不匹配：{}", path.display()));
    }
    let mode = meta.mode() & 0o777;
    if require_0700 {
        if mode & 0o077 != 0 {
            return Err(format!("目录权限过宽（非 0700）：{}", path.display()));
        }
    } else if mode & 0o022 != 0 {
        return Err(format!("父目录可被组或其他用户写入：{}", path.display()));
    }
    Ok(())
}

fn ensure_path_no_control_chars(path: &Path) -> Result<(), String> {
    let s = path.to_string_lossy();
    if s.bytes()
        .any(|b| b == 0 || b == b'\r' || b == b'\n' || b == b'\'' || b == b'"')
    {
        return Err("运行时路径包含非法控制字符或引号，已中止提权".into());
    }
    Ok(())
}

/// 确保指定目录非软链、归属当前用户且收紧为 `0700`（先校验后改权，严禁跟随符号链接）。
fn ensure_private_dir_0700(base: &Path, uid: u32) -> Result<(), String> {
    match std::fs::symlink_metadata(base) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            DirBuilder::new()
                .mode(0o700)
                .create(base)
                .map_err(|e| format!("创建运行时目录失败：{}", e))?;
        }
        Err(e) => return Err(format!("无法校验运行时目录 {}：{}", base.display(), e)),
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!("拒绝符号链接或非目录路径：{}", base.display()));
            }
            if meta.uid() != uid {
                return Err(format!("目录属主不匹配：{}", base.display()));
            }
        }
    }
    std::fs::set_permissions(base, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("收紧运行时目录权限失败：{}", e))?;
    verify_safe_owned_dir(base, uid, true)?;
    Ok(())
}

/// 在简短的用户私有目录 `~/Library/Caches/ac_r` 下创建并校验 `0700` 运行时根目录，
/// 既规避 macOS `sun_path[104]` 字节截断，又逐级校验父目录非软链且归属当前 UID。
fn runtime_root_dir(uid: u32) -> Result<PathBuf, String> {
    let home = home_dir().ok_or_else(|| "无法定位用户主目录".to_string())?;
    ensure_path_no_control_chars(&home)?;
    let lib = home.join("Library");
    let caches = lib.join("Caches");
    verify_safe_owned_dir(&home, uid, false)?;
    verify_safe_owned_dir(&lib, uid, false)?;
    verify_safe_owned_dir(&caches, uid, false)?;

    let base = caches.join("ac_r");
    ensure_private_dir_0700(&base, uid)?;
    Ok(base)
}

fn generate_random_hex_token() -> Result<String, String> {
    let mut f = std::fs::File::open("/dev/urandom")
        .map_err(|e| format!("无法读取系统随机源 /dev/urandom：{}", e))?;
    let mut bytes = [0u8; 32];
    f.read_exact(&mut bytes)
        .map_err(|e| format!("生成会话密钥失败：{}", e))?;
    let mut hex = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    Ok(hex)
}

fn write_exclusive_0600(path: &Path, content: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    const O_NOFOLLOW_FLAG: i32 = 0x0100;
    #[cfg(not(target_os = "macos"))]
    const O_NOFOLLOW_FLAG: i32 = 0x20000;

    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("创建临时受保护文件失败：{}", e))?;
    f.write_all(content)
        .and_then(|_| f.sync_all())
        .map_err(|e| format!("写入受保护文件失败：{}", e))
}

/// 严格校验允许通过会话级管理员通道操作的系统 LaunchDaemon 路径与 Label（与 Perl 端 100% 同步）。
pub fn validate_daemon_request(path: &Path, label: &str) -> Result<(), String> {
    let p_str = path.to_string_lossy();
    if p_str.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err("路径包含非法控制字符".into());
    }
    if !p_str.starts_with("/Library/LaunchDaemons/")
        || !p_str.ends_with(".plist")
        || p_str.contains("..")
    {
        return Err("仅允许操作 /Library/LaunchDaemons/ 直接子级 .plist 文件".into());
    }
    let tail = &p_str["/Library/LaunchDaemons/".len()..];
    if tail.is_empty()
        || tail.contains('/')
        || tail.starts_with('.')
        || tail.starts_with('-')
        || tail.to_lowercase().starts_with("com.apple.")
    {
        return Err("拒绝系统 com.apple.*、隐藏文件、前导短横线或子目录路径".into());
    }
    if label.is_empty()
        || label.len() > 200
        || label.starts_with('-')
        || label.to_lowercase().starts_with("com.apple.")
        || !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return Err(format!("非法的系统服务 Label：{}", label));
    }
    Ok(())
}

/// 严格校验允许通过会话级管理员通道移除的系统级独立插件路径（与 Perl 端 100% 同步）。
pub fn validate_system_extension_path(path: &Path) -> Result<(), String> {
    let p_str = path.to_string_lossy();
    if p_str.bytes().any(|b| b < 0x20 || b == 0x7f) || p_str.contains("..") {
        return Err("路径包含非法控制字符或目录穿越".into());
    }
    let allowed: &[(&str, &[&str])] = &[
        ("/Library/QuickLook/", &[".qlgenerator"]),
        ("/Library/Spotlight/", &[".mdimporter"]),
        ("/Library/Input Methods/", &[".app", ".bundle"]),
    ];
    for (prefix, exts) in allowed {
        if let Some(tail) = p_str.strip_prefix(prefix) {
            if tail.is_empty()
                || tail.contains('/')
                || tail.starts_with('.')
                || tail.starts_with('-')
            {
                return Err("拒绝隐藏文件、前导短横线或子目录路径".into());
            }
            let low = tail.to_lowercase();
            if low.starts_with("com.apple.") {
                return Err("系统核心扩展受白名单保护，禁止移除".into());
            }
            if exts.iter().any(|e| low.ends_with(e)) {
                return Ok(());
            }
            return Err("不支持的系统插件扩展名".into());
        }
    }
    Err("仅允许移除 /Library/{QuickLook,Spotlight,Input Methods} 直接子级独立插件".into())
}

fn send_session_command(sock_path: &Path, token: &str, payload: &str) -> Result<String, String> {
    let mut stream =
        UnixStream::connect(sock_path).map_err(|e| format!("连接管理员会话失败：{}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let line = format!("{}\t{}\n", token, payload);
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("发送管理员指令失败：{}", e))?;
    let reader = BufReader::new(stream);
    let mut resp = String::new();
    const MAX_RESP_BYTES: u64 = 8 * 1024 * 1024;
    let n = reader
        .take(MAX_RESP_BYTES + 1)
        .read_line(&mut resp)
        .map_err(|e| format!("读取管理员响应失败：{}", e))?;
    if (n as u64) > MAX_RESP_BYTES {
        return Err("管理员会话响应超过体积上限".into());
    }
    let trimmed = resp.trim().to_string();
    if let Some(ok_msg) = trimmed.strip_prefix("OK") {
        Ok(ok_msg.trim().to_string())
    } else if let Some(err_msg) = trimmed.strip_prefix("ERR") {
        Err(err_msg.trim().to_string())
    } else {
        Err("管理员会话返回了无效响应".into())
    }
}

fn prepare_session_dir(uid: u32) -> Result<(PathBuf, PathBuf, PathBuf, String), String> {
    let root = runtime_root_dir(uid)?;
    let seq = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir_name = format!("p{:x}_{:x}", pid, seq);
    let session_dir = root.join(dir_name);
    ensure_path_no_control_chars(&session_dir)?;

    let sock_path = session_dir.join("s");
    if sock_path.as_os_str().as_bytes().len() >= MAX_UNIX_SOCK_BYTES {
        return Err(format!(
            "Unix Socket 路径超过 macOS sun_path 上限（{} 字节）",
            sock_path.as_os_str().as_bytes().len()
        ));
    }

    DirBuilder::new()
        .mode(0o700)
        .create(&session_dir)
        .map_err(|e| format!("创建临时会话目录失败：{}", e))?;
    std::fs::set_permissions(&session_dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("收紧临时会话目录权限失败：{}", e))?;
    verify_safe_owned_dir(&session_dir, uid, true)?;

    let token = generate_random_hex_token()?;
    let token_path = session_dir.join("t");
    if let Err(e) = write_exclusive_0600(&token_path, token.as_bytes()) {
        let _ = std::fs::remove_dir_all(&session_dir);
        return Err(e);
    }
    Ok((session_dir, sock_path, token_path, token))
}

/// 构造启动临时守护进程的 AppleScript：以 `env -i` 隔离全部外部环境变量并由 Base64 承载静态 Perl 源码，
/// 彻底规避 `PERL5OPT`/`PERL5LIB` 注入与 `escape_applescript_string` 去换行导致注释吞代码或引号转义损坏。
fn build_launch_applescript(
    session_dir: &Path,
    pid: u32,
    uid: u32,
    gid: u32,
    ttl_secs: u64,
    with_admin: bool,
) -> String {
    let script_b64 = encode_base64(helper_perl_source().as_bytes());
    let esc_dir = session_dir.to_string_lossy().replace('\'', "'\\''");
    let shell_cmd = format!(
        "/usr/bin/env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin /usr/bin/perl -MMIME::Base64 -e 'my $c=decode_base64(shift @ARGV); eval $c; die $@ if $@;' '{}' '{}' '{}' '{}' '{}' '{}' </dev/null >/dev/null 2>&1 &",
        script_b64, esc_dir, pid, uid, gid, ttl_secs
    );
    let suffix = if with_admin {
        " with administrator privileges"
    } else {
        ""
    };
    format!(
        "do shell script \"{}\"{}",
        escape_applescript_string(&shell_cmd),
        suffix
    )
}

fn sanitized_osascript_command() -> Command {
    let mut cmd = Command::new("/usr/bin/osascript");
    for var in [
        "PERL5OPT",
        "PERL5LIB",
        "PERLLIB",
        "PERL5DB",
        "PERL5SHELL",
        "PERL_UNICODE",
        "PERL_HASH_SEED",
        "DYLD_INSERT_LIBRARIES",
        "DYLD_LIBRARY_PATH",
        "DYLD_FRAMEWORK_PATH",
        "ENV",
        "BASH_ENV",
    ] {
        cmd.env_remove(var);
    }
    cmd
}

fn start_new_admin_session() -> Result<ActiveAdminSession, String> {
    let (uid, gid) = current_uid_gid()?;
    let pid = std::process::id();
    let (session_dir, sock_path, _token_path, token) = prepare_session_dir(uid)?;
    let apple_script =
        build_launch_applescript(&session_dir, pid, uid, gid, ADMIN_SESSION_TTL_SECS, true);

    let out = sanitized_osascript_command()
        .arg("-e")
        .arg(&apple_script)
        .output()
        .map_err(|e| {
            let _ = std::fs::remove_dir_all(&session_dir);
            format!("无法发起管理员授权：{}", e)
        })?;
    if !out.status.success() {
        let _ = std::fs::remove_dir_all(&session_dir);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.contains("User canceled") || stderr.contains("-128") {
            return Err("已取消管理员授权".into());
        }
        return Err(if stderr.is_empty() {
            "启动临时管理员会话失败".into()
        } else {
            stderr
        });
    }

    // 等待私有 Unix Socket 就绪并完成一次 PING 令牌握手（若超时，helper 将在 10s 内自动自毁并清理目录）
    for _ in 0..60 {
        if sock_path.exists() && send_session_command(&sock_path, &token, "PING").is_ok() {
            let expires_at = Instant::now() + Duration::from_secs(ADMIN_SESSION_TTL_SECS);
            publish_expires_at(expires_at);
            return Ok(ActiveAdminSession {
                dir: session_dir,
                sock_path,
                token,
                expires_at,
            });
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let _ = send_session_command(&sock_path, &token, "LOCK");
    let _ = std::fs::remove_dir_all(&session_dir);
    Err("临时管理员会话启动超时，请重试".into())
}

fn with_active_session<F>(mut action: F) -> Result<(), String>
where
    F: FnMut(&mut ActiveAdminSession) -> Result<(), String>,
{
    let mut guard = session_slot()
        .lock()
        .map_err(|_| "管理员会话锁异常".to_string())?;

    if let Some(ref mut sess) = *guard {
        let alive = Instant::now() < sess.expires_at
            && send_session_command(&sess.sock_path, &sess.token, "PING").is_ok();
        if alive {
            return action(sess);
        }
        clear_expires_at();
        let _ = send_session_command(&sess.sock_path, &sess.token, "LOCK");
        let _ = std::fs::remove_dir_all(&sess.dir);
        *guard = None;
    }

    let mut fresh = start_new_admin_session()?;
    let res = action(&mut fresh);
    publish_expires_at(fresh.expires_at);
    *guard = Some(fresh);
    res
}

/// 无锁返回当前会话级临时管理员授权的剩余秒数（未解锁或已过期时返回 `None`）。
/// 绝不获取 `session_slot()` 互斥锁或执行 IO，可安全在 GPUI 主线程高频调用。
pub fn admin_session_remaining_secs() -> Option<u64> {
    let exp_ms = EXPIRES_AT_MS.load(Ordering::Acquire);
    if exp_ms == 0 {
        return None;
    }
    let now_ms = now_rel_ms();
    if now_ms >= exp_ms {
        let _ = EXPIRES_AT_MS.compare_exchange(exp_ms, 0, Ordering::AcqRel, Ordering::Relaxed);
        return None;
    }
    Some((exp_ms - now_ms).div_ceil(1000))
}

/// 在后台线程静默回收已过期的临时会话（使用 `try_lock` 避免争抢活跃操作，且仅回收已过期的会话）。
pub fn cleanup_expired_admin_session() {
    let Ok(mut guard) = session_slot().try_lock() else {
        return;
    };
    let expired = guard
        .as_ref()
        .map(|s| Instant::now() >= s.expires_at)
        .unwrap_or(false);
    if expired && let Some(old) = guard.take() {
        clear_expires_at();
        let _ = send_session_command(&old.sock_path, &old.token, "LOCK");
        let _ = std::fs::remove_dir_all(&old.dir);
    }
}

/// 立即锁定并销毁临时管理员会话（点击「立即锁定」或退出 AppCycle 时调用）。
pub fn lock_admin_session() {
    clear_expires_at();
    let Ok(mut guard) = session_slot().lock() else {
        return;
    };
    clear_expires_at();
    if let Some(sess) = guard.take() {
        let _ = send_session_command(&sess.sock_path, &sess.token, "LOCK");
        let _ = std::fs::remove_dir_all(&sess.dir);
    }
}

/// 通过 5 分钟会话级临时管理员通道切换系统级 LaunchDaemon 启用状态。
pub fn session_toggle_system_daemon(path: &Path, label: &str, enable: bool) -> Result<(), String> {
    validate_daemon_request(path, label)?;
    let en = if enable { "1" } else { "0" };
    let payload = format!("TOGGLE\t{}\t{}\t{}", en, label, path.to_string_lossy());
    with_active_session(|sess| {
        send_session_command(&sess.sock_path, &sess.token, &payload)?;
        sess.expires_at = Instant::now() + Duration::from_secs(ADMIN_SESSION_TTL_SECS);
        publish_expires_at(sess.expires_at);
        Ok(())
    })
}

/// 通过 5 分钟会话级临时管理员通道移除单个或多个系统级 LaunchDaemon（每成功一项即同步刷新 TTL）。
pub fn session_remove_system_daemons(targets: &[(PathBuf, String)]) -> Result<usize, String> {
    if targets.is_empty() {
        return Ok(0);
    }
    for (p, lbl) in targets {
        validate_daemon_request(p, lbl)?;
    }
    let mut removed = 0usize;
    with_active_session(|sess| {
        for (p, lbl) in targets {
            let payload = format!("REMOVE\t{}\t{}", lbl, p.to_string_lossy());
            send_session_command(&sess.sock_path, &sess.token, &payload)?;
            sess.expires_at = Instant::now() + Duration::from_secs(ADMIN_SESSION_TTL_SECS);
            publish_expires_at(sess.expires_at);
            removed += 1;
        }
        Ok(())
    })?;
    Ok(removed)
}

/// 通过 5 分钟会话级临时管理员通道移除系统级独立插件（仅限 `/Library/{QuickLook,Spotlight,Input Methods}` 白名单直接子项）。
pub fn session_remove_system_extension(path: &Path) -> Result<(), String> {
    validate_system_extension_path(path)?;
    let payload = format!("REMOVE_EXT\t{}", path.to_string_lossy());
    with_active_session(|sess| {
        send_session_command(&sess.sock_path, &sess.token, &payload)?;
        sess.expires_at = Instant::now() + Duration::from_secs(ADMIN_SESSION_TTL_SECS);
        publish_expires_at(sess.expires_at);
        Ok(())
    })
}

/// 通过 5 分钟会话级临时管理员通道只读读取 `sfltool dumpbtm`（免反复弹系统密码/指纹框）。
pub fn session_dump_btm() -> Result<String, String> {
    let mut decoded = String::new();
    with_active_session(|sess| {
        let b64 = send_session_command(&sess.sock_path, &sess.token, "DUMP_BTM")?;
        let raw_bytes = decode_base64(&b64)?;
        decoded = String::from_utf8_lossy(&raw_bytes).to_string();
        sess.expires_at = Instant::now() + Duration::from_secs(ADMIN_SESSION_TTL_SECS);
        publish_expires_at(sess.expires_at);
        Ok(())
    })?;
    Ok(decoded)
}

/// 独立单次管理员密码授权执行 `sfltool resetbtm` 重置系统 BTM 数据库：
/// 该操作属于高破坏性全局重置，严禁复用 5 分钟临时会话，每次均须用户显式输入管理员密码确认。
pub fn session_reset_btm() -> Result<(), String> {
    let apple_script = "do shell script \"/usr/bin/env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin /usr/bin/sfltool resetbtm\" with administrator privileges";
    let out = sanitized_osascript_command()
        .arg("-e")
        .arg(apple_script)
        .output()
        .map_err(|e| format!("无法发起管理员授权：{}", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.contains("User canceled") || stderr.contains("-128") {
            return Err("已取消重置 BTM 数据库".into());
        }
        return Err(if stderr.is_empty() {
            "执行 sfltool resetbtm 失败".into()
        } else {
            stderr
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osascript_real_socket_handshake_auth_and_lock_cleanup() {
        assert_eq!(encode_base64(b"hello"), "aGVsbG8=");
        assert_eq!(encode_base64(b"AppCycle!"), "QXBwQ3ljbGUh");
        let (uid, gid) = current_uid_gid().expect("uid/gid");
        let pid = std::process::id();
        let (session_dir, sock_path, token_path, token) =
            prepare_session_dir(uid).expect("prepare_session_dir");
        assert!(sock_path.as_os_str().as_bytes().len() < MAX_UNIX_SOCK_BYTES);

        // 故意注入 PERL5OPT 恶意开关，验证 env -i + sanitized_osascript_command 完全免疫环境注入
        let apple_script = build_launch_applescript(&session_dir, pid, uid, gid, 60, false);
        let out = sanitized_osascript_command()
            .env("PERL5OPT", "-e")
            .env("PERL5LIB", "/tmp/nonexistent_evil_inc")
            .arg("-e")
            .arg(&apple_script)
            .output()
            .expect("run osascript");
        assert!(
            out.status.success(),
            "osascript failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let mut ready = false;
        for _ in 0..200 {
            if sock_path.exists() && send_session_command(&sock_path, &token, "PING").is_ok() {
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(ready, "helper socket should bind and pass PING handshake");
        // token 文件启动后应已被销毁
        assert!(!token_path.exists());

        // 错误 token 必须被拒绝
        assert!(send_session_command(&sock_path, &"0".repeat(64), "PING").is_err());

        // 非白名单/com.apple 必须被 Perl 端二次拒绝
        assert!(
            send_session_command(
                &sock_path,
                &token,
                "REMOVE\tcom.apple.test\t/Library/LaunchDaemons/com.apple.test.plist"
            )
            .is_err()
        );
        assert!(send_session_command(&sock_path, &token, "REMOVE\tbad\t/tmp/evil.plist").is_err());

        // REMOVE_EXT 必须拒绝非白名单目录、穿越路径、非法后缀与 com.apple.*
        assert!(
            send_session_command(&sock_path, &token, "REMOVE_EXT\t/Applications/Foo.app").is_err()
        );
        assert!(
            send_session_command(
                &sock_path,
                &token,
                "REMOVE_EXT\t/Library/QuickLook/com.apple.test.qlgenerator"
            )
            .is_err()
        );
        assert!(
            send_session_command(&sock_path, &token, "REMOVE_EXT\t/Library/QuickLook/../etc")
                .is_err()
        );
        assert!(
            send_session_command(
                &sock_path,
                &token,
                "REMOVE_EXT\t/Library/QuickLook/bad.plist"
            )
            .is_err()
        );
        // DUMP_BTM 拒绝多余参数；高破坏性 RESET_BTM 已从会话白名单移出必须被拒绝
        assert!(send_session_command(&sock_path, &token, "DUMP_BTM\textra").is_err());
        assert!(send_session_command(&sock_path, &token, "RESET_BTM").is_err());
        assert!(send_session_command(&sock_path, &token, "RESET_BTM\textra").is_err());
        assert_eq!(decode_base64("aGVsbG8=").ok(), Some(b"hello".to_vec()));
        assert!(decode_base64("!!!").is_err());

        // LOCK 后后台守护进程应立即退出并自动清理 socket 与会话目录
        assert!(send_session_command(&sock_path, &token, "LOCK").is_ok());
        for _ in 0..200 {
            if !session_dir.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!sock_path.exists());
        assert!(!session_dir.exists());
    }

    #[test]
    fn non_privileged_helper_expires_after_idle_timeout() {
        let ttl = if std::env::var_os("APPCYCLE_TEST_FULL_TTL").is_some() {
            ADMIN_SESSION_TTL_SECS
        } else {
            1
        };
        let (uid, gid) = current_uid_gid().unwrap();
        let (dir, socket, token_path, token) = prepare_session_dir(uid).unwrap();
        let script = build_launch_applescript(&dir, std::process::id(), uid, gid, ttl, false);
        let start = Instant::now();
        assert!(
            sanitized_osascript_command()
                .arg("-e")
                .arg(script)
                .status()
                .unwrap()
                .success()
        );
        while !socket.exists() && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(send_session_command(&socket, &token, "PING").is_ok());
        assert!(!token_path.exists());
        while dir.exists() && start.elapsed() < Duration::from_secs(ttl + 3) {
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(start.elapsed() >= Duration::from_millis(ttl.saturating_mul(800)));
        assert!(!socket.exists() && !dir.exists());
    }

    #[test]
    fn ensure_private_dir_rejects_symlink_without_chmod() {
        let (uid, _) = current_uid_gid().expect("uid");
        let tmp =
            std::env::temp_dir().join(format!("appcycle_symlink_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let real_target = tmp.join("real_target");
        let link_path = tmp.join("ac_r_link");
        std::fs::create_dir_all(&real_target).expect("mkdir target");
        std::fs::set_permissions(&real_target, std::fs::Permissions::from_mode(0o755))
            .expect("chmod 755");
        std::os::unix::fs::symlink(&real_target, &link_path).expect("symlink");

        assert!(ensure_private_dir_0700(&link_path, uid).is_err());
        let target_mode = std::fs::metadata(&real_target).expect("meta").mode() & 0o777;
        assert_eq!(
            target_mode, 0o755,
            "symlink target mode must remain untouched"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn remaining_secs_is_lock_free_while_session_mutex_held() {
        let _guard = session_slot().lock().expect("hold mutex");
        publish_expires_at(Instant::now() + Duration::from_secs(120));
        let rem = admin_session_remaining_secs();
        assert!(rem.is_some() && rem.unwrap_or(0) > 0);
        clear_expires_at();
        assert_eq!(admin_session_remaining_secs(), None);
    }
}
