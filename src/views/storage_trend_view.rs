use std::sync::Arc;

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::storage_trend::{
    StorageBaseline, StorageDiffReport, TimelineBarPoint, build_timeline_points,
    clear_matching_baselines, delete_matching_baseline, export_storage_diff_json_to_downloads,
    format_elapsed_for, format_signed_bytes, format_storage_diff_markdown, load_baselines_checked,
    load_baselines_with_volume, next_baseline_id_after_delete, record_manual_baseline,
};
use appcycle_core::{HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for, storage_trend as i18n};
use crate::theme::Palette;
use crate::ui::{badge, card};
use crate::views::roadmap_state::PendingRoadmapConfirm;

mod breakdown;
mod forecast_card;

pub(super) const MAX_PILL_BASELINES: usize = 30;

fn txt(s: impl Into<String>, sz: f32, c: Rgba) -> Div {
    div().text_size(px(sz)).text_color(c).child(s.into())
}

fn semi(s: impl Into<String>, sz: f32, c: Rgba) -> Div {
    txt(s, sz, c).font_weight(FontWeight::SEMIBOLD)
}

fn hstack(g: f32) -> Div {
    div().flex().items_center().gap(px(g))
}

fn vstack(g: f32) -> Div {
    div().flex().flex_col().gap(px(g))
}

fn padded_card(p: Palette, g: f32) -> Div {
    card(p).p(px(14.0)).flex().flex_col().gap(px(g))
}

fn elevated_vstack(p: Palette, radius: f32, g: f32) -> Div {
    vstack(g)
        .rounded(px(radius))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
}

fn btn(id: &'static str, lbl: &'static str, primary: bool, p: Palette) -> Stateful<Div> {
    let base = div()
        .id(id)
        .cursor_pointer()
        .whitespace_nowrap()
        .py(px(6.0))
        .rounded(px(8.0))
        .text_size(px(12.0));
    if primary {
        base.px(px(12.0))
            .bg(p.accent)
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(0xffffff))
            .hover(|s| s.opacity(0.9))
    } else {
        base.px(px(10.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border_strong)
            .text_color(p.text_muted)
            .hover(|s| s.bg(p.surface_hover))
    }
    .child(lbl)
}

fn select_baseline_on_click(
    el: Stateful<Div>,
    bid: String,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    el.on_click(cx.listener(move |this, _, _, cx| {
        this.roadmap.storage_trend.selected_baseline_id = Some(bid.clone());
        cx.notify();
    }))
}

fn sync_selection(baselines: &[StorageBaseline], selected_id: &mut Option<String>) {
    if !selected_id
        .as_deref()
        .is_some_and(|id| baselines.iter().any(|b| b.id == id))
    {
        *selected_id = baselines.first().map(|b| b.id.clone());
    }
}

fn bind_focus_app(
    row: Stateful<Div>,
    app_id: Option<usize>,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    match app_id {
        Some(id) => row
            .cursor_pointer()
            .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
            .on_click(cx.listener(move |this, _, _, cx| this.focus_app_in_list(id, true, cx))),
        None => row,
    }
}

pub(super) fn kpi_fourth_title(is_comparing: bool, loc: Locale) -> &'static str {
    if is_comparing {
        i18n::kpi_compare_span(loc)
    } else {
        i18n::kpi_elapsed(loc)
    }
}

