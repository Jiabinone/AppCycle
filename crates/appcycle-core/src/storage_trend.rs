//! 存储增长追踪核心引擎：周期性记录精简磁盘/应用基线，并计算任意基线与当前状态的增量变化。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{VolumeSpace, home_dir, root_volume_space, write_file_atomic_nofollow};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::{AppEntry, CleanupItem, deduped_total_bytes, format_size};

#[path = "storage_trend_report.rs"]
pub mod report;
pub use report::*;

pub mod forecast;
pub use forecast::*;

pub const MAX_STORAGE_BASELINES: usize = 30;
pub const DEFAULT_AUTO_RECORD_INTERVAL_SECS: u64 = 6 * 3600;
const MAX_STORE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStoragePoint {
    pub bundle_id: String,
    pub name: String,
    pub binary_bytes: u64,
    pub data_bytes: u64,
}

impl AppStoragePoint {
    pub fn total_bytes(&self) -> u64 {
        self.binary_bytes.saturating_add(self.data_bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageBaseline {
    pub id: String,
    pub epoch_secs: u64,
    pub timestamp_label: String,
    pub volume_total_bytes: u64,
    pub volume_available_bytes: u64,
    pub total_apps_bytes: u64,
    pub total_cleanup_bytes: u64,
    pub app_count: usize,
    pub apps: Vec<AppStoragePoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStorageDelta {
    pub bundle_id: String,
    pub name: String,
    pub baseline_total_bytes: u64,
    pub current_total_bytes: u64,
    pub binary_delta_bytes: i64,
    pub data_delta_bytes: i64,
    pub total_delta_bytes: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageDiffReport {
    pub baseline_id: String,
    pub baseline_label: String,
    pub current_label: String,
    pub elapsed_secs: u64,
    pub volume_available_delta_bytes: i64,
    /// 任一侧没有有效容量时，数值字段以 0 占位，不代表空间没有变化。
    #[serde(default)]
    pub volume_delta_missing: bool,
    pub apps_total_delta_bytes: i64,
    pub cleanup_total_delta_bytes: i64,
    pub growing_apps: Vec<AppStorageDelta>,
    pub shrinking_apps: Vec<AppStorageDelta>,
    pub added_apps: Vec<AppStoragePoint>,
    pub removed_apps: Vec<AppStoragePoint>,
}

fn normalized_app_key(bundle_id: &str, name: &str) -> String {
    let bid = bundle_id.trim();
    if !bid.is_empty() {
        bid.to_ascii_lowercase()
    } else {
        name.trim().to_ascii_lowercase()
    }
}

fn signed_delta(current: u64, baseline: u64) -> i64 {
    if current >= baseline {
        (current - baseline).min(i64::MAX as u64) as i64
    } else {
        let diff = baseline - current;
        if diff > i64::MAX as u64 {
            i64::MIN
        } else {
            -(diff as i64)
        }
    }
}

fn sort_deltas(deltas: &mut [AppStorageDelta], desc: bool) {
    deltas.sort_by(|a, b| {
        let ord = if desc {
            b.total_delta_bytes.cmp(&a.total_delta_bytes)
        } else {
            a.total_delta_bytes.cmp(&b.total_delta_bytes)
        };
        ord.then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.bundle_id.cmp(&b.bundle_id))
    });
}

fn sort_points_desc(points: &mut [AppStoragePoint]) {
    points.sort_by(|a, b| {
        b.total_bytes()
            .cmp(&a.total_bytes())
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.bundle_id.cmp(&b.bundle_id))
    });
}

fn sort_newest_first(baselines: &mut [StorageBaseline]) {
    baselines.sort_by(|a, b| {
        b.epoch_secs
            .cmp(&a.epoch_secs)
            .then_with(|| b.id.cmp(&a.id))
    });
}

/// 将 Unix 秒级时间戳格式化为 `YYYY-MM-DD HH:MM UTC`（零外部依赖）。
pub fn format_epoch_label(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86_400) as i64;
    let rem = epoch_secs % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    let (h, min) = (rem / 3600, (rem % 3600) / 60);
    format!("{year:04}-{m:02}-{d:02} {h:02}:{min:02} UTC")
}

/// 构建精简存储基线：按小写 `bundle_id`（为空时回退 `name`）合并同应用本体体积，
/// 对同应用多副本的共享残留路径按 `r.path` 去重累加，并通过 `deduped_total_bytes` 跨应用去重总占用。
pub fn build_storage_baseline(
    apps: &[AppEntry],
    cleanup_items: &[CleanupItem],
    volume: Option<VolumeSpace>,
    epoch_secs: u64,
    timestamp_label: String,
) -> StorageBaseline {
    let app_refs: Vec<&AppEntry> = apps.iter().collect();
    let total_apps_bytes = deduped_total_bytes(&app_refs);
    let total_cleanup_bytes = cleanup_items
        .iter()
        .fold(0u64, |acc, c| acc.saturating_add(c.size_bytes));

    let mut merged: HashMap<String, (AppStoragePoint, std::collections::HashSet<&str>)> =
        HashMap::new();
    for app in apps {
        let key = normalized_app_key(&app.bundle_id, &app.name);
        let bid = app.bundle_id.trim();
        let name = app.name.trim();
        let (point, seen_paths) = merged.entry(key).or_insert_with(|| {
            (
                AppStoragePoint {
                    bundle_id: bid.to_string(),
                    name: name.to_string(),
                    binary_bytes: 0,
                    data_bytes: 0,
                },
                std::collections::HashSet::new(),
            )
        });
        point.binary_bytes = point.binary_bytes.saturating_add(app.binary_size_bytes);
        for r in &app.residuals {
            if seen_paths.insert(r.path.as_str()) {
                point.data_bytes = point.data_bytes.saturating_add(r.size_bytes);
            }
        }
        if point.bundle_id.is_empty() && !bid.is_empty() {
            point.bundle_id = bid.to_string();
        }
        if point.name.is_empty() && !name.is_empty() {
            point.name = name.to_string();
        }
    }

    let mut points: Vec<AppStoragePoint> = merged.into_values().map(|(p, _)| p).collect();
    sort_points_desc(&mut points);
    let (v_total, v_avail) = volume.map_or((0, 0), |v| (v.total_bytes, v.available_bytes));

    StorageBaseline {
        id: epoch_secs.to_string(),
        epoch_secs,
        timestamp_label,
        volume_total_bytes: v_total,
        volume_available_bytes: v_avail,
        total_apps_bytes,
        total_cleanup_bytes,
        app_count: points.len(),
        apps: points,
    }
}

pub fn build_current_baseline(apps: &[AppEntry], cleanup_items: &[CleanupItem]) -> StorageBaseline {
    let epoch_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    build_storage_baseline(
        apps,
        cleanup_items,
        root_volume_space(),
        epoch_secs,
        format_epoch_label(epoch_secs),
    )
}

fn non_empty_or(primary: &str, fallback: &str) -> String {
    if primary.is_empty() {
        fallback
    } else {
        primary
    }
    .to_string()
}

/// 对比基线与当前快照，输出容量变化、增长/缩减应用及新增/移除应用列表。
pub fn diff_storage_snapshots(
    baseline: &StorageBaseline,
    current: &StorageBaseline,
) -> StorageDiffReport {
    let base_map: HashMap<String, &AppStoragePoint> = baseline
        .apps
        .iter()
        .map(|p| (normalized_app_key(&p.bundle_id, &p.name), p))
        .collect();
    let cur_map: HashMap<String, &AppStoragePoint> = current
        .apps
        .iter()
        .map(|p| (normalized_app_key(&p.bundle_id, &p.name), p))
        .collect();

    let (mut growing_apps, mut shrinking_apps) = (Vec::new(), Vec::new());
    let (mut added_apps, mut removed_apps) = (Vec::new(), Vec::new());

    for (key, cur) in &cur_map {
        if let Some(base) = base_map.get(key) {
            let total_delta = signed_delta(cur.total_bytes(), base.total_bytes());
            if total_delta != 0 {
                let delta = AppStorageDelta {
                    bundle_id: non_empty_or(&cur.bundle_id, &base.bundle_id),
                    name: non_empty_or(&cur.name, &base.name),
                    baseline_total_bytes: base.total_bytes(),
                    current_total_bytes: cur.total_bytes(),
                    binary_delta_bytes: signed_delta(cur.binary_bytes, base.binary_bytes),
                    data_delta_bytes: signed_delta(cur.data_bytes, base.data_bytes),
                    total_delta_bytes: total_delta,
                };
                if total_delta > 0 {
                    growing_apps.push(delta);
                } else {
                    shrinking_apps.push(delta);
                }
            }
        } else {
            added_apps.push((*cur).clone());
        }
    }
    for (key, base) in &base_map {
        if !cur_map.contains_key(key) {
            removed_apps.push((*base).clone());
        }
    }

    sort_deltas(&mut growing_apps, true);
    sort_deltas(&mut shrinking_apps, false);
    sort_points_desc(&mut added_apps);
    sort_points_desc(&mut removed_apps);

    let volume_delta_missing = baseline.volume_total_bytes == 0 || current.volume_total_bytes == 0;
    StorageDiffReport {
        baseline_id: baseline.id.clone(),
        baseline_label: baseline.timestamp_label.clone(),
        current_label: current.timestamp_label.clone(),
        elapsed_secs: current.epoch_secs.saturating_sub(baseline.epoch_secs),
        volume_delta_missing,
        volume_available_delta_bytes: if volume_delta_missing {
            0
        } else {
            signed_delta(
                current.volume_available_bytes,
                baseline.volume_available_bytes,
            )
        },
        apps_total_delta_bytes: signed_delta(current.total_apps_bytes, baseline.total_apps_bytes),
        cleanup_total_delta_bytes: signed_delta(
            current.total_cleanup_bytes,
            baseline.total_cleanup_bytes,
        ),
        growing_apps,
        shrinking_apps,
        added_apps,
        removed_apps,
    }
}

pub fn format_signed_bytes(delta: i64) -> String {
    if delta == 0 {
        return "0 B".to_string();
    }
    let sign = if delta > 0 { '+' } else { '-' };
    format!("{}{}", sign, format_size(delta.unsigned_abs()))
}

pub fn format_elapsed_for(elapsed_secs: u64, locale: Locale) -> String {
    if elapsed_secs < 60 {
        pick_for(locale, "刚刚", "Just now").to_string()
    } else if elapsed_secs < 3600 {
        format!("{}{}", elapsed_secs / 60, pick_for(locale, " 分钟", "m"))
    } else if elapsed_secs < 86_400 {
        format!("{}{}", elapsed_secs / 3600, pick_for(locale, " 小时", "h"))
    } else {
        format!("{}{}", elapsed_secs / 86_400, pick_for(locale, " 天", "d"))
    }
}

pub fn format_elapsed(elapsed_secs: u64) -> String {
    format_elapsed_for(elapsed_secs, current_locale())
}

pub fn trend_store_path() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/com.appcycle.desktop/storage_trend.json"))
}

fn store_read_error(error: impl std::fmt::Display) -> String {
    crate::i18n_err::err_colon("读取基线失败", "Failed to read baselines", error)
}

fn store_limit_error() -> String {
    crate::i18n::pick(
        "空间趋势文件超过 16 MiB 上限",
        "Storage trend file exceeds the 16 MiB limit",
    )
    .into()
}

/// 只有目录或文件尚不存在时才能从空列表起步，避免自动记录覆盖异常数据。
fn read_baselines(path: &Path) -> Result<Vec<StorageBaseline>, String> {
    use std::io::Read;

    use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat};
    use rustix::io::Errno;

