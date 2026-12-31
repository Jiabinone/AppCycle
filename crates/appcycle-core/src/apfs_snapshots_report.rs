//! APFS 本地快照审计报告格式化（Markdown）与原子 JSON 导出。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apfs_snapshots::ApfsSnapshotsReport;
use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, home_dir, unique_export_path,
    write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::format_size;
use crate::{i18n_core, serialize_pretty_json};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApfsSnapshotCreateOutput {
    pub created_message: String,
    pub report: ApfsSnapshotsReport,
}

fn format_source_label(source: &str, loc: Locale) -> &str {
    if source == "Time Machine" {
        pick_for(loc, "时间机器", "Time Machine")
    } else if source == "APFS Local" {
        pick_for(loc, "APFS 本地", "APFS Local")
    } else {
        source
    }
}

/// 将 `ApfsSnapshotsReport` 渲染为中英双语 Markdown 审计清单。
pub fn format_apfs_snapshots_markdown(report: &ApfsSnapshotsReport, loc: Locale) -> String {
    let title = pick_for(
        loc,
        "# APFS 本地快照审计清单",
        "# APFS Local Snapshots Audit Report",
    );
    let volume = if report.volume.trim().is_empty() {
        "/"
    } else {
        report.volume.trim()
    };
    let avail = if report.volume_available_bytes > 0 {
        format_size(report.volume_available_bytes)
    } else {
        "—".to_string()
    };
    let count = report.snapshots.len();

    let summary = match loc {
        Locale::ZhHans => format!(
            "- 卷路径：`{}`\n- 根卷可用空间：{}\n- 快照总数：{} 个",
            escape_markdown_cell(volume),
            avail,
            count
        ),
        Locale::En => format!(
            "- Volume: `{}`\n- Root Volume Available: {}\n- Total Snapshots: {}",
            escape_markdown_cell(volume),
            avail,
            count
        ),
    };

    if report.snapshots.is_empty() {
        let empty = pick_for(
            loc,
            "当前未检测到 APFS 本地快照。",
            "No local APFS snapshots detected.",
        );
        return if let Some(err) = report.error.as_deref().filter(|s| !s.trim().is_empty()) {
            let note_prefix = pick_for(loc, "备注：", "Note: ");
            format!(
                "{title}\n\n{summary}\n\n{empty}\n\n{note_prefix}{}\n",
                err.trim()
            )
        } else {
            format!("{title}\n\n{summary}\n\n{empty}\n")
        };
    }

    let header = match loc {
        Locale::ZhHans => "| 时间 | 相对年龄 | 来源 | 快照 ID |\n| --- | --- | --- | --- |",
        Locale::En => "| Time | Age | Source | Snapshot ID |\n| --- | --- | --- | --- |",
    };

    let mut lines = Vec::with_capacity(report.snapshots.len() + 4);
    lines.push(title.to_string());
    lines.push(String::new());
    lines.push(summary);
    lines.push(String::new());
    lines.push(header.to_string());

    for snap in &report.snapshots {
        let age = if snap.age_label.trim().is_empty() {
            "—"
        } else {
            snap.age_label.trim()
        };
        let src = format_source_label(&snap.source, loc);
        lines.push(format!(
            "| {} | {} | {} | `{}` |",
            escape_markdown_cell(&snap.display_time),
            escape_markdown_cell(age),
            escape_markdown_cell(src),
            escape_markdown_cell(&snap.id),
        ));
    }

    lines.join("\n") + "\n"
}

fn ensure_export_dir(dir: &Path, loc: Locale) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "{}: {}",
            pick_for(loc, "创建导出目录失败", "Failed to create export directory"),
            e
        )
    })?;
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        format!(
            "{}: {}",
            pick_for(
                loc,
                "校验导出目录失败",
                "Failed to inspect export directory"
            ),
            e
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            loc,
            "导出目录无效或为符号链接",
            "Export directory is invalid or a symbolic link",
        )
        .into());
    }
    Ok(())
}

