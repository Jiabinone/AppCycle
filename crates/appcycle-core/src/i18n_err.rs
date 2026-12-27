//! 核心领域错误文案（Ticket 06B）。

use std::fmt::Display;

use crate::i18n::{Locale, current_locale, pick};

/// 通用半角冒号错误拼接：`"{zh}: {detail}"` / `"{en}: {detail}"`。
pub(crate) fn err_colon(zh: &'static str, en: &'static str, detail: impl Display) -> String {
    format!("{}: {}", pick(zh, en), detail)
}

/// 通用全角/半角冒号错误拼接：中文 `"{zh}：{detail}"`，英文 `"{en}: {detail}"`。
pub(crate) fn err_cn_colon(zh: &'static str, en: &'static str, detail: impl Display) -> String {
    match current_locale() {
        Locale::ZhHans => format!("{}：{}", zh, detail),
        Locale::En => format!("{}: {}", en, detail),
    }
}

pub(crate) fn admin_verify_dir_failed(path: impl Display, err: impl Display) -> String {
    match current_locale() {
        Locale::ZhHans => format!("无法校验目录 {}：{}", path, err),
        Locale::En => format!("Unable to verify directory {}: {}", path, err),
    }
}

pub(crate) fn admin_verify_runtime_dir_failed(path: impl Display, err: impl Display) -> String {
    match current_locale() {
        Locale::ZhHans => format!("无法校验运行时目录 {}：{}", path, err),
        Locale::En => format!("Unable to verify runtime directory {}: {}", path, err),
    }
}

pub(crate) fn admin_unix_sock_too_long(len: usize) -> String {
    match current_locale() {
        Locale::ZhHans => format!("Unix Socket 路径超过 macOS sun_path 上限（{} 字节）", len),
        Locale::En => format!(
            "Unix socket path exceeds macOS sun_path limit ({} bytes)",
            len
        ),
    }
}

pub(crate) fn rollback_bundle_id_mismatch(actual: &str, expected: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("快照 Bundle ID ({actual}) 与预期 ({expected}) 不一致"),
        Locale::En => format!("Snapshot Bundle ID ({actual}) does not match expected ({expected})"),
    }
}

pub(crate) fn rollback_codesign_failed(detail: &str) -> String {
    if detail.is_empty() {
        pick(
            "快照代码签名校验未通过",
            "Snapshot code signature verification failed",
        )
        .into()
    } else {
        match current_locale() {
            Locale::ZhHans => format!("快照代码签名校验未通过（{detail}）"),
            Locale::En => format!("Snapshot code signature verification failed ({detail})"),
        }
    }
}

pub(crate) fn rollback_target_bid_mismatch(target: &str, snap: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "目标应用 Bundle ID ({}) 与快照 ({}) 不一致，已拒绝覆盖",
            target, snap
        ),
        Locale::En => format!(
            "Target app Bundle ID ({}) does not match snapshot ({}); overwrite denied",
            target, snap
        ),
    }
}

pub(crate) fn proc_unsupported_sig(sig: i32) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已拦截：不支持的进程控制信号 ({})", sig),
        Locale::En => format!("Blocked: unsupported process signal ({})", sig),
    }
}

pub(crate) fn proc_invalid_pid(pid: u32) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已拦截：无效 PID {}（超出正有符号整数范围）", pid),
        Locale::En => format!("Blocked: invalid PID {} (out of signed integer range)", pid),
    }
}

pub(crate) fn proc_self_or_root(pid: u32) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "已拦截：禁止向系统根进程、父进程或 AppCycle 自身 (PID {}) 发送信号",
            pid
        ),
        Locale::En => format!(
            "Blocked: cannot send signal to root, parent, or AppCycle itself (PID {})",
            pid
        ),
    }
}

pub(crate) fn proc_protected(name: &str, pid: u32) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已拦截：{} (PID {}) 属于系统核心受保护进程", name, pid),
        Locale::En => format!(
            "Blocked: {} (PID {}) is a core protected system process",
            name, pid
        ),
    }
}

pub(crate) fn proc_identity_unverified(pid: u32) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "已安全中止：无法核实 PID {} 的内核实时身份（权限不足或状态异常）",
            pid
        ),
        Locale::En => format!(
            "Aborted safely: unable to verify live kernel identity for PID {} (permission denied or invalid state)",
            pid
        ),
    }
}

pub(crate) fn proc_other_user(name: &str, pid: u32, uid: u32) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "已拦截：{} (PID {}) 属于其他系统用户 (UID {})，禁止跨用户发送信号",
            name, pid, uid
        ),
        Locale::En => format!(
            "Blocked: {} (PID {}) belongs to another user (UID {}); cross-user signaling denied",
            name, pid, uid
        ),
    }
}

