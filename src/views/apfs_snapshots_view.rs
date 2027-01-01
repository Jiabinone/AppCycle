use appcycle_core::HistoryKind;
use appcycle_core::apfs_snapshots::{
    ApfsSnapshot, ApfsSnapshotsReport, create_local_apfs_snapshot, delete_local_apfs_snapshot,
    export_apfs_snapshots_json, format_apfs_snapshots_markdown, list_local_apfs_snapshots,
    thin_local_apfs_snapshots,
};
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::{root_volume_space, shorten_home};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Rgba, Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, apfs_snapshots as i18n, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};
use crate::views::roadmap_state::PendingRoadmapConfirm;

#[path = "apfs_snapshots_view/retention_ui.rs"]
mod retention_ui;

fn snapshot_metrics(
    report: Option<&ApfsSnapshotsReport>,
    loc: Locale,
) -> (String, String, String) {
    let Some(report) = report else {
        return ("—".into(), "—".into(), "—".into());
    };
    let available = report.available_space_text(loc);
    if !report.has_snapshot_list() {
        let unknown = pick_for(loc, "未知", "Unavailable");
        return (available, unknown.into(), unknown.into());
    }
    let count = i18n::metric_count_value(loc, report.snapshots.len());
    let latest = report
        .snapshots
        .first()
        .map(|s| s.display_time.clone())
        .unwrap_or_else(|| i18n::metric_none(loc).to_string());
    (available, count, latest)
}

