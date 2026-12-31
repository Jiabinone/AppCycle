//! 运行监控三联卡原生 GPUI 微柱状 Sparkline 趋势图、峰值回溯脚标与 Markdown 趋势复制。

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::format_size;
use appcycle_core::proc_ffi::{MemoryPressure, SystemMemorySnapshot};
use appcycle_core::runtime::RuntimeSnapshot;
use appcycle_core::runtime::telemetry_history::{
    MAX_POINTS, TelemetryHistory, TelemetryPoint, TelemetrySummary,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;

pub const SPARKLINE_HEIGHT_PX: f32 = 22.0;
pub const SPARKLINE_MIN_BAR_PX: f32 = 2.0;
const SWAP_SCALE_FLOOR_BYTES: u64 = 512 * 1024 * 1024;
const SWAP_HIGH_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const SWAP_WARN_BYTES: u64 = 512 * 1024 * 1024;
const CPU_HIGH_PCT: f32 = 200.0;
const CPU_WARN_PCT: f32 = 80.0;

thread_local! {
    static TELEMETRY_HISTORY: RefCell<TelemetryHistory> = RefCell::new(TelemetryHistory::new());
}

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn record_runtime_snapshot(snap: &RuntimeSnapshot) {
    let ts = current_epoch_secs();
    TELEMETRY_HISTORY.with(|cell| {
        cell.borrow_mut().push_snapshot(snap, ts);
    });
}

pub(crate) fn record_memory_probe(mem: SystemMemorySnapshot) {
    let ts = current_epoch_secs();
    TELEMETRY_HISTORY.with(|cell| {
        cell.borrow_mut().push_memory_only(mem, ts);
    });
}

fn snapshot_points_and_summary() -> (Vec<TelemetryPoint>, TelemetrySummary) {
    TELEMETRY_HISTORY.with(|cell| {
        let hist = cell.borrow();
        let pts: Vec<TelemetryPoint> = hist.points().iter().copied().collect();
        let sum = hist.summary();
        (pts, sum)
    })
}

pub fn normalize_bar_heights(
    values: &[f32],
    scale_max: f32,
    max_slots: usize,
    max_height_px: f32,
) -> Vec<Option<f32>> {
    if max_slots == 0 {
        return Vec::new();
    }
    let start = values.len().saturating_sub(max_slots);
    let active = &values[start..];
    let pad = max_slots - active.len();

    let mut out = Vec::with_capacity(max_slots);
    out.resize(pad, None);

    let valid_max_h = max_height_px.is_finite() && max_height_px > 0.0;
    let valid_scale = scale_max.is_finite() && scale_max > 0.0;

    for &val in active {
        if !valid_max_h {
            out.push(Some(0.0));
            continue;
        }
        let min_bar = SPARKLINE_MIN_BAR_PX.min(max_height_px);
        if !val.is_finite() || val <= 0.0 || !valid_scale {
            out.push(Some(min_bar));
            continue;
        }
        let ratio = (val / scale_max).clamp(0.0, 1.0);
        let h = (ratio * max_height_px).clamp(min_bar, max_height_px);
        out.push(Some(h));
    }
    out
}

pub fn swap_scale_max_bytes(swap_total_bytes: u64, swap_peak_bytes: u64) -> f32 {
    swap_total_bytes
        .max(swap_peak_bytes)
        .max(SWAP_SCALE_FLOOR_BYTES) as f32
}

pub fn cpu_scale_max_pct(cpu_peak_pct: f32) -> f32 {
    if cpu_peak_pct.is_finite() {
        cpu_peak_pct.max(100.0)
    } else {
        100.0
    }
}

fn mem_bar_color(pressure: MemoryPressure, p: Palette) -> Rgba {
    match pressure {
        MemoryPressure::Normal => p.success,
        MemoryPressure::Warning => p.warning,
        MemoryPressure::Critical => p.danger,
    }
}

fn swap_bar_color(swap_used_bytes: u64, p: Palette) -> Rgba {
    if swap_used_bytes >= SWAP_HIGH_BYTES {
        p.danger
    } else if swap_used_bytes >= SWAP_WARN_BYTES {
        p.warning
    } else if swap_used_bytes > 0 {
        p.accent
    } else {
        p.text_subtle
    }
}

fn cpu_bar_color(cpu_pct: f32, p: Palette) -> Rgba {
    if !cpu_pct.is_finite() || cpu_pct <= 0.0 {
        p.text_subtle
    } else if cpu_pct >= CPU_HIGH_PCT {
        p.danger
    } else if cpu_pct >= CPU_WARN_PCT {
        p.warning
    } else {
        p.accent
    }
}

fn render_sparkline_bars(heights: Vec<Option<f32>>, colors: Vec<Rgba>, p: Palette) -> AnyElement {
    let active_offset = heights
        .iter()
        .position(Option::is_some)
        .unwrap_or(heights.len());
    div()
        .flex_1()
        .min_w(px(0.0))
        .h(px(SPARKLINE_HEIGHT_PX))
        .flex()
        .items_end()
        .gap(px(1.0))
        .children(heights.into_iter().enumerate().map(|(idx, slot)| {
            match slot {
                None => div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(SPARKLINE_MIN_BAR_PX))
                    .rounded(px(1.0))
                    .bg(p.track),
                Some(h) => {
                    let color_idx = idx.saturating_sub(active_offset);
                    let color = colors.get(color_idx).copied().unwrap_or(p.accent);
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .h(px(h))
                        .rounded(px(1.5))
                        .bg(color)
                }
            }
        }))
        .into_any_element()
}

