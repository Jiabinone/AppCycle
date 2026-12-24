use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::fs_utils::{age_from_path, dir_size_bounded, home_dir, shorten_home};
use crate::models::{CleanupItem, CleanupKind};

const MIN_SPECIAL_BYTES: u64 = 20 * 1024 * 1024; // >= 20 MB

fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
}

/// 扫描 Xcode 归档/模拟器、Docker/OrbStack 容器数据以及 AI 本地大模型（Ollama / HuggingFace / LM Studio）缓存。
/// 安全原则：全部条目默认 `selected: false`，且绝不参与自动清理，必须由用户显式勾选并二次确认。
pub fn scan_special_cleanup_items(
    start_id: usize,
    seen_paths: &mut HashSet<PathBuf>,
) -> Vec<CleanupItem> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    let mut next_id = start_id;

    // 1. Xcode / iOS 模拟器专项
    let xcode_targets = [
        (
            "Xcode Archives 归档包",
            home.join("Library/Developer/Xcode/Archives"),
        ),
        (
            "Xcode iOS DeviceSupport 调试符号",
            home.join("Library/Developer/Xcode/iOS DeviceSupport"),
        ),
        (
            "Xcode CoreSimulator 模拟器设备镜像",
            home.join("Library/Developer/CoreSimulator/Devices"),
        ),
    ];
    for (label, path) in xcode_targets {
        if !is_real_dir(&path) || !seen_paths.insert(path.clone()) {
            continue;
        }
        let size_bytes = dir_size_bounded(&path, 50_000);
        if size_bytes < MIN_SPECIAL_BYTES {
            continue;
        }
        let (_, age_label) = age_from_path(&path);
        items.push(CleanupItem {
            id: next_id,
            name: label.into(),
            path: shorten_home(&path),
            kind: CleanupKind::Xcode,
            size_bytes,
            age_label,
            selected: false,
        });
        next_id += 1;
    }

    // 2. Docker / OrbStack 容器与构建缓存
    let container_targets = [
        ("Docker Buildx 构建缓存", home.join(".docker/buildx")),
        (
            "Docker Desktop 虚拟磁盘数据（谨慎：建议先用 docker system prune）",
            home.join("Library/Containers/com.docker.docker/Data/vms"),
        ),
        (
            "OrbStack 容器与虚拟机数据（谨慎：建议先用 orb delete / docker prune）",
            home.join(".orbstack/data"),
        ),
    ];
    for (label, path) in container_targets {
        if !is_real_dir(&path) || !seen_paths.insert(path.clone()) {
            continue;
        }
        let size_bytes = dir_size_bounded(&path, 40_000);
        if size_bytes < MIN_SPECIAL_BYTES {
            continue;
        }
        let (_, age_label) = age_from_path(&path);
        items.push(CleanupItem {
            id: next_id,
            name: label.into(),
            path: shorten_home(&path),
            kind: CleanupKind::Container,
            size_bytes,
            age_label,
            selected: false,
        });
        next_id += 1;
    }

    // 3. AI 本地模型专项：Ollama / HuggingFace Hub / LM Studio
    let ollama_blobs = home.join(".ollama/models/blobs");
    if is_real_dir(&ollama_blobs) && seen_paths.insert(ollama_blobs.clone()) {
        let size_bytes = dir_size_bounded(&ollama_blobs, 20_000);
        if size_bytes >= MIN_SPECIAL_BYTES {
            let model_count = count_ollama_manifests(&home.join(".ollama/models/manifests"));
            let label = if model_count > 0 {
                format!("Ollama 本地大模型权重（{} 个模型）", model_count)
            } else {
                "Ollama 本地大模型权重".into()
            };
            let (_, age_label) = age_from_path(&ollama_blobs);
            items.push(CleanupItem {
                id: next_id,
                name: label,
                path: shorten_home(&ollama_blobs),
                kind: CleanupKind::AiModel,
                size_bytes,
                age_label,
                selected: false,
            });
            next_id += 1;
        }
    }

    // HuggingFace Hub 逐模型列出（每个 models--org--name 独立展示，方便精确勾选删旧模型）
    let hf_hub = home.join(".cache/huggingface/hub");
    if is_real_dir(&hf_hub)
        && let Ok(entries) = std::fs::read_dir(&hf_hub)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_real_dir(&path) {
                continue;
            }
            let raw = entry.file_name().to_string_lossy().to_string();
            if !raw.starts_with("models--") && !raw.starts_with("datasets--") {
                continue;
            }
            if !seen_paths.insert(path.clone()) {
                continue;
            }
            let size_bytes = dir_size_bounded(&path, 20_000);
            if size_bytes < MIN_SPECIAL_BYTES {
                continue;
            }
            let pretty = raw
                .trim_start_matches("models--")
                .trim_start_matches("datasets--")
                .replace("--", "/");
            let prefix = if raw.starts_with("datasets--") {
                "HuggingFace 数据集"
            } else {
                "HuggingFace 模型"
            };
            let (_, age_label) = age_from_path(&path);
            items.push(CleanupItem {
                id: next_id,
                name: format!("{} · {}", prefix, pretty),
                path: shorten_home(&path),
                kind: CleanupKind::AiModel,
                size_bytes,
                age_label,
                selected: false,
            });
            next_id += 1;
        }
    }

    // LM Studio 模型目录
    let lmstudio_dirs = [
        home.join(".cache/lm-studio/models"),
        home.join(".lmstudio/models"),
    ];
    for dir in lmstudio_dirs {
        if !is_real_dir(&dir) || !seen_paths.insert(dir.clone()) {
            continue;
        }
        let size_bytes = dir_size_bounded(&dir, 20_000);
        if size_bytes < MIN_SPECIAL_BYTES {
            continue;
        }
        let (_, age_label) = age_from_path(&dir);
        items.push(CleanupItem {
            id: next_id,
            name: "LM Studio 本地大模型目录".into(),
            path: shorten_home(&dir),
            kind: CleanupKind::AiModel,
            size_bytes,
            age_label,
            selected: false,
        });
        next_id += 1;
    }

    items
}

fn count_ollama_manifests(root: &PathBuf) -> usize {
    if !root.is_dir() {
        return 0;
    }
    walkdir::WalkDir::new(root)
        .max_depth(5)
        .follow_links(false)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .count()
}