impl AppCycleView {
    pub(crate) fn trigger_apfs_snapshots_scan(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.apfs_snapshots.loading || self.roadmap.apfs_snapshots.busy {
            return;
        }
        retention_ui::clear_confirmation();
        self.roadmap.apfs_snapshots.loading = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (report, vol_space) = cx
                .background_executor()
                .spawn(async move { (list_local_apfs_snapshots(), root_volume_space()) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.apfs_snapshots.loading = false;
                view.roadmap.apfs_snapshots.scanned_once = true;
                view.roadmap.apfs_snapshots.report = Some(report);
                view.volume_space = vol_space;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn execute_apfs_create(&mut self, cx: &mut Context<Self>) {
        self.run_apfs_mutation(
            create_local_apfs_snapshot,
            |loc, msg| {
                (
                    HistoryKind::Config,
                    i18n::history_create_title(loc).into(),
                    msg.to_string(),
                    None,
                )
            },
            cx,
        );
    }

    pub(crate) fn execute_apfs_thin(&mut self, gb: u64, cx: &mut Context<Self>) {
        self.run_apfs_mutation(
            move || thin_local_apfs_snapshots(gb),
            move |loc, _| {
                (
                    HistoryKind::Clean,
                    i18n::history_thin_title(loc).into(),
                    i18n::history_thin_detail(loc, gb),
                    Some(i18n::history_thin_meta(loc, gb)),
                )
            },
            cx,
        );
    }

    pub(crate) fn execute_apfs_delete(&mut self, date_token: String, cx: &mut Context<Self>) {
        let token_bg = date_token.clone();
        self.run_apfs_mutation(
            move || delete_local_apfs_snapshot(&token_bg),
            move |loc, _| {
                (
                    HistoryKind::Clean,
                    i18n::history_delete_title(loc).into(),
                    date_token.clone(),
                    None,
                )
            },
            cx,
        );
    }

    fn run_apfs_mutation<F, H>(&mut self, op: F, history_entry: H, cx: &mut Context<Self>)
    where
        F: FnOnce() -> Result<String, String> + Send + 'static,
        H: FnOnce(Locale, &str) -> (HistoryKind, String, String, Option<String>) + 'static,
    {
        if self.roadmap.apfs_snapshots.busy || self.roadmap.apfs_snapshots.loading {
            return;
        }
        retention_ui::clear_confirmation();
        self.roadmap.apfs_snapshots.busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (res, report, vol_space) = cx
                .background_executor()
                .spawn(async move { (op(), list_local_apfs_snapshots(), root_volume_space()) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.apfs_snapshots.busy = false;
                view.roadmap.apfs_snapshots.scanned_once = true;
                view.roadmap.apfs_snapshots.report = Some(report);
                view.volume_space = vol_space;
                match res {
                    Ok(msg) => {
                        let (kind, title, detail, meta) = history_entry(loc, &msg);
                        view.push_history(kind, title, detail, meta);
                        view.set_toast(msg, cx);
                    }
                    Err(err) => view.set_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_apfs_snapshots_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let st = &self.roadmap.apfs_snapshots;
        let report = st.report.as_ref();
        let listed = report.filter(|r| r.has_snapshot_list());
        let snapshots = listed.map(|r| r.snapshots.as_slice()).unwrap_or(&[]);

        let can_refresh = !st.busy && !st.loading;
        let can_thin = can_refresh && !snapshots.is_empty();
        let can_export = report.is_some();

        let warning_banner = report.and_then(|r| {
            if r.has_snapshot_list() {
                return None;
            }
            let message = r
                .error
                .clone()
                .filter(|message| !message.trim().is_empty())
                .unwrap_or_else(|| i18n::unavailable_fallback(loc).to_string());
            Some(render_warning_banner(p, loc, message))
        });

        let busy_notice = st.busy.then(|| {
            div()
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(10.0))
                .bg(p.accent_soft)
                .border_1()
                .border_color(p.accent)
                .text_size(px(12.0))
                .text_color(p.accent_text)
                .child(i18n::busy_banner(loc))
        });

        let hero_card = self.render_apfs_hero_card(
            p,
            loc,
            snapshot_metrics(report, loc),
            (can_refresh, can_thin, can_export, st.loading, st.busy),
            cx,
        );
        let retention_card = if let Some(report) = listed
            && !snapshots.is_empty()
        {
            let disabled = !can_refresh || self.roadmap.pending_confirm.is_some();
            Some(self.render_apfs_retention_card(p, loc, report, disabled, cx))
        } else {
            retention_ui::clear_confirmation();
            None
        };
        // 确认阶段将剩余空间留给具体日期，避免把下方列表压到只剩标题。
        let list_card = (!retention_ui::reviewing_dates() && (st.loading || listed.is_some()))
            .then(|| self.render_apfs_list_card(p, loc, st.loading, st.busy, snapshots, cx));

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(hero_card)
            .children(warning_banner)
            .children(busy_notice)
            .children(retention_card)
            .children(list_card)
    }

    fn render_apfs_hero_card(
        &self,
        p: Palette,
        loc: Locale,
        metrics: (String, String, String),
        flags: (bool, bool, bool, bool, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (avail_text, count_text, latest_text) = metrics;
        let (can_refresh, can_thin, can_export, loading, busy) = flags;

        let btn_create = action_btn(
            "btn-apfs-create",
            i18n::btn_create(loc, busy),
            can_refresh,
            (p.accent, p.accent, rgb(0xffffff)),
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.roadmap.apfs_snapshots.busy && !this.roadmap.apfs_snapshots.loading {
                this.execute_apfs_create(cx);
            }
        }));

        let btn_refresh = action_btn(
            "btn-apfs-refresh",
            i18n::btn_refresh(loc, loading),
            can_refresh,
            (p.surface_elevated, p.border_strong, p.text),
            p,
        )
        .when(can_refresh, |el| el.hover(|s| s.bg(p.surface_hover)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.roadmap.apfs_snapshots.busy {
                this.trigger_apfs_snapshots_scan(cx);
            }
        }));

        let thin_buttons = [
            (
                "btn-apfs-thin-10",
                10u64,
                i18n::btn_thin_10(loc, busy),
                (p.accent_soft, p.accent, p.accent_text),
            ),
            (
                "btn-apfs-thin-30",
                30u64,
                i18n::btn_thin_30(loc, busy),
                (p.warning_soft, p.warning, p.warning),
            ),
        ]
        .into_iter()
        .map(|(id, gb, label, colors)| {
            action_btn(id, label, can_thin, colors, p).on_click(cx.listener(
                move |this, _, _, cx| {
                    let has_snaps = this
                        .roadmap
                        .apfs_snapshots
                        .report
                        .as_ref()
                        .is_some_and(|r| r.has_snapshot_list() && !r.snapshots.is_empty());
                    if !this.roadmap.apfs_snapshots.busy
                        && !this.roadmap.apfs_snapshots.loading
                        && has_snaps
                    {
                        retention_ui::clear_confirmation();
                        this.roadmap.pending_confirm = Some(PendingRoadmapConfirm::ApfsThin { gb });
                        cx.notify();
                    }
                },
            ))
        });

        let btn_copy_md = action_btn(
            "btn-apfs-copy-md",
            i18n::btn_copy_markdown(loc),
            can_export,
            (p.surface_elevated, p.border_strong, p.text),
            p,
        )
        .when(can_export, |el| el.hover(|s| s.bg(p.surface_hover)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(report) = this.roadmap.apfs_snapshots.report.clone() {
                let cur_loc = current_locale();
                let md = format_apfs_snapshots_markdown(&report, cur_loc);
                match copy_text_to_clipboard(&md) {
                    Ok(()) => this.set_toast(i18n::toast_copied_markdown(cur_loc), cx),
                    Err(err) => this.set_toast(err, cx),
                }
            }
        }));

        let btn_export_json = action_btn(
            "btn-apfs-export-json",
            i18n::btn_export_json(loc),
            can_export,
            (p.surface_elevated, p.border_strong, p.text),
            p,
        )
        .when(can_export, |el| el.hover(|s| s.bg(p.surface_hover)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(report) = this.roadmap.apfs_snapshots.report.clone() {
                cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move { export_apfs_snapshots_json(&report) })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        let cur_loc = current_locale();
                        match res {
                            Ok(path) => {
                                let display_path = shorten_home(&path);
                                view.push_history(
                                    HistoryKind::Config,
                                    i18n::history_export_title(cur_loc).into(),
                                    display_path.clone(),
                                    None,
                                );
                                view.set_toast(
                                    i18n::toast_exported_json(cur_loc, &display_path),
                                    cx,
                                );
                            }
                            Err(err) => view.set_toast(err, cx),
                        }
                    });
                })
                .detach();
            }
        }));

        let header = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::hero_title(loc)),
                    )
                    .child(badge(i18n::hero_badge_safe(loc), p.success_soft, p.success)),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(p.text_muted)
                    .child(i18n::hero_desc(loc)),
            );

        let tiles = div().flex().gap(px(10.0)).children(
            [
                (i18n::metric_available_space(loc), avail_text, p.accent_text),
                (i18n::metric_snapshot_count(loc), count_text, p.text),
                (i18n::metric_latest_snapshot(loc), latest_text, p.text),
            ]
            .into_iter()
            .map(|(lbl, val, col)| metric_tile(p, lbl, val, col)),
        );

        let toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(btn_create)
            .child(btn_refresh)
            .children(thin_buttons)
            .child(btn_copy_md)
            .child(btn_export_json);

        card(p)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(header)
            .child(tiles)
            .child(toolbar)
            .into_any_element()
    }

    fn render_apfs_list_card(
        &self,
        p: Palette,
        loc: Locale,
        loading: bool,
        busy: bool,
        snapshots: &[ApfsSnapshot],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body: Vec<AnyElement> = if loading {
            vec![
                div()
                    .py(px(36.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(p.text_muted)
                    .child(i18n::loading_state(loc))
                    .into_any_element(),
            ]
        } else if snapshots.is_empty() {
            vec![
                div()
                    .py(px(36.0))
                    .px(px(16.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child(i18n::empty_title(loc)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(i18n::empty_desc(loc)),
                    )
                    .into_any_element(),
            ]
        } else {
            snapshots
                .iter()
                .enumerate()
                .map(|(i, snap)| self.render_snapshot_row(p, loc, i, snap, busy, cx))
                .collect()
        };

        card(p)
            .flex_1()
            .min_h(px(0.0))
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::list_header_title(loc)),
                    )
                    .when(!loading, |d| {
                        d.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child(i18n::list_header_hint(loc, snapshots.len())),
                        )
                    }),
            )
            .child(
                div()
                    .id("apfs-snapshots-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(body),
            )
            .into_any_element()
    }

    fn render_snapshot_row(
        &self,
        p: Palette,
        loc: Locale,
        index: usize,
        snap: &ApfsSnapshot,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (src_bg, src_fg) = if snap.source == "Time Machine" {
            (p.accent_soft, p.accent_text)
        } else {
            (p.surface_elevated, p.text_muted)
        };
        let token = snap.date_token.clone();
        let display_time = snap.display_time.clone();

        let left = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(badge(i18n::source_label(loc, &snap.source), src_bg, src_fg))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(snap.display_time.clone()),
                    )
                    .when(!snap.age_label.is_empty(), |d| {
                        d.child(badge(snap.age_label.clone(), p.surface, p.text_muted))
                    })
                    .child(badge(snap.volume.clone(), p.surface, p.text_muted)),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .font_family("Menlo")
                    .text_color(p.text_subtle)
                    .overflow_hidden()
                    .child(snap.id.clone()),
            );

        let delete_btn = action_btn(
            ("btn-apfs-delete", index),
            i18n::btn_delete(loc),
            !busy,
            (p.danger_soft, p.danger, p.danger),
            p,
        )
        .flex_shrink_0()
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.roadmap.apfs_snapshots.busy && !this.roadmap.apfs_snapshots.loading {
                retention_ui::clear_confirmation();
                this.roadmap.pending_confirm = Some(PendingRoadmapConfirm::ApfsDelete {
                    date_token: token.clone(),
                    display_time: display_time.clone(),
                });
                cx.notify();
            }
        }));

        div()
            .id(("apfs-snap-row", index))
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(9.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(left)
            .child(delete_btn)
            .into_any_element()
    }
}

