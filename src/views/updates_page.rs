use appcycle_core::{AppSource, HistoryKind, UpdateItem, UpdateSource};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::{app_icon, badge, card, progress_bar, section_header};

impl AppCycleView {
    pub(crate) fn render_updates_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let sources = [
            UpdateSource::All,
            UpdateSource::Homebrew,
            UpdateSource::AppStore,
            UpdateSource::Sparkle,
            UpdateSource::Toolchain,
        ];
        let visible_all = self.visible_updates();
        let ignored_total = self.settings.ignored_count();
        let items: Vec<UpdateItem> = visible_all
            .iter()
            .filter(|u| {
                self.update_source_filter == UpdateSource::All
                    || u.source == self.update_source_filter
            })
            .cloned()
            .collect();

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
            .child(if is_checking_now {
                "↻ 检测更新中…"
            } else {
                "↻ 检查更新"
            });

        let update_all_btn = div()
            .id("btn-update-all")
            .cursor_pointer()
            .px(px(14.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(if brew_count == 0 || self.upgrading_all {
                p.track
            } else {
                p.accent
            })
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if brew_count == 0 || self.upgrading_all {
                p.text_subtle
            } else {
                rgb(0xffffff)
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.start_batch_homebrew_upgrade(cx);
            }))
            .child(
                if let Some((cur, total, _, _)) = &self.batch_upgrade_progress {
                    format!("批量升级中 ({}/{})…", cur, total)
                } else if self.upgrading_all {
                    "批量升级中…".to_string()
                } else if brew_count > 0 {
                    format!("升级全部 Homebrew ({})", brew_count)
                } else if self.settings.offline_mode {
                    "离线模式".to_string()
                } else if visible_all.is_empty() {
                    "已是最新".to_string()
                } else {
                    "仅支持 Homebrew 批量升级".to_string()
                },
            );

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(check_btn)
            .child(update_all_btn);

