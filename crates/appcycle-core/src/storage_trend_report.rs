//! 存储增长追踪扩展报告：多基线时间轴归一化、单条基线安全删除与 Markdown/JSON 差异报告导出。

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::fs_utils::{VolumeSpace, home_dir, write_file_atomic_nofollow};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::models::{AppEntry, CleanupItem, format_size};
use crate::release_date::local_utc_offset_secs;

use super::{
    AppStorageDelta, AppStoragePoint, StorageBaseline, StorageDiffReport, build_storage_baseline,
    diff_storage_snapshots, format_elapsed_for, format_epoch_label, format_signed_bytes,
    load_baselines_from, require_store_path, save_baselines_to,
};

const MAX_MD_ROWS: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineBarPoint {
    pub baseline_id: String,
    pub timestamp_label: String,
    pub volume_available_bytes: u64,
    pub total_apps_bytes: u64,
    pub apps_ratio: f32,
}

/// 按时间正序截取最近 `max_points` 条基线，并将 `total_apps_bytes` 归一化到 `[0.12, 1.0]`。
pub fn build_timeline_points(
    baselines: &[StorageBaseline],
    max_points: usize,
) -> Vec<TimelineBarPoint> {
    if baselines.is_empty() || max_points == 0 {
        return Vec::new();
    }
    let mut ordered: Vec<&StorageBaseline> = baselines.iter().collect();
    ordered.sort_by(|a, b| {
        a.epoch_secs
            .cmp(&b.epoch_secs)
            .then_with(|| a.id.cmp(&b.id))
    });
    let skip = ordered.len().saturating_sub(max_points);
    let recent = &ordered[skip..];

    let min_b = recent.iter().map(|b| b.total_apps_bytes).min().unwrap_or(0);
    let max_b = recent.iter().map(|b| b.total_apps_bytes).max().unwrap_or(0);
    let span = max_b.saturating_sub(min_b);

    recent
        .iter()
        .map(|b| {
            let apps_ratio = if span == 0 {
                if max_b == 0 { 0.12 } else { 1.0 }
            } else {
                let norm = (b.total_apps_bytes.saturating_sub(min_b)) as f64 / span as f64;
                (0.12 + 0.88 * norm).clamp(0.12, 1.0) as f32
            };
            TimelineBarPoint {
                baseline_id: b.id.clone(),
                timestamp_label: b.timestamp_label.clone(),
                volume_available_bytes: b.volume_available_bytes,
                total_apps_bytes: b.total_apps_bytes,
                apps_ratio,
            }
        })
        .collect()
}

/// 从指定基线存储文件中移除匹配 `id` 的单条基线并原子落盘；未命中返回 `Ok(false)`。
pub fn delete_baseline_from(path: &Path, id: &str) -> Result<bool, String> {
    if id.is_empty() {
        return Ok(false);
    }
    let mut existing = load_baselines_from(path);
    let before = existing.len();
    existing.retain(|b| b.id != id);
    if existing.len() == before {
        return Ok(false);
    }
    save_baselines_to(path, &existing)?;
    Ok(true)
}

/// 从默认基线存储路径移除指定 `id` 的单条基线。
pub fn delete_baseline_by_id(id: &str) -> Result<bool, String> {
    let path = require_store_path()?;
    delete_baseline_from(&path, id)
}

/// 删除某条基线后，优先回退到同位置下一条基线；若删的是最后一条则选末尾基线。
pub fn next_baseline_id_after_delete(
    deleted_idx: Option<usize>,
    remaining: &[StorageBaseline],
) -> Option<String> {
    deleted_idx
        .and_then(|i| remaining.get(i).or_else(|| remaining.last()))
        .or_else(|| remaining.first())
        .map(|b| b.id.clone())
}

