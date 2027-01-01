use super::*;
use appcycle_core::apfs_snapshots::ApfsSnapshot;
use appcycle_core::large_files::duplicates::DuplicateFileGroup;
use appcycle_core::large_files::{LargeFileItem, LargeFileKind};

fn sample_snap(token: &str) -> ApfsSnapshot {
    ApfsSnapshot {
        id: format!("com.apple.TimeMachine.{token}.local"),
        date_token: token.into(),
        display_time: format!("{} 20:00:00", &token[0..10]),
        age_label: "1h ago".into(),
        volume: "/".into(),
        source: "Time Machine".into(),
    }
}

fn make_lf_item(id: usize, name: &str, size_bytes: u64, age_days: u32) -> LargeFileItem {
    LargeFileItem {
        id,
        name: name.into(),
        path: format!("~/Downloads/{name}"),
        abs_path: format!("/tmp/{name}"),
        kind: LargeFileKind::AiModel,
        size_bytes,
        age_days,
        age_label: format!("{age_days} days ago"),
        selected: false,
    }
}

fn parse_lf(cmdline: &str, as_json: bool) -> Result<LargeFilesCliOptions, String> {
    let args: Vec<String> = cmdline.split_whitespace().map(str::to_string).collect();
    parse_large_files_options(&args, as_json, Locale::En)
}

fn parse_snap(cmdline: &str, as_json: bool) -> Result<SnapshotsCliOptions, String> {
    let args: Vec<String> = cmdline.split_whitespace().map(str::to_string).collect();
    parse_snapshots_options(&args, as_json, Locale::En)
}

#[test]
fn parse_options_validates_large_files_and_snapshots_flags() {
    let opts = parse_lf(
        "--dir ~/Downloads --min-mb 250 --limit=40 --kind AI-Model --stale-days 30 --duplicates --markdown",
        false,
    )
    .expect("valid options");
    assert_eq!(
        (opts.dir.as_deref(), opts.min_mb, opts.limit),
        (Some("~/Downloads"), 250, 40)
    );
    assert_eq!(
        (opts.filter.kind, opts.filter.stale_days),
        (Some(LargeFileKind::AiModel), Some(30))
    );
    assert!(opts.filter.duplicates_only && opts.as_markdown && !opts.as_json);

    for bad in [
        "--json --markdown",
        "--limit 0",
        "--kind bogus",
        "/tmp/extra",
        "--bogus",
        "--stale-days abc",
        "--dir /tmp --dir=/var",
    ] {
        assert!(parse_lf(bad, false).is_err(), "{bad}");
    }
    assert!(
        parse_large_files_options(&["--dir".into(), "  ".into()], false, Locale::En).is_err()
    );

    let dry = parse_snap("--create --prune-keep 3 --markdown", false).expect("dry");
    assert!(dry.create && !dry.apply && dry.as_markdown);
    assert_eq!(dry.policy, Some(ApfsRetentionPolicy::KeepLatest(3)));

    let apply = parse_snap("--prune-older-days=7 --apply --yes --json", true).expect("apply");
    assert!(apply.apply && apply.yes && apply.as_json);
    assert_eq!(
        apply.policy,
        Some(ApfsRetentionPolicy::KeepWithinHours(168))
    );

    for bad in [
        "--prune-keep 3 --prune-older-days 7",
        "--json --markdown",
        "--prune-keep 0",
        "--prune-older-days 0",
        "--apply --yes",
        "--prune-keep 2 --apply",
        "extra",
        "--unknown",
    ] {
        assert!(parse_snap(bad, false).is_err(), "{bad}");
    }
}

