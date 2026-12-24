use appcycle_core::HistoryKind;
use appcycle_core::brew_manage::{is_protected_core_tap, untap_brew_repo};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, card};
use crate::views::roadmap_state::{BrewHubFilter, PendingRoadmapConfirm};

impl AppCycleView {
    pub(crate) fn trigger_brew_untap(&mut self, tap: String, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg = Some(format!("正在移出 Tap {}…", tap));
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { untap_brew_repo(&tap) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Config,
                            msg.clone(),
                            "Homebrew 控制台".into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(format!("移出 Tap 失败：{}", e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_brew_taps_rows(
        &self,
        taps: &[&String],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = self.p();
        taps.iter()
            .enumerate()
            .map(|(i, tap)| {
                let tap_str = (*tap).clone();
                let protected = is_protected_core_tap(&tap_str);
                div()
                    .id(("brew-tap", i))
                    .flex_shrink_0()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(if protected {
                                badge("官方核心 Tap", p.surface_elevated, p.text_muted)
                            } else {
                                badge("第三方 Tap", p.warning_soft, p.warning)
                            })
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .child(tap_str.clone()),
                            ),
                    )
                    .child(if protected {
                        badge("受保护", p.surface_elevated, p.text_subtle).into_any_element()
                    } else {
                        div()
                            .id(("brew-tap-rm", i))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(6.0))
                            .bg(p.danger_soft)
                            .text_size(px(11.0))
                            .text_color(p.danger)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.roadmap.brew_hub.busy_msg.is_some() {
                                    this.set_toast("已有 Homebrew 任务正在执行，请稍候", cx);
                                    return;
                                }
                                this.roadmap.pending_confirm =
                                    Some(PendingRoadmapConfirm::BrewUntap {
                                        tap: tap_str.clone(),
                                    });
                                cx.notify();
                            }))
                            .child("移出")
                            .into_any_element()
                    })
                    .into_any_element()
            })
            .collect()
    }

    pub(crate) fn render_brew_hub_empty_state(
        &self,
        kw: &str,
        other_hits: Vec<(BrewHubFilter, &'static str, usize)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let has_kw = !kw.is_empty();
        card(p)
            .flex_shrink_0()
            .p(px(24.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(p.text_muted)
                    .child(if has_kw {
                        format!("当前分组未找到包含「{}」的条目", kw)
                    } else {
                        "当前分组暂无条目".into()
                    }),
            )
            .when(!other_hits.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .children(other_hits.into_iter().enumerate().map(
                            |(i, (f, label, cnt))| {
                                div()
                                    .id(("brew-hub-jump", i))
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(7.0))
                                    .bg(p.accent_soft)
                                    .border_1()
                                    .border_color(p.accent)
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.accent_text)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.roadmap.brew_hub.filter = f;
                                        cx.notify();
                                    }))
                                    .child(format!("去「{}」查看 ({})", label, cnt))
                            },
                        )),
                )
            })
            .when(has_kw, |d| {
                d.child(
                    div()
                        .id("btn-brew-hub-empty-clear")
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(p.surface_elevated)
                        .border_1()
                        .border_color(p.border)
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.roadmap.brew_hub.search.clear();
                            window.notify_text_input_changed(&this.focus_handle);
                            cx.notify();
                        }))
                        .child("清空搜索条件"),
                )
            })
            .into_any_element()
    }
}
