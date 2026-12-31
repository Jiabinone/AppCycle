use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{DoctorFinding, DoctorReport, DoctorSeverity};
use crate::fs_utils::{
    compact_local_timestamp_now, home_dir, unique_export_path, write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoctorFixTarget {
    LargeFiles,
    ApfsSnapshots,
    ProjectPurge,
    SecurityAuditDuplicates,
    RuntimeFamilies,
    RuntimeOrphans,
    StartupLaunchd,
    SystemSettingsFda,
}

impl DoctorFixTarget {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::LargeFiles => pick_for(loc, "大文件扫描", "Large Files"),
            Self::ApfsSnapshots => pick_for(loc, "APFS 快照", "APFS Snapshots"),
            Self::ProjectPurge => pick_for(loc, "开发缓存清理", "Project Purge"),
            Self::SecurityAuditDuplicates => pick_for(loc, "重复应用审计", "Duplicate Apps Audit"),
            Self::RuntimeFamilies => pick_for(loc, "进程家族内存", "App Memory Families"),
            Self::RuntimeOrphans => pick_for(loc, "孤儿暗桩进程", "Orphan Processes"),
            Self::StartupLaunchd => pick_for(loc, "失效启动项", "Broken Startup Items"),
            Self::SystemSettingsFda => pick_for(loc, "完全磁盘访问权限", "Full Disk Access"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DoctorSeverityFilter {
    #[default]
    All,
    Critical,
    Warning,
    Info,
}

impl DoctorSeverityFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Critical, Self::Warning, Self::Info];

    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::All => pick_for(loc, "全部", "All"),
            Self::Critical => pick_for(loc, "严重", "Critical"),
            Self::Warning => pick_for(loc, "警告", "Warning"),
            Self::Info => pick_for(loc, "提示", "Info"),
        }
    }
}

/// 将全机健康体检规则 ID 映射为对应的桌面端一键治理目标。
pub fn fix_target_for_finding(id: &str) -> Option<DoctorFixTarget> {
    match id {
        "disk_low_free" | "disk_tight_free" => Some(DoctorFixTarget::LargeFiles),
        "apfs_snapshots_many" | "apfs_snapshots_moderate" => Some(DoctorFixTarget::ApfsSnapshots),
        "cleanable_caches_high" | "cleanable_caches_moderate" => {
            Some(DoctorFixTarget::ProjectPurge)
        }
        "duplicate_apps" => Some(DoctorFixTarget::SecurityAuditDuplicates),
        "memory_pressure_critical" | "memory_pressure_warning" => {
            Some(DoctorFixTarget::RuntimeFamilies)
        }
        "orphans_running" => Some(DoctorFixTarget::RuntimeOrphans),
        "broken_startup_items" => Some(DoctorFixTarget::StartupLaunchd),
        "fda_missing" => Some(DoctorFixTarget::SystemSettingsFda),
        _ => None,
    }
}

/// 按严重度过滤诊断发现列表，保持原有排序不变。
pub fn filter_doctor_findings(
    findings: &[DoctorFinding],
    filter: DoctorSeverityFilter,
) -> Vec<&DoctorFinding> {
    findings
        .iter()
        .filter(|finding| match filter {
            DoctorSeverityFilter::All => true,
            DoctorSeverityFilter::Critical => finding.severity == DoctorSeverity::Critical,
            DoctorSeverityFilter::Warning => finding.severity == DoctorSeverity::Warning,
            DoctorSeverityFilter::Info => finding.severity == DoctorSeverity::Info,
        })
        .collect()
}

pub fn count_doctor_findings(findings: &[DoctorFinding], filter: DoctorSeverityFilter) -> usize {
    filter_doctor_findings(findings, filter).len()
}

