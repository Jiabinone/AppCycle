use appcycle_core::{AppEntry, Arch, deduped_total_bytes, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementInputHandler, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, canvas, div, px,
};

use crate::app_view::{AppCycleView, AppFilter, AppSort};
use crate::i18n::{apps as t, current_locale};
use crate::search_ime::ActiveTextSlot;
use crate::search_input::clamp_char_boundary;
use crate::ui::{card, section_header};

impl AppCycleView {
    pub(crate) fn render_apps_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let filtered = self.filtered_apps();
        let all_refs: Vec<&AppEntry> = self.apps.iter().collect();
        let total_size = deduped_total_bytes(&all_refs);
        let intel_count = self.apps.iter().filter(|a| a.arch == Arch::Intel).count();

        let has_web_apps = self.apps.iter().any(|a| a.is_web_app());
        let adoptable_count = self.adopt.candidates.len();
        let mut filters: Vec<(AppFilter, String)> = vec![
            (AppFilter::All, t::filter_all(loc).into()),
            (AppFilter::Running, t::filter_running(loc).into()),
            (AppFilter::Updatable, t::filter_updatable(loc).into()),
            (AppFilter::IntelOnly, t::filter_intel_only(loc).into()),
            (AppFilter::Universal, "Universal".into()),
            (AppFilter::Large, t::filter_large(loc).into()),
            (AppFilter::Unused, t::filter_unused(loc).into()),
        ];
        if has_web_apps {
            filters.push((AppFilter::WebApps, t::filter_web_apps(loc).into()));
        }
        if adoptable_count > 0 {
            filters.push((
                AppFilter::Adoptable,
                t::filter_adoptable(loc, adoptable_count),
            ));
        }

        let sort_label = match self.app_sort {
            AppSort::SizeDesc => t::sort_size_desc(loc),
            AppSort::MemoryDesc => t::sort_memory_desc(loc),
            AppSort::NameAsc => t::sort_name_asc(loc),
            AppSort::LastOpened => t::sort_last_opened(loc),
        };

