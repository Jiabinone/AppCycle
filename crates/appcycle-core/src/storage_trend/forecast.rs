//! 磁盘消耗速率、满盘时间预测与任意双基线区间对比引擎。

use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, pick_for};

use super::{StorageBaseline, StorageDiffReport, diff_storage_snapshots, format_signed_bytes};

const MIN_FORECAST_SPAN_SECS: u64 = 3600;
const SECS_PER_DAY: i128 = 86_400;
const MAX_ETA_DAYS: u32 = 9999;
const CRITICAL_ETA_DAYS: u32 = 14;
const WARNING_ETA_DAYS: u32 = 45;
const TOP_GROWING_LIMIT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageBurnSeverity {
    Healthy,
    Warning,
    Critical,
    InsufficientData,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppGrowthVelocity {
    pub bundle_id: String,
    pub name: String,
    pub total_delta_bytes: i64,
    pub daily_delta_bytes: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageForecastReport {
    pub sample_count: usize,
    pub span_secs: u64,
    pub daily_free_delta_bytes: i64,
    pub current_available_bytes: u64,
    pub estimated_days_to_full: Option<u32>,
    pub severity: StorageBurnSeverity,
    pub top_growing_apps: Vec<AppGrowthVelocity>,
}

impl StorageForecastReport {
    pub fn has_rate(&self) -> bool {
        self.sample_count >= 2 && self.span_secs >= MIN_FORECAST_SPAN_SECS
    }

    pub fn is_full(&self) -> bool {
        self.current_available_bytes == 0 && self.estimated_days_to_full == Some(0)
    }
}

fn daily_rate_bytes(delta: i128, span_secs: u64) -> i64 {
    if span_secs == 0 {
        return 0;
    }
    let scaled = delta.saturating_mul(SECS_PER_DAY) / i128::from(span_secs);
    scaled.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

fn compute_eta_and_severity(
    daily_free_delta_bytes: i64,
    current_available_bytes: u64,
) -> (Option<u32>, StorageBurnSeverity) {
    if current_available_bytes == 0 {
        return (Some(0), StorageBurnSeverity::Critical);
    }
    if daily_free_delta_bytes < 0 {
        let burn_per_day = u128::from(daily_free_delta_bytes.unsigned_abs());
        let days = (u128::from(current_available_bytes) / burn_per_day)
            .min(u128::from(MAX_ETA_DAYS)) as u32;
        let severity = if days <= CRITICAL_ETA_DAYS {
            StorageBurnSeverity::Critical
        } else if days <= WARNING_ETA_DAYS {
            StorageBurnSeverity::Warning
        } else {
            StorageBurnSeverity::Healthy
        };
        (Some(days), severity)
    } else {
        (None, StorageBurnSeverity::Healthy)
    }
}

/// 基于历史基线序列计算日均磁盘消耗速率、预计写满天数及日均膨胀最快的 Top 3 应用。
pub fn compute_storage_forecast(
    baselines: &[StorageBaseline],
    current_available_bytes: Option<u64>,
) -> StorageForecastReport {
    // 采集失败以总容量 0 落盘。保留原始时间线，只在预测时排除这些样本。
    let mut ordered: Vec<_> = baselines
        .iter()
        .filter(|b| b.volume_total_bytes > 0)
        .collect();
    ordered.sort_by(|a, b| {
        a.epoch_secs
            .cmp(&b.epoch_secs)
            .then_with(|| a.id.cmp(&b.id))
    });

    let available =
        current_available_bytes.or_else(|| ordered.last().map(|b| b.volume_available_bytes));
    let mut report = StorageForecastReport {
        sample_count: ordered.len(),
        span_secs: 0,
        daily_free_delta_bytes: 0,
        current_available_bytes: available.unwrap_or(0),
        estimated_days_to_full: None,
        severity: StorageBurnSeverity::InsufficientData,
        top_growing_apps: Vec::new(),
    };
    // 即使没有足够样本估算趋势，明确的零余量也需要立即告警。
    if available == Some(0) {
        report.estimated_days_to_full = Some(0);
        report.severity = StorageBurnSeverity::Critical;
    }
    let (Some(&oldest), Some(&newest)) = (ordered.first(), ordered.last()) else {
        return report;
    };
    let span_secs = newest.epoch_secs.saturating_sub(oldest.epoch_secs);
    report.span_secs = span_secs;
    if !report.has_rate() {
        return report;
    }

    let free_delta =
        i128::from(newest.volume_available_bytes) - i128::from(oldest.volume_available_bytes);
    report.daily_free_delta_bytes = daily_rate_bytes(free_delta, span_secs);
    (report.estimated_days_to_full, report.severity) = compute_eta_and_severity(
        report.daily_free_delta_bytes,
        report.current_available_bytes,
    );

    let diff = diff_storage_snapshots(oldest, newest);
    let mut top_growing_apps: Vec<AppGrowthVelocity> = diff
        .growing_apps
        .into_iter()
        .filter(|d| d.total_delta_bytes > 0)
        .map(|d| AppGrowthVelocity {
            bundle_id: d.bundle_id,
            name: d.name,
            total_delta_bytes: d.total_delta_bytes,
            daily_delta_bytes: daily_rate_bytes(i128::from(d.total_delta_bytes), span_secs),
        })
        .collect();
    top_growing_apps.sort_by(|a, b| {
        b.daily_delta_bytes
            .cmp(&a.daily_delta_bytes)
            .then_with(|| b.total_delta_bytes.cmp(&a.total_delta_bytes))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.bundle_id.cmp(&b.bundle_id))
    });
    top_growing_apps.truncate(TOP_GROWING_LIMIT);

    report.top_growing_apps = top_growing_apps;
    report
}

/// 对比任意两条不同历史基线；自动按 `epoch_secs` 规范化为 `(older, newer)` 正向时间轴。
pub fn diff_between_baselines(
    a: &StorageBaseline,
    b: &StorageBaseline,
) -> Option<StorageDiffReport> {
    if a.id == b.id {
        return None;
    }
    let (older, newer) = if (a.epoch_secs, a.id.as_str()) <= (b.epoch_secs, b.id.as_str()) {
        (a, b)
    } else {
        (b, a)
    };
    Some(diff_storage_snapshots(older, newer))
}

/// 格式化日均空间变化率（如 `-1.25 GB/天` / `+420.0 MB/day`）。
pub fn format_burn_rate_for(daily_free_delta_bytes: i64, loc: Locale) -> String {
    format!(
        "{}{}",
        format_signed_bytes(daily_free_delta_bytes),
        pick_for(loc, "/天", "/day")
    )
}

/// 格式化满盘 ETA 语义摘要。
pub fn format_eta_for(days: Option<u32>, severity: StorageBurnSeverity, loc: Locale) -> String {
    if severity == StorageBurnSeverity::InsufficientData {
        return pick_for(loc, "样本不足", "Insufficient data").to_string();
    }
    match days {
        None => pick_for(loc, "空间净释放 / 稳定", "Net freeing / Stable").to_string(),
        Some(0) => pick_for(loc, "不足 1 天写满", "< 1 day to full").to_string(),
        Some(d) if d >= MAX_ETA_DAYS => {
            pick_for(loc, "预计 >9999 天写满", ">9999 days to full").to_string()
        }
        Some(1) => match loc {
            Locale::ZhHans => "预计约 1 天写满".to_string(),
            Locale::En => "Est. 1 day to full".to_string(),
        },
        Some(d) => match loc {
            Locale::ZhHans => format!("预计约 {d} 天写满"),
            Locale::En => format!("Est. {d} days to full"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage_trend::AppStoragePoint;

    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;
    const DAY: u64 = 86_400;

    fn pt(bid: &str, name: &str, total_bytes: u64) -> AppStoragePoint {
        AppStoragePoint {
            bundle_id: bid.into(),
            name: name.into(),
            binary_bytes: total_bytes / 2,
            data_bytes: total_bytes - total_bytes / 2,
        }
    }

    fn mk_base(epoch: u64, avail: u64, apps: Vec<AppStoragePoint>) -> StorageBaseline {
        let total_apps_bytes = apps
            .iter()
            .fold(0u64, |acc, a| acc.saturating_add(a.total_bytes()));
        StorageBaseline {
            id: epoch.to_string(),
            epoch_secs: epoch,
            timestamp_label: format!("t-{epoch}"),
            volume_total_bytes: 500 * GB,
            volume_available_bytes: avail,
            total_apps_bytes,
            total_cleanup_bytes: 0,
            app_count: apps.len(),
            apps,
        }
    }

    #[test]
    fn forecast_returns_insufficient_data_for_empty_single_or_short_span() {
        let empty = compute_storage_forecast(&[], None);
        assert_eq!(empty.severity, StorageBurnSeverity::InsufficientData);
        assert_eq!(empty.sample_count, 0);
        assert_eq!(empty.span_secs, 0);
        assert_eq!(empty.estimated_days_to_full, None);
        assert!(empty.top_growing_apps.is_empty());

        let one = mk_base(10_000, 120 * GB, vec![pt("com.a", "Alpha", 100 * MB)]);
        let single = compute_storage_forecast(std::slice::from_ref(&one), Some(110 * GB));
        assert_eq!(single.severity, StorageBurnSeverity::InsufficientData);
        assert_eq!(single.sample_count, 1);
        assert_eq!(single.current_available_bytes, 110 * GB);

        let near = mk_base(
            10_000 + 3599,
            118 * GB,
            vec![pt("com.a", "Alpha", 200 * MB)],
        );
        let short = compute_storage_forecast(&[one, near], None);
        assert_eq!(short.severity, StorageBurnSeverity::InsufficientData);
        assert_eq!(short.sample_count, 2);
        assert_eq!(short.span_secs, 3599);
        assert!(short.top_growing_apps.is_empty());
    }

    #[test]
    fn forecast_computes_burn_rate_eta_and_severity_thresholds() {
        // 2 天内可用空间从 200 GB 降至 198 GB => -1 GB/天
        let b1 = mk_base(100_000, 200 * GB, vec![]);
        let b2 = mk_base(100_000 + 2 * DAY, 198 * GB, vec![]);
        // 故意逆序传入，验证内部按时间正序计算
        let list = [b2, b1];

        let crit = compute_storage_forecast(&list, Some(14 * GB));
        assert_eq!(crit.sample_count, 2);
        assert_eq!(crit.span_secs, 2 * DAY);
        assert_eq!(crit.daily_free_delta_bytes, -(GB as i64));
        assert_eq!(crit.estimated_days_to_full, Some(14));
        assert_eq!(crit.severity, StorageBurnSeverity::Critical);

        let warn_low = compute_storage_forecast(&list, Some(15 * GB));
        assert_eq!(warn_low.estimated_days_to_full, Some(15));
        assert_eq!(warn_low.severity, StorageBurnSeverity::Warning);

        let warn_high = compute_storage_forecast(&list, Some(45 * GB));
        assert_eq!(warn_high.estimated_days_to_full, Some(45));
        assert_eq!(warn_high.severity, StorageBurnSeverity::Warning);

        let healthy = compute_storage_forecast(&list, Some(46 * GB));
        assert_eq!(healthy.estimated_days_to_full, Some(46));
        assert_eq!(healthy.severity, StorageBurnSeverity::Healthy);

        // 未传入实时可用空间时，回退最新基线的 volume_available_bytes (198 GB)
        let fallback = compute_storage_forecast(&list, None);
        assert_eq!(fallback.current_available_bytes, 198 * GB);
        assert_eq!(fallback.estimated_days_to_full, Some(198));
        assert_eq!(fallback.severity, StorageBurnSeverity::Healthy);

        // 不足一天仍有空间，与已经耗尽都可能得到整天数 0。
        let almost = compute_storage_forecast(&list, Some(1));
        assert_eq!(almost.estimated_days_to_full, Some(0));
        assert_eq!(almost.severity, StorageBurnSeverity::Critical);
        assert!(!almost.is_full());
        let zero_avail = compute_storage_forecast(&list, Some(0));
        assert_eq!(zero_avail.estimated_days_to_full, Some(0));
        assert_eq!(zero_avail.severity, StorageBurnSeverity::Critical);
        assert!(zero_avail.is_full());
    }

    #[test]
    fn missing_volume_samples_never_supply_the_rate_or_available_bytes() {
        let missing = |epoch| StorageBaseline {
            volume_total_bytes: 0,
            ..mk_base(epoch, 0, vec![pt("org.test", "Test", 90 * GB)])
        };
        let no_volume = compute_storage_forecast(&[missing(0), missing(DAY)], None);
        assert_eq!(no_volume.severity, StorageBurnSeverity::InsufficientData);
        assert!(!no_volume.is_full() && !no_volume.has_rate());
        assert_eq!(no_volume.sample_count, 0);
        let from = mk_base(DAY, 100 * GB, vec![pt("org.test", "Test", GB)]);
        let to = mk_base(3 * DAY, 96 * GB, vec![pt("org.test", "Test", 3 * GB)]);
        let single = compute_storage_forecast(&[missing(0), from.clone()], None);
        assert_eq!(single.sample_count, 1);
        assert!(!single.has_rate());
        assert_eq!(single.current_available_bytes, 100 * GB);
        let samples = [missing(4 * DAY), to, missing(2 * DAY), from, missing(0)];
        let report = compute_storage_forecast(&samples, None);
        assert!(report.has_rate());
        assert_eq!(report.sample_count, 2);
        assert_eq!(report.span_secs, 2 * DAY);
        assert_eq!(report.daily_free_delta_bytes, -(2 * GB as i64));
        assert_eq!(report.current_available_bytes, 96 * GB);
        assert_eq!(report.estimated_days_to_full, Some(48));
        assert_eq!(report.top_growing_apps[0].daily_delta_bytes, GB as i64);
    }

    #[test]
    fn known_full_volume_takes_priority_over_a_missing_or_flat_rate() {
        let live = compute_storage_forecast(&[], Some(0));
        assert!(!live.has_rate() && live.is_full());
        assert_eq!(live.severity, StorageBurnSeverity::Critical);
        let full = [mk_base(1, 0, vec![]), mk_base(DAY + 1, 0, vec![])];
        let single = compute_storage_forecast(&full[..1], None);
        assert!(single.is_full() && !single.has_rate());
        let flat = compute_storage_forecast(&full, None);
        assert!(flat.is_full() && flat.has_rate());
        assert_eq!(flat.estimated_days_to_full, Some(0));
        let freed = compute_storage_forecast(&full, Some(GB));
        assert!(!freed.is_full());
        assert_eq!(freed.severity, StorageBurnSeverity::Healthy);
    }

    #[test]
    fn forecast_caps_eta_at_9999_and_handles_net_freeing_or_flat() {
        // 1 天仅消耗 1 MB，但可用空间有 500 GB => > 9999 天，应封顶 9999
        let tiny_burn = [
            mk_base(10_000, 200 * GB, vec![]),
            mk_base(10_000 + DAY, 200 * GB - MB, vec![]),
        ];
        let capped = compute_storage_forecast(&tiny_burn, Some(500 * GB));
        assert_eq!(capped.estimated_days_to_full, Some(9999));
        assert_eq!(capped.severity, StorageBurnSeverity::Healthy);

        // 净释放
        let freeing = [
            mk_base(10_000, 100 * GB, vec![]),
            mk_base(10_000 + DAY, 105 * GB, vec![]),
        ];
        let rep_free = compute_storage_forecast(&freeing, Some(105 * GB));
        assert_eq!(rep_free.daily_free_delta_bytes, 5 * GB as i64);
        assert_eq!(rep_free.estimated_days_to_full, None);
        assert_eq!(rep_free.severity, StorageBurnSeverity::Healthy);

        // 持平
        let flat = [
            mk_base(10_000, 100 * GB, vec![]),
            mk_base(10_000 + DAY, 100 * GB, vec![]),
        ];
        let rep_flat = compute_storage_forecast(&flat, Some(100 * GB));
        assert_eq!(rep_flat.daily_free_delta_bytes, 0);
        assert_eq!(rep_flat.estimated_days_to_full, None);
        assert_eq!(rep_flat.severity, StorageBurnSeverity::Healthy);
    }

    #[test]
    fn forecast_top_growing_apps_ranks_top_three_positive_deltas() {
        let b1 = mk_base(
            10_000,
            200 * GB,
            vec![
                pt("com.g1", "GrowOne", 100 * MB),
                pt("com.g2", "GrowTwo", 100 * MB),
                pt("com.g3", "GrowThree", 100 * MB),
                pt("com.g4", "GrowFour", 100 * MB),
                pt("com.sh", "Shrinker", 500 * MB),
                pt("com.eq", "Steady", 200 * MB),
            ],
        );
        let b2 = mk_base(
            10_000 + 2 * DAY,
            190 * GB,
            vec![
                pt("com.g1", "GrowOne", 900 * MB),    // +800 MB => +400 MB/day
                pt("com.g2", "GrowTwo", 4100 * MB),   // +4000 MB => +2000 MB/day
                pt("com.g3", "GrowThree", 2100 * MB), // +2000 MB => +1000 MB/day
                pt("com.g4", "GrowFour", 300 * MB),   // +200 MB => +100 MB/day
                pt("com.sh", "Shrinker", 100 * MB),   // -400 MB
                pt("com.eq", "Steady", 200 * MB),     // 0
                pt("com.nw", "BrandNew", 5000 * MB),  // 新增应用不计入增长基线对比
            ],
        );
        let rep = compute_storage_forecast(&[b1, b2], None);
        assert_eq!(rep.top_growing_apps.len(), 3);
        assert_eq!(rep.top_growing_apps[0].name, "GrowTwo");
        assert_eq!(rep.top_growing_apps[0].daily_delta_bytes, 2000 * MB as i64);
        assert_eq!(rep.top_growing_apps[1].name, "GrowThree");
        assert_eq!(rep.top_growing_apps[1].daily_delta_bytes, 1000 * MB as i64);
        assert_eq!(rep.top_growing_apps[2].name, "GrowOne");
        assert_eq!(rep.top_growing_apps[2].daily_delta_bytes, 400 * MB as i64);
    }

    #[test]
    fn forecast_large_u64_values_never_overflow() {
        let b1 = mk_base(10_000, u64::MAX, vec![]);
        let b2 = mk_base(10_000 + 3600, 0, vec![]);
        let rep = compute_storage_forecast(&[b1, b2], Some(u64::MAX));
        assert_eq!(rep.daily_free_delta_bytes, i64::MIN);
        assert_eq!(rep.severity, StorageBurnSeverity::Critical);
    }

    #[test]
    fn diff_between_baselines_handles_same_id_and_normalizes_direction() {
        let older = mk_base(10_000, 200 * GB, vec![pt("com.a", "Alpha", 100 * MB)]);
        let newer = mk_base(
            10_000 + DAY,
            195 * GB,
            vec![pt("com.a", "Alpha", 350 * MB), pt("com.b", "Beta", 50 * MB)],
        );

        assert!(diff_between_baselines(&older, &older).is_none());

        let fwd = diff_between_baselines(&older, &newer).unwrap();
        let rev = diff_between_baselines(&newer, &older).unwrap();
        assert_eq!(fwd, rev);
        assert_eq!(rev.baseline_id, older.id);
        assert_eq!(rev.baseline_label, older.timestamp_label);
        assert_eq!(rev.current_label, newer.timestamp_label);
        assert_eq!(rev.elapsed_secs, DAY);
        assert_eq!(rev.volume_available_delta_bytes, -(5 * GB as i64));
        assert_eq!(rev.growing_apps.len(), 1);
        assert_eq!(rev.growing_apps[0].total_delta_bytes, 250 * MB as i64);
        assert_eq!(rev.added_apps.len(), 1);
        assert_eq!(rev.added_apps[0].name, "Beta");
    }

    #[test]
    fn bilingual_formatters_render_expected_units_and_eta() {
        assert_eq!(
            format_burn_rate_for(-((1280 * MB) as i64), Locale::ZhHans),
            "-1.25 GB/天"
        );
        assert_eq!(
            format_burn_rate_for((420 * MB) as i64, Locale::En),
            "+420.0 MB/day"
        );
        assert_eq!(
            format_eta_for(None, StorageBurnSeverity::InsufficientData, Locale::ZhHans),
            "样本不足"
        );
        assert_eq!(
            format_eta_for(None, StorageBurnSeverity::Healthy, Locale::En),
            "Net freeing / Stable"
        );
        assert_eq!(
            format_eta_for(Some(0), StorageBurnSeverity::Critical, Locale::ZhHans),
            "不足 1 天写满"
        );
        assert_eq!(
            format_eta_for(Some(1), StorageBurnSeverity::Critical, Locale::En),
            "Est. 1 day to full"
        );
        assert_eq!(
            format_eta_for(Some(12), StorageBurnSeverity::Critical, Locale::ZhHans),
            "预计约 12 天写满"
        );
        assert_eq!(
            format_eta_for(Some(9999), StorageBurnSeverity::Healthy, Locale::En),
            ">9999 days to full"
        );
    }
}
