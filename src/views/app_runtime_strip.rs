//! 「全部应用」详情页实时运行态势条（打通静态磁盘体积 + 动态运行内存足迹双维透视）。

use appcycle_core::{AppEntry, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::runtime_actions::RuntimeSubTab;
use crate::ui::badge;

impl AppCycleView {
    pub(crate) fn render_app_runtime_strip(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let family = self.runtime.family_for_app(app.id)?;
        let p = self.p();
        let is_frozen = family.is_frozen();
        let partial_frozen = family.is_partially_frozen();
        let has_rosetta = family.has_rosetta;
        let is_protected = family.is_protected;
        let fkey_freeze = family.family_key.clone();
        let fkey_inspect = family.family_key.clone();
        let footprint = format_size(family.total_footprint_bytes);
        let cpu_str = format!("{:.1}%", family.total_cpu_pct);
        let proc_cnt = family.process_count;

        Some(
            div()
                .p(px(12.0))
                .rounded(px(10.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(if is_frozen { p.warning } else { p.border })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .min_w(px(0.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child(format!("实时运行内存 {}", footprint)),
                                )
                                .child(badge(
                                    format!("CPU {}", cpu_str),
                                    p.accent_soft,
                                    p.accent_text,
                                ))
                                .child(badge(format!("{} 个进程", proc_cnt), p.track, p.text_muted))
                                .when(is_frozen, |d| {
                                    d.child(badge(
                                        if partial_frozen {
                                            "部分冻结"
                                        } else {
                                            "已冻结"
                                        },
                                        p.warning_soft,
                                        p.warning,
                                    ))
                                })
                                .when(has_rosetta, |d| {
                                    d.child(badge("Rosetta 转译", p.warning_soft, p.warning))
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child("已自动合并主程序与全部 Helper / Renderer 子进程物理足迹"),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .when(!is_protected, |d| {
                            d.child(
                                div()
                                    .id("detail-btn-freeze-app")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(7.0))
                                    .bg(if is_frozen { p.warning_soft } else { p.surface })
                                    .border_1()
                                    .border_color(if is_frozen {
                                        p.warning
                                    } else {
                                        p.border_strong
                                    })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if is_frozen { p.warning } else { p.text })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.action_toggle_freeze_family(fkey_freeze.clone(), cx);
                                    }))
                                    .child(if is_frozen {
                                        "恢复运行"
                                    } else {
                                        "临时冻结"
                                    }),
                            )
                        })
                        .child(
                            div()
                                .id("detail-btn-inspect-family")
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(7.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.surface_hover))
                                .text_size(px(11.0))
                                .text_color(p.accent_text)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.nav = NavSection::Runtime;
                                    this.runtime.tab = RuntimeSubTab::Families;
                                    this.runtime.expanded_families.insert(fkey_inspect.clone());
                                    this.refresh_runtime_now(false, cx);
                                    cx.notify();
                                }))
                                .child("进程树 →"),
                        ),
                )
                .into_any_element(),
        )
    }
}