    let invalid = crate::i18n::pick(
        "空间趋势文件必须是普通文件",
        "Storage trend data must be a regular file",
    );
    let Some(name) = path.file_name() else {
        return Err(invalid.into());
    };
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let dir = match open(parent, flags | OFlags::DIRECTORY, Mode::empty()) {
        Ok(dir) => dir,
        Err(Errno::NOENT) => return Ok(Vec::new()),
        Err(e) => return Err(store_read_error(e)),
    };
    let info = match statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(info) => info,
        Err(Errno::NOENT) => return Ok(Vec::new()),
        Err(e) => return Err(store_read_error(e)),
    };
    if !FileType::from_raw_mode(info.st_mode).is_file() {
        return Err(invalid.into());
    }
    let fd = openat(&dir, name, flags, Mode::empty()).map_err(store_read_error)?;
    let file = std::fs::File::from(fd);
    let meta = file.metadata().map_err(store_read_error)?;
    if !meta.is_file() {
        return Err(invalid.into());
    }
    if meta.len() > MAX_STORE_BYTES {
        return Err(store_limit_error());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_STORE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(store_read_error)?;
    if bytes.len() as u64 > MAX_STORE_BYTES {
        return Err(store_limit_error());
    }
    let mut baselines: Vec<StorageBaseline> =
        serde_json::from_slice(&bytes).map_err(store_read_error)?;
    sort_newest_first(&mut baselines);
    Ok(baselines)
}

