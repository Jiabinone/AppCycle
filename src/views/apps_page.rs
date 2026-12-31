use appcycle_core::fs_utils::shorten_home;
use appcycle_core::i18n::Locale;
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::scanner::report::{
    export_apps_inventory_csv_to_downloads, format_apps_inventory_markdown,
};
use appcycle_core::{AppEntry, Arch, deduped_total_bytes, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::{AppCycleView, AppFilter, AppSort};
use crate::i18n::{apps as t, current_locale};
use crate::search_ime::ActiveTextSlot;
use crate::text_input_ui::TextSurfaceConfig;
use crate::ui::{card, section_header};

#[path = "apps_page/bulk_ops.rs"]
pub(crate) mod bulk_ops;

impl AppCycleView {
    fn current_inventory_scope_label(&self, loc: Locale) -> String {
        let filter_label: String = match self.app_filter {
            AppFilter::All => t::filter_all(loc).into(),
            AppFilter::Running => t::filter_running(loc).into(),
            AppFilter::Updatable => t::filter_updatable(loc).into(),
            AppFilter::IntelOnly => t::filter_intel_only(loc).into(),
            AppFilter::Universal => "Universal".into(),
            AppFilter::Large => t::filter_large(loc).into(),
            AppFilter::Unused => t::filter_unused(loc).into(),
            AppFilter::WebApps => t::filter_web_apps(loc).into(),
            AppFilter::Adoptable => t::filter_adoptable(loc, self.adopt.candidates.len()),
        };
        let sort_label = match self.app_sort {
            AppSort::SizeDesc => t::sort_size_desc(loc),
            AppSort::MemoryDesc => t::sort_memory_desc(loc),
            AppSort::NameAsc => t::sort_name_asc(loc),
            AppSort::LastOpened => t::sort_last_opened(loc),
        };
        let q = self.search_query.trim();
        if q.is_empty() {
            format!("{} · {}", filter_label, sort_label)
        } else {
            format!("{} · \"{}\" · {}", filter_label, q, sort_label)
        }
    }

    fn copy_apps_inventory_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        if self.loading {
            self.set_toast(t::inventory_loading_toast(loc), cx);
            return;
        }
        let filtered = self.filtered_apps();
        if filtered.is_empty() {
            self.set_toast(t::inventory_empty_toast(loc), cx);
            return;
        }
        let refs: Vec<&AppEntry> = filtered.iter().collect();
        let scope = self.current_inventory_scope_label(loc);
        let md = format_apps_inventory_markdown(&refs, &scope, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(t::inventory_copied_md_toast(loc, refs.len()), cx),
            Err(e) => self.set_toast(t::inventory_action_err_toast(loc, &e), cx),
        }
    }

    fn export_apps_inventory_csv_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        if self.loading {
            self.set_toast(t::inventory_loading_toast(loc), cx);
            return;
        }
        let filtered = self.filtered_apps();
        if filtered.is_empty() {
            self.set_toast(t::inventory_empty_toast(loc), cx);
            return;
        }
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let refs: Vec<&AppEntry> = filtered.iter().collect();
                    export_apps_inventory_csv_to_downloads(&refs, loc)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let toast_loc = current_locale();
                match res {
                    Ok(path) => {
                        let disp = shorten_home(&path);
                        view.set_toast(t::inventory_exported_csv_toast(toast_loc, &disp), cx);
                    }
                    Err(e) => view.set_toast(t::inventory_action_err_toast(toast_loc, &e), cx),
                }
            });
        })
        .detach();
    }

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

        let export_ready = !self.loading && !filtered.is_empty();
        let sort_label = match self.app_sort {
            AppSort::SizeDesc => t::sort_size_desc(loc),
            AppSort::MemoryDesc => t::sort_memory_desc(loc),
            AppSort::NameAsc => t::sort_name_asc(loc),
            AppSort::LastOpened => t::sort_last_opened(loc),
        };

        let search_surface = self.render_text_surface(
            TextSurfaceConfig {
                id: "apps-search-surface".into(),
                slot: ActiveTextSlot::AppsSearch,
                text: self.search_query.clone(),
                placeholder: t::search_placeholder(loc).to_string(),
                font_size: 12.0,
                focused: self.search_focused,
                masked: false,
                selection: self.selection_for_slot(ActiveTextSlot::AppsSearch),
                marked_range: self.search_marked_range.clone(),
            },
            cx,
        );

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
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_subtle)
                            .child("⌕"),
                    )
                    .child(search_surface),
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
            .relative()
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
                            .child(self.render_bulk_select_toggle_btn(cx))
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
                            )
                            .child(
                                div()
                                    .id("apps-copy-md-btn")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(12.0))
                                    .text_color(if export_ready {
                                        p.text_muted
                                    } else {
                                        p.text_subtle
                                    })
                                    .whitespace_nowrap()
                                    .when(!export_ready, |d| d.opacity(0.6))
                                    .hover(|s| {
                                        if export_ready {
                                            s.bg(p.surface_hover)
                                                .border_color(p.accent)
                                                .text_color(p.text)
                                        } else {
                                            s.bg(p.surface_hover)
                                        }
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.copy_apps_inventory_markdown_action(cx);
                                    }))
                                    .child(t::btn_copy_inventory_md(loc)),
                            )
                            .child(
                                div()
                                    .id("apps-export-csv-btn")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(12.0))
                                    .text_color(if export_ready {
                                        p.text_muted
                                    } else {
                                        p.text_subtle
                                    })
                                    .whitespace_nowrap()
                                    .when(!export_ready, |d| d.opacity(0.6))
                                    .hover(|s| {
                                        if export_ready {
                                            s.bg(p.surface_hover)
                                                .border_color(p.accent)
                                                .text_color(p.text)
                                        } else {
                                            s.bg(p.surface_hover)
                                        }
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_apps_inventory_csv_action(cx);
                                    }))
                                    .child(t::btn_export_inventory_csv(loc)),
                            ),
                    ),
            )
            .when_some(self.render_adopt_page_banner(cx), |d, banner| {
                d.child(banner)
            })
            .when_some(self.render_bulk_action_bar(&filtered, cx), |d, bar| {
                d.child(bar)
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
            .when_some(self.render_bulk_uninstall_modal(cx), |d, modal| {
                d.child(modal)
            })
    }
}
