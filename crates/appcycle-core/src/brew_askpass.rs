use std::fs::{DirBuilder, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::admin_session::{current_uid_gid, generate_random_hex_token, runtime_root_dir};
use crate::fs_utils::{encode_base64, escape_applescript_string};
use crate::unix_peer::{is_pid_in_ancestor_tree, unix_peer_pid, unix_peer_uid};

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(not(target_os = "macos"))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

const PAM_DIR_PATH: &str = "/private/etc/pam.d";
const SUDO_LOCAL_PATH: &str = "/private/etc/pam.d/sudo_local";
const SUDO_LOCAL_TEMPLATE_PATH: &str = "/private/etc/pam.d/sudo_local.template";
const PAM_TID_ACTIVE_LINE: &str = "auth       sufficient     pam_tid.so";
const PAM_TID_COMMENTED_LINE: &str = "#auth       sufficient     pam_tid.so";

static ASKPASS_REQ_SEQ: AtomicU64 = AtomicU64::new(1);

/// 向 GUI 主窗口发起的管理员密码输入请求上下文。
#[derive(Clone, Debug)]
pub struct AskpassPromptRequest {
    pub req_id: u64,
    pub action_label: String,
    pub attempt: u8,
}

pub type GuiAskpassHandler = Arc<dyn Fn(AskpassPromptRequest) -> Option<String> + Send + Sync>;
pub type GuiAskpassCancelHandler = Arc<dyn Fn(u64) + Send + Sync>;

fn handler_slot() -> &'static Mutex<Option<GuiAskpassHandler>> {
    static SLOT: OnceLock<Mutex<Option<GuiAskpassHandler>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn cancel_handler_slot() -> &'static Mutex<Option<GuiAskpassCancelHandler>> {
    static SLOT: OnceLock<Mutex<Option<GuiAskpassCancelHandler>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// 注册 GPUI 主界面的原生密码授权弹窗处理器（未注册时自动回退系统带 AppCycle 图标弹窗）。
pub fn register_gui_askpass_handler(handler: GuiAskpassHandler) {
    if let Ok(mut slot) = handler_slot().lock() {
        *slot = Some(handler);
    }
}

/// 注册 GPUI 主界面密码弹窗的超时/Guard 销毁联动关闭钩子。
pub fn register_gui_askpass_cancel_handler(handler: GuiAskpassCancelHandler) {
    if let Ok(mut slot) = cancel_handler_slot().lock() {
        *slot = Some(handler);
    }
}

pub(crate) fn notify_gui_askpass_cancel(req_id: u64) {
    if req_id != 0
        && let Some(cb) = cancel_handler_slot().lock().ok().and_then(|g| g.clone())
    {
        cb(req_id);
    }
}

/// 统一提炼 `sudo` 取消授权或密码错误文案，避免被后续清理日志（如 `Purging files...`）掩盖。
pub fn classify_sudo_auth_failure(stderr: &str) -> Option<&'static str> {
    let low = stderr.to_ascii_lowercase();
    if low.contains("incorrect password") || low.contains("sorry, try again") {
        return Some(crate::i18n::pick(
            "管理员密码验证未通过，请重试",
            "Administrator password verification failed; please try again",
        ));
    }
    if low.contains("a password is required")
        || low.contains("no password was provided")
        || low.contains("a terminal is required")
        || low.contains("user canceled")
        || low.contains("(-128)")
    {
        return Some(crate::i18n::pick(
            "已取消管理员授权",
            "Administrator authorization canceled",
        ));
    }
    None
}

const PERL_WRITE_SUDO_LOCAL: &str = r#"
use strict;
use warnings;
use Fcntl qw(O_WRONLY O_CREAT O_EXCL O_NOFOLLOW);
use File::Temp qw(mktemp);
use MIME::Base64;

my $b64 = shift @ARGV;
my @dst = lstat('/private/etc/pam.d');
die "pam.d unsafe" unless (@dst && !-l _ && -d _ && $dst[4] == 0 && (($dst[2] & 0022) == 0));
my @fst = lstat('/private/etc/pam.d/sudo_local');
die "symlink blocked" if (@fst && (-l _ || !-f _));