pub(crate) fn proc_input_method_freeze(name: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "已拦截：{} 属于输入法进程，冻结会导致全局键盘输入卡死（请改用退出或重启释放）",
            name
        ),
        Locale::En => format!(
            "Blocked: {} is an input method process; freezing it would lock keyboard input globally (use Quit or Restart instead)",
            name
        ),
    }
}

pub(crate) fn proc_pid_reused(pid: u32, live_name: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "目标进程已退出或 PID {} 已被新进程 ({}) 复用，已安全中止信号发送",
            pid, live_name
        ),
        Locale::En => format!(
            "Target process exited or PID {} was reused by ({}); signal aborted safely",
            pid, live_name
        ),
    }
}

pub(crate) fn proc_perm_denied(name: &str, pid: u32) -> String {
    match current_locale() {
        Locale::ZhHans => format!("权限不足：无法向 {} (PID {}) 发送信号", name, pid),
        Locale::En => format!(
            "Permission denied: unable to send signal to {} (PID {})",
            name, pid
        ),
    }
}

pub(crate) fn proc_signal_failed(name: &str, pid: u32, errno: i32) -> String {
    match current_locale() {
        Locale::ZhHans => format!("向 {} (PID {}) 发送信号失败 (errno={})", name, pid, errno),
        Locale::En => format!(
            "Failed to send signal to {} (PID {}) (errno={})",
            name, pid, errno
        ),
    }
}

pub(crate) fn brew_install_cask_failed(token: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("brew install --cask {} 失败", token),
        Locale::En => format!("brew install --cask {} failed", token),
    }
}

pub(crate) fn toolchain_not_found(tool: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("未找到 {}", tool),
        Locale::En => format!("{} not found", tool),
    }
}

pub(crate) fn toolchain_nvm_npm_missing(node_ver: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("未找到 NVM {} 下的 npm", node_ver),
        Locale::En => format!("npm not found under NVM {}", node_ver),
    }
}

pub(crate) fn toolchain_exec_upgrade_failed(manager: &str, err: impl Display) -> String {
    match current_locale() {
        Locale::ZhHans => format!("执行 {} 升级失败：{}", manager, err),
        Locale::En => format!("Failed to run {} upgrade: {}", manager, err),
    }
}

pub(crate) fn toolchain_upgrade_failed(label: &str, msg: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("升级 {} 失败：{}", label, msg),
        Locale::En => format!("Failed to upgrade {}: {}", label, msg),
    }
}

pub(crate) fn discover_brew_install_failed(id: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("brew install {} 失败", id),
        Locale::En => format!("brew install {} failed", id),
    }
}

pub(crate) fn brew_upgrade_failed_log(pkg: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("{} 升级失败，可点击左下角「日志」查看完整输出", pkg),
        Locale::En => format!(
            "{} upgrade failed; open Logs in the bottom-left for full output",
            pkg
        ),
    }
}

pub(crate) fn sparkle_snapshot_failed(name: &str, err: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("{name} 快照失败，{err}"),
        Locale::En => format!("{name} snapshot failed: {err}"),
    }
}

pub(crate) fn sparkle_snapshot_stopped(msg: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("{msg}。更新已停止"),
        Locale::En => format!("{msg}. Update stopped"),
    }
}

pub(crate) fn sparkle_pkg_too_large(size_str: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("更新包体积（{}）超过安全下载上限，已中止下载", size_str),
        Locale::En => format!(
            "Update package size ({}) exceeds safe download limit; download aborted",
            size_str
        ),
    }
}

pub(crate) fn sparkle_downgrade_blocked(new_ver: &str, old_ver: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "新版版本号 ({}) 不高于当前本地版本 ({})，已中止可能的降级替换",
            new_ver, old_ver
        ),
        Locale::En => format!(
            "New version ({}) is not newer than installed version ({}); downgrade aborted",
            new_ver, old_ver
        ),
    }
}

pub(crate) fn verify_team_mismatch(new_team: &str, old_team: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "新版开发者 Team ID ({}) 与旧版 ({}) 不一致，已安全中止替换",
            new_team, old_team
        ),
        Locale::En => format!(
            "New developer Team ID ({}) does not match existing ({}); replacement aborted safely",
            new_team, old_team
        ),
    }
}

pub(crate) fn verify_new_team_missing(old_team: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "新版应用缺少开发者 Team ID（旧版为 {}），无法确认来源一致，已安全中止替换",
            old_team
        ),
        Locale::En => format!(
            "New app is missing developer Team ID (existing is {}); replacement aborted safely",
            old_team
        ),
    }
}

