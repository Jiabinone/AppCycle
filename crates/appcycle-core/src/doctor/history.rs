//! 全机健康体检历史记录持久化与前后差分引擎（与 GPUI 解耦）。

use std::collections::{BTreeMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{DoctorGrade, DoctorReport, DoctorSeverity};
use crate::fs_utils::{home_dir, now_timestamp_label, write_file_atomic_nofollow};
use crate::i18n::{current_locale, pick_for};
use crate::i18n_core;

pub const MAX_DOCTOR_HISTORY_ENTRIES: usize = 30;
const MAX_HISTORY_FILE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorHistoryEntry {
    pub timestamp_unix: i64,
    pub timestamp_label: String,
    pub score: u8,
    pub grade: DoctorGrade,
    pub critical_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub disk_available_bytes: u64,
    pub finding_ids: Vec<String>,
    pub finding_titles: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorFindingSummary {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoctorHistoryDiff {
    pub previous_score: u8,
    pub current_score: u8,
    pub score_delta: i16,
    pub disk_delta_bytes: i64,
    pub resolved: Vec<DoctorFindingSummary>,
    pub added: Vec<DoctorFindingSummary>,
    pub persisting_count: usize,
}

impl DoctorHistoryEntry {
    /// 将单次体检报告压缩为可持久化的轻量历史条目。
    pub fn from_report(report: &DoctorReport) -> Self {
        let timestamp_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let timestamp_label = if report.generated_at.trim().is_empty() {
            now_timestamp_label()
        } else {
            report.generated_at.clone()
        };
        let (mut critical_count, mut warning_count, mut info_count) = (0, 0, 0);
        let mut seen = HashSet::with_capacity(report.findings.len());
        let mut finding_ids = Vec::with_capacity(report.findings.len());
        let mut finding_titles = BTreeMap::new();
        for f in &report.findings {
            match f.severity {
                DoctorSeverity::Critical => critical_count += 1,
                DoctorSeverity::Warning => warning_count += 1,
                DoctorSeverity::Info => info_count += 1,
            }
            if seen.insert(f.id.clone()) {
                finding_ids.push(f.id.clone());
            }
            finding_titles.insert(f.id.clone(), f.title.clone());
        }
        Self {
            timestamp_unix,
            timestamp_label,
            score: report.score,
            grade: report.grade,
            critical_count,
            warning_count,
            info_count,
            disk_available_bytes: report.metrics.volume_available_bytes,
            finding_ids,
            finding_titles,
        }
    }
}

pub fn doctor_history_path() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/AppCycle/doctor-history.json"))
}

/// 从指定路径读取体检历史（缺失、软链、超大或损坏 JSON 时安全返回空列表）。
pub fn load_doctor_history_at(path: &Path) -> Vec<DoctorHistoryEntry> {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Vec::new();
    };
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > MAX_HISTORY_FILE_BYTES {
        return Vec::new();
    }
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<DoctorHistoryEntry>>(&raw).ok())
        .unwrap_or_default()
}

pub fn load_doctor_history() -> Vec<DoctorHistoryEntry> {
    doctor_history_path()
        .map(|p| load_doctor_history_at(&p))
        .unwrap_or_default()
}

/// 追加单次体检结果并以 `0o600` 原子落盘，超出上限时裁剪最旧记录。
pub fn record_doctor_history_at(
    path: &Path,
    report: &DoctorReport,
) -> Result<Vec<DoctorHistoryEntry>, String> {
    let loc = current_locale();
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(pick_for(
            loc,
            "拒绝写入符号链接历史文件",
            "Refusing to write symlinked history file",
        )
        .into());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        if let Ok(meta) = std::fs::symlink_metadata(parent) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(pick_for(
                    loc,
                    "体检历史目录无效或为符号链接",
                    "Doctor history directory is invalid or a symbolic link",
                )
                .into());
            }
        } else {
            std::fs::create_dir_all(parent).map_err(|e| {
                i18n_core::fmt1(
                    loc,
                    "创建体检历史目录失败：",
                    "Failed to create doctor history directory: ",
                    e,
                )
            })?;
        }
    }

    let mut entries = load_doctor_history_at(path);
    entries.push(DoctorHistoryEntry::from_report(report));
    if entries.len() > MAX_DOCTOR_HISTORY_ENTRIES {
        entries.drain(..entries.len() - MAX_DOCTOR_HISTORY_ENTRIES);
    }
    let json = serde_json::to_string_pretty(&entries).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化体检历史失败：",
            "Failed to serialize doctor history: ",
            e,
        )
    })?;
    write_file_atomic_nofollow(path, json.as_bytes(), 0o600)?;
    Ok(entries)
}

