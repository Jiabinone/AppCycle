use appcycle_core::admin_session::admin_session_remaining_secs;
use appcycle_core::security_profile::{
    BtmEntry, btm_report::collect_cleanable_user_zombies, open_privacy_settings_pane,
};
use appcycle_core::trash::reveal_in_finder;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, startup as i18n};
use crate::ui::{app_icon, badge, card};
use crate::views::btm_actions::{btm_fallback_icon, format_btm_scope_label};
use crate::views::roadmap_state::{BtmFilter, PendingRoadmapConfirm};

impl AppCycleView {
    fn render_btm_item_row(
        &self,
        e: &BtmEntry,
        row_idx: usize,
        in_group: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let host_info = self.find_btm_host_app(e);
        let host_app_id = host_info.as_ref().map(|(id, _)| *id);
        let host_icon = e
            .icon_png_path
            .clone()
            .or_else(|| host_info.and_then(|(_, icon)| icon));
        let (fb_text, fb_color) = btm_fallback_icon(&e.name, e.is_zombie, e.is_enabled);
        let busy = self.roadmap.btm_busy;

        let dot_color = if e.is_zombie {
            p.danger
        } else if e.is_enabled {
            p.success
        } else {
            p.text_subtle
        };

        let linked_path = e.linked_startup_path.clone();
        let linked_label = e.linked_launchd.clone();
        let linked_enabled = e.linked_startup_enabled;
        let can_manage_launchd = linked_path.is_some() && linked_label.is_some();

        let reveal_path =
            (e.path_exists && e.url_path.starts_with('/')).then(|| e.url_path.clone());

        let type_zh = e.item_type_label();
        let sub_info = match (e.developer_name.is_empty(), e.url_path.is_empty()) {
            (false, false) => format!("{} · {}", e.developer_name, e.url_path),
            (true, false) => e.url_path.clone(),
            (false, true) => format!("{} · {}", e.developer_name, type_zh),
            (true, true) => type_zh.to_string(),
        };

        let inner = div()
            .id(("btm-row", row_idx))
            .flex_shrink_0()
            .px(px(12.0))
            .py(px(if in_group { 8.0 } else { 10.0 }))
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
                    .gap(px(10.0))
                    .when(!in_group, |d| {
                        d.child(app_icon(host_icon, fb_text, fb_color, 32.0))
                    })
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
                                            .bg(dot_color),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if !e.is_enabled && !e.is_zombie {
                                                p.text_muted
                                            } else {
                                                p.text
                                            })
                                            .child(e.name.clone()),
                                    )
                                    .child(if e.is_zombie {
                                        badge(
                                            i18n::btm_status_badge(loc, true, false),
                                            p.danger_soft,
                                            p.danger,
                                        )
                                    } else if e.is_enabled {
                                        badge(
                                            i18n::btm_status_badge(loc, false, true),
                                            p.success_soft,
                                            p.success,
                                        )
                                    } else {
                                        badge(
                                            i18n::btm_status_badge(loc, false, false),
                                            p.surface_elevated,
                                            p.text_muted,
                                        )
                                    })
                                    .when(can_manage_launchd, |d| {
                                        d.child(badge(
                                            pick_for(loc, "launchd 可直管", "launchd Managed"),
                                            p.accent_soft,
                                            p.accent_text,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(p.text_subtle)
                                    .overflow_hidden()
                                    .child(sub_info),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .when(!in_group, |d| {
                        d.when_some(host_app_id, |d2, aid| {
                            d2.child(
                                div()
                                    .id(("btm-open-app", row_idx))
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
                    })
                    .when_some(reveal_path, |d, rp| {
                        d.child(
                            div()
                                .id(("btm-finder", row_idx))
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
                                    if let Err(err) = reveal_in_finder(&rp) {
                                        this.set_toast(err, cx);
                                    }
                                }))
                                .child("Finder"),
                        )
                    })
                    .when(can_manage_launchd, |d| {
                        let lp = linked_path.clone().unwrap_or_default();
                        let ll = linked_label.clone().unwrap_or_default();
                        let lp2 = lp.clone();
                        let ll2 = ll.clone();
                        let is_sys = lp.starts_with("/Library/");
                        let cur_on = linked_enabled.unwrap_or(e.is_enabled);
                        let item_name = e.name.clone();
                        d.child(
                            div()
                                .id(("btm-toggle-ld", row_idx))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(if cur_on {
                                    p.warning_soft
                                } else {
                                    p.accent_soft
                                })
                                .border_1()
                                .border_color(if cur_on { p.warning } else { p.accent })
                                .text_size(px(11.0))
                                .text_color(if cur_on { p.warning } else { p.accent_text })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !busy {
                                        this.execute_btm_toggle_launchd(
                                            lp.clone(),
                                            ll.clone(),
                                            !cur_on,
                                            cx,
                                        );
                                    }
                                }))
                                .child(if cur_on {
                                    pick_for(loc, "禁用", "Disable")
                                } else {
                                    pick_for(loc, "启用", "Enable")
                                }),
                        )
                        .child(
                            div()
                                .id(("btm-del-ld", row_idx))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.danger_soft)
                                .border_1()
                                .border_color(p.danger)
                                .text_size(px(11.0))
                                .text_color(p.danger)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !busy {
                                        this.roadmap.pending_confirm =
                                            Some(PendingRoadmapConfirm::RemoveBtmLaunchd {
                                                name: item_name.clone(),
                                                path: lp2.clone(),
                                                label: ll2.clone(),
                                                is_system: is_sys,
                                            });
                                        cx.notify();
                                    }
                                }))
                                .child(pick_for(loc, "移除配置", "Remove")),
                        )
                    })
                    .when(!can_manage_launchd, |d| {
                        d.child(
                            div()
                                .id(("btm-sys-open", row_idx))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(10.0))
                                .text_color(p.text_subtle)
                                .hover(|s| s.border_color(p.accent).text_color(p.text))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Err(err) = open_privacy_settings_pane("login_items") {
                                        this.set_toast(err, cx);
                                    }
                                }))
                                .child(pick_for(loc, "系统设置切换 ↗", "System Settings ↗")),
                        )
                    }),
            );

        if in_group {
            inner.border_t_1().border_color(p.border).into_any_element()
        } else {
            card(p)
                .flex_shrink_0()
                .when(e.is_zombie, |d| d.border_color(p.danger))
                .child(inner)
                .into_any_element()
        }
    }

    pub(crate) fn render_btm_tab_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let admin_banner = self.render_ext_admin_banner(cx);
        let unlocked = admin_session_remaining_secs().is_some();

        // 尚未扫描且未解锁时，展示友好的按需解锁引导卡，避免切 Tab 就突兀弹系统密码框
        if !self.roadmap.btm_scanned_once && !self.roadmap.btm_loading {
            return div()
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .children(admin_banner)
                .child(
                    card(p)
                        .p(px(28.0))
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(pick_for(
                                    loc,
                                    "读取 macOS BTM 后台许可数据库",
                                    "Read macOS BTM Background Database",
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(p.text_muted)
                                .child(i18n::btm_guide_desc(loc)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("btn-btm-unlock-scan")
                                        .cursor_pointer()
                                        .px(px(14.0))
                                        .py(px(7.0))
                                        .rounded(px(8.0))
                                        .bg(p.accent)
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(0xffffff))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.refresh_btm_entries(cx);
                                        }))
                                        .child(i18n::btm_guide_btn_scan(loc, unlocked)),
                                )
                                .child(
                                    div()
                                        .id("btn-btm-guide-sys")
                                        .cursor_pointer()
                                        .px(px(12.0))
                                        .py(px(7.0))
                                        .rounded(px(8.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(12.0))
                                        .text_color(p.text_muted)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Err(e) =
                                                open_privacy_settings_pane("login_items")
                                            {
                                                this.set_toast(e, cx);
                                            }
                                        }))
                                        .child(pick_for(
                                            loc,
                                            "打开系统登录项设置 ↗",
                                            "Open Login Items Settings ↗",
                                        )),
                                ),
                        ),
                );
        }

        let all = &self.roadmap.btm_entries;
        let allowed_count = all.iter().filter(|e| e.is_enabled).count();
        let disabled_count = all.iter().filter(|e| !e.is_enabled && !e.is_zombie).count();
        let zombie_count = all.iter().filter(|e| e.is_zombie).count();

        let query_tokens: Vec<String> = self
            .roadmap
            .btm_search
            .query
            .trim()
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let has_query = !query_tokens.is_empty();

        let filtered: Vec<_> = all
            .iter()
            .filter(|e| {
                let pass_filter = match self.roadmap.btm_filter {
                    BtmFilter::All => true,
                    BtmFilter::Allowed => e.is_enabled,
                    BtmFilter::Disabled => !e.is_enabled && !e.is_zombie,
                    BtmFilter::Zombies => e.is_zombie,
                };
                if !pass_filter {
                    return false;
                }
                if query_tokens.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {} {} {} {}",
                    e.name,
                    e.developer_name,
                    e.host_app.as_deref().unwrap_or(""),
                    e.url_path,
                    e.linked_launchd.as_deref().unwrap_or(""),
                    i18n::btm_search_status_tokens(e.is_enabled),
                )
                .to_lowercase();
                query_tokens.iter().all(|t| hay.contains(t.as_str()))
            })
            .cloned()
            .collect();

        let grouped = self.roadmap.btm_grouped;
        let filters = [
            (
                BtmFilter::All,
                i18n::btm_filter_label(loc, 0, all.len()),
                false,
            ),
            (
                BtmFilter::Allowed,
                i18n::btm_filter_label(loc, 1, allowed_count),
                false,
            ),
            (
                BtmFilter::Disabled,
                i18n::btm_filter_label(loc, 2, disabled_count),
                false,
            ),
            (
                BtmFilter::Zombies,
                i18n::btm_filter_label(loc, 3, zombie_count),
                zombie_count > 0,
            ),
        ];

        let list_children: Vec<AnyElement> = if filtered.is_empty() {
            vec![
                card(p)
                    .p(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(i18n::btm_empty(loc, self.roadmap.btm_loading, has_query)),
                    )
                    .into_any_element(),
            ]
        } else if grouped {
            let groups = self.build_btm_groups(&filtered);
            let mut global_idx = 0usize;
            groups
                .into_iter()
                .enumerate()
                .map(|(gi, g)| {
                    let expanded = has_query || self.roadmap.btm_expanded_groups.contains(&g.key);
                    let collapsed = !expanded;
                    let toggle_key = g.key.clone();
                    let count = g.items.len();
                    let host_aid = g.host_app_id;

                    let rows: Vec<AnyElement> = if collapsed {
                        Vec::new()
                    } else {
                        g.items
                            .iter()
                            .map(|item| {
                                let idx = global_idx;
                                global_idx += 1;
                                self.render_btm_item_row(item, idx, true, cx)
                            })
                            .collect()
                    };

                    card(p)
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id(("btm-group-hdr", gi))
                                .flex_shrink_0()
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(9.0))
                                .when(collapsed, |d| d.rounded(px(10.0)))
                                .when(!collapsed, |d| d.rounded_t(px(10.0)))
                                .bg(p.surface_elevated)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let set = &mut this.roadmap.btm_expanded_groups;
                                    if !set.remove(&toggle_key) {
                                        set.insert(toggle_key.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(9.0))
                                        .child(
                                            div()
                                                .w(px(12.0))
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .child(if collapsed { "▸" } else { "▾" }),
                                        )
                                        .child(app_icon(
                                            g.host_icon,
                                            g.fallback_text,
                                            g.fallback_color,
                                            26.0,
                                        ))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text)
                                                .child(g.title),
                                        )
                                        .child(badge(
                                            i18n::item_count_badge(loc, count),
                                            p.surface,
                                            p.text_muted,
                                        ))
                                        .when(g.allowed_count > 0, |d| {
                                            d.child(badge(
                                                i18n::btm_group_allowed_badge(loc, g.allowed_count),
                                                p.success_soft,
                                                p.success,
                                            ))
                                        })
                                        .when(g.zombie_count > 0, |d| {
                                            d.child(badge(
                                                i18n::btm_group_zombie_badge(loc, g.zombie_count),
                                                p.danger_soft,
                                                p.danger,
                                            ))
                                        }),
                                )
                                .when_some(host_aid, |d, aid| {
                                    d.child(
                                        div()
                                            .id(("btm-grp-app", gi))
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .rounded(px(6.0))
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.0))
                                            .text_color(p.accent_text)
                                            .hover(|s| s.border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.focus_app_in_list(aid, true, cx);
                                            }))
                                            .child(i18n::btn_locate_host_app(loc)),
                                    )
                                }),
                        )
                        .children(rows)
                        .into_any_element()
                })
                .collect()
        } else {
            filtered
                .iter()
                .enumerate()
                .map(|(i, e)| self.render_btm_item_row(e, i, false, cx))
                .collect()
        };

        let btm_search_box = self.render_btm_search_box(cx);
        let scope_label =
            format_btm_scope_label(self.roadmap.btm_filter, &self.roadmap.btm_search.query, loc);
        let cleanable_zombies = collect_cleanable_user_zombies(all).len();
        let audit_toolbar =
            self.render_btm_audit_toolbar_buttons(&filtered, scope_label, cleanable_zombies, cx);

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .children(admin_banner)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div().flex().flex_wrap().gap(px(6.0)).children(
                            filters
                                .into_iter()
                                .enumerate()
                                .map(|(i, (f, label, is_warn))| {
                                    let active = self.roadmap.btm_filter == f;
                                    div()
                                        .id(("btm-filter", i))
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(if active {
                                            if is_warn { p.danger } else { p.accent }
                                        } else {
                                            p.border
                                        })
                                        .bg(if active {
                                            if is_warn {
                                                p.danger_soft
                                            } else {
                                                p.accent_soft
                                            }
                                        } else {
                                            p.surface
                                        })
                                        .text_size(px(11.0))
                                        .text_color(if active {
                                            if is_warn { p.danger } else { p.accent_text }
                                        } else {
                                            p.text_muted
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.roadmap.btm_filter = f;
                                            cx.notify();
                                        }))
                                        .child(label)
                                }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(btm_search_box)
                            .child(audit_toolbar)
                            .child(
                                div()
                                    .id("btn-btm-group-toggle")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(if grouped { p.accent_soft } else { p.surface })
                                    .border_1()
                                    .border_color(if grouped { p.accent } else { p.border })
                                    .text_size(px(11.0))
                                    .text_color(if grouped { p.accent_text } else { p.text_muted })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.roadmap.btm_grouped = !this.roadmap.btm_grouped;
                                        cx.notify();
                                    }))
                                    .child(i18n::group_toggle_label(loc, grouped)),
                            )
                            .child(
                                div()
                                    .id("btn-btm-reset")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger_soft)
                                    .border_1()
                                    .border_color(p.danger)
                                    .text_size(px(11.0))
                                    .text_color(p.danger)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.roadmap.btm_busy {
                                            this.roadmap.pending_confirm =
                                                Some(PendingRoadmapConfirm::ResetBtmDatabase);
                                            cx.notify();
                                        }
                                    }))
                                    .child(pick_for(loc, "重置 BTM", "Reset BTM")),
                            )
                            .child(
                                div()
                                    .id("btn-btm-sys")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.border_color(p.accent))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Err(e) = open_privacy_settings_pane("login_items") {
                                            this.set_toast(e, cx);
                                        }
                                    }))
                                    .child(i18n::btn_system_settings(loc)),
                            )
                            .child(
                                div()
                                    .id("btn-btm-refresh")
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
                                        this.refresh_btm_entries(cx);
                                    }))
                                    .child(if self.roadmap.btm_loading {
                                        pick_for(loc, "解析中…", "Parsing…")
                                    } else {
                                        pick_for(loc, "刷新 BTM", "Refresh BTM")
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .id("btm-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(if grouped { 10.0 } else { 8.0 }))
                    .children(list_children),
            )
    }
}