/// 用当前应用与清理项状态生成即时快照，并与指定基线对比得出差异报告。
pub fn diff_current_against_baseline(
    baseline: &StorageBaseline,
    apps: &[AppEntry],
    cleanup_items: &[CleanupItem],
    volume: Option<VolumeSpace>,
) -> StorageDiffReport {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cur = build_storage_baseline(apps, cleanup_items, volume, now, format_epoch_label(now));
    diff_storage_snapshots(baseline, &cur)
}

/// 按忽略大小写的 `bundle_id` 或应用名匹配已管应用 ID。
pub fn find_matching_app_id(apps: &[AppEntry], bundle_id: &str, name: &str) -> Option<usize> {
    let (bid, nm) = (bundle_id.trim(), name.trim());
    if !bid.is_empty()
        && let Some(a) = apps.iter().find(|a| a.bundle_id.eq_ignore_ascii_case(bid))
    {
        return Some(a.id);
    }
    (!nm.is_empty())
        .then(|| apps.iter().find(|a| a.name.eq_ignore_ascii_case(nm)))
        .flatten()
        .map(|a| a.id)
}

fn escape_md_cell(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        match ch {
            '\r' | '\n' => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
            '|' => {
                out.push_str("\\|");
                prev_space = false;
            }
            _ => {
                out.push(ch);
                prev_space = ch == ' ';
            }
        }
    }
    out.trim().to_string()
}

fn append_delta_table(out: &mut String, heading: String, items: &[AppStorageDelta], loc: Locale) {
    let _ = writeln!(out, "## {heading}\n");
    if items.is_empty() {
        out.push_str(pick_for(loc, "暂无变化条目。\n\n", "No entries.\n\n"));
        return;
    }
    out.push_str(pick_for(
        loc,
        "| 应用 | Bundle ID | 基线 | 当前 | 本体变化 | 数据变化 | 总变化 |\n| --- | --- | --- | --- | --- | --- | --- |\n",
        "| App | Bundle ID | Baseline | Current | App Delta | Data Delta | Total Delta |\n| --- | --- | --- | --- | --- | --- | --- |\n",
    ));
    for d in items.iter().take(MAX_MD_ROWS) {
        let bid = if d.bundle_id.trim().is_empty() {
            "-"
        } else {
            d.bundle_id.trim()
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} |",
            escape_md_cell(&d.name),
            escape_md_cell(bid),
            format_size(d.baseline_total_bytes),
            format_size(d.current_total_bytes),
            format_signed_bytes(d.binary_delta_bytes),
            format_signed_bytes(d.data_delta_bytes),
            format_signed_bytes(d.total_delta_bytes),
        );
    }
    out.push('\n');
}

fn append_point_list(out: &mut String, heading: String, items: &[AppStoragePoint], prefix: char) {
    if items.is_empty() {
        return;
    }
    let _ = writeln!(out, "## {heading}\n");
    for item in items.iter().take(MAX_MD_ROWS) {
        let name = escape_md_cell(&item.name);
        let size = format_size(item.total_bytes());
        if item.bundle_id.trim().is_empty() {
            let _ = writeln!(out, "- {prefix} {name} — {size}");
        } else {
            let bid = escape_md_cell(item.bundle_id.trim());
            let _ = writeln!(out, "- {prefix} {name} (`{bid}`) — {size}");
        }
    }
    out.push('\n');
}

