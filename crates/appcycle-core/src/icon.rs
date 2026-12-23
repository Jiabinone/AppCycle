use std::path::{Path, PathBuf};
use std::process::Command;

use crate::fs_utils::home_dir;

fn icon_cache_dir() -> Option<PathBuf> {
    let dir = home_dir()?.join("Library/Caches/com.appcycle.desktop/icons");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

/// 清空本地提取缓存的应用图标目录。
pub fn clear_icon_cache() -> Result<usize, String> {
    let Some(dir) = home_dir().map(|h| h.join("Library/Caches/com.appcycle.desktop/icons")) else {
        return Err("无法定位缓存目录".into());
    };
    if !dir.exists() {
        return Ok(0);
    }
    let mut removed = 0usize;
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| format!("读取缓存目录失败: {}", e))?
        .flatten()
    {
        if std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// 从 `.app/Contents/Resources` 提取并转换图标为缓存 `128x128` PNG。
pub fn extract_app_icon(
    app_path: &Path,
    bundle_id: &str,
    icon_file: Option<&str>,
) -> Option<PathBuf> {
    let cache_dir = icon_cache_dir()?;
    let safe_key: String = bundle_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let out_png = cache_dir.join(format!("{}.png", safe_key));
    if out_png.exists() {
        return Some(out_png);
    }

    let resources = app_path.join("Contents/Resources");
    let mut candidates = Vec::new();
    if let Some(name) = icon_file {
        let trimmed = name.trim();
        if is_safe_bundle_relative_name(trimmed) {
            let with_ext = if trimmed.ends_with(".icns") {
                trimmed.to_string()
            } else {
                format!("{}.icns", trimmed)
            };
            candidates.push(resources.join(with_ext));
        }
    }
    candidates.push(resources.join("AppIcon.icns"));
    candidates.push(resources.join("icon.icns"));

    let app_canon = app_path.canonicalize().ok()?;
    let icns_path = candidates
        .into_iter()
        .find(|p| is_regular_file_within(p, &app_canon))
        .or_else(|| {
            std::fs::read_dir(&resources)
                .ok()?
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.extension().and_then(|s| s.to_str()) == Some("icns")
                        && is_regular_file_within(p, &app_canon)
                })
        })?;

    let status = Command::new("/usr/bin/sips")
        .args(["-s", "format", "png", "-Z", "128"])
        .arg(&icns_path)
        .arg("--out")
        .arg(&out_png)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok()?;

    if status.success() && out_png.exists() {
        Some(out_png)
    } else {
        None
    }
}

/// 校验来自 `Info.plist` 的单层文件名不包含路径分隔符、`..` 或控制字符，防止 `Path::join` 越界。
pub fn is_safe_bundle_relative_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.chars().any(|c| c.is_control())
}

fn is_regular_file_within(candidate: &Path, bundle_canon: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(candidate) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return false;
    }
    candidate
        .canonicalize()
        .is_ok_and(|c| c.starts_with(bundle_canon))
}