fn action_btn(
    id: impl Into<ElementId>,
    label: &'static str,
    enabled: bool,
    colors: (Rgba, Rgba, Rgba),
    p: Palette,
) -> Stateful<gpui::Div> {
    let (active_bg, active_border, active_fg) = colors;
    div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(if enabled {
            active_bg
        } else {
            p.surface_elevated
        })
        .border_1()
        .border_color(if enabled { active_border } else { p.border })
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if enabled { active_fg } else { p.text_subtle })
        .when(enabled, |el| el.cursor_pointer())
        .child(label)
}

fn metric_tile(p: Palette, label: &'static str, value: String, value_color: Rgba) -> gpui::Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(9.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(11.0))
                .text_color(p.text_muted)
                .child(label),
        )
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(value_color)
                .overflow_hidden()
                .child(value),
        )
}

fn render_warning_banner(p: Palette, loc: Locale, message: String) -> gpui::Div {
    div()
        .px(px(14.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .bg(p.warning_soft)
        .border_1()
        .border_color(p.warning)
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.warning)
                .child(i18n::unavailable_title(loc)),
        )
        .child(div().text_size(px(12.0)).text_color(p.text).child(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_tiles_distinguish_initial_empty_unavailable_and_full_states() {
        let loc = Locale::En;
        let initial = snapshot_metrics(None, loc);
        assert_eq!([initial.0, initial.1, initial.2], ["—", "—", "—"]);
        let mut report = ApfsSnapshotsReport {
            available: true,
            volume_total_bytes: 1024,
            ..Default::default()
        };
        let empty = snapshot_metrics(Some(&report), loc);
        assert_eq!([empty.0, empty.1, empty.2], ["0 B", "0 snapshots", "None"]);
        report.error = Some("failed".into());
        let (avail, count, recent) = snapshot_metrics(Some(&report), loc);
        assert_eq!(avail, "0 B");
        assert_eq!(count, "Unavailable");
        assert_eq!(recent, "Unavailable");
        report.volume_total_bytes = 0;
        let zh = snapshot_metrics(Some(&report), Locale::ZhHans);
        assert_eq!([zh.0, zh.1, zh.2], ["未知", "未知", "未知"]);
    }
}
