use std::cell::RefCell;

use appcycle_core::fs_utils::VolumeSpace;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::models::{AppEntry, CleanupItem, format_size};
use appcycle_core::storage_trend::{
    StorageBaseline, StorageBurnSeverity, StorageDiffReport, StorageForecastReport,
    compute_storage_forecast, diff_between_baselines, diff_current_against_baseline,
    find_matching_app_id, format_burn_rate_for, format_elapsed_for, format_eta_for,
    format_signed_bytes,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Rgba, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::theme::Palette;
use crate::ui::badge;

use super::{MAX_PILL_BASELINES, bind_focus_app, elevated_vstack, hstack, semi, txt};

thread_local! {
    static COMPARE_TARGET_BASELINE_ID: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub(super) fn resolve_compare_target_id(
    current: Option<&str>,
    baselines: &[StorageBaseline],
    selected_id: Option<&str>,
) -> Option<String> {
    let tid = current?;
    if selected_id == Some(tid) {
        return None;
    }
    baselines
        .iter()
        .any(|b| b.id == tid)
        .then(|| tid.to_string())
}

fn sync_compare_target_id(
    baselines: &[StorageBaseline],
    selected_id: Option<&str>,
) -> Option<String> {
    COMPARE_TARGET_BASELINE_ID.with(|cell| {
        let resolved = resolve_compare_target_id(cell.borrow().as_deref(), baselines, selected_id);
        *cell.borrow_mut() = resolved.clone();
        resolved
    })
}

fn set_compare_target_id(id: Option<String>) {
    COMPARE_TARGET_BASELINE_ID.with(|cell| {
        *cell.borrow_mut() = id;
    });
}

pub(super) fn compare_target_candidates<'a>(
    baselines: &'a [StorageBaseline],
    selected_id: Option<&str>,
    max_items: usize,
) -> Vec<&'a StorageBaseline> {
    baselines
        .iter()
        .take(max_items)
        .filter(|b| selected_id != Some(b.id.as_str()))
        .collect()
}

pub(super) fn resolve_storage_diff(
    selected: &StorageBaseline,
    baselines: &[StorageBaseline],
    apps: &[AppEntry],
    cleanup_items: &[CleanupItem],
    volume_space: Option<VolumeSpace>,
) -> (StorageDiffReport, bool) {
    if let Some(tid) = sync_compare_target_id(baselines, Some(selected.id.as_str()))
        && let Some(target) = baselines.iter().find(|b| b.id == tid)
        && let Some(diff) = diff_between_baselines(selected, target)
    {
        return (diff, true);
    }
    (
        diff_current_against_baseline(selected, apps, cleanup_items, volume_space),
        false,
    )
}

pub(super) fn severity_colors(severity: StorageBurnSeverity, p: Palette) -> (Rgba, Rgba) {
    match severity {
        StorageBurnSeverity::Critical => (p.danger_soft, p.danger),
        StorageBurnSeverity::Warning => (p.warning_soft, p.warning),
        StorageBurnSeverity::Healthy => (p.success_soft, p.success),
        StorageBurnSeverity::InsufficientData => (p.track, p.text_muted),
    }
}

fn live_available(volume: Option<VolumeSpace>) -> Option<u64> {
    volume
        .filter(|v| v.total_bytes > 0)
        .map(|v| v.available_bytes)
}

fn sample_hint(count: usize, loc: Locale) -> &'static str {
    match count {
        0 => pick_for(
            loc,
            "需记录 2 次有效容量，间隔至少 1 小时",
            "Record two valid disk readings at least an hour apart.",
        ),
        1 => pick_for(
            loc,
            "距上次有效采样至少 1 小时后再记录一次",
            "Record another reading at least an hour after the last valid one.",
        ),
        _ => pick_for(
            loc,
            "有效采样跨度不足 1 小时，稍后再记录",
            "Readings span less than an hour. Record another later.",
        ),
    }
}