pub(crate) fn verify_old_team_missing(new_team: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "本地旧版缺少开发者 Team ID（新版为 {}），无法交叉验证开发者身份，请手动更新",
            new_team
        ),
        Locale::En => format!(
            "Installed app is missing developer Team ID (new is {}); update manually",
            new_team
        ),
    }
}

pub(crate) fn verify_zip_entries_exceeded(max_entries: usize) -> String {
    match current_locale() {
        Locale::ZhHans => format!("解压文件数量超过安全上限（{} 项），已中止解压", max_entries),
        Locale::En => format!(
            "Extracted file count exceeds safety limit ({} items); extraction aborted",
            max_entries
        ),
    }
}

pub(crate) fn verify_zip_actual_size_exceeded(actual: &str, max: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "解压实际体积（{}）超过安全上限（{}），已中止解压",
            actual, max
        ),
        Locale::En => format!(
            "Extracted size ({}) exceeds safety limit ({}); extraction aborted",
            actual, max
        ),
    }
}

pub(crate) fn verify_zip_uncompressed_exceeded(size: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("压缩包解压后体积（{}）超过安全上限，已中止解压", size),
        Locale::En => format!(
            "Uncompressed archive size ({}) exceeds safety limit; extraction aborted",
            size
        ),
    }
}

pub(crate) fn verify_ed25519_size_exceeded(limit: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "待验签更新包体积超过 Ed25519 内存验签上限（{}），已中止安装",
            limit
        ),
        Locale::En => format!(
            "Package size exceeds Ed25519 in-memory verification limit ({}); installation aborted",
            limit
        ),
    }
}

pub(crate) fn v_msg(zh: &'static str, en: &'static str) -> String {
    crate::i18n::pick(zh, en).to_string()
}

pub(crate) fn askpass_no_pam_tid() -> &'static str {
    crate::i18n::pick(
        "当前 macOS 系统未找到 pam_tid.so.2，不支持 sudo Touch ID",
        "pam_tid.so.2 not found on this macOS system; sudo Touch ID is unavailable",
    )
}

pub(crate) fn askpass_pam_dir_bad() -> &'static str {
    crate::i18n::pick(
        "/private/etc/pam.d 路径异常（非标准目录），已安全中止",
        "/private/etc/pam.d is not a standard directory; aborted safely",
    )
}

pub(crate) fn askpass_sudo_local_bad() -> &'static str {
    crate::i18n::pick(
        "/private/etc/pam.d/sudo_local 状态异常（软链或体积超限），已安全中止",
        "/private/etc/pam.d/sudo_local is a symlink or oversized; aborted safely",
    )
}

pub(crate) fn askpass_read_existing_failed(e: impl std::fmt::Display) -> String {
    err_cn_colon(
        "读取现有 /private/etc/pam.d/sudo_local 失败，已中止以防覆盖自定义规则",
        "Failed to read existing /private/etc/pam.d/sudo_local; aborted to avoid overwriting custom rules",
        e,
    )
}

pub(crate) fn askpass_already_state(enable: bool) -> &'static str {
    if enable {
        crate::i18n::pick(
            "sudo Touch ID 指纹授权已处于开启状态",
            "sudo Touch ID is already enabled",
        )
    } else {
        crate::i18n::pick(
            "sudo Touch ID 指纹授权已处于关闭状态",
            "sudo Touch ID is already disabled",
        )
    }
}

pub(crate) fn askpass_validation_failed() -> &'static str {
    crate::i18n::pick(
        "生成的 sudo_local 校验未通过，已安全中止写入",
        "Generated sudo_local failed validation; write aborted safely",
    )
}

pub(crate) fn askpass_action_desc(enable: bool) -> &'static str {
    if enable {
        crate::i18n::pick(
            "开启 macOS sudo Touch ID 指纹授权",
            "Enable macOS sudo Touch ID",
        )
    } else {
        crate::i18n::pick(
            "关闭 macOS sudo Touch ID 指纹授权",
            "Disable macOS sudo Touch ID",
        )
    }
}

pub(crate) fn askpass_tcc_blocked() -> &'static str {
    crate::i18n::pick(
        "macOS 隐私保护拦截了写入 /private/etc/pam.d/sudo_local，请在「系统设置 → 隐私与安全性」中允许 AppCycle 管理系统文件或完全磁盘访问权限",
        "macOS privacy protection blocked writing /private/etc/pam.d/sudo_local; allow AppCycle in System Settings > Privacy & Security",
    )
}

