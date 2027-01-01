//! 全机健康体检历史记录持久化与前后差分引擎（与 GPUI 解耦）。

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{DoctorGrade, DoctorReport, DoctorSeverity, SNAPSHOTS_UNAVAILABLE};
use crate::fs_utils::{bounded, home_dir, now_timestamp_label};
use crate::i18n::{current_locale, pick_for};
use crate::i18n_core;

pub const MAX_DOCTOR_HISTORY_ENTRIES: usize = 30;
const MAX_HISTORY_FILE_BYTES: u64 = 4 * 1024 * 1024;
static HISTORY_WRITER: Mutex<()> = Mutex::new(());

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_total_bytes: Option<u64>,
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
    pub disk_delta_bytes: Option<i64>,
    pub partial: bool,
    pub resolved: Vec<DoctorFindingSummary>,
    pub added: Vec<DoctorFindingSummary>,
    pub persisting_count: usize,
}

impl DoctorHistoryEntry {
    fn measured_space(&self) -> Option<u64> {
        let free = self.disk_available_bytes;
        match self.disk_total_bytes {
            Some(total) => (total > 0 && free <= total).then_some(free),
            // 旧记录只存可用空间，零既可能是满盘也可能是读取失败。
            None => (free > 0).then_some(free),
        }
    }

    fn measured_snapshots(&self) -> bool {
        !self
            .finding_ids
            .iter()
            .any(|id| id == SNAPSHOTS_UNAVAILABLE)
    }

    pub fn has_partial_results(&self) -> bool {
        self.measured_space().is_none() || !self.measured_snapshots()
    }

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
            disk_total_bytes: Some(report.metrics.volume_total_bytes),
            finding_ids,
            finding_titles,
        }
    }
}

pub fn doctor_history_path() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/AppCycle/doctor-history.json"))
}

fn invalid_history() -> String {
    pick_for(
        current_locale(),
        "无法读取体检历史，请检查文件格式、大小与权限",
        "Could not read checkup history. Check the file format, size and permissions.",
    )
    .into()
}

fn history_bytes(path: &Path) -> Result<Option<Vec<u8>>, String> {
    bounded::read(path, MAX_HISTORY_FILE_BYTES).map_err(|_| invalid_history())
}

fn decode_entries(raw: Option<&[u8]>) -> Result<Vec<DoctorHistoryEntry>, String> {
    let Some(bytes) = raw else {
        return Ok(Vec::new());
    };
    let mut entries: Vec<DoctorHistoryEntry> =
        serde_json::from_slice(bytes).map_err(|_| invalid_history())?;
    if entries.len() > MAX_DOCTOR_HISTORY_ENTRIES {
        entries.drain(..entries.len() - MAX_DOCTOR_HISTORY_ENTRIES);
    }
    Ok(entries)
}

pub fn load_doctor_history_at(path: &Path) -> Vec<DoctorHistoryEntry> {
    history_bytes(path)
        .and_then(|bytes| decode_entries(bytes.as_deref()))
        .unwrap_or_default()
}

pub fn load_doctor_history_checked() -> Result<Vec<DoctorHistoryEntry>, String> {
    let path = doctor_history_path().ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    decode_entries(history_bytes(&path)?.as_deref())
}

/// 追加单次体检结果并以 `0o600` 原子落盘，超出上限时裁剪最旧记录。
pub fn record_doctor_history_at(
    path: &Path,
    report: &DoctorReport,
) -> Result<Vec<DoctorHistoryEntry>, String> {
    let loc = current_locale();
    let _guard = HISTORY_WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let original = history_bytes(path)?;
    let mut entries = decode_entries(original.as_deref())?;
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
    bounded::write_if_unchanged(
        path,
        original.as_deref(),
        json.as_bytes(),
        MAX_HISTORY_FILE_BYTES,
    )?;
    Ok(entries)
}

pub fn record_doctor_history(report: &DoctorReport) -> Result<Vec<DoctorHistoryEntry>, String> {
    let path = doctor_history_path().ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    record_doctor_history_at(&path, report)
}

