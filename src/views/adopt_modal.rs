use appcycle_core::AppEntry;
use appcycle_core::adopt::AdoptCandidate;
use appcycle_core::adopt::plan::{matches_adopt_filter, summarize_adopt_candidates};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, AppFilter};
use crate::i18n::{batch_progress, brew as i18n, current_locale, item_progress, pick_for};
use crate::ui::{badge, card, checkbox, progress_bar};

#[path = "adopt_modal/plan_ui.rs"]
mod plan_ui;

pub(crate) fn reset_adopt_strategy_filter() {
    plan_ui::reset_adopt_strategy_filter();
}

#[cfg(test)]
pub(crate) fn current_adopt_strategy_filter_for_test()
-> appcycle_core::adopt::plan::AdoptStrategyFilter {
    plan_ui::current_adopt_strategy_filter()
}

#[cfg(test)]
pub(crate) fn set_adopt_strategy_filter_for_test(
    filter: appcycle_core::adopt::plan::AdoptStrategyFilter,
) {
    plan_ui::set_adopt_strategy_filter(filter);
}

#[cfg(test)]
pub(crate) fn lock_adopt_strategy_filter_for_test() -> std::sync::MutexGuard<'static, ()> {
    plan_ui::lock_adopt_strategy_filter_for_test()
}

