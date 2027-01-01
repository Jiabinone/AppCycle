use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::fs_utils::escape_markdown_cell;
use crate::i18n::{Locale, pick_for};
use crate::plist_safe::sanitize_terminal_text;

use super::{RollbackSnapshot, delete_rollback_snapshot};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RollbackVaultSummary {
    pub total_snapshots: usize,
    pub app_count: usize,
    pub total_bytes: u64,
    pub orphan_count: usize,
    pub prunable_count: usize,
    pub prunable_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RollbackPruneReport {
    pub deleted_count: usize,
    pub reclaimed_bytes: u64,
    pub errors: Vec<String>,
}

fn normalized_bundle_id(bundle_id: &str) -> String {
    bundle_id.trim().to_ascii_lowercase()
}

/// 先匹配应用，随后按标识选择最新版本。无标识的旧记录无法分组，逐条保留。
pub fn query_rollbacks(
    mut snapshots: Vec<RollbackSnapshot>,
    app: Option<&str>,
    latest: bool,
) -> Vec<RollbackSnapshot> {
    if let Some(raw) = app {
        let query = raw.trim().to_lowercase();
        snapshots.retain(|snap| {
            !query.is_empty()
                && (snap.bundle_id.trim().eq_ignore_ascii_case(&query)
                    || snap.app_name.trim().to_lowercase() == query)
        });
    }
    if latest {
        snapshots.sort_by(|a, b| {
            b.created_ts
                .cmp(&a.created_ts)
                .then_with(|| b.id.cmp(&a.id))
        });
        let mut seen = HashSet::new();
        snapshots.retain(|snap| {
            let id = normalized_bundle_id(&snap.bundle_id);
            id.is_empty() || seen.insert(id)
        });
    }
    snapshots
}

/// 按选中范围生成只读版本清单，不包含本机备份目录。
pub fn format_rollbacks_markdown(snapshots: &[RollbackSnapshot], loc: Locale) -> String {
    use std::fmt::Write as _;

    let title = pick_for(loc, "应用回滚快照", "App Rollback Snapshots");
    let mut out = format!("# {title}\n\n");
    if snapshots.is_empty() {
        let empty = pick_for(loc, "暂无匹配的快照。", "No matching snapshots.");
        let _ = writeln!(out, "{empty}");
        return out;
    }
    out.push_str(pick_for(
        loc,
        "| 应用 | Bundle ID | 版本 | 创建时间 | 大小 |\n",
        "| App | Bundle ID | Version | Created | Size |\n",
    ));
    out.push_str("| --- | --- | --- | --- | ---: |\n");
    let cell = |value: &str| escape_markdown_cell(&sanitize_terminal_text(value));
    for snap in snapshots {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            cell(&snap.app_name),
            cell(&snap.bundle_id),
            cell(&snap.version),
            cell(&snap.created_label),
            crate::format_size(snap.size_bytes)
        );
    }
    out
}

fn build_lower_installed_set(installed_bundle_ids: &HashSet<String>) -> HashSet<String> {
    installed_bundle_ids
        .iter()
        .map(|id| normalized_bundle_id(id))
        .filter(|id| !id.is_empty())
        .collect()
}

pub fn is_orphan_rollback(snap: &RollbackSnapshot, installed_bundle_ids: &HashSet<String>) -> bool {
    let target = snap.bundle_id.trim();
    let mut known = false;
    for id in installed_bundle_ids {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        if id.eq_ignore_ascii_case(target) {
            return false;
        }
        known = true;
    }
    known
}

pub fn select_prunable_rollbacks(
    snapshots: &[RollbackSnapshot],
    installed_bundle_ids: &HashSet<String>,
    keep_latest_per_app: usize,
) -> Vec<RollbackSnapshot> {
    let lower_installed = build_lower_installed_set(installed_bundle_ids);
    // 空清单可能源于扫描尚未完成，不能据此推断所有应用都已卸载。
    if lower_installed.is_empty() {
        return Vec::new();
    }
    let mut grouped: HashMap<String, Vec<RollbackSnapshot>> = HashMap::new();
    for snap in snapshots {
        grouped
            .entry(normalized_bundle_id(&snap.bundle_id))
            .or_default()
            .push(snap.clone());
    }

    let mut prunable = Vec::new();
    for (bid_lower, mut list) in grouped {
        list.sort_by(|a, b| {
            Reverse(a.created_ts)
                .cmp(&Reverse(b.created_ts))
                .then_with(|| b.id.cmp(&a.id))
        });
        let is_orphan = !lower_installed.contains(&bid_lower);
        if is_orphan {
            prunable.extend(list);
        } else if keep_latest_per_app < list.len() {
            prunable.extend(list.into_iter().skip(keep_latest_per_app));
        }
    }

    prunable.sort_by(|a, b| {
        Reverse(a.created_ts)
            .cmp(&Reverse(b.created_ts))
            .then_with(|| b.id.cmp(&a.id))
    });
    prunable
}

