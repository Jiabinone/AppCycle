use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::fs_utils::expand_home;

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(not(target_os = "macos"))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

/// 栈式遍历目录树，通过单句柄 `O_NOFOLLOW` + `fchmod` 为当前用户拥有的只读目录（如 Go `~/go/pkg/mod` 的 `0555` 目录）补齐写权限，
/// 严禁跟随任何符号链接，避免误修改目录树外部文件权限。
fn make_tree_writable_nofollow(root: &Path) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(meta) = std::fs::symlink_metadata(&dir) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let mode = meta.permissions().mode();
        if mode & 0o200 == 0
            && let Ok(file) = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(O_NOFOLLOW_FLAG)
                .open(&dir)
        {
            let _ = file.set_permissions(std::fs::Permissions::from_mode(mode | 0o700));
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let child = entry.path();
            let Ok(cmeta) = std::fs::symlink_metadata(&child) else {
                continue;
            };
            if cmeta.file_type().is_symlink() {
                continue;
            }
            if cmeta.is_dir() {
                stack.push(child);
            }
        }
    }
}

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

/// 经 macOS Finder 原生 AppleScript 移入废纸篓（路径经 `argv` 传递，无脚本拼接注入）：
/// 当目标位于 `/Applications` 且属主为 `root:wheel`（常见于 `.pkg` / App Store 安装应用）时，
/// Finder 会自动弹出原生 Touch ID / 密码认证窗口完成删除，避免纯 CLI `/usr/bin/trash` 直接 Permission denied。
fn move_to_trash_via_finder(path: &Path) -> Result<(), String> {
    const SCRIPT: &str = r#"on run argv
        set targetPath to item 1 of argv
        tell application "Finder" to delete POSIX file targetPath
    end run"#;
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", SCRIPT, "--"])
        .arg(path)
        .output()
        .map_err(|e| format!("无法调用 osascript: {}", e))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "移入废纸篓失败（用户取消认证或项目仍被占用）".into()
        } else {
            stderr
        })
    }
}

/// 安全移入 macOS 废纸篓：
/// 优先使用系统内置 `/usr/bin/trash`（无阻塞式弹窗、支持撤销还原）；
/// 若遇到管理员属主权限不足或系统未提供 `/usr/bin/trash`，自动回退至 Finder 原生移入废纸篓（可自动唤起系统认证框）。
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
        let trash_err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        // 遇到 root 属主应用（.pkg / App Store）或权限不足时，回退由 Finder 弹出原生系统认证框移入废纸篓
        if move_to_trash_via_finder(&path).is_ok() {
            return Ok(());
        }
        return Err(if trash_err.is_empty() {
            "项目正在使用中或无权限移入废纸篓".into()
        } else {
            trash_err
        });
    }

    move_to_trash_via_finder(&path)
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
    let res = if meta.file_type().is_symlink() || meta.is_file() {
        std::fs::remove_file(&path)
    } else {
        match std::fs::remove_dir_all(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                // 如 Go 模块缓存（~/go/pkg/mod）等将目录设为 0555 只读；先不跟随软链补写权限再重试删除
                make_tree_writable_nofollow(&path);
                std::fs::remove_dir_all(&path)
            }
            Err(e) => Err(e),
        }
    };
    res.map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            "无权限删除（该目录或应用可能由管理员安装），建议在设置中开启「默认移入废纸篓」以唤起系统认证删除，或点「在 Finder 显示」手动删除".into()
        } else {
            format!("永久删除失败：{}", e)
        }
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_permanently_deletes_readonly_go_mod_tree_without_chmod_symlink_target() {
        let base = crate::update_verify::create_secure_temp_dir("appcycle-ro-tree")
            .expect("create temp dir");
        let outside = base.join("outside.txt");
        std::fs::write(&outside, b"keep").expect("write outside");
        std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o444))
            .expect("chmod outside");

        let mod_root = base.join("mod");
        let pkg_dir = mod_root.join("gopkg.in/demo@v1.0.0");
        std::fs::create_dir_all(&pkg_dir).expect("mkdir pkg");
        let ro_file = pkg_dir.join("go.mod");
        std::fs::write(&ro_file, b"module demo\n").expect("write ro file");
        std::os::unix::fs::symlink(&outside, pkg_dir.join("link_outside")).expect("symlink");

        // 模拟 Go mod cache：文件 0444、目录 0555
        std::fs::set_permissions(&ro_file, std::fs::Permissions::from_mode(0o444))
            .expect("chmod ro_file");
        std::fs::set_permissions(&pkg_dir, std::fs::Permissions::from_mode(0o555))
            .expect("chmod pkg_dir");

        remove_permanently(&mod_root.to_string_lossy()).expect("should delete readonly tree");
        assert!(!mod_root.exists());
        assert!(outside.exists());
        let out_mode = std::fs::symlink_metadata(&outside)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(out_mode, 0o444, "不得修改符号链接指向的外部文件权限");

        let _ = std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o600));
        let _ = std::fs::remove_dir_all(&base);
    }
}
