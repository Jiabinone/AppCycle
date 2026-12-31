use appcycle_core::brew_manage::{
    BrewServiceAction, control_brew_service, inspect_brew_inventory, is_formula_pinned,
    run_brew_autoremove, run_brew_cleanup, uninstall_brew_package,
};
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};
use crate::ui::{badge, card};
use crate::views::roadmap_state::{BrewHubFilter, DiscoverSubTab, PendingRoadmapConfirm};

#[path = "brew_hub_view/doctor_ui.rs"]
mod doctor_ui;
#[path = "brew_hub_view/pin_info.rs"]
mod pin_info;
#[path = "brew_hub_view/service_logs.rs"]
mod service_logs;

impl AppCycleView {
    pub(crate) fn render_discover_sub_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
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
                pick_for(loc, "多源软件发现", "Discover"),
            ))
            .child(tab(
                "disc-sub-brew",
                DiscoverSubTab::BrewHub,
                i18n::tab_brew_console(loc),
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
                view.roadmap.brew_hub.brew_available = Some(inv.available);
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
        self.roadmap.brew_hub.busy_msg = Some(
            pick_for(
                current_locale(),
                "正在执行 brew autoremove…",
                "Running brew autoremove…",
            )
            .into(),
        );
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_brew_autoremove() })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Clean,
                            pick_for(loc, "Homebrew 孤儿依赖清理", "Homebrew Orphan Cleanup")
                                .into(),
                            msg.clone(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_autoremove_failed(loc, &e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_brew_cleanup(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg = Some(
            pick_for(
                current_locale(),
                "正在执行 brew cleanup…",
                "Running brew cleanup…",
            )
            .into(),
        );
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_brew_cleanup() })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Clean,
                            pick_for(loc, "Homebrew 缓存清理", "Homebrew Cache Cleanup").into(),
                            msg.clone(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_cleanup_failed(loc, &e), cx),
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
        self.roadmap.brew_hub.busy_msg = Some(i18n::busy_service(current_locale(), action, &name));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { control_brew_service(&name, action) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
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
                    Err(e) => view.set_toast(i18n::toast_service_failed(loc, &e), cx),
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
        self.roadmap.brew_hub.busy_msg = Some(i18n::busy_uninstall(current_locale(), &name));
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { uninstall_brew_package(&name, is_cask) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Uninstall,
                            msg.clone(),
                            i18n::tab_brew_console(loc).into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_uninstall_failed(loc, &e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_brew_hub_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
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
                        .child(pick_for(
                            loc,
                            "正在读取本地 Homebrew 主动包、依赖树、缓存与服务状态…",
                            "Loading local Homebrew leaves, dependencies, cache, and services…",
                        )),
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
                        .child(pick_for(
                            loc,
                            "点击加载本机 Homebrew 全景控制台（leaves 主动包 / 孤儿依赖 / 缓存 / services）",
                            "Click to load local Homebrew overview (leaves, orphans, cache, services)",
                        )),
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
                        .child(pick_for(loc, "立即载入", "Load Now")),
                )
                .into_any_element();
        };

        if !inv.available {
            return self.render_missing_brew_banner(false, cx);
        }

        let ar_count = inv.autoremove_candidates.len();
        let cache_str = format_size(inv.cache_bytes);
        let busy = hub.busy_msg.is_some();
        let kw_raw = hub.search.query.trim();
        let kw = kw_raw.to_lowercase();
        let match_str = |s: &str| kw.is_empty() || s.to_lowercase().contains(&kw);

        let leaves_matched: Vec<&String> = inv.leaves.iter().filter(|s| match_str(s)).collect();
        let deps_matched: Vec<&String> = inv.auto_deps.iter().filter(|s| match_str(s)).collect();
        let filtered_leaves =
            pin_info::filter_for_current_state(&leaves_matched, hub.filter, &inv.pinned_formulas);
        let filtered_deps =
            pin_info::filter_for_current_state(&deps_matched, hub.filter, &inv.pinned_formulas);
        let filtered_casks: Vec<&String> = inv.casks.iter().filter(|s| match_str(s)).collect();
        let filtered_services: Vec<&appcycle_core::brew_manage::BrewServiceEntry> = inv
            .services
            .iter()
            .filter(|s| match_str(&s.name) || match_str(&s.status) || match_str(&s.plist_path))
            .collect();
        let filtered_taps: Vec<&String> = inv.taps.iter().filter(|s| match_str(s)).collect();

        let mut render_removable = |row_pfx: &'static str,
                                    rm_pfx: &'static str,
                                    tag: &'static str,
                                    tag_bg: gpui::Rgba,
                                    tag_fg: gpui::Rgba,
                                    is_cask: bool,
                                    list: &[&String]| {
            list.iter()
                .enumerate()
                .map(|(i, pkg)| {
                    let pkg_c = (*pkg).clone();
                    let pinned = !is_cask && is_formula_pinned(&pkg_c, &inv.pinned_formulas);
                    pin_info::row_card((row_pfx, i), p)
                        .child(
                            pin_info::hstack(8.0)
                                .child(badge(tag, tag_bg, tag_fg))
                                .children(self.render_brew_pkg_pin_badge(
                                    &pkg_c,
                                    is_cask,
                                    &inv.pinned_formulas,
                                ))
                                .child(pin_info::txt(12.0, p.text, pkg_c.clone())),
                        )
                        .child(
                            pin_info::hstack(6.0)
                                .children(self.render_brew_uses_button(
                                    "brew-pkg-uses",
                                    i,
                                    &pkg_c,
                                    is_cask,
                                    cx,
                                ))
                                .child(self.render_brew_pkg_extra_buttons(
                                    row_pfx, i, &pkg_c, is_cask, pinned, cx,
                                ))
                                .child(
                                    div()
                                        .id((rm_pfx, i))
                                        .cursor_pointer()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(6.0))
                                        .bg(p.danger_soft)
                                        .text_size(px(11.0))
                                        .text_color(p.danger)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.roadmap.brew_hub.busy_msg.is_some() {
                                                this.set_toast(
                                                    i18n::toast_task_busy(current_locale()),
                                                    cx,
                                                );
                                                return;
                                            }
                                            this.roadmap.pending_confirm =
                                                Some(PendingRoadmapConfirm::BrewUninstall {
                                                    name: pkg_c.clone(),
                                                    is_cask,
                                                });
                                            cx.notify();
                                        }))
                                        .child(pick_for(loc, "卸载", "Uninstall")),
                                ),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>()
        };

        let mut list_body = match hub.filter {
            BrewHubFilter::Leaves => render_removable(
                "brew-leaf",
                "brew-leaf-rm",
                pick_for(loc, "主动安装", "Leaf"),
                p.accent_soft,
                p.accent_text,
                false,
                &filtered_leaves,
            ),
            BrewHubFilter::AutoDeps => filtered_deps
                .iter()
                .enumerate()
                .map(|(i, pkg)| {
                    let pkg_s = (*pkg).clone();
                    let orphan = inv.autoremove_candidates.iter().any(|x| x == *pkg);
                    let pinned = is_formula_pinned(&pkg_s, &inv.pinned_formulas);
                    let (kl, kbg, kfg) = if orphan {
                        (
                            pick_for(loc, "可清理孤儿依赖", "Orphan Dep"),
                            p.warning_soft,
                            p.warning,
                        )
                    } else {
                        (
                            pick_for(loc, "自动依赖", "Auto Dep"),
                            p.surface_elevated,
                            p.text_muted,
                        )
                    };
                    pin_info::row_card(("brew-dep", i), p)
                        .child(
                            pin_info::hstack(8.0)
                                .child(badge(kl, kbg, kfg))
                                .children(self.render_brew_pkg_pin_badge(
                                    &pkg_s,
                                    false,
                                    &inv.pinned_formulas,
                                ))
                                .child(pin_info::txt(12.0, p.text, pkg_s.clone())),
                        )
                        .child(
                            pin_info::hstack(6.0)
                                .flex_shrink_0()
                                .children(self.render_brew_uses_button(
                                    "brew-dep-uses",
                                    i,
                                    &pkg_s,
                                    false,
                                    cx,
                                ))
                                .child(self.render_brew_pkg_extra_buttons(
                                    "brew-dep", i, &pkg_s, false, pinned, cx,
                                )),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>(),
            BrewHubFilter::Casks => render_removable(
                "brew-cask",
                "brew-cask-rm",
                "Cask",
                p.success_soft,
                p.success,
                true,
                &filtered_casks,
            ),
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
                                    badge(i18n::badge_running(loc), p.success_soft, p.success)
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
                                .items_center()
                                .flex_shrink_0()
                                .gap(px(6.0))
                                .child(self.render_brew_service_diag_buttons(i, svc, cx))
                                .child(
                                    div()
                                        .id(("brew-svc-toggle", i))
                                        .cursor_pointer()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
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
                                        .child(if running {
                                            pick_for(loc, "停止", "Stop")
                                        } else {
                                            pick_for(loc, "启动", "Start")
                                        }),
                                )
                                .child(
                                    div()
                                        .id(("brew-svc-restart", i))
                                        .cursor_pointer()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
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
                                        .child(pick_for(loc, "重启", "Restart")),
                                ),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>(),
            BrewHubFilter::Taps => self.render_brew_taps_rows(&filtered_taps, cx),
        };

        let filter_counts = [
            ("bh-leaves", BrewHubFilter::Leaves, filtered_leaves.len()),
            ("bh-deps", BrewHubFilter::AutoDeps, filtered_deps.len()),
            ("bh-casks", BrewHubFilter::Casks, filtered_casks.len()),
            ("bh-svcs", BrewHubFilter::Services, filtered_services.len()),
            ("bh-taps", BrewHubFilter::Taps, filtered_taps.len()),
        ];
        if list_body.is_empty() {
            let other_hits: Vec<(BrewHubFilter, &'static str, usize)> = filter_counts
                .iter()
                .filter(|(_, f, cnt)| *f != hub.filter && *cnt > 0)
                .map(|(_, f, cnt)| (*f, i18n::hub_filter_label(loc, *f), *cnt))
                .collect();
            list_body.push(self.render_brew_hub_empty_state(kw_raw, other_hits, cx));
        }
        let export_actions = self.render_brewfile_export_actions(inv, cx);
        let doctor_btn = self.render_brew_doctor_button(cx);
        let doctor_card = self.render_brew_doctor_card(cx);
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
                    .flex_wrap()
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
                                    .child(i18n::hub_summary_title(
                                        loc,
                                        inv.leaves.len(),
                                        inv.auto_deps.len(),
                                        inv.casks.len(),
                                        inv.taps.len(),
                                    )),
                            )
                            .child(div().text_size(px(11.0)).text_color(p.text_muted).child(
                                hub.busy_msg.clone().unwrap_or_else(|| {
                                    i18n::hub_summary_subtitle(
                                        loc,
                                        &cache_str,
                                        &inv.cache_dir,
                                        ar_count,
                                    )
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .child(export_actions)
                            .child(doctor_btn)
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
                                                pick_for(
                                                    current_locale(),
                                                    "当前没有可清理的 Homebrew 孤儿依赖",
                                                    "No removable Homebrew orphan dependencies",
                                                ),
                                                cx,
                                            );
                                            return;
                                        }
                                        this.trigger_brew_autoremove(cx);
                                    }))
                                    .child(i18n::btn_clean_orphans(loc, ar_count)),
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
                                    .child(i18n::btn_clean_cache(loc, &cache_str)),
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
                                    .child(pick_for(loc, "刷新", "Refresh")),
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
                            .children(filter_counts.into_iter().map(|(id, f, cnt)| {
                                filter_pill(
                                    id,
                                    f,
                                    format!("{} ({})", i18n::hub_filter_label(loc, f), cnt),
                                )
                            }))
                            .children(self.render_brew_pinned_filter_pill(
                                hub.filter,
                                inv.pinned_formulas.len(),
                                cx,
                            )),
                    )
                    .child(search_box),
            )
            .children(doctor_card)
            .children(self.render_brew_info_inspector_card(cx))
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
