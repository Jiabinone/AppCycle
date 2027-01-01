use appcycle_core::updates_report::plan::is_update_app_running;
use appcycle_core::{AppSource, HistoryKind, UpdateItem, UpdateSource};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, updates as i18n};
use crate::ui::{app_icon, badge, card, progress_bar, section_header};

#[path = "updates_page/batch_bar.rs"]
mod batch_bar;
#[path = "updates_page/notes_drawer.rs"]
mod notes_drawer;

/// 全部升级的按钮计数与实际队列必须同时遵守「跳过运行中」。
pub(crate) fn brew_batch_candidate(
    item: &UpdateItem,
    apps: &[appcycle_core::AppEntry],
    active: bool,
) -> bool {
    item.source == UpdateSource::Homebrew
        && !active
        && !(batch_bar::is_skip_running() && is_update_app_running(item, apps))
}

impl AppCycleView {
    pub(crate) fn render_updates_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let sources = [
            UpdateSource::All,
            UpdateSource::Homebrew,
            UpdateSource::AppStore,
            UpdateSource::Sparkle,
            UpdateSource::Toolchain,
        ];
        let visible_all = self.visible_updates();
        let ignored_total = self.settings.ignored_count();
        let source_items: Vec<UpdateItem> = visible_all
            .iter()
            .filter(|u| {
                self.update_source_filter == UpdateSource::All
                    || u.source == self.update_source_filter
            })
            .cloned()
            .collect();
        let (items, hidden_running_count) =
            batch_bar::filter_visible_items(&source_items, &self.apps);

        let brew_count = visible_all
            .iter()
            .filter(|u| u.source == UpdateSource::Homebrew)
            .count();
        let appstore_count = visible_all
            .iter()
            .filter(|u| u.source == UpdateSource::AppStore)
            .count();
        let sparkle_count = visible_all
            .iter()
            .filter(|u| u.source == UpdateSource::Sparkle)
            .count();
        let toolchain_count = visible_all
            .iter()
            .filter(|u| u.source == UpdateSource::Toolchain)
            .count();