fn render_sparkline_row(bars: AnyElement, label: String, p: Palette) -> AnyElement {
    div()
        .pt(px(2.0))
        .flex()
        .items_end()
        .justify_between()
        .gap(px(8.0))
        .child(bars)
        .child(
            div()
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_muted)
                .child(label),
        )
        .into_any_element()
}

pub(super) fn render_mem_sparkline_footer(p: Palette, loc: Locale) -> AnyElement {
    let (points, sum) = snapshot_points_and_summary();
    let tail_start = points.len().saturating_sub(MAX_POINTS);
    let tail = &points[tail_start..];
    let values: Vec<f32> = tail.iter().map(|pt| pt.mem_used_ratio).collect();
    let colors: Vec<Rgba> = tail
        .iter()
        .map(|pt| mem_bar_color(pt.pressure, p))
        .collect();
    let heights = normalize_bar_heights(&values, 1.0, MAX_POINTS, SPARKLINE_HEIGHT_PX);

    let label = if sum.sample_count == 0 {
        pick_for(loc, "等待采样", "Waiting").to_string()
    } else {
        let peak_pct = (sum.mem_peak_ratio * 100.0).round() as u32;
        match loc {
            Locale::ZhHans => format!("峰值 {}% · {}", peak_pct, sum.mem_trend.arrow()),
            Locale::En => format!("Peak {}% · {}", peak_pct, sum.mem_trend.arrow()),
        }
    };
    render_sparkline_row(render_sparkline_bars(heights, colors, p), label, p)
}

pub(super) fn render_swap_sparkline_footer(p: Palette, loc: Locale) -> AnyElement {
    let (points, sum) = snapshot_points_and_summary();
    let tail_start = points.len().saturating_sub(MAX_POINTS);
    let tail = &points[tail_start..];
    let values: Vec<f32> = tail.iter().map(|pt| pt.swap_used_bytes as f32).collect();
    let colors: Vec<Rgba> = tail
        .iter()
        .map(|pt| swap_bar_color(pt.swap_used_bytes, p))
        .collect();
    let scale = swap_scale_max_bytes(sum.swap_total_bytes, sum.swap_peak_bytes);
    let heights = normalize_bar_heights(&values, scale, MAX_POINTS, SPARKLINE_HEIGHT_PX);

    let label = if sum.sample_count == 0 {
        pick_for(loc, "等待采样", "Waiting").to_string()
    } else {
        let peak_str = format_size(sum.swap_peak_bytes);
        match loc {
            Locale::ZhHans => format!("峰值 {} · {}", peak_str, sum.swap_trend.arrow()),
            Locale::En => format!("Peak {} · {}", peak_str, sum.swap_trend.arrow()),
        }
    };
    render_sparkline_row(render_sparkline_bars(heights, colors, p), label, p)
}

