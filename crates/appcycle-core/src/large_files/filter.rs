//! 大文件雷达纯过滤引擎：按类别、陈旧天数与重复副本组筛选 `LargeFilesReport`。

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, current_locale};
use crate::large_files::duplicates::DuplicateFileGroup;
use crate::large_files::{LargeFileKind, LargeFilesReport};
use crate::plist_safe::sanitize_terminal_text;

/// 大文件查询过滤条件。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LargeFileQueryFilter {
    pub kind: Option<LargeFileKind>,
    pub stale_days: Option<u32>,
    pub duplicates_only: bool,
}

/// 大小写不敏感解析 CLI `--kind` 大文件分类参数。
pub fn parse_large_file_kind_arg(raw: &str) -> Result<LargeFileKind, String> {
    let loc = current_locale();
    let trimmed = raw.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "ai" | "ai-model" => Ok(LargeFileKind::AiModel),
        "video" => Ok(LargeFileKind::Video),
        "archive" => Ok(LargeFileKind::Archive),
        "dmg" | "disk-image" => Ok(LargeFileKind::DiskImage),
        "audio" => Ok(LargeFileKind::Audio),
        "doc" | "document" => Ok(LargeFileKind::Document),
        "other" => Ok(LargeFileKind::Other),
        _ => {
            let safe = sanitize_terminal_text(trimmed);
            Err(match loc {
                Locale::ZhHans => format!(
                    "无效的 --kind 分类 \"{}\"（支持：video, archive, dmg, disk-image, audio, doc, document, ai, ai-model, other）",
                    safe
                ),
                Locale::En => format!(
                    "Invalid --kind value \"{}\" (supported: video, archive, dmg, disk-image, audio, doc, document, ai, ai-model, other)",
                    safe
                ),
            })
        }
    }
}

fn collect_duplicate_member_paths(groups: &[DuplicateFileGroup]) -> HashSet<&str> {
    let mut paths = HashSet::new();
    for group in groups {
        for p in &group.paths {
            if !p.is_empty() {
                paths.insert(p.as_str());
            }
        }
        if !group.keep_path.is_empty() {
            paths.insert(group.keep_path.as_str());
        }
        for p in &group.redundant_paths {
            if !p.is_empty() {
                paths.insert(p.as_str());
            }
        }
    }
    paths
}

fn filter_duplicate_group(
    group: &DuplicateFileGroup,
    remaining_abs: &HashSet<&str>,
) -> Option<DuplicateFileGroup> {
    let mut matched = Vec::new();
    let mut seen = HashSet::new();

    if !group.paths.is_empty() {
        for p in &group.paths {
            if remaining_abs.contains(p.as_str()) && seen.insert(p.as_str()) {
                matched.push(p.clone());
            }
        }
    } else {
        for p in std::iter::once(&group.keep_path).chain(group.redundant_paths.iter()) {
            if !p.is_empty() && remaining_abs.contains(p.as_str()) && seen.insert(p.as_str()) {
                matched.push(p.clone());
            }
        }
    }

    if matched.len() < 2 {
        return None;
    }

    let keep_path =
        if !group.keep_path.is_empty() && remaining_abs.contains(group.keep_path.as_str()) {
            group.keep_path.clone()
        } else {
            matched[0].clone()
        };

    let redundant_paths: Vec<String> = matched
        .iter()
        .filter(|p| p.as_str() != keep_path.as_str())
        .cloned()
        .collect();
    let reclaimable_bytes = group
        .size_bytes
        .saturating_mul(redundant_paths.len() as u64);

    Some(DuplicateFileGroup {
        group_id: 0,
        size_bytes: group.size_bytes,
        paths: matched,
        keep_path,
        redundant_paths,
        reclaimable_bytes,
    })
}

