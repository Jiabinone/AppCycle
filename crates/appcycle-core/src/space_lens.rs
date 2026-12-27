use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{
    allocated_file_bytes, dir_size_bounded, expand_home, home_dir, shorten_home,
};
use crate::trash::{is_protected_path, move_to_trash, remove_permanently};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub ratio: f32,
    pub protected: bool,
    pub color: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SpaceSnapshot {
    pub root_path: String,
    pub root_label: String,
    pub total_bytes: u64,
    pub entries: Vec<SpaceEntry>,
}

const TREEMAP_PALETTE: &[u32] = &[
    0x2563eb, 0x0ea5e9, 0x8b5cf6, 0x10b981, 0xf59e0b, 0xec4899, 0x06b6d4, 0xf97316, 0x6366f1,
    0x14b8a6,
];

/// 返回空间透视快捷入口目录列表（自动过滤不存在的路径）。
pub fn preset_space_roots() -> Vec<(String, String)> {
    let mut roots = Vec::new();
    if let Some(home) = home_dir() {
        let items = [
            (crate::i18n::pick("主目录 ~", "Home ~"), home.clone()),
            (
                crate::i18n::pick("下载 Downloads", "Downloads"),
                home.join("Downloads"),
            ),
            (
                crate::i18n::pick("资源库 ~/Library", "Library ~/Library"),
                home.join("Library"),
            ),
            (
                crate::i18n::pick("文稿 Documents", "Documents"),
                home.join("Documents"),
            ),
        ];
        for (label, p) in items {
            if p.is_dir() {
                roots.push((label.to_string(), shorten_home(&p)));
            }
        }
    }
    if Path::new("/Applications").is_dir() {
        roots.push((
            crate::i18n::pick("应用程序 /Applications", "Applications /Applications").into(),
            "/Applications".into(),
        ));
    }
    roots
}

/// 保护系统关键目录及用户高敏隐私目录（Keychains / Mail / Messages / 浏览器配置 / .ssh / .gnupg / .aws / .kube 等）。
pub fn is_space_protected_path(path: &Path) -> bool {
    if is_protected_path(path) {
        return true;
    }
    let Some(home) = home_dir() else {
        return false;
    };
    let mut candidate_paths = vec![
        path.to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string(),
    ];
    if let Ok(canon) = path.canonicalize() {
        let c_low = canon
            .to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string();
        if !candidate_paths.contains(&c_low) {
            candidate_paths.push(c_low);
        }
    }
    let mut home_roots = vec![
        home.to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string(),
    ];
    if let Ok(h_canon) = home.canonicalize() {
        let hc_low = h_canon
            .to_string_lossy()
            .to_lowercase()
            .trim_end_matches('/')
            .to_string();
        if !home_roots.contains(&hc_low) {
            home_roots.push(hc_low);
        }
    }
    const SENSITIVE_REL: &[&str] = &[
        "library/keychains",
        "library/mail",
        "library/messages",
        "library/accounts",
        "library/cookies",
        "library/safari",
        "library/application support/com.apple.tcc",
        "library/application support/com.appcycle.desktop",
        "library/application support/google/chrome",
        "library/application support/microsoft edge",
        "library/application support/bravesoftware",
        "library/application support/arc",
        "library/caches/ac_r",
        ".ssh",
        ".gnupg",
        ".aws",
        ".kube",
        ".config/appcycle",
    ];
    candidate_paths.iter().any(|low| {
        home_roots.iter().any(|h_low| {
            SENSITIVE_REL.iter().any(|rel| {
                let target = format!("{}/{}", h_low, rel);
                low == &target || low.starts_with(&format!("{}/", target))
            })
        })
    })
}