pub fn clear_doctor_history_at(path: &Path) -> Result<(), String> {
    let _guard = HISTORY_WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(original) = history_bytes(path)? else {
        return Ok(());
    };
    decode_entries(Some(&original))?;
    bounded::remove_if_unchanged(path, &original)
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

fn compute_diff(previous: &DoctorHistoryEntry, current: &DoctorHistoryEntry) -> DoctorHistoryDiff {
    let disk_delta_bytes = previous
        .measured_space()
        .zip(current.measured_space())
        .map(|(old, new)| signed_u64_delta(new, old));
    let snapshots = previous.measured_snapshots() && current.measured_snapshots();
    let comparable = |id: &str| match id {
        "disk_low_free" | "disk_tight_free" => disk_delta_bytes.is_some(),
        "apfs_snapshots_many" | "apfs_snapshots_moderate" => snapshots,
        SNAPSHOTS_UNAVAILABLE => false,
        _ => true,
    };
    let prev_set: HashSet<&str> = previous.finding_ids.iter().map(String::as_str).collect();
    let cur_set: HashSet<&str> = current.finding_ids.iter().map(String::as_str).collect();
    let (mut seen_prev, mut resolved, mut persisting_count) = (HashSet::new(), Vec::new(), 0);
    for id in &previous.finding_ids {
        if !comparable(id) || !seen_prev.insert(id.as_str()) {
            continue;
        }
        if cur_set.contains(id.as_str()) {
            persisting_count += 1;
        } else {
            resolved.push(DoctorFindingSummary {
                id: id.clone(),
                title: previous.finding_titles.get(id).unwrap_or(id).clone(),
            });
        }
    }
    let (mut seen_cur, mut added) = (HashSet::new(), Vec::new());
    for id in &current.finding_ids {
        if comparable(id) && seen_cur.insert(id.as_str()) && !prev_set.contains(id.as_str()) {
            added.push(DoctorFindingSummary {
                id: id.clone(),
                title: current.finding_titles.get(id).unwrap_or(id).clone(),
            });
        }
    }
    DoctorHistoryDiff {
        previous_score: previous.score,
        current_score: current.score,
        score_delta: i16::from(current.score) - i16::from(previous.score),
        disk_delta_bytes,
        partial: disk_delta_bytes.is_none() || !snapshots,
        resolved,
        added,
        persisting_count,
    }
}

pub fn diff_doctor_with_previous(
    previous: &DoctorHistoryEntry,
    current: &DoctorReport,
) -> DoctorHistoryDiff {
    compute_diff(previous, &DoctorHistoryEntry::from_report(current))
}

pub fn latest_diff_from_history(entries: &[DoctorHistoryEntry]) -> Option<DoctorHistoryDiff> {
    let [.., previous, current] = entries else {
        return None;
    };
    Some(compute_diff(previous, current))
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
    fn failed_append_does_not_replace_damaged_or_excessive_history() {
        let dir = crate::update_verify::create_secure_temp_dir("doctor-guard").expect("dir");
        let file = dir.join("history.json");
        let run = report(90, 40, "now", vec![]);
        for raw in ["", "nul", "[{\"timestamp_label\":\"sensitive\""] {
            std::fs::write(&file, raw).expect("seed");
            let err = record_doctor_history_at(&file, &run).expect_err("invalid");
            assert!(!err.contains("sensitive"));
            assert_eq!(std::fs::read_to_string(&file).expect("kept"), raw);
        }
        std::fs::File::create(&file)
            .expect("file")
            .set_len(MAX_HISTORY_FILE_BYTES + 1)
            .expect("size");
        assert!(record_doctor_history_at(&file, &run).is_err());
        let len = std::fs::metadata(&file).expect("kept").len();
        assert_eq!(len, MAX_HISTORY_FILE_BYTES + 1);
        std::fs::write(&file, "[]").expect("repair");
        let saved = record_doctor_history_at(&file, &run).expect("saved");
        assert_eq!(saved.len(), 1);
        let before = std::fs::read(&file).expect("saved");
        let huge = report(90, 40, &"x".repeat(MAX_HISTORY_FILE_BYTES as usize), vec![]);
        assert!(record_doctor_history_at(&file, &huge).is_err());
        assert_eq!(std::fs::read(&file).expect("kept"), before);
        let alias = dir.join("link");
        std::os::unix::fs::symlink(&dir, &alias).expect("parent link");
        let linked = alias.join("history.json");
        assert!(clear_doctor_history_at(&linked).is_err());
        assert!(record_doctor_history_at(&linked, &run).is_err());
        assert_eq!(std::fs::read(&file).expect("original"), before);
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
    fn legacy_zero_is_ambiguous_but_a_known_full_volume_is_comparable() {
        let full = report(75, 0, "full", vec![]);
        let previous = DoctorHistoryEntry::from_report(&full);
        assert_eq!(previous.disk_total_bytes, Some(500 * GIB));
        assert!(!previous.has_partial_results());
        let normal = report(100, 40, "free", vec![]);
        let gain = diff_doctor_with_previous(&previous, &normal);
        assert_eq!(gain.disk_delta_bytes, Some((40 * GIB) as i64));
        assert!(!gain.partial);
        let mut old = serde_json::to_value(&previous).expect("json");
        let object = old.as_object_mut().expect("object");
        assert!(object.remove("disk_total_bytes").is_some());
        let legacy: DoctorHistoryEntry = serde_json::from_value(old).expect("legacy");
        assert!(legacy.has_partial_results());
        let unknown = diff_doctor_with_previous(&legacy, &normal);
        assert_eq!(unknown.disk_delta_bytes, None);
        assert!(unknown.partial);
        let mut positive = legacy;
        positive.disk_available_bytes = 35 * GIB;
        let gain = diff_doctor_with_previous(&positive, &normal);
        assert_eq!(gain.disk_delta_bytes, Some((5 * GIB) as i64));
    }

    #[test]
    fn missing_storage_checks_neither_fix_nor_reintroduce_findings() {
        let before = report(
            55,
            5,
            "before",
            vec![
                finding("disk_low_free", DoctorSeverity::Critical, "Low disk"),
                finding("apfs_snapshots_many", DoctorSeverity::Warning, "Snapshots"),
                finding("duplicate_apps", DoctorSeverity::Warning, "Duplicates"),
                finding("fda_missing", DoctorSeverity::Info, "No FDA"),
            ],
        );
        let mut partial = report(
            90,
            0,
            "partial",
            vec![
                finding(SNAPSHOTS_UNAVAILABLE, DoctorSeverity::Info, "Unavailable"),
                finding("orphans_running", DoctorSeverity::Warning, "Orphans"),
                finding("fda_missing", DoctorSeverity::Info, "No FDA"),
            ],
        );
        partial.metrics.volume_total_bytes = 0;
        let old = DoctorHistoryEntry::from_report(&before);
        let incomplete = DoctorHistoryEntry::from_report(&partial);
        let diff = diff_doctor_with_previous(&old, &partial);
        assert_eq!(diff.disk_delta_bytes, None);
        assert!(diff.partial);
        assert_eq!(diff.persisting_count, 1);
        assert_eq!((diff.added.len(), diff.resolved.len()), (1, 1));
        assert_eq!(diff.added[0].id, "orphans_running");
        assert_eq!(diff.resolved[0].id, "duplicate_apps");
        let entries = [old, incomplete.clone()];
        assert_eq!(latest_diff_from_history(&entries), Some(diff));
        let reverse = diff_doctor_with_previous(&incomplete, &before);
        assert!(reverse.partial && reverse.disk_delta_bytes.is_none());
        assert_eq!((reverse.added.len(), reverse.resolved.len()), (1, 1));
        assert_eq!(reverse.added[0].id, "duplicate_apps");
        assert_eq!(reverse.resolved[0].id, "orphans_running");
        partial.metrics.volume_total_bytes = 500 * GIB;
        let disk_known = diff_doctor_with_previous(&entries[0], &partial);
        assert_eq!(disk_known.disk_delta_bytes, Some(-((5 * GIB) as i64)));
        assert!(disk_known.partial);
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
        assert_eq!(diff.disk_delta_bytes, Some((5 * GIB) as i64));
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
        assert_eq!(worse.disk_delta_bytes, Some(-((7 * GIB) as i64)));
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