/// 将存储差异报告格式化为中/英文 Markdown 审计摘要。
pub fn format_storage_diff_markdown(diff: &StorageDiffReport, loc: Locale) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 空间趋势差异审计报告\n\n",
        "# AppCycle Storage Trend Diff Report\n\n",
    ));
    let elapsed = format_elapsed_for(diff.elapsed_secs, loc);
    let free_delta = format_signed_bytes(diff.volume_available_delta_bytes);
    let apps_delta = format_signed_bytes(diff.apps_total_delta_bytes);
    let clean_delta = format_signed_bytes(diff.cleanup_total_delta_bytes);
    match loc {
        Locale::ZhHans => {
            let _ = writeln!(
                out,
                "- 对比基线：{} (ID: {})\n- 当前快照：{}\n- 距基线时长：{elapsed}\n- 可用空间变化：{free_delta}\n- 已管应用变化：{apps_delta}\n- 可清理缓存变化：{clean_delta}\n",
                diff.baseline_label, diff.baseline_id, diff.current_label
            );
        }
        Locale::En => {
            let _ = writeln!(
                out,
                "- Baseline: {} (ID: {})\n- Current Snapshot: {}\n- Elapsed: {elapsed}\n- Free Space Delta: {free_delta}\n- Managed Apps Delta: {apps_delta}\n- Cleanable Cache Delta: {clean_delta}\n",
                diff.baseline_label, diff.baseline_id, diff.current_label
            );
        }
    }

    let grow_heading = match loc {
        Locale::ZhHans => format!("Top 增长应用 ({})", diff.growing_apps.len()),
        Locale::En => format!("Top Growing Apps ({})", diff.growing_apps.len()),
    };
    append_delta_table(&mut out, grow_heading, &diff.growing_apps, loc);

    if !diff.shrinking_apps.is_empty() {
        let shrink_heading = match loc {
            Locale::ZhHans => format!("体积缩减应用 ({})", diff.shrinking_apps.len()),
            Locale::En => format!("Shrinking Apps ({})", diff.shrinking_apps.len()),
        };
        append_delta_table(&mut out, shrink_heading, &diff.shrinking_apps, loc);
    }

    let added_heading = match loc {
        Locale::ZhHans => format!("新增应用 ({})", diff.added_apps.len()),
        Locale::En => format!("Newly Installed Apps ({})", diff.added_apps.len()),
    };
    append_point_list(&mut out, added_heading, &diff.added_apps, '+');

    let removed_heading = match loc {
        Locale::ZhHans => format!("移除应用 ({})", diff.removed_apps.len()),
        Locale::En => format!("Removed Apps ({})", diff.removed_apps.len()),
    };
    append_point_list(&mut out, removed_heading, &diff.removed_apps, '-');
    out
}

fn format_compact_local_stamp(unix_secs: i64, offset_secs: i64) -> String {
    let local = unix_secs.saturating_add(offset_secs);
    let days = local.div_euclid(86_400);
    let sec_of_day = local.rem_euclid(86_400) as u32;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let base_year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = base_year + i64::from(month <= 2);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        year,
        month,
        day,
        sec_of_day / 3600,
        (sec_of_day % 3600) / 60,
        sec_of_day % 60
    )
}

