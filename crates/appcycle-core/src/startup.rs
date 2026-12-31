pub mod audit;
pub mod logs;

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use plist::Value;

use crate::fs_utils::{expand_home, home_dir, shorten_home};
use crate::i18n::{current_locale, pick_for};
use crate::i18n_core;
use crate::models::{StartupItem, StartupScope};
use crate::trash::remove_item;

/// 校验 launchd label 合法性（防止注入或以 `-` 开头被误当成命令参数）。
pub fn is_valid_launchd_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 200
        && !label.starts_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn ensure_root_owned_daemons_dir() -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let loc = current_locale();
    let dir = Path::new("/Library/LaunchDaemons");
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "无法检查 /Library/LaunchDaemons: ",
            "Cannot inspect /Library/LaunchDaemons: ",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            loc,
            "/Library/LaunchDaemons 不是合法的实体目录",
            "/Library/LaunchDaemons is not a valid real directory",
        )
        .into());
    }
    if meta.uid() != 0 || (meta.mode() & 0o022) != 0 {
        return Err(pick_for(
            loc,
            "/Library/LaunchDaemons 目录权限异常（非 root 或可被其他用户写入）",
            "/Library/LaunchDaemons has unsafe permissions (not root-owned or writable by others)",
        )
        .into());
    }
    Ok(())
}