my $data = decode_base64($b64);
die "invalid content" unless (defined($data) && length($data) >= 16 && length($data) <= 65536 && index($data, "\0") < 0);

my $tmp = mktemp('/private/etc/pam.d/.sudo_local.appcycle.XXXXXXXX');
sysopen(my $fh, $tmp, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0444) or die "open: $!";
chown(0, 0, $fh) or do { close($fh); unlink($tmp); die "chown: $!"; };
chmod(0444, $fh) or do { close($fh); unlink($tmp); die "chmod: $!"; };
my $w = syswrite($fh, $data);
if (!defined($w) || $w != length($data)) { close($fh); unlink($tmp); die "short write"; }
close($fh) or do { unlink($tmp); die "close: $!"; };
rename($tmp, '/private/etc/pam.d/sudo_local') or do { unlink($tmp); die "rename: $!"; };
"#;

/// 使用 `write_volatile` + 编译器屏障原地覆写整个 `0..capacity()` 堆缓冲区并清空敏感字符串。
pub fn zeroize_secret(secret: &mut String) {
    let cap = secret.capacity();
    if cap == 0 {
        return;
    }
    secret.clear();
    while secret.len() < cap {
        secret.push('\0');
    }
    // SAFETY: `secret` 此时由 ASCII `0` 填充，按字节 `write_volatile` 写入 `0u8` 始终保持合法 UTF-8 不变量。
    unsafe {
        let bytes = secret.as_bytes_mut();
        for b in bytes.iter_mut() {
            std::ptr::write_volatile(b, 0u8);
        }
    }
    std::sync::atomic::compiler_fence(Ordering::SeqCst);
    secret.clear();
}

/// 原地挥发性清零任意字节缓冲区。
pub fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe {
            std::ptr::write_volatile(b, 0u8);
        }
    }
    std::sync::atomic::compiler_fence(Ordering::SeqCst);
}

fn is_pam_tid_module_token(tok: &str) -> bool {
    tok == "pam_tid.so"
        || tok == "pam_tid.so.2"
        || tok.ends_with("/pam_tid.so")
        || tok.ends_with("/pam_tid.so.2")
}

fn is_pam_tid_tokens(line: &str) -> bool {
    let no_comment = line.split('#').next().unwrap_or("");
    let cols: Vec<&str> = no_comment.split_whitespace().collect();
    cols.len() >= 3
        && cols[0] == "auth"
        && cols[1] == "sufficient"
        && is_pam_tid_module_token(cols[2])
}

fn is_commented_pam_tid_line(line: &str) -> bool {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix('#') {
        let cols: Vec<&str> = rest.split_whitespace().collect();
        return cols.len() >= 3
            && cols[0] == "auth"
            && cols[1] == "sufficient"
            && is_pam_tid_module_token(cols[2]);
    }
    false
}

fn is_pam_reattach_active_line(line: &str) -> bool {
    let no_comment = line.split('#').next().unwrap_or("").trim();
    !no_comment.is_empty() && no_comment.contains("pam_reattach.so")
}

/// 纯函数：解析 `/etc/pam.d/sudo_local` 内容是否已启用 `auth sufficient pam_tid.so`。
pub fn parse_sudo_local_touch_id(content: &str) -> bool {
    content.lines().any(is_pam_tid_tokens)
}

fn read_pam_file_nofollow(path: &Path) -> Result<String, std::io::Error> {
    use std::io::Read as _;
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > 65_536 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "pam file symlink or oversized",
        ));
    }
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .open(path)?;
    let mut out = String::new();
    f.take(65_537).read_to_string(&mut out)?;
    if out.len() > 65_536 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "pam file oversized",
        ));
    }
    Ok(out)
}

/// 检测本机 macOS 是否已在 `/etc/pam.d/sudo_local` 开启 `sudo` Touch ID 指纹认证。
pub fn is_sudo_touch_id_enabled() -> bool {
    read_pam_file_nofollow(Path::new(SUDO_LOCAL_PATH))
        .map(|s| parse_sudo_local_touch_id(&s))
        .unwrap_or(false)
}