pub fn load_baselines_from(path: &Path) -> Vec<StorageBaseline> {
    read_baselines(path).unwrap_or_default()
}

/// 自动化查询需要区分首次使用与读取失败。
pub fn load_baselines_checked() -> Result<Vec<StorageBaseline>, String> {
    read_baselines(&require_store_path()?)
}

pub fn save_baselines_to(path: &Path, baselines: &[StorageBaseline]) -> Result<(), String> {
    let loc = current_locale();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let pfx = pick_for(
            loc,
            "创建存储趋势目录失败：",
            "Failed to create storage trend dir: ",
        );
        std::fs::create_dir_all(parent).map_err(|e| format!("{}{}", pfx, e))?;
    }
    let mut sorted = baselines.to_vec();
    sort_newest_first(&mut sorted);
    sorted.truncate(MAX_STORAGE_BASELINES);
    let pfx = pick_for(
        loc,
        "序列化存储基线失败：",
        "Failed to serialize baselines: ",
    );
    let json = serde_json::to_string_pretty(&sorted).map_err(|e| format!("{}{}", pfx, e))?;
    if json.len() as u64 > MAX_STORE_BYTES {
        return Err(store_limit_error());
    }
    write_file_atomic_nofollow(path, json.as_bytes(), 0o600)
}