pub fn summarize_rollback_vault(
    snapshots: &[RollbackSnapshot],
    installed_bundle_ids: &HashSet<String>,
) -> RollbackVaultSummary {
    let lower_installed = build_lower_installed_set(installed_bundle_ids);
    let unique_apps: HashSet<String> = snapshots
        .iter()
        .map(|s| normalized_bundle_id(&s.bundle_id))
        .filter(|id| !id.is_empty())
        .collect();
    let total_bytes = snapshots
        .iter()
        .map(|s| s.size_bytes)
        .fold(0u64, u64::saturating_add);
    let orphan_count = snapshots
        .iter()
        .filter(|s| {
            let key = normalized_bundle_id(&s.bundle_id);
            !lower_installed.is_empty() && !lower_installed.contains(&key)
        })
        .count();
    let prunable = select_prunable_rollbacks(snapshots, installed_bundle_ids, 1);
    let prunable_bytes = prunable
        .iter()
        .map(|s| s.size_bytes)
        .fold(0u64, u64::saturating_add);

    RollbackVaultSummary {
        total_snapshots: snapshots.len(),
        app_count: unique_apps.len(),
        total_bytes,
        orphan_count,
        prunable_count: prunable.len(),
        prunable_bytes,
    }
}

pub fn prune_rollback_snapshots(targets: &[RollbackSnapshot]) -> RollbackPruneReport {
    let mut deleted_count = 0usize;
    let mut reclaimed_bytes = 0u64;
    let mut errors = Vec::new();

    for snap in targets {
        match delete_rollback_snapshot(snap) {
            Ok(()) => {
                deleted_count += 1;
                reclaimed_bytes = reclaimed_bytes.saturating_add(snap.size_bytes);
            }
            Err(err) => {
                errors.push(format!("{} (v{}): {err}", snap.app_name, snap.version));
            }
        }
    }

    RollbackPruneReport {
        deleted_count,
        reclaimed_bytes,
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_snap(
        id: &str,
        app_name: &str,
        bundle_id: &str,
        version: &str,
        created_ts: u64,
        size_bytes: u64,
    ) -> RollbackSnapshot {
        RollbackSnapshot {
            id: id.to_string(),
            app_name: app_name.to_string(),
            bundle_id: bundle_id.to_string(),
            version: version.to_string(),
            original_path: format!("/Applications/{app_name}.app"),
            snapshot_app_path: format!("/tmp/nonexistent/{id}/{app_name}.app"),
            created_ts,
            created_label: "2026-12-31 12:00".to_string(),
            size_bytes,
            cdhash: Some("deadbeef01234567".to_string()),
        }
    }

    #[test]
    fn rollback_query_filters_before_picking_the_latest_per_bundle() {
        let snaps = vec![
            mk_snap("a", "Demo", "org.demo", "1", 1, 100),
            mk_snap("c", "Demo", "ORG.DEMO", "3", 3, 300),
            mk_snap("b", "Demo", "org.demo", "2", 3, 200),
            mk_snap("d", "Demo", "org.other", "1", 2, 400),
            mk_snap("e", "Renamed", "org.other", "2", 5, 500),
        ];
        assert_eq!(query_rollbacks(snaps.clone(), None, false), snaps);
        let named = query_rollbacks(snaps.clone(), Some(" demo "), true);
        assert_eq!(named, vec![snaps[1].clone(), snaps[3].clone()]);
        let exact = query_rollbacks(snaps.clone(), Some("ORG.Other"), true);
        assert_eq!(exact, vec![snaps[4].clone()]);
        assert!(query_rollbacks(snaps, Some("dem"), false).is_empty());
    }

    #[test]
    fn latest_keeps_unidentified_records_and_report_escapes_metadata() {
        let snaps = vec![
            mk_snap("a", "One|\nApp", "", "1", 1, 100),
            mk_snap("b", "Two", " ", "2", 2, 200),
        ];
        let selected = query_rollbacks(snaps, None, true);
        assert_eq!(selected.len(), 2);
        let md = format_rollbacks_markdown(&selected, Locale::En);
        assert!(md.contains("One\\| App"));
        assert!(md.contains("Two") && md.contains("200 B"));
        assert!(format_rollbacks_markdown(&[], Locale::ZhHans).contains("暂无"));
    }

    #[test]
    fn missing_inventory_keeps_all_versions_without_flagging_orphans() {
        let snaps = [
            mk_snap("a", "Demo", "com.demo", "1", 10, 100),
            mk_snap("b", "Demo", "com.demo", "2", 20, 200),
        ];
        for installed in [HashSet::new(), HashSet::from([String::new(), "  ".into()])] {
            assert!(!is_orphan_rollback(&snaps[0], &installed));
            assert!(select_prunable_rollbacks(&snaps, &installed, 1).is_empty());
            let summary = summarize_rollback_vault(&snaps, &installed);
            assert_eq!(summary.total_snapshots, 2);
            assert_eq!(summary.app_count, 1);
            assert_eq!(summary.total_bytes, 300);
            assert_eq!(summary.orphan_count, 0);
            assert_eq!(summary.prunable_count, 0);
            assert_eq!(summary.prunable_bytes, 0);
        }
    }

    #[test]
    fn summarize_and_select_empty_vault() {
        let installed: HashSet<String> = ["com.example.App".to_string()].into_iter().collect();
        let summary = summarize_rollback_vault(&[], &installed);
        assert_eq!(
            summary,
            RollbackVaultSummary {
                total_snapshots: 0,
                app_count: 0,
                total_bytes: 0,
                orphan_count: 0,
                prunable_count: 0,
                prunable_bytes: 0,
            }
        );
        assert!(select_prunable_rollbacks(&[], &installed, 1).is_empty());
    }

    #[test]
    fn select_prunable_sorts_unsorted_timestamps_and_keeps_latest_n() {
        let installed: HashSet<String> = ["com.example.Alpha".to_string()].into_iter().collect();
        // Deliberately unsorted timestamps
        let snaps = vec![
            mk_snap("s1", "Alpha", "com.example.Alpha", "1.0", 100, 1000),
            mk_snap("s3", "Alpha", "com.example.Alpha", "3.0", 300, 3000),
            mk_snap("s2", "Alpha", "com.example.Alpha", "2.0", 200, 2000),
        ];

        let prune_keep_1 = select_prunable_rollbacks(&snaps, &installed, 1);
        let ids_1: Vec<&str> = prune_keep_1.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids_1, vec!["s2", "s1"]);

        let prune_keep_2 = select_prunable_rollbacks(&snaps, &installed, 2);
        let ids_2: Vec<&str> = prune_keep_2.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids_2, vec!["s1"]);

        let prune_keep_3 = select_prunable_rollbacks(&snaps, &installed, 3);
        assert!(prune_keep_3.is_empty());

        let summary = summarize_rollback_vault(&snaps, &installed);
        assert_eq!(summary.total_snapshots, 3);
        assert_eq!(summary.app_count, 1);
        assert_eq!(summary.total_bytes, 6000);
        assert_eq!(summary.orphan_count, 0);
        assert_eq!(summary.prunable_count, 2);
        assert_eq!(summary.prunable_bytes, 3000);
    }

    #[test]
    fn orphan_snapshots_are_all_selected_and_bundle_id_matching_is_case_insensitive() {
        let installed: HashSet<String> = ["Com.Example.Active".to_string()].into_iter().collect();
        let snaps = vec![
            mk_snap("a1", "Active", "com.example.active", "1.0", 100, 500),
            mk_snap("a2", "Active", "COM.EXAMPLE.ACTIVE", "2.0", 200, 700),
            mk_snap("o1", "Ghost", "com.example.Ghost", "1.0", 150, 900),
            mk_snap("o2", "Ghost", "com.example.ghost", "2.0", 250, 1100),
        ];

        assert!(!is_orphan_rollback(&snaps[0], &installed));
        assert!(!is_orphan_rollback(&snaps[1], &installed));
        assert!(is_orphan_rollback(&snaps[2], &installed));
        assert!(is_orphan_rollback(&snaps[3], &installed));

        let prunable = select_prunable_rollbacks(&snaps, &installed, 1);
        let ids: Vec<&str> = prunable.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["o2", "o1", "a1"]);

        let summary = summarize_rollback_vault(&snaps, &installed);
        assert_eq!(summary.total_snapshots, 4);
        assert_eq!(summary.app_count, 2);
        assert_eq!(summary.total_bytes, 3200);
        assert_eq!(summary.orphan_count, 2);
        assert_eq!(summary.prunable_count, 3);
        assert_eq!(summary.prunable_bytes, 2500);
    }

    #[test]
    fn prune_rollback_snapshots_reports_empty_and_out_of_bounds_errors_gracefully() {
        let empty = prune_rollback_snapshots(&[]);
        assert_eq!(
            empty,
            RollbackPruneReport {
                deleted_count: 0,
                reclaimed_bytes: 0,
                errors: Vec::new(),
            }
        );

        let invalid = mk_snap("bad", "Evil", "com.example.Evil", "1.0", 100, 4096);
        let report = prune_rollback_snapshots(&[invalid]);
        assert_eq!(report.deleted_count, 0);
        assert_eq!(report.reclaimed_bytes, 0);
        assert_eq!(report.errors.len(), 1);
        assert!(report.errors[0].contains("Evil (v1.0)"));
    }
}