        let upd_subtitle = if self.settings.offline_mode {
            "联网检测已暂停".into()
        } else if self.checking_updates {
            format!("正在检测可用更新 · {}", self.update_check_label)
        } else if self.scanning {
            format!("正在扫描本机与远端更新 · {}", self.scan_progress_label)
        } else if visible_all.is_empty() {
            if ignored_total > 0 {
                format!("无待更新项（已忽略 {} 条更新规则）", ignored_total)
            } else {
                "所有已检测的软件均已是最新版本".into()
            }
        } else {
            let mut parts = Vec::new();
            if brew_count > 0 {
                parts.push(format!("Homebrew {}", brew_count));
            }
            if appstore_count > 0 {
                parts.push(format!("App Store {}", appstore_count));
            }
            if sparkle_count > 0 {
                parts.push(format!("Sparkle {}", sparkle_count));
            }
            if toolchain_count > 0 {
                parts.push(format!("开发工具链 {}", toolchain_count));
            }
            if ignored_total > 0 {
                parts.push(format!("已忽略 {}", ignored_total));
            }
            format!(
                "共检测到 {} 项可更新（{}）",
                visible_all.len(),
                parts.join(" · ")
            )
        };

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                "软件更新",
                upd_subtitle,
                Some(header_actions.into_any_element()),
                p,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .children(sources.into_iter().enumerate().map(|(i, s)| {
                        let active = !self.show_ignored_updates && self.update_source_filter == s;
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
                            .bg(if self.show_ignored_updates {
                                p.warning_soft
                            } else {
                                p.surface
                            })
                            .border_1()
                            .border_color(if self.show_ignored_updates {
                                p.warning
                            } else {
                                p.border
                            })
                            .text_size(px(12.0))
                            .text_color(if self.show_ignored_updates {
                                p.warning
                            } else {
                                p.text_muted
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_ignored_updates = !this.show_ignored_updates;
                                cx.notify();
                            }))
                            .child(format!("已忽略 ({})", ignored_total)),
                    ),
            )
            .when_some(
                self.batch_upgrade_progress.clone(),
                |d, (cur, total, ratio, label)| {
                    d.child(self.render_batch_upgrade_banner(cur, total, ratio, label))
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
                                .child(match self.update_source_filter {
                                    _ if self.settings.offline_mode => "暂无缓存更新",
                                    _ if is_checking_now => "正在并发检测 Homebrew、Sparkle、App Store、官方源与多语言开发工具链，请稍候…",
                                    UpdateSource::All => "当前所有检测源均无待更新软件",
                                    UpdateSource::Homebrew => "没有待更新的 Homebrew 软件",
                                    UpdateSource::AppStore => {
                                        if self.mas_installed {
                                            "本机所有 App Store 软件均已是最新版本（已启用 mas 原生引擎）"
                                        } else {
                                            "当前未检测到独立 Mac App Store 软件更新"
                                        }
                                    }
                                    UpdateSource::Sparkle => "没有待更新的 Sparkle / 直链应用",
                                    UpdateSource::Toolchain => {
                                        if !self.settings.check_toolchain_updates {
                                            "请点击上方「一键开启并立即检测」启用多语言开发工具链检测"
                                        } else if self.toolchain_inventory.total_packages > 0 {
                                            "本机已纳管的全部全局开发工具链均已是最新版本"
                                        } else {
                                            "未在本机检测到已安装的全局开发工具"
                                        }
                                    }
                                }),
                        )
                    })
                    .children(items.into_iter().map(|item| {
                        let uid = item.id;
                        let ukey = item.stable_key();
                        let name_copy = item.name.clone();
                        let is_sparkle = item.source == UpdateSource::Sparkle;
                        let is_appstore = item.source == UpdateSource::AppStore;
                        let dl_url_browser = item.download_url.clone();
                        let target_app = item
                            .app_id
                            .and_then(|aid| self.apps.iter().find(|a| a.id == aid));
                        let real_icon_path = target_app.and_then(|a| a.icon_png_path.clone());
                        let ignore_key = self.update_ignore_key(&item);
                        let ignore_ver = item.to_version.clone();
                        let row_progress = self.active_updates.get(&ukey).cloned();
                        let is_row_updating = row_progress.is_some();
                        let item_for_click = item.clone();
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
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(14.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(item.name.clone()),
                                                    )
                                                    .child(badge(
                                                        item.source.label(),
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
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(p.text_muted)
                                                    .child(item.notes.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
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
                                                    this.settings.skip_version(&sk, &sv);
                                                    this.save_settings(cx);
                                                    this.push_history(
                                                        HistoryKind::Config,
                                                        format!("跳过 {} 版本 {}", sn, sv),
                                                        "后续发布更高版本时将重新提醒".into(),
                                                        None,
                                                    );
                                                    this.set_toast(
                                                        format!("已跳过 {} v{}", sn, sv),
                                                        cx,
                                                    );
                                                }))
                                                .child("跳过此版"),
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
                                                    this.settings.ignore_app(&ik);
                                                    this.save_settings(cx);
                                                    this.push_history(
                                                        HistoryKind::Config,
                                                        format!("忽略 {} 更新", iname),
                                                        "可在「软件更新 → 已忽略」随时恢复".into(),
                                                        None,
                                                    );
                                                    this.set_toast(
                                                        format!("已永久忽略 {} 更新", iname),
                                                        cx,
                                                    );
                                                }))
                                                .child("忽略"),
                                        )
                                    })
                                    .when(is_sparkle && dl_url_browser.is_some(), |d| {
                                        let url_open = dl_url_browser.clone().unwrap_or_default();
                                        let nm_open = name_copy.clone();
                                        d.child(
                                            div()
                                                .id(("upd-browser", uid))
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
                                                    match appcycle_core::update_verify::open_https_url(&url_open) {
                                                        Ok(()) => this.set_toast(format!("已在浏览器打开 {} 下载链接", nm_open), cx),
                                                        Err(e) => this.set_toast(e, cx),
                                                    }
                                                }))
                                                .child("浏览器下载"),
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
                                                        match appcycle_core::update_verify::open_store_url(&store_open) {
                                                            Ok(()) => {
                                                                this.watch_pkg_update_completion(ukey_open.clone(), nm_open.clone(), cx);
                                                                this.set_toast(format!("已打开 App Store 更新 {}", nm_open), cx);
                                                            }
                                                            Err(e) => this.set_toast(e, cx),
                                                        }
                                                    }))
                                                    .child("打开商店"),
                                            )
                                        },
                                    )
                                    .child(
                                        div()
                                            .id(("upd-btn", uid))
                                            .cursor_pointer()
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
                                            .hover(|s| s.bg(p.accent).text_color(rgb(0xffffff)))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_single_item_update(
                                                    item_for_click.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child(if is_row_updating {
                                                "更新中…"
                                            } else if is_appstore {
                                                if self.mas_installed
                                                    && appcycle_core::appstore::is_valid_mas_app_id(
                                                        item.package_name.as_deref().unwrap_or(""),
                                                    )
                                                {
                                                    "一键升级"
                                                } else {
                                                    "前往商店"
                                                }
                                            } else if is_sparkle {
                                                "一键更新"
                                            } else {
                                                "立即升级"
                                            }),
                                    ),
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
                    })),
                )
            })
    }
}
