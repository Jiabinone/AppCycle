use std::path::Path;

use appcycle_core::format_size;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::slimmer::batch::{BatchSlimStatus, BatchSlimSummary, UniversalSlimCandidate};
use appcycle_core::slimmer::inspect::filter_and_sort_slim_candidates;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Rgba, SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use super::actions::{candidate_block_label, is_candidate_selectable};
use super::inspect_drawer::{
    current_slim_filter, current_slim_sort, drawer_chip_btn, empty_filter_message,
    is_inspect_expanded, is_inspect_loading, is_quitting_app,
};
use crate::app_view::AppCycleView;
use crate::i18n::{Locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card, checkbox, progress_bar};

impl AppCycleView {
    pub(super) fn render_slim_list_card(
        &self,
        p: Palette,
        loc: Locale,
        is_arm64: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let st = &self.roadmap.universal_slim;
        let active_filter = current_slim_filter();
        let active_sort = current_slim_sort();
        let visible = st
            .report
            .as_ref()
            .map(|r| {
                filter_and_sort_slim_candidates(&r.candidates, active_filter, active_sort, is_arm64)
            })
            .unwrap_or_default();

        let body: Vec<AnyElement> = if st.scanning {
            vec![
                div()
                    .py(px(36.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(p.text_muted)
                    .child(pick_for(
                        loc,
                        "正在扫描已安装应用的 Mach-O Universal 二进制…",
                        "Scanning installed apps for Universal Mach-O binaries…",
                    ))
                    .into_any_element(),
            ]
        } else if visible.is_empty() {
            let empty_msg = empty_filter_message(
                active_filter,
                st.report.as_ref().is_some_and(|r| !r.candidates.is_empty()),
                loc,
            );
            vec![
                div()
                    .py(px(36.0))
                    .px(px(16.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(p.text_muted)
                    .child(empty_msg)
                    .into_any_element(),
            ]
        } else {
            visible
                .into_iter()
                .enumerate()
                .map(|(idx, cand)| self.render_slim_candidate_row(idx, cand, is_arm64, p, loc, cx))
                .collect()
        };

        let filter_sort_bar =
            self.render_slim_filter_sort_bar(st.report.as_ref(), is_arm64, p, loc, cx);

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
                            .child(pick_for(loc, "候选应用列表", "Candidate Apps")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(pick_for(
                                loc,
                                "仅展示预计可释放 >= 1 MB 的 Universal 应用",
                                "Showing Universal apps >= 1 MB est. reclaimable",
                            )),
                    ),
            )
            .child(filter_sort_bar)
            .child(
                div()
                    .id("universal-slim-scroll")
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

    fn render_slim_candidate_row(
        &self,
        idx: usize,
        cand: &UniversalSlimCandidate,
        is_arm64: bool,
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let st = &self.roadmap.universal_slim;
        let selectable = is_candidate_selectable(cand, is_arm64) && !st.running;
        let checked = selectable && st.selected_paths.contains(&cand.app_path);
        let block_badge = candidate_block_label(cand, is_arm64, loc);
        let path_key = cand.app_path.clone();
        let short_path = shorten_home(Path::new(&cand.app_path));
        let bin_badge = match loc {
            Locale::ZhHans => format!("{} 个 Fat 二进制", cand.binary_count),
            Locale::En => format!("{} Fat", cand.binary_count),
        };

        let left_meta = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if selectable { p.text } else { p.text_muted })
                            .truncate()
                            .child(cand.app_name.clone()),
                    )
                    .when(!cand.version.is_empty(), |d| {
                        d.child(badge(format!("v{}", cand.version), p.track, p.text_muted))
                    })
                    .child(badge(bin_badge, p.accent_soft, p.accent_text))
                    .children(block_badge.map(|r| badge(r, p.warning_soft, p.warning))),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.text_subtle)
                    .truncate()
                    .child(short_path),
            );

        let expanded = is_inspect_expanded(&cand.app_path);
        let loading_inspect = is_inspect_loading(&cand.app_path);
        let quitting = is_quitting_app(&cand.app_path);
        let can_quit = cand.running && cand.blocked_reason.is_none();

        let inspect_path = cand.app_path.clone();
        let inspect_lbl = if loading_inspect {
            pick_for(loc, "解析中…", "Inspecting…")
        } else if expanded {
            pick_for(loc, "收起明细", "Hide")
        } else {
            pick_for(loc, "明细", "Inspect")
        };
        let inspect_btn = drawer_chip_btn(
            SharedString::from(format!("uslim-row-inspect-{}", idx)),
            inspect_lbl,
            true,
            expanded,
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.trigger_inspect_slim_app(inspect_path.clone(), cx);
        }));

