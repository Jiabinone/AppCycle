use std::collections::BTreeMap;
use std::path::PathBuf;

use appcycle_core::extensions::{ExtensionItem, ExtensionKind, ExtensionStateTone};
use appcycle_core::extensions_clean::{matches_extension_query, summarize_extensions};
use appcycle_core::security_profile::open_privacy_settings_pane;
use appcycle_core::trash::reveal_in_finder;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, startup as i18n};
use crate::theme::Palette;
use crate::ui::{app_icon, badge, card};
use crate::views::roadmap_state::PendingRoadmapConfirm;

#[path = "extensions_view/ops_ui.rs"]
mod ops_ui;
#[path = "extensions_view/report_actions.rs"]
mod report_actions;

fn kind_badge_colors(kind: ExtensionKind, p: Palette) -> (gpui::Rgba, gpui::Rgba) {
    match kind {
        ExtensionKind::SystemExtension => (p.warning_soft, p.warning),
        ExtensionKind::AppPlugin => (p.accent_soft, p.accent_text),
        ExtensionKind::BrowserExtension => (p.success_soft, p.success),
        ExtensionKind::InputMethod => (p.surface_elevated, p.accent_text),
        ExtensionKind::QuickLookOrSpotlight => (p.surface_elevated, p.text_muted),
    }
}

fn state_colors(tone: ExtensionStateTone, p: Palette) -> (gpui::Rgba, gpui::Rgba, gpui::Rgba) {
    match tone {
        ExtensionStateTone::Active => (p.success, p.success_soft, p.success),
        ExtensionStateTone::Enabled => (p.accent, p.accent_soft, p.accent_text),
        ExtensionStateTone::Neutral => (p.text_subtle, p.surface_elevated, p.text_muted),
        ExtensionStateTone::Disabled => (p.text_subtle, p.track, p.text_subtle),
    }
}

struct ExtensionGroup {
    key: String,
    title: String,
    host_app_id: Option<usize>,
    host_icon: Option<PathBuf>,
    fallback_text: String,
    fallback_color: u32,
    has_system_ext: bool,
    has_orphan: bool,
    items: Vec<ExtensionItem>,
}