/// 将体检报告以 `0o600` 权限原子写入指定目录，返回生成的唯一文件路径。
pub fn export_doctor_json_to_dir(report: &DoctorReport, dir: &Path) -> Result<PathBuf, String> {
    let loc = current_locale();
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }

    let json = serde_json::to_string_pretty(report).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化健康体检报告失败：",
            "Failed to serialize doctor report: ",
            e,
        )
    })?;
    let stamp = compact_local_timestamp_now();
    let path = unique_export_path(dir, &format!("AppCycle-Doctor-{stamp}"), "json");
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将体检报告以 `0o600` 权限原子导出至 `~/Downloads/AppCycle-Doctor-<YYYYMMDD-HHMMSS>.json`。
pub fn export_doctor_json_to_downloads(report: &DoctorReport) -> Result<PathBuf, String> {
    let loc = current_locale();
    let home = home_dir().ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_doctor_json_to_dir(report, &home.join("Downloads"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::{DoctorCategory, DoctorGrade, DoctorMetrics};
    use crate::proc_ffi::MemoryPressure;

    fn sample_finding(id: &str, severity: DoctorSeverity, deduction: u8) -> DoctorFinding {
        DoctorFinding {
            id: id.to_string(),
            category: DoctorCategory::Storage,
            severity,
            deduction,
            title: format!("Title {id}"),
            detail: format!("Detail {id}"),
            suggested_command: None,
        }
    }

    fn sample_report() -> DoctorReport {
        DoctorReport {
            score: 76,
            grade: DoctorGrade::Good,
            generated_at: "2026-12-31 23:00:00".to_string(),
            metrics: DoctorMetrics {
                volume_available_bytes: 50 * 1024 * 1024 * 1024,
                volume_total_bytes: 500 * 1024 * 1024 * 1024,
                volume_free_ratio: 0.1,
                apfs_snapshot_count: 5,
                cleanable_bytes: 4 * 1024 * 1024 * 1024,
                app_count: 68,
                duplicate_app_groups: 1,
                orphan_process_count: 2,
                memory_pressure: MemoryPressure::Warning,
                broken_startup_count: 1,
                fda_granted: false,
            },
            findings: vec![
                sample_finding("disk_low_free", DoctorSeverity::Critical, 25),
                sample_finding("duplicate_apps", DoctorSeverity::Warning, 4),
                sample_finding("fda_missing", DoctorSeverity::Info, 5),
            ],
        }
    }

    #[test]
    fn fix_target_for_finding_maps_all_12_rules_and_returns_none_for_unknown() {
        let expected = [
            ("disk_low_free", DoctorFixTarget::LargeFiles),
            ("disk_tight_free", DoctorFixTarget::LargeFiles),
            ("apfs_snapshots_many", DoctorFixTarget::ApfsSnapshots),
            ("apfs_snapshots_moderate", DoctorFixTarget::ApfsSnapshots),
            ("cleanable_caches_high", DoctorFixTarget::ProjectPurge),
            ("cleanable_caches_moderate", DoctorFixTarget::ProjectPurge),
            ("duplicate_apps", DoctorFixTarget::SecurityAuditDuplicates),
            ("memory_pressure_critical", DoctorFixTarget::RuntimeFamilies),
            ("memory_pressure_warning", DoctorFixTarget::RuntimeFamilies),
            ("orphans_running", DoctorFixTarget::RuntimeOrphans),
            ("broken_startup_items", DoctorFixTarget::StartupLaunchd),
            ("fda_missing", DoctorFixTarget::SystemSettingsFda),
        ];

        for (id, target) in expected {
            assert_eq!(fix_target_for_finding(id), Some(target), "rule {id}");
        }
        assert_eq!(fix_target_for_finding(""), None);
        assert_eq!(fix_target_for_finding("unknown_rule"), None);
        assert_eq!(fix_target_for_finding("DISK_LOW_FREE"), None);
    }

    #[test]
    fn filter_doctor_findings_filters_by_severity_and_preserves_order() {
        let findings = vec![
            sample_finding("disk_low_free", DoctorSeverity::Critical, 25),
            sample_finding("memory_pressure_warning", DoctorSeverity::Warning, 10),
            sample_finding("orphans_running", DoctorSeverity::Warning, 8),
            sample_finding("fda_missing", DoctorSeverity::Info, 5),
        ];

        let all = filter_doctor_findings(&findings, DoctorSeverityFilter::All);
        assert_eq!(all.len(), 4);

        let critical = filter_doctor_findings(&findings, DoctorSeverityFilter::Critical);
        assert_eq!(
            critical.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["disk_low_free"]
        );

        let warning = filter_doctor_findings(&findings, DoctorSeverityFilter::Warning);
        assert_eq!(
            warning.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["memory_pressure_warning", "orphans_running"]
        );

        let info = filter_doctor_findings(&findings, DoctorSeverityFilter::Info);
        assert_eq!(
            info.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["fda_missing"]
        );
        assert_eq!(
            count_doctor_findings(&findings, DoctorSeverityFilter::Warning),
            2
        );
    }

    #[test]
    fn export_doctor_json_to_dir_writes_0600_unique_files_and_roundtrips() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-doctor-export")
            .expect("create temp dir");
        let report = sample_report();

        let p1 = export_doctor_json_to_dir(&report, &dir).expect("export first json");
        let name1 = p1.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert!(name1.starts_with("AppCycle-Doctor-") && name1.ends_with(".json"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&p1)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        let raw = std::fs::read_to_string(&p1).expect("read exported json");
        let decoded: DoctorReport = serde_json::from_str(&raw).expect("deserialize DoctorReport");
        assert_eq!(decoded, report);

        let p2 = export_doctor_json_to_dir(&report, &dir).expect("export second json");
        assert_ne!(p1, p2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fix_target_and_severity_filter_labels_are_localized() {
        for loc in [Locale::ZhHans, Locale::En] {
            for target in [
                DoctorFixTarget::LargeFiles,
                DoctorFixTarget::ApfsSnapshots,
                DoctorFixTarget::ProjectPurge,
                DoctorFixTarget::SecurityAuditDuplicates,
                DoctorFixTarget::RuntimeFamilies,
                DoctorFixTarget::RuntimeOrphans,
                DoctorFixTarget::StartupLaunchd,
                DoctorFixTarget::SystemSettingsFda,
            ] {
                assert!(!target.label_for(loc).is_empty());
            }
            for filter in DoctorSeverityFilter::ALL {
                assert!(!filter.label_for(loc).is_empty());
            }
        }
    }
}
