use appcycle_core::admin_session::{admin_session_remaining_secs, lock_admin_session};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick, startup as i18n};
use crate::search_ime::ActiveTextSlot;
use crate::text_input_ui::TextSurfaceConfig;
use crate::views::roadmap_state::InlineSearchKind;

impl AppCycleView {
    pub(crate) fn render_ext_admin_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let loc = current_locale();
        let p = self.p();
        admin_session_remaining_secs().map(|secs| {
            let mins = secs / 60;
            let rem_s = secs % 60;
            div()
                .flex_shrink_0()
                .px(px(12.0))
                .py(px(7.0))
                .rounded(px(9.0))
                .bg(p.success_soft)
                .border_1()
                .border_color(p.success)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.success)
                        .child(i18n::ext_admin_banner(loc, mins, rem_s)),
                )
                .child(
                    div()
                        .id("btn-ext-admin-lock")
                        .cursor_pointer()
                        .px(px(9.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.success)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.success)
                        .on_click(cx.listener(|_this, _, _, cx| {
                            cx.spawn(async move |this, cx| {
                                cx.background_executor()
                                    .spawn(async move {
                                        lock_admin_session();
                                    })
                                    .await;
                                let _ = this.update(cx, |view, cx| {
                                    view.set_toast(i18n::admin_toast_locked(current_locale()), cx);
                                });
                            })
                            .detach();
                        }))
                        .child(i18n::admin_btn_lock(loc)),
                )
                .into_any_element()
        })
    }

    fn render_inline_search_box(
        &self,
        kind: InlineSearchKind,
        box_id: &'static str,
        clear_id: &'static str,
        placeholder: &'static str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let field = self.inline_search_field(kind);
        let focused = field.focused;
        let has_query = !field.query.is_empty();
        let slot = ActiveTextSlot::Inline(kind);
        let surface = self.render_text_surface(
            TextSurfaceConfig {
                id: format!("{box_id}-surface").into(),
                slot,
                text: field.query.clone(),
                placeholder: placeholder.to_string(),
                font_size: 11.0,
                focused,
                masked: false,
                selection: self.selection_for_slot(slot),
                marked_range: field.marked_range.clone(),
            },
            cx,
        );

        div()
            .id(box_id)
            .relative()
            .cursor_text()
            .flex_shrink_0()
            .w(px(width))
            .h(px(28.0))
            .px(px(9.0))
            .rounded(px(8.0))
            .bg(p.surface)
            .border_1()
            .border_color(if focused { p.accent } else { p.border })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child("⌕"),
                    )
                    .child(surface),
            )
            .when(has_query, |d| {
                d.child(
                    div()
                        .id(clear_id)
                        .cursor_pointer()
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .hover(|s| s.text_color(p.text))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.inline_search_field_mut(kind).clear();
                            window.notify_text_input_changed(&this.focus_handle);
                            cx.notify();
                        }))
                        .child("×"),
                )
            })
            .into_any_element()
    }

    pub(crate) fn render_ext_search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_inline_search_box(
            InlineSearchKind::Extensions,
            "ext-search-box",
            "ext-search-clear",
            pick("搜索扩展、宿主或 ID", "Search extension, host, or ID"),
            210.0,
            cx,
        )
    }

    pub(crate) fn render_btm_search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_inline_search_box(
            InlineSearchKind::Btm,
            "btm-search-box",
            "btm-search-clear",
            pick(
                "搜索 BTM 名称、宿主或路径",
                "Search BTM name, host, or path",
            ),
            210.0,
            cx,
        )
    }

    pub(crate) fn render_brew_hub_search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_inline_search_box(
            InlineSearchKind::BrewHub,
            "brew-hub-search-box",
            "brew-hub-search-clear",
            pick(
                "搜索包名、依赖、服务或 Tap",
                "Search package, dependency, service, or tap",
            ),
            220.0,
            cx,
        )
    }

    pub(crate) fn render_runtime_search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_inline_search_box(
            InlineSearchKind::Runtime,
            "runtime-search-box",
            "runtime-search-clear",
            pick(
                "搜索应用、进程、PID 或 :端口",
                "Search app, process, PID, or :port",
            ),
            235.0,
            cx,
        )
    }
}