/// 将 `StorageDiffReport` 以 `0o600` 权限原子写入指定目录（拒绝符号链接）。
pub fn export_storage_diff_json_to_dir(
    diff: &StorageDiffReport,
    dir: &Path,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .to_string());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "创建导出目录失败: ",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }
    let json = serde_json::to_string_pretty(diff).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化存储趋势报告失败: ",
            "Failed to serialize storage trend report: ",
            e,
        )
    })?;
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let stamp = format_compact_local_stamp(now_secs, local_utc_offset_secs());
    let path = dir.join(format!("AppCycle-StorageTrend-{stamp}.json"));
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将 `StorageDiffReport` 原子导出到 `~/Downloads/AppCycle-StorageTrend-<YYYYMMDD-HHMMSS>.json`。
pub fn export_storage_diff_json_to_downloads(diff: &StorageDiffReport) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    export_storage_diff_json_to_dir(diff, &downloads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;

    fn temp_store_path(tag: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!(
                "appcycle-trend-report-{}-{tag}-{seq}",
                std::process::id()
            ))
            .join("storage_trend.json")
    }

    fn mk_base(epoch: u64, avail: u64, apps_b: u64) -> StorageBaseline {
        StorageBaseline {
            id: epoch.to_string(),
            epoch_secs: epoch,
            timestamp_label: format!("t-{epoch}"),
            volume_total_bytes: 500 * GB,
            volume_available_bytes: avail,
            total_apps_bytes: apps_b,
            total_cleanup_bytes: 0,
            app_count: 0,
            apps: Vec::new(),
        }
    }

    fn sample_diff() -> StorageDiffReport {
        StorageDiffReport {
            baseline_id: "1700000000".into(),
            baseline_label: "2023-11-14 22:13 UTC".into(),
            current_label: "2023-11-15 22:13 UTC".into(),
            elapsed_secs: 86_400,
            volume_available_delta_bytes: -(2 * GB as i64),
            apps_total_delta_bytes: 350 * MB as i64,
            cleanup_total_delta_bytes: -(50 * MB as i64),
            growing_apps: vec![AppStorageDelta {
                bundle_id: "com.example.heavy".into(),
                name: "Heavy|App".into(),
                baseline_total_bytes: 200 * MB,
                current_total_bytes: 600 * MB,
                binary_delta_bytes: 100 * MB as i64,
                data_delta_bytes: 300 * MB as i64,
                total_delta_bytes: 400 * MB as i64,
            }],
            shrinking_apps: vec![AppStorageDelta {
                bundle_id: "com.example.slim".into(),
                name: "Slimmer".into(),
                baseline_total_bytes: 300 * MB,
                current_total_bytes: 250 * MB,
                binary_delta_bytes: 0,
                data_delta_bytes: -(50 * MB as i64),
                total_delta_bytes: -(50 * MB as i64),
            }],
            added_apps: vec![AppStoragePoint {
                bundle_id: "com.example.new".into(),
                name: "NewApp".into(),
                binary_bytes: 120 * MB,
                data_bytes: 30 * MB,
            }],
            removed_apps: vec![AppStoragePoint {
                bundle_id: "com.example.old".into(),
                name: "OldApp".into(),
                binary_bytes: 80 * MB,
                data_bytes: 20 * MB,
            }],
        }
    }

    #[test]
    fn build_timeline_points_orders_chronologically_caps_and_normalizes() {
        assert!(build_timeline_points(&[], 10).is_empty());
        assert!(build_timeline_points(&[mk_base(100, 200 * GB, 50 * GB)], 0).is_empty());

        let single = build_timeline_points(&[mk_base(100, 200 * GB, 50 * GB)], 10);
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].baseline_id, "100");
        assert!((0.12..=1.0).contains(&single[0].apps_ratio));

        let equal_zero =
            build_timeline_points(&[mk_base(100, 200 * GB, 0), mk_base(200, 190 * GB, 0)], 10);
        assert!(
            equal_zero
                .iter()
                .all(|p| (p.apps_ratio - 0.12).abs() < 1e-4)
        );

        // 传入乱序且超出 max_points=3 的基线，应截取最近 3 条并按时间正序排列
        let list = vec![
            mk_base(300, 180 * GB, 150 * GB),
            mk_base(100, 220 * GB, 50 * GB),
            mk_base(400, 160 * GB, 200 * GB),
            mk_base(200, 200 * GB, 100 * GB),
        ];
        let pts = build_timeline_points(&list, 3);
        assert_eq!(pts.len(), 3);
        assert_eq!(
            pts.iter()
                .map(|p| p.baseline_id.as_str())
                .collect::<Vec<_>>(),
            vec!["200", "300", "400"]
        );
        assert!((pts[0].apps_ratio - 0.12).abs() < 1e-4);
        assert!((pts[2].apps_ratio - 1.0).abs() < 1e-4);
        assert!(pts[1].apps_ratio > pts[0].apps_ratio && pts[1].apps_ratio < pts[2].apps_ratio);
    }

    #[test]
    fn delete_baseline_from_removes_matching_id_and_handles_missing() {
        let path = temp_store_path("delete");
        save_baselines_to(
            &path,
            &[
                mk_base(1000, 200 * GB, 50 * GB),
                mk_base(2000, 190 * GB, 60 * GB),
                mk_base(3000, 180 * GB, 70 * GB),
            ],
        )
        .unwrap();

        assert!(!delete_baseline_from(&path, "").unwrap());
        assert!(!delete_baseline_from(&path, "9999").unwrap());
        assert_eq!(load_baselines_from(&path).len(), 3);

        assert!(delete_baseline_from(&path, "2000").unwrap());
        let remaining = load_baselines_from(&path);
        assert_eq!(remaining.len(), 2);
        assert_eq!(
            remaining.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            vec!["3000", "1000"]
        );
        assert!(!delete_baseline_from(&path, "2000").unwrap());

        let rem_ids = [mk_base(3000, 0, 0), mk_base(1000, 0, 0)];
        assert_eq!(
            next_baseline_id_after_delete(Some(0), &rem_ids).as_deref(),
            Some("3000")
        );
        assert_eq!(
            next_baseline_id_after_delete(Some(1), &rem_ids).as_deref(),
            Some("1000")
        );
        assert_eq!(
            next_baseline_id_after_delete(Some(2), &rem_ids).as_deref(),
            Some("1000")
        );
        assert_eq!(next_baseline_id_after_delete(Some(0), &[]), None);

        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn format_storage_diff_markdown_renders_bilingual_sections() {
        let diff = sample_diff();
        let zh = format_storage_diff_markdown(&diff, Locale::ZhHans);
        assert!(zh.contains("2023-11-14 22:13 UTC"));
        assert!(zh.contains("1 天"));
        assert!(zh.contains("-2.00 GB"));
        assert!(zh.contains("Heavy\\|App"));
        assert!(zh.contains("+400.0 MB"));
        assert!(zh.contains("Slimmer"));
        assert!(zh.contains("NewApp"));
        assert!(zh.contains("OldApp"));

        let en = format_storage_diff_markdown(&diff, Locale::En);
        assert!(en.contains("Storage Trend Diff Report"));
        assert!(en.contains("1d"));
        assert!(en.contains("Heavy\\|App"));
        assert!(en.contains("Slimmer"));
        assert!(en.contains("NewApp"));
        assert!(en.contains("OldApp"));

        let empty = StorageDiffReport {
            baseline_id: "1".into(),
            baseline_label: "b".into(),
            current_label: "c".into(),
            ..Default::default()
        };
        assert!(format_storage_diff_markdown(&empty, Locale::En).contains("No entries."));
    }

    #[test]
    fn export_storage_diff_json_to_dir_writes_atomically_and_roundtrips() {
        let path = temp_store_path("export");
        let dir = path.parent().unwrap().join("exports");
        let diff = sample_diff();

        let exported = export_storage_diff_json_to_dir(&diff, &dir).unwrap();
        let fname = exported.file_name().unwrap().to_str().unwrap();
        assert!(fname.starts_with("AppCycle-StorageTrend-"));
        assert!(fname.ends_with(".json"));

        let raw = std::fs::read_to_string(&exported).unwrap();
        let decoded: StorageDiffReport = serde_json::from_str(&raw).unwrap();
        assert_eq!(decoded, diff);

        // 符号链接目录应被拒绝
        let sym_dir = path.parent().unwrap().join("sym_exports");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&dir, &sym_dir).unwrap();
        assert!(export_storage_diff_json_to_dir(&diff, &sym_dir).is_err());

        if let Some(root) = path.parent() {
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn find_matching_app_id_matches_bundle_id_then_name() {
        let app = |id: usize, name: &str, bid: &str| AppEntry {
            id,
            name: name.into(),
            icon_text: "AP".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: bid.into(),
            version: "1.0".into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: crate::models::AppSource::Manual,
            arch: crate::models::Arch::Arm64,
            signed_by: String::new(),
            path: format!("/Applications/{name}.app"),
            binary_size_bytes: 0,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        };
        let apps = vec![app(10, "Alpha", "com.example.Alpha"), app(20, "Beta", "")];
        assert_eq!(
            find_matching_app_id(&apps, "COM.EXAMPLE.ALPHA", "Other"),
            Some(10)
        );
        assert_eq!(find_matching_app_id(&apps, "", "beta"), Some(20));
        assert_eq!(find_matching_app_id(&apps, "", "Missing"), None);
    }
}
