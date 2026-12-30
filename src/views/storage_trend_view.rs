use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use appcycle_core::storage_trend::{
    AppStorageDelta, AppStoragePoint, StorageBaseline, StorageDiffReport, build_storage_baseline,
    clear_baselines, diff_storage_snapshots, format_elapsed_for, format_epoch_label,
    format_signed_bytes, load_baselines, record_manual_baseline,
};
use appcycle_core::{AppEntry, HistoryKind, format_size};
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

fn primary_btn(id: &'static str, lbl: &'static str, x: f32, y: f32, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(x))
        .py(px(y))
        .rounded(px(8.0))
        .bg(p.accent)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(0xffffff))
        .hover(|s| s.opacity(0.9))
        .child(lbl)
}

fn find_app_id(apps: &[AppEntry], bundle_id: &str, name: &str) -> Option<usize> {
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
    let clean_c = match diff.cleanup_total_delta_bytes.cmp(&0) {
        Ordering::Greater => p.warning,
        Ordering::Less => p.success,
        Ordering::Equal => p.text_muted,
    };
    let sub = i18n::elapsed_app_changes(loc, diff.added_apps.len(), diff.removed_apps.len());
    let tiles = [
        (
            i18n::kpi_free_space(loc),
            format_signed_bytes(diff.volume_available_delta_bytes),
            free_c,
            None,
        ),
        (
            i18n::kpi_managed_apps(loc),
            format_signed_bytes(diff.apps_total_delta_bytes),
            apps_c,
            None,
        ),
        (
            i18n::kpi_cleanup_cache(loc),
            format_signed_bytes(diff.cleanup_total_delta_bytes),
            clean_c,
            None,
        ),
        (
            i18n::kpi_elapsed(loc),
            format_elapsed_for(diff.elapsed_secs, loc),
            p.accent_text,
            Some(sub),
        ),
    ];
    let tile = |(lbl, val, c, extra): (&'static str, String, Rgba, Option<String>)| {
        card(p).flex_1().p(px(12.0)).child(
            vstack(4.0)
                .child(txt(lbl, 11.0, p.text_subtle))
                .child(txt(val, 19.0, c).font_weight(FontWeight::BOLD))
                .when_some(extra, |d, s| d.child(txt(s, 11.0, p.text_muted))),
        )
    };
    div()
        .flex()
        .gap(px(10.0))
        .children(tiles.into_iter().map(tile))
}