impl AppCycleView {
    fn find_extension_host_app(&self, item: &ExtensionItem) -> Option<(usize, Option<PathBuf>)> {
        if let Some(ref bid) = item.host_bundle_id
            && let Some(app) = self
                .apps
                .iter()
                .find(|a| a.bundle_id.eq_ignore_ascii_case(bid))
        {
            return Some((app.id, app.icon_png_path.clone()));
        }
        if let Some(ref host_name) = item.host_app
            && let Some(app) = self
                .apps
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(host_name))
        {
            return Some((app.id, app.icon_png_path.clone()));
        }
        None
    }

    fn render_extension_item_row(
        &self,
        e: &ExtensionItem,
        row_idx: usize,
        in_group: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let host_info = self.find_extension_host_app(e);
        let host_app_id = host_info.as_ref().map(|(id, _)| *id);
        let icon_png = e
            .icon_png_path
            .clone()
            .or_else(|| host_info.and_then(|(_, icon)| icon));
        let (fallback_text, fallback_color) = e.icon_fallback();
        let (kind_bg, kind_fg) = kind_badge_colors(e.kind, p);
        let (state_label, tone) = e.state_display();
        let (dot_color, st_bg, st_fg) = state_colors(tone, p);
        let dim_text = tone == ExtensionStateTone::Disabled;
        let is_orphan = e.orphan_residual;
        let is_removable = e.is_removable();
        let is_system = e.is_system_scope();
        let busy = self.roadmap.extensions_busy;
        let path_rev = e.path.clone();
        let path_del = e.path.clone();
        let name_del = e.name.clone();
        let icon_size = if in_group { 30.0 } else { 34.0 };

        let show_state_badge = e.kind != ExtensionKind::BrowserExtension;
        let browser_badge = (e.kind == ExtensionKind::BrowserExtension).then(|| e.state.clone());
        let host_badge = (!in_group && e.kind != ExtensionKind::BrowserExtension)
            .then(|| e.host_app.clone())
            .flatten();

        let inner = div()
            .id(("ext-row", row_idx))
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
                    .gap(px(11.0))
                    .child(app_icon(icon_png, fallback_text, fallback_color, icon_size))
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
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if dim_text {
                                                p.text_muted
                                            } else {
                                                p.text
                                            })
                                            .child(e.name.clone()),
                                    )
                                    .child(badge(e.kind.label(), kind_bg, kind_fg))
                                    .when_some(browser_badge, |d, b| {
                                        d.child(badge(b, p.surface_elevated, p.text_muted))
                                    })
                                    .when(!e.version.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(p.text_subtle)
                                                .child(format!("v{}", e.version)),
                                        )
                                    })
                                    .when(show_state_badge, |d| {
                                        d.child(badge(state_label, st_bg, st_fg))
                                    })
                                    .when(is_orphan, |d| {
                                        d.child(badge(
                                            pick_for(loc, "未匹配宿主", "No Host"),
                                            p.warning_soft,
                                            p.warning,
                                        ))
                                    })
                                    .when_some(host_badge, |d, h| {
                                        d.child(badge(
                                            i18n::ext_badge_host(loc, &h),
                                            p.surface_elevated,
                                            p.text_muted,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .overflow_hidden()
                                    .child(e.identifier.clone()),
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
                                    .id(("ext-open-app", row_idx))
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
                    .when_some(path_rev, |d, rp| {
                        d.child(
                            div()
                                .id(("ext-finder", row_idx))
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
                    .children(self.render_app_plugin_toggle_btn(e, row_idx, cx))
                    .when(is_removable, |d| {
                        d.when_some(path_del, |d2, rp| {
                            d2.child(
                                div()
                                    .id(("ext-remove", row_idx))
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(if is_orphan {
                                        p.danger_soft
                                    } else {
                                        p.surface_elevated
                                    })
                                    .border_1()
                                    .border_color(if is_orphan { p.danger } else { p.border })
                                    .text_size(px(11.0))
                                    .text_color(if is_orphan { p.danger } else { p.text_muted })
                                    .hover(|s| s.border_color(p.danger))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if busy {
                                            return;
                                        }
                                        this.roadmap.pending_confirm =
                                            Some(PendingRoadmapConfirm::RemoveExtension {
                                                name: name_del.clone(),
                                                path: rp.clone(),
                                                is_system,
                                                is_orphan,
                                            });
                                        cx.notify();
                                    }))
                                    .child(if busy {
                                        pick_for(loc, "处理中…", "Working…")
                                    } else {
                                        i18n::btn_remove(loc)
                                    }),
                            )
                        })
                    }),
            );

        if in_group {
            inner.border_t_1().border_color(p.border).into_any_element()
        } else {
            card(p)
                .flex_shrink_0()
                .when(is_orphan, |d| d.border_color(p.danger))
                .child(inner)
                .into_any_element()
        }
    }

    fn build_extension_groups(&self, items: &[ExtensionItem]) -> Vec<ExtensionGroup> {
        let mut map: BTreeMap<String, Vec<ExtensionItem>> = BTreeMap::new();
        for item in items {
            let key = item
                .host_app
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "__standalone__".into());
            map.entry(key).or_default().push(item.clone());
        }
        let mut groups: Vec<ExtensionGroup> = map
            .into_iter()
            .map(|(key, group_items)| {
                let is_standalone = key == "__standalone__";
                let title = if is_standalone {
                    pick_for(
                        current_locale(),
                        "独立扩展与系统插件",
                        "Standalone & System Plugins",
                    )
                    .into()
                } else {
                    key.clone()
                };
                let first = group_items.first();
                let host_info = first.and_then(|e| self.find_extension_host_app(e));
                let host_app_id = host_info.as_ref().map(|(id, _)| *id);
                let host_icon = host_info
                    .and_then(|(_, icon)| icon)
                    .or_else(|| first.and_then(|e| e.icon_png_path.clone()));
                let (fallback_text, fallback_color) = if is_standalone {
                    ("EX".into(), 0x475569)
                } else {
                    first
                        .map(|e| e.icon_fallback())
                        .unwrap_or_else(|| ("EX".into(), 0x2563eb))
                };
                let has_system_ext = group_items
                    .iter()
                    .any(|e| e.kind == ExtensionKind::SystemExtension);
                let has_orphan = group_items.iter().any(|e| e.orphan_residual);
                ExtensionGroup {
                    key,
                    title,
                    host_app_id,
                    host_icon,
                    fallback_text,
                    fallback_color,
                    has_system_ext,
                    has_orphan,
                    items: group_items,
                }
            })
            .collect();

        groups.sort_by(|a, b| {
            let a_stand = a.key == "__standalone__";
            let b_stand = b.key == "__standalone__";
            a_stand
                .cmp(&b_stand)
                .then_with(|| b.has_system_ext.cmp(&a.has_system_ext))
                .then_with(|| b.items.len().cmp(&a.items.len()))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        groups
    }

    pub(crate) fn filtered_extensions(&self) -> Vec<ExtensionItem> {
        let query = self.roadmap.extensions_search.query.trim();
        self.roadmap
            .extensions
            .iter()
            .filter(|e| {
                if self.roadmap.extensions_filter.is_some()
                    && self.roadmap.extensions_filter != Some(e.kind)
                {
                    return false;
                }
                matches_extension_query(e, query)
            })
            .cloned()
            .collect()
    }

    pub(crate) fn render_extensions_tab_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let all = &self.roadmap.extensions;
        let summary = summarize_extensions(all);
        let has_query = !self.roadmap.extensions_search.query.trim().is_empty();
        let filtered = self.filtered_extensions();
        let has_filtered = !filtered.is_empty();
        let grouped = self.roadmap.extensions_grouped;

        let kinds = [
            (None, i18n::ext_filter_label(loc, 0, all.len())),
            (
                Some(ExtensionKind::SystemExtension),
                i18n::ext_filter_label(
                    loc,
                    1,
                    all.iter()
                        .filter(|e| e.kind == ExtensionKind::SystemExtension)
                        .count(),
                ),
            ),
            (
                Some(ExtensionKind::AppPlugin),
                i18n::ext_filter_label(
                    loc,
                    2,
                    all.iter()
                        .filter(|e| e.kind == ExtensionKind::AppPlugin)
                        .count(),
                ),
            ),
            (
                Some(ExtensionKind::BrowserExtension),
                i18n::ext_filter_label(
                    loc,
                    3,
                    all.iter()
                        .filter(|e| e.kind == ExtensionKind::BrowserExtension)
                        .count(),
                ),
            ),
            (
                Some(ExtensionKind::InputMethod),
                i18n::ext_filter_label(
                    loc,
                    4,
                    all.iter()
                        .filter(|e| e.kind == ExtensionKind::InputMethod)
                        .count(),
                ),
            ),
            (
                Some(ExtensionKind::QuickLookOrSpotlight),
                i18n::ext_filter_label(
                    loc,
                    5,
                    all.iter()
                        .filter(|e| e.kind == ExtensionKind::QuickLookOrSpotlight)
                        .count(),
                ),
            ),
        ];

        let list_children: Vec<AnyElement> = if filtered.is_empty() {
            vec![
                card(p)
                    .p(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().text_size(px(12.0)).text_color(p.text_muted).child(
                        i18n::ext_empty(loc, self.roadmap.extensions_loading, has_query),
                    ))
                    .into_any_element(),
            ]
        } else if grouped {
            let groups = self.build_extension_groups(&filtered);
            let mut global_idx = 0usize;
            groups
                .into_iter()
                .enumerate()
                .map(|(gi, g)| {
                    // 默认全部收缩；点击分组头展开/收起；有搜索词时自动展开命中的分组
                    let expanded =
                        has_query || self.roadmap.extensions_expanded_groups.contains(&g.key);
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
                                self.render_extension_item_row(item, idx, true, cx)
                            })
                            .collect()
                    };

                    card(p)
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id(("ext-group-hdr", gi))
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
                                    let set = &mut this.roadmap.extensions_expanded_groups;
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
                                        .when(g.has_system_ext, |d| {
                                            d.child(badge(
                                                pick_for(loc, "含系统扩展", "System Ext"),
                                                p.warning_soft,
                                                p.warning,
                                            ))
                                        })
                                        .when(g.has_orphan, |d| {
                                            d.child(badge(
                                                pick_for(loc, "含未匹配宿主", "Unmatched Host"),
                                                p.warning_soft,
                                                p.warning,
                                            ))
                                        }),
                                )
                                .when_some(host_aid, |d, aid| {
                                    d.child(
                                        div()
                                            .id(("ext-grp-app", gi))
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
                .map(|(i, e)| self.render_extension_item_row(e, i, false, cx))
                .collect()
        };

        let admin_banner = self.render_ext_admin_banner(cx);
        let ext_search_box = self.render_ext_search_box(cx);
        let report_actions = self.render_extensions_report_actions(has_filtered, cx);
        let orphan_batch_btn = self.render_orphan_batch_toolbar_button(all, cx);
        let orphan_confirm_bar = self.render_orphan_batch_confirm_bar(all, cx);
        let orphan_pill = (summary.orphan_count > 0)
            .then(|| self.render_orphan_quick_filter_pill(summary.orphan_count, cx));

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
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .children(kinds.into_iter().enumerate().map(|(i, (k, label))| {
                                let active = self.roadmap.extensions_filter == k;
                                div()
                                    .id(("ext-filter", i))
                                    .cursor_pointer()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .bg(if active { p.accent_soft } else { p.surface })
                                    .text_size(px(11.0))
                                    .text_color(if active { p.accent_text } else { p.text_muted })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.roadmap.extensions_filter = k;
                                        cx.notify();
                                    }))
                                    .child(label)
                            }))
                            .children(orphan_pill),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(ext_search_box)
                            .children(orphan_batch_btn)
                            .child(report_actions)
                            .child(
                                div()
                                    .id("btn-ext-group-toggle")
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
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
                                        this.roadmap.extensions_grouped =
                                            !this.roadmap.extensions_grouped;
                                        cx.notify();
                                    }))
                                    .child(i18n::group_toggle_label(loc, grouped)),
                            )
                            .child(
                                div()
                                    .id("btn-ext-sys-settings")
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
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
                                        if let Err(err) = open_privacy_settings_pane("login_items")
                                        {
                                            this.set_toast(err, cx);
                                        }
                                    }))
                                    .child(i18n::btn_system_settings(loc)),
                            )
                            .child(
                                div()
                                    .id("btn-ext-refresh")
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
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
                                        this.refresh_extensions(cx);
                                    }))
                                    .child(if self.roadmap.extensions_loading {
                                        pick_for(loc, "扫描中…", "Scanning…")
                                    } else {
                                        pick_for(loc, "刷新扩展", "Refresh")
                                    }),
                            ),
                    ),
            )
            .children(orphan_confirm_bar)
            .child(
                div()
                    .id("ext-scroll")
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
