use std::path::{Component, Path};
use std::process::Command;

use crate::fs_utils::{escape_applescript_string, expand_home};

/// 强保护白名单：严禁移入废纸篓或卸载系统级关键路径，并拦截含 `..` 穿越的路径。
pub fn is_protected_path(path: &Path) -> bool {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return true;
    }
    let s = path.to_string_lossy();
    s == "/"
        || s.starts_with("/System/")
        || s.starts_with("/usr/")
        || s.starts_with("/bin/")
        || s.starts_with("/sbin/")
        || s.starts_with("/Library/Apple/")
        || s.starts_with("/private/var/db/")
        || s == "/Applications/Safari.app"
}

/// 安全移入 macOS 废纸篓：
/// 优先使用系统内置 `/usr/bin/trash`（无阻塞式 Finder 弹窗、支持撤销还原）；
/// 若旧系统不存在 `/usr/bin/trash`，再回退至 Finder AppleScript。
pub fn move_to_trash(path_str: &str) -> Result<(), String> {
    let path = expand_home(path_str);
    if !path.exists() {
        return Ok(());
    }
    if is_protected_path(&path) {
        return Err(format!("受系统保护的路径，拒绝删除：{}", path.display()));
    }

    let native_trash = Path::new("/usr/bin/trash");
    if native_trash.exists() {
        let output = Command::new(native_trash)
            .arg(&path)
            .output()
            .map_err(|e| format!("无法调用 /usr/bin/trash: {}", e))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "项目正在使用中或无权限移入废纸篓".into()
        } else {
            stderr
        });
    }

    let escaped = escape_applescript_string(&path.to_string_lossy());
    let script = format!(
        "tell application \"Finder\" to delete POSIX file \"{}\"",
        escaped
    );
    let output = Command::new("osascript")
        .arg("-e")
        .arg(&script)
        .output()
        .map_err(|e| format!("无法调用 osascript: {}", e))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "移入废纸篓失败".into()
        } else {
            stderr
        })
    }
}

/// 安全永久删除（不经过废纸篓，不可还原）。
/// 仍严格经过 `is_protected_path` 白名单校验，且对符号链接仅删除链接本身不递归穿透。
pub fn remove_permanently(path_str: &str) -> Result<(), String> {
    let path = expand_home(path_str);
    let Ok(meta) = std::fs::symlink_metadata(&path) else {
        return Ok(());
    };
    if is_protected_path(&path) {
        return Err(format!("受系统保护的路径，拒绝删除：{}", path.display()));
    }
    if meta.file_type().is_symlink() || meta.is_file() {
        std::fs::remove_file(&path).map_err(|e| format!("永久删除文件失败：{}", e))
    } else {
        std::fs::remove_dir_all(&path).map_err(|e| format!("永久删除目录失败：{}", e))
    }
}

/// 根据设置统一执行删除：优先移入废纸篓，或在用户显式确认关闭保护后永久删除。
pub fn remove_item(path_str: &str, use_trash: bool) -> Result<(), String> {
    if use_trash {
        move_to_trash(path_str)
    } else {
        remove_permanently(path_str)
    }
}

/// 在 Finder 中打开并选中目标文件或应用。
pub fn reveal_in_finder(path_str: &str) -> Result<(), String> {
    let path = expand_home(path_str);
    if !path.exists() {
        return Err(format!("路径不存在：{}", path.display()));
    }
    let status = Command::new("open")
        .arg("-R")
        .arg(&path)
        .status()
        .map_err(|e| format!("无法调用 open: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err("在 Finder 中显示失败".into())
    }
}