impl AppCycleView {
    pub(crate) fn trigger_load_storage_trend(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.storage_trend.loading {
            return;
        }
        self.roadmap.storage_trend.loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_executor()
                .spawn(async move { load_baselines() })
                .await;
            let _ = this.update(cx, |view, cx| {
                let st = &mut view.roadmap.storage_trend;
                st.loading = false;
                st.loaded_once = true;
                st.baselines = list;
                sync_selection(&st.baselines, &mut st.selected_baseline_id);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_record_storage_baseline(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.storage_trend.loading || self.roadmap.storage_trend.recording {
            return;
        }
        self.roadmap.storage_trend.recording = true;
        cx.notify();
        let (apps, cleanup) = (self.apps.clone(), self.cleanup_items.clone());
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let recorded = record_manual_baseline(&apps, &cleanup)?;
                    Ok::<(StorageBaseline, Vec<StorageBaseline>), String>((
                        recorded,
                        load_baselines(),
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.storage_trend.recording = false;
                view.roadmap.storage_trend.loaded_once = true;
                let loc = current_locale();
                match res {
                    Ok((recorded, list)) => {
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
                    }
                    Err(err) => view.set_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn execute_clear_storage_baselines(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.storage_trend.loading || self.roadmap.storage_trend.recording {
            return;
        }
        self.roadmap.storage_trend.loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { clear_baselines() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.storage_trend.loading = false;
                let loc = current_locale();
                match res {
                    Ok(()) => {
                        view.roadmap.storage_trend.baselines.clear();
                        view.roadmap.storage_trend.selected_baseline_id = None;
                        view.set_toast(i18n::toast_cleared(loc), cx);
                    }
                    Err(err) => view.set_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_storage_trend_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (loc, p, st) = (current_locale(), self.p(), &self.roadmap.storage_trend);
        let selected = st
            .selected_baseline_id
            .as_deref()
            .and_then(|id| st.baselines.iter().find(|b| b.id == id))
            .or_else(|| st.baselines.first());

        let diff_report = selected.map(|base| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let cur = build_storage_baseline(
                &self.apps,
                &self.cleanup_items,
                self.volume_space,
                now,
                format_epoch_label(now),
            );
            diff_storage_snapshots(base, &cur)
        });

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
            .child(self.render_trend_controls(loc, p, selected, cx))
            .when_some(diff_report.as_ref(), |d, diff| {
                d.child(render_kpi_row(diff, loc, p))
            })
            .child(body)
    }

    fn render_trend_controls(
        &self,
        loc: Locale,
        p: Palette,
        selected: Option<&StorageBaseline>,
        cx: &mut Context<Self>,
    ) -> Div {
        let st = &self.roadmap.storage_trend;
        let sel_id = selected.map(|b| b.id.as_str());
        let has_any = !st.baselines.is_empty();

        let title_col = vstack(3.0)
            .flex_1()
            .min_w(px(0.0))
            .child(
                hstack(8.0)
                    .child(semi(i18n::card_title(loc), 15.0, p.text))
                    .when(has_any, |d| {
                        let lbl = i18n::baseline_count_badge(loc, st.baselines.len());
                        d.child(badge(lbl, p.track, p.text_muted))
                    }),
            )
            .child(txt(i18n::card_subtitle(loc), 12.0, p.text_muted));

        let baseline_cnt = st.baselines.len();
        let clear_btn = has_any.then(|| {
            div()
                .id("trend-clear-baselines")
                .cursor_pointer()
                .px(px(11.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border_strong)
                .text_size(px(12.0))
                .text_color(p.text_muted)
                .hover(|s| s.bg(p.surface_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.roadmap.pending_confirm =
                        Some(PendingRoadmapConfirm::ClearStorageBaselines {
                            count: baseline_cnt,
                        });
                    cx.notify();
                }))
                .child(i18n::btn_clear_baselines(loc))
        });

        let rec_lbl = i18n::btn_record_baseline(loc, st.recording);
        let rec_btn = primary_btn("trend-record-baseline", rec_lbl, 12.0, 6.0, p)
            .on_click(cx.listener(|this, _, _, cx| this.trigger_record_storage_baseline(cx)));

        let pills = has_any.then(|| {
            let items = st
                .baselines
                .iter()
                .take(MAX_PILL_BASELINES)
                .enumerate()
                .map(|(i, b)| {
                    let active = sel_id == Some(b.id.as_str());
                    let bid = b.id.clone();
                    div()
                        .id(("trend-baseline-pill", i))
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(if active {
                            p.accent_soft
                        } else {
                            p.surface_elevated
                        })
                        .border_1()
                        .border_color(if active { p.accent } else { p.border })
                        .text_size(px(11.0))
                        .text_color(if active { p.accent_text } else { p.text_muted })
                        .hover(|s| if active { s } else { s.bg(p.surface_hover) })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.roadmap.storage_trend.selected_baseline_id = Some(bid.clone());
                            cx.notify();
                        }))
                        .child(b.timestamp_label.clone())
                });
            hstack(6.0)
                .flex_wrap()
                .child(txt(i18n::baseline_picker_label(loc), 11.0, p.text_subtle))
                .children(items)
        });

        padded_card(p, 10.0)
            .child(
                hstack(12.0).justify_between().child(title_col).child(
                    hstack(8.0)
                        .flex_shrink_0()
                        .when_some(clear_btn, |d, el| d.child(el))
                        .child(rec_btn),
                ),
            )
            .when_some(pills, |d, el| d.child(el))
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
        let btn_lbl = i18n::btn_record_first(loc, loading);
        card(p)
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(28.0))
            .gap(px(10.0))
            .child(semi(heading, 15.0, p.text))
            .when(!loading, |d| {
                d.child(
                    txt(i18n::empty_desc(loc), 12.0, p.text_muted)
                        .max_w(px(460.0))
                        .text_center(),
                )
                .child(
                    primary_btn("trend-record-first-baseline", btn_lbl, 16.0, 8.0, p)
                        .mt(px(4.0))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.trigger_record_storage_baseline(cx)),
                        ),
                )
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
                let ratio = (d.total_delta_bytes.max(0) as f32 / max_g).clamp(0.05, 1.0);
                self.render_delta_row("trend-grow", i, d, Some(ratio), cx)
            });
        let grow_cnt = i18n::count_items(loc, diff.growing_apps.len());
        let growing_card = padded_card(p, 10.0)
            .child(
                hstack(8.0)
                    .justify_between()
                    .child(semi(i18n::growing_section_title(loc), 14.0, p.text))
                    .child(badge(grow_cnt, p.warning_soft, p.warning)),
            )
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
            let cnt = i18n::count_items(loc, diff.shrinking_apps.len());
            padded_card(p, 8.0)
                .child(
                    hstack(8.0)
                        .justify_between()
                        .child(semi(i18n::shrinking_section_title(loc), 14.0, p.text))
                        .child(badge(cnt, p.success_soft, p.success)),
                )
                .children(rows)
        });

        let changes_card = (!diff.added_apps.is_empty() || !diff.removed_apps.is_empty())
            .then(|| self.render_changes_card(&diff.added_apps, &diff.removed_apps, loc, p, cx));

        div()
            .id("storage-trend-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(12.0))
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
        let loc = current_locale();
        let p = self.p();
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
        let app_id = find_app_id(&self.apps, &delta.bundle_id, &delta.name);
        let header = hstack(10.0)
            .justify_between()
            .child(
                hstack(8.0)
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
                    }),
            )
            .child(
                hstack(8.0)
                    .flex_shrink_0()
                    .child(txt(split, 11.0, p.text_muted))
                    .child(badge(format_signed_bytes(delta.total_delta_bytes), bg, fg)),
            );

