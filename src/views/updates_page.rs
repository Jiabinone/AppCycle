use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::homebrew::{upgrade_all_homebrew, upgrade_homebrew_package_with_progress};
use appcycle_core::sparkle::{UpdateOutcome, auto_update_sparkle_app_verified_with_progress};
use appcycle_core::{HistoryKind, UpdateItem, UpdateSource};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

        let update_all_btn = div()
            .id("btn-update-all")
            .cursor_pointer()
            .px(px(14.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(if visible_all.is_empty() || self.upgrading_all {
                p.track
            } else {
                p.accent
            })
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if visible_all.is_empty() || self.upgrading_all {
                p.text_subtle
            } else {
                rgb(0xffffff)
            })
            .on_click(cx.listener(|this, _, _, cx| {
                if this.visible_updates().is_empty() || this.upgrading_all {
                    return;
                }
                this.upgrading_all = true;
                this.set_toast("正在后台执行 brew upgrade…", cx);
                let task = cx
                    .background_executor()
                    .spawn(async move { upgrade_all_homebrew() });
                cx.spawn(async move |this, cx| {
                    let res = task.await;
                    let _ = this.update(cx, |view, cx| {
                        view.upgrading_all = false;
                        match res {
                            Ok(msg) => {
                                view.push_history(
                                    HistoryKind::Update,
                                    "执行 Homebrew 批量升级".into(),
                                    msg.clone(),
                                    None,
                                );
                                view.set_toast(msg, cx);
                                view.trigger_scan(cx);
                            }
                            Err(err) => view.set_toast(format!("升级失败：{}", err), cx),
                        }
                    });
                })
                .detach();
            }))
            .child(if self.upgrading_all {
                "批量升级中…"
            } else if visible_all.is_empty() {
                "已是最新"
            } else {
                "一键全部更新"
            });

        let brew_count = visible_all
            .iter()
            .filter(|u| u.source == UpdateSource::Homebrew)
            .count();
        let sparkle_count = visible_all
            .iter()
            .filter(|u| u.source == UpdateSource::Sparkle)
            .count();
        let upd_subtitle = if visible_all.is_empty() {
            if ignored_total > 0 {
                format!("无待更新项（已忽略 {} 条更新规则）", ignored_total)
            } else {
                "所有已检测的软件均已是最新版本".into()
            }
        } else {
            format!(
                "共检测到 {} 项可更新（Homebrew {} · Sparkle {}{}）",
                visible_all.len(),
                brew_count,
                sparkle_count,
                if ignored_total > 0 {
                    format!(" · 已忽略 {}", ignored_total)
                } else {
                    String::new()
                }
            )
        };

        // 构建已忽略条目清单（用于「已忽略」标签页）
        let mut ignored_rows: Vec<(String, String, String, Option<PathBuf>)> = Vec::new();
        for key in &self.settings.ignored_update_apps {
            let matched = self
                .apps
                .iter()
                .find(|a| a.bundle_id.eq_ignore_ascii_case(key));
            let name = matched
                .map(|a| a.name.clone())
                .unwrap_or_else(|| key.clone());
            let icon = matched.and_then(|a| a.icon_png_path.clone());
            ignored_rows.push((key.clone(), name, "永久忽略更新".into(), icon));
        }
        for (key, ver) in &self.settings.skipped_versions {
            let matched = self
                .apps
                .iter()
                .find(|a| a.bundle_id.eq_ignore_ascii_case(key));
            let name = matched
                .map(|a| a.name.clone())
                .unwrap_or_else(|| key.clone());
            let icon = matched.and_then(|a| a.icon_png_path.clone());
            ignored_rows.push((key.clone(), name, format!("已跳过版本 {}", ver), icon));
        }
        ignored_rows.sort_by_key(|r| r.1.to_lowercase());

        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                "软件更新",
                upd_subtitle,
                Some(update_all_btn.into_any_element()),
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
            .when(self.show_ignored_updates, |d| {
                d.child(self.render_ignored_updates_panel(ignored_rows, cx))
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
                    .when(items.is_empty(), |d| {
                        d.child(
                            card(p)
                                .p(px(36.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.0))
                                .text_color(p.text_subtle)
                                .child("当前筛选下没有待更新的 Homebrew 软件（或未安装 brew）"),
                        )
                    })
                    .children(items.into_iter().map(|item| {
                        let uid = item.id;
                        let ukey = item.stable_key();
                        let item_app_id = item.app_id;
                        let name_copy = item.name.clone();
                        let pkg_name = item
                            .package_name
                            .clone()
                            .unwrap_or_else(|| item.name.clone());
                        let is_cask = item.is_cask;
                        let is_sparkle = item.source == UpdateSource::Sparkle;
                        let is_appstore = item.source == UpdateSource::AppStore;
                        let dl_url = item.download_url.clone();
                        let dl_url_browser = item.download_url.clone();
                        let verify_spec = item.verify_spec();
                        let target_app = item
                            .app_id
                            .and_then(|aid| self.apps.iter().find(|a| a.id == aid));
                        let real_icon_path = target_app.and_then(|a| a.icon_png_path.clone());
                        let target_app_path = target_app.map(|a| a.path.clone());
                        let target_bundle_id = target_app.map(|a| a.bundle_id.clone());
                        let ignore_key = self.update_ignore_key(&item);
                        let ignore_ver = item.to_version.clone();
                        let row_progress = self.active_updates.get(&ukey).cloned();
                        let is_row_updating = row_progress.is_some();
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
                                                if this.active_updates.contains_key(&ukey) {
                                                    return;
                                                }
                                                if is_appstore {
                                                    let store_url = dl_url.clone().unwrap_or_else(|| "macappstore://showUpdatesPage".into());
                                                    if let Err(e) = appcycle_core::update_verify::open_store_url(&store_url) {
                                                        this.set_toast(e, cx);
                                                        return;
                                                    }
                                                    this.watch_pkg_update_completion(ukey.clone(), name_copy.clone(), cx);
                                                    this.set_toast(format!("已打开 Mac App Store 更新 {}，完成后列表将自动刷新", name_copy), cx);
                                                    return;
                                                }
                                                if is_sparkle {
                                                    let (Some(url), Some(app_path), Some(bid)) = (
                                                        dl_url.clone(),
                                                        target_app_path.clone(),
                                                        target_bundle_id.clone(),
                                                    ) else {
                                                        this.set_toast("缺少更新下载地址或应用路径", cx);
                                                        return;
                                                    };
                                                    let nm = name_copy.clone();
                                                    let ukey_poll = ukey.clone();
                                                    let ukey_done = ukey.clone();
                                                    this.active_updates.insert(
                                                        ukey.clone(),
                                                        (0.02, "准备下载更新…".into()),
                                                    );
                                                    cx.notify();

                                                    let shared = Arc::new(Mutex::new((
                                                        0.02f32,
                                                        "准备下载更新…".to_string(),
                                                    )));
                                                    let s_poll = shared.clone();
                                                    cx.spawn(async move |this, cx| {
                                                        loop {
                                                            cx.background_executor()
                                                                .timer(Duration::from_millis(120))
                                                                .await;
                                                            let snap = s_poll
                                                                .lock()
                                                                .ok()
                                                                .map(|g| g.clone());
                                                            let key_check = ukey_poll.clone();
                                                            let alive = this
                                                                .update(cx, |view, cx| {
                                                                    if !view
                                                                        .active_updates
                                                                        .contains_key(&key_check)
                                                                    {
                                                                        return false;
                                                                    }
                                                                    if let Some(val) = snap {
                                                                        view.active_updates
                                                                            .insert(key_check, val);
                                                                        cx.notify();
                                                                    }
                                                                    true
                                                                })
                                                                .unwrap_or(false);
                                                            if !alive {
                                                                break;
                                                            }
                                                        }
                                                    })
                                                    .detach();

                                                    let s_writer = shared.clone();
                                                    let nm_task = nm.clone();
                                                    let spec_task = verify_spec.clone();
                                                    let task = cx.background_executor().spawn(
                                                        async move {
                                                            auto_update_sparkle_app_verified_with_progress(
                                                                &app_path,
                                                                &bid,
                                                                &nm_task,
                                                                &url,
                                                                &spec_task,
                                                                |ratio, msg| {
                                                                    if let Ok(mut g) =
                                                                        s_writer.lock()
                                                                    {
                                                                        *g = (
                                                                            ratio,
                                                                            msg.to_string(),
                                                                        );
                                                                    }
                                                                },
                                                            )
                                                        },
                                                    );
                                                    cx.spawn(async move |this, cx| {
                                                        let res = task.await;
                                                        let _ = this.update(cx, |view, cx| {
                                                            view.active_updates.remove(&ukey_done);
                                                            match res {
                                                                Ok(UpdateOutcome::Updated {
                                                                    new_version,
                                                                }) => {
                                                                    view.updates
                                                                        .retain(|u| u.stable_key() != ukey_done);
                                                                    if let Some(aid) = item_app_id
                                                                        && let Some(a) = view
                                                                            .apps
                                                                            .iter_mut()
                                                                            .find(|a| a.id == aid)
                                                                    {
                                                                        a.version =
                                                                            new_version.clone();
                                                                        a.new_version = None;
                                                                    }
                                                                    save_snapshot_cache(
                                                                        &appcycle_core::SystemSnapshot {
                                                                            apps: view.apps.clone(),
                                                                            updates: view
                                                                                .updates
                                                                                .clone(),
                                                                            cleanup_items: view
                                                                                .cleanup_items
                                                                                .clone(),
                                                                            startup_items: view
                                                                                .startup_items
                                                                                .clone(),
                                                                            fda_granted: view
                                                                                .fda_granted,
                                                                        },
                                                                    );
                                                                    view.push_history(
                                                                        HistoryKind::Update,
                                                                        format!(
                                                                            "自动更新 {} → {}",
                                                                            nm, new_version
                                                                        ),
                                                                        "来源：Sparkle（已校验签名，旧版已入废纸篓）".into(),
                                                                        None,
                                                                    );
                                                                    view.set_toast(
                                                                        format!(
                                                                            "{} 已自动更新至 {}！",
                                                                            nm, new_version
                                                                        ),
                                                                        cx,
                                                                    );
                                                                }
                                                                Ok(UpdateOutcome::OpenedExternally {
                                                                    message,
                                                                }) => {
                                                                    view.watch_pkg_update_completion(
                                                                        ukey_done.clone(),
                                                                        nm.clone(),
                                                                        cx,
                                                                    );
                                                                    view.set_toast(message, cx);
                                                                }
                                                                Err(err) => {
                                                                    view.set_toast(
                                                                        format!(
                                                                            "自动更新失败：{}",
                                                                            err
                                                                        ),
                                                                        cx,
                                                                    );
                                                                }
                                                            }
                                                        });
                                                    })
                                                    .detach();
                                                    return;
                                                }
                                                let ukey_poll = ukey.clone();
                                                let ukey_done = ukey.clone();
                                                this.active_updates.insert(
                                                    ukey.clone(),
                                                    (0.05, "准备执行 brew upgrade…".into()),
                                                );
                                                let pkg_label = name_copy.clone();
                                                cx.notify();

                                                let shared = Arc::new(Mutex::new((
                                                    0.05f32,
                                                    "准备执行 brew upgrade…".to_string(),
                                                )));
                                                let s_poll = shared.clone();
                                                cx.spawn(async move |this, cx| {
                                                    loop {
                                                        cx.background_executor()
                                                            .timer(Duration::from_millis(120))
                                                            .await;
                                                        let snap = s_poll
                                                            .lock()
                                                            .ok()
                                                            .map(|g| g.clone());
                                                        let key_check = ukey_poll.clone();
                                                        let alive = this
                                                            .update(cx, |view, cx| {
                                                                if !view
                                                                    .active_updates
                                                                    .contains_key(&key_check)
                                                                {
                                                                    return false;
                                                                }
                                                                if let Some(val) = snap {
                                                                    view.active_updates
                                                                        .insert(key_check, val);
                                                                    cx.notify();
                                                                }
                                                                true
                                                            })
                                                            .unwrap_or(false);
                                                        if !alive {
                                                            break;
                                                        }
                                                    }
                                                })
                                                .detach();

                                                let s_writer = shared.clone();
                                                let pkg_task = pkg_name.clone();
                                                let task = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        upgrade_homebrew_package_with_progress(
                                                            &pkg_task,
                                                            is_cask,
                                                            |ratio, msg| {
                                                                if let Ok(mut g) =
                                                                    s_writer.lock()
                                                                {
                                                                    *g = (
                                                                        ratio,
                                                                        msg.to_string(),
                                                                    );
                                                                }
                                                            },
                                                        )
                                                    });
                                                cx.spawn(async move |this, cx| {
                                                    let res = task.await;
                                                    let _ = this.update(cx, |view, cx| {
                                                        view.active_updates.remove(&ukey_done);
                                                        match res {
                                                            Ok(msg) => {
                                                                view.updates
                                                                    .retain(|u| u.stable_key() != ukey_done);
                                                                if let Some(aid) = item_app_id
                                                                    && let Some(a) = view
                                                                        .apps
                                                                        .iter_mut()
                                                                        .find(|a| a.id == aid)
                                                                {
                                                                    if let Some(v) =
                                                                        appcycle_core::scanner::read_app_version(
                                                                            &PathBuf::from(&a.path),
                                                                        )
                                                                    {
                                                                        a.version = v;
                                                                    }
                                                                    a.new_version = None;
                                                                }
                                                                save_snapshot_cache(
                                                                    &appcycle_core::SystemSnapshot {
                                                                        apps: view.apps.clone(),
                                                                        updates: view
                                                                            .updates
                                                                            .clone(),
                                                                        cleanup_items: view
                                                                            .cleanup_items
                                                                            .clone(),
                                                                        startup_items: view
                                                                            .startup_items
                                                                            .clone(),
                                                                        fda_granted: view
                                                                            .fda_granted,
                                                                    },
                                                                );
                                                                view.push_history(
                                                                    HistoryKind::Update,
                                                                    format!("升级 {}", pkg_label),
                                                                    "来源：Homebrew".into(),
                                                                    None,
                                                                );
                                                                view.set_toast(msg, cx);
                                                            }
                                                            Err(err) => {
                                                                view.set_toast(
                                                                    format!("升级失败：{}", err),
                                                                    cx,
                                                                );
                                                            }
                                                        }
                                                    });
                                                })
                                                .detach();
                                            }))
                                            .child(if is_row_updating {
                                                "更新中…"
                                            } else if is_appstore {
                                                "前往商店"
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
