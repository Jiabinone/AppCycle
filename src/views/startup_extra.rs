use appcycle_core::admin_session::admin_session_remaining_secs;
use appcycle_core::brew_manage::BrewServiceAction;
use appcycle_core::extensions::scan_all_extensions;
use appcycle_core::security_profile::scan_btm_entries_via_session;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::ui::{badge, card};
use crate::views::roadmap_state::StartupSubTab;

impl AppCycleView {
    pub(crate) fn render_startup_sub_tabs(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let loc = current_locale();
        let p = self.p();
        let tab = |id: &'static str, target: StartupSubTab, label: &'static str| {
            let active = self.roadmap.startup_tab == target;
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
                    this.roadmap.startup_tab = target;
                    match target {
                        StartupSubTab::Btm
                            if !this.roadmap.btm_scanned_once
                                && admin_session_remaining_secs().is_some() =>
                        {
                            this.refresh_btm_entries(cx);
                        }
                        StartupSubTab::BrewServices
                            if this.roadmap.brew_hub.inventory.is_none() =>
                        {
                            this.refresh_brew_hub(cx);
                        }
                        StartupSubTab::Extensions if this.roadmap.extensions.is_empty() => {
                            this.refresh_extensions(cx);
                        }
                        _ => {}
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
                "st-tab-launchd",
                StartupSubTab::Launchd,
                pick_for(loc, "launchd 自启动", "launchd"),
            ))
            .child(tab(
                "st-tab-btm",
                StartupSubTab::Btm,
                pick_for(loc, "BTM 后台许可", "BTM Background"),
            ))
            .child(tab(
                "st-tab-brew",
                StartupSubTab::BrewServices,
                pick_for(loc, "Brew 服务", "Brew Services"),
            ))
            .child(tab(
                "st-tab-ext",
                StartupSubTab::Extensions,
                pick_for(loc, "扩展与插件", "Extensions"),
            ))
    }

    pub(crate) fn refresh_btm_entries(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.btm_loading {
            return;
        }
        self.roadmap.btm_loading = true;
        let apps = self.apps.clone();
        let startups = self.startup_items.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { scan_btm_entries_via_session(&apps, &startups) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_loading = false;
                match res {
                    Ok(entries) => {
                        view.roadmap.btm_entries = entries;
                        view.roadmap.btm_scanned_once = true;
                        cx.notify();
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn refresh_extensions(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.extensions_loading {
            return;
        }
        self.roadmap.extensions_loading = true;
        let apps = self.apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let items = cx
                .background_executor()
                .spawn(async move { scan_all_extensions(&apps) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.extensions = items;
                view.roadmap.extensions_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_brew_services_tab_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let services = self
            .roadmap
            .brew_hub
            .inventory
            .as_ref()
            .map(|inv| inv.services.clone())
            .unwrap_or_default();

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
                                    .child(match loc {
                                        Locale::ZhHans => {
                                            format!("Homebrew 后台服务联动 ({} 项)", services.len())
                                        }
                                        Locale::En => {
                                            format!("Homebrew Services ({})", services.len())
                                        }
                                    }),
                            )
                            .children(self.roadmap.brew_hub.busy_msg.clone().map(|m| {
                                div().text_size(px(11.0)).text_color(p.accent_text).child(m)
                            })),
                    )
                    .child(
                        div()
                            .id("btn-startup-brew-refresh")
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
                                this.refresh_brew_hub(cx);
                            }))
                            .child(if self.roadmap.brew_hub.loading {
                                pick_for(loc, "加载中…", "Loading…")
                            } else {
                                pick_for(loc, "刷新服务", "Refresh")
                            }),
                    ),
            )
            .child(
                div()
                    .id("startup-brew-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(if services.is_empty() {
                        vec![
                            card(p)
                                .p(px(24.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(p.text_muted)
                                        .child(pick_for(
                                            loc,
                                            "当前未检测到由 `brew services` 管理的后台服务。",
                                            "No background services managed by `brew services` were found.",
                                        )),
                                )
                                .into_any_element(),
                        ]
                    } else {
                        services
                            .into_iter()
                            .enumerate()
                            .map(|(i, svc)| {
                                let running = svc.is_running();
                                let n1 = svc.name.clone();
                                let n2 = svc.name.clone();
                                div()
                                    .id(("st-brew-svc", i))
                                    .px(px(12.0))
                                    .py(px(9.0))
                                    .rounded(px(9.0))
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
                                            .child(if running {
                                                badge(
                                                    pick_for(loc, "运行中", "Running"),
                                                    p.success_soft,
                                                    p.success,
                                                )
                                            } else {
                                                badge(&svc.status, p.surface_elevated, p.text_muted)
                                            })
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text)
                                                    .child(svc.name),
                                            )
                                            .children((!svc.plist_path.is_empty()).then(|| {
                                                div()
                                                    .text_size(px(10.0))
                                                    .text_color(p.text_subtle)
                                                    .child(svc.plist_path)
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .id(("st-bs-tog", i))
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(if running {
                                                        p.danger_soft
                                                    } else {
                                                        p.accent_soft
                                                    })
                                                    .text_size(px(11.0))
                                                    .text_color(if running {
                                                        p.danger
                                                    } else {
                                                        p.accent_text
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.trigger_brew_service_action(
                                                            n1.clone(),
                                                            if running {
                                                                BrewServiceAction::Stop
                                                            } else {
                                                                BrewServiceAction::Start
                                                            },
                                                            cx,
                                                        );
                                                    }))
                                                    .child(if running {
                                                        pick_for(loc, "停止", "Stop")
                                                    } else {
                                                        pick_for(loc, "启动", "Start")
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id(("st-bs-rst", i))
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(p.surface_elevated)
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_muted)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.trigger_brew_service_action(
                                                            n2.clone(),
                                                            BrewServiceAction::Restart,
                                                            cx,
                                                        );
                                                    }))
                                                    .child(pick_for(loc, "重启", "Restart")),
                                            ),
                                    )
                                    .into_any_element()
                            })
                            .collect()
                    }),
            )
    }
}