pub fn record_doctor_history(report: &DoctorReport) -> Result<Vec<DoctorHistoryEntry>, String> {
    let path = doctor_history_path().ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    record_doctor_history_at(&path, report)
}

pub fn clear_doctor_history_at(path: &Path) -> Result<(), String> {
    let loc = current_locale();
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(i18n_core::fmt1(
            loc,
            "读取体检历史状态失败：",
            "Failed to inspect doctor history file: ",
            e,
        )),
        Ok(meta) if meta.file_type().is_symlink() => Err(pick_for(
            loc,
            "拒绝删除符号链接历史文件",
            "Refusing to remove symlinked history file",
        )
        .into()),
        Ok(meta) if !meta.is_file() => Err(pick_for(
            loc,
            "体检历史路径不是常规文件",
            "Doctor history path is not a regular file",
        )
        .into()),
        Ok(_) => std::fs::remove_file(path).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "清空体检历史失败：",
                "Failed to clear doctor history: ",
                e,
            )
        }),
    }
}

pub fn clear_doctor_history() -> Result<(), String> {
    let path = doctor_history_path().ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    clear_doctor_history_at(&path)
}

fn signed_u64_delta(current: u64, previous: u64) -> i64 {
    if current >= previous {
        i64::try_from(current - previous).unwrap_or(i64::MAX)
    } else {
        i64::try_from(previous - current)
            .map(|v| -v)
            .unwrap_or(i64::MIN)
    }
}

fn compute_diff(
    previous: &DoctorHistoryEntry,
    current_score: u8,
    current_disk_bytes: u64,
    current_items: &[(String, String)],
) -> DoctorHistoryDiff {
    let prev_set: HashSet<&str> = previous.finding_ids.iter().map(String::as_str).collect();
    let cur_set: HashSet<&str> = current_items.iter().map(|(id, _)| id.as_str()).collect();
    let (mut seen_prev, mut resolved, mut persisting_count) = (HashSet::new(), Vec::new(), 0);
    for id in &previous.finding_ids {
        if !seen_prev.insert(id.as_str()) {
            continue;
        }
        if cur_set.contains(id.as_str()) {
            persisting_count += 1;
        } else {
            let title = previous
                .finding_titles
                .get(id)
                .cloned()
                .unwrap_or_else(|| id.clone());
            resolved.push(DoctorFindingSummary {
                id: id.clone(),
                title,
            });
        }
    }
    let (mut seen_cur, mut added) = (HashSet::new(), Vec::new());
    for (id, title) in current_items {
        if seen_cur.insert(id.as_str()) && !prev_set.contains(id.as_str()) {
            added.push(DoctorFindingSummary {
                id: id.clone(),
                title: title.clone(),
            });
        }
    }
    DoctorHistoryDiff {
        previous_score: previous.score,
        current_score,
        score_delta: i16::from(current_score) - i16::from(previous.score),
        disk_delta_bytes: signed_u64_delta(current_disk_bytes, previous.disk_available_bytes),
        resolved,
        added,
        persisting_count,
    }
}

pub fn diff_doctor_with_previous(
    previous: &DoctorHistoryEntry,
    current: &DoctorReport,
) -> DoctorHistoryDiff {
    let items: Vec<(String, String)> = current
        .findings
        .iter()
        .map(|f| (f.id.clone(), f.title.clone()))
        .collect();
    compute_diff(
        previous,
        current.score,
        current.metrics.volume_available_bytes,
        &items,
    )
}