pub fn record_baseline_at(
    path: &Path,
    baseline: StorageBaseline,
    min_interval_secs: u64,
) -> Result<bool, String> {
    let mut existing = read_baselines(path)?;
    if min_interval_secs > 0
        && let Some(latest) = existing.first()
        && baseline.epoch_secs < latest.epoch_secs.saturating_add(min_interval_secs)
    {
        return Ok(false);
    }
    existing.retain(|b| b.id != baseline.id);
    existing.push(baseline);
    save_baselines_to(path, &existing)?;
    Ok(true)
}

pub(crate) fn require_store_path() -> Result<PathBuf, String> {
    trend_store_path().ok_or_else(|| {
        pick_for(
            current_locale(),
            "无法定位存储基线所在的用户主目录",
            "Unable to locate home directory for storage baselines",
        )
        .to_string()
    })
}

pub fn load_baselines() -> Vec<StorageBaseline> {
    trend_store_path()
        .map(|p| load_baselines_from(&p))
        .unwrap_or_default()
}

pub fn record_baseline_if_due(
    apps: &[AppEntry],
    cleanup_items: &[CleanupItem],
    min_interval_secs: u64,
) -> Result<bool, String> {
    let path = require_store_path()?;
    let snap = build_current_baseline(apps, cleanup_items);
    record_baseline_at(&path, snap, min_interval_secs)
}

