use appcycle_core::batch_uninstall::is_app_bulk_uninstallable;
use appcycle_core::{AppEntry, Arch, deduped_total_bytes, format_size, suite_display_name};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use std::collections::HashMap;

use crate::app_view::AppCycleView;
use crate::i18n::{apps as t, current_locale, pick_for};
use crate::ui::{app_icon, badge, checkbox};
use crate::views::apps_page::bulk_ops;

impl AppCycleView {
    pub(crate) fn render_apps_list_items(
        &self,
        filtered: &[AppEntry],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = self.p();
        let loc = current_locale();
        let target_scroll_id = self.pending_scroll_app_id.take();
        if !self.group_by_suite {
            if let Some(tid) = target_scroll_id
                && let Some(ix) = filtered.iter().position(|a| a.id == tid)
            {
                self.apps_scroll_handle.scroll_to_item(ix);
            }
            return filtered
                .iter()
                .map(|app| self.render_app_row(app, false, cx).into_any_element())
                .collect();
        }

        // 按 suite_key 分组并保留排序优先级（组内按当前排序；组间按去重总占用降序或首项顺序）
        let mut group_order: Vec<String> = Vec::new();
        let mut groups: HashMap<String, Vec<&AppEntry>> = HashMap::new();
        for app in filtered {
            let key = app.suite_key();
            if !groups.contains_key(&key) {
                group_order.push(key.clone());
            }
            groups.entry(key).or_default().push(app);
        }

        let searching = !self.search_query.trim().is_empty();
        let mut elements: Vec<AnyElement> = Vec::new();
        let mut scroll_to_ix: Option<usize> = None;

        for key in group_order {
            let Some(members) = groups.remove(&key) else {
                continue;
            };
            if members.len() == 1 {
                if target_scroll_id == Some(members[0].id) {
                    scroll_to_ix = Some(elements.len());
                }
                elements.push(
                    self.render_app_row(members[0], false, cx)
                        .into_any_element(),
                );
                continue;
            }
            if let Some(tid) = target_scroll_id
                && members.iter().any(|m| m.id == tid)
            {
                scroll_to_ix = Some(elements.len());
            }

            let suite_name = suite_display_name(&members, &key);
            let count = members.len();
            let dedup_bytes = deduped_total_bytes(&members);
            let any_running = members.iter().any(|a| a.running);
            let any_update = members.iter().any(|a| {
                a.new_version
                    .as_deref()
                    .is_some_and(|nv| !self.settings.is_update_ignored(&a.bundle_id, nv))
            });
            let is_expanded = searching || self.expanded_suites.contains(&key);
            let key_for_click = key.clone();

            let mut container = div().flex().flex_col().gap(px(2.0)).child(
                div()
                    .id(("suite-hdr", suite_hash_id(&key)))
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(9.0))
                    .rounded(px(9.0))
                    .bg(if is_expanded {
                        p.surface_elevated
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .border_1()
                    .border_color(if is_expanded {
                        p.border_strong
                    } else {
                        p.border
                    })
                    .hover(|s| s.bg(p.surface_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.expanded_suites.remove(&key_for_click) {
                            this.expanded_suites.insert(key_for_click.clone());
                        }
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .w(px(12.0))
                                    .child(if is_expanded { "▾" } else { "▸" }),
                            )
                            .child(app_icon(
                                members[0].icon_png_path.clone(),
                                members[0].icon_text.clone(),
                                members[0].icon_color,
                                30.0,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child(suite_name),
                                            )
                                            .when(any_running, |d| {
                                                d.child(
                                                    div()
                                                        .w(px(6.0))
                                                        .h(px(6.0))
                                                        .rounded_full()
                                                        .bg(p.success),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(badge(
                                                t::suite_badge(loc, count),
                                                p.track,
                                                p.text_muted,
                                            ))
                                            .when(any_update, |d| {
                                                d.child(badge(
                                                    t::updatable_badge(loc),
                                                    p.accent_soft,
                                                    p.accent_text,
                                                ))
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format_size(dedup_bytes)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(p.text_subtle)
                                    .child(t::dedup_size_label(loc)),
                            ),
                    ),
            );

            if is_expanded {
                let mut children_wrap = div()
                    .ml(px(14.0))
                    .pl(px(8.0))
                    .border_l_1()
                    .border_color(p.border_strong)
                    .flex()
                    .flex_col()
                    .gap(px(2.0));
                for m in members {
                    children_wrap = children_wrap.child(self.render_app_row(m, true, cx));
                }
                container = container.child(children_wrap);
            }

            elements.push(container.into_any_element());
        }
        if let Some(ix) = scroll_to_ix {
            self.apps_scroll_handle.scroll_to_item(ix);
        }
        elements
    }

    pub(crate) fn render_app_row(
        &self,
        app: &AppEntry,
        nested: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let selected = self.selected_app_id == Some(app.id);
        let bulk_active = bulk_ops::is_bulk_select_active();
        let bulk_uninstallable = is_app_bulk_uninstallable(app);
        let bulk_checked = bulk_active && bulk_uninstallable && bulk_ops::is_app_bulk_selected(app);
        let target = bulk_active.then(|| (app.path.clone(), app.bundle_id.clone()));
        let row_highlighted = if bulk_active { bulk_checked } else { selected };
        let app_id = app.id;
        let role = app.companion_role();
        div()
            .id(("app-row", app.id))
            .cursor_pointer()
            .p(px(if nested { 8.0 } else { 10.0 }))
            .rounded(px(9.0))
            .bg(if row_highlighted {
                p.surface_selected
            } else {
                gpui::rgba(0x00000000)
            })
            .hover(|s| {
                s.bg(if row_highlighted {
                    p.surface_selected
                } else {
                    p.surface_hover
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if bulk_ops::is_bulk_select_active() {
                    if let Some((path, bundle)) = &target
                        && let Some(current) = this.apps.iter().find(|a| {
                            a.path == *path
                                && a.bundle_id == *bundle
                                && is_app_bulk_uninstallable(a)
                        })
                    {
                        bulk_ops::toggle_app_bulk_selected(current);
                    } else {
                        this.set_toast(
                            pick_for(
                                current_locale(),
                                "应用已变更或受保护，无法加入批量卸载",
                                "The app changed or is protected. It cannot be added.",
                            ),
                            cx,
                        );
                    }
                    this.search_focused = false;
                    cx.notify();
                } else {
                    this.selected_app_id = Some(app_id);
                    this.search_focused = false;
                    cx.notify();
                }
            }))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .when(bulk_active, |d| {
                        if bulk_uninstallable {
                            d.child(checkbox(bulk_checked, p))
                        } else {
                            d.child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(16.0))
                                    .h(px(16.0))
                                    .rounded(px(4.0))
                                    .bg(p.track)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(10.0))
                                    .text_color(p.text_subtle)
                                    .child("—"),
                            )
                        }
                    })
                    .child(app_icon(
                        app.icon_png_path.clone(),
                        app.icon_text.clone(),
                        app.icon_color,
                        if nested { 30.0 } else { 36.0 },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_size(px(if nested { 12.0 } else { 13.0 }))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(app.name.clone()),
                                    )
                                    .when(app.running, |d| {
                                        d.child(
                                            div()
                                                .w(px(6.0))
                                                .h(px(6.0))
                                                .rounded_full()
                                                .bg(p.success),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .w_full()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(5.0))
                                    .when_some(self.adopt.active.get(&app.id), |d, (ratio, _)| {
                                        let txt = t::adopt_progress_badge(loc, *ratio);
                                        d.child(badge(txt, p.accent_soft, p.accent_text))
                                    })
                                    .child(badge(
                                        app.source_label(),
                                        if app.is_web_app() {
                                            p.accent_soft
                                        } else {
                                            p.track
                                        },
                                        if app.is_web_app() {
                                            p.accent_text
                                        } else {
                                            p.text_muted
                                        },
                                    ))
                                    .when_some(role, |d, r| {
                                        d.child(badge(r, p.accent_soft, p.accent_text))
                                    })
                                    .child(badge(
                                        app.arch_short_label(),
                                        if app.arch == Arch::Intel {
                                            p.warning_soft
                                        } else {
                                            p.track
                                        },
                                        if app.arch == Arch::Intel {
                                            p.warning
                                        } else {
                                            p.text_subtle
                                        },
                                    ))
                                    .when(
                                        app.new_version.as_deref().is_some_and(|nv| {
                                            !self.settings.is_update_ignored(&app.bundle_id, nv)
                                        }),
                                        |d| {
                                            d.child(badge(
                                                t::updatable_badge(loc),
                                                p.accent_soft,
                                                p.accent_text,
                                            ))
                                        },
                                    ),
                            ),
                    ),
            )
            .child({
                let mem_bytes = self.runtime.app_footprint_bytes(app.id);
                let sort_by_mem = self.app_sort == crate::app_view::AppSort::MemoryDesc;
                let (primary_txt, primary_color, secondary_txt) = if sort_by_mem {
                    if mem_bytes > 0 {
                        (
                            format_size(mem_bytes),
                            p.accent_text,
                            t::disk_size_sub(loc, &format_size(app.total_size_bytes())),
                        )
                    } else {
                        (
                            t::not_running_label(loc).to_string(),
                            p.text_subtle,
                            t::disk_size_sub(loc, &format_size(app.total_size_bytes())),
                        )
                    }
                } else if mem_bytes > 0 {
                    (
                        format_size(app.total_size_bytes()),
                        p.text,
                        t::mem_size_sub(loc, &format_size(mem_bytes)),
                    )
                } else {
                    (
                        format_size(app.total_size_bytes()),
                        p.text,
                        app.last_opened_label.clone(),
                    )
                };
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(primary_color)
                            .child(primary_txt),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(p.text_subtle)
                            .child(secondary_txt),
                    )
            })
    }
}

fn suite_hash_id(key: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}