impl AppCycleView {
    /// 应用详情页底部操作栏中的「接管到 Homebrew」入口按钮（或进度状态胶囊）。
    pub(crate) fn render_detail_adopt_button(
        &self,
        app_id: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.p();
        let loc = current_locale();
        if let Some((ratio, _)) = self.adopt.active.get(&app_id) {
            let pct = (*ratio * 100.0).round() as u32;
            return Some(
                div()
                    .flex_shrink_0()
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(p.accent_soft)
                    .border_1()
                    .border_color(p.accent)
                    .text_size(px(11.0))
                    .text_color(p.accent_text)
                    .child(i18n::adopt_in_progress_pct(loc, pct))
                    .into_any_element(),
            );
        }
        let cand = self.adopt.candidates.get(&app_id)?;
        let label = i18n::btn_adopt_to_brew(loc, &cand.token);
        Some(
            div()
                .id("btn-adopt-homebrew")
                .flex_shrink_0()
                .cursor_pointer()
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(p.accent_soft)
                .border_1()
                .border_color(p.accent)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.accent_text)
                .hover(|s| s.opacity(0.9))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.adopt.modal_app_id = Some(app_id);
                    cx.notify();
                }))
                .child(label)
                .into_any_element(),
        )
    }

    /// 应用详情页底部实时接管进度条（仅当该应用正在接管时显示）。
    pub(crate) fn render_detail_adopt_progress(&self, app_id: usize) -> Option<AnyElement> {
        let (ratio, msg) = self.adopt.active.get(&app_id)?;
        let p = self.p();
        let progress = item_progress(current_locale(), *ratio);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(11.0))
                        .child(div().text_color(p.accent_text).child(msg.clone()))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(p.text_muted)
                                .child(progress),
                        ),
                )
                .child(progress_bar(*ratio, p.accent, p, 4.0))
                .into_any_element(),
        )
    }

    /// 「全部应用」页在「可接管」筛选或批量接管进行时展示的顶部引导/进度横幅。
    pub(crate) fn render_adopt_page_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.p();
        let loc = current_locale();
        if let Some((_, _, ratio, label)) = self.adopt.batch_progress.clone() {
            let progress = batch_progress(loc, ratio);
            let stopping = self.adopt.batch_cancel_requested;
            return Some(
                card(p)
                    .p(px(12.0))
                    .border_color(if stopping { p.warning } else { p.accent })
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .w(px(7.0))
                                            .h(px(7.0))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(if stopping { p.warning } else { p.accent }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .overflow_hidden()
                                            .child(label),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent_text)
                                            .child(progress),
                                    )
                                    .child(
                                        div()
                                            .id("btn-stop-batch-adopt")
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(if stopping {
                                                p.warning_soft
                                            } else {
                                                p.surface_elevated
                                            })
                                            .border_1()
                                            .border_color(if stopping {
                                                p.warning
                                            } else {
                                                p.border_strong
                                            })
                                            .text_size(px(11.0))
                                            .text_color(if stopping {
                                                p.warning
                                            } else {
                                                p.text_muted
                                            })
                                            .hover(|s| s.border_color(p.warning))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.request_cancel_batch_adopt(cx);
                                            }))
                                            .child(i18n::btn_stop_queue(loc, stopping)),
                                    ),
                            ),
                    )
                    .child(progress_bar(ratio, p.accent, p, 5.0))
                    .into_any_element(),
            );
        }
        if self.app_filter != AppFilter::Adoptable || self.adopt.candidates.is_empty() {
            return None;
        }
        let total = self.adopt.candidates.len();
        let safe_cnt = self
            .adopt
            .candidates
            .values()
            .filter(|c| !c.is_downgrade)
            .count();
        Some(
            card(p)
                .px(px(14.0))
                .py(px(10.0))
                .border_color(p.accent)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .child(i18n::adopt_banner_title(loc, total)),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child(i18n::adopt_banner_subtitle(loc, safe_cnt)),
                        ),
                )
                .child(
                    div()
                        .id("btn-open-batch-adopt")
                        .flex_shrink_0()
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(p.accent)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(0xffffff))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_batch_adopt_modal(cx);
                        }))
                        .child(pick_for(loc, "批量接管到 Homebrew", "Batch Adopt")),
                )
                .into_any_element(),
        )
    }

    /// 渲染单应用接管确认弹窗或批量接管确认弹窗。
    pub(crate) fn render_adopt_modals(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(app_id) = self.adopt.modal_app_id
            && let Some(app) = self.apps.iter().find(|a| a.id == app_id)
            && let Some(cand) = self.adopt.candidates.get(&app_id)
        {
            return Some(
                self.render_single_adopt_modal(app, cand, cx)
                    .into_any_element(),
            );
        }
        if self.adopt.batch_modal_open {
            return Some(self.render_batch_adopt_modal(cx).into_any_element());
        }
        None
    }

    fn render_single_adopt_modal(
        &self,
        app: &AppEntry,
        cand: &AdoptCandidate,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let app_id = app.id;
        div()
            .id("adopt-modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.adopt.modal_app_id = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("adopt-modal-card")
                    .occlude()
                    .w(px(460.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if cand.is_downgrade {
                        p.warning
                    } else {
                        p.border_strong
                    })
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::adopt_single_title(loc, &app.name)),
                    )
                    .child(
                        div()
                            .p(px(11.0))
                            .rounded(px(9.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .text_size(px(11.0))
                            .child(
                                div()
                                    .text_color(p.text)
                                    .child(i18n::adopt_local_path(loc, &app.path, &app.version)),
                            )
                            .child(div().text_color(p.accent_text).child(
                                i18n::adopt_target_cask(loc, &cand.token, &cand.cask_version),
                            ))
                            .when_some(cand.homepage.clone(), |d, hp| {
                                d.child(
                                    div()
                                        .text_color(p.text_subtle)
                                        .overflow_hidden()
                                        .child(i18n::adopt_homepage(loc, &hp)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(if cand.is_downgrade {
                                p.warning_soft
                            } else {
                                p.accent_soft
                            })
                            .border_1()
                            .border_color(if cand.is_downgrade {
                                p.warning
                            } else {
                                p.accent
                            })
                            .text_size(px(11.0))
                            .text_color(if cand.is_downgrade {
                                p.warning
                            } else {
                                p.accent_text
                            })
                            .child(cand.strategy_summary()),
                    )
                    .when(app.running, |d| {
                        d.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.warning)
                                .child(pick_for(
                                    loc,
                                    "检测到应用正在运行，接管前会自动尝试优雅退出。",
                                    "App is currently running and will be quit gracefully before adoption.",
                                )),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("adopt-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adopt.modal_app_id = None;
                                        cx.notify();
                                    }))
                                    .child(pick_for(loc, "取消", "Cancel")),
                            )
                            .child(
                                div()
                                    .id("adopt-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if cand.is_downgrade {
                                        p.warning
                                    } else {
                                        p.accent
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.start_adopt_single(app_id, cx);
                                    }))
                                    .child(i18n::btn_adopt_confirm(
                                        loc,
                                        cand.is_downgrade,
                                        cand.is_same_version,
                                    )),
                            ),
                    ),
            )
    }

    fn render_batch_adopt_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let rows = self.sorted_adopt_rows();
        let summary = summarize_adopt_candidates(&rows);
        let active_filter = plan_ui::current_adopt_strategy_filter();
        let visible_rows: Vec<(&AppEntry, &AdoptCandidate)> = rows
            .iter()
            .copied()
            .filter(|(_, c)| matches_adopt_filter(c, active_filter))
            .collect();
        let selected_cnt = self.adopt.batch_selected.len();
        let lossless_cnt = summary.lossless;
        let rec_cnt = rows
            .iter()
            .filter(|(a, c)| !c.is_downgrade && !a.running)
            .count();
        let (export_rows, is_selected_scope): (Vec<(&AppEntry, &AdoptCandidate)>, bool) =
            if selected_cnt > 0 {
                (
                    rows.iter()
                        .copied()
                        .filter(|(a, _)| self.adopt.batch_selected.contains(&a.id))
                        .collect(),
                    true,
                )
            } else {
                (visible_rows.clone(), false)
            };

        div()
            .id("batch-adopt-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.adopt.batch_modal_open = false;
                plan_ui::reset_adopt_strategy_filter();
                cx.notify();
            }))
            .child(
                div()
                    .id("batch-adopt-card")
                    .occlude()
                    .w(px(580.0))
                    .max_h(px(580.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "批量接管应用到 Homebrew",
                                        "Batch Adopt into Homebrew",
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.accent_text)
                                    .child(i18n::batch_adopt_selected(
                                        loc,
                                        selected_cnt,
                                        rows.len(),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(pick_for(
                                loc,
                                "默认不勾选，可自由挑选或使用下方快选。同版本优先无损接管（--adopt）；运行中应用将排到队尾执行，避免代理类软件提前退出断网。",
                                "None selected by default. Matching versions use lossless --adopt; running apps run last to avoid interrupting network proxies.",
                            )),
                    )
                    .child(self.render_adopt_plan_filter_bar(summary, cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when(lossless_cnt > 0, |d| {
                                d.child(
                                    div()
                                        .id("batch-adopt-sel-lossless")
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.success_soft)
                                        .border_1()
                                        .border_color(p.success)
                                        .text_size(px(11.0))
                                        .text_color(p.success)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.select_adopt_lossless(cx);
                                        }))
                                        .child(i18n::btn_select_lossless(loc, lossless_cnt)),
                                )
                            })
                            .when(rec_cnt > 0, |d| {
                                d.child(
                                    div()
                                        .id("batch-adopt-sel-rec")
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_size(px(11.0))
                                        .text_color(p.text)
                                        .hover(|s| s.border_color(p.accent))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.select_adopt_recommended(cx);
                                        }))
                                        .child(i18n::btn_select_recommended(loc, rec_cnt)),
                                )
                            })
                            .when(selected_cnt > 0, |d| {
                                d.child(
                                    div()
                                        .id("batch-adopt-sel-clear")
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.clear_adopt_selection(cx);
                                        }))
                                        .child(i18n::btn_clear(loc)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("batch-adopt-scroll")
                            .max_h(px(260.0))
                            .overflow_y_scroll()
                            .p(px(8.0))
                            .rounded(px(9.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .when(visible_rows.is_empty(), |d| {
                                d.child(self.render_adopt_filter_empty_state(cx))
                            })
                            .children(visible_rows.into_iter().map(|(app, cand)| {
                                let aid = app.id;
                                let checked = self.adopt.batch_selected.contains(&aid);
                                let tag_txt = i18n::adopt_tag(
                                    loc,
                                    cand.is_same_version,
                                    cand.is_upgrade,
                                    cand.is_downgrade,
                                );
                                let (tag_bg, tag_fg) = if cand.is_same_version {
                                    (p.success_soft, p.success)
                                } else if cand.is_upgrade {
                                    (p.accent_soft, p.accent_text)
                                } else if cand.is_downgrade {
                                    (p.warning_soft, p.warning)
                                } else {
                                    (p.track, p.text_muted)
                                };
                                div()
                                    .id(("batch-adopt-row", aid))
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .rounded(px(7.0))
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.adopt.batch_selected.remove(&aid) {
                                            this.adopt.batch_selected.insert(aid);
                                        }
                                        cx.notify();
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(checkbox(checked, p))
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text)
                                                    .child(app.name.clone()),
                                            )
                                            .child(badge(
                                                format!("brew: {}", cand.token),
                                                p.track,
                                                p.text_subtle,
                                            ))
                                            .child(badge(tag_txt, tag_bg, tag_fg))
                                            .when(app.running, |d| {
                                                d.child(badge(
                                                    i18n::badge_running(loc),
                                                    p.warning_soft,
                                                    p.warning,
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(format!(
                                                "{} → {}",
                                                app.version, cand.cask_version
                                            )),
                                    )
                            })),
                    )
                    .child(self.render_adopt_export_actions(&export_rows, is_selected_scope, cx))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("batch-adopt-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adopt.batch_modal_open = false;
                                        plan_ui::reset_adopt_strategy_filter();
                                        cx.notify();
                                    }))
                                    .child(pick_for(loc, "取消", "Cancel")),
                            )
                            .child(
                                div()
                                    .id("batch-adopt-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if selected_cnt > 0 { p.accent } else { p.track })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if selected_cnt > 0 {
                                        rgb(0xffffff)
                                    } else {
                                        p.text_subtle
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.start_batch_adopt(cx);
                                    }))
                                    .child(i18n::btn_start_batch_adopt(loc, selected_cnt)),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::adopt::plan::AdoptStrategyFilter;

    #[test]
    fn reset_adopt_strategy_filter_restores_all_filter() {
        plan_ui::set_adopt_strategy_filter(AdoptStrategyFilter::Lossless);
        assert_eq!(
            plan_ui::current_adopt_strategy_filter(),
            AdoptStrategyFilter::Lossless
        );
        reset_adopt_strategy_filter();
        assert_eq!(
            plan_ui::current_adopt_strategy_filter(),
            AdoptStrategyFilter::All
        );
    }
}
