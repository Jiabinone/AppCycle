use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::default_apps::{scan_default_app_slots, set_default_app_for_slot};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, card};
use crate::views::roadmap_state::SettingsSubTab;

impl AppCycleView {
    pub(crate) fn render_settings_sub_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let tab = |id: &'static str, target: SettingsSubTab, label: &'static str| {
            let active = self.roadmap.settings_tab == target;
            div()
                .id(id)
                .cursor_pointer()
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .bg(if active { p.accent_soft } else { p.surface })
                .border_1()
                .border_color(if active { p.accent } else { p.border })
                .text_size(px(12.0))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { p.accent_text } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.roadmap.settings_tab = target;
                    if target == SettingsSubTab::DefaultApps && this.roadmap.default_apps.is_empty()
                    {
                        this.refresh_default_apps(cx);
                    }
                    cx.notify();
                }))
                .child(label)
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(tab(
                "set-tab-gen",
                SettingsSubTab::General,
                "常规与安全设置",
            ))
            .child(tab(
                "set-tab-def",
                SettingsSubTab::DefaultApps,
                "默认打开方式",
            ))
    }

    pub(crate) fn render_cli_companion_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let cmd =
            "ln -sf /Applications/AppCycle.app/Contents/MacOS/AppCycle /opt/homebrew/bin/appcycle";
        div()
            .py(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child("无头命令行伴侣 (appcycle CLI)"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child("支持 appcycle scan / updates / adopt / purge / export brewfile / space --json，零弹窗无头执行。"),
                    ),
            )
            .child(
                div()
                    .id("btn-copy-cli-install")
                    .cursor_pointer()
                    .flex_shrink_0()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border_strong)
                    .text_size(px(11.0))
                    .text_color(p.text)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match copy_text_to_clipboard(cmd) {
                            Ok(()) => this.set_toast(
                                "已复制 CLI 链接命令到剪贴板，粘贴至终端即可全局使用 appcycle",
                                cx,
                            ),
                            Err(e) => this.set_toast(e, cx),
                        }
                    }))
                    .child("复制 CLI 链接命令"),
            )
            .into_any_element()
    }

    pub(crate) fn refresh_default_apps(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.default_apps_loading {
            return;
        }
        self.roadmap.default_apps_loading = true;
        let apps = self.apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let slots = cx
                .background_executor()
                .spawn(async move { scan_default_app_slots(&apps) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.default_apps = slots;
                view.roadmap.default_apps_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_default_apps_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let slots = self.roadmap.default_apps.clone();

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                card(p)
                    .p(px(14.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("默认打开方式管理 (LaunchServices)"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("直接调用 macOS CoreServices 实时查看与切换浏览器、Markdown、JSON、源码、PDF 与压缩包默认应用。"),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-defapps-refresh")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(11.0))
                            .text_color(p.text)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_default_apps(cx);
                            }))
                            .child(if self.roadmap.default_apps_loading {
                                "读取中…"
                            } else {
                                "刷新"
                            }),
                    ),
            )
            .child(
                div()
                    .id("defapps-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(slots.into_iter().enumerate().map(|(si, slot)| {
                        let current_bid = slot.current_bundle_id.clone().unwrap_or_default();
                        let spec = slot.spec.clone();
                        let is_url = slot.is_url_scheme;
                        let slot_label = slot.label.clone();

                        card(p)
                            .id(("def-slot", si))
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(badge(
                                                slot.category,
                                                p.surface_elevated,
                                                p.text_muted,
                                            ))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child(slot.label),
                                            ),
                                    )
                                    .child(badge(
                                        format!("当前：{}", slot.current_app_name),
                                        p.accent_soft,
                                        p.accent_text,
                                    )),
                            )
                            .child(div().flex().flex_wrap().gap(px(6.0)).children(
                                slot.candidates.into_iter().enumerate().map(|(ci, cand)| {
                                    let active = cand.bundle_id.eq_ignore_ascii_case(&current_bid);
                                    let spec_c = spec.clone();
                                    let bid_c = cand.bundle_id.clone();
                                    let disp_c = cand.display_name.clone();
                                    let lbl_c = slot_label.clone();
                                    div()
                                        .id(("def-cand", si * 100 + ci))
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(7.0))
                                        .border_1()
                                        .border_color(if active { p.accent } else { p.border })
                                        .bg(if active {
                                            p.accent_soft
                                        } else {
                                            p.surface_elevated
                                        })
                                        .text_size(px(11.0))
                                        .text_color(if active { p.accent_text } else { p.text })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if active {
                                                return;
                                            }
                                            match set_default_app_for_slot(&spec_c, is_url, &bid_c)
                                            {
                                                Ok(()) => {
                                                    this.push_history(
                                                        HistoryKind::Config,
                                                        format!("切换默认应用 · {}", lbl_c),
                                                        format!("{} ({})", disp_c, bid_c),
                                                        None,
                                                    );
                                                    this.set_toast(
                                                        format!(
                                                            "已将「{}」默认打开方式设为 {}",
                                                            lbl_c, disp_c
                                                        ),
                                                        cx,
                                                    );
                                                    this.refresh_default_apps(cx);
                                                }
                                                Err(e) => this.set_toast(e, cx),
                                            }
                                        }))
                                        .child(cand.display_name)
                                }),
                            ))
                    })),
            )
    }
}