fn render_kpi_row(diff: &StorageDiffReport, is_comparing: bool, loc: Locale, p: Palette) -> Div {
    let free_c = if diff.volume_delta_missing {
        p.text_muted
    } else if diff.volume_available_delta_bytes >= 0 {
        p.success
    } else {
        p.danger
    };
    let apps_c = if diff.apps_total_delta_bytes > 0 {
        p.danger
    } else {
        p.success
    };
    let clean_c = match diff.cleanup_total_delta_bytes.signum() {
        1 => p.warning,
        -1 => p.success,
        _ => p.text_muted,
    };
    let sub = i18n::elapsed_app_changes(loc, diff.added_apps.len(), diff.removed_apps.len());
    let s = format_signed_bytes;
    let tile = |lbl: &'static str, val: String, c: Rgba, extra: Option<String>| {
        let col = vstack(4.0)
            .child(txt(lbl, 11.0, p.text_subtle))
            .child(txt(val, 19.0, c).font_weight(FontWeight::BOLD));
        card(p)
            .flex_1()
            .p(px(12.0))
            .child(col.when_some(extra, |d, x| d.child(txt(x, 11.0, p.text_muted))))
    };
    hstack(10.0)
        .child(tile(
            i18n::kpi_free_space(loc),
            diff.free_space_change_label(loc),
            free_c,
            None,
        ))
        .child(tile(
            i18n::kpi_managed_apps(loc),
            s(diff.apps_total_delta_bytes),
            apps_c,
            None,
        ))
        .child(tile(
            i18n::kpi_cleanup_cache(loc),
            s(diff.cleanup_total_delta_bytes),
            clean_c,
            None,
        ))
        .child(tile(
            kpi_fourth_title(is_comparing, loc),
            format_elapsed_for(diff.elapsed_secs, loc),
            p.accent_text,
            Some(sub),
        ))
}

fn render_baseline_pill(
    idx: usize,
    b: &StorageBaseline,
    active: bool,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    let bid = b.id.clone();
    let (bg, border, fg) = if active {
        (p.accent_soft, p.accent, p.accent_text)
    } else {
        (p.surface_elevated, p.border, p.text_muted)
    };
    let label_row = hstack(5.0)
        .child(b.timestamp_label.clone())
        .when(active, |d| {
            let target = b.clone();
            let x = div()
                .id(("trend-delete-baseline", idx))
                .cursor_pointer()
                .px(px(4.0))
                .rounded(px(999.0));
            d.child(
                x.text_size(px(11.0))
                    .text_color(p.accent_text)
                    .hover(|s| s.bg(p.danger_soft).text_color(p.danger))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        cx.stop_propagation();
                        v.trigger_delete_storage_baseline(&target, cx);
                    }))
                    .child("×"),
            )
        });
    let pill = div()
        .id(("trend-baseline-pill", idx))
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
        .child(label_row);
    select_baseline_on_click(pill, bid, cx)
}

fn render_timeline_bar(
    idx: usize,
    pt: &TimelineBarPoint,
    active: bool,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    let (bg, border) = if active {
        (p.accent, p.accent)
    } else {
        (p.accent_soft, p.border_strong)
    };
    let bar = div()
        .w_full()
        .max_w(px(28.0))
        .min_w(px(4.0))
        .h(gpui::relative(pt.apps_ratio))
        .rounded_t(px(4.0))
        .bg(bg)
        .border_1()
        .border_color(border);
    let col = vstack(0.0)
        .id(("trend-timeline-bar", idx))
        .flex_1()
        .h_full()
        .px(px(1.0))
        .pt(px(4.0))
        .rounded(px(5.0))
        .cursor_pointer()
        .justify_end()
        .items_center()
        .hover(|s| s.bg(p.surface_hover))
        .child(bar);
    select_baseline_on_click(col, pt.baseline_id.clone(), cx)
}

impl AppCycleView {
    fn current_storage_diff(&self) -> Option<(StorageDiffReport, bool)> {
        let st = &self.roadmap.storage_trend;
        let selected = st
            .selected_baseline_id
            .as_deref()
            .and_then(|id| st.baselines.iter().find(|b| b.id == id))
            .or_else(|| st.baselines.first())?;
        Some(forecast_card::resolve_storage_diff(
            selected,
            &st.baselines,
            &self.apps,
            &self.cleanup_items,
            self.volume_space,
        ))
    }

