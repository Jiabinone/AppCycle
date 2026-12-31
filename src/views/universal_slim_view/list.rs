use std::path::Path;

use appcycle_core::format_size;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::slimmer::batch::{BatchSlimStatus, BatchSlimSummary, UniversalSlimCandidate};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Rgba, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use super::actions::{candidate_block_label, is_candidate_selectable, visible_candidates};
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
        let visible = st
            .report
            .as_ref()
            .map(|r| visible_candidates(r, st.only_eligible, is_arm64))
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
            let empty_msg = if st.report.as_ref().is_some_and(|r| !r.candidates.is_empty()) {
                pick_for(
                    loc,
                    "当前筛选条件下暂无可瘦身应用，可关闭「仅看可瘦身」查看受限项。",
                    "No eligible apps under the current filter. Turn off Eligible Only to view running or blocked items.",
                )
            } else {
                pick_for(
                    loc,
                    "未发现预计可释放 >= 1 MB 的 Universal (arm64 + x86_64) 应用。",
                    "No Universal (arm64 + x86_64) apps found with >= 1 MB reclaimable.",
                )
            };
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
                                "按预计可释放空间降序排列（仅展示 >= 1 MB）",
                                "Sorted by estimated reclaimable space (>= 1 MB)",
                            )),
                    ),
            )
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

        div()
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
            .border_color(if checked { p.border_strong } else { p.border })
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
            .gap(px(12.0))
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
            .child(right_size)
            .into_any_element()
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
