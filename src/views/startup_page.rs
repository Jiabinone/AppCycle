use appcycle_core::startup::{remove_startup_item, scan_startup_items, toggle_startup_item};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{AppEntry, HistoryKind, StartupItem, StartupScope};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, StartupFilter};
use crate::i18n::{current_locale, pick_for, startup as i18n};
use crate::ui::{app_icon, badge, card, checkbox, section_header, toggle_switch};
use crate::views::roadmap_state::StartupSubTab;

fn find_linked_app<'a>(item: &StartupItem, apps: &'a [AppEntry]) -> Option<&'a AppEntry> {
    if let Some(bundle_path) = item.linked_app_bundle_path() {
        let lower_bundle = bundle_path.to_lowercase();
        if let Some(app) = apps.iter().find(|a| a.path.to_lowercase() == lower_bundle) {
            return Some(app);
        }
    }
    let lower_label = item.name.to_lowercase();
    apps.iter().find(|a| {
        let bid = a.bundle_id.to_lowercase();
        !bid.is_empty() && (lower_label == bid || lower_label.starts_with(&format!("{}.", bid)))
    })
}

impl AppCycleView {
    pub(crate) fn render_startup_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        if self.roadmap.startup_tab != StartupSubTab::Launchd {
            let body: gpui::AnyElement = match self.roadmap.startup_tab {
                StartupSubTab::Btm => self.render_btm_tab_view(cx).into_any_element(),
                StartupSubTab::BrewServices => {
                    self.render_brew_services_tab_view(cx).into_any_element()
                }
                StartupSubTab::Extensions => self.render_extensions_tab_view(cx).into_any_element(),
                StartupSubTab::Launchd => div().into_any_element(),
            };
            return div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    i18n::page_title(loc),
                    i18n::page_subtitle_alt(loc).into(),
                    None,
                    p,
                ))
                .child(self.render_startup_sub_tabs(cx))
                .child(body)
                .into_any_element();
        }
        let total_count = self.startup_items.len();
        let enabled_count = self.startup_items.iter().filter(|i| i.enabled).count();
        let disabled_count = total_count.saturating_sub(enabled_count);
        let running_count = self
            .startup_items
            .iter()
            .filter(|i| i.running_pid.is_some())
            .count();
        let agent_count = self
            .startup_items
            .iter()
            .filter(|i| i.scope == StartupScope::UserAgent)
            .count();
        let daemon_count = self
            .startup_items
            .iter()
            .filter(|i| i.scope == StartupScope::SystemDaemon)
            .count();
        let missing_count = self
            .startup_items
            .iter()
            .filter(|i| i.missing_binary)
            .count();

        let filtered: Vec<&StartupItem> = self
            .startup_items
            .iter()
            .filter(|i| match self.startup_filter {
                StartupFilter::All => true,
                StartupFilter::Enabled => i.enabled,
                StartupFilter::Disabled => !i.enabled,
                StartupFilter::Running => i.running_pid.is_some(),
                StartupFilter::UserAgent => i.scope == StartupScope::UserAgent,
                StartupFilter::SystemDaemon => i.scope == StartupScope::SystemDaemon,
                StartupFilter::Missing => i.missing_binary,
            })
            .collect();

        let sub_tabs = self.render_startup_sub_tabs(cx);
        let batch_bar = self.render_startup_batch_bar(missing_count, cx);
        let filter_pill = |id: &'static str, filter: StartupFilter, label: String, danger: bool| {
            let active = self.startup_filter == filter;
            div()
                .id(id)
                .cursor_pointer()
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .border_1()
                .border_color(if active {
                    if danger { p.danger } else { p.accent }
                } else {
                    p.border
                })
                .bg(if active {
                    if danger { p.danger_soft } else { p.accent_soft }
                } else {
                    p.surface
                })
                .text_size(px(11.0))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    if danger { p.danger } else { p.accent_text }
                } else if danger {
                    p.danger
                } else {
                    p.text_muted
                })
                .hover(|s| s.bg(p.surface_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.startup_filter = filter;
                    cx.notify();
                }))
                .child(label)
        };

        let refresh_btn = div()
            .id("btn-startup-refresh")
            .cursor_pointer()
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border_strong)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .hover(|s| s.bg(p.surface_hover))
            .on_click(cx.listener(|_this, _, _, cx| {
                cx.spawn(async move |this, cx| {
                    let items = cx
                        .background_executor()
                        .spawn(async move { scan_startup_items() })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        let count = items.len();
                        view.startup_items = items;
                        view.set_toast(i18n::toast_refreshed_startup(current_locale(), count), cx);
                    });
                })
                .detach();
            }))
            .child(pick_for(loc, "刷新状态", "Refresh"))
            .into_any_element();

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(section_header(
                i18n::page_title(loc),
                i18n::page_subtitle_launchd(
                    loc,
                    total_count,
                    enabled_count,
                    running_count,
                    missing_count,
                ),
                Some(refresh_btn),
                p,
            ))
            .child(sub_tabs)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(filter_pill(
                        "sf-all",
                        StartupFilter::All,
                        i18n::startup_filter_label(loc, 0, total_count),
                        false,
                    ))
                    .child(filter_pill(
                        "sf-enabled",
                        StartupFilter::Enabled,
                        i18n::startup_filter_label(loc, 1, enabled_count),
                        false,
                    ))
                    .child(filter_pill(
                        "sf-disabled",
                        StartupFilter::Disabled,
                        i18n::startup_filter_label(loc, 2, disabled_count),
                        false,
                    ))
                    .child(filter_pill(
                        "sf-running",
                        StartupFilter::Running,
                        i18n::startup_filter_label(loc, 3, running_count),
                        false,
                    ))
                    .child(filter_pill(
                        "sf-agent",
                        StartupFilter::UserAgent,
                        i18n::startup_filter_label(loc, 4, agent_count),
                        false,
                    ))
                    .child(filter_pill(
                        "sf-daemon",
                        StartupFilter::SystemDaemon,
                        i18n::startup_filter_label(loc, 5, daemon_count),
                        false,
                    ))
                    .when(missing_count > 0, |d| {
                        d.child(filter_pill(
                            "sf-missing",
                            StartupFilter::Missing,
                            i18n::startup_filter_label(loc, 6, missing_count),
                            true,
                        ))
                    }),
            )
            .child(batch_bar)
            .child(
                div()
                    .id("startup-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .when(filtered.is_empty(), |d| {
                        d.child(
                            card(p)
                                .p(px(32.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .text_color(p.text_subtle)
                                .child(i18n::startup_empty(loc, self.startup_items.is_empty())),
                        )
                    })
                    .children(filtered.into_iter().map(|item| {
                        let id = item.id;
                        let protected = item.protected;
                        let is_batch_selected = self.roadmap.startup_selected_ids.contains(&id);
                        let missing = item.missing_binary;
                        let running_pid = item.running_pid;
                        let item_path = item.path.clone();
                        let item_path_finder = item.path.clone();
                        let item_for_delete = item.clone();
                        let linked_app = find_linked_app(item, &self.apps);
                        let linked_app_id = linked_app.map(|a| a.id);
                        let (fallback_text, fallback_color) = item.icon_style();
                        let icon_png = linked_app.and_then(|a| a.icon_png_path.clone());
                        let display_name = item.display_name();
                        let show_raw_label = display_name != item.name;
                        let source_badge = item.source_badge();
                        let scope_style = match item.scope {
                            StartupScope::UserAgent => (p.accent_soft, p.accent_text),
                            StartupScope::SystemDaemon => (p.warning_soft, p.warning),
                            StartupScope::LoginItem => (p.success_soft, p.success),
                        };
                        let status_dot_color = if missing {
                            p.danger
                        } else if running_pid.is_some() {
                            p.success
                        } else if item.enabled {
                            p.accent
                        } else {
                            p.text_subtle
                        };
                        let dim_text = !item.enabled && !missing && running_pid.is_none();

                        card(p)
                            .when(missing, |d| d.border_color(p.danger))
                            .px(px(12.0))
                            .py(px(10.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .when(!protected, |d| {
                                        d.child(
                                            div()
                                                .id(("st-chk", id))
                                                .cursor_pointer()
                                                .flex_shrink_0()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let set =
                                                        &mut this.roadmap.startup_selected_ids;
                                                    if !set.remove(&id) {
                                                        set.insert(id);
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(checkbox(is_batch_selected, p)),
                                        )
                                    })
                                    .child(app_icon(icon_png, fallback_text, fallback_color, 34.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .w(px(6.0))
                                                            .h(px(6.0))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .bg(status_dot_color),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(if dim_text {
                                                                p.text_muted
                                                            } else {
                                                                p.text
                                                            })
                                                            .child(display_name),
                                                    )
                                                    .when_some(source_badge, |d, src| {
                                                        d.child(badge(
                                                            src,
                                                            p.surface_elevated,
                                                            p.text_muted,
                                                        ))
                                                    })
                                                    .child(badge(
                                                        item.scope.label(),
                                                        scope_style.0,
                                                        scope_style.1,
                                                    ))
                                                    .when(missing, |d| {
                                                        d.child(badge(
                                                            pick_for(
                                                                loc,
                                                                "目标已失效",
                                                                "Missing Binary",
                                                            ),
                                                            p.danger_soft,
                                                            p.danger,
                                                        ))
                                                    })
                                                    .when_some(running_pid, |d, pid| {
                                                        d.child(badge(
                                                            i18n::badge_running_pid(loc, pid),
                                                            p.success_soft,
                                                            p.success,
                                                        ))
                                                    })
                                                    .when(protected, |d| {
                                                        d.child(badge(
                                                            pick_for(
                                                                loc,
                                                                "白名单锁定",
                                                                "Protected",
                                                            ),
                                                            p.track,
                                                            p.text_subtle,
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_muted)
                                                    .overflow_hidden()
                                                    .child(if show_raw_label {
                                                        format!(
                                                            "{} · {}",
                                                            item.name, item.description
                                                        )
                                                    } else {
                                                        item.description.clone()
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_subtle)
                                                    .overflow_hidden()
                                                    .child(format!(
                                                        "{} · {}",
                                                        item.publisher, item.path
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .when_some(linked_app_id, |d, aid| {
                                        d.child(
                                            div()
                                                .id(("startup-open-app", id))
                                                .cursor_pointer()
                                                .px(px(8.0))
                                                .py(px(4.0))
                                                .rounded(px(6.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_size(px(11.0))
                                                .text_color(p.accent_text)
                                                .hover(|s| s.border_color(p.accent))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.focus_app_in_list(aid, true, cx);
                                                }))
                                                .child(i18n::btn_app(loc)),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id(("startup-finder", id))
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .rounded(px(6.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .hover(|s| s.border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Err(err) =
                                                    reveal_in_finder(&item_path_finder)
                                                {
                                                    this.set_toast(err, cx);
                                                }
                                            }))
                                            .child("Finder"),
                                    )
                                    .when(!protected, |d| {
                                        d.child(
                                            div()
                                                .id(("startup-remove", id))
                                                .cursor_pointer()
                                                .px(px(8.0))
                                                .py(px(4.0))
                                                .rounded(px(6.0))
                                                .bg(if missing {
                                                    p.danger_soft
                                                } else {
                                                    p.surface_elevated
                                                })
                                                .border_1()
                                                .border_color(if missing {
                                                    p.danger
                                                } else {
                                                    p.border
                                                })
                                                .text_size(px(11.0))
                                                .text_color(if missing {
                                                    p.danger
                                                } else {
                                                    p.text_muted
                                                })
                                                .hover(|s| s.border_color(p.danger))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.startup_delete_confirm =
                                                        Some(item_for_delete.clone());
                                                    cx.notify();
                                                }))
                                                .child(i18n::btn_remove(loc)),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id(("startup-toggle", id))
                                            .pl(px(4.0))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if protected {
                                                    this.set_toast(
                                                        pick_for(
                                                            current_locale(),
                                                            "系统核心服务已受白名单保护",
                                                            "Protected system service cannot be modified",
                                                        ),
                                                        cx,
                                                    );
                                                    return;
                                                }
                                                let Some(idx) = this
                                                    .startup_items
                                                    .iter()
                                                    .position(|i| i.id == id)
                                                else {
                                                    return;
                                                };
                                                let target_enable =
                                                    !this.startup_items[idx].enabled;
                                                let label = this.startup_items[idx].name.clone();
                                                let path_bg = item_path.clone();
                                                let path_ui = item_path.clone();
                                                let label_bg = label.clone();
                                                cx.spawn(async move |this, cx| {
                                                    let res = cx
                                                        .background_executor()
                                                        .spawn(async move {
                                                            toggle_startup_item(
                                                                &path_bg,
                                                                &label_bg,
                                                                target_enable,
                                                            )
                                                        })
                                                        .await;
                                                    let _ = this.update(cx, |view, cx| match res {
                                                        Ok(()) => {
                                                            if let Some(slot) = view
                                                                .startup_items
                                                                .iter_mut()
                                                                .find(|i| i.id == id)
                                                            {
                                                                slot.enabled = target_enable;
                                                            }
                                                            let cur_loc = current_locale();
                                                            view.push_history(
                                                                HistoryKind::Config,
                                                                i18n::startup_toggle_history_title(
                                                                    cur_loc,
                                                                    target_enable,
                                                                    &label,
                                                                ),
                                                                i18n::startup_toggle_history_detail(
                                                                    cur_loc,
                                                                    &path_ui,
                                                                ),
                                                                None,
                                                            );
                                                            view.set_toast(
                                                                i18n::startup_toggle_toast(
                                                                    cur_loc,
                                                                    target_enable,
                                                                    &label,
                                                                ),
                                                                cx,
                                                            );
                                                        }
                                                        Err(err) => {
                                                            view.set_toast(err, cx);
                                                        }
                                                    });
                                                })
                                                .detach();
                                            }))
                                            .child(toggle_switch(item.enabled, protected, p)),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }

    pub(crate) fn render_startup_delete_modal(
        &self,
        item: &StartupItem,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let target_id = item.id;
        let target_path = item.path.clone();
        let target_label = item.name.clone();
        let display_name = item.display_name();
        let is_system = item.path.starts_with("/Library/");

        div()
            .id("startup-delete-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.startup_delete_confirm = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("startup-delete-card")
                    .occlude()
                    .w(px(440.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(i18n::startup_delete_title(loc, &display_name)),
                    )
                    .child(div().text_size(px(12.0)).text_color(p.text_muted).child(
                        i18n::startup_delete_desc(loc, is_system, self.settings.use_trash),
                    ))
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(target_path.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("startup-delete-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.startup_delete_confirm = None;
                                        cx.notify();
                                    }))
                                    .child(i18n::btn_cancel(loc)),
                            )
                            .child(
                                div()
                                    .id("startup-delete-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.startup_delete_confirm = None;
                                        let use_trash = this.settings.use_trash;
                                        let p_bg = target_path.clone();
                                        let l_bg = target_label.clone();
                                        let disp = display_name.clone();
                                        let p_hist = target_path.clone();
                                        cx.notify();
                                        cx.spawn(async move |this, cx| {
                                            let res = cx
                                                .background_executor()
                                                .spawn(async move {
                                                    remove_startup_item(&p_bg, &l_bg, use_trash)
                                                })
                                                .await;
                                            let _ = this.update(cx, |view, cx| match res {
                                                Ok(()) => {
                                                    view.startup_items
                                                        .retain(|i| i.id != target_id);
                                                    view.roadmap
                                                        .startup_selected_ids
                                                        .remove(&target_id);
                                                    let cur_loc = current_locale();
                                                    let permanent = is_system || !use_trash;
                                                    view.push_history(
                                                        HistoryKind::Clean,
                                                        i18n::startup_delete_history_title(
                                                            cur_loc, &disp,
                                                        ),
                                                        i18n::startup_delete_history_detail(
                                                            cur_loc, permanent, &p_hist,
                                                        ),
                                                        None,
                                                    );
                                                    view.set_toast(
                                                        i18n::startup_delete_toast(
                                                            cur_loc, permanent, &disp,
                                                        ),
                                                        cx,
                                                    );
                                                }
                                                Err(err) => view.set_toast(err, cx),
                                            });
                                        })
                                        .detach();
                                    }))
                                    .child(i18n::startup_delete_btn(
                                        loc,
                                        is_system,
                                        self.settings.use_trash,
                                    )),
                            ),
                    ),
            )
    }
}
