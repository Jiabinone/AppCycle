use appcycle_core::admin_session::{admin_session_remaining_secs, lock_admin_session};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementInputHandler, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, canvas, div, px,
};

use crate::app_view::AppCycleView;
use crate::search_input::clamp_char_boundary;
use crate::views::roadmap_state::InlineSearchKind;

impl AppCycleView {
    pub(crate) fn render_ext_admin_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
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
                .child(div().text_size(px(11.0)).text_color(p.success).child(format!(
                    "会话级管理员授权已解锁（剩余 {}:{:02}）· 期间移除系统级残留插件与自启动项均免重复输密码",
                    mins, rem_s
                )))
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
                                    view.set_toast("已立即锁定并销毁临时管理员会话", cx);
                                });
                            })
                            .detach();
                        }))
                        .child("立即锁定"),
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
        let q = &field.query;
        let text_el: AnyElement = if q.is_empty() && !focused {
            div()
                .text_size(px(11.0))
                .text_color(p.text_subtle)
                .child(placeholder)
                .into_any_element()
        } else if let Some(marked) = field.marked_range.clone() {
            let start = clamp_char_boundary(q, marked.start);
            let end = clamp_char_boundary(q, marked.end).max(start);
            div()
                .flex()
                .items_center()
                .text_size(px(11.0))
                .text_color(p.text)
                .when(start > 0, |d| d.child(q[..start].to_string()))
                .child(
                    div()
                        .border_b_1()
                        .border_color(p.accent)
                        .child(q[start..end].to_string()),
                )
                .when(end < q.len(), |d| d.child(q[end..].to_string()))
                .into_any_element()
        } else {
            let cur = clamp_char_boundary(q, field.cursor);
            div()
                .flex()
                .items_center()
                .text_size(px(11.0))
                .text_color(p.text)
                .when(cur > 0, |d| d.child(q[..cur].to_string()))
                .when(focused, |d| {
                    d.child(div().w(px(1.5)).h(px(13.0)).bg(p.accent).flex_shrink_0())
                })
                .when(cur < q.len(), |d| d.child(q[cur..].to_string()))
                .into_any_element()
        };

        let ime_focus = self.focus_handle.clone();
        let ime_entity = cx.entity().clone();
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
            .on_click(cx.listener(move |this, _, window, cx| {
                this.clear_all_search_focus();
                this.inline_search_field_mut(kind).focus_end();
                this.focus_handle.focus(window, cx);
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &ime_focus,
                            ElementInputHandler::new(bounds, ime_entity),
                            cx,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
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
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child("⌕"),
                    )
                    .child(text_el),
            )
            .when(!q.is_empty(), |d| {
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
            "搜索扩展、宿主或 ID",
            210.0,
            cx,
        )
    }

    pub(crate) fn render_btm_search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_inline_search_box(
            InlineSearchKind::Btm,
            "btm-search-box",
            "btm-search-clear",
            "搜索 BTM 名称、宿主或路径",
            210.0,
            cx,
        )
    }

    pub(crate) fn render_brew_hub_search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_inline_search_box(
            InlineSearchKind::BrewHub,
            "brew-hub-search-box",
            "brew-hub-search-clear",
            "搜索包名、依赖、服务或 Tap",
            220.0,
            cx,
        )
    }

    pub(crate) fn render_runtime_search_box(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_inline_search_box(
            InlineSearchKind::Runtime,
            "runtime-search-box",
            "runtime-search-clear",
            "搜索应用、进程、PID 或 :端口",
            235.0,
            cx,
        )
    }
}
