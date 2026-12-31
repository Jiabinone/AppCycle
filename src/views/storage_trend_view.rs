use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::storage_trend::{
    AppStorageDelta, AppStoragePoint, StorageBaseline, StorageDiffReport, TimelineBarPoint,
    build_timeline_points, clear_baselines, delete_baseline_by_id, diff_current_against_baseline,
    export_storage_diff_json_to_downloads, find_matching_app_id, format_elapsed_for,
    format_signed_bytes, format_storage_diff_markdown, load_baselines,
    next_baseline_id_after_delete, record_manual_baseline,
};
use appcycle_core::{HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, storage_trend as i18n};
use crate::theme::Palette;
use crate::ui::{badge, card, progress_bar};
use crate::views::roadmap_state::PendingRoadmapConfirm;

const MAX_PILL_BASELINES: usize = 30;
const MAX_GROWING_ROWS: usize = 20;
const MAX_SHRINKING_ROWS: usize = 10;
const HIGH_GROWTH_BYTES: i64 = 500 * 1024 * 1024;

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

fn render_kpi_row(diff: &StorageDiffReport, loc: Locale, p: Palette) -> Div {
    let free_c = if diff.volume_available_delta_bytes >= 0 {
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
            s(diff.volume_available_delta_bytes),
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
            i18n::kpi_elapsed(loc),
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
    let (bid, del_id) = (b.id.clone(), b.id.clone());
    let (bg, border, fg) = if active {
        (p.accent_soft, p.accent, p.accent_text)
    } else {
        (p.surface_elevated, p.border, p.text_muted)
    };
    let label_row = hstack(5.0)
        .child(b.timestamp_label.clone())
        .when(active, |d| {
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
                        v.trigger_delete_storage_baseline(del_id.clone(), cx);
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
    fn current_storage_diff(&self) -> Option<StorageDiffReport> {
        let st = &self.roadmap.storage_trend;
        let selected = st
            .selected_baseline_id
            .as_deref()
            .and_then(|id| st.baselines.iter().find(|b| b.id == id))
            .or_else(|| st.baselines.first())?;
        Some(diff_current_against_baseline(
            selected,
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
            || Ok(load_baselines()),
            |view, list, _, _| {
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
            move || Ok((record_manual_baseline(&apps, &cleanup)?, load_baselines())),
            |view, (recorded, list), loc, cx| {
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

    pub(crate) fn trigger_delete_storage_baseline(&mut self, id: String, cx: &mut Context<Self>) {
        let st = &self.roadmap.storage_trend;
        let deleted_idx = st.baselines.iter().position(|b| b.id == id);
        let label = deleted_idx
            .and_then(|i| st.baselines.get(i))
            .map(|b| b.timestamp_label.clone())
            .unwrap_or_else(|| id.clone());
        self.spawn_trend_task(
            false,
            move || Ok((delete_baseline_by_id(&id)?, load_baselines())),
            move |view, (deleted, list), loc, cx| {
                let st = &mut view.roadmap.storage_trend;
                st.baselines = list;
                if deleted {
                    st.selected_baseline_id =
                        next_baseline_id_after_delete(deleted_idx, &st.baselines);
                    view.set_toast(i18n::toast_deleted_baseline(loc, &label), cx);
                } else {
                    sync_selection(&st.baselines, &mut st.selected_baseline_id);
                    view.set_toast(i18n::toast_baseline_not_found(loc), cx);
                }
            },
            cx,
        );
    }

    pub(crate) fn execute_clear_storage_baselines(&mut self, cx: &mut Context<Self>) {
        self.spawn_trend_task(
            false,
            clear_baselines,
            |view, (), loc, cx| {
                view.roadmap.storage_trend.baselines.clear();
                view.roadmap.storage_trend.selected_baseline_id = None;
                view.set_toast(i18n::toast_cleared(loc), cx);
            },
            cx,
        );
    }

    fn copy_storage_trend_markdown(&mut self, cx: &mut Context<Self>) {
        let Some(diff) = self.current_storage_diff() else {
            return;
        };
        let loc = current_locale();
        match copy_text_to_clipboard(&format_storage_diff_markdown(&diff, loc)) {
            Ok(()) => self.set_toast(i18n::toast_copied_markdown(loc), cx),
            Err(err) => self.set_toast(i18n::toast_copy_failed(loc, &err), cx),
        }
    }

    fn trigger_export_storage_trend_json(&mut self, cx: &mut Context<Self>) {
        let Some(diff) = self.current_storage_diff() else {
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
        let diff_report = self.current_storage_diff();
        let sel_id = diff_report.as_ref().map(|d| d.baseline_id.as_str());
        let body: AnyElement = match &diff_report {
            Some(diff) => self
                .render_trend_breakdown(diff, loc, p, cx)
                .into_any_element(),
            None => self
                .render_trend_empty(loc, p, st.loading, cx)
                .into_any_element(),
        };

        vstack(12.0)
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .child(self.render_trend_controls(loc, p, sel_id, cx))
            .when_some(diff_report.as_ref(), |d, diff| {
                d.child(render_kpi_row(diff, loc, p))
            })
            .child(body)
    }

    fn render_trend_controls(
        &self,
        loc: Locale,
        p: Palette,
        sel_id: Option<&str>,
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
        let mut actions = hstack(6.0).flex_shrink_0();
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
                    move |v, _, _, cx| {
                        v.roadmap.pending_confirm =
                            Some(PendingRoadmapConfirm::ClearStorageBaselines { count: cnt });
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
                    .justify_between()
                    .child(title_col)
                    .child(actions),
            )
            .when_some(pills, |d, el| d.child(el))
            .when_some(self.render_timeline_panel(loc, p, sel_id, cx), |d, el| {
                d.child(el)
            })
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

    fn render_trend_breakdown(
        &self,
        diff: &StorageDiffReport,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let max_g = diff
            .growing_apps
            .first()
            .map(|d| d.total_delta_bytes.max(1))
            .unwrap_or(1) as f32;
        let grow_rows = diff
            .growing_apps
            .iter()
            .take(MAX_GROWING_ROWS)
            .enumerate()
            .map(|(i, d)| {
                self.render_delta_row(
                    "trend-grow",
                    i,
                    d,
                    Some((d.total_delta_bytes.max(0) as f32 / max_g).clamp(0.05, 1.0)),
                    cx,
                )
            });
        let sec_head = |title: &'static str, len: usize, bg: Rgba, fg: Rgba| {
            hstack(8.0)
                .justify_between()
                .child(semi(title, 14.0, p.text))
                .child(badge(i18n::count_items(loc, len), bg, fg))
        };
        let growing_card = padded_card(p, 10.0)
            .child(sec_head(
                i18n::growing_section_title(loc),
                diff.growing_apps.len(),
                p.warning_soft,
                p.warning,
            ))
            .when(diff.growing_apps.is_empty(), |d| {
                d.child(txt(i18n::growing_empty(loc), 12.0, p.text_subtle).py(px(16.0)))
            })
            .children(grow_rows);

        let shrinking_card = (!diff.shrinking_apps.is_empty()).then(|| {
            let rows = diff
                .shrinking_apps
                .iter()
                .take(MAX_SHRINKING_ROWS)
                .enumerate()
                .map(|(i, d)| self.render_delta_row("trend-shrink", i, d, None, cx));
            padded_card(p, 8.0)
                .child(sec_head(
                    i18n::shrinking_section_title(loc),
                    diff.shrinking_apps.len(),
                    p.success_soft,
                    p.success,
                ))
                .children(rows)
        });

        let changes_card = (!diff.added_apps.is_empty() || !diff.removed_apps.is_empty())
            .then(|| self.render_changes_card(&diff.added_apps, &diff.removed_apps, loc, p, cx));

        vstack(12.0)
            .id("storage-trend-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .child(growing_card)
            .when_some(shrinking_card, |d, el| d.child(el))
            .when_some(changes_card, |d, el| d.child(el))
    }

    fn render_delta_row(
        &self,
        prefix: &'static str,
        idx: usize,
        delta: &AppStorageDelta,
        grow_ratio: Option<f32>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (loc, p) = (current_locale(), self.p());
        let (bg, fg) = match grow_ratio {
            Some(_) if delta.total_delta_bytes >= HIGH_GROWTH_BYTES => (p.danger_soft, p.danger),
            Some(_) => (p.warning_soft, p.warning),
            None => (p.success_soft, p.success),
        };
        let split = i18n::split_detail(
            loc,
            &format_signed_bytes(delta.binary_delta_bytes),
            &format_signed_bytes(delta.data_delta_bytes),
        );
        let app_id = find_matching_app_id(&self.apps, &delta.bundle_id, &delta.name);
        let name_col = hstack(8.0)
            .flex_1()
            .min_w(px(0.0))
            .overflow_hidden()
            .child(
                txt(delta.name.clone(), 13.0, p.text)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
            )
            .when(!delta.bundle_id.is_empty(), |d| {
                d.child(txt(delta.bundle_id.clone(), 11.0, p.text_subtle).truncate())
            });
        let right_col = hstack(8.0)
            .flex_shrink_0()
            .child(txt(split, 11.0, p.text_muted))
            .child(badge(format_signed_bytes(delta.total_delta_bytes), bg, fg));
        let row = elevated_vstack(p, 9.0, 6.0)
            .id((prefix, idx))
            .px(px(10.0))
            .py(px(if grow_ratio.is_some() { 10.0 } else { 8.0 }))
            .child(
                hstack(10.0)
                    .justify_between()
                    .child(name_col)
                    .child(right_col),
            )
            .when_some(grow_ratio, |d, r| d.child(progress_bar(r, fg, p, 5.0)));
        bind_focus_app(row, app_id, p, cx)
    }

    fn render_changes_card(
        &self,
        added: &[AppStoragePoint],
        removed: &[AppStoragePoint],
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut card_div =
            padded_card(p, 10.0).child(semi(i18n::added_removed_section_title(loc), 14.0, p.text));
        let groups = [
            (true, added, i18n::added_group_label(loc, added.len())),
            (
                false,
                removed,
                i18n::removed_group_label(loc, removed.len()),
            ),
        ];
        for (is_added, list, title) in groups {
            if list.is_empty() {
                continue;
            }
            let chips = list.iter().enumerate().map(|(i, a)| {
                let sign = if is_added { '+' } else { '-' };
                let lbl = format!("{sign} {} · {}", a.name, format_size(a.total_bytes()));
                if is_added {
                    let id = find_matching_app_id(&self.apps, &a.bundle_id, &a.name);
                    let chip = badge(lbl, p.accent_soft, p.accent_text)
                        .id(("trend-added-chip", i))
                        .border_1()
                        .border_color(p.border);
                    bind_focus_app(chip, id, p, cx).into_any_element()
                } else {
                    badge(lbl, p.danger_soft, p.danger).into_any_element()
                }
            });
            card_div = card_div.child(
                vstack(6.0)
                    .child(txt(title, 11.0, p.text_subtle))
                    .child(div().flex().flex_wrap().gap(px(6.0)).children(chips)),
            );
        }
        card_div
    }
}
