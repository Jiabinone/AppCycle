use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::fs_utils::{escape_applescript_string, expand_home};

fn resolve_canonical_best_effort(path: &Path) -> PathBuf {
    if let Ok(c) = path.canonicalize() {
        return c;
    }
    let mut missing = Vec::new();
    let mut cur = path;
    while !cur.exists() {
        let Some(name) = cur.file_name() else {
            return path.to_path_buf();
        };
        missing.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            return path.to_path_buf();
        };
        cur = parent;
    }
    let mut resolved = cur.canonicalize().unwrap_or_else(|_| cur.to_path_buf());
    for part in missing.into_iter().rev() {
        resolved.push(part);
    }
    resolved
}

fn is_protected_normalized(path: &Path) -> bool {
    let raw = path.to_string_lossy().to_lowercase();
    let trimmed = if raw.len() > 1 {
        raw.trim_end_matches('/')
    } else {
        raw.as_str()
    };
    const PROTECTED_EXACT_DIRS: &[&str] = &[
        "/",
        "/applications",
        "/library",
        "/users",
        "/private",
        "/var",
        "/private/var",
    ];
    if PROTECTED_EXACT_DIRS.contains(&trimmed) {
        return true;
    }
    if let Some(home) = crate::fs_utils::home_dir() {
        let home_canon = resolve_canonical_best_effort(&home);
        let h_low = home_canon
            .to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string();
        if trimmed == h_low
            || trimmed == format!("{}/library", h_low)
            || trimmed == format!("{}/desktop", h_low)
            || trimmed == format!("{}/documents", h_low)
            || trimmed == format!("{}/downloads", h_low)
        {
            return true;
        }
    }
    const PROTECTED_TREES: &[&str] = &[
        "/system",
        "/usr",
        "/bin",
        "/sbin",
        "/etc",
        "/private/etc",
        "/dev",
        "/library/apple",
        "/private/var/db",
        "/var/db",
        "/applications/safari.app",
    ];
    PROTECTED_TREES.iter().any(|p| {
        trimmed == *p
            || trimmed
                .strip_prefix(p)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// 强保护白名单：严禁移入废纸篓、卸载或瘦身系统级关键路径，
/// 统一拦截 `..` 穿越、大小写变体与符号链接指向受保护目录的绕过。
pub fn is_protected_path(path: &Path) -> bool {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return true;
    }
    if is_protected_normalized(path) {
        return true;
    }
    let canonical = resolve_canonical_best_effort(path);
    if is_protected_normalized(&canonical) {
        return true;
    }
    if let Ok(target) = std::fs::read_link(path) {
        let abs_target = if target.is_absolute() {
            target
        } else if let Some(parent) = path.parent() {
            parent.join(target)
        } else {
            target
        };
        if is_protected_normalized(&resolve_canonical_best_effort(&abs_target)) {
            return true;
        }
    }
    false
}

/// 安全移入 macOS 废纸篓：
/// 优先使用系统内置 `/usr/bin/trash`（无阻塞式 Finder 弹窗、支持撤销还原）；
/// 若旧系统不存在 `/usr/bin/trash`，再回退至 Finder AppleScript。
pub fn move_to_trash(path_str: &str) -> Result<(), String> {
    if path_str.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err("路径包含非法控制字符，拒绝删除".into());
    }
    let path = expand_home(path_str);
    if !path.is_absolute() {
        return Err(format!("仅支持绝对路径移入废纸篓：{}", path.display()));
    }
    if std::fs::symlink_metadata(&path).is_err() {
        return Ok(());
    }
    if is_protected_path(&path) {
        return Err(format!("受系统保护的路径，拒绝删除：{}", path.display()));
    }

    // 注意：macOS 原生 /usr/bin/trash 不支持 `--` 选项终止符（会把 `--` 当成文件名报错），
    // 上方已强制校验 path 为绝对路径（必以 `/` 开头），天然免疫 `-` 前缀选项注入。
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
    let output = Command::new("/usr/bin/osascript")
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
    if path_str.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err("路径包含非法控制字符，拒绝删除".into());
    }
    let path = expand_home(path_str);
    if !path.is_absolute() {
        return Err(format!("仅支持绝对路径删除：{}", path.display()));
    }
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
    let status = Command::new("/usr/bin/open")
        .args(["-R", "--"])
        .arg(&path)
        .status()
        .map_err(|e| format!("无法调用 open: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err("在 Finder 中显示失败".into())
    }
}
