use std::collections::HashMap;

use appcycle_core::cleanup::{
    cleanup_group_label, is_messaging_cache, is_safe_for_auto_clean, matches_running_app,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{CleanupItem, CleanupKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{cleanup as i18n, current_locale};
use crate::ui::{badge, card, checkbox, progress_bar, section_header};
use crate::views::roadmap_state::CleanupSubTab;

impl AppCycleView {
    pub(crate) fn render_cleanup_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        if self.roadmap.cleanup_tab != CleanupSubTab::System {
            let body: gpui::AnyElement = match self.roadmap.cleanup_tab {
                CleanupSubTab::ProjectPurge => self.render_purge_view(cx).into_any_element(),
                CleanupSubTab::SpaceLens => self.render_space_lens_view(cx).into_any_element(),
                CleanupSubTab::LargeFiles => self.render_large_files_view(cx).into_any_element(),
                CleanupSubTab::ApfsSnapshots => {
                    self.render_apfs_snapshots_view(cx).into_any_element()
                }
                CleanupSubTab::System => div().into_any_element(),
            };
            return div()
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .overflow_hidden()
                .child(section_header(
                    i18n::page_title(loc),
                    i18n::page_subtitle_alt(loc).into(),
                    None,
                    p,
                ))
                .child(self.render_cleanup_sub_tabs(cx))
                .child(body)
                .into_any_element();
        }
        let selected_bytes: u64 = self
            .cleanup_items
            .iter()
            .filter(|i| i.selected)
            .map(|i| i.size_bytes)
            .sum();
        let selected_count = self.cleanup_items.iter().filter(|i| i.selected).count();

        let count_all = self.cleanup_items.len();
        let cnt = |k: CleanupKind| self.cleanup_items.iter().filter(|i| i.kind == k).count();
        let (count_cache, count_orphan, count_installer) = (
            cnt(CleanupKind::Cache),
            cnt(CleanupKind::Orphan),
            cnt(CleanupKind::Installer),
        );
        let (count_ai, count_xcode, count_container) = (
            cnt(CleanupKind::AiModel),
            cnt(CleanupKind::Xcode),
            cnt(CleanupKind::Container),
        );

        let mut tabs = vec![
            (None, i18n::filter_all(loc, count_all)),
            (
                Some(CleanupKind::Cache),
                i18n::filter_cache(loc, count_cache),
            ),
            (
                Some(CleanupKind::Orphan),
                i18n::filter_orphan(loc, count_orphan),
            ),
            (
                Some(CleanupKind::Installer),
                i18n::filter_installer(loc, count_installer),
            ),
        ];
        if count_ai > 0 {
            tabs.push((Some(CleanupKind::AiModel), i18n::filter_ai(loc, count_ai)));
        }
        if count_xcode > 0 {
            tabs.push((
                Some(CleanupKind::Xcode),
                i18n::filter_xcode(loc, count_xcode),
            ));
        }
        if count_container > 0 {
            tabs.push((
                Some(CleanupKind::Container),
                i18n::filter_container(loc, count_container),
            ));
        }

        let items: Vec<CleanupItem> = self
            .cleanup_items
            .iter()
            .filter(|i| self.cleanup_filter.is_none() || self.cleanup_filter == Some(i.kind))
            .cloned()
            .collect();
        let visible_selected_count = items.iter().filter(|i| i.selected).count();
        let hidden_selected_count = selected_count.saturating_sub(visible_selected_count);
        let visible_ids: Vec<usize> = items.iter().map(|i| i.id).collect();
        let current_filter = self.cleanup_filter;

        // 按分类智能分组（保留按大小降序的组顺序）
        let mut group_order: Vec<&'static str> = Vec::new();
        let mut groups: HashMap<&'static str, Vec<CleanupItem>> = HashMap::new();
        for item in &items {
            let grp = cleanup_group_label(item);
            if !groups.contains_key(grp) {
                group_order.push(grp);
            }
            groups.entry(grp).or_default().push(item.clone());
        }

        let running_apps: Vec<(String, String)> = self
            .apps
            .iter()
            .filter(|a| a.running)
            .map(|a| (a.name.clone(), a.bundle_id.clone()))
            .collect();

        // 空间占用 Top 5 应用可视化排行
        let mut top_apps = self.apps.clone();
        top_apps.sort_by_key(|a| std::cmp::Reverse(a.total_size_bytes()));
        top_apps.truncate(5);
        let max_app_bytes = top_apps
            .first()
            .map(|a| a.total_size_bytes())
            .unwrap_or(1)
            .max(1);

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .overflow_hidden()
            .child(section_header(
                i18n::page_title(loc),
                i18n::page_subtitle_system(loc).into(),
                None,
                p,
            ))
            .child(self.render_cleanup_sub_tabs(cx))
            .child(
                card(p)
                    .p(px(16.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(p.text_subtle)
                                            .child(i18n::selected_reclaimable(loc, selected_count)),
                                    )
                                    .when(hidden_selected_count > 0, |d| {
                                        d.child(badge(
                                            i18n::hidden_selected_badge(loc, hidden_selected_count),
                                            p.warning_soft,
                                            p.warning,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.accent_text)
                                    .child(format_size(selected_bytes)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-select-safe-caches")
                                    .cursor_pointer()
                                    .px(px(11.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let running: Vec<(String, String)> = this
                                            .apps
                                            .iter()
                                            .filter(|a| a.running)
                                            .map(|a| (a.name.clone(), a.bundle_id.clone()))
                                            .collect();
                                        let mut cnt = 0usize;
                                        for item in &mut this.cleanup_items {
                                            if (current_filter.is_none()
                                                || current_filter == Some(item.kind))
                                                && is_safe_for_auto_clean(item, &running)
                                            {
                                                item.selected = true;
                                                cnt += 1;
                                            }
                                        }
                                        this.set_toast(
                                            i18n::toast_selected_safe_caches(current_locale(), cnt),
                                            cx,
                                        );
                                    }))
                                    .child(i18n::btn_select_safe_caches(loc)),
                            )
                            .child(
                                div()
                                    .id("btn-select-visible")
                                    .cursor_pointer()
                                    .px(px(11.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.select_visible_cleanup_non_special(&visible_ids, cx);
                                    }))
                                    .child(i18n::btn_select_visible(loc)),
                            )
                            .when(selected_count > 0, |d| {
                                d.child(
                                    div()
                                        .id("btn-clear-clean-selection")
                                        .cursor_pointer()
                                        .px(px(11.0))
                                        .py(px(7.0))
                                        .rounded(px(8.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(12.0))
                                        .text_color(p.text_muted)
                                        .hover(|s| s.bg(p.surface_hover))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            for item in &mut this.cleanup_items {
                                                item.selected = false;
                                            }
                                            cx.notify();
                                        }))
                                        .child(i18n::btn_clear_selection(loc)),
                                )
                            })
                            .child(
                                div()
                                    .id("btn-run-clean")
                                    .cursor_pointer()
                                    .px(px(16.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(if selected_count > 0 {
                                        if self.settings.use_trash {
                                            p.accent
                                        } else {
                                            p.danger
                                        }
                                    } else {
                                        p.track
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if selected_count > 0 {
                                        rgb(0xffffff)
                                    } else {
                                        p.text_subtle
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.cleanup_items.iter().any(|i| i.selected) {
                                            this.cleanup_modal_open = true;
                                            cx.notify();
                                        } else {
                                            this.set_toast(
                                                i18n::toast_select_items_first(current_locale()),
                                                cx,
                                            );
                                        }
                                    }))
                                    .child(i18n::btn_run_clean(
                                        loc,
                                        self.settings.use_trash,
                                        selected_count,
                                    )),
                            ),
                    ),
            )
            // 空间占用 Top 5 排行卡片（默认收起，点击应用可跳转至详情）
            .when(!top_apps.is_empty(), |d| {
                let expanded = self.top_apps_expanded;
                let top_summary = i18n::top_apps_summary(
                    loc,
                    &top_apps[0].name,
                    &format_size(top_apps[0].total_size_bytes()),
                );
                d.child(
                    card(p)
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .gap(if expanded { px(8.0) } else { px(0.0) })
                        .child(
                            div()
                                .id("top-apps-toggle")
                                .cursor_pointer()
                                .px(px(4.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(p.surface_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.top_apps_expanded = !this.top_apps_expanded;
                                    cx.notify();
                                }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .child(if expanded { "▾" } else { "▸" }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text_muted)
                                                .child(i18n::top_apps_title(loc, expanded)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .when(!expanded, |dd| {
                                            dd.child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_subtle)
                                                    .child(top_summary),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .child(i18n::collapse_toggle(loc, expanded)),
                                        ),
                                ),
                        )
                        .when(expanded, |dd| {
                            dd.children(top_apps.into_iter().map(|app| {
                                let sz = app.total_size_bytes();
                                let ratio = (sz as f32 / max_app_bytes as f32).clamp(0.04, 1.0);
                                let app_id = app.id;
                                div()
                                    .id(("top-app", app_id))
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.focus_app_in_list(app_id, true, cx);
                                    }))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .w(px(130.0))
                                            .flex_shrink_0()
                                            .text_size(px(12.0))
                                            .text_color(p.text)
                                            .overflow_hidden()
                                            .child(app.name),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(progress_bar(ratio, p.accent, p, 6.0)),
                                    )
                                    .child(
                                        div()
                                            .w(px(72.0))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(format_size(sz)),
                                    )
                            }))
                        }),
                )
            })
            .child(div().flex().items_center().gap(px(6.0)).children(
                tabs.into_iter().enumerate().map(|(i, (k, label))| {
                    let active = self.cleanup_filter == k;
                    div()
                        .id(("clean-tab", i))
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(999.0))
                        .bg(if active { p.accent_soft } else { p.surface })
                        .border_1()
                        .border_color(if active { p.accent } else { p.border })
                        .text_size(px(12.0))
                        .text_color(if active { p.accent_text } else { p.text_muted })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.cleanup_filter = k;
                            cx.notify();
                        }))
                        .child(label)
                }),
            ))
            .child(
                card(p)
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("clean-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .when(items.is_empty(), |d| {
                                d.child(
                                    div()
                                        .py(px(40.0))
                                        .flex()
                                        .justify_center()
                                        .text_size(px(13.0))
                                        .text_color(p.text_subtle)
                                        .child(i18n::empty_category(loc)),
                                )
                            })
                            .children(group_order.into_iter().enumerate().map(|(g_idx, grp)| {
                                let grp_items = groups.remove(grp).unwrap_or_default();
                                let grp_bytes: u64 = grp_items.iter().map(|i| i.size_bytes).sum();
                                let grp_count = grp_items.len();
                                let grp_ids: Vec<usize> = grp_items.iter().map(|i| i.id).collect();
                                let grp_all_selected =
                                    !grp_items.is_empty() && grp_items.iter().all(|i| i.selected);
                                let collapsed = self.cleanup_collapsed_groups.contains(grp);
                                let grp_key_toggle = grp.to_string();

                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .id(("clean-grp-hdr", g_idx))
                                            .cursor_pointer()
                                            .px(px(10.0))
                                            .py(px(7.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .hover(|s| s.bg(p.surface_hover))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !this
                                                    .cleanup_collapsed_groups
                                                    .remove(&grp_key_toggle)
                                                {
                                                    this.cleanup_collapsed_groups
                                                        .insert(grp_key_toggle.clone());
                                                }
                                                cx.notify();
                                            }))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .child(if collapsed {
                                                                "▸"
                                                            } else {
                                                                "▾"
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(grp),
                                                    )
                                                    .child(badge(
                                                        i18n::item_count_badge(loc, grp_count),
                                                        p.track,
                                                        p.text_muted,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .id(("clean-grp-sel", g_idx))
                                                            .cursor_pointer()
                                                            .px(px(8.0))
                                                            .py(px(2.0))
                                                            .rounded(px(6.0))
                                                            .bg(p.surface)
                                                            .border_1()
                                                            .border_color(p.border)
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_muted)
                                                            .hover(|s| s.border_color(p.accent))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    let next_val =
                                                                        !grp_all_selected;
                                                                    for item in
                                                                        &mut this.cleanup_items
                                                                    {
                                                                        if grp_ids
                                                                            .contains(&item.id)
                                                                        {
                                                                            item.selected =
                                                                                next_val;
                                                                        }
                                                                    }
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(i18n::group_select_toggle(
                                                                loc,
                                                                grp_all_selected,
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(format_size(grp_bytes)),
                                                    ),
                                            ),
                                    )
                                    .when(!collapsed, |gd| {
                                        gd.children(grp_items.into_iter().map(|item| {
                                            let id = item.id;
                                            let finder_path = item.path.clone();
                                            let is_running =
                                                matches_running_app(&item, &running_apps);
                                            let is_msg = item.kind == CleanupKind::Cache
                                                && is_messaging_cache(&item.path, &item.name);
                                            let (bg, fg) = match item.kind {
                                                CleanupKind::Cache => (p.accent_soft, p.accent_text),
                                                CleanupKind::Orphan
                                                | CleanupKind::Xcode
                                                | CleanupKind::Container => {
                                                    (p.warning_soft, p.warning)
                                                }
                                                CleanupKind::AiModel => (p.danger_soft, p.danger),
                                                CleanupKind::Installer => (p.track, p.text_muted),
                                            };
                                            div()
                                                .id(("clean-row", id))
                                                .ml(px(12.0))
                                                .cursor_pointer()
                                                .px(px(12.0))
                                                .py(px(9.0))
                                                .rounded(px(9.0))
                                                .bg(p.surface)
                                                .border_1()
                                                .border_color(if item.selected {
                                                    p.border_strong
                                                } else {
                                                    p.border
                                                })
                                                .hover(|s| s.bg(p.surface_hover))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(target) = this
                                                        .cleanup_items
                                                        .iter_mut()
                                                        .find(|i| i.id == id)
                                                    {
                                                        target.selected = !target.selected;
                                                    }
                                                    cx.notify();
                                                }))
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
                                                        .child(checkbox(item.selected, p))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(2.0))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap(px(6.0))
                                                                        .child(
                                                                            div()
                                                                                .text_size(px(13.0))
                                                                                .font_weight(
                                                                                    FontWeight::MEDIUM,
                                                                                )
                                                                                .text_color(p.text)
                                                                                .overflow_hidden()
                                                                                .whitespace_nowrap()
                                                                                .child(
                                                                                    item.name
                                                                                        .clone(),
                                                                                ),
                                                                        )
                                                                        .child(badge(
                                                                            item.kind.label(),
                                                                            bg,
                                                                            fg,
                                                                        ))
                                                                        .when(is_running, |bd| {
                                                                            bd.child(badge(
                                                                                i18n::badge_running_protected(loc),
                                                                                p.warning_soft,
                                                                                p.warning,
                                                                            ))
                                                                        })
                                                                        .when(is_msg, |bd| {
                                                                            bd.child(badge(
                                                                                i18n::badge_messaging_cache(loc),
                                                                                p.danger_soft,
                                                                                p.danger,
                                                                            ))
                                                                        }),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_size(px(11.0))
                                                                        .text_color(p.text_subtle)
                                                                        .overflow_hidden()
                                                                        .whitespace_nowrap()
                                                                        .child(item.path.clone()),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(10.0))
                                                        .child(
                                                            div()
                                                                .id(("clean-finder", id))
                                                                .cursor_pointer()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .rounded(px(6.0))
                                                                .bg(p.surface_elevated)
                                                                .border_1()
                                                                .border_color(p.border)
                                                                .text_size(px(11.0))
                                                                .text_color(p.text_muted)
                                                                .hover(|s| s.border_color(p.accent))
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        cx.stop_propagation();
                                                                        if let Err(e) =
                                                                            reveal_in_finder(
                                                                                &finder_path,
                                                                            )
                                                                        {
                                                                            this.set_toast(
                                                                                i18n::toast_reveal_failed(
                                                                                    current_locale(),
                                                                                    &e,
                                                                                ),
                                                                                cx,
                                                                            );
                                                                        }
                                                                    },
                                                                ))
                                                                .child(i18n::btn_reveal(loc)),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .items_end()
                                                                .gap(px(2.0))
                                                                .w(px(68.0))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(13.0))
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(p.text)
                                                                        .child(format_size(
                                                                            item.size_bytes,
                                                                        )),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_size(px(10.0))
                                                                        .text_color(p.text_subtle)
                                                                        .child(
                                                                            item.age_label.clone(),
                                                                        ),
                                                                ),
                                                        ),
                                                )
                                        }))
                                    })
                            })),
                    ),
            )
            .into_any_element()
    }
}
