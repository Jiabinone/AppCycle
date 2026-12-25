//! 进程保护白名单、输入法挂起保护、AppleScript 核心宿主防伪造与 Cryptex 路径归一化规则。

use std::path::Path;

use crate::proc_ffi::parent_pid;

pub const PROTECTED_CORE_NAMES: &[&str] = &[
    "kernel_task",
    "launchd",
    "WindowServer",
    "loginwindow",
    "Finder",
    "Dock",
    "SystemUIServer",
    "ControlCenter",
    "NotificationCenter",
    "UserEventAgent",
    "cfprefsd",
    "distnoted",
    "coreservicesd",
    "launchservicesd",
    "securityd",
    "trustd",
    "tccd",
    "syspolicyd",
    "amfid",
    "opendirectoryd",
    "mds",
    "mds_stores",
    "diskarbitrationd",
    "configd",
    "bluetoothd",
    "coreaudiod",
    "sshd",
    "AppCycle",
];

/// 将 macOS Cryptex 挂载的系统应用路径（如 Safari.app）归一化为标准 `/Applications/*.app` 路径。
pub fn normalize_cryptex_app_path(bundle_path: &str) -> String {
    let trimmed = bundle_path.trim_end_matches('/');
    const CRYPTEX_PREFIX: &str = "/System/Volumes/Preboot/Cryptexes/App/System";
    if let Some(rest) = trimmed.strip_prefix(CRYPTEX_PREFIX)
        && rest.starts_with("/Applications/")
        && Path::new(rest).exists()
    {
        return rest.to_string();
    }
    trimmed.to_string()
}

/// 判断目标进程是否属于输入法引擎（允许退出重启，但禁止 `SIGSTOP` 冻结，以免阻塞全局 `IMKServer` 键盘输入 IPC）。
pub fn is_input_method_process(exe_path: &str) -> bool {
    let p = exe_path.trim();
    p.starts_with("/Library/Input Methods/") || p.contains("/Library/Input Methods/")
}

/// 判断 Bundle ID 或应用名是否命中系统核心桌面宿主或 AppCycle 自身（防止恶意应用伪造 `CFBundleIdentifier` 经 AppleScript 关闭真宿主）。
pub fn is_protected_bundle_or_app_name(bundle_id: &str, app_name: &str) -> bool {
    let bid = bundle_id.trim().to_lowercase();
    if !bid.is_empty() {
        const PROTECTED_BIDS: &[&str] = &[
            "com.appcycle.desktop",
            "com.apple.finder",
            "com.apple.dock",
            "com.apple.loginwindow",
            "com.apple.windowserver",
            "com.apple.systemuiserver",
            "com.apple.controlcenter",
            "com.apple.notificationcenterui",
            "com.apple.spotlight",
            "com.apple.systempreferences",
            "com.apple.settings",
        ];
        if PROTECTED_BIDS.contains(&bid.as_str()) || bid.starts_with("com.apple.coreservices") {
            return true;
        }
    }
    let nm = app_name.trim();
    nm.eq_ignore_ascii_case("System Settings")
        || PROTECTED_CORE_NAMES
            .iter()
            .any(|p| p.eq_ignore_ascii_case(nm))
}

/// 判断目标进程是否属于 macOS 桌面会话与系统稳定运行的底层核心受保护进程（禁止强退或冻结）。
/// 说明：普通面向用户的自带桌面应用（如 `/Applications/Safari.app`、`/System/Applications/Mail.app`、`Notes.app` 等）
/// 虽受磁盘防卸载保护，但在运行监控中允许用户正常退出/重启释放内存；仅核心桌面宿主与底层系统框架/守护受运行态禁退保护。
pub fn is_critical_protected_process(pid: u32, exe_path: &str, proc_name: &str) -> bool {
    if pid <= 1
        || pid == std::process::id()
        || pid == parent_pid()
        || i32::try_from(pid).map(|p| p <= 1).unwrap_or(true)
    {
        return true;
    }
    let p = exe_path.trim();
    let in_core_system_tree = p.starts_with("/System/Library/")
        || p.starts_with("/System/Applications/System Settings.app/")
        || p.starts_with("/System/Volumes/Preboot/Cryptexes/OS/")
        || p.starts_with("/System/Volumes/Preboot/Cryptexes/Incoming/")
        || p.starts_with("/System/Volumes/Preboot/Cryptexes/App/usr/")
        || p.starts_with("/usr/libexec/")
        || p.starts_with("/usr/sbin/")
        || p.starts_with("/sbin/")
        || p.starts_with("/Library/Apple/");
    if in_core_system_tree || p.ends_with("/AppCycle.app/Contents/MacOS/AppCycle") {
        return true;
    }
    let name = proc_name.trim();
    let name_matches = PROTECTED_CORE_NAMES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(name));
    name_matches
        && (p.is_empty()
            || p.starts_with("/System/")
            || p.starts_with("/usr/bin/")
            || p.starts_with("/usr/sbin/")
            || p.starts_with("/usr/libexec/")
            || p.starts_with("/bin/"))
}

pub(crate) fn is_standard_cli_or_system_binary(exe_path: &str, name: &str) -> bool {
    if exe_path.is_empty() {
        return true;
    }
    const SYS_PREFIXES: &[&str] = &[
        "/System/",
        "/usr/sbin/",
        "/usr/libexec/",
        "/sbin/",
        "/bin/",
        "/usr/appleinternal/",
        "/Library/Apple/",
    ];
    if SYS_PREFIXES.iter().any(|p| exe_path.starts_with(p)) {
        return true;
    }
    if exe_path.starts_with("/usr/bin/")
        || exe_path.starts_with("/opt/homebrew/")
        || exe_path.starts_with("/usr/local/Cellar/")
        || exe_path.starts_with("/usr/local/bin/")
        || exe_path.contains("/.rustup/")
        || exe_path.contains("/.cargo/")
        || exe_path.contains("/.nvm/")
        || exe_path.contains("/.pyenv/")
        || exe_path.contains("/.volta/")
        || exe_path.contains("/CommandLineTools/")
    {
        return true;
    }
    const DEV_NAMES: &[&str] = &[
        "zsh",
        "bash",
        "fish",
        "sh",
        "tmux",
        "ssh",
        "ssh-agent",
        "gpg-agent",
        "git",
        "cargo",
        "rustc",
        "rust-analyzer",
        "node",
        "bun",
        "deno",
        "python",
        "python3",
        "go",
        "gopls",
    ];
    DEV_NAMES.iter().any(|d| d.eq_ignore_ascii_case(name))
}

pub(crate) fn startup_program_matches_exe(prog: &str, exe_path: &str) -> bool {
    let p = prog.trim().trim_end_matches('/');
    if p.is_empty() {
        return false;
    }
    exe_path == p
        || exe_path
            .strip_prefix(p)
            .is_some_and(|rest| rest.starts_with('/'))
}