fn read_plist_real_label(path: &Path) -> Option<String> {
    let dict = crate::plist_safe::read_plist_dict_safe(path)?;
    dict.get("Label")?
        .as_string()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// 强白名单校验：仅允许操作 `~/Library/LaunchAgents/` 或 `/Library/LaunchDaemons/` 下的常规 `.plist` 文件，
/// 严防路径穿越、控制字符、Apple 系统文件、符号链接替换与管理员提权脚本误伤其他文件。
pub fn is_allowed_startup_plist(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    if raw.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return false;
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if fname.starts_with('.')
        || fname.starts_with('-')
        || fname.to_lowercase().starts_with("com.apple.")
        || !fname.ends_with(".plist")
    {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    let is_system_daemon = parent == Path::new("/Library/LaunchDaemons");
    let is_user_agent = home_dir().is_some_and(|h| parent == h.join("Library/LaunchAgents"));
    if !is_system_daemon && !is_user_agent {
        return false;
    }
    let valid_chars = if is_system_daemon {
        fname
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    } else {
        // 用户级 LaunchAgent 不经由提权 shell，允许中文等 Unicode 字符与空格（如 淘宝桌面版.plist）
        fname
            .chars()
            .all(|c| !c.is_control() && (c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ')))
    };
    if !valid_chars {
        return false;
    }
    // 如果文件已存在，严禁为符号链接（防止提权脚本跟随软链删除/改写系统文件）
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return false;
    }
    true
}

/// 严格校验目标 plist 是非符号链接的常规文件，且其规范化真实路径仍位于白名单目录内。
fn ensure_regular_startup_plist(path: &Path) -> Result<(), String> {
    let loc = current_locale();
    let meta = std::fs::symlink_metadata(path).map_err(|_| {
        i18n_core::fmt1(
            loc,
            "配置文件不存在：",
            "Configuration file not found: ",
            path.display(),
        )
    })?;
    if meta.file_type().is_symlink() {
        return Err(i18n_core::fmt1(
            loc,
            "拒绝操作符号链接自启动文件：",
            "Refused to modify symlink startup file: ",
            path.display(),
        ));
    }
    if !meta.file_type().is_file() {
        return Err(i18n_core::fmt1(
            loc,
            "配置文件不是常规文件：",
            "Configuration path is not a regular file: ",
            path.display(),
        ));
    }
    let canon = path.canonicalize().map_err(|e| {
        i18n_core::fmt1(
            loc,
            "无法解析配置文件真实路径: ",
            "Failed to resolve real path of config file: ",
            e,
        )
    })?;
    if !is_allowed_startup_plist(&canon) {
        return Err(i18n_core::fmt1(
            loc,
            "配置文件真实路径超出白名单目录：",
            "Resolved config path is outside allowed directories: ",
            canon.display(),
        ));
    }
    Ok(())
}

/// 解析 `launchctl list` 输出，返回 `label -> PID` 映射（跳过未运行的 `-` 行）。
pub fn parse_launchctl_list(output: &str) -> HashMap<String, u32> {
    let mut map = HashMap::new();
    for line in output.lines().skip(1) {
        let mut parts = line.split_whitespace();
        let Some(pid_str) = parts.next() else {
            continue;
        };
        let Some(_status) = parts.next() else {
            continue;
        };
        let Some(label) = parts.next() else {
            continue;
        };
        if let Ok(pid) = pid_str.parse::<u32>() {
            map.insert(label.to_string(), pid);
        }
    }
    map
}

fn running_launchd_pids() -> HashMap<String, u32> {
    let Ok(out) = Command::new("/bin/launchctl").arg("list").output() else {
        return HashMap::new();
    };
    if !out.status.success() {
        return HashMap::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_launchctl_list(&text)
}

/// 解析 `/bin/launchctl print system` 输出中的 `services = { ... }` 与 `disabled services = { ... }`：
/// 返回 `(running_pids, disabled_overrides)`（`true` 表示被系统 launchd 禁用，`false` 表示已启用）。
pub fn parse_launchctl_print_system(output: &str) -> (HashMap<String, u32>, HashMap<String, bool>) {
    let mut pids = HashMap::new();
    let mut overrides = HashMap::new();

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        None,
        Services,
        Disabled,
    }
    let mut sec = Section::None;

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line == "services = {" {
            sec = Section::Services;
            continue;
        }
        if line == "disabled services = {" {
            sec = Section::Disabled;
            continue;
        }
        if line == "}" {
            sec = Section::None;
            continue;
        }
        match sec {
            Section::Services => {
                let mut parts = line.split_whitespace();
                let Some(pid_str) = parts.next() else {
                    continue;
                };
                let Some(_status) = parts.next() else {
                    continue;
                };
                let Some(label) = parts.next() else {
                    continue;
                };
                if let Ok(pid) = pid_str.parse::<u32>()
                    && pid > 0
                {
                    pids.insert(label.to_string(), pid);
                }
            }
            Section::Disabled => {
                if let Some((label, is_disabled)) = parse_disabled_override_line(line) {
                    overrides.insert(label, is_disabled);
                }
            }
            Section::None => {}
        }
    }
    (pids, overrides)
}

/// 解析 `launchctl print-disabled <domain>` 中的单行 `"label" => enabled|disabled|true|false`。
fn parse_disabled_override_line(line: &str) -> Option<(String, bool)> {
    let (left, right) = line.split_once("=>")?;
    let label = left.trim().trim_matches('"').trim();
    if label.is_empty() {
        return None;
    }
    let state = right.trim().to_ascii_lowercase();
    let is_disabled = match state.as_str() {
        "disabled" | "true" => true,
        "enabled" | "false" => false,
        _ => return None,
    };
    Some((label.to_string(), is_disabled))
}

/// 解析 `launchctl print-disabled <domain>` 输出，返回 `label -> is_disabled` 映射。
pub fn parse_launchctl_disabled(output: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    for line in output.lines() {
        if let Some((label, is_disabled)) = parse_disabled_override_line(line.trim()) {
            map.insert(label, is_disabled);
        }
    }
    map
}

fn system_launchd_state() -> (HashMap<String, u32>, HashMap<String, bool>) {
    let Ok(out) = Command::new("/bin/launchctl")
        .args(["print", "system"])
        .output()
    else {
        return (HashMap::new(), HashMap::new());
    };
    if !out.status.success() {
        return (HashMap::new(), HashMap::new());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_launchctl_print_system(&text)
}

fn current_uid_string() -> Option<String> {
    let out = Command::new("/usr/bin/id").arg("-u").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let uid = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if uid.is_empty() { None } else { Some(uid) }
}

fn user_launchd_disabled_overrides() -> HashMap<String, bool> {
    let Some(uid) = current_uid_string() else {
        return HashMap::new();
    };
    let domain = format!("gui/{}", uid);
    let Ok(out) = Command::new("/bin/launchctl")
        .args(["print-disabled", &domain])
        .output()
    else {
        return HashMap::new();
    };
    if !out.status.success() {
        return HashMap::new();
    }
    parse_launchctl_disabled(&String::from_utf8_lossy(&out.stdout))
}

fn plist_has_active_trigger(dict: &plist::Dictionary) -> bool {
    if dict
        .get("RunAtLoad")
        .and_then(Value::as_boolean)
        .unwrap_or(false)
    {
        return true;
    }
    if let Some(ka) = dict.get("KeepAlive") {
        if ka.as_boolean() == Some(true) {
            return true;
        }
        if let Some(d) = ka.as_dictionary()
            && !d.is_empty()
        {
            return true;
        }
    }
    [
        "StartInterval",
        "StartCalendarInterval",
        "WatchPaths",
        "QueueDirectories",
        "Sockets",
        "MachServices",
        "LaunchEvents",
    ]
    .iter()
    .any(|k| dict.contains_key(k))
}

/// 综合 launchd 覆盖表、plist `Disabled`、运行态与触发器，判定自启动项是否真实启用。
pub fn resolve_startup_enabled(
    dict: &plist::Dictionary,
    override_disabled: Option<bool>,
    running_pid: Option<u32>,
) -> bool {
    if let Some(is_disabled) = override_disabled {
        return !is_disabled;
    }
    let plist_disabled = dict
        .get("Disabled")
        .and_then(Value::as_boolean)
        .unwrap_or(false);
    if plist_disabled {
        return false;
    }
    if running_pid.is_some() {
        return true;
    }
    // 未显式声明 RunAtLoad 时默认为有效配置；显式设为 false 时检查 KeepAlive / 定时 / 事件触发器
    let explicit_run_at_load = dict.get("RunAtLoad").and_then(Value::as_boolean);
    match explicit_run_at_load {
        Some(false) => plist_has_active_trigger(dict),
        _ => true,
    }
}

pub fn infer_startup_publisher(label: &str, program_path: Option<&str>) -> String {
    if let Some(seg) = label.split('.').nth(1)
        && !seg.is_empty()
    {
        return seg.to_string();
    }
    if let Some(prog) = program_path {
        let low = prog.to_lowercase();
        if low.starts_with("/opt/homebrew/")
            || low.starts_with("/usr/local/cellar/")
            || low.starts_with("/usr/local/opt/")
            || low.starts_with("/usr/local/bin/")
        {
            return "Homebrew".into();
        }
        if let Some(idx) = low.find(".app/") {
            let prefix = &prog[..idx + 4];
            if let Some(app_name) = Path::new(prefix).file_stem().and_then(|s| s.to_str())
                && !app_name.is_empty()
            {
                return app_name.to_string();
            }
        }
    }
    pick_for(current_locale(), "未知发布者", "Unknown Publisher").into()
}

/// 校验自启动项指向的可执行文件是否已失效：
/// 仅检查 `/` 或 `~/` 开头的绝对路径；像 `sh`、`env` 这类 PATH 内命令默认视为有效。
pub fn binary_is_missing(program: &str) -> bool {
    let trimmed = program.trim();
    if trimmed.is_empty() {
        return false;
    }
    if !trimmed.starts_with('/') && !trimmed.starts_with("~/") {
        return false;
    }
    !expand_home(trimmed).exists()
}

/// 移除自启动配置文件（先尝试 `launchctl unload`，再移入废纸篓或永久删除）。
pub fn remove_startup_item(path_str: &str, label: &str, use_trash: bool) -> Result<(), String> {
    let loc = current_locale();
    if label.to_lowercase().starts_with("com.apple.") {
        return Err(pick_for(
            loc,
            "系统核心服务受白名单保护，禁止移除",
            "Core system services are protected and cannot be removed",
        )
        .into());
    }
    let path = expand_home(path_str);
    if !is_allowed_startup_plist(&path) {
        return Err(i18n_core::fmt1(
            loc,
            "不允许操作非白名单自启动路径：",
            "Startup path is not in the allowlist: ",
            path.display(),
        ));
    }
    ensure_regular_startup_plist(&path)?;
    let Some(effective_label) = read_plist_real_label(&path) else {
        return Err(pick_for(
            loc,
            "无法解析 plist 中的真实 Label，已拒绝操作（fail-closed）",
            "Cannot parse real Label from plist; operation rejected (fail-closed)",
        )
        .into());
    };
    if effective_label.to_lowercase().starts_with("com.apple.") {
        return Err(pick_for(
            loc,
            "目标 plist 属于 Apple 系统核心服务，禁止移除",
            "Target plist belongs to an Apple system service and cannot be removed",
        )
        .into());
    }
    if path.to_string_lossy().starts_with("/Library/") {
        if !is_valid_launchd_label(&effective_label) {
            return Err(pick_for(
                loc,
                "非法的 LaunchDaemon Label，拒绝提权操作",
                "Invalid LaunchDaemon label; privileged operation rejected",
            )
            .into());
        }
        ensure_root_owned_daemons_dir()?;
        crate::admin_session::session_remove_system_daemons(&[(path, effective_label)])?;
        return Ok(());
    }

    let _ = Command::new("/bin/launchctl")
        .args(["unload", "-w"])
        .arg(&path)
        .output();
    remove_item(&path.to_string_lossy(), use_trash)
}

/// 批量移除多个自启动项：
/// - 用户级 LaunchAgents 直接逐项免密卸载移除；
/// - 系统级 `/Library/LaunchDaemons/` 项经逐项白名单、拒软链与 Label 校验后，
///   合并为**单次**管理员授权调用（仅需输入一次密码）执行 `O_NOFOLLOW` 安全移除。
pub fn remove_startup_items_batch(
    items: &[(String, String)],
    use_trash: bool,
) -> Result<(usize, Vec<String>), String> {
    let loc = current_locale();
    let mut user_targets: Vec<PathBuf> = Vec::new();
    let mut sys_targets: Vec<(PathBuf, String)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for (path_str, label) in items {
        if label.to_lowercase().starts_with("com.apple.") {
            errors.push(i18n_core::batch_skip_line(
                label,
                "受系统保护，已跳过",
                "protected system service, skipped",
                loc,
            ));
            continue;
        }
        let path = expand_home(path_str);
        if !is_allowed_startup_plist(&path) {
            errors.push(i18n_core::batch_skip_line(
                path_str,
                "非白名单路径，已跳过",
                "path not in allowlist, skipped",
                loc,
            ));
            continue;
        }
        if let Err(e) = ensure_regular_startup_plist(&path) {
            errors.push(format!("{}: {}", label, e));
            continue;
        }
        let Some(effective_label) = read_plist_real_label(&path) else {
            errors.push(i18n_core::batch_skip_line(
                label,
                "无法解析真实 Label，已拒绝",
                "unable to parse real Label, rejected",
                loc,
            ));
            continue;
        };
        if effective_label.to_lowercase().starts_with("com.apple.") {
            errors.push(i18n_core::batch_skip_line(
                &effective_label,
                "Apple 系统服务，已跳过",
                "Apple system service, skipped",
                loc,
            ));
            continue;
        }
        if path.to_string_lossy().starts_with("/Library/") {
            if !is_valid_launchd_label(&effective_label) {
                errors.push(i18n_core::batch_skip_line(
                    &effective_label,
                    "非法 Label，已跳过",
                    "invalid Label, skipped",
                    loc,
                ));
                continue;
            }
            sys_targets.push((path, effective_label));
        } else {
            user_targets.push(path);
        }
    }

    let mut removed = 0usize;

    // 1. 先免密处理所有用户级 LaunchAgent
    for path in user_targets {
        let _ = Command::new("/bin/launchctl")
            .args(["unload", "-w"])
            .arg(&path)
            .output();
        match remove_item(&path.to_string_lossy(), use_trash) {
            Ok(()) => removed += 1,
            Err(e) => errors.push(format!("{}: {}", path.display(), e)),
        }
    }

    // 2. 所有系统级 LaunchDaemon 通过 5 分钟会话级临时管理员通道一次授权执行
    if !sys_targets.is_empty() {
        ensure_root_owned_daemons_dir()?;
        removed += crate::admin_session::session_remove_system_daemons(&sys_targets)?;
    }

    Ok((removed, errors))
}

/// 真实启用/禁用用户级 LaunchAgent（通过 `launchctl` + plist `Disabled` 字段）。
pub fn toggle_startup_item(path_str: &str, label: &str, enable: bool) -> Result<(), String> {
    let loc = current_locale();
    if label.to_lowercase().starts_with("com.apple.") {
        return Err(pick_for(
            loc,
            "系统核心服务受白名单保护，禁止操作",
            "Core system services are protected and cannot be modified",
        )
        .into());
    }
    let path = expand_home(path_str);
    if !is_allowed_startup_plist(&path) {
        return Err(i18n_core::fmt1(
            loc,
            "不允许操作非白名单自启动路径：",
            "Startup path is not in the allowlist: ",
            path.display(),
        ));
    }
    ensure_regular_startup_plist(&path)?;
    let Some(effective_label) = read_plist_real_label(&path) else {
        return Err(pick_for(
            loc,
            "无法解析 plist 中的真实 Label，已拒绝操作（fail-closed）",
            "Cannot parse real Label from plist; operation rejected (fail-closed)",
        )
        .into());
    };
    if effective_label.to_lowercase().starts_with("com.apple.") {
        return Err(pick_for(
            loc,
            "目标 plist 属于 Apple 系统核心服务，禁止操作",
            "Target plist belongs to an Apple system service and cannot be modified",
        )
        .into());
    }
    if path.to_string_lossy().starts_with("/Library/") {
        if !is_valid_launchd_label(&effective_label) {
            return Err(pick_for(
                loc,
                "非法的 LaunchDaemon Label，拒绝提权操作",
                "Invalid LaunchDaemon label; privileged operation rejected",
            )
            .into());
        }
        ensure_root_owned_daemons_dir()?;
        return crate::admin_session::session_toggle_system_daemon(&path, &effective_label, enable);
    }

    // 更新 plist 的 Disabled 字段
    let mut val = crate::plist_safe::read_plist_value_safe(&path)?;
    if let Some(dict) = val.as_dictionary_mut() {
        dict.insert("Disabled".to_string(), Value::Boolean(!enable));
        if enable {
            dict.insert("RunAtLoad".to_string(), Value::Boolean(true));
        }
    }
    let mut xml_buf = Vec::new();
    val.to_writer_xml(&mut xml_buf).map_err(|e| {
        i18n_core::fmt1(loc, "序列化 plist 失败: ", "Failed to serialize plist: ", e)
    })?;
    crate::fs_utils::write_file_atomic_nofollow(&path, &xml_buf, 0o644)
        .map_err(|e| i18n_core::fmt1(loc, "写入 plist 失败: ", "Failed to write plist: ", e))?;

    // 同步更新 gui/<uid> 覆盖表（现代 macOS 优先参考 launchctl print-disabled 覆盖表）
    if let Some(uid) = current_uid_string() {
        let domain_target = format!("gui/{}/{}", uid, effective_label);
        let sub = if enable { "enable" } else { "disable" };
        let _ = Command::new("/bin/launchctl")
            .args([sub, &domain_target])
            .output();
    }

    // 调用 launchctl load / unload 立即生效
    let action = if enable { "load" } else { "unload" };
    let out = Command::new("/bin/launchctl")
        .args([action, "-w"])
        .arg(&path)
        .output()
        .map_err(|e| {
            i18n_core::fmt1(
                loc,
                "调用 launchctl 失败: ",
                "Failed to invoke launchctl: ",
                e,
            )
        })?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        // 部分现代 LaunchAgent 已改由 smappservice 托管，plist 改写成功即返回友好提示
        if stderr.is_empty() {
            Ok(())
        } else {
            Err(i18n_core::fmt1(
                loc,
                "plist 已更新，launchctl 返回：",
                "plist updated, launchctl returned: ",
                stderr,
            ))
        }
    }
}

/// 真实扫描用户 LaunchAgents 与系统级 LaunchDaemons plist。
pub fn scan_startup_items() -> Vec<StartupItem> {
    let mut dirs = vec![(
        PathBuf::from("/Library/LaunchDaemons"),
        StartupScope::SystemDaemon,
    )];
    if let Some(home) = home_dir() {
        dirs.insert(
            0,
            (home.join("Library/LaunchAgents"), StartupScope::UserAgent),
        );
    }

    let user_pids = running_launchd_pids();
    let user_overrides = user_launchd_disabled_overrides();
    let (system_pids, system_overrides) = system_launchd_state();
    let mut items = Vec::new();
    let mut next_id = 1usize;

    for (dir, scope) in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("plist") {
                continue;
            }
            let Ok(val) = crate::plist_safe::read_plist_value_safe(&path) else {
                continue;
            };
            let Some(dict) = val.as_dictionary() else {
                continue;
            };
            let label = dict
                .get("Label")
                .and_then(Value::as_string)
                .map(str::to_string)
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("unknown")
                        .to_string()
                });
            let protected = label.starts_with("com.apple.");
            let loc = current_locale();
            let (program_path, description) =
                if let Some(prog) = dict.get("Program").and_then(Value::as_string) {
                    (
                        Some(prog.to_string()),
                        i18n_core::fmt1(loc, "启动程序：", "Program: ", prog),
                    )
                } else if let Some(arr) = dict.get("ProgramArguments").and_then(Value::as_array) {
                    let first = arr.first().and_then(Value::as_string).unwrap_or("");
                    let p_opt = if first.is_empty() {
                        None
                    } else {
                        Some(first.to_string())
                    };
                    (
                        p_opt,
                        i18n_core::fmt1(loc, "启动命令：", "Command: ", first),
                    )
                } else {
                    (
                        None,
                        pick_for(loc, "后台 Launchd 任务配置", "Background launchd task").into(),
                    )
                };
            let publisher = infer_startup_publisher(&label, program_path.as_deref());
            let missing_binary = program_path
                .as_deref()
                .map(binary_is_missing)
                .unwrap_or(false);
            let (running_pid, override_disabled) = match scope {
                StartupScope::SystemDaemon => (
                    system_pids.get(&label).copied(),
                    system_overrides.get(&label).copied(),
                ),
                StartupScope::UserAgent | StartupScope::LoginItem => (
                    user_pids.get(&label).copied(),
                    user_overrides.get(&label).copied(),
                ),
            };
            let enabled = resolve_startup_enabled(dict, override_disabled, running_pid);

            items.push(StartupItem {
                id: next_id,
                name: label,
                publisher,
                path: shorten_home(&path),
                scope,
                enabled,
                protected,
                description,
                program_path,
                missing_binary,
                running_pid,
            });
            next_id += 1;
        }
    }

    items.sort_by(|a, b| {
        b.missing_binary
            .cmp(&a.missing_binary)
            .then(a.protected.cmp(&b.protected))
            .then(b.running_pid.is_some().cmp(&a.running_pid.is_some()))
            .then(b.enabled.cmp(&a.enabled))
            .then(
                a.display_name()
                    .to_lowercase()
                    .cmp(&b.display_name().to_lowercase()),
            )
    });
    items
}