        let is_checking_now = self.scanning || self.checking_updates;
        let check_btn = div()
            .id("btn-check-updates-now")
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(if is_checking_now {
                p.accent_soft
            } else {
                p.surface
            })
            .border_1()
            .border_color(if is_checking_now { p.accent } else { p.border })
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if is_checking_now {
                p.accent_text
            } else {
                p.text_muted
            })
            .when(!is_checking_now && !self.settings.offline_mode, |d| {
                d.cursor_pointer().hover(|s| s.bg(p.surface_hover))
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.trigger_manual_update_check(cx);
            }))
            .child(i18n::btn_check_updates(loc, is_checking_now));

        let eligible = visible_all
            .iter()
            .filter(|u| {
                let active = self.active_updates.contains_key(&u.stable_key());
                brew_batch_candidate(u, &self.apps, active)
            })
            .count();
        let can_batch = eligible > 0 && !self.upgrading_all && !self.settings.offline_mode;
        let update_all_btn = div()
            .id("btn-update-all")
            .whitespace_nowrap()
            .px(px(14.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(if can_batch { p.accent } else { p.track })
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if can_batch {
                rgb(0xffffff)
            } else {
                p.text_subtle
            })
            .when(can_batch, |d| {
                d.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.start_batch_homebrew_upgrade(cx);
                }))
            })
            .child(i18n::btn_update_all_label(
                loc,
                self.batch_upgrade_progress
                    .as_ref()
                    .map(|(cur, total, _, _)| (*cur, *total)),
                self.upgrading_all,
                eligible,
                self.settings.offline_mode,
                visible_all.is_empty(),
            ));

        let report_empty = visible_all.is_empty();
        let copy_md_btn = div()
            .id("btn-copy-updates-md")
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(if report_empty { p.track } else { p.surface })
            .border_1()
            .border_color(p.border)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .text_color(if report_empty {
                p.text_subtle
            } else {
                p.text_muted
            })
            .when(!report_empty, |d| {
                d.cursor_pointer()
                    .hover(|s| s.bg(p.surface_hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.copy_updates_markdown_action(cx);
                    }))
            })
            .child(i18n::btn_copy_md(loc));

        let export_json_btn = div()
            .id("btn-export-updates-json")
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(if report_empty { p.track } else { p.surface })
            .border_1()
            .border_color(p.border)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .text_color(if report_empty {
                p.text_subtle
            } else {
                p.text_muted
            })
            .when(!report_empty, |d| {
                d.cursor_pointer()
                    .hover(|s| s.bg(p.surface_hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.export_updates_json_action(cx);
                    }))
            })
            .child(i18n::btn_export_json(loc));

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(check_btn)
            .child(copy_md_btn)
            .child(export_json_btn)
            .child(update_all_btn);

        let upd_subtitle = i18n::updates_subtitle(
            loc,
            self.settings.offline_mode,
            self.checking_updates,
            &self.update_check_label,
            self.scanning,
            &self.scan_progress_label,
            visible_all.len(),
            brew_count,
            appstore_count,
            sparkle_count,
            toolchain_count,
            ignored_total,
        );

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                i18n::page_title(loc),
                upd_subtitle,
                Some(header_actions.into_any_element()),
                p,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_wrap()
                            .children(sources.into_iter().enumerate().map(|(i, s)| {
                                let active =
                                    !self.show_ignored_updates && self.update_source_filter == s;
                                div()
                                    .id(("upd-src", i))
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(999.0))
                                    .bg(if active { p.accent_soft } else { p.surface })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .text_size(px(12.0))
                                    .whitespace_nowrap()
                                    .text_color(if active { p.accent_text } else { p.text_muted })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.show_ignored_updates = false;
                                        this.update_source_filter = s;
                                        cx.notify();
                                    }))
                                    .child(s.label())
                            }))
                            .child(
                                div()
                                    .id("upd-ignored-tab")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(999.0))
                                    .bg(if self.show_ignored_updates { p.warning_soft } else { p.surface })
                                    .border_1()
                                    .border_color(if self.show_ignored_updates { p.warning } else { p.border })
                                    .text_size(px(12.0))
                                    .whitespace_nowrap()
                                    .text_color(if self.show_ignored_updates { p.warning } else { p.text_muted })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_ignored_updates = !this.show_ignored_updates;
                                        cx.notify();
                                    }))
                                    .child(i18n::tab_ignored(loc, ignored_total)),
                            ),
                    )
                    .when(!self.show_ignored_updates, |d| {
                        d.child(self.render_batch_filter_pills(hidden_running_count, cx))
                    }),
            )
            .when_some(
                self.batch_upgrade_progress.clone(),
                |d, (cur, total, ratio, label)| {
                    d.child(self.render_batch_upgrade_banner(cur, total, ratio, label))
                },
            )
            .when(
                !self.show_ignored_updates && batch_bar::is_select_mode(),
                |d| d.child(self.render_batch_action_bar(&source_items, &items, cx)),
            )
            .when(
                !self.show_ignored_updates
                    && toolchain_count > 0
                    && matches!(
                        self.update_source_filter,
                        UpdateSource::All | UpdateSource::Toolchain
                    ),
                |d| {
                    let tc_disabled = self.settings.offline_mode || self.upgrading_all;
                    d.child(
                        card(p)
                            .px(px(14.0))
                            .py(px(10.0))
                            .bg(p.surface_elevated)
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w(px(0.0))
                                    .child(badge(
                                        UpdateSource::Toolchain.label(),
                                        p.accent_soft,
                                        p.accent_text,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(p.text_muted)
                                            .overflow_hidden()
                                            .child(i18n::toolchain_batch_summary(
                                                loc,
                                                toolchain_count,
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("btn-copy-toolchain-cmds")
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(if tc_disabled { p.track } else { p.surface })
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .whitespace_nowrap()
                                            .text_color(if tc_disabled {
                                                p.text_subtle
                                            } else {
                                                p.text_muted
                                            })
                                            .when(!tc_disabled, |btn| {
                                                btn.cursor_pointer()
                                                    .hover(|s| s.bg(p.surface_hover))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.copy_toolchain_commands_action(cx);
                                                    }))
                                            })
                                            .child(i18n::btn_copy_toolchain_cmds(loc)),
                                    )
                                    .child(
                                        div()
                                            .id("btn-upgrade-toolchain-all")
                                            .px(px(12.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(if tc_disabled { p.track } else { p.accent })
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .whitespace_nowrap()
                                            .text_color(if tc_disabled {
                                                p.text_subtle
                                            } else {
                                                rgb(0xffffff)
                                            })
                                            .when(!tc_disabled, |btn| {
                                                btn.cursor_pointer()
                                                    .hover(|s| s.opacity(0.92))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.start_batch_toolchain_upgrade(cx);
                                                    }))
                                            })
                                            .child(i18n::btn_upgrade_toolchain_all(
                                                loc,
                                                toolchain_count,
                                                self.settings.offline_mode,
                                                self.upgrading_all,
                                            )),
                                    ),
                            ),
                    )
                },
            )
            .when(self.show_ignored_updates, |d| {
                d.child(self.render_ignored_updates_panel(cx))
            })
            .when(!self.show_ignored_updates, |d| {
                d.child(
                div()
                    .id("updates-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .when(
                        !self.mas_installed
                            && (self.update_source_filter == UpdateSource::AppStore
                                || (self.update_source_filter == UpdateSource::All
                                    && self
                                        .apps
                                        .iter()
                                        .any(|a| a.source == AppSource::AppStore && !a.protected))),
                        |d| d.child(self.render_mas_guide_banner(cx)),
                    )
                    .when(
                        self.update_source_filter == UpdateSource::Toolchain,
                        |d| d.child(self.render_toolchain_overview_banner(cx)),
                    )
                    .when(items.is_empty(), |d| {
                        d.child(
                            card(p)
                                .p(px(36.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .text_color(p.text_subtle)
                                .child(i18n::updates_empty_state(
                                    loc,
                                    self.settings.offline_mode,
                                    is_checking_now,
                                    self.update_source_filter,
                                    self.mas_installed,
                                    self.settings.check_toolchain_updates,
                                    self.toolchain_inventory.total_packages,
                                )),
                        )
                    })
                    .children(items.into_iter().map(|item| {
                        let uid = item.id;
                        let ukey = item.stable_key();
                        let name_copy = item.name.clone();
                        let is_sparkle = item.source == UpdateSource::Sparkle;
                        let is_appstore = item.source == UpdateSource::AppStore;
                        let dl_url_browser = item.download_url.clone();
                        let manual_only =
                            item.manual_download_only && is_sparkle && dl_url_browser.is_some();
                        let target_app = item
                            .app_id
                            .and_then(|aid| self.apps.iter().find(|a| a.id == aid));
                        let real_icon_path = target_app.and_then(|a| a.icon_png_path.clone());
                        let ignore_key = self.update_ignore_key(&item);
                        let ignore_ver = item.to_version.clone();
                        let row_progress = self.active_updates.get(&ukey).cloned();
                        let is_row_updating = row_progress.is_some();
                        let select_mode = batch_bar::is_select_mode();
                        let is_running = is_update_app_running(&item, &self.apps);
                        let can_update = !is_row_updating && !self.settings.offline_mode;
                        let target = item.clone();
                        card(p)
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .min_w(px(0.0))
                                    .when(select_mode, |d| {
                                        d.child(self.render_item_checkbox(&item, cx))
                                    })
                                    .child(app_icon(
                                        real_icon_path,
                                        item.icon_text.clone(),
                                        item.icon_color,
                                        42.0,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w(px(0.0))
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .min_w(px(0.0))
                                                            .truncate()
                                                            .text_size(px(14.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(item.name.clone()),
                                                    )
                                                    .child(badge(
                                                        item.source_label_for(loc),
                                                        p.accent_soft,
                                                        p.accent_text,
                                                    ))
                                                    .child(badge(
                                                        format!(
                                                            "{} → {}",
                                                            item.from_version, item.to_version
                                                        ),
                                                        p.track,
                                                        p.text_muted,
                                                    ))
                                                    .when(is_running, |d| {
                                                        d.child(
                                                            self.render_running_badge(select_mode),
                                                        )
                                                    })
                                                    .when_some(item.published_at, |d, ts| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(11.0))
                                                                .text_color(p.text_subtle)
                                                                .whitespace_nowrap()
                                                                .child(appcycle_core::release_date::format_published_label(ts, loc)),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(p.text_muted)
                                                    .child(notes_drawer::clean_inline_notes(&item.notes)),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(self.render_update_notes_toggle_btn(&item, cx))
                                    .when(!is_row_updating, |d| {
                                        let sk = ignore_key.clone();
                                        let sv = ignore_ver.clone();
                                        let sn = name_copy.clone();
                                        let ik = ignore_key.clone();
                                        let iname = name_copy.clone();
                                        d.child(
                                            div()
                                                .id(("upd-skip-ver", uid))
                                                .cursor_pointer()
                                                .px(px(9.0))
                                                .py(px(6.0))
                                                .rounded(px(8.0))
                                                .bg(p.surface)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_size(px(11.0))
                                                .text_color(p.text_muted)
                                                .hover(|s| s.bg(p.surface_hover))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let loc = current_locale();
                                                    this.settings.skip_version(&sk, &sv);
                                                    this.save_settings(cx);
                                                    this.push_history(
                                                        HistoryKind::Config,
                                                        i18n::history_skip_title(loc, &sn, &sv),
                                                        i18n::history_skip_detail(loc).into(),
                                                        None,
                                                    );
                                                    this.set_toast(
                                                        i18n::toast_skipped_version(loc, &sn, &sv),
                                                        cx,
                                                    );
                                                }))
                                                .child(i18n::btn_skip_version(loc)),
                                        )
                                        .child(
                                            div()
                                                .id(("upd-ignore-app", uid))
                                                .cursor_pointer()
                                                .px(px(9.0))
                                                .py(px(6.0))
                                                .rounded(px(8.0))
                                                .bg(p.surface)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .hover(|s| {
                                                    s.bg(p.warning_soft).text_color(p.warning)
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let loc = current_locale();
                                                    this.settings.ignore_app(&ik);
                                                    this.save_settings(cx);
                                                    this.push_history(
                                                        HistoryKind::Config,
                                                        i18n::history_ignore_title(loc, &iname),
                                                        i18n::history_ignore_detail(loc).into(),
                                                        None,
                                                    );
                                                    this.set_toast(
                                                        i18n::toast_ignored_app(loc, &iname),
                                                        cx,
                                                    );
                                                }))
                                                .child(i18n::btn_ignore(loc)),
                                        )
                                    })
                                    .when(is_sparkle && dl_url_browser.is_some(), |d| {
                                        let url_open = dl_url_browser.clone().unwrap_or_default();
                                        let nm_open = name_copy.clone();
                                        d.child(
                                            div()
                                                .id(("upd-browser", uid))
                                                .cursor_pointer()
                                                .px(px(if manual_only { 12.0 } else { 10.0 }))
                                                .py(px(6.0))
                                                .rounded(px(8.0))
                                                .bg(if manual_only {
                                                    p.surface_elevated
                                                } else {
                                                    p.surface
                                                })
                                                .border_1()
                                                .border_color(if manual_only {
                                                    p.border_strong
                                                } else {
                                                    p.border
                                                })
                                                .text_size(px(if manual_only { 12.0 } else { 11.0 }))
                                                .font_weight(if manual_only {
                                                    FontWeight::MEDIUM
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if manual_only {
                                                    p.text
                                                } else {
                                                    p.text_muted
                                                })
                                                .hover(|s| {
                                                    if manual_only {
                                                        s.bg(p.accent).text_color(rgb(0xffffff))
                                                    } else {
                                                        s.bg(p.surface_hover)
                                                    }
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let loc = current_locale();
                                                    match appcycle_core::update_verify::open_https_url(&url_open) {
                                                        Ok(()) => this.set_toast(i18n::toast_opened_browser(loc, &nm_open), cx),
                                                        Err(e) => this.set_toast(e, cx),
                                                    }
                                                }))
                                                .child(i18n::btn_browser_download(loc)),
                                        )
                                    })
                                    .when(
                                        is_appstore
                                            && self.mas_installed
                                            && appcycle_core::appstore::is_valid_mas_app_id(
                                                item.package_name.as_deref().unwrap_or(""),
                                            )
                                            && !is_row_updating,
                                        |d| {
                                            let store_open = dl_url_browser
                                                .clone()
                                                .unwrap_or_else(|| "macappstore://showUpdatesPage".into());
                                            let nm_open = name_copy.clone();
                                            let ukey_open = ukey.clone();
                                            d.child(
                                                div()
                                                    .id(("upd-store-open", uid))
                                                    .cursor_pointer()
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .rounded(px(8.0))
                                                    .bg(p.surface)
                                                    .border_1()
                                                    .border_color(p.border)
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_muted)
                                                    .hover(|s| s.bg(p.surface_hover))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        let loc = current_locale();
                                                        match appcycle_core::update_verify::open_store_url(&store_open) {
                                                            Ok(()) => {
                                                                this.watch_pkg_update_completion(ukey_open.clone(), nm_open.clone(), cx);
                                                                this.set_toast(i18n::toast_opened_store(loc, &nm_open), cx);
                                                            }
                                                            Err(e) => this.set_toast(e, cx),
                                                        }
                                                    }))
                                                    .child(i18n::btn_open_store(loc)),
                                            )
                                        },
                                    )
                                    .when(!manual_only, |d| {
                                        d.child(
                                            div()
                                                .id(("upd-btn", uid))
                                                .when(self.settings.offline_mode, |d| d.opacity(0.55))
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                .rounded(px(8.0))
                                                .bg(if is_row_updating {
                                                    p.accent_soft
                                                } else {
                                                    p.surface_elevated
                                                })
                                                .border_1()
                                                .border_color(if is_row_updating {
                                                    p.accent
                                                } else {
                                                    p.border_strong
                                                })
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if is_row_updating {
                                                    p.accent_text
                                                } else {
                                                    p.text
                                                })
                                                .when(can_update, |d| {
                                                    d.cursor_pointer()
                                                        .hover(|s| s.bg(p.accent).text_color(rgb(0xffffff)))
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.trigger_single_item_update(
                                                                target.clone(),
                                                                cx,
                                                            );
                                                        }))
                                                })
                                                .child(i18n::btn_row_update(
                                                    loc,
                                                    is_row_updating,
                                                    is_appstore,
                                                    self.mas_installed
                                                        && appcycle_core::appstore::is_valid_mas_app_id(
                                                            item.package_name.as_deref().unwrap_or(""),
                                                        ),
                                                    is_sparkle,
                                                )),
                                        )
                                    }),
                            ),
                            )
                            .when_some(row_progress, |d, (ratio, msg)| {
                                let pct = (ratio * 100.0).round() as u32;
                                d.child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .pt(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .text_size(px(11.0))
                                                .child(
                                                    div()
                                                        .text_color(p.accent_text)
                                                        .child(msg),
                                                )
                                                .child(
                                                    div()
                                                        .text_color(p.text_muted)
                                                        .child(format!("{}%", pct)),
                                                ),
                                        )
                                        .child(progress_bar(ratio, p.accent, p, 5.0)),
                                )
                            })
                            .when(notes_drawer::is_notes_expanded(&ukey), |d| {
                                d.child(self.render_update_notes_drawer(&item, cx))
                            })
                    })),
                )
            })
    }
}