pub fn record_manual_baseline(
    apps: &[AppEntry],
    cleanup_items: &[CleanupItem],
) -> Result<StorageBaseline, String> {
    let path = require_store_path()?;
    let snap = build_current_baseline(apps, cleanup_items);
    record_baseline_at(&path, snap.clone(), 0)?;
    Ok(snap)
}

pub fn clear_baselines() -> Result<(), String> {
    save_baselines_to(&require_store_path()?, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSource, Arch, CleanupKind, ResidualFile};
    use std::sync::atomic::{AtomicU64, Ordering};

    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;

    fn temp_store_path(tag: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let name = format!("appcycle-trend-{}-{}-{}", std::process::id(), tag, id);
        std::env::temp_dir().join(name).join("storage_trend.json")
    }

    fn make_app(id: usize, name: &str, bid: &str, bin: u64, res: &[(&str, u64)]) -> AppEntry {
        let residuals = res
            .iter()
            .enumerate()
            .map(|(i, &(p, sz))| ResidualFile {
                id: i + 1,
                category: "AppSupport".into(),
                path: p.into(),
                size_bytes: sz,
                is_cache: false,
                selected: true,
                shared_with: Vec::new(),
            })
            .collect();
        AppEntry {
            id,
            name: name.into(),
            icon_text: "AP".into(),
            icon_color: 0x2563eb,
            icon_png_path: None,
            bundle_id: bid.into(),
            version: "1.0".into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: "Dev".into(),
            path: format!("/Applications/{name}.app"),
            binary_size_bytes: bin,
            last_opened_days: 0,
            last_opened_label: "Today".into(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals,
        }
    }

    fn pt(bid: &str, name: &str, binary_bytes: u64, data_bytes: u64) -> AppStoragePoint {
        AppStoragePoint {
            bundle_id: bid.into(),
            name: name.into(),
            binary_bytes,
            data_bytes,
        }
    }

    fn mk_base(
        epoch: u64,
        avail: u64,
        apps_b: u64,
        clean_b: u64,
        apps: Vec<AppStoragePoint>,
    ) -> StorageBaseline {
        StorageBaseline {
            id: epoch.to_string(),
            epoch_secs: epoch,
            timestamp_label: format!("t-{epoch}"),
            volume_total_bytes: 500 * GB,
            volume_available_bytes: avail,
            total_apps_bytes: apps_b,
            total_cleanup_bytes: clean_b,
            app_count: apps.len(),
            apps,
        }
    }

    #[test]
    fn build_baseline_dedupes_shared_residuals_and_duplicate_bundle_ids() {
        let s = "/Users/test/Library/Application Support/SharedSuite";
        let apps = vec![
            make_app(1, "Alpha", "Com.Example.Alpha", 100 * MB, &[(s, 50 * MB)]),
            make_app(
                2,
                "A2",
                "com.example.alpha",
                20 * MB,
                &[(s, 50 * MB), ("/tmp/a2", 10 * MB)],
            ),
            make_app(3, "Beta", "com.example.beta", 80 * MB, &[(s, 50 * MB)]),
            make_app(4, "NoBundle", "", 15 * MB, &[]),
        ];
        let cleanups: Vec<CleanupItem> = [30 * MB, 12 * MB]
            .into_iter()
            .enumerate()
            .map(|(i, size_bytes)| CleanupItem {
                id: i + 1,
                name: format!("C{i}"),
                path: format!("/tmp/c{i}"),
                kind: CleanupKind::Cache,
                size_bytes,
                age_label: "Today".into(),
                selected: true,
            })
            .collect();
        let vol = Some(VolumeSpace {
            total_bytes: 500 * GB,
            available_bytes: 200 * GB,
        });
        let snap = build_storage_baseline(
            &apps,
            &cleanups,
            vol,
            1_700_000_000,
            "2023-11-14 22:13".into(),
        );
        assert_eq!(snap.id, "1700000000");
        assert_eq!(snap.volume_total_bytes, 500 * GB);
        assert_eq!(snap.volume_available_bytes, 200 * GB);
        assert_eq!(snap.total_cleanup_bytes, 42 * MB);
        assert_eq!(snap.total_apps_bytes, 275 * MB);
        assert_eq!(snap.app_count, 3);
        let alpha = snap.apps.iter().find(|a| a.name == "Alpha").unwrap();
        assert_eq!(alpha.binary_bytes, 120 * MB);
        assert_eq!(alpha.data_bytes, 60 * MB);
        assert_eq!(alpha.total_bytes(), 180 * MB);
    }

    #[test]
    fn diff_snapshots_classifies_growth_shrink_added_removed_and_unchanged() {
        let base_apps = vec![
            pt("com.t.g1", "GrowSmall", 100 * MB, 50 * MB),
            pt("com.t.g2", "GrowBig", 200 * MB, 100 * MB),
            pt("com.t.sh", "Shrinker", 150 * MB, 200 * MB),
            pt("com.t.eq", "Steady", 50 * MB, 50 * MB),
            pt("com.t.rm", "RemovedApp", 90 * MB, 10 * MB),
        ];
        let cur_apps = vec![
            pt("com.t.g1", "GrowSmall", 100 * MB, 80 * MB),
            pt("com.t.g2", "GrowBig", 250 * MB, 350 * MB),
            pt("com.t.sh", "Shrinker", 150 * MB, 80 * MB),
            pt("com.t.eq", "Steady", 50 * MB, 50 * MB),
            pt("com.t.nw", "BrandNew", 300 * MB, 40 * MB),
        ];
        let base = mk_base(1000, 200 * GB, 1000 * MB, 100 * MB, base_apps);
        let cur = mk_base(4600, 198 * GB, 1350 * MB, 180 * MB, cur_apps);
        let diff = diff_storage_snapshots(&base, &cur);
        assert_eq!(diff.baseline_id, "1000");
        assert_eq!(diff.elapsed_secs, 3600);
        assert_eq!(diff.volume_available_delta_bytes, -(2 * GB as i64));
        assert_eq!(diff.apps_total_delta_bytes, 350 * MB as i64);
        assert_eq!(diff.cleanup_total_delta_bytes, 80 * MB as i64);
        let g0 = &diff.growing_apps[0];
        assert_eq!((diff.growing_apps.len(), g0.name.as_str()), (2, "GrowBig"));
        assert_eq!(g0.binary_delta_bytes, 50 * MB as i64);
        assert_eq!(g0.data_delta_bytes, 250 * MB as i64);
        assert_eq!(g0.total_delta_bytes, 300 * MB as i64);
        assert_eq!(diff.growing_apps[1].name, "GrowSmall");
        assert_eq!(diff.shrinking_apps.len(), 1);
        assert_eq!(diff.shrinking_apps[0].total_delta_bytes, -(120 * MB as i64));
        assert_eq!(diff.added_apps[0].total_bytes(), 340 * MB);
        assert_eq!(diff.removed_apps[0].total_bytes(), 100 * MB);
    }

    #[test]
    fn signed_delta_clamps_overflow_and_formats_bilingual_helpers() {
        assert_eq!(signed_delta(u64::MAX, 0), i64::MAX);
        assert_eq!(signed_delta(0, u64::MAX), i64::MIN);
        assert_eq!(format_epoch_label(1_700_000_000), "2023-11-14 22:13 UTC");
        assert_eq!(format_epoch_label(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_signed_bytes(0), "0 B");
        assert_eq!(format_signed_bytes(42 * MB as i64), "+42.0 MB");
        assert_eq!(format_signed_bytes(-(42 * MB as i64)), "-42.0 MB");
        assert_eq!(format_signed_bytes(1280 * MB as i64), "+1.25 GB");
        assert!(format_signed_bytes(i64::MIN).starts_with('-'));
        for (secs, zh, en) in [
            (30, "刚刚", "Just now"),
            (120, "2 分钟", "2m"),
            (7200, "2 小时", "2h"),
            (3 * 86_400, "3 天", "3d"),
        ] {
            assert_eq!(format_elapsed_for(secs, Locale::ZhHans), zh);
            assert_eq!(format_elapsed_for(secs, Locale::En), en);
        }
    }

    #[test]
    fn recording_preserves_an_unreadable_or_invalid_baseline_store() {
        use std::fs;
        use std::os::unix::fs::symlink;

        let dir = crate::update_verify::create_secure_temp_dir("trend-store").expect("dir");
        let path = dir.join("trend.json");
        let snap = mk_base(100, GB, MB, 0, Vec::new());
        assert!(read_baselines(&path).expect("first use").is_empty());
        fs::write(&path, "{bad json").expect("corrupt");
        for interval in [0, DEFAULT_AUTO_RECORD_INTERVAL_SECS] {
            assert!(record_baseline_at(&path, snap.clone(), interval).is_err());
            assert_eq!(fs::read(&path).expect("preserved"), b"{bad json");
        }
        assert!(record_baseline_at(&dir, snap.clone(), 0).is_err());
        let link = dir.join("link.json");
        fs::write(&path, "[]").expect("valid");
        symlink(&path, &link).expect("symlink");
        assert!(read_baselines(&link).is_err());
        assert!(record_baseline_at(&link, snap.clone(), 0).is_err());
        assert_eq!(fs::read(&path).expect("link target"), b"[]");

        fs::File::create(&path)
            .expect("create")
            .set_len(MAX_STORE_BYTES + 1)
            .expect("oversized store");
        assert!(record_baseline_at(&path, snap, 0).is_err());
        let len = fs::metadata(&path).expect("preserved").len();
        assert_eq!(len, MAX_STORE_BYTES + 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn oversized_new_baseline_cannot_replace_a_readable_store() {
        let path = temp_store_path("oversized");
        let first = mk_base(100, GB, MB, 0, Vec::new());
        save_baselines_to(&path, std::slice::from_ref(&first)).expect("save");
        let mut next = mk_base(200, GB, MB, 0, Vec::new());
        next.timestamp_label = "x".repeat(MAX_STORE_BYTES as usize);
        assert!(record_baseline_at(&path, next, 0).is_err());
        assert_eq!(read_baselines(&path).expect("original"), vec![first]);
        let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
    }

    #[test]
    fn persistence_enforces_retention_cap_throttle_and_corrupt_recovery() {
        let path = temp_store_path("persist");
        assert!(load_baselines_from(&path).is_empty());
        let mk = |epoch: u64| mk_base(epoch, 200 * GB, 100 * MB, 10 * MB, Vec::new());

        assert!(record_baseline_at(&path, mk(10_000), 3600).unwrap());
        assert!(!record_baseline_at(&path, mk(11_000), 3600).unwrap());
        assert!(record_baseline_at(&path, mk(11_000), 0).unwrap());
        // Same-second re-record deduplicates instead of creating duplicate IDs
        assert!(record_baseline_at(&path, mk(11_000), 0).unwrap());
        assert!(record_baseline_at(&path, mk(15_000), 3600).unwrap());

        let loaded = load_baselines_from(&path);
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded[0].epoch_secs, 15_000);
        assert_eq!(loaded[2].epoch_secs, 10_000);

        let many: Vec<StorageBaseline> = (1..=35).map(|i| mk(i * 1000)).collect();
        save_baselines_to(&path, &many).unwrap();
        let capped = load_baselines_from(&path);
        assert_eq!(capped.len(), MAX_STORAGE_BASELINES);
        assert_eq!(capped[0].epoch_secs, 35_000);
        assert_eq!(capped[MAX_STORAGE_BASELINES - 1].epoch_secs, 6_000);

        std::fs::write(&path, "{bad json").unwrap();
        assert!(load_baselines_from(&path).is_empty());
        // Symlink refusal check
        let dir = path.parent().unwrap();
        let real = dir.join("real.json");
        std::fs::write(&real, "[]").unwrap();
        let sym = dir.join("sym.json");
        std::os::unix::fs::symlink(&real, &sym).unwrap();
        assert!(save_baselines_to(&sym, &[]).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