fn export_apfs_snapshots_json_to_dir_at(
    report: &ApfsSnapshotsReport,
    dir: &Path,
    stamp: &str,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    ensure_export_dir(dir, loc)?;
    let json = serialize_pretty_json(report)?;
    let path = unique_export_path(dir, &format!("AppCycle-APFS-Snapshots-{stamp}"), "json");
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

fn export_apfs_snapshots_json_to_dir(
    report: &ApfsSnapshotsReport,
    dir: &Path,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp_now();
    export_apfs_snapshots_json_to_dir_at(report, dir, &stamp)
}

/// 将 `ApfsSnapshotsReport` 以格式化 JSON 原子写入 `~/Downloads/AppCycle-APFS-Snapshots-<YYYYMMDD-HHMMSS>.json`（`0o600` 权限）。
pub fn export_apfs_snapshots_json(report: &ApfsSnapshotsReport) -> Result<PathBuf, String> {
    let loc = current_locale();
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_apfs_snapshots_json_to_dir(report, &downloads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apfs_snapshots::ApfsSnapshot;

    fn sample_report(snapshots: Vec<ApfsSnapshot>) -> ApfsSnapshotsReport {
        ApfsSnapshotsReport {
            volume: "/".to_string(),
            available: true,
            snapshots,
            volume_total_bytes: 1_000_000_000_000,
            volume_available_bytes: 250_000_000_000,
            error: None,
        }
    }

    fn sample_snapshot() -> ApfsSnapshot {
        ApfsSnapshot {
            id: "com.apple.TimeMachine.2026-12-31-204500.local".to_string(),
            date_token: "2026-12-31-204500".to_string(),
            display_time: "2026-12-31 20:45:00".to_string(),
            age_label: "1 小时内".to_string(),
            volume: "/".to_string(),
            source: "Time Machine".to_string(),
        }
    }

    #[test]
    fn format_apfs_snapshots_markdown_renders_bilingual_table_and_empty_state() {
        let filled = sample_report(vec![sample_snapshot()]);
        let zh = format_apfs_snapshots_markdown(&filled, Locale::ZhHans);
        assert!(zh.contains("# APFS 本地快照审计清单"));
        assert!(zh.contains("`/`"));
        assert!(zh.contains("快照总数：1 个"));
        assert!(zh.contains("| 时间 | 相对年龄 | 来源 | 快照 ID |"));
        assert!(zh.contains("2026-12-31 20:45:00"));
        assert!(zh.contains("时间机器"));
        assert!(zh.contains("com.apple.TimeMachine.2026-12-31-204500.local"));

        let en = format_apfs_snapshots_markdown(&filled, Locale::En);
        assert!(en.contains("# APFS Local Snapshots Audit Report"));
        assert!(en.contains("Total Snapshots: 1"));
        assert!(en.contains("| Time | Age | Source | Snapshot ID |"));
        assert!(en.contains("Time Machine"));

        let empty = sample_report(Vec::new());
        let zh_empty = format_apfs_snapshots_markdown(&empty, Locale::ZhHans);
        let en_empty = format_apfs_snapshots_markdown(&empty, Locale::En);
        assert!(zh_empty.contains("当前未检测到 APFS 本地快照。"));
        assert!(en_empty.contains("No local APFS snapshots detected."));
        assert!(!zh_empty.contains("| 时间 |"));
        assert!(!en_empty.contains("| Time |"));
    }

    #[test]
    fn format_apfs_snapshots_markdown_escapes_pipe_and_newlines() {
        let mut snap = sample_snapshot();
        snap.source = "APFS|Local\nLine".to_string();
        snap.age_label = String::new();
        let report = sample_report(vec![snap]);
        let md = format_apfs_snapshots_markdown(&report, Locale::En);
        assert!(md.contains("APFS\\|Local Line"));
        assert!(md.contains("| — |"));
    }

    #[test]
    fn export_apfs_snapshots_json_writes_valid_atomic_0600_json() {
        let temp_dir =
            std::env::temp_dir().join(format!("appcycle_apfs_report_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let report = sample_report(vec![sample_snapshot()]);
        let path = export_apfs_snapshots_json_to_dir(&report, &temp_dir).expect("export json");

        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert!(fname.starts_with("AppCycle-APFS-Snapshots-"));
        assert!(fname.ends_with(".json"));

        let raw = std::fs::read_to_string(&path).expect("read exported json");
        let parsed: ApfsSnapshotsReport = serde_json::from_str(&raw).expect("parse exported json");
        assert_eq!(parsed.volume, "/");
        assert_eq!(parsed.volume_available_bytes, 250_000_000_000);
        assert_eq!(parsed.snapshots.len(), 1);
        assert_eq!(
            parsed.snapshots[0].id,
            "com.apple.TimeMachine.2026-12-31-204500.local"
        );

        let first = export_apfs_snapshots_json_to_dir_at(&report, &temp_dir, "20261231-210000")
            .expect("first export");
        let empty_report = sample_report(Vec::new());
        let second =
            export_apfs_snapshots_json_to_dir_at(&empty_report, &temp_dir, "20261231-210000")
                .expect("second export");
        assert_eq!(
            first.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-APFS-Snapshots-20261231-210000.json")
        );
        assert_eq!(
            second.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-APFS-Snapshots-20261231-210000-2.json")
        );
        let parsed_first: ApfsSnapshotsReport =
            serde_json::from_str(&std::fs::read_to_string(&first).expect("read first"))
                .expect("parse first");
        let parsed_second: ApfsSnapshotsReport =
            serde_json::from_str(&std::fs::read_to_string(&second).expect("read second"))
                .expect("parse second");
        assert_eq!(parsed_first.snapshots.len(), 1);
        assert_eq!(parsed_second.snapshots.len(), 0);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[cfg(unix)]
    #[test]
    fn export_apfs_snapshots_json_rejects_symlink_dir() {
        let base =
            std::env::temp_dir().join(format!("appcycle_apfs_symlink_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let real = base.join("real");
        let link = base.join("link");
        std::fs::create_dir_all(&real).expect("mkdir real");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");

        let report = sample_report(Vec::new());
        assert!(export_apfs_snapshots_json_to_dir(&report, &link).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn apfs_snapshot_create_output_serializes_expected_fields() {
        let payload = ApfsSnapshotCreateOutput {
            created_message: "Created local APFS snapshot: 2026-12-31 20:45:00".to_string(),
            report: sample_report(vec![sample_snapshot()]),
        };
        let json = serialize_pretty_json(&payload).expect("serialize");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("parse json");
        assert_eq!(
            parsed.get("created_message").and_then(|v| v.as_str()),
            Some("Created local APFS snapshot: 2026-12-31 20:45:00")
        );
        assert_eq!(
            parsed
                .get("report")
                .and_then(|r| r.get("snapshots"))
                .and_then(|s| s.as_array())
                .map(|a| a.len()),
            Some(1)
        );
    }
}