/// 并行统计指定目录下直接子项的真实磁盘占用（基于 `st_blocks * 512`），供 GPUI 空间透视渲染。
pub fn scan_space_directory(root_spec: &str) -> Result<SpaceSnapshot, String> {
    let root = expand_home(root_spec);
    if !root.is_dir() {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("目录不存在或无法访问：{}", root_spec),
            crate::i18n::Locale::En => {
                format!("Directory does not exist or is inaccessible: {}", root_spec)
            }
        });
    }
    let read_dir = std::fs::read_dir(&root).map_err(|e| match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!("读取目录失败：{}", e),
        crate::i18n::Locale::En => format!("Failed to read directory: {}", e),
    })?;
    let mut children: Vec<(String, PathBuf, bool)> = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.is_empty() {
            continue;
        }
        children.push((name, path, meta.is_dir()));
    }

    // 最多 6 路并发统计，避免在 ~/Library 等大目录下串行阻塞
    let workers = 6usize;
    let chunk_size = (children.len() / workers).max(1);
    let mut entries: Vec<SpaceEntry> = std::thread::scope(|s| {
        let mut handles = Vec::new();
        for chunk in children.chunks(chunk_size) {
            handles.push(s.spawn(move || {
                let mut local = Vec::new();
                for (name, path, is_dir) in chunk {
                    let size_bytes = if *is_dir {
                        dir_size_bounded(path, 60_000)
                    } else {
                        std::fs::symlink_metadata(path)
                            .map(|m| allocated_file_bytes(&m))
                            .unwrap_or(0)
                    };
                    if size_bytes == 0 {
                        continue;
                    }
                    let protected = is_space_protected_path(path);
                    local.push(SpaceEntry {
                        name: name.clone(),
                        path: shorten_home(path),
                        is_dir: *is_dir,
                        size_bytes,
                        ratio: 0.0,
                        protected,
                        color: 0x2563eb,
                    });
                }
                local
            }));
        }
        let mut all = Vec::new();
        for h in handles {
            if let Ok(part) = h.join() {
                all.extend(part);
            }
        }
        all
    });

    entries.sort_by_key(|e| std::cmp::Reverse(e.size_bytes));
    let total_bytes: u64 = entries.iter().map(|e| e.size_bytes).sum();
    let denom = total_bytes.max(1) as f64;
    for (idx, item) in entries.iter_mut().enumerate() {
        item.ratio = (item.size_bytes as f64 / denom) as f32;
        item.color = TREEMAP_PALETTE[idx % TREEMAP_PALETTE.len()];
    }

    Ok(SpaceSnapshot {
        root_path: shorten_home(&root),
        root_label: root
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "/".into()),
        total_bytes,
        entries,
    })
}

/// 返回空间透视的面包屑路径段 `Vec<(显示名, 路径)>`。
pub fn space_breadcrumbs(root_spec: &str) -> Vec<(String, String)> {
    let full = expand_home(root_spec);
    let home = home_dir();
    let mut crumbs = Vec::new();

    if let Some(ref h) = home
        && let Ok(rel) = full.strip_prefix(h)
    {
        crumbs.push(("~".to_string(), "~".to_string()));
        let mut acc = h.clone();
        for comp in rel.components() {
            let seg = comp.as_os_str().to_string_lossy().to_string();
            acc.push(&seg);
            crumbs.push((seg, shorten_home(&acc)));
        }
        return crumbs;
    }

    let mut acc = PathBuf::new();
    for comp in full.components() {
        acc.push(comp.as_os_str());
        let seg = comp.as_os_str().to_string_lossy().to_string();
        crumbs.push((seg, acc.to_string_lossy().to_string()));
    }
    crumbs
}

/// 在空间透视中安全移除选中目录或文件（严格受 `is_protected_path` 与拒软链保护）。
pub fn delete_space_entry(path_spec: &str, use_trash: bool) -> Result<(), String> {
    if path_spec.trim().is_empty()
        || Path::new(path_spec)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(crate::i18n::pick("无效路径", "Invalid path").into());
    }
    let full = expand_home(path_spec);
    let meta =
        std::fs::symlink_metadata(&full).map_err(|e| match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("无法访问目标：{}", e),
            crate::i18n::Locale::En => format!("Unable to access target: {}", e),
        })?;
    if meta.file_type().is_symlink() {
        return Err(
            crate::i18n::pick("拒绝删除符号链接", "Refusing to delete symbolic link").into(),
        );
    }
    if is_space_protected_path(&full) {
        return Err(crate::i18n::pick(
            "目标属于受保护的系统或敏感隐私目录，已拒绝删除",
            "Target is a protected system or sensitive privacy directory; deletion denied",
        )
        .into());
    }
    let canon = full
        .canonicalize()
        .map_err(|e| match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("规范化路径失败：{}", e),
            crate::i18n::Locale::En => format!("Failed to canonicalize path: {}", e),
        })?;
    if is_space_protected_path(&canon) {
        return Err(crate::i18n::pick(
            "规范化路径命中受保护目录，已拒绝删除",
            "Resolved path points to a protected directory; deletion denied",
        )
        .into());
    }
    let canon_str = canon.to_string_lossy().to_string();
    if use_trash {
        move_to_trash(&canon_str)
    } else {
        remove_permanently(&canon_str)
    }
}
