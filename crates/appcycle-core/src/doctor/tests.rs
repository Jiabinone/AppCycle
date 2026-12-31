use super::*;

fn healthy_input() -> DoctorInput {
    DoctorInput {
        volume_available_bytes: 200 * GIB,
        volume_total_bytes: 500 * GIB,
        apfs_snapshot_count: 1,
        cleanable_bytes: 512 * 1024 * 1024,
        app_count: 42,
        duplicate_app_groups: 0,
        orphan_process_count: 0,
        memory_pressure: MemoryPressure::Normal,
        broken_startup_count: 0,
        fda_granted: true,
        generated_at: "2026-12-31 20:00:00".to_string(),
    }
}

#[test]
fn healthy_machine_scores_100_with_excellent_grade_and_no_findings() {
    let report = evaluate_doctor_report(&healthy_input(), Locale::En);
    assert_eq!(report.score, 100);
    assert_eq!(report.grade, DoctorGrade::Excellent);
    assert!(report.findings.is_empty());
    assert!((report.metrics.volume_free_ratio - 0.4).abs() < 0.001);
}

#[test]
fn critical_disk_and_memory_pressure_deduct_and_sort_first() {
    let input = DoctorInput {
        volume_available_bytes: 10 * GIB,
        memory_pressure: MemoryPressure::Critical,
        fda_granted: false,
        ..healthy_input()
    };
    let report = evaluate_doctor_report(&input, Locale::ZhHans);
    assert_eq!(report.score, 50);
    assert_eq!(report.grade, DoctorGrade::Attention);
    assert_eq!(report.findings.len(), 3);
    assert_eq!(report.findings[0].id, "disk_low_free");
    assert_eq!(report.findings[0].severity, DoctorSeverity::Critical);
    assert_eq!(report.findings[1].id, "memory_pressure_critical");
    assert_eq!(report.findings[2].id, "fda_missing");
}

#[test]
fn mixed_warnings_duplicates_cap_and_stable_sort_match_spec() {
    let input = DoctorInput {
        volume_available_bytes: 80 * GIB,
        apfs_snapshot_count: 9,
        cleanable_bytes: 12 * GIB,
        duplicate_app_groups: 5,
        orphan_process_count: 2,
        broken_startup_count: 1,
        ..healthy_input()
    };
    let report = evaluate_doctor_report(&input, Locale::En);
    assert_eq!(report.score, 48);
    assert_eq!(report.grade, DoctorGrade::Attention);
    let ids: Vec<&str> = report.findings.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "disk_tight_free",
            "duplicate_apps",
            "apfs_snapshots_many",
            "cleanable_caches_high",
            "orphans_running",
            "broken_startup_items",
        ]
    );
}

#[test]
fn max_deductions_and_grade_boundaries_match_spec() {
    let input = DoctorInput {
        volume_available_bytes: 5 * GIB,
        apfs_snapshot_count: 10,
        cleanable_bytes: 20 * GIB,
        duplicate_app_groups: 4,
        orphan_process_count: 3,
        memory_pressure: MemoryPressure::Critical,
        fda_granted: false,
        ..healthy_input()
    };
    assert_eq!(evaluate_doctor_report(&input, Locale::En).score, 10);
    for (score, expected) in [
        (90, DoctorGrade::Excellent),
        (89, DoctorGrade::Good),
        (75, DoctorGrade::Good),
        (74, DoctorGrade::Fair),
        (55, DoctorGrade::Fair),
        (54, DoctorGrade::Attention),
        (0, DoctorGrade::Attention),
    ] {
        assert_eq!(DoctorGrade::from_score(score), expected);
    }
}

#[test]
fn moderate_thresholds_apply_info_deductions_and_ignore_zero_total_volume() {
    let input = DoctorInput {
        volume_total_bytes: 0,
        volume_available_bytes: 0,
        apfs_snapshot_count: 4,
        cleanable_bytes: 4 * GIB,
        memory_pressure: MemoryPressure::Warning,
        ..healthy_input()
    };
    let report = evaluate_doctor_report(&input, Locale::En);
    assert_eq!(report.score, 83);
    assert_eq!(report.grade, DoctorGrade::Good);
    assert_eq!(report.findings[0].id, "memory_pressure_warning");
    assert_eq!(report.findings[1].id, "cleanable_caches_moderate");
    assert_eq!(report.findings[2].id, "apfs_snapshots_moderate");
}

#[test]
fn render_doctor_markdown_supports_zh_and_en_and_sanitizes_control_chars() {
    let input = DoctorInput {
        apfs_snapshot_count: 8,
        generated_at: "2026-12-31\x1b[31m 20:00:00".to_string(),
        ..healthy_input()
    };
    let md_zh = render_doctor_markdown(
        &evaluate_doctor_report(&input, Locale::ZhHans),
        Locale::ZhHans,
    );
    assert!(md_zh.contains("# AppCycle 全机健康体检报告"));
    assert!(md_zh.contains("| 指标 | 当前值 |"));
    assert!(md_zh.contains("90/100"));
    assert!(md_zh.contains("`appcycle snapshots`"));
    assert!(!md_zh.contains('\x1b'));
    assert!(md_zh.lines().count() > 10);

    let md_en = render_doctor_markdown(&evaluate_doctor_report(&input, Locale::En), Locale::En);
    assert!(md_en.contains("# AppCycle System Health Report"));
    assert!(md_en.contains("| Metric | Value |"));
    assert!(md_en.contains("`appcycle snapshots`"));
    assert!(
        !md_en
            .chars()
            .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    );
}