        let row = div()
            .id((prefix, idx))
            .px(px(10.0))
            .py(px(if grow_ratio.is_some() { 10.0 } else { 8.0 }))
            .rounded(px(9.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(header)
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
        let wrap_sec = |title: String, items: Vec<AnyElement>| {
            vstack(6.0)
                .child(txt(title, 11.0, p.text_subtle))
                .child(div().flex().flex_wrap().gap(px(6.0)).children(items))
        };
        let added_sec = (!added.is_empty()).then(|| {
            let chips = added
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let lbl = format!("+ {} · {}", a.name, format_size(a.total_bytes()));
                    let id = find_app_id(&self.apps, &a.bundle_id, &a.name);
                    let chip = badge(lbl, p.accent_soft, p.accent_text)
                        .id(("trend-added-chip", i))
                        .border_1()
                        .border_color(p.border);
                    bind_focus_app(chip, id, p, cx).into_any_element()
                })
                .collect();
            wrap_sec(i18n::added_group_label(loc, added.len()), chips)
        });
        let removed_sec = (!removed.is_empty()).then(|| {
            let chips = removed
                .iter()
                .map(|a| {
                    let lbl = format!("- {} · {}", a.name, format_size(a.total_bytes()));
                    badge(lbl, p.danger_soft, p.danger).into_any_element()
                })
                .collect();
            wrap_sec(i18n::removed_group_label(loc, removed.len()), chips)
        });
        padded_card(p, 10.0)
            .child(semi(i18n::added_removed_section_title(loc), 14.0, p.text))
            .when_some(added_sec, |d, el| d.child(el))
            .when_some(removed_sec, |d, el| d.child(el))
    }
}