#[test]
fn large_files_markdown_and_text_formatting_include_filtered_summary_and_duplicates() {
    let sz = 200 * 1024 * 1024;
    let report = LargeFilesReport {
        roots: vec!["~/Downloads".into()],
        min_bytes: 100 * 1024 * 1024,
        total_bytes: sz * 2,
        items: vec![
            make_lf_item(1, "a.gguf", sz, 40),
            make_lf_item(2, "b.gguf", sz, 40),
        ],
        duplicate_groups: vec![DuplicateFileGroup {
            group_id: 1,
            size_bytes: sz,
            paths: vec!["/tmp/a.gguf".into(), "/tmp/b.gguf".into()],
            keep_path: "/tmp/a.gguf".into(),
            redundant_paths: vec!["/tmp/b.gguf".into()],
            reclaimable_bytes: sz,
        }],
        ..Default::default()
    };
    let md = format_large_files_markdown(&report, &report.items, Locale::En);
    assert!(md.contains("# AppCycle Large Files Radar Report") && md.contains("a.gguf"));
    let zh = format_large_files_text_lines(&report, 100, Locale::ZhHans);
    let en = format_large_files_text_lines(&report, 100, Locale::En);
    assert!(zh.iter().any(|l| l.contains("精确重复副本：1 组")));
    assert!(en.iter().any(|l| l.contains("Exact duplicates: 1 group,")));
    assert!(en[0].contains("2 files found"));
    let mut single = report;
    single.items.truncate(1);
    single.duplicate_groups.clear();
    single.total_bytes = sz;
    assert!(format_large_files_text_lines(&single, 100, Locale::En)[0].contains("1 file found"));
}

#[test]
fn snapshot_text_distinguishes_a_full_disk_from_missing_metrics() {
    for (loc, unknown) in [(Locale::ZhHans, "未知"), (Locale::En, "Unavailable")] {
        let mut report = ApfsSnapshotsReport {
            volume: "/".into(),
            available: true,
            snapshots: vec![sample_snap("2026-12-31-200000")],
            ..Default::default()
        };
        let missing = snapshot_list_header(&report, loc).expect("live list");
        assert!(missing.contains(unknown) && !missing.contains("0 B"));
        report.volume_total_bytes = 500 * 1024 * 1024 * 1024;
        let full = snapshot_list_header(&report, loc).expect("full");
        assert!(full.contains("0 B"));
        report.volume_available_bytes = 1024 * 1024 * 1024;
        let free = snapshot_list_header(&report, loc).expect("free");
        assert!(free.contains("1.00 GB"));
        report.snapshots.clear();
        assert!(snapshot_list_header(&report, loc).is_ok());
        report.available = false;
        assert!(snapshot_list_header(&report, loc).is_err());
        report.available = true;
        report.error = Some("permission denied".into());
        assert!(snapshot_list_header(&report, loc).is_err());
    }
}

#[test]
fn snapshots_plan_json_and_markdown_render_dry_run_and_apply_states() {
    let report = ApfsSnapshotsReport {
        volume: "/".into(),
        available: true,
        snapshots: vec![
            sample_snap("2026-12-31-200000"),
            sample_snap("2026-12-30-200000"),
        ],
        ..Default::default()
    };
    let now = 1_798_761_600; // 2027-01-01 00:00:00，晚于两份样本。
    let plan = plan_apfs_retention(&report.snapshots, ApfsRetentionPolicy::KeepLatest(1), now);
    let summary = format_retention_plan_summary(&plan, Locale::En);
    let md = format_snapshots_markdown_ops(&report, None, Some(&plan), None, Locale::En);
    assert!(
        md.contains("# APFS Local Snapshots Audit Report")
            && md.contains("## Retention Policy Plan")
    );
    assert!(md.contains("2026-12-31-200000") && md.contains("2026-12-30-200000"));

    let lines = format_snapshots_plan_text_lines(&report, &plan, true, Locale::ZhHans);
    assert!(
        lines[0].starts_with("[预演] ")
            && lines.iter().any(|l| l.contains("[保留]"))
            && lines.iter().any(|l| l.contains("[待清理]"))
    );

    let prune = ApfsBatchPruneResult {
        deleted: 1,
        failed: vec![("2026-12-30-200000".into(), "denied".into())],
    };
    let json = format_snapshots_ops_json(None, false, &report, &plan, &summary, Some(&prune))
        .expect("json");
    assert!(
        json.contains("\"dry_run\": false")
            && json.contains("\"delete_tokens\"")
            && json.contains("\"deleted\": 1")
            && json.contains("\"date_token\": \"2026-12-30-200000\"")
    );
}