pub fn latest_diff_from_history(entries: &[DoctorHistoryEntry]) -> Option<DoctorHistoryDiff> {
    if entries.len() < 2 {
        return None;
    }
    let (previous, current) = (&entries[entries.len() - 2], &entries[entries.len() - 1]);
    let items: Vec<(String, String)> = current
        .finding_ids
        .iter()
        .map(|id| {
            (
                id.clone(),
                current
                    .finding_titles
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| id.clone()),
            )
        })
        .collect();
    Some(compute_diff(
        previous,
        current.score,
        current.disk_available_bytes,
        &items,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::{DoctorCategory, DoctorFinding, DoctorMetrics, DoctorSeverity};
    use crate::proc_ffi::MemoryPressure;
    use std::os::unix::fs::PermissionsExt;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn temp_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir()
            .join(format!(
                "appcycle_doctor_hist_{tag}_{}_{nanos}",
                std::process::id()
            ))
            .join("doctor-history.json")
    }

    fn finding(id: &str, severity: DoctorSeverity, title: &str) -> DoctorFinding {
        DoctorFinding {
            id: id.into(),
            category: DoctorCategory::Storage,
            severity,
            deduction: 10,
            title: title.into(),
            detail: format!("detail for {id}"),
            suggested_command: None,
        }
    }

    fn report(score: u8, avail_gib: u64, ts: &str, findings: Vec<DoctorFinding>) -> DoctorReport {
        DoctorReport {
            score,
            grade: DoctorGrade::from_score(score),
            generated_at: ts.into(),
            metrics: DoctorMetrics {
                volume_available_bytes: avail_gib * GIB,
                volume_total_bytes: 500 * GIB,
                volume_free_ratio: (avail_gib as f32) / 500.0,
                apfs_snapshot_count: 2,
                cleanable_bytes: 1024,
                app_count: 40,
                duplicate_app_groups: 0,
                orphan_process_count: 0,
                memory_pressure: MemoryPressure::Normal,
                broken_startup_count: 0,
                fda_granted: true,
            },
            findings,
        }
    }

    #[test]
    fn from_report_captures_counts_metrics_and_finding_metadata() {
        let rep = report(
            68,
            45,
            "2026-12-31 20:00:00",
            vec![
                finding("disk_low_free", DoctorSeverity::Critical, "Low disk"),
                finding(
                    "apfs_snapshots_many",
                    DoctorSeverity::Warning,
                    "Many snapshots",
                ),
                finding("fda_missing", DoctorSeverity::Info, "No FDA"),
            ],
        );
        let entry = DoctorHistoryEntry::from_report(&rep);
        assert_eq!(
            (entry.score, entry.grade, entry.disk_available_bytes),
            (68, DoctorGrade::Fair, 45 * GIB)
        );
        assert_eq!(entry.timestamp_label, "2026-12-31 20:00:00");
        assert_eq!(
            (entry.critical_count, entry.warning_count, entry.info_count),
            (1, 1, 1)
        );
        assert_eq!(
            entry.finding_ids,
            vec!["disk_low_free", "apfs_snapshots_many", "fda_missing"]
        );
        assert_eq!(
            entry
                .finding_titles
                .get("apfs_snapshots_many")
                .map(String::as_str),
            Some("Many snapshots")
        );
    }

    #[test]
    fn record_and_load_persist_atomically_with_0600_and_cap_at_30_entries() {
        let path = temp_path("cap30");
        for i in 0..35u8 {
            let entries = record_doctor_history_at(
                &path,
                &report(
                    50 + (i % 40),
                    100 + u64::from(i),
                    &format!("t-{i:02}"),
                    vec![],
                ),
            )
            .expect("record");
            assert!(entries.len() <= MAX_DOCTOR_HISTORY_ENTRIES);
        }
        let loaded = load_doctor_history_at(&path);
        assert_eq!(loaded.len(), MAX_DOCTOR_HISTORY_ENTRIES);
        assert_eq!(
            loaded.first().map(|e| e.timestamp_label.as_str()),
            Some("t-05")
        );
        assert_eq!(
            loaded.last().map(|e| e.timestamp_label.as_str()),
            Some("t-34")
        );
        assert_eq!(
            std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777,
            0o600
        );
        let _ = path.parent().map(std::fs::remove_dir_all);
    }

    #[test]
    fn load_handles_missing_corrupted_json_and_symlink_safely() {
        assert!(load_doctor_history_at(&temp_path("missing")).is_empty());
        let corrupt = temp_path("corrupt");
        let dir = corrupt.parent().expect("parent");
        std::fs::create_dir_all(dir).expect("mkdir");
        std::fs::write(&corrupt, b"{bad json").expect("write");
        assert!(load_doctor_history_at(&corrupt).is_empty());
        let target = dir.join("real.json");
        std::fs::write(&target, b"[]").expect("write target");
        let link = dir.join("link.json");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        assert!(load_doctor_history_at(&link).is_empty());
        assert!(record_doctor_history_at(&link, &report(90, 100, "t", vec![])).is_err());
        assert!(clear_doctor_history_at(&link).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn clear_removes_history_file_and_is_idempotent_when_missing() {
        let path = temp_path("clear");
        clear_doctor_history_at(&path).expect("clear missing");
        record_doctor_history_at(&path, &report(92, 120, "t1", vec![])).expect("record");
        assert!(path.exists());
        clear_doctor_history_at(&path).expect("clear existing");
        assert!(!path.exists());
        assert!(load_doctor_history_at(&path).is_empty());
        let _ = path.parent().map(std::fs::remove_dir_all);
    }

    #[test]
    fn diff_computes_positive_and_negative_deltas_resolved_added_and_persisting() {
        let prev = DoctorHistoryEntry::from_report(&report(
            62,
            40,
            "t1",
            vec![
                finding(
                    "apfs_snapshots_many",
                    DoctorSeverity::Warning,
                    "Many snapshots",
                ),
                finding(
                    "orphans_running",
                    DoctorSeverity::Warning,
                    "Orphan processes",
                ),
                finding("fda_missing", DoctorSeverity::Info, "No FDA"),
            ],
        ));
        let cur = report(
            87,
            45,
            "t2",
            vec![
                finding("fda_missing", DoctorSeverity::Info, "No FDA"),
                finding("duplicate_apps", DoctorSeverity::Warning, "Duplicate apps"),
            ],
        );
        let diff = diff_doctor_with_previous(&prev, &cur);
        assert_eq!(
            (diff.previous_score, diff.current_score, diff.score_delta),
            (62, 87, 25)
        );
        assert_eq!(diff.disk_delta_bytes, (5 * GIB) as i64);
        assert_eq!(diff.persisting_count, 1);
        assert_eq!(
            diff.resolved
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            vec!["apfs_snapshots_many", "orphans_running"]
        );
        assert_eq!(
            diff.added.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["duplicate_apps"]
        );

        let worse = diff_doctor_with_previous(
            &DoctorHistoryEntry::from_report(&cur),
            &report(50, 38, "t3", vec![]),
        );
        assert_eq!(worse.score_delta, -37);
        assert_eq!(worse.disk_delta_bytes, -((7 * GIB) as i64));
    }

    #[test]
    fn latest_diff_from_history_compares_last_two_entries_only_when_at_least_two() {
        assert!(latest_diff_from_history(&[]).is_none());
        let e1 = DoctorHistoryEntry::from_report(&report(
            70,
            50,
            "t1",
            vec![finding(
                "orphans_running",
                DoctorSeverity::Warning,
                "Orphans",
            )],
        ));
        assert!(latest_diff_from_history(std::slice::from_ref(&e1)).is_none());
        let e2 = DoctorHistoryEntry::from_report(&report(88, 55, "t2", vec![]));
        let diff = latest_diff_from_history(&[e1, e2]).expect("diff");
        assert_eq!(
            (diff.previous_score, diff.current_score, diff.score_delta),
            (70, 88, 18)
        );
        assert_eq!(diff.resolved.len(), 1);
        assert_eq!(diff.resolved[0].id, "orphans_running");
        assert!(diff.added.is_empty());
    }
}
