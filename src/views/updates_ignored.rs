use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::ui::{app_icon, badge, card};

impl AppCycleView {
    pub(crate) fn render_ignored_updates_panel(
        &self,
        ignored_rows: Vec<(String, String, String, Option<PathBuf>)>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let d = div().flex_1().min_h(px(0.0)).flex().flex_col();
        {
            d.child(
                div()
                    .id("ignored-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .when(ignored_rows.is_empty(), |inner| {
                        inner.child(
                            card(p)
                                .p(px(36.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .text_color(p.text_subtle)
                                .child("当前没有已忽略的应用或跳过版本"),
                        )
                    })
                    .children(ignored_rows.into_iter().enumerate().map(
                        |(idx, (key, name, rule_label, icon_path))| {
                            card(p)
                                .p(px(14.0))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(12.0))
                                        .child(app_icon(
                                            icon_path,
                                            appcycle_core::icon_fallback_text(&name),
                                            appcycle_core::icon_color_for_name(&name),
                                            38.0,
                                        ))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(3.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.text)
                                                                .child(name.clone()),
                                                        )
                                                        .child(badge(
                                                            rule_label,
                                                            p.warning_soft,
                                                            p.warning,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .text_color(p.text_subtle)
                                                        .child(key.clone()),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(("restore-ignore", idx))
                                        .cursor_pointer()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .rounded(px(8.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_size(px(12.0))
                                        .text_color(p.text)
                                        .hover(|s| s.bg(p.surface_hover))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.settings.unignore_key(&key);
                                            this.save_settings(cx);
                                            this.set_toast(
                                                format!("已恢复 {} 的更新提醒", name),
                                                cx,
                                            );
                                        }))
                                        .child("恢复提醒"),
                                )
                        },
                    )),
            )
        }
    }
}