        let ime_entity = cx.entity().clone();
        let ime_focus = self.focus_handle.clone();
        let search_text_content: AnyElement = if self.search_query.is_empty() {
            div()
                .flex()
                .items_center()
                .when(self.search_focused, |d| {
                    d.child(
                        div()
                            .w(px(1.5))
                            .h(px(15.0))
                            .mr(px(1.0))
                            .bg(p.accent)
                            .flex_shrink_0(),
                    )
                })
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .child(t::search_placeholder(loc)),
                )
                .into_any_element()
        } else if self.is_slot_selected_all(ActiveTextSlot::AppsSearch) {
            div()
                .flex()
                .items_center()
                .px(px(2.0))
                .rounded(px(3.0))
                .bg(p.accent_soft)
                .text_size(px(12.0))
                .text_color(p.text)
                .child(self.search_query.clone())
                .into_any_element()
        } else if let Some(marked) = self.search_marked_range.clone() {
            let s = &self.search_query;
            let start = clamp_char_boundary(s, marked.start);
            let end = clamp_char_boundary(s, marked.end).max(start);
            let before = s[..start].to_string();
            let comp = s[start..end].to_string();
            let after = s[end..].to_string();
            div()
                .flex()
                .items_center()
                .text_size(px(12.0))
                .text_color(p.text)
                .when(!before.is_empty(), |d| d.child(before))
                .child(
                    div()
                        .border_b_1()
                        .border_color(p.accent)
                        .text_color(p.text)
                        .child(comp),
                )
                .when(!after.is_empty(), |d| d.child(after))
                .into_any_element()
        } else {
            let s = &self.search_query;
            let cur = clamp_char_boundary(s, self.search_cursor);
            let before = s[..cur].to_string();
            let after = s[cur..].to_string();
            div()
                .flex()
                .items_center()
                .text_size(px(12.0))
                .text_color(p.text)
                .when(!before.is_empty(), |d| d.child(before))
                .when(self.search_focused, |d| {
                    d.child(div().w(px(1.5)).h(px(15.0)).bg(p.accent).flex_shrink_0())
                })
                .when(!after.is_empty(), |d| d.child(after))
                .into_any_element()
        };

        let search_bar = div()
            .id("search-box")
            .relative()
            .cursor_text()
            .w(px(260.0))
            .h(px(34.0))
            .px(px(11.0))
            .rounded(px(9.0))
            .bg(p.surface)
            .border_1()
            .border_color(if self.search_focused {
                p.accent
            } else {
                p.border
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .on_click(cx.listener(|this, _, window, cx| {
                this.search_focused = true;
                this.search_cursor = this.search_query.len();
                this.clear_text_selection();
                this.focus_handle.focus(window, cx);
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &ime_focus,
                            ElementInputHandler::new(bounds, ime_entity),
                            cx,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .overflow_hidden()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_subtle)
                            .child("⌕"),
                    )
                    .child(search_text_content),
            )
            .when_some((!self.search_query.is_empty()).then_some(()), |d, _| {
                d.child(
                    div()
                        .id("clear-search")
                        .cursor_pointer()
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .hover(|s| s.text_color(p.text))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search_query.clear();
                            this.search_cursor = 0;
                            this.search_marked_range = None;
                            this.clear_text_selection();
                            window.notify_text_input_changed(&this.focus_handle);
                            cx.notify();
                        }))
                        .child("×"),
                )
            });

        // 严格仅渲染当前过滤列表中被显式选中的应用，绝不回退到 filtered.first() 或越过过滤条件回退到 self.selected_app()，
        // 避免卸载完成或搜索无匹配时右侧自动定位到无关软件引发误认与误删风险。
        let has_active_filter = !self.search_query.is_empty() || self.app_filter != AppFilter::All;
        let selected_detail: AnyElement = if self.loading {
            card(p)
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(t::loading_title(loc)),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .child(t::loading_subtitle(loc)),
                )
                .into_any_element()
        } else if let Some(app) = self
            .selected_app_id
            .and_then(|id| filtered.iter().find(|a| a.id == id))
        {
            self.render_app_detail(app, cx).into_any_element()
        } else if filtered.is_empty() && has_active_filter {
            card(p)
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .child(t::empty_filter_title(loc)),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .child(t::empty_filter_subtitle(loc)),
                )
                .child(
                    div()
                        .id("detail-reset-filter-btn")
                        .cursor_pointer()
                        .mt(px(4.0))
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(p.surface_elevated)
                        .border_1()
                        .border_color(p.border_strong)
                        .text_size(px(12.0))
                        .text_color(p.text)
                        .hover(|s| s.bg(p.surface_hover))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search_query.clear();
                            this.search_cursor = 0;
                            this.search_marked_range = None;
                            this.clear_text_selection();
                            this.app_filter = AppFilter::All;
                            window.notify_text_input_changed(&this.focus_handle);
                            cx.notify();
                        }))
                        .child(t::empty_filter_reset_btn(loc)),
                )
                .into_any_element()
        } else {
            card(p)
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .child(t::no_selection_title(loc)),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .child(t::no_selection_subtitle(loc)),
                )
                .into_any_element()
        };

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                t::page_title(loc),
                if self.loading {
                    t::header_loading(loc)
                } else if self.scanning {
                    let pct = (self.scan_progress_ratio * 100.0).round() as u32;
                    t::header_scanning(
                        loc,
                        self.apps.len(),
                        &format_size(total_size),
                        pct,
                        &self.scan_progress_label,
                    )
                } else {
                    t::header_summary(loc, self.apps.len(), &format_size(total_size), intel_count)
                },
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(search_bar)
                        .child(
                            div()
                                .id("apps-rescan-btn")
                                .flex_shrink_0()
                                .h(px(34.0))
                                .px(px(11.0))
                                .rounded(px(8.0))
                                .bg(if self.scanning {
                                    p.accent_soft
                                } else {
                                    p.surface
                                })
                                .border_1()
                                .border_color(if self.scanning { p.accent } else { p.border })
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_size(px(12.0))
                                .text_color(if self.scanning {
                                    p.accent_text
                                } else {
                                    p.text_muted
                                })
                                .when(!self.scanning, |d| {
                                    d.cursor_pointer().hover(|s| s.bg(p.surface_hover))
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.scanning {
                                        this.trigger_scan(cx);
                                    }
                                }))
                                .child(t::rescan_btn(loc, self.scanning)),
                        )
                        .into_any_element(),
                ),
                p,
            ))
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
                            .children(filters.into_iter().enumerate().map(|(i, (f, label))| {
                                let active = self.app_filter == f;
                                div()
                                    .id(("filter-chip", i))
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(999.0))
                                    .text_size(px(12.0))
                                    .font_weight(if active {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .bg(if active { p.accent_soft } else { p.surface })
                                    .text_color(if active { p.accent_text } else { p.text_muted })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.app_filter = f;
                                        cx.notify();
                                    }))
                                    .child(label)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("suite-group-toggle")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(if self.group_by_suite {
                                        p.accent_soft
                                    } else {
                                        p.surface
                                    })
                                    .border_1()
                                    .border_color(if self.group_by_suite {
                                        p.accent
                                    } else {
                                        p.border
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(if self.group_by_suite {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if self.group_by_suite {
                                        p.accent_text
                                    } else {
                                        p.text_muted
                                    })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.group_by_suite = !this.group_by_suite;
                                        cx.notify();
                                    }))
                                    .child(t::suite_toggle(loc, self.group_by_suite)),
                            )
                            .child(
                                div()
                                    .id("deep-pro-quick-toggle")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(if self.settings.deep_pro_mode {
                                        p.warning_soft
                                    } else {
                                        p.surface
                                    })
                                    .border_1()
                                    .border_color(if self.settings.deep_pro_mode {
                                        p.warning
                                    } else {
                                        p.border
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(if self.settings.deep_pro_mode {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if self.settings.deep_pro_mode {
                                        p.warning
                                    } else {
                                        p.text_muted
                                    })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.deep_pro_mode = !this.settings.deep_pro_mode;
                                        this.save_settings(cx);
                                        let enabled = this.settings.deep_pro_mode;
                                        this.set_toast(
                                            t::deep_pro_toast(current_locale(), enabled),
                                            cx,
                                        );
                                        if !this.scanning {
                                            this.trigger_scan(cx);
                                        }
                                    }))
                                    .child(t::deep_pro_toggle(loc, self.settings.deep_pro_mode)),
                            )
                            .child(
                                div()
                                    .id("sort-btn")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.app_sort = match this.app_sort {
                                            AppSort::SizeDesc => AppSort::MemoryDesc,
                                            AppSort::MemoryDesc => AppSort::NameAsc,
                                            AppSort::NameAsc => AppSort::LastOpened,
                                            AppSort::LastOpened => AppSort::SizeDesc,
                                        };
                                        if this.app_sort == AppSort::MemoryDesc {
                                            this.refresh_runtime_now(false, cx);
                                        }
                                        cx.notify();
                                    }))
                                    .child(sort_label),
                            ),
                    ),
            )
            .when_some(self.render_adopt_page_banner(cx), |d, banner| {
                d.child(banner)
            })
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .gap(px(14.0))
                    .child(
                        card(p)
                            .w(px(348.0))
                            .flex_shrink_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(
                                div()
                                    .id("apps-list-scroll")
                                    .flex_1()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.apps_scroll_handle)
                                    .p(px(8.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .when(!self.loading && filtered.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .py(px(40.0))
                                                .flex()
                                                .justify_center()
                                                .text_size(px(12.0))
                                                .text_color(p.text_subtle)
                                                .child(t::list_empty(loc)),
                                        )
                                    })
                                    .children(self.render_apps_list_items(&filtered, cx)),
                            ),
                    )
                    .child(selected_detail),
            )
    }
}
