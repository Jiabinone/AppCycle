use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, updates as i18n};
use crate::ui::{app_icon, badge, card, progress_bar};

impl AppCycleView {
    pub(crate) fn render_batch_upgrade_banner(
        &self,
        cur: usize,
        total: usize,
        ratio: f32,
        label: String,
    ) -> impl IntoElement {
        let p = self.p();
        let pct = (ratio * 100.0).round() as u32;
        card(p)
            .p(px(12.0))
            .border_color(p.accent)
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
                                    .bg(p.accent),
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
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent_text)
                            .child(format!("{}/{} · {}%", cur, total, pct)),
                    ),
            )
            .child(progress_bar(ratio, p.accent, p, 5.0))
    }

    pub(crate) fn render_ignored_updates_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let mut ignored_rows: Vec<(String, String, String, Option<PathBuf>)> = Vec::new();
        for key in &self.settings.ignored_update_apps {
            let matched = self
                .apps
                .iter()
                .find(|a| a.bundle_id.eq_ignore_ascii_case(key));
            let name = matched
                .map(|a| a.name.clone())
                .unwrap_or_else(|| key.clone());
            let icon = matched.and_then(|a| a.icon_png_path.clone());
            ignored_rows.push((
                key.clone(),
                name,
                pick_for(loc, "永久忽略更新", "Ignored Forever").into(),
                icon,
            ));
        }
        for (key, ver) in &self.settings.skipped_versions {
            let matched = self
                .apps
                .iter()
                .find(|a| a.bundle_id.eq_ignore_ascii_case(key));
            let name = matched
                .map(|a| a.name.clone())
                .unwrap_or_else(|| key.clone());
            let icon = matched.and_then(|a| a.icon_png_path.clone());
            ignored_rows.push((key.clone(), name, i18n::rule_skipped_ver(loc, ver), icon));
        }
        ignored_rows.sort_by_key(|r| r.1.to_lowercase());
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
                                .child(pick_for(
                                    loc,
                                    "当前没有已忽略的应用或跳过版本",
                                    "No ignored apps or skipped versions",
                                )),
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
                                                i18n::toast_restored_ignore(
                                                    current_locale(),
                                                    &name,
                                                ),
                                                cx,
                                            );
                                        }))
                                        .child(pick_for(loc, "恢复提醒", "Restore")),
                                )
                        },
                    )),
            )
        }
    }
}
