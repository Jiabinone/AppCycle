use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use serde::Serialize;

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