/// 纯函数：基于现有 `sudo_local`（或官方模板）幂等开启或关闭 `pam_tid.so`，
/// 完整保留用户其他自定义 PAM 规则，且确保 `pam_reattach.so` 始终先于 `pam_tid.so`（兼容 `tmux`/`screen`）。
pub fn build_updated_sudo_local(existing: Option<&str>, enable: bool) -> String {
    let base = existing.unwrap_or(
        "# sudo_local: local config file which survives system update and is included for sudo\n\
         # uncomment following line to enable Touch ID for sudo\n\
         #auth       sufficient     pam_tid.so\n",
    );

    if enable {
        if parse_sudo_local_touch_id(base) {
            let mut s = base.to_string();
            if !s.ends_with('\n') {
                s.push('\n');
            }
            return s;
        }
        let mut out_lines: Vec<String> = Vec::new();
        let mut replaced = false;
        for line in base.lines() {
            if !replaced && is_commented_pam_tid_line(line) {
                out_lines.push(PAM_TID_ACTIVE_LINE.to_string());
                replaced = true;
            } else {
                out_lines.push(line.to_string());
            }
        }
        if !replaced {
            let insert_idx = out_lines
                .iter()
                .position(|l| {
                    let t = l.trim();
                    !t.is_empty() && !t.starts_with('#') && !is_pam_reattach_active_line(t)
                })
                .unwrap_or(out_lines.len());
            out_lines.insert(insert_idx, PAM_TID_ACTIVE_LINE.to_string());
        }
        let mut res = out_lines.join("\n");
        res.push('\n');
        res
    } else {
        let mut out_lines: Vec<String> = Vec::new();
        for line in base.lines() {
            if is_pam_tid_tokens(line) {
                out_lines.push(PAM_TID_COMMENTED_LINE.to_string());
            } else {
                out_lines.push(line.to_string());
            }
        }
        let mut res = out_lines.join("\n");
        res.push('\n');
        res
    }
}

/// 统一通过 `/usr/bin/sudo` 执行受控特权命令：
/// - 注意 macOS `/usr/lib/pam/pam_tid.so.2` 在 `sudo -A`（`askpass-enabled`）下会输出 `sudo askpass mode, not showing UI` 并跳过指纹，
///   因此当启用了 `sudo_local` Touch ID 时第 1 次调用不附带 `-A` 以直接唤起原生指纹框；未通过时再以 `-A` 滑出 AppCycle 原生授权框。
pub(crate) fn run_sudo_privileged_command(
    action_label: &str,
    force_fresh_ticket: bool,
    argv: &[&str],
) -> Result<std::process::Output, String> {
    let exec_once = |use_askpass: bool| -> Result<std::process::Output, String> {
        let askpass = if use_askpass {
            Some(
                prepare_brew_askpass(action_label)
                    .ok_or_else(crate::i18n_verify::askpass_no_channel)?,
            )
        } else {
            None
        };
        let mut cmd = Command::new("/usr/bin/sudo");
        if force_fresh_ticket {
            cmd.arg("-k");
        }
        if let Some(ref g) = askpass {
            cmd.arg("-A").env("SUDO_ASKPASS", &g.script_path);
        } else {
            cmd.env_remove("SUDO_ASKPASS");
        }
        cmd.arg("--")
            .args(argv)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(crate::i18n_verify::askpass_sudo_err)
    };

    let touch_id_active = is_sudo_touch_id_enabled();
    let mut out = exec_once(!touch_id_active)?;
    if !out.status.success() && touch_id_active {
        let se_low = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
        if se_low.contains("terminal is required") || se_low.contains("password is required") {
            out = exec_once(true)?;
        }
    }
    Ok(out)
}

