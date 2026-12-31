//! 运行监控环形采样历史缓冲与趋势统计引擎（统一内存、Swap、总 CPU% 峰值与趋势判定）。

use std::collections::VecDeque;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::doctor::memory_pressure_label_for;
use crate::format_size;
use crate::i18n::{Locale, pick_for};
use crate::proc_ffi::{MemoryPressure, SystemMemorySnapshot};
use crate::runtime::RuntimeSnapshot;

/// 环形历史采样缓冲上限（2.5 秒采样间隔下覆盖约 90 秒实时趋势）。
pub const MAX_POINTS: usize = 36;

/// 趋势死区阈值常量。
pub const MEM_RATIO_TREND_DEADZONE: f32 = 0.02;
pub const CPU_PCT_TREND_DEADZONE: f32 = 5.0;
pub const SWAP_BYTES_TREND_DEADZONE: f64 = 64.0 * 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TelemetryPoint {
    pub epoch_secs: u64,
    pub mem_used_ratio: f32,
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub total_cpu_pct: f32,
    pub pressure: MemoryPressure,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrendDirection {
    Rising,
    #[default]
    Steady,
    Falling,
}

impl TrendDirection {
    pub fn arrow(self) -> &'static str {
        match self {
            Self::Rising => "↑",
            Self::Steady => "→",
            Self::Falling => "↓",
        }
    }

    pub fn label(self, loc: Locale) -> &'static str {
        match self {
            Self::Rising => pick_for(loc, "上升", "Rising"),
            Self::Steady => pick_for(loc, "平稳", "Steady"),
            Self::Falling => pick_for(loc, "回落", "Falling"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TelemetrySummary {
    pub sample_count: usize,
    pub span_secs: u64,
    pub mem_current_ratio: f32,
    pub mem_peak_ratio: f32,
    pub mem_trend: TrendDirection,
    pub swap_current_bytes: u64,
    pub swap_peak_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_trend: TrendDirection,
    pub cpu_current_pct: f32,
    pub cpu_peak_pct: f32,
    pub cpu_avg_pct: f32,
    pub cpu_trend: TrendDirection,
    pub warning_or_critical_count: usize,
    pub had_pressure_alert: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TelemetryHistory {
    points: VecDeque<TelemetryPoint>,
}

fn sanitize_ratio(raw: f64) -> f32 {
    if !raw.is_finite() {
        return 0.0;
    }
    raw.clamp(0.0, 1.0) as f32
}

fn sanitize_non_negative_f32(raw: f64) -> f32 {
    if !raw.is_finite() || raw <= 0.0 {
        return 0.0;
    }
    raw.min(f32::MAX as f64) as f32
}

fn compute_mem_ratio(mem: &SystemMemorySnapshot) -> f32 {
    if mem.total_bytes == 0 {
        return 0.0;
    }
    sanitize_ratio(mem.used_bytes as f64 / mem.total_bytes as f64)
}

fn compute_trend<F>(points: &VecDeque<TelemetryPoint>, deadzone: f64, extract: F) -> TrendDirection
where
    F: Fn(&TelemetryPoint) -> f64,
{
    let len = points.len();
    if len < 2 {
        return TrendDirection::Steady;
    }
    let window = (len / 2).clamp(1, 6);
    let front_start = len.saturating_sub(window * 2);
    let mid = len.saturating_sub(window);

    let front_avg = points
        .iter()
        .skip(front_start)
        .take(window)
        .map(&extract)
        .filter(|v| v.is_finite())
        .sum::<f64>()
        / window as f64;
    let back_avg = points
        .iter()
        .skip(mid)
        .take(window)
        .map(&extract)
        .filter(|v| v.is_finite())
        .sum::<f64>()
        / window as f64;

    let diff = back_avg - front_avg;
    if !diff.is_finite() {
        return TrendDirection::Steady;
    }
    if diff > deadzone {
        TrendDirection::Rising
    } else if diff < -deadzone {
        TrendDirection::Falling
    } else {
        TrendDirection::Steady
    }
}

fn format_span(secs: u64, loc: Locale) -> String {
    if secs < 60 {
        return match loc {
            Locale::ZhHans => format!("{secs} 秒"),
            Locale::En => format!("{secs}s"),
        };
    }
    let mins = secs / 60;
    let rem = secs % 60;
    match loc {
        Locale::ZhHans => {
            if rem == 0 {
                format!("{mins} 分钟")
            } else {
                format!("{mins} 分 {rem} 秒")
            }
        }
        Locale::En => {
            if rem == 0 {
                format!("{mins}m")
            } else {
                format!("{mins}m {rem}s")
            }
        }
    }
}

impl TelemetryHistory {
    pub fn new() -> Self {
        Self {
            points: VecDeque::with_capacity(MAX_POINTS),
        }
    }

    pub fn points(&self) -> &VecDeque<TelemetryPoint> {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    fn push_point(&mut self, point: TelemetryPoint) {
        if self.points.len() >= MAX_POINTS {
            let overflow = self.points.len() + 1 - MAX_POINTS;
            for _ in 0..overflow {
                self.points.pop_front();
            }
        }
        self.points.push_back(point);
    }

    pub fn push_snapshot(&mut self, snap: &RuntimeSnapshot, epoch_secs: u64) {
        if snap.memory.total_bytes == 0 {
            return;
        }
        let cpu_sum: f64 = snap
            .families
            .iter()
            .map(|f| f.total_cpu_pct as f64)
            .filter(|v| v.is_finite() && *v > 0.0)
            .sum();
        let mem = snap.memory;
        self.push_point(TelemetryPoint {
            epoch_secs,
            mem_used_ratio: compute_mem_ratio(&mem),
            mem_used_bytes: mem.used_bytes,
            mem_total_bytes: mem.total_bytes,
            swap_used_bytes: mem.swap_used_bytes,
            swap_total_bytes: mem.swap_total_bytes,
            total_cpu_pct: sanitize_non_negative_f32(cpu_sum),
            pressure: mem.pressure,
        });
    }

    pub fn push_memory_only(&mut self, mem: SystemMemorySnapshot, epoch_secs: u64) {
        if mem.total_bytes == 0 {
            return;
        }
        let carried_cpu = self
            .points
            .back()
            .map(|p| sanitize_non_negative_f32(p.total_cpu_pct as f64))
            .unwrap_or(0.0);
        self.push_point(TelemetryPoint {
            epoch_secs,
            mem_used_ratio: compute_mem_ratio(&mem),
            mem_used_bytes: mem.used_bytes,
            mem_total_bytes: mem.total_bytes,
            swap_used_bytes: mem.swap_used_bytes,
            swap_total_bytes: mem.swap_total_bytes,
            total_cpu_pct: carried_cpu,
            pressure: mem.pressure,
        });
    }

    pub fn summary(&self) -> TelemetrySummary {
        let Some(first) = self.points.front() else {
            return TelemetrySummary::default();
        };
        let Some(last) = self.points.back() else {
            return TelemetrySummary::default();
        };

        let mut mem_peak = 0.0f32;
        let mut swap_peak = 0u64;
        let mut cpu_peak = 0.0f32;
        let mut cpu_sum = 0.0f64;
        let mut alert_count = 0usize;

        for pt in &self.points {
            mem_peak = mem_peak.max(pt.mem_used_ratio);
            swap_peak = swap_peak.max(pt.swap_used_bytes);
            cpu_peak = cpu_peak.max(pt.total_cpu_pct);
            if pt.total_cpu_pct.is_finite() && pt.total_cpu_pct > 0.0 {
                cpu_sum += pt.total_cpu_pct as f64;
            }
            if matches!(
                pt.pressure,
                MemoryPressure::Warning | MemoryPressure::Critical
            ) {
                alert_count += 1;
            }
        }

        let count = self.points.len();
        let cpu_avg = sanitize_non_negative_f32(cpu_sum / count as f64);

        TelemetrySummary {
            sample_count: count,
            span_secs: last.epoch_secs.saturating_sub(first.epoch_secs),
            mem_current_ratio: last.mem_used_ratio,
            mem_peak_ratio: mem_peak,
            mem_trend: compute_trend(&self.points, MEM_RATIO_TREND_DEADZONE as f64, |p| {
                p.mem_used_ratio as f64
            }),
            swap_current_bytes: last.swap_used_bytes,
            swap_peak_bytes: swap_peak,
            swap_total_bytes: last.swap_total_bytes,
            swap_trend: compute_trend(&self.points, SWAP_BYTES_TREND_DEADZONE, |p| {
                p.swap_used_bytes as f64
            }),
            cpu_current_pct: last.total_cpu_pct,
            cpu_peak_pct: cpu_peak,
            cpu_avg_pct: cpu_avg,
            cpu_trend: compute_trend(&self.points, CPU_PCT_TREND_DEADZONE as f64, |p| {
                p.total_cpu_pct as f64
            }),
            warning_or_critical_count: alert_count,
            had_pressure_alert: alert_count > 0,
        }
    }

    pub fn format_telemetry_markdown(&self, loc: Locale) -> String {
        let mut out = String::with_capacity(512);
        let _ = writeln!(
            out,
            "{}\n",
            pick_for(
                loc,
                "# AppCycle 运行监控趋势摘要",
                "# AppCycle Runtime Telemetry Trend",
            )
        );

        let Some(last) = self.points.back() else {
            let _ = writeln!(
                out,
                "{}",
                pick_for(
                    loc,
                    "- 暂无有效采样数据（样本数: 0）。",
                    "- No telemetry samples recorded yet (samples: 0).",
                )
            );
            return out;
        };

        let sum = self.summary();
        let span_str = format_span(sum.span_secs, loc);
        let pressure_str = memory_pressure_label_for(last.pressure, loc);

        let _ = writeln!(
            out,
            "- {}: {} · {}: {}",
            pick_for(loc, "采样窗口", "Sampling Window"),
            match loc {
                Locale::ZhHans => format!("{} 个样本", sum.sample_count),
                Locale::En => format!(
                    "{} {}",
                    sum.sample_count,
                    if sum.sample_count == 1 {
                        "sample"
                    } else {
                        "samples"
                    }
                ),
            },
            pick_for(loc, "时间跨度", "Span"),
            span_str,
        );
        let _ = writeln!(
            out,
            "- {}: {:.1}% ({} / {}) · {}: {:.1}% · {}: {} {} · {}: {} ({})",
            pick_for(loc, "统一内存", "Unified Memory"),
            sum.mem_current_ratio * 100.0,
            format_size(last.mem_used_bytes),
            format_size(last.mem_total_bytes),
            pick_for(loc, "峰值", "Peak"),
            sum.mem_peak_ratio * 100.0,
            pick_for(loc, "趋势", "Trend"),
            sum.mem_trend.arrow(),
            sum.mem_trend.label(loc),
            pick_for(loc, "压力", "Pressure"),
            pressure_str,
            match loc {
                Locale::ZhHans => format!("告警 {} 次", sum.warning_or_critical_count),
                Locale::En => format!("{} alerts", sum.warning_or_critical_count),
            },
        );
        let _ = writeln!(
            out,
            "- Swap: {} / {} · {}: {} · {}: {} {}",
            format_size(sum.swap_current_bytes),
            format_size(sum.swap_total_bytes),
            pick_for(loc, "峰值", "Peak"),
            format_size(sum.swap_peak_bytes),
            pick_for(loc, "趋势", "Trend"),
            sum.swap_trend.arrow(),
            sum.swap_trend.label(loc),
        );
        let _ = writeln!(
            out,
            "- CPU: {:.1}% · {}: {:.1}% · {}: {:.1}% · {}: {} {}",
            sum.cpu_current_pct,
            pick_for(loc, "均值", "Avg"),
            sum.cpu_avg_pct,
            pick_for(loc, "峰值", "Peak"),
            sum.cpu_peak_pct,
            pick_for(loc, "趋势", "Trend"),
            sum.cpu_trend.arrow(),
            sum.cpu_trend.label(loc),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::AppFamilyUsage;

    fn make_mem(
        used_gib: u64,
        total_gib: u64,
        swap_used_mib: u64,
        swap_total_mib: u64,
        pressure: MemoryPressure,
    ) -> SystemMemorySnapshot {
        let gib = 1024 * 1024 * 1024;
        let mib = 1024 * 1024;
        SystemMemorySnapshot {
            pressure,
            total_bytes: total_gib * gib,
            used_bytes: used_gib * gib,
            app_bytes: used_gib * gib / 2,
            wired_bytes: used_gib * gib / 4,
            compressed_bytes: used_gib * gib / 4,
            cached_files_bytes: gib,
            swap_used_bytes: swap_used_mib * mib,
            swap_total_bytes: swap_total_mib * mib,
        }
    }

    fn make_family(key: &str, cpu_pct: f32) -> AppFamilyUsage {
        AppFamilyUsage {
            family_key: key.to_string(),
            display_name: key.to_string(),
            app_id: None,
            bundle_id: None,
            app_path: None,
            icon_png_path: None,
            icon_text: "A".to_string(),
            icon_color: 0,
            lead_pid: 100,
            total_footprint_bytes: 100 * 1024 * 1024,
            total_cpu_pct: cpu_pct,
            process_count: 1,
            frozen_count: 0,
            has_rosetta: false,
            is_protected: false,
            is_user_owned: true,
            members: Vec::new(),
        }
    }

    fn make_snap(mem: SystemMemorySnapshot, cpus: &[f32]) -> RuntimeSnapshot {
        RuntimeSnapshot {
            memory: mem,
            families: cpus
                .iter()
                .enumerate()
                .map(|(i, &c)| make_family(&format!("fam-{i}"), c))
                .collect(),
            orphans: Vec::new(),
            ports: Vec::new(),
            total_processes: cpus.len(),
            frozen_family_count: 0,
        }
    }

    #[test]
    fn ignores_zero_total_memory_snapshot_and_evicts_fifo_over_36() {
        let mut hist = TelemetryHistory::new();
        let invalid = make_snap(make_mem(0, 0, 0, 0, MemoryPressure::Normal), &[12.0]);
        hist.push_snapshot(&invalid, 1000);
        assert!(hist.is_empty());

        for i in 0..40u64 {
            let mem = SystemMemorySnapshot {
                pressure: MemoryPressure::Normal,
                total_bytes: 16_000,
                used_bytes: 8_000 + i * 100,
                swap_used_bytes: i * 10,
                swap_total_bytes: 2048,
                ..Default::default()
            };
            let snap = make_snap(mem, &[i as f32, 5.0]);
            hist.push_snapshot(&snap, 1000 + i * 3);
        }

        assert_eq!(hist.len(), MAX_POINTS);
        assert_eq!(
            hist.points().front().map(|p| p.epoch_secs),
            Some(1000 + 4 * 3)
        );
        assert_eq!(
            hist.points().back().map(|p| p.epoch_secs),
            Some(1000 + 39 * 3)
        );
        assert!((hist.points().back().map(|p| p.total_cpu_pct).unwrap_or(0.0) - 44.0).abs() < 0.01);
    }

    #[test]
    fn clamps_nan_inf_and_negative_values_safely() {
        let mut hist = TelemetryHistory::new();
        let mut mem = make_mem(20, 16, 0, 0, MemoryPressure::Critical);
        mem.used_bytes = 24 * 1024 * 1024 * 1024;
        let snap = make_snap(mem, &[f32::NAN, -15.0, f32::INFINITY, 27.5]);
        hist.push_snapshot(&snap, 500);

        assert_eq!(hist.len(), 1);
        let pt = hist.points().front().copied().expect("one point");
        assert_eq!(pt.mem_used_ratio, 1.0);
        assert!((pt.total_cpu_pct - 27.5).abs() < 0.01);
        assert_eq!(pt.pressure, MemoryPressure::Critical);
    }

    #[test]
    fn push_memory_only_carries_previous_cpu_and_skips_invalid() {
        let mut hist = TelemetryHistory::new();
        hist.push_memory_only(make_mem(0, 0, 0, 0, MemoryPressure::Normal), 10);
        assert!(hist.is_empty());

        hist.push_memory_only(make_mem(8, 16, 0, 1024, MemoryPressure::Normal), 100);
        assert_eq!(hist.len(), 1);
        assert_eq!(hist.points().back().map(|p| p.total_cpu_pct), Some(0.0));

        let snap = make_snap(make_mem(9, 16, 0, 1024, MemoryPressure::Normal), &[32.5]);
        hist.push_snapshot(&snap, 103);
        hist.push_memory_only(make_mem(10, 16, 128, 1024, MemoryPressure::Warning), 148);
        assert_eq!(hist.len(), 3);
        assert!((hist.points().back().map(|p| p.total_cpu_pct).unwrap_or(0.0) - 32.5).abs() < 0.01);
    }

    #[test]
    fn detects_rising_steady_and_falling_trends_and_pressure_alerts() {
        let mut rising = TelemetryHistory::new();
        for i in 0..6u64 {
            let mem = SystemMemorySnapshot {
                pressure: if i >= 4 {
                    MemoryPressure::Warning
                } else {
                    MemoryPressure::Normal
                },
                total_bytes: 1000,
                used_bytes: 400 + i * 80,
                swap_used_bytes: i * 50 * 1024 * 1024,
                swap_total_bytes: 2 * 1024 * 1024 * 1024,
                ..Default::default()
            };
            rising.push_snapshot(&make_snap(mem, &[10.0 + i as f32 * 8.0]), 100 + i * 3);
        }
        let sum = rising.summary();
        assert_eq!(sum.sample_count, 6);
        assert_eq!(sum.span_secs, 15);
        assert_eq!(sum.mem_trend, TrendDirection::Rising);
        assert_eq!(sum.swap_trend, TrendDirection::Rising);
        assert_eq!(sum.cpu_trend, TrendDirection::Rising);
        assert!(sum.had_pressure_alert);
        assert_eq!(sum.warning_or_critical_count, 2);
        assert!((sum.mem_peak_ratio - 0.8).abs() < 0.001);
        assert!((sum.cpu_peak_pct - 50.0).abs() < 0.01);
        assert!((sum.cpu_avg_pct - 30.0).abs() < 0.01);

        let mut steady = TelemetryHistory::new();
        for i in 0..6u64 {
            let mem = SystemMemorySnapshot {
                pressure: MemoryPressure::Normal,
                total_bytes: 1000,
                used_bytes: 500 + (i % 2) * 5,
                swap_used_bytes: 100 * 1024 * 1024,
                swap_total_bytes: 2 * 1024 * 1024 * 1024,
                ..Default::default()
            };
            steady.push_snapshot(&make_snap(mem, &[20.0 + (i % 2) as f32]), 200 + i * 3);
        }
        let sum_steady = steady.summary();
        assert_eq!(sum_steady.mem_trend, TrendDirection::Steady);
        assert_eq!(sum_steady.swap_trend, TrendDirection::Steady);
        assert_eq!(sum_steady.cpu_trend, TrendDirection::Steady);
        assert!(!sum_steady.had_pressure_alert);

        let mut falling = TelemetryHistory::new();
        for i in 0..6u64 {
            let mem = SystemMemorySnapshot {
                pressure: MemoryPressure::Normal,
                total_bytes: 1000,
                used_bytes: 850 - i * 80,
                swap_used_bytes: (5 - i) * 60 * 1024 * 1024,
                swap_total_bytes: 2 * 1024 * 1024 * 1024,
                ..Default::default()
            };
            falling.push_snapshot(&make_snap(mem, &[80.0 - i as f32 * 10.0]), 300 + i * 3);
        }
        let sum_falling = falling.summary();
        assert_eq!(sum_falling.mem_trend, TrendDirection::Falling);
        assert_eq!(sum_falling.swap_trend, TrendDirection::Falling);
        assert_eq!(sum_falling.cpu_trend, TrendDirection::Falling);
    }

    #[test]
    fn formats_bilingual_markdown_for_empty_and_populated_history() {
        let mut hist = TelemetryHistory::new();
        let empty_zh = hist.format_telemetry_markdown(Locale::ZhHans);
        let empty_en = hist.format_telemetry_markdown(Locale::En);
        assert!(empty_zh.contains("AppCycle"));
        assert!(empty_en.contains("AppCycle"));
        assert!(empty_zh.contains("暂无") || empty_zh.contains("0"));
        assert!(empty_en.contains("No ") || empty_en.contains("0"));

        hist.push_snapshot(
            &make_snap(
                make_mem(10, 16, 256, 2048, MemoryPressure::Warning),
                &[42.5],
            ),
            1000,
        );
        hist.push_snapshot(
            &make_snap(
                make_mem(12, 16, 512, 2048, MemoryPressure::Critical),
                &[68.0],
            ),
            1005,
        );

        let md_zh = hist.format_telemetry_markdown(Locale::ZhHans);
        let md_en = hist.format_telemetry_markdown(Locale::En);
        assert!(md_zh.contains("峰值"));
        assert!(md_zh.contains("75.0%") || md_zh.contains("75%"));
        assert!(md_zh.contains("Swap"));
        assert!(md_zh.contains("CPU"));
        assert!(md_en.contains("Peak"));
        assert!(md_en.contains("75.0%") || md_en.contains("75%"));
        assert!(md_en.contains("Swap"));
        assert!(md_en.contains("CPU"));
    }
}
