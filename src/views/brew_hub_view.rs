use appcycle_core::brew_manage::{
    BrewServiceAction, control_brew_service, inspect_brew_inventory, run_brew_autoremove,
    run_brew_cleanup, uninstall_brew_package,
};
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, card};
use crate::views::roadmap_state::{BrewHubFilter, DiscoverSubTab, PendingRoadmapConfirm};

impl AppCycleView {
    pub(crate) fn render_discover_sub_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let tab = |id: &'static str, target: DiscoverSubTab, label: &'static str| {
            let active = self.roadmap.discover_tab == target;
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
                    this.roadmap.discover_tab = target;
                    this.discover_focused = false;
                    this.roadmap.brew_hub.search.focused = false;
                    if target == DiscoverSubTab::BrewHub
                        && this.roadmap.brew_hub.inventory.is_none()
                    {
                        this.refresh_brew_hub(cx);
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
                "disc-sub-catalog",
                DiscoverSubTab::Catalog,
                "多源软件发现",
            ))
            .child(tab(
                "disc-sub-brew",
                DiscoverSubTab::BrewHub,
                "Homebrew 控制台",
            ))
    }

    pub(crate) fn refresh_brew_hub(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.loading {
            return;
        }
        self.roadmap.brew_hub.loading = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let inv = cx
                .background_executor()
                .spawn(async move { inspect_brew_inventory() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.inventory = Some(inv);
                view.roadmap.brew_hub.loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_brew_autoremove(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg = Some("正在执行 brew autoremove…".into());
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_brew_autoremove() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Clean,
                            "Homebrew 孤儿依赖清理".into(),
                            msg.clone(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(format!("autoremove 失败：{}", e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_brew_cleanup(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg = Some("正在执行 brew cleanup…".into());
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_brew_cleanup() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Clean,
                            "Homebrew 缓存清理".into(),
                            msg.clone(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(format!("cleanup 失败：{}", e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_brew_service_action(
        &mut self,
        name: String,
        action: BrewServiceAction,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg =
            Some(format!("正在{} Homebrew 服务 {}…", action.label(), name));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { control_brew_service(&name, action) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Config,
                            msg.clone(),
                            "brew services".into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(format!("服务操作失败：{}", e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_brew_uninstall(
        &mut self,
        name: String,
        is_cask: bool,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg = Some(format!("正在卸载 {}…", name));
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { uninstall_brew_package(&name, is_cask) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Uninstall,
                            msg.clone(),
                            "Homebrew 控制台".into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(format!("卸载失败：{}", e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_brew_hub_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let hub = &self.roadmap.brew_hub;

        if hub.loading && hub.inventory.is_none() {
            return card(p)
                .p(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(p.text_muted)
                        .child("正在读取本地 Homebrew 主动包、依赖树、缓存与服务状态…"),
                )
                .into_any_element();
        }

        let Some(ref inv) = hub.inventory else {
            return card(p)
                .p(px(24.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(p.text_muted)
                        .child("点击加载本机 Homebrew 全景控制台（leaves 主动包 / 孤儿依赖 / 缓存 / services）"),
                )
                .child(
                    div()
                        .id("btn-brew-hub-init")
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .bg(p.accent)
                        .text_size(px(12.0))
                        .text_color(rgb(0xffffff))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_brew_hub(cx);
                        }))
                        .child("立即载入"),
                )
                .into_any_element();
        };

        if !inv.available {
            return card(p)
                .p(px(24.0))
                .child(div().text_size(px(13.0)).text_color(p.text_muted).child(
                    "未在本机检测到 Homebrew（/opt/homebrew/bin/brew 或 /usr/local/bin/brew）。",
                ))
                .into_any_element();
        }

        let ar_count = inv.autoremove_candidates.len();
        let cache_str = format_size(inv.cache_bytes);
        let busy = hub.busy_msg.is_some();
        let kw_raw = hub.search.query.trim();
        let kw = kw_raw.to_lowercase();
        let match_str = |s: &str| kw.is_empty() || s.to_lowercase().contains(&kw);

        let filtered_leaves: Vec<&String> = inv.leaves.iter().filter(|s| match_str(s)).collect();
        let filtered_deps: Vec<&String> = inv.auto_deps.iter().filter(|s| match_str(s)).collect();
        let filtered_casks: Vec<&String> = inv.casks.iter().filter(|s| match_str(s)).collect();
        let filtered_services: Vec<&appcycle_core::brew_manage::BrewServiceEntry> = inv
            .services
            .iter()
            .filter(|s| match_str(&s.name) || match_str(&s.status) || match_str(&s.plist_path))
            .collect();
        let filtered_taps: Vec<&String> = inv.taps.iter().filter(|s| match_str(s)).collect();

        let mut list_body = match hub.filter {
            BrewHubFilter::Leaves => filtered_leaves
                .iter()
                .enumerate()
                .map(|(i, pkg)| {
                    let pkg_c = (*pkg).clone();
                    div()
                        .id(("brew-leaf", i))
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
                                .child(badge("主动安装", p.accent_soft, p.accent_text))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(p.text)
                                        .child(pkg_c.clone()),
                                ),
                        )
                        .child(
                            div()
                                .id(("brew-leaf-rm", i))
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
                                        Some(PendingRoadmapConfirm::BrewUninstall {
                                            name: pkg_c.clone(),
                                            is_cask: false,
                                        });
                                    cx.notify();
                                }))
                                .child("卸载"),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>(),
            BrewHubFilter::AutoDeps => filtered_deps
                .iter()
                .enumerate()
                .map(|(i, pkg)| {
                    let is_orphan = inv.autoremove_candidates.iter().any(|x| x == *pkg);
                    div()
                        .id(("brew-dep", i))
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
                                .child(if is_orphan {
                                    badge("可清理孤儿依赖", p.warning_soft, p.warning)
                                } else {
                                    badge("自动依赖", p.surface_elevated, p.text_muted)
                                })
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(p.text)
                                        .child((*pkg).clone()),
                                ),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>(),
            BrewHubFilter::Casks => filtered_casks
                .iter()
                .enumerate()
                .map(|(i, pkg)| {
                    let pkg_c = (*pkg).clone();
                    div()
                        .id(("brew-cask", i))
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
                                .child(badge("Cask", p.success_soft, p.success))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(p.text)
                                        .child(pkg_c.clone()),
                                ),
                        )
                        .child(
                            div()
                                .id(("brew-cask-rm", i))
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
                                        Some(PendingRoadmapConfirm::BrewUninstall {
                                            name: pkg_c.clone(),
                                            is_cask: true,
                                        });
                                    cx.notify();
                                }))
                                .child("卸载"),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>(),
            BrewHubFilter::Services => filtered_services
                .iter()
                .enumerate()
                .map(|(i, svc)| {
                    let running = svc.is_running();
                    let name1 = svc.name.clone();
                    let name2 = svc.name.clone();
                    div()
                        .id(("brew-svc", i))
                        .flex_shrink_0()
                        .px(px(12.0))
                        .py(px(9.0))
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
                                .child(if running {
                                    badge("运行中", p.success_soft, p.success)
                                } else {
                                    badge(&svc.status, p.surface_elevated, p.text_muted)
                                })
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child(svc.name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(("brew-svc-toggle", i))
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
                                        .text_color(if running { p.danger } else { p.accent_text })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.trigger_brew_service_action(
                                                name1.clone(),
                                                if running {
                                                    BrewServiceAction::Stop
                                                } else {
                                                    BrewServiceAction::Start
                                                },
                                                cx,
                                            );
                                        }))
                                        .child(if running { "停止" } else { "启动" }),
                                )
                                .child(
                                    div()
                                        .id(("brew-svc-restart", i))
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.trigger_brew_service_action(
                                                name2.clone(),
                                                BrewServiceAction::Restart,
                                                cx,
                                            );
                                        }))
                                        .child("重启"),
                                ),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>(),
            BrewHubFilter::Taps => self.render_brew_taps_rows(&filtered_taps, cx),
        };

        if list_body.is_empty() {
            let other_hits: Vec<(BrewHubFilter, &'static str, usize)> = [
                (
                    BrewHubFilter::Leaves,
                    "主动安装 Formula",
                    filtered_leaves.len(),
                ),
                (BrewHubFilter::AutoDeps, "自动依赖", filtered_deps.len()),
                (BrewHubFilter::Casks, "已装 Cask", filtered_casks.len()),
                (BrewHubFilter::Services, "后台服务", filtered_services.len()),
                (BrewHubFilter::Taps, "Tap 源", filtered_taps.len()),
            ]
            .into_iter()
            .filter(|(f, _, cnt)| *f != hub.filter && *cnt > 0)
            .collect();
            list_body.push(self.render_brew_hub_empty_state(kw_raw, other_hits, cx));
        }
        let search_box = self.render_brew_hub_search_box(cx);
        let filter_pill = |id: &'static str, f: BrewHubFilter, label: String| {
            let active = hub.filter == f;
            div()
                .id(id)
                .cursor_pointer()
                .flex_shrink_0()
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .border_1()
                .border_color(if active { p.accent } else { p.border })
                .bg(if active { p.accent_soft } else { p.surface })
                .text_size(px(11.0))
                .text_color(if active { p.accent_text } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.roadmap.brew_hub.filter = f;
                    cx.notify();
                }))
                .child(label)
        };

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
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format!(
                                        "Homebrew 控制台 · {} 主动包 · {} 依赖 · {} Cask · {} Taps",
                                        inv.leaves.len(),
                                        inv.auto_deps.len(),
                                        inv.casks.len(),
                                        inv.taps.len()
                                    )),
                            )
                            .child(div().text_size(px(11.0)).text_color(p.text_muted).child(
                                hub.busy_msg.clone().unwrap_or_else(|| {
                                    format!(
                                        "缓存占用 {}（{}）· 可自动清理孤儿依赖 {} 个",
                                        cache_str, inv.cache_dir, ar_count
                                    )
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-brew-autoremove")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if ar_count == 0 || busy {
                                        p.surface_elevated
                                    } else {
                                        p.warning_soft
                                    })
                                    .border_1()
                                    .border_color(if ar_count == 0 || busy {
                                        p.border
                                    } else {
                                        p.warning
                                    })
                                    .text_size(px(11.0))
                                    .text_color(if ar_count == 0 || busy {
                                        p.text_subtle
                                    } else {
                                        p.warning
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if ar_count == 0 {
                                            this.set_toast(
                                                "当前没有可清理的 Homebrew 孤儿依赖",
                                                cx,
                                            );
                                            return;
                                        }
                                        this.trigger_brew_autoremove(cx);
                                    }))
                                    .child(format!("清理孤儿依赖 ({})", ar_count)),
                            )
                            .child(
                                div()
                                    .id("btn-brew-cleanup")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(11.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_brew_cleanup(cx);
                                    }))
                                    .child(format!("清理缓存 ({})", cache_str)),
                            )
                            .child(
                                div()
                                    .id("btn-brew-refresh")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_brew_hub(cx);
                                    }))
                                    .child("刷新"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(filter_pill(
                                "bh-leaves",
                                BrewHubFilter::Leaves,
                                format!("主动安装 Formula ({})", filtered_leaves.len()),
                            ))
                            .child(filter_pill(
                                "bh-deps",
                                BrewHubFilter::AutoDeps,
                                format!("自动依赖 ({})", filtered_deps.len()),
                            ))
                            .child(filter_pill(
                                "bh-casks",
                                BrewHubFilter::Casks,
                                format!("已装 Cask ({})", filtered_casks.len()),
                            ))
                            .child(filter_pill(
                                "bh-svcs",
                                BrewHubFilter::Services,
                                format!("后台服务 ({})", filtered_services.len()),
                            ))
                            .child(filter_pill(
                                "bh-taps",
                                BrewHubFilter::Taps,
                                format!("Tap 源 ({})", filtered_taps.len()),
                            )),
                    )
                    .child(search_box),
            )
            .child(
                div()
                    .id("brew-hub-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(list_body),
            )
            .into_any_element()
    }
}