/// 一键开启或关闭 macOS 官方 `/private/etc/pam.d/sudo_local` Touch ID 指纹授权（原子写入 `0444 root:wheel`，强制独立确认）。
pub fn set_sudo_touch_id_enabled(enable: bool) -> Result<String, String> {
    if !Path::new("/usr/lib/pam/pam_tid.so.2").exists() {
        return Err(crate::i18n_err::askpass_no_pam_tid().into());
    }
    let pam_dir = Path::new(PAM_DIR_PATH);
    let dir_meta = std::fs::symlink_metadata(pam_dir).map_err(|e| {
        crate::i18n_err::err_cn_colon(
            "无法访问 /private/etc/pam.d",
            "Unable to access /private/etc/pam.d",
            e,
        )
    })?;
    if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
        return Err(crate::i18n_err::askpass_pam_dir_bad().into());
    }
    let target = Path::new(SUDO_LOCAL_PATH);
    let existing = match std::fs::symlink_metadata(target) {
        Ok(m) => {
            if m.file_type().is_symlink() || !m.is_file() || m.len() > 65_536 {
                return Err(crate::i18n_err::askpass_sudo_local_bad().into());
            }
            Some(
                read_pam_file_nofollow(target)
                    .map_err(crate::i18n_err::askpass_read_existing_failed)?,
            )
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            read_pam_file_nofollow(Path::new(SUDO_LOCAL_TEMPLATE_PATH)).ok()
        }
        Err(e) => {
            return Err(crate::i18n_err::err_cn_colon(
                "读取 /private/etc/pam.d/sudo_local 失败",
                "Failed to read /private/etc/pam.d/sudo_local",
                e,
            ));
        }
    };

    if existing
        .as_deref()
        .is_some_and(|s| parse_sudo_local_touch_id(s) == enable)
    {
        return Ok(crate::i18n_err::askpass_already_state(enable).into());
    }

    let updated = build_updated_sudo_local(existing.as_deref(), enable);
    if parse_sudo_local_touch_id(&updated) != enable || updated.contains('\0') {
        return Err(crate::i18n_err::askpass_validation_failed().into());
    }
    let script_b64 = encode_base64(PERL_WRITE_SUDO_LOCAL.as_bytes());
    let payload_b64 = encode_base64(updated.as_bytes());
    let action_desc = crate::i18n_err::askpass_action_desc(enable);

    let out = run_sudo_privileged_command(
        action_desc,
        true,
        &[
            "/usr/bin/env",
            "-i",
            "PATH=/usr/bin:/bin:/usr/sbin:/sbin",
            "/usr/bin/perl",
            "-MMIME::Base64",
            "-e",
            "my $c=decode_base64(shift @ARGV); eval $c; die $@ if $@;",
            &script_b64,
            &payload_b64,
        ],
    )?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if let Some(auth_err) = classify_sudo_auth_failure(&stderr) {
            return Err(auth_err.to_string());
        }
        let low = stderr.to_ascii_lowercase();
        if low.contains("operation not permitted") {
            return Err(crate::i18n_err::askpass_tcc_blocked().into());
        }
        return Err(if stderr.is_empty() {
            crate::i18n::pick(
                "更新 /private/etc/pam.d/sudo_local 失败",
                "Failed to update /private/etc/pam.d/sudo_local",
            )
            .into()
        } else {
            crate::i18n_err::err_cn_colon(
                "更新 sudo Touch ID 配置失败",
                "Failed to update sudo Touch ID configuration",
                stderr,
            )
        });
    }

    Ok(crate::i18n_err::askpass_done(enable).into())
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.as_bytes().iter().zip(b.as_bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// RAII `SUDO_ASKPASS` 守卫：优先通过本地 `0700` Unix Socket 唤起 GPUI 原生授权模态框，离开作用域即销毁并联动收起弹窗。
pub(crate) struct BrewAskpassGuard {
    dir: PathBuf,
    sock_path: Option<PathBuf>,
    stop: Arc<AtomicBool>,
    active_req_id: Arc<AtomicU64>,
    pub(crate) script_path: PathBuf,
}

impl Drop for BrewAskpassGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let pending_id = self.active_req_id.swap(0, Ordering::AcqRel);
        notify_gui_askpass_cancel(pending_id);
        if let Some(ref sock) = self.sock_path {
            let _ = UnixStream::connect(sock);
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn write_executable_0700(path: &Path, content: &str) -> Result<(), String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .mode(0o700)
        .open(path)
        .and_then(|mut f| {
            f.write_all(content.as_bytes())?;
            f.sync_all()
        })
        .map_err(|e| {
            crate::i18n_err::err_cn_colon(
                "写入 askpass 脚本失败",
                "Failed to write askpass script",
                e,
            )
        })
}

pub(crate) fn prepare_brew_askpass(action_label: &str) -> Option<BrewAskpassGuard> {
    let gui_handler = handler_slot().lock().ok().and_then(|g| g.clone());
    if let Some(handler) = gui_handler
        && let Some(guard) = prepare_socket_askpass(action_label, handler)
    {
        return Some(guard);
    }
    prepare_fallback_osascript_askpass(action_label)
}

fn prepare_socket_askpass(
    action_label: &str,
    handler: GuiAskpassHandler,
) -> Option<BrewAskpassGuard> {
    let (uid, _) = current_uid_gid().ok()?;
    let root = runtime_root_dir(uid).ok()?;
    let pid = std::process::id();
    let token = generate_random_hex_token().ok()?;
    let rand_suffix = &token[..16];
    let dir = root.join(format!("ap_{}_{}", pid, rand_suffix));
    DirBuilder::new().mode(0o700).create(&dir).ok()?;

    let sock_path = dir.join("s.sock");
    let sock_str = sock_path.to_str()?.to_string();
    if sock_str.len() >= 100
        || sock_str
            .bytes()
            .any(|b| matches!(b, 0 | b'\'' | b'"' | b'\n' | b'\r' | b'\\'))
    {
        let _ = std::fs::remove_dir_all(&dir);
        return None;
    }

    let auth_token = match generate_random_hex_token() {
        Ok(t) => t,
        Err(_) => {
            let _ = std::fs::remove_dir_all(&dir);
            return None;
        }
    };
    let listener = match UnixListener::bind(&sock_path) {
        Ok(l) => l,
        Err(_) => {
            let _ = std::fs::remove_dir_all(&dir);
            return None;
        }
    };
    let _ = std::fs::set_permissions(&sock_path, std::fs::Permissions::from_mode(0o600));

    let script_path = dir.join("askpass.sh");
    let perl_client = format!(
        "#!/bin/sh\n\
unset DYLD_INSERT_LIBRARIES DYLD_LIBRARY_PATH DYLD_FRAMEWORK_PATH PERL5OPT PERL5LIB PERLLIB PERL5DB PERL5SHELL PERL_UNICODE PERL_HASH_SEED ENV BASH_ENV\n\
PATH=/usr/bin:/bin\n\
export PATH\n\
exec /usr/bin/perl -MIO::Socket::UNIX -MMIME::Base64 -e '\
my ($sp, $tok) = @ARGV;\
my $s = IO::Socket::UNIX->new(Type => SOCK_STREAM(), Peer => $sp) or exit 1;\
print $s \"AUTH $tok\\n\";\
$s->flush();\
my $line = <$s>;\
exit 1 unless defined($line);\
chomp($line);\
if ($line =~ /^OK\\s+([A-Za-z0-9+\\/=]+)\\z/) {{\
  my $pw = decode_base64($1);\
  $line =~ s/./\\0/gs;\
  print STDOUT $pw, \"\\n\";\
  $pw =~ s/./\\0/gs;\
  exit 0;\
}}\
exit 1;\
' '{}' '{}' 2>/dev/null\n",
        sock_str, auth_token
    );

    if write_executable_0700(&script_path, &perl_client).is_err() {
        let _ = std::fs::remove_dir_all(&dir);
        return None;
    }

    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = stop.clone();
    let active_req_id = Arc::new(AtomicU64::new(0));
    let active_req_bg = active_req_id.clone();
    let label = action_label.to_string();
    let expected_auth = format!("AUTH {}", auth_token);

    std::thread::spawn(move || {
        let mut attempt: u8 = 0;
        let mut bad_auths: u8 = 0;
        for stream_res in listener.incoming() {
            if stop_bg.load(Ordering::Acquire) {
                break;
            }
            let Ok(mut stream) = stream_res else {
                break;
            };
            if stop_bg.load(Ordering::Acquire) {
                break;
            }
            // 内核级对端身份与进程树校验：非本进程树无关连接直接丢弃，不消耗合法会话的 `bad_auths` 熔断额度（防同 UID 本地 DoS）
            let peer_uid_ok = unix_peer_uid(&stream).is_some_and(|u| u == uid || u == 0);
            let peer_tree_ok =
                unix_peer_pid(&stream).is_some_and(|p| is_pid_in_ancestor_tree(p, pid));
            if !peer_uid_ok || !peer_tree_ok {
                continue;
            }

            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

            let mut auth_line = String::new();
            {
                use std::io::Read as _;
                let mut reader = BufReader::new(&stream).take(128);
                if reader.read_line(&mut auth_line).is_err() || !auth_line.ends_with('\n') {
                    bad_auths = bad_auths.saturating_add(1);
                    if bad_auths >= 3 {
                        break;
                    }
                    continue;
                }
            }
            let trimmed_auth = auth_line.trim_end_matches(['\r', '\n']);
            if !constant_time_str_eq(trimmed_auth, &expected_auth) {
                zeroize_secret(&mut auth_line);
                bad_auths = bad_auths.saturating_add(1);
                let _ = stream.write_all(b"ERR\n");
                if bad_auths >= 3 {
                    break;
                }
                continue;
            }
            zeroize_secret(&mut auth_line);

            attempt = attempt.saturating_add(1);
            if attempt > 3 {
                let _ = stream.write_all(b"CANCEL\n");
                break;
            }
            let req_id = ASKPASS_REQ_SEQ.fetch_add(1, Ordering::Relaxed);
            active_req_bg.store(req_id, Ordering::Release);
            let resp = handler(AskpassPromptRequest {
                req_id,
                action_label: label.clone(),
                attempt,
            });
            active_req_bg
                .compare_exchange(req_id, 0, Ordering::AcqRel, Ordering::Relaxed)
                .ok();
            if stop_bg.load(Ordering::Acquire) {
                if let Some(mut pw) = resp {
                    zeroize_secret(&mut pw);
                }
                break;
            }
            match resp {
                Some(mut pw) => {
                    let mut b64 = encode_base64(pw.as_bytes());
                    zeroize_secret(&mut pw);
                    let mut wire = format!("OK {}\n", b64);
                    zeroize_secret(&mut b64);
                    let _ = stream.write_all(wire.as_bytes());
                    zeroize_secret(&mut wire);
                    let _ = stream.flush();
                }
                None => {
                    let _ = stream.write_all(b"CANCEL\n");
                    let _ = stream.flush();
                    break;
                }
            }
        }
    });

    Some(BrewAskpassGuard {
        dir,
        sock_path: Some(sock_path),
        stop,
        active_req_id,
        script_path,
    })
}

fn prepare_fallback_osascript_askpass(action_label: &str) -> Option<BrewAskpassGuard> {
    let dir = crate::update_verify::create_secure_temp_dir("appcycle-askpass").ok()?;
    let script_path = dir.join("askpass.sh");
    let icon_clause = if Path::new("/Applications/AppCycle.app/Contents/Resources/AppCycle.icns")
        .is_file()
    {
        "with icon file POSIX file \"/Applications/AppCycle.app/Contents/Resources/AppCycle.icns\""
    } else {
        "with icon note"
    };
    let safe_action: String = escape_applescript_string(action_label)
        .replace('\'', "")
        .chars()
        .take(80)
        .collect();
    let prompt_label = if safe_action.trim().is_empty() {
        crate::i18n::pick("执行管理员特权操作", "perform an administrator task").to_string()
    } else {
        safe_action
    };
    let dialog_line = crate::i18n_ops::askpass_applescript_dialog(&prompt_label, icon_clause);
    let script = format!(
        "#!/bin/sh\n\
unset DYLD_INSERT_LIBRARIES DYLD_LIBRARY_PATH DYLD_FRAMEWORK_PATH ENV BASH_ENV\n\
PATH=/usr/bin:/bin\n\
export PATH\n\
exec /usr/bin/osascript \\\n\
  -e '{}' \\\n\
  -e 'text returned of result' 2>/dev/null\n",
        dialog_line
    );
    if write_executable_0700(&script_path, &script).is_err() {
        let _ = std::fs::remove_dir_all(&dir);
        return None;
    }
    Some(BrewAskpassGuard {
        dir,
        sock_path: None,
        stop: Arc::new(AtomicBool::new(false)),
        active_req_id: Arc::new(AtomicU64::new(0)),
        script_path,
    })
}

pub(crate) fn apply_brew_sudo_askpass(cmd: &mut Command, guard: Option<&BrewAskpassGuard>) {
    if let Some(g) = guard {
        cmd.env("SUDO_ASKPASS", &g.script_path);
    } else {
        cmd.env_remove("SUDO_ASKPASS");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_updates_sudo_local_idempotently_preserving_custom_rules_and_reattach_order() {
        let template = "# sudo_local: local config\n# uncomment following line\n#auth       sufficient     pam_tid.so\n";
        assert!(!parse_sudo_local_touch_id(template));
        assert!(parse_sudo_local_touch_id(
            "auth sufficient /usr/lib/pam/pam_tid.so.2\n"
        ));

        let enabled = build_updated_sudo_local(Some(template), true);
        assert!(parse_sudo_local_touch_id(&enabled));
        assert_eq!(build_updated_sudo_local(Some(&enabled), true), enabled);

        let disabled = build_updated_sudo_local(Some(&enabled), false);
        assert!(!parse_sudo_local_touch_id(&disabled));

        let with_reattach = "# header\nauth optional pam_reattach.so\nauth required pam_deny.so\n";
        let en2 = build_updated_sudo_local(Some(with_reattach), true);
        assert!(parse_sudo_local_touch_id(&en2));
        let idx_reattach = en2.find("pam_reattach.so").expect("reattach present");
        let idx_tid = en2.find("pam_tid.so").expect("tid present");
        let idx_deny = en2.find("pam_deny.so").expect("deny present");
        assert!(
            idx_reattach < idx_tid && idx_tid < idx_deny,
            "pam_reattach.so must execute before pam_tid.so: {}",
            en2
        );
    }

    #[test]
    fn socket_askpass_roundtrip_delivers_secret_and_rejects_cancel_or_bad_token() {
        let handler: GuiAskpassHandler = Arc::new(|req| {
            assert_eq!(req.action_label, "升级 adguard");
            assert!(req.req_id >= 1);
            if req.attempt == 1 {
                Some("S3cr3t!Pass#2026".to_string())
            } else {
                None
            }
        });
        let guard = prepare_socket_askpass("升级 adguard", handler).expect("socket askpass");
        let dir_copy = guard.dir.clone();
        let sock_copy = guard.sock_path.clone().unwrap();

        // 错误 AUTH token 不得触发 handler 或泄露任何凭据
        {
            let mut rogue = UnixStream::connect(&sock_copy).unwrap();
            rogue.write_all(b"AUTH deadbeef\n").unwrap();
            let mut resp = String::new();
            BufReader::new(&rogue).read_line(&mut resp).unwrap();
            assert_eq!(resp, "ERR\n");
        }

        let out1 = Command::new(&guard.script_path).output().unwrap();
        assert!(out1.status.success());
        assert_eq!(String::from_utf8_lossy(&out1.stdout), "S3cr3t!Pass#2026\n");

        let out2 = Command::new(&guard.script_path).output().unwrap();
        assert!(!out2.status.success());
        assert!(out2.stdout.is_empty());

        drop(guard);
        assert!(!dir_copy.exists());
    }

    #[test]
    fn perl_sudo_local_writer_compiles_cleanly_under_sh_and_zeroize_wipes_full_capacity() {
        let script_b64 = encode_base64(PERL_WRITE_SUDO_LOCAL.as_bytes());
        let shell_check = format!(
            "/usr/bin/env -i PATH=/usr/bin:/bin /usr/bin/perl -MMIME::Base64 -e 'my $c=decode_base64(shift @ARGV); open(my $fh, \"|-\", \"/usr/bin/perl\", \"-c\") or exit 1; print $fh $c; close($fh) or exit 1;' '{}'",
            script_b64
        );
        let out = Command::new("/bin/sh")
            .args(["-c", &shell_check])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "perl syntax check failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let mut s = String::with_capacity(32);
        s.push_str("LongSecretPassword123456");
        s.truncate(4);
        assert!(s.capacity() >= 24);
        zeroize_secret(&mut s);
        assert!(s.is_empty());
    }
}