/// 纯函数过滤 `LargeFilesReport`，同步重算 `total_bytes` 与匹配的 `duplicate_groups`。
pub fn filter_large_files_report(
    report: &LargeFilesReport,
    filter: &LargeFileQueryFilter,
) -> LargeFilesReport {
    let dup_members = if filter.duplicates_only {
        collect_duplicate_member_paths(&report.duplicate_groups)
    } else {
        HashSet::new()
    };

    let items: Vec<_> = report
        .items
        .iter()
        .filter(|item| {
            filter.kind.is_none_or(|k| item.kind == k)
                && filter.stale_days.is_none_or(|d| item.age_days >= d)
                && (!filter.duplicates_only || dup_members.contains(item.abs_path.as_str()))
        })
        .cloned()
        .collect();

    let total_bytes = items
        .iter()
        .map(|i| i.size_bytes)
        .fold(0u64, u64::saturating_add);

    let remaining_abs: HashSet<&str> = items.iter().map(|i| i.abs_path.as_str()).collect();
    let mut duplicate_groups: Vec<DuplicateFileGroup> = report
        .duplicate_groups
        .iter()
        .filter_map(|g| filter_duplicate_group(g, &remaining_abs))
        .collect();

    for (idx, group) in duplicate_groups.iter_mut().enumerate() {
        group.group_id = idx + 1;
    }

    LargeFilesReport {
        roots: report.roots.clone(),
        min_bytes: report.min_bytes,
        scanned_files: report.scanned_files,
        truncated: report.truncated,
        total_bytes,
        items,
        duplicate_groups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::large_files::LargeFileItem;
    use crate::large_files::duplicates::total_duplicate_reclaimable_bytes;

    fn make_item(
        id: usize,
        abs_path: &str,
        kind: LargeFileKind,
        size: u64,
        age_days: u32,
    ) -> LargeFileItem {
        let name = abs_path.rsplit('/').next().unwrap_or(abs_path).to_string();
        LargeFileItem {
            id,
            name,
            path: abs_path.to_string(),
            abs_path: abs_path.to_string(),
            kind,
            size_bytes: size,
            age_days,
            age_label: format!("{age_days}d"),
            selected: false,
        }
    }

    fn sample_report() -> LargeFilesReport {
        let items = vec![
            make_item(1, "/tmp/model-a.gguf", LargeFileKind::AiModel, 400, 90),
            make_item(2, "/tmp/model-b.gguf", LargeFileKind::AiModel, 400, 60),
            make_item(3, "/tmp/model-c.gguf", LargeFileKind::AiModel, 400, 5),
            make_item(4, "/tmp/clip-1.mp4", LargeFileKind::Video, 300, 45),
            make_item(5, "/tmp/clip-2.mp4", LargeFileKind::Video, 300, 45),
            make_item(6, "/tmp/notes.pdf", LargeFileKind::Document, 100, 10),
        ];
        let duplicate_groups = vec![
            DuplicateFileGroup {
                group_id: 1,
                size_bytes: 400,
                paths: vec![
                    "/tmp/model-c.gguf".to_string(),
                    "/tmp/model-b.gguf".to_string(),
                    "/tmp/model-a.gguf".to_string(),
                ],
                keep_path: "/tmp/model-c.gguf".to_string(),
                redundant_paths: vec![
                    "/tmp/model-b.gguf".to_string(),
                    "/tmp/model-a.gguf".to_string(),
                ],
                reclaimable_bytes: 800,
            },
            DuplicateFileGroup {
                group_id: 2,
                size_bytes: 300,
                paths: vec!["/tmp/clip-1.mp4".to_string(), "/tmp/clip-2.mp4".to_string()],
                keep_path: "/tmp/clip-1.mp4".to_string(),
                redundant_paths: vec!["/tmp/clip-2.mp4".to_string()],
                reclaimable_bytes: 300,
            },
        ];
        LargeFilesReport {
            roots: vec!["~/Downloads".to_string()],
            min_bytes: 100,
            scanned_files: 20,
            truncated: false,
            total_bytes: 1900,
            items,
            duplicate_groups,
        }
    }

    #[test]
    fn parse_large_file_kind_arg_accepts_all_aliases_case_insensitively() {
        assert_eq!(parse_large_file_kind_arg("ai"), Ok(LargeFileKind::AiModel));
        assert_eq!(
            parse_large_file_kind_arg(" AI-Model "),
            Ok(LargeFileKind::AiModel)
        );
        assert_eq!(parse_large_file_kind_arg("VIDEO"), Ok(LargeFileKind::Video));
        assert_eq!(
            parse_large_file_kind_arg("Archive"),
            Ok(LargeFileKind::Archive)
        );
        assert_eq!(
            parse_large_file_kind_arg("DMG"),
            Ok(LargeFileKind::DiskImage)
        );
        assert_eq!(
            parse_large_file_kind_arg("disk-image"),
            Ok(LargeFileKind::DiskImage)
        );
        assert_eq!(parse_large_file_kind_arg("audio"), Ok(LargeFileKind::Audio));
        assert_eq!(
            parse_large_file_kind_arg("DOC"),
            Ok(LargeFileKind::Document)
        );
        assert_eq!(
            parse_large_file_kind_arg("document"),
            Ok(LargeFileKind::Document)
        );
        assert_eq!(parse_large_file_kind_arg("other"), Ok(LargeFileKind::Other));
    }

    #[test]
    fn parse_large_file_kind_arg_rejects_empty_and_unknown_values() {
        assert!(parse_large_file_kind_arg("").is_err());
        assert!(parse_large_file_kind_arg("   ").is_err());
        assert!(parse_large_file_kind_arg("executable").is_err());
        assert!(parse_large_file_kind_arg("video\x1b[31m").is_err());
    }

    #[test]
    fn filter_by_kind_updates_items_total_bytes_and_duplicate_groups() {
        let report = sample_report();
        let filtered = filter_large_files_report(
            &report,
            &LargeFileQueryFilter {
                kind: Some(LargeFileKind::Video),
                stale_days: None,
                duplicates_only: false,
            },
        );
        assert_eq!(filtered.items.len(), 2);
        assert_eq!(filtered.total_bytes, 600);
        assert_eq!(filtered.duplicate_groups.len(), 1);
        assert_eq!(filtered.duplicate_groups[0].group_id, 1);
        assert_eq!(
            total_duplicate_reclaimable_bytes(&filtered.duplicate_groups),
            300
        );
    }

    #[test]
    fn filter_by_stale_days_recomputes_duplicate_keep_and_reclaimable() {
        let report = sample_report();
        // stale_days = 45 excludes model-c.gguf (5d, original keep_path) and notes.pdf (10d).
        let filtered = filter_large_files_report(
            &report,
            &LargeFileQueryFilter {
                kind: None,
                stale_days: Some(45),
                duplicates_only: false,
            },
        );
        assert_eq!(filtered.items.len(), 4);
        assert_eq!(filtered.total_bytes, 1400);
        assert_eq!(filtered.duplicate_groups.len(), 2);
        // Group 1 lost model-c.gguf, so model-b.gguf becomes keep_path and only model-a.gguf is redundant.
        assert_eq!(filtered.duplicate_groups[0].keep_path, "/tmp/model-b.gguf");
        assert_eq!(
            filtered.duplicate_groups[0].redundant_paths,
            vec!["/tmp/model-a.gguf"]
        );
        assert_eq!(filtered.duplicate_groups[0].reclaimable_bytes, 400);
        assert_eq!(
            total_duplicate_reclaimable_bytes(&filtered.duplicate_groups),
            700
        );
    }

    #[test]
    fn filter_by_stale_days_drops_singleton_duplicate_group() {
        let report = sample_report();
        // stale_days = 90 keeps only model-a.gguf; no group has >= 2 remaining copies.
        let filtered = filter_large_files_report(
            &report,
            &LargeFileQueryFilter {
                kind: None,
                stale_days: Some(90),
                duplicates_only: true,
            },
        );
        assert_eq!(filtered.items.len(), 1);
        assert_eq!(filtered.items[0].abs_path, "/tmp/model-a.gguf");
        assert_eq!(filtered.total_bytes, 400);
        assert!(filtered.duplicate_groups.is_empty());
        assert_eq!(
            total_duplicate_reclaimable_bytes(&filtered.duplicate_groups),
            0
        );
    }

    #[test]
    fn filter_duplicates_only_excludes_unique_files_and_combined_filter_empty() {
        let report = sample_report();
        let dup_only = filter_large_files_report(
            &report,
            &LargeFileQueryFilter {
                kind: None,
                stale_days: None,
                duplicates_only: true,
            },
        );
        assert_eq!(dup_only.items.len(), 5);
        assert_eq!(dup_only.total_bytes, 1800);
        assert_eq!(
            total_duplicate_reclaimable_bytes(&dup_only.duplicate_groups),
            1100
        );

        let empty = filter_large_files_report(
            &report,
            &LargeFileQueryFilter {
                kind: Some(LargeFileKind::Document),
                stale_days: None,
                duplicates_only: true,
            },
        );
        assert!(empty.items.is_empty());
        assert_eq!(empty.total_bytes, 0);
        assert!(empty.duplicate_groups.is_empty());
        assert_eq!(
            total_duplicate_reclaimable_bytes(&empty.duplicate_groups),
            0
        );
    }
}