pub(super) fn render_cpu_sparkline_footer(p: Palette, loc: Locale) -> AnyElement {
    let (points, sum) = snapshot_points_and_summary();
    let tail_start = points.len().saturating_sub(MAX_POINTS);
    let tail = &points[tail_start..];
    let values: Vec<f32> = tail.iter().map(|pt| pt.total_cpu_pct).collect();
    let colors: Vec<Rgba> = tail
        .iter()
        .map(|pt| cpu_bar_color(pt.total_cpu_pct, p))
        .collect();
    let scale = cpu_scale_max_pct(sum.cpu_peak_pct);
    let heights = normalize_bar_heights(&values, scale, MAX_POINTS, SPARKLINE_HEIGHT_PX);

    let label = if sum.sample_count == 0 {
        pick_for(loc, "等待采样", "Waiting").to_string()
    } else {
        let cur = sum.cpu_current_pct.round() as u32;
        let peak = sum.cpu_peak_pct.round() as u32;
        match loc {
            Locale::ZhHans => format!("CPU {}% · 峰值 {}%", cur, peak),
            Locale::En => format!("CPU {}% · Peak {}%", cur, peak),
        }
    };
    render_sparkline_row(render_sparkline_bars(heights, colors, p), label, p)
}

impl AppCycleView {
    pub(super) fn action_copy_telemetry_trend(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let (has_samples, md) = TELEMETRY_HISTORY.with(|cell| {
            let hist = cell.borrow();
            (!hist.is_empty(), hist.format_telemetry_markdown(loc))
        });
        if !has_samples {
            self.set_toast(
                pick_for(loc, "暂无趋势样本，请先采样", "No telemetry samples yet"),
                cx,
            );
            return;
        }
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制运行趋势摘要 (Markdown) 到剪贴板",
                    "Copied runtime telemetry trend (Markdown) to clipboard",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制趋势摘要失败：{}", e),
                    Locale::En => format!("Failed to copy telemetry trend: {}", e),
                },
                cx,
            ),
        }
    }

    pub(super) fn render_copy_trend_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let has_samples = TELEMETRY_HISTORY.with(|cell| !cell.borrow().is_empty());

        div()
            .id("btn-copy-telemetry-trend")
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(7.0))
            .py(px(2.5))
            .rounded(px(6.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .text_size(px(10.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if has_samples {
                p.text_muted
            } else {
                p.text_subtle
            })
            .when(has_samples, |d| {
                d.cursor_pointer()
                    .hover(|s| {
                        s.bg(p.surface_hover)
                            .border_color(p.accent)
                            .text_color(p.text)
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.action_copy_telemetry_trend(cx);
                    }))
            })
            .when(!has_samples, |d| d.opacity(0.55))
            .child(pick_for(loc, "复制趋势", "Copy Trend"))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::runtime::AppFamilyUsage;

    #[test]
    fn normalize_bar_heights_handles_empty_and_zero_series() {
        let empty = normalize_bar_heights(&[], 100.0, MAX_POINTS, SPARKLINE_HEIGHT_PX);
        assert_eq!(empty.len(), MAX_POINTS);
        assert!(empty.iter().all(|slot| slot.is_none()));

        let zeros = normalize_bar_heights(&[0.0, 0.0, 0.0], 100.0, MAX_POINTS, SPARKLINE_HEIGHT_PX);
        assert_eq!(zeros.len(), MAX_POINTS);
        assert!(zeros[..MAX_POINTS - 3].iter().all(|slot| slot.is_none()));
        assert_eq!(
            zeros[MAX_POINTS - 3..],
            [
                Some(SPARKLINE_MIN_BAR_PX),
                Some(SPARKLINE_MIN_BAR_PX),
                Some(SPARKLINE_MIN_BAR_PX)
            ]
        );
    }

    #[test]
    fn normalize_bar_heights_handles_single_point_overflow_and_bounds() {
        let single = normalize_bar_heights(&[50.0], 100.0, MAX_POINTS, SPARKLINE_HEIGHT_PX);
        assert_eq!(single.len(), MAX_POINTS);
        assert!(single[..MAX_POINTS - 1].iter().all(|slot| slot.is_none()));
        assert!((single[MAX_POINTS - 1].expect("last bar") - 11.0).abs() < 0.01);

        let many: Vec<f32> = (1..=45).map(|n| n as f32).collect();
        let trimmed = normalize_bar_heights(&many, 45.0, MAX_POINTS, SPARKLINE_HEIGHT_PX);
        assert_eq!(trimmed.len(), MAX_POINTS);
        assert!(trimmed.iter().all(|slot| slot.is_some()));
        assert!((trimmed[MAX_POINTS - 1].expect("peak bar") - SPARKLINE_HEIGHT_PX).abs() < 0.01);

        let edge = normalize_bar_heights(
            &[f32::NAN, -10.0, f32::INFINITY, 250.0],
            100.0,
            4,
            SPARKLINE_HEIGHT_PX,
        );
        assert_eq!(
            edge,
            vec![
                Some(SPARKLINE_MIN_BAR_PX),
                Some(SPARKLINE_MIN_BAR_PX),
                Some(SPARKLINE_MIN_BAR_PX),
                Some(SPARKLINE_HEIGHT_PX),
            ]
        );

        assert!(normalize_bar_heights(&[10.0], 100.0, 0, SPARKLINE_HEIGHT_PX).is_empty());
    }

    #[test]
    fn dynamic_scale_helpers_enforce_minimum_floors_and_nan_safety() {
        let mib = 1024 * 1024;
        assert_eq!(swap_scale_max_bytes(0, 0), (512 * mib) as f32);
        assert_eq!(
            swap_scale_max_bytes(2048 * mib, 1024 * mib),
            (2048 * mib) as f32
        );
        assert_eq!(
            swap_scale_max_bytes(1024 * mib, 3072 * mib),
            (3072 * mib) as f32
        );

        assert_eq!(cpu_scale_max_pct(0.0), 100.0);
        assert_eq!(cpu_scale_max_pct(42.5), 100.0);
        assert_eq!(cpu_scale_max_pct(245.0), 245.0);
        assert_eq!(cpu_scale_max_pct(f32::NAN), 100.0);
    }

    #[test]
    fn thread_local_recorders_capture_snapshot_and_memory_probe() {
        TELEMETRY_HISTORY.with(|cell| *cell.borrow_mut() = TelemetryHistory::new());
        let mem = SystemMemorySnapshot {
            pressure: MemoryPressure::Normal,
            total_bytes: 16 * 1024 * 1024 * 1024,
            used_bytes: 8 * 1024 * 1024 * 1024,
            swap_used_bytes: 128 * 1024 * 1024,
            swap_total_bytes: 2 * 1024 * 1024 * 1024,
            ..Default::default()
        };
        let snap = RuntimeSnapshot {
            memory: mem,
            families: vec![AppFamilyUsage {
                family_key: "test".to_string(),
                display_name: "Test".to_string(),
                app_id: None,
                bundle_id: None,
                app_path: None,
                icon_png_path: None,
                icon_text: "T".to_string(),
                icon_color: 0,
                lead_pid: 1,
                total_footprint_bytes: 1024,
                total_cpu_pct: 18.5,
                process_count: 1,
                frozen_count: 0,
                has_rosetta: false,
                is_protected: false,
                is_user_owned: true,
                members: Vec::new(),
            }],
            orphans: Vec::new(),
            ports: Vec::new(),
            total_processes: 1,
            frozen_family_count: 0,
        };
        record_runtime_snapshot(&snap);
        record_memory_probe(mem);

        let (pts, sum) = snapshot_points_and_summary();
        assert_eq!(pts.len(), 2);
        assert_eq!(sum.sample_count, 2);
        assert!((sum.cpu_current_pct - 18.5).abs() < 0.01);
    }
}