        let quit_btn = can_quit.then(|| {
            let quit_path = cand.app_path.clone();
            let quit_bid = cand.bundle_id.clone();
            let quit_name = cand.app_name.clone();
            let quit_lbl = if quitting {
                pick_for(loc, "退出中…", "Quitting…")
            } else {
                pick_for(loc, "优雅退出", "Quit")
            };
            drawer_chip_btn(
                SharedString::from(format!("uslim-row-quit-{}", idx)),
                quit_lbl,
                !quitting && !st.running,
                false,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.trigger_quit_running_slim_app(
                    quit_path.clone(),
                    quit_bid.clone(),
                    quit_name.clone(),
                    cx,
                );
            }))
        });

        let right_size = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(2.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if selectable { p.success } else { p.text_subtle })
                    .child(format!("-{}", format_size(cand.estimated_reclaim_bytes))),
            )
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(p.text_subtle)
                    .child(format_size(cand.total_universal_bytes)),
            );

        let row_card = div()
            .id(("uslim-row", idx))
            .px(px(12.0))
            .py(px(9.0))
            .rounded(px(9.0))
            .bg(if checked {
                p.surface_selected
            } else {
                p.surface_elevated
            })
            .border_1()
            .border_color(if checked || expanded {
                p.border_strong
            } else {
                p.border
            })
            .when(selectable, |d| {
                d.cursor_pointer()
                    .hover(|s| s.bg(p.surface_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.roadmap.universal_slim.selected_paths.remove(&path_key) {
                            this.roadmap
                                .universal_slim
                                .selected_paths
                                .insert(path_key.clone());
                        }
                        this.roadmap.universal_slim.confirm_armed = false;
                        cx.notify();
                    }))
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(checkbox(checked, p))
                    .child(left_meta),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .children(quit_btn)
                    .child(inspect_btn),
            )
            .child(right_size);

        if expanded {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(row_card)
                .child(self.render_slim_inspect_drawer(cand, p, loc, cx))
                .into_any_element()
        } else {
            row_card.into_any_element()
        }
    }
}

pub(super) fn render_progress_banner(
    cur: usize,
    total: usize,
    name: &str,
    p: Palette,
    loc: Locale,
) -> Stateful<gpui::Div> {
    let ratio = if total == 0 {
        0.0
    } else {
        (cur as f32 / total as f32).clamp(0.0, 1.0)
    };
    card(p)
        .id("uslim-progress-banner")
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(match loc {
                            Locale::ZhHans => format!("正在瘦身 ({cur}/{total})：{name}"),
                            Locale::En => format!("Thinning ({cur}/{total}): {name}"),
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_subtle)
                        .child(pick_for(
                            loc,
                            "正在备份、瘦身并重签…",
                            "Backing up, thinning & re-signing…",
                        )),
                ),
        )
        .child(progress_bar(ratio, p.accent, p, 6.0))
}

pub(super) fn render_last_summary_banner(
    sum: &BatchSlimSummary,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let (bg, border, fg) = if sum.failed > 0 {
        (p.warning_soft, p.warning, p.warning)
    } else {
        (p.success_soft, p.success, p.success)
    };
    let size_str = format_size(sum.reclaimed_bytes);
    let headline = match loc {
        Locale::ZhHans => format!(
            "上次批量瘦身：成功 {} · 跳过 {} · 失败 {} · 实测释放 {}",
            sum.succeeded, sum.skipped, sum.failed, size_str
        ),
        Locale::En => format!(
            "Last batch run: {} succeeded · {} skipped · {} failed · reclaimed {}",
            sum.succeeded, sum.skipped, sum.failed, size_str
        ),
    };
    let first_err = sum
        .outcomes
        .iter()
        .find(|o| o.status == BatchSlimStatus::Failed)
        .map(|o| format!("{}: {}", o.app_name, o.message));

    div()
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(10.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(headline),
                )
                .children(first_err.map(|err| {
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .truncate()
                        .child(err)
                })),
        )
        .child(
            div()
                .id("btn-uslim-dismiss-summary")
                .cursor_pointer()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .text_size(px(12.0))
                .text_color(p.text_muted)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.roadmap.universal_slim.last_summary = None;
                    cx.notify();
                }))
                .child("×"),
        )
        .into_any_element()
}

pub(super) fn action_btn(
    id: impl Into<ElementId>,
    label: String,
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
        .whitespace_nowrap()
        .when(enabled, |el| el.cursor_pointer())
        .child(label)
}

pub(super) fn metric_tile(
    p: Palette,
    label: &'static str,
    value: String,
    value_color: Rgba,
) -> gpui::Div {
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
