//! 快捷状态面板「统一内存压力与高占应用快退」紧凑卡片组件。

use appcycle_core::format_size;
use appcycle_core::proc_ffi::{MemoryPressure, SystemMemorySnapshot};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::NavSection;
use crate::i18n::{current_locale, pick_for, runtime as i18n_rt};
use crate::runtime_actions::RuntimeSubTab;
use crate::theme::Palette;
use crate::ui::{badge, progress_bar};
use crate::views::tray_popover::TrayPopoverView;

#[derive(Clone)]
pub(crate) struct PopoverTopConsumer {
    pub(crate) family_key: String,
    pub(crate) name: String,
    pub(crate) footprint_bytes: u64,
    pub(crate) process_count: usize,
}

impl TrayPopoverView {
    pub(crate) fn render_tray_runtime_card(
        &self,
        mem: SystemMemorySnapshot,
        top_consumers: Vec<PopoverTopConsumer>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let (pill_bg, pill_fg) = match mem.pressure {
            MemoryPressure::Normal => (p.success_soft, p.success),
            MemoryPressure::Warning => (p.warning_soft, p.warning),
            MemoryPressure::Critical => (p.danger_soft, p.danger),
        };
        let bar_color = match mem.pressure {
            MemoryPressure::Normal => p.success,
            MemoryPressure::Warning => p.warning,
            MemoryPressure::Critical => p.danger,
        };
        let mem_summary = if mem.total_bytes > 0 {
            format!(
                "{} / {}",
                format_size(mem.used_bytes),
                format_size(mem.total_bytes)
            )
        } else {
            pick_for(loc, "采集中…", "Sampling…").into()
        };
        let swap_summary = if mem.swap_used_bytes > 0 {
            i18n_rt::tray_swap_summary(
                loc,
                &format_size(mem.compressed_bytes),
                &format_size(mem.swap_used_bytes),
            )
        } else {
            i18n_rt::tray_app_summary(
                loc,
                &format_size(mem.app_bytes),
                &format_size(mem.compressed_bytes),
            )
        };

        div()
            .p(px(10.0))
            .rounded(px(10.0))
            .bg(p.bg)
            .border_1()
            .border_color(if mem.pressure == MemoryPressure::Critical {
                p.danger
            } else {
                p.border
            })
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(loc, "统一内存", "Memory")),
                            )
                            .child(badge(
                                i18n_rt::tray_pressure_badge(loc, mem.pressure),
                                pill_bg,
                                pill_fg,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(mem_summary),
                    ),
            )
            .child(progress_bar(mem.used_ratio(), bar_color, p, 5.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(10.0))
                    .child(div().text_color(p.text_subtle).child(swap_summary))
                    .child(
                        div()
                            .id("pop-open-runtime")
                            .cursor_pointer()
                            .text_color(p.accent_text)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.mark_inactive();
                                crate::close_tray_popover();
                                cx.defer(|cx| {
                                    crate::open_or_focus_main_window(
                                        cx,
                                        Some(NavSection::Runtime),
                                        false,
                                    );
                                    if let Some(s) =
                                        cx.try_global::<crate::GlobalTrayState>().cloned()
                                        && let Some(ent) = s.main_entity.borrow().clone()
                                    {
                                        ent.update(cx, |view, cx| {
                                            view.runtime.tab = RuntimeSubTab::Families;
                                            view.refresh_runtime_now(false, cx);
                                        });
                                    }
                                });
                            }))
                            .child(pick_for(loc, "运行监控 →", "Runtime →")),
                    ),
            )
            .when(!top_consumers.is_empty(), |d| {
                d.child(
                    div()
                        .pt(px(4.0))
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .children(top_consumers.into_iter().map(|item| {
                            let fkey = item.family_key;
                            let fid = crate::views::runtime_family_row::stable_elem_id(&fkey);
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .text_size(px(11.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .text_color(p.text)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(item.name),
                                        )
                                        .when(item.process_count > 1, |row| {
                                            row.child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(10.0))
                                                    .text_color(p.text_subtle)
                                                    .child(format!("×{}", item.process_count)),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_color(p.text_muted)
                                                .child(format_size(item.footprint_bytes)),
                                        )
                                        .child(
                                            div()
                                                .id(("pop-quit-top", fid))
                                                .cursor_pointer()
                                                .px(px(6.0))
                                                .py(px(1.5))
                                                .rounded(px(5.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border_strong)
                                                .hover(|s| {
                                                    s.bg(p.danger_soft).border_color(p.danger)
                                                })
                                                .text_size(px(10.0))
                                                .text_color(p.text_muted)
                                                .on_click(move |_, _, cx| {
                                                    if let Some(s) = cx
                                                        .try_global::<crate::GlobalTrayState>()
                                                        .cloned()
                                                        && let Some(ent) =
                                                            s.main_entity.borrow().clone()
                                                    {
                                                        let k = fkey.clone();
                                                        ent.update(cx, |view, cx| {
                                                            view.action_quit_family(k, false, cx);
                                                        });
                                                    }
                                                })
                                                .child(pick_for(loc, "退出", "Quit")),
                                        ),
                                )
                        })),
                )
            })
            .into_any_element()
    }
}