fn forecast_label(report: &StorageForecastReport, live: bool, loc: Locale) -> String {
    match (report.is_full(), live) {
        (true, true) => pick_for(loc, "空间已用尽", "Disk full").to_string(),
        (true, false) => pick_for(loc, "上次采样时已满", "Full at last sample").to_string(),
        (false, _) => format_eta_for(report.estimated_days_to_full, report.severity, loc),
    }
}

fn compare_pill(
    id: impl Into<gpui::ElementId>,
    label: String,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    let (bg, border, fg) = if active {
        (p.accent_soft, p.accent, p.accent_text)
    } else {
        (p.surface_elevated, p.border, p.text_muted)
    };
    div()
        .id(id)
        .cursor_pointer()
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(999.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(11.0))
        .text_color(fg)
        .hover(|s| if active { s } else { s.bg(p.surface_hover) })
        .child(label)
}

impl AppCycleView {
    pub(super) fn render_compare_target_row(
        &self,
        loc: Locale,
        p: Palette,
        sel_id: Option<&str>,
        diff: Option<&StorageDiffReport>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let baselines = &self.roadmap.storage_trend.baselines;
        if baselines.len() < 2 {
            sync_compare_target_id(baselines, sel_id);
            return None;
        }
        let target_id = sync_compare_target_id(baselines, sel_id);
        let live_pill = compare_pill(
            "trend-compare-live",
            pick_for(loc, "当前实时", "Live").to_string(),
            target_id.is_none(),
            p,
        )
        .on_click(cx.listener(|_, _, _, cx| {
            set_compare_target_id(None);
            cx.notify();
        }));

        let candidates = compare_target_candidates(baselines, sel_id, MAX_PILL_BASELINES);
        let other_pills = candidates.into_iter().enumerate().map(|(i, b)| {
            let bid = b.id.clone();
            let active = target_id.as_deref() == Some(b.id.as_str());
            compare_pill(
                ("trend-compare-target", i),
                b.timestamp_label.clone(),
                active,
                p,
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                set_compare_target_id(Some(bid.clone()));
                cx.notify();
            }))
        });

        let interval_badge = target_id.is_some().then_some(diff).flatten().map(|d| {
            badge(
                format!("{} → {}", d.baseline_label, d.current_label),
                p.accent_soft,
                p.accent_text,
            )
        });

        Some(
            hstack(6.0)
                .flex_wrap()
                .child(txt(
                    pick_for(loc, "对比目标：", "Compare to:"),
                    11.0,
                    p.text_subtle,
                ))
                .child(live_pill)
                .children(other_pills)
                .when_some(interval_badge, |d, el| d.child(el)),
        )
    }

    pub(super) fn render_forecast_card(
        &self,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let baselines = &self.roadmap.storage_trend.baselines;
        let live = live_available(self.volume_space);
        if baselines.is_empty() && live != Some(0) {
            return None;
        }
        let report = compute_storage_forecast(baselines, live);
        let (badge_bg, badge_fg) = severity_colors(report.severity, p);
        let eta_label = forecast_label(&report, live.is_some(), loc);

        if !report.has_rate() {
            return Some(
                elevated_vstack(p, 10.0, 6.0)
                    .px(px(12.0))
                    .py(px(8.0))
                    .child(
                        hstack(8.0)
                            .flex_wrap()
                            .justify_between()
                            .child(
                                hstack(8.0)
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex_wrap()
                                    .child(semi(
                                        pick_for(loc, "消耗速率与满盘预测", "Burn Rate & Forecast"),
                                        11.0,
                                        p.text_muted,
                                    ))
                                    .child(txt(
                                        sample_hint(report.sample_count, loc),
                                        11.0,
                                        p.text_subtle,
                                    )),
                            )
                            .child(badge(eta_label, badge_bg, badge_fg)),
                    ),
            );
        }

        let rate_color = match report.severity {
            StorageBurnSeverity::Critical => p.danger,
            StorageBurnSeverity::Warning => p.warning,
            StorageBurnSeverity::Healthy => {
                if report.daily_free_delta_bytes >= 0 {
                    p.success
                } else {
                    p.text
                }
            }
            StorageBurnSeverity::InsufficientData => p.text_muted,
        };
        let available = format_size(report.current_available_bytes);
        let avail_text = match (loc, live.is_some()) {
            (Locale::ZhHans, true) => format!("当前可用 {available}"),
            (Locale::ZhHans, false) => format!("上次采样可用 {available}"),
            (Locale::En, true) => format!("{available} free"),
            (Locale::En, false) => format!("{available} free at last sample"),
        };
        let span_text = match loc {
            Locale::ZhHans => format!(
                "采样 {} 次 · 跨度 {}",
                report.sample_count,
                format_elapsed_for(report.span_secs, loc)
            ),
            Locale::En => format!(
                "{} samples · {} span",
                report.sample_count,
                format_elapsed_for(report.span_secs, loc)
            ),
        };
        let day_unit = pick_for(loc, "天", "d");
        let top_chips = (!report.top_growing_apps.is_empty()).then(|| {
            let items = report.top_growing_apps.iter().enumerate().map(|(i, app)| {
                let lbl = format!(
                    "{} · {}/{}",
                    app.name,
                    format_signed_bytes(app.daily_delta_bytes),
                    day_unit
                );
                let app_id = find_matching_app_id(&self.apps, &app.bundle_id, &app.name);
                let chip = badge(lbl, p.warning_soft, p.warning)
                    .id(("trend-forecast-top-app", i))
                    .border_1()
                    .border_color(p.border);
                bind_focus_app(chip, app_id, p, cx)
            });
            hstack(6.0)
                .flex_wrap()
                .child(txt(
                    pick_for(loc, "日均增速 Top 3：", "Top Daily Growers:"),
                    11.0,
                    p.text_subtle,
                ))
                .children(items)
        });

        Some(
            elevated_vstack(p, 10.0, 6.0)
                .px(px(12.0))
                .py(px(8.0))
                .child(
                    hstack(8.0)
                        .flex_wrap()
                        .justify_between()
                        .child(
                            hstack(10.0)
                                .flex_wrap()
                                .child(semi(
                                    pick_for(loc, "消耗速率与满盘预测", "Burn Rate & Forecast"),
                                    11.0,
                                    p.text_muted,
                                ))
                                .child(
                                    txt(
                                        format_burn_rate_for(report.daily_free_delta_bytes, loc),
                                        13.0,
                                        rate_color,
                                    )
                                    .font_weight(FontWeight::BOLD),
                                )
                                .child(txt(avail_text, 11.0, p.text_muted)),
                        )
                        .child(
                            hstack(8.0)
                                .child(txt(span_text, 11.0, p.text_subtle))
                                .child(badge(eta_label, badge_bg, badge_fg)),
                        ),
                )
                .when_some(top_chips, |d, el| d.child(el)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;

    fn mk_base(id: &str) -> StorageBaseline {
        StorageBaseline {
            id: id.into(),
            epoch_secs: 1000,
            timestamp_label: id.into(),
            volume_total_bytes: 0,
            volume_available_bytes: 0,
            total_apps_bytes: 0,
            total_cleanup_bytes: 0,
            app_count: 0,
            apps: Vec::new(),
        }
    }

    #[test]
    fn resolve_compare_target_resets_when_empty_missing_or_equal_to_selected() {
        let list = [mk_base("b1"), mk_base("b2"), mk_base("b3")];
        assert_eq!(
            resolve_compare_target_id(Some("b2"), &list, Some("b1")).as_deref(),
            Some("b2")
        );
        // 与主基线相同自动回退 None
        assert_eq!(
            resolve_compare_target_id(Some("b1"), &list, Some("b1")),
            None
        );
        // 已删除的基线自动回退 None
        assert_eq!(
            resolve_compare_target_id(Some("deleted"), &list, Some("b1")),
            None
        );
        // 空列表自动回退 None
        assert_eq!(resolve_compare_target_id(Some("b2"), &[], None), None);
        assert_eq!(resolve_compare_target_id(None, &list, Some("b1")), None);
    }

    #[test]
    fn thread_local_compare_target_syncs_and_clears() {
        let list = [mk_base("b1"), mk_base("b2")];
        set_compare_target_id(Some("b2".into()));
        assert_eq!(
            sync_compare_target_id(&list, Some("b1")).as_deref(),
            Some("b2")
        );
        // 主基线切换到 b2 时自动回退为 None
        assert_eq!(sync_compare_target_id(&list, Some("b2")), None);
        // 再次同步仍保持 None
        assert_eq!(sync_compare_target_id(&list, Some("b1")), None);

        set_compare_target_id(Some("b2".into()));
        let (_, is_comparing) = resolve_storage_diff(&list[0], &list, &[], &[], None);
        assert!(is_comparing);

        set_compare_target_id(None);
        let (_, is_comparing_live) = resolve_storage_diff(&list[0], &list, &[], &[], None);
        assert!(!is_comparing_live);
    }

    #[test]
    fn compare_target_candidates_excludes_selected_and_caps() {
        let list = [mk_base("b1"), mk_base("b2"), mk_base("b3")];
        let cands = compare_target_candidates(&list, Some("b2"), 10);
        assert_eq!(
            cands.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            vec!["b1", "b3"]
        );
        let capped = compare_target_candidates(&list, Some("b1"), 2);
        assert_eq!(
            capped.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            vec!["b2"]
        );
    }

    #[test]
    fn forecast_labels_separate_full_and_sub_day_estimates() {
        let unknown = VolumeSpace {
            total_bytes: 0,
            available_bytes: 0,
        };
        assert_eq!(live_available(Some(unknown)), None);
        let full = VolumeSpace {
            total_bytes: 100,
            available_bytes: 0,
        };
        assert_eq!(live_available(Some(full)), Some(0));
        let report = compute_storage_forecast(&[], Some(0));
        let mut from = mk_base("from");
        from.volume_total_bytes = 100;
        from.volume_available_bytes = 20;
        let mut to = from.clone();
        to.id = "to".into();
        to.epoch_secs += 86_400;
        to.volume_available_bytes = 10;
        let almost = compute_storage_forecast(&[from, to], Some(1));
        for (loc, live, past, soon) in [
            (
                Locale::ZhHans,
                "空间已用尽",
                "上次采样时已满",
                "不足 1 天写满",
            ),
            (
                Locale::En,
                "Disk full",
                "Full at last sample",
                "< 1 day to full",
            ),
        ] {
            assert_eq!(forecast_label(&report, true, loc), live);
            assert_eq!(forecast_label(&report, false, loc), past);
            assert_eq!(forecast_label(&almost, true, loc), soon);
            assert_ne!(sample_hint(0, loc), sample_hint(1, loc));
            assert_ne!(sample_hint(1, loc), sample_hint(2, loc));
        }
    }

    #[test]
    fn severity_colors_return_semantic_palette_tokens() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let p = Palette::for_mode(mode);
            assert_eq!(
                severity_colors(StorageBurnSeverity::Critical, p),
                (p.danger_soft, p.danger)
            );
            assert_eq!(
                severity_colors(StorageBurnSeverity::Warning, p),
                (p.warning_soft, p.warning)
            );
            assert_eq!(
                severity_colors(StorageBurnSeverity::Healthy, p),
                (p.success_soft, p.success)
            );
            assert_eq!(
                severity_colors(StorageBurnSeverity::InsufficientData, p),
                (p.track, p.text_muted)
            );
        }
    }
}