    fn spawn_trend_task<T: Send + 'static>(
        &mut self,
        is_record: bool,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
        on_ok: impl FnOnce(&mut Self, T, Locale, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let st = &mut self.roadmap.storage_trend;
        if st.loading || st.recording {
            return;
        }
        if is_record {
            st.recording = true;
        } else {
            st.loading = true;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { work() }).await;
            let _ = this.update(cx, |view, cx| {
                let st = &mut view.roadmap.storage_trend;
                if is_record {
                    st.recording = false;
                } else {
                    st.loading = false;
                }
                let loc = current_locale();
                match res {
                    Ok(val) => on_ok(view, val, loc, cx),
                    Err(err) => view.set_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_load_storage_trend(&mut self, cx: &mut Context<Self>) {
        self.spawn_trend_task(
            false,
            load_baselines_with_volume,
            |view, (list, volume), _, _| {
                view.volume_space = volume;
                let st = &mut view.roadmap.storage_trend;
                st.loaded_once = true;
                st.baselines = list;
                sync_selection(&st.baselines, &mut st.selected_baseline_id);
            },
            cx,
        );
    }

    pub(crate) fn trigger_record_storage_baseline(&mut self, cx: &mut Context<Self>) {
        let (apps, cleanup) = (self.apps.clone(), self.cleanup_items.clone());
        self.spawn_trend_task(
            true,
            move || {
                let recorded = record_manual_baseline(&apps, &cleanup)?;
                Ok((recorded, load_baselines_checked()?))
            },
            |view, (recorded, list), loc, cx| {
                view.volume_space = recorded.volume_space();
                view.roadmap.storage_trend.loaded_once = true;
                view.roadmap.storage_trend.baselines = list;
                view.roadmap.storage_trend.selected_baseline_id = Some(recorded.id.clone());
                view.push_history(
                    HistoryKind::Config,
                    i18n::history_recorded_title(loc).into(),
                    i18n::history_recorded_detail(
                        loc,
                        recorded.app_count,
                        &format_size(recorded.total_apps_bytes),
                    ),
                    None,
                );
                view.set_toast(i18n::toast_recorded(loc), cx);
            },
            cx,
        );
    }

    fn trigger_delete_storage_baseline(
        &mut self,
        target: &StorageBaseline,
        cx: &mut Context<Self>,
    ) {
        let st = &self.roadmap.storage_trend;
        let Some(index) = st.baselines.iter().position(|b| b == target) else {
            self.set_toast(i18n::toast_baseline_not_found(current_locale()), cx);
            return;
        };
        let label = target.timestamp_label.clone();
        let id = target.id.clone();
        let displayed = st.baselines.clone();
        self.spawn_trend_task(
            false,
            move || delete_matching_baseline(&id, &displayed),
            move |view, (deleted, list), loc, cx| {
                let st = &mut view.roadmap.storage_trend;
                st.baselines = list;
                if deleted {
                    st.selected_baseline_id =
                        next_baseline_id_after_delete(Some(index), &st.baselines);
                    view.set_toast(i18n::toast_deleted_baseline(loc, &label), cx);
                } else {
                    sync_selection(&st.baselines, &mut st.selected_baseline_id);
                    view.set_toast(i18n::toast_baseline_not_found(loc), cx);
                }
            },
            cx,
        );
    }

    pub(crate) fn execute_clear_storage_baselines(
        &mut self,
        displayed: Arc<[StorageBaseline]>,
        cx: &mut Context<Self>,
    ) {
        let current = self.roadmap.storage_trend.baselines.as_slice();
        if displayed.is_empty() || displayed.as_ref() != current {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "基线已变化，请重新确认",
                    "Baselines changed. Review the list again.",
                ),
                cx,
            );
            return;
        }
        self.spawn_trend_task(
            false,
            move || clear_matching_baselines(&displayed),
            |view, (), loc, cx| {
                view.roadmap.storage_trend.baselines.clear();
                view.roadmap.storage_trend.selected_baseline_id = None;
                view.set_toast(i18n::toast_cleared(loc), cx);
            },
            cx,
        );
    }

    fn copy_storage_trend_markdown(&mut self, cx: &mut Context<Self>) {
        let Some((diff, _)) = self.current_storage_diff() else {
            return;
        };
        let loc = current_locale();
        match copy_text_to_clipboard(&format_storage_diff_markdown(&diff, loc)) {
            Ok(()) => self.set_toast(i18n::toast_copied_markdown(loc), cx),
            Err(err) => self.set_toast(i18n::toast_copy_failed(loc, &err), cx),
        }
    }

    fn trigger_export_storage_trend_json(&mut self, cx: &mut Context<Self>) {
        let Some((diff, _)) = self.current_storage_diff() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_storage_diff_json_to_downloads(&diff) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(path) => {
                        view.set_toast(i18n::toast_exported_json(loc, &shorten_home(&path)), cx)
                    }
                    Err(err) => view.set_toast(i18n::toast_export_failed(loc, &err), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_storage_trend_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (loc, p, st) = (current_locale(), self.p(), &self.roadmap.storage_trend);
        let sel_id = st
            .selected_baseline_id
            .as_deref()
            .filter(|id| st.baselines.iter().any(|b| b.id == *id))
            .or_else(|| st.baselines.first().map(|b| b.id.as_str()));
        let diff_state = self.current_storage_diff();
        let diff_report = diff_state.as_ref().map(|(diff, _)| diff);
        let is_comparing = diff_state.as_ref().is_some_and(|(_, comparing)| *comparing);
        let body: AnyElement = match diff_report {
            Some(diff) => self
                .render_trend_breakdown(diff, loc, p, cx)
                .into_any_element(),
            None => self
                .render_trend_empty(loc, p, st.loading, cx)
                .into_any_element(),
        };

        // 日期按钮换行后可能高于整个视口，基线、预测和明细共用一个滚动区。
        let controls = self.render_trend_controls(loc, p, sel_id, diff_report, cx);
        vstack(12.0)
            .id("storage-trend-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .child(controls.flex_shrink_0())
            .when_some(diff_report, |d, diff| {
                d.child(render_kpi_row(diff, is_comparing, loc, p).flex_shrink_0())
            })
            .child(body)
    }

    fn render_trend_controls(
        &self,
        loc: Locale,
        p: Palette,
        sel_id: Option<&str>,
        diff: Option<&StorageDiffReport>,
        cx: &mut Context<Self>,
    ) -> Div {
        let st = &self.roadmap.storage_trend;
        let has_any = !st.baselines.is_empty();
        let cnt = st.baselines.len();

        let heading = hstack(8.0)
            .child(semi(i18n::card_title(loc), 15.0, p.text))
            .when(has_any, |d| {
                d.child(badge(
                    i18n::baseline_count_badge(loc, cnt),
                    p.track,
                    p.text_muted,
                ))
            });
        let title_col = vstack(3.0)
            .flex_1()
            .min_w(px(0.0))
            .child(heading)
            .child(txt(i18n::card_subtitle(loc), 12.0, p.text_muted));

        let sec = |id, lbl| btn(id, lbl, false, p);
        let refresh = sec("trend-refresh", pick_for(loc, "刷新", "Refresh"))
            .on_click(cx.listener(|v, _, _, cx| v.trigger_load_storage_trend(cx)));
        let mut actions = hstack(6.0).flex_shrink_0().child(refresh);
        if sel_id.is_some() {
            actions = actions
                .child(
                    sec("trend-copy-report-md", i18n::btn_copy_report_md(loc))
                        .on_click(cx.listener(|v, _, _, cx| v.copy_storage_trend_markdown(cx))),
                )
                .child(
                    sec("trend-export-json", i18n::btn_export_json(loc)).on_click(
                        cx.listener(|v, _, _, cx| v.trigger_export_storage_trend_json(cx)),
                    ),
                );
        }
        if has_any {
            actions = actions.child(
                sec("trend-clear-baselines", i18n::btn_clear_baselines(loc)).on_click(cx.listener(
                    |v, _, _, cx| {
                        let st = &v.roadmap.storage_trend;
                        if st.loading || st.recording || st.baselines.is_empty() {
                            return;
                        }
                        let rows = Arc::from(st.baselines.as_slice());
                        v.roadmap.pending_confirm =
                            Some(PendingRoadmapConfirm::ClearStorageBaselines(rows));
                        cx.notify();
                    },
                )),
            );
        }
        actions = actions.child(
            btn(
                "trend-record-baseline",
                i18n::btn_record_baseline(loc, st.recording),
                true,
                p,
            )
            .on_click(cx.listener(|v, _, _, cx| v.trigger_record_storage_baseline(cx))),
        );
        let pills = has_any.then(|| {
            let items = st
                .baselines
                .iter()
                .take(MAX_PILL_BASELINES)
                .enumerate()
                .map(|(i, b)| render_baseline_pill(i, b, sel_id == Some(b.id.as_str()), p, cx));
            hstack(6.0)
                .flex_wrap()
                .child(txt(i18n::baseline_picker_label(loc), 11.0, p.text_subtle))
                .children(items)
        });

        padded_card(p, 10.0)
            .child(
                hstack(12.0)
                    .flex_wrap()
                    .justify_between()
                    .child(title_col)
                    .child(actions),
            )
            .when_some(pills, |d, el| d.child(el))
            .when_some(
                self.render_compare_target_row(loc, p, sel_id, diff, cx),
                |d, el| d.child(el),
            )
            .when_some(self.render_timeline_panel(loc, p, sel_id, cx), |d, el| {
                d.child(el)
            })
            .when_some(self.render_forecast_card(loc, p, cx), |d, el| d.child(el))
    }

    fn render_timeline_panel(
        &self,
        loc: Locale,
        p: Palette,
        sel_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let points =
            build_timeline_points(&self.roadmap.storage_trend.baselines, MAX_PILL_BASELINES);
        if points.len() < 2 {
            return None;
        }
        let summary = sel_id
            .and_then(|id| points.iter().find(|pt| pt.baseline_id == id))
            .or_else(|| points.last())
            .map(|pt| {
                i18n::timeline_point_summary(
                    loc,
                    &pt.timestamp_label,
                    &format_size(pt.total_apps_bytes),
                    &format_size(pt.volume_available_bytes),
                )
            });
        let bars = points.iter().enumerate().map(|(i, pt)| {
            render_timeline_bar(i, pt, sel_id == Some(pt.baseline_id.as_str()), p, cx)
        });
        let t0 = points.first().map_or("", |x| x.timestamp_label.as_str());
        let t1 = points.last().map_or("", |x| x.timestamp_label.as_str());
        let hdr = hstack(8.0)
            .justify_between()
            .child(
                hstack(8.0)
                    .child(semi(i18n::timeline_title(loc), 11.0, p.text_muted))
                    .child(txt(i18n::timeline_hint(loc), 11.0, p.text_subtle)),
            )
            .when_some(summary, |d, s| d.child(txt(s, 11.0, p.accent_text)));
        Some(
            elevated_vstack(p, 10.0, 6.0)
                .px(px(12.0))
                .py(px(8.0))
                .child(hdr)
                .child(
                    div()
                        .h(px(56.0))
                        .flex()
                        .items_end()
                        .gap(px(4.0))
                        .children(bars),
                )
                .child(
                    hstack(8.0)
                        .justify_between()
                        .child(txt(t0, 10.0, p.text_subtle))
                        .child(txt(t1, 10.0, p.text_subtle)),
                ),
        )
    }

    fn render_trend_empty(
        &self,
        loc: Locale,
        p: Palette,
        loading: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let heading = if loading {
            i18n::loading_label(loc)
        } else {
            i18n::empty_title(loc)
        };
        let rec_btn = btn(
            "trend-record-first-baseline",
            i18n::btn_record_first(loc, loading),
            true,
            p,
        )
        .px(px(16.0))
        .py(px(8.0))
        .mt(px(4.0))
        .on_click(cx.listener(|v, _, _, cx| v.trigger_record_storage_baseline(cx)));
        padded_card(p, 10.0)
            .flex_1()
            .min_h(px(0.0))
            .items_center()
            .justify_center()
            .p(px(28.0))
            .child(semi(heading, 15.0, p.text))
            .when(!loading, |d| {
                d.child(
                    txt(i18n::empty_desc(loc), 12.0, p.text_muted)
                        .max_w(px(460.0))
                        .text_center(),
                )
                .child(rec_btn)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_clear_starts_a_new_confirmation_even_with_the_same_rows() {
        let dialog = || PendingRoadmapConfirm::ClearStorageBaselines(Arc::from(Vec::new()));
        let first = dialog();
        assert!(first.clone().is_current(Some(&first)));
        assert!(!first.is_current(Some(&dialog())));
        assert!(!first.is_current(None));
    }

    #[test]
    fn kpi_fourth_title_switches_between_live_and_compare_modes() {
        assert_eq!(kpi_fourth_title(false, Locale::ZhHans), "距基线时长");
        assert_eq!(kpi_fourth_title(false, Locale::En), "Since Baseline");
        assert_eq!(kpi_fourth_title(true, Locale::ZhHans), "对比区间时长");
        assert_eq!(kpi_fourth_title(true, Locale::En), "Comparison Span");
    }
}