pub(crate) fn askpass_done(enable: bool) -> &'static str {
    if enable {
        crate::i18n::pick(
            "已开启 sudo Touch ID 指纹授权（Homebrew 升级与终端 sudo 均已生效）",
            "Enabled sudo Touch ID (active for Homebrew upgrades and Terminal sudo)",
        )
    } else {
        crate::i18n::pick("已关闭 sudo Touch ID 指纹授权", "Disabled sudo Touch ID")
    }
}

pub(crate) fn tc_invalid(zh: &'static str, en: &'static str, val: &str) -> String {
    err_cn_colon(zh, en, val)
}

pub(crate) fn verify_sig_failed() -> String {
    v_msg(
        "新版应用签名校验未通过（--deep --strict），已中止替换",
        "New app failed code signature check (--deep --strict); replacement aborted",
    )
}

pub(crate) fn verify_spctl_failed() -> String {
    v_msg(
        "新版应用未通过 macOS Gatekeeper / 公证校验，已中止替换",
        "New app failed macOS Gatekeeper / notarization check; replacement aborted",
    )
}

pub(crate) fn verify_both_team_missing() -> String {
    v_msg(
        "新旧应用均缺少开发者 Team ID，已拒绝自动静默替换",
        "Both old and new apps lack a developer Team ID; automatic replacement denied",
    )
}

pub(crate) fn verify_pkg_sig_failed() -> String {
    v_msg(
        "安装包签名校验未通过（未签名或签名无效），已中止打开",
        "Installer package signature verification failed (unsigned or invalid); open aborted",
    )
}

pub(crate) fn verify_pkg_no_apple_sig() -> String {
    v_msg(
        "安装包缺少受信任的 Apple 开发者签名，已中止打开",
        "Installer package lacks a trusted Apple developer signature; open aborted",
    )
}

pub(crate) fn verify_pkg_spctl_failed() -> String {
    v_msg(
        "安装包未通过 macOS Gatekeeper / 公证校验，已中止打开",
        "Installer package failed macOS Gatekeeper / notarization check; open aborted",
    )
}

pub(crate) fn verify_missing_ed_sig() -> String {
    v_msg(
        "应用声明了 SUPublicEDKey，但远端缺少 sparkle:edSignature 且无强摘要校验，已中止安装",
        "App declares SUPublicEDKey, but remote feed lacks sparkle:edSignature and strong digest; installation aborted",
    )
}

pub(crate) fn verify_missing_sha512() -> String {
    v_msg(
        "Electron 更新源缺少 SHA-512 校验值，已拒绝自动安装",
        "Electron update feed is missing SHA-512 checksum; auto-install denied",
    )
}

pub(crate) fn verify_sha512_mismatch() -> String {
    v_msg(
        "更新包 SHA-512 校验不匹配，可能已被篡改或下载损坏，已中止安装",
        "Package SHA-512 checksum mismatch; installation aborted",
    )
}

pub(crate) fn verify_sha256_mismatch() -> String {
    v_msg(
        "更新包 SHA-256 校验不匹配，可能已被篡改或下载损坏，已中止安装",
        "Package SHA-256 checksum mismatch; installation aborted",
    )
}

pub(crate) fn verify_ed25519_sig_failed() -> String {
    v_msg(
        "Sparkle EdDSA 签名校验失败，已中止安装",
        "Sparkle EdDSA signature verification failed; installation aborted",
    )
}

pub(crate) fn verify_zip_bad() -> String {
    v_msg(
        "压缩包结构异常，已中止解压",
        "Invalid archive structure; extraction aborted",
    )
}

pub(crate) fn verify_zip_no_size() -> String {
    v_msg(
        "无法解析压缩包未压缩大小，已中止解压",
        "Unable to parse uncompressed archive size; extraction aborted",
    )
}

pub(crate) fn verify_pkg_symlink() -> String {
    v_msg(
        "安装包目录内包含符号链接，已拒绝复制并打开",
        "Installer directory contains symlinks; copy and open denied",
    )
}

pub(crate) fn verify_open_pkg_err(e: impl std::fmt::Display) -> String {
    err_colon(
        "拒绝或无法打开待验签更新包（不允许软链）",
        "Refused or unable to open package for signature verification (symlinks disallowed)",
        e,
    )
}

pub(crate) fn verify_sha256_not_regular() -> String {
    v_msg(
        "待计算 SHA-256 的路径不是常规文件（或为符号链接）",
        "Target path for SHA-256 is not a regular file (or is a symlink)",
    )
}

pub(crate) fn verify_sha256_bad_hex() -> String {
    v_msg(
        "shasum 返回的 SHA-256 长度或字符异常",
        "shasum returned invalid SHA-256 length or characters",
    )
}
