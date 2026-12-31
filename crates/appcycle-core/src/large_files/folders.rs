use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::fs_utils::shorten_home;
use crate::large_files::{LargeFileItem, LargeFileKind};

/// 单个父目录的大文件聚合热点统计。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LargeFileFolderHotspot {
    pub folder_path: String,
    pub display_path: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub share_ratio: f32,
    pub dominant_kind: LargeFileKind,
}

const KIND_PRIORITY: [LargeFileKind; 7] = [
    LargeFileKind::AiModel,
    LargeFileKind::Video,
    LargeFileKind::Archive,
    LargeFileKind::DiskImage,
    LargeFileKind::Audio,
    LargeFileKind::Document,
    LargeFileKind::Other,
];

fn kind_slot(kind: LargeFileKind) -> usize {
    match kind {
        LargeFileKind::AiModel => 0,
        LargeFileKind::Video => 1,
        LargeFileKind::Archive => 2,
        LargeFileKind::DiskImage => 3,
        LargeFileKind::Audio => 4,
        LargeFileKind::Document => 5,
        LargeFileKind::Other => 6,
    }
}

fn parent_folder_of(item: &LargeFileItem) -> Option<&Path> {
    Path::new(&item.abs_path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
}

#[derive(Default)]
struct FolderAccumulator {
    display_path: String,
    file_count: usize,
    total_bytes: u64,
    kind_bytes: [u64; 7],
    kind_counts: [usize; 7],
}

impl FolderAccumulator {
    fn dominant_kind(&self) -> LargeFileKind {
        let mut best_idx = 6usize;
        let mut best_key = (0u64, 0usize, 0usize);
        for (idx, _) in KIND_PRIORITY.iter().enumerate() {
            let key = (
                self.kind_bytes[idx],
                self.kind_counts[idx],
                usize::MAX - idx,
            );
            if key > best_key {
                best_key = key;
                best_idx = idx;
            }
        }
        KIND_PRIORITY[best_idx]
    }
}

/// 按父目录聚合大文件占用的空间热点，按 `total_bytes` 降序、`folder_path` 字典序返回前 `max_folders` 项。
pub fn aggregate_large_file_folders(
    items: &[LargeFileItem],
    max_folders: usize,
) -> Vec<LargeFileFolderHotspot> {
    if items.is_empty() || max_folders == 0 {
        return Vec::new();
    }

    let grand_total_bytes = items
        .iter()
        .fold(0u64, |acc, item| acc.saturating_add(item.size_bytes));
    let mut grouped: HashMap<String, FolderAccumulator> = HashMap::new();

    for item in items {
        let Some(parent) = parent_folder_of(item) else {
            continue;
        };
        let folder_path = parent.to_string_lossy().to_string();
        let entry = grouped
            .entry(folder_path)
            .or_insert_with(|| FolderAccumulator {
                display_path: shorten_home(parent),
                ..Default::default()
            });
        entry.file_count = entry.file_count.saturating_add(1);
        entry.total_bytes = entry.total_bytes.saturating_add(item.size_bytes);
        let slot = kind_slot(item.kind);
        entry.kind_bytes[slot] = entry.kind_bytes[slot].saturating_add(item.size_bytes);
        entry.kind_counts[slot] = entry.kind_counts[slot].saturating_add(1);
    }

    let mut hotspots: Vec<LargeFileFolderHotspot> = grouped
        .into_iter()
        .map(|(folder_path, acc)| {
            let share_ratio = if grand_total_bytes > 0 {
                ((acc.total_bytes as f64) / (grand_total_bytes as f64)).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            LargeFileFolderHotspot {
                folder_path,
                display_path: acc.display_path.clone(),
                file_count: acc.file_count,
                total_bytes: acc.total_bytes,
                share_ratio,
                dominant_kind: acc.dominant_kind(),
            }
        })
        .collect();

    hotspots.sort_by(|a, b| {
        b.total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| a.folder_path.cmp(&b.folder_path))
    });
    hotspots.truncate(max_folders);
    hotspots
}

/// 判断单个大文件的父目录是否精确匹配所选热点目录。
pub fn item_matches_folder(item: &LargeFileItem, folder_path: &str) -> bool {
    if folder_path.is_empty() {
        return false;
    }
    parent_folder_of(item).is_some_and(|p| p == Path::new(folder_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_utils::home_dir;

    fn make_item(abs_path: &str, kind: LargeFileKind, size_bytes: u64) -> LargeFileItem {
        let name = Path::new(abs_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();
        LargeFileItem {
            id: 1,
            name,
            path: abs_path.to_string(),
            abs_path: abs_path.to_string(),
            kind,
            size_bytes,
            age_days: 10,
            age_label: "10d".to_string(),
            selected: false,
        }
    }

    #[test]
    fn empty_items_and_zero_max_return_empty() {
        assert!(aggregate_large_file_folders(&[], 5).is_empty());
        let items = vec![make_item("/tmp/a/model.gguf", LargeFileKind::AiModel, 100)];
        assert!(aggregate_large_file_folders(&items, 0).is_empty());
    }

    #[test]
    fn aggregates_sorts_computes_share_ratio_and_dominant_kind() {
        let items = vec![
            make_item("/tmp/alpha/a1.mp4", LargeFileKind::Video, 300),
            make_item("/tmp/alpha/a2.zip", LargeFileKind::Archive, 200),
            make_item("/tmp/beta/b1.gguf", LargeFileKind::AiModel, 400),
            make_item("/tmp/gamma/c1.dmg", LargeFileKind::DiskImage, 50),
            make_item("/tmp/gamma/c2.dmg", LargeFileKind::DiskImage, 50),
        ];

        let hotspots = aggregate_large_file_folders(&items, 5);
        assert_eq!(hotspots.len(), 3);

        // Total = 1000: alpha=500 (0.5), beta=400 (0.4), gamma=100 (0.1)
        assert_eq!(hotspots[0].folder_path, "/tmp/alpha");
        assert_eq!(hotspots[0].display_path, "/tmp/alpha");
        assert_eq!(hotspots[0].file_count, 2);
        assert_eq!(hotspots[0].total_bytes, 500);
        assert!((hotspots[0].share_ratio - 0.5).abs() < 1e-5);
        assert_eq!(hotspots[0].dominant_kind, LargeFileKind::Video);

        assert_eq!(hotspots[1].folder_path, "/tmp/beta");
        assert_eq!(hotspots[1].file_count, 1);
        assert_eq!(hotspots[1].total_bytes, 400);
        assert!((hotspots[1].share_ratio - 0.4).abs() < 1e-5);
        assert_eq!(hotspots[1].dominant_kind, LargeFileKind::AiModel);

        assert_eq!(hotspots[2].folder_path, "/tmp/gamma");
        assert_eq!(hotspots[2].file_count, 2);
        assert_eq!(hotspots[2].total_bytes, 100);
        assert!((hotspots[2].share_ratio - 0.1).abs() < 1e-5);
        assert_eq!(hotspots[2].dominant_kind, LargeFileKind::DiskImage);

        let sum_ratio: f32 = hotspots.iter().map(|h| h.share_ratio).sum();
        assert!((sum_ratio - 1.0).abs() < 1e-5);
    }

    #[test]
    fn tie_breaks_by_folder_path_and_truncates_to_max_folders() {
        let items = vec![
            make_item("/tmp/zeta/z.bin", LargeFileKind::Other, 200),
            make_item("/tmp/alpha/a.bin", LargeFileKind::Other, 200),
            make_item("/tmp/mid/m.bin", LargeFileKind::Other, 100),
        ];

        let top2 = aggregate_large_file_folders(&items, 2);
        assert_eq!(top2.len(), 2);
        assert_eq!(top2[0].folder_path, "/tmp/alpha");
        assert_eq!(top2[1].folder_path, "/tmp/zeta");
    }

    #[test]
    fn dominant_kind_tie_breaks_by_count_then_priority_and_zero_bytes_safe() {
        let items = vec![
            make_item("/tmp/tie/a.mp4", LargeFileKind::Video, 100),
            make_item("/tmp/tie/b.gguf", LargeFileKind::AiModel, 100),
            make_item("/tmp/zero/z1.pdf", LargeFileKind::Document, 0),
        ];

        let hotspots = aggregate_large_file_folders(&items, 5);
        assert_eq!(hotspots[0].folder_path, "/tmp/tie");
        assert_eq!(hotspots[0].dominant_kind, LargeFileKind::AiModel);
        assert_eq!(hotspots[1].folder_path, "/tmp/zero");
        assert_eq!(hotspots[1].share_ratio, 0.0);
        assert_eq!(hotspots[1].dominant_kind, LargeFileKind::Document);
    }

    #[test]
    fn shortens_home_display_path_when_under_home_dir() {
        let Some(home) = home_dir() else {
            return;
        };
        let path = home.join("Downloads/Models/qwen.gguf");
        let items = vec![make_item(
            &path.to_string_lossy(),
            LargeFileKind::AiModel,
            1024,
        )];
        let hotspots = aggregate_large_file_folders(&items, 5);
        assert_eq!(hotspots.len(), 1);
        assert_eq!(hotspots[0].display_path, "~/Downloads/Models");
    }

    #[test]
    fn item_matches_folder_checks_exact_parent() {
        let item = make_item("/tmp/Movies/sub/clip.mp4", LargeFileKind::Video, 100);
        assert!(item_matches_folder(&item, "/tmp/Movies/sub"));
        assert!(!item_matches_folder(&item, "/tmp/Movies"));
        assert!(!item_matches_folder(&item, "/tmp/Movies/sub2"));
        assert!(!item_matches_folder(&item, ""));
    }
}
