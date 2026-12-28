use std::collections::HashSet;

use appcycle_core::brew_api::refresh_brew_catalog_caches;
use appcycle_core::discover::{
    DiscoverSource, count_by_source, install_discover_item, search_discover_items,
};
use appcycle_core::discover_hot::{
    fetch_trending_casks, get_hot_keyword_chips, record_search_keyword,
};
use appcycle_core::{HistoryKind, icon_color_for_name, icon_fallback_text};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementInputHandler, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, canvas, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, updates as i18n};
use crate::search_ime::ActiveTextSlot;
use crate::search_input::clamp_char_boundary;
use crate::ui::{app_icon_badge, badge, card, section_header};
use crate::views::roadmap_state::DiscoverSubTab;

fn format_stars(n: u64) -> String {
    if n >= 1000 {
        format!("★ {:.1}k", n as f64 / 1000.0)
    } else {
        format!("★ {}", n)
    }
}

impl AppCycleView {
    pub(crate) fn trigger_discover_search(&mut self, cx: &mut Context<Self>) {
        self.discover_loading = true;
        let query = self.discover_query.clone();
        let source = self.discover_source;
        if !query.trim().is_empty() {
            record_search_keyword(&query);
        }
        let installed_bids: HashSet<String> = self
            .apps
            .iter()
            .map(|a| a.bundle_id.to_lowercase())
            .collect();
        let installed_names: HashSet<String> =
            self.apps.iter().map(|a| a.name.to_lowercase()).collect();
        cx.notify();

        let query_match = query.clone();
        let offline = self.settings.offline_mode;
        cx.spawn(async move |this, cx| {
            let items = cx
                .background_executor()
                .spawn(async move {
                    let _ = fetch_trending_casks(false);
                    search_discover_items(source, &query, &installed_bids, &installed_names)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                // 忽略已过期的旧请求结果，防止快速切换来源标签时被旧响应覆盖
                if view.discover_source == source && view.discover_query == query_match {
                    if offline == view.settings.offline_mode {
                        view.discover_results = items;
                    }
                    view.discover_loading = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_discover_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        if self.roadmap.discover_tab == DiscoverSubTab::BrewHub {
            return div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    i18n::discover_brew_hub_title(loc),
                    i18n::discover_brew_hub_subtitle(loc).into(),
                    None,
                    p,
                ))
                .child(self.render_discover_sub_tabs(cx))
                .child(self.render_brew_hub_view(cx))
                .into_any_element();
        }
        let ime_entity = cx.entity().clone();
        let ime_focus = self.focus_handle.clone();

        let text_content: AnyElement = if self.discover_query.is_empty() {
            div()
                .flex()
                .items_center()
                .when(self.discover_focused, |d| {
                    d.child(
                        div()
                            .w(px(1.5))
                            .h(px(15.0))
                            .mr(px(2.0))
                            .bg(p.accent)
                            .flex_shrink_0(),
                    )
                })
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .child(i18n::discover_search_placeholder(loc)),
                )
                .into_any_element()
        } else if self.is_slot_selected_all(ActiveTextSlot::DiscoverCatalog) {
            div()
                .flex()
                .items_center()
                .px(px(2.0))
                .rounded(px(3.0))
                .bg(p.accent_soft)
                .text_size(px(12.0))
                .text_color(p.text)
                .child(self.discover_query.clone())
                .into_any_element()
        } else if let Some(marked) = self.discover_marked_range.clone() {
            let s = &self.discover_query;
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
            let s = &self.discover_query;
            let cur = clamp_char_boundary(s, self.discover_cursor);
            let before = s[..cur].to_string();
            let after = s[cur..].to_string();
            div()
                .flex()
                .items_center()
                .text_size(px(12.0))
                .text_color(p.text)
                .when(!before.is_empty(), |d| d.child(before))
                .when(self.discover_focused, |d| {
                    d.child(div().w(px(1.5)).h(px(15.0)).bg(p.accent).flex_shrink_0())
                })
                .when(!after.is_empty(), |d| d.child(after))
                .into_any_element()
        };

        let sources = [
            DiscoverSource::All,
            DiscoverSource::Cask,
            DiscoverSource::Formula,
            DiscoverSource::GitHub,
            DiscoverSource::Custom,
        ];

        let (c_cnt, f_cnt, g_cnt, m_cnt) = count_by_source(&self.discover_results);
        let total_cnt = self.discover_results.len();

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id("discover-refresh-cache")
                    .cursor_pointer()
                    .px(px(11.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .hover(|s| s.border_color(p.accent).text_color(p.text))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let loc = current_locale();
                        if this.settings.offline_mode {
                            this.set_toast(i18n::toast_offline_enabled(loc), cx);
                            return;
                        }
                        this.set_toast(i18n::toast_refreshing_catalog(loc), cx);
                        cx.spawn(async move |this, cx| {
                            let res = cx
                                .background_executor()
                                .spawn(async move {
                                    let _ = fetch_trending_casks(true);
                                    refresh_brew_catalog_caches()
                                })
                                .await;
                            let _ = this.update(cx, |view, cx| match res {
                                Ok((c, f)) => {
                                    view.set_toast(
                                        i18n::toast_catalog_updated(current_locale(), c, f),
                                        cx,
                                    );
                                    view.trigger_discover_search(cx);
                                }
                                Err(err) => view.set_toast(err, cx),
                            });
                        })
                        .detach();
                    }))
                    .child(i18n::btn_refresh_catalog(loc)),
            )
            .child(
                div()
                    .id("discover-open-custom")
                    .cursor_pointer()
                    .px(px(11.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border_strong)
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .hover(|s| s.border_color(p.accent).text_color(p.text))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_custom_source_modal(cx);
                    }))
                    .child(i18n::btn_manage_custom_sources(loc)),
            )
            .into_any_element();

        let source_row = div()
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
                    .children(sources.into_iter().enumerate().map(|(i, src)| {
                        let active = self.discover_source == src;
                        let cnt = match src {
                            DiscoverSource::All => total_cnt,
                            DiscoverSource::Cask => c_cnt,
                            DiscoverSource::Formula => f_cnt,
                            DiscoverSource::GitHub => g_cnt,
                            DiscoverSource::Custom => m_cnt,
                        };
                        let label = if cnt > 0 {
                            format!("{} · {}", src.label(), cnt)
                        } else {
                            src.label().to_string()
                        };
                        div()
                            .id(("discover-src", i))
                            .cursor_pointer()
                            .px(px(11.0))
                            .py(px(4.0))
                            .rounded_full()
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .bg(if active { p.accent_soft } else { p.surface })
                            .text_size(px(11.0))
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active { p.accent_text } else { p.text_muted })
                            .hover(|s| s.bg(p.surface_hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.discover_source = src;
                                this.trigger_discover_search(cx);
                            }))
                            .child(label)
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(p.text_subtle)
                            .child(i18n::label_hot_keywords(loc)),
                    )
                    .children(get_hot_keyword_chips(6).into_iter().enumerate().map(
                        |(i, (kw, is_history))| {
                            let kw_click = kw.clone();
                            div()
                                .id(("discover-hot", i))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(if is_history { p.accent_soft } else { p.track })
                                .text_size(px(10.0))
                                .text_color(if is_history {
                                    p.accent_text
                                } else {
                                    p.text_muted
                                })
                                .hover(|s| s.text_color(p.accent_text))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.discover_query = kw_click.clone();
                                    this.discover_cursor = this.discover_query.len();
                                    this.discover_marked_range = None;
                                    this.discover_source = DiscoverSource::All;
                                    this.trigger_discover_search(cx);
                                }))
                                .child(kw)
                        },
                    )),
            );

        let search_row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id("discover-search-box")
                    .relative()
                    .cursor_text()
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(36.0))
                    .px(px(12.0))
                    .rounded(px(9.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if self.discover_focused {
                        p.accent
                    } else {
                        p.border
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.discover_focused = true;
                        this.search_focused = false;
                        this.discover_cursor = this.discover_query.len();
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
                            .overflow_hidden()
                            .child(text_content),
                    )
                    .when(!self.discover_query.is_empty(), |d| {
                        d.child(
                            div()
                                .id("discover-search-clear")
                                .cursor_pointer()
                                .flex_shrink_0()
                                .text_size(px(12.0))
                                .text_color(p.text_subtle)
                                .hover(|s| s.text_color(p.text))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.discover_query.clear();
                                    this.discover_cursor = 0;
                                    this.discover_marked_range = None;
                                    this.trigger_discover_search(cx);
                                }))
                                .child("×"),
                        )
                    }),
            )
            .child(
                div()
                    .id("discover-search-btn")
                    .flex_shrink_0()
                    .cursor_pointer()
                    .px(px(16.0))
                    .h(px(36.0))
                    .rounded(px(9.0))
                    .bg(p.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(0xffffff))
                    .hover(|s| s.opacity(0.9))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.trigger_discover_search(cx);
                    }))
                    .child(i18n::btn_search(loc, self.discover_loading)),
            );

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(section_header(
                i18n::discover_title(loc),
                i18n::discover_subtitle(loc, total_cnt),
                Some(header_actions),
                p,
            ))
            .child(self.render_discover_sub_tabs(cx))
            .child(search_row)
            .child(source_row)
            .child(
                div()
                    .id("discover-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .when(self.discover_loading && self.discover_results.is_empty(), |d| {
                        d.child(
                            card(p)
                                .p(px(36.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(p.text_subtle)
                                        .child(i18n::discover_loading(loc)),
                                ),
                        )
                    })
                    .when(self.discover_results.is_empty() && !self.discover_loading, |d| {
                        d.child(
                            card(p)
                                .p(px(36.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(p.text_subtle)
                                        .child(i18n::discover_empty(
                                            loc,
                                            self.discover_source,
                                            self.discover_query.trim().is_empty(),
                                        )),
                                )
                                .when(self.discover_query.trim().is_empty(), |d2| {
                                    d2.child(
                                        div()
                                            .id("discover-load-featured")
                                            .cursor_pointer()
                                            .px(px(14.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(p.accent_soft)
                                            .border_1()
                                            .border_color(p.accent)
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.accent_text)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.trigger_discover_search(cx);
                                            }))
                                            .child(i18n::btn_load_featured(loc)),
                                    )
                                }),
                        )
                    })
                    .when(
                        !self.is_brew_installed()
                            && (self.discover_source == DiscoverSource::Formula
                                || (self.discover_source == DiscoverSource::All
                                    && self
                                        .discover_results
                                        .iter()
                                        .any(|r| r.source == DiscoverSource::Formula))),
                        |d| d.child(self.render_missing_brew_banner(true, cx)),
                    )
                    .when(
                        self.discover_source == DiscoverSource::Formula
                            && !self.discover_query.trim().is_empty()
                            && !self.discover_loading
                            && self.discover_results.len() <= 3,
                        |d| d.child(self.render_formula_cask_hint(cx)),
                    )
                    .children(self.discover_results.iter().enumerate().map(|(idx, item)| {
                        let key = format!("{:?}:{}", item.source, item.id);
                        let key_done = key.clone();
                        let item_bg = item.clone();
                        let name_bg = item.name.clone();
                        let homepage = item.homepage.clone();
                        let installing = self.discover_installing.contains(&key);
                        let (icon_bg, src_badge_bg, src_badge_fg) = match item.source {
                            DiscoverSource::Cask => (icon_color_for_name(&item.name), p.accent_soft, p.accent_text),
                            DiscoverSource::Formula => (0x059669, p.success_soft, p.success),
                            DiscoverSource::GitHub => (0x334155, p.track, p.text),
                            DiscoverSource::Custom => (0x7c3aed, p.warning_soft, p.warning),
                            DiscoverSource::All => (0x2563eb, p.track, p.text_muted),
                        };
                        let needs_brew = !self.is_brew_installed()
                            && item.source == DiscoverSource::Formula;
                        let action_label =
                            i18n::discover_action_label(loc, installing, needs_brew, item.source);

                        card(p)
                            .px(px(14.0))
                            .py(px(11.0))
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
                                    .child(app_icon_badge(icon_fallback_text(&item.name), icon_bg, 36.0))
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
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(item.name.clone()),
                                                    )
                                                    .child(badge(item.source.label(), src_badge_bg, src_badge_fg))
                                                    .when_some(item.badge.clone(), |d, b| {
                                                        d.child(badge(b, p.track, p.text_muted))
                                                    })
                                                    .when_some(item.stars, |d, s| {
                                                        d.child(badge(
                                                            format_stars(s),
                                                            p.warning_soft,
                                                            p.warning,
                                                        ))
                                                    })
                                                    .when(item.stars.is_none(), |d| {
                                                        d.child(badge(
                                                            format!("v{}", item.version),
                                                            p.track,
                                                            p.text_subtle,
                                                        ))
                                                    })
                                                    .when(item.installed, |d| {
                                                        d.child(badge(
                                                            i18n::badge_installed(loc),
                                                            p.success_soft,
                                                            p.success,
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(p.text_muted)
                                                    .overflow_hidden()
                                                    .child(if item.desc.is_empty() {
                                                        item.id.clone()
                                                    } else {
                                                        item.desc.clone()
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .when_some(homepage, |d, hp| {
                                        d.child(
                                            div()
                                                .id(("discover-hp", idx))
                                                .cursor_pointer()
                                                .px(px(10.0))
                                                .py(px(5.0))
                                                .rounded(px(7.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_size(px(11.0))
                                                .text_color(p.text_muted)
                                                .hover(|s| s.border_color(p.accent))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Err(e) = appcycle_core::update_verify::open_https_url(&hp) {
                                                        this.set_toast(e, cx);
                                                    }
                                                }))
                                                .child(i18n::btn_homepage(loc)),
                                        )
                                    })
                                    .child(if item.installed {
                                        div()
                                            .px(px(12.0))
                                            .py(px(5.0))
                                            .rounded(px(7.0))
                                            .bg(p.track)
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(i18n::badge_installed(loc))
                                            .into_any_element()
                                    } else {
                                        div()
                                            .id(("discover-install", idx))
                                            .cursor_pointer()
                                            .px(px(12.0))
                                            .py(px(5.0))
                                            .rounded(px(7.0))
                                            .bg(if installing {
                                                p.accent_soft
                                            } else if needs_brew {
                                                p.warning_soft
                                            } else {
                                                p.accent
                                            })
                                            .border_1()
                                            .border_color(if needs_brew { p.warning } else { p.accent })
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if installing {
                                                p.accent_text
                                            } else if needs_brew {
                                                p.warning
                                            } else {
                                                rgb(0xffffff)
                                            })
                                            .hover(|s| s.opacity(0.9))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if needs_brew {
                                                    this.copy_homebrew_install_cmd(true, cx);
                                                    return;
                                                }
                                                if this.discover_installing.contains(&key) {
                                                    return;
                                                }
                                                this.discover_installing.insert(key.clone());
                                                this.set_toast(
                                                    i18n::toast_fetching(
                                                        current_locale(),
                                                        &name_bg,
                                                    ),
                                                    cx,
                                                );
                                                let item_run = item_bg.clone();
                                                let item_id_done = item_bg.id.clone();
                                                let item_src_done = item_bg.source;
                                                let k_done = key_done.clone();
                                                let nm = name_bg.clone();
                                                cx.spawn(async move |this, cx| {
                                                    let res = cx
                                                        .background_executor()
                                                        .spawn(async move {
                                                            install_discover_item(&item_run)
                                                        })
                                                        .await;
                                                    let _ = this.update(cx, |view, cx| {
                                                        let loc = current_locale();
                                                        view.discover_installing.remove(&k_done);
                                                        match res {
                                                            Ok(msg) => {
                                                                if matches!(
                                                                    item_src_done,
                                                                    DiscoverSource::Cask
                                                                        | DiscoverSource::Formula
                                                                ) && let Some(it) = view
                                                                    .discover_results
                                                                    .iter_mut()
                                                                    .find(|r| {
                                                                        r.id == item_id_done
                                                                            && r.source
                                                                                == item_src_done
                                                                    })
                                                                {
                                                                    it.installed = true;
                                                                }
                                                                view.push_history(
                                                                    HistoryKind::Install,
                                                                    i18n::history_fetch_title(
                                                                        loc, &nm,
                                                                    ),
                                                                    msg.clone(),
                                                                    None,
                                                                );
                                                                view.set_toast(msg, cx);
                                                            }
                                                            Err(err) => {
                                                                view.set_toast(
                                                                    i18n::toast_action_failed(
                                                                        loc, &err,
                                                                    ),
                                                                    cx,
                                                                );
                                                            }
                                                        }
                                                    });
                                                })
                                                .detach();
                                            }))
                                            .child(action_label)
                                            .into_any_element()
                                    }),
                            )
                    })),
            )
            .into_any_element()
    }
}
