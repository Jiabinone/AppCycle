use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::homebrew::upgrade_homebrew_package_with_progress;
use appcycle_core::sparkle::{SnapshotPolicy, UpdateOutcome, update_with_snapshot_policy};
use appcycle_core::{HistoryKind, UpdateItem, UpdateSource};
use gpui::Context;

use crate::app_view::AppCycleView;

impl AppCycleView {
    pub(crate) fn start_update_scheduler(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                let Ok(should_check) = this.update(cx, |view, _| {
                    let hours = view.settings.auto_check_updates_hours;
                    if view.settings.offline_mode
                        || hours == 0
                        || view.scanning
                        || view.loading
                        || view.upgrading_all
                        || !view.active_updates.is_empty()
                        || view.apps.is_empty()
                    {
                        return false;
                    }
                    view.last_update_check.elapsed() >= Duration::from_secs(hours * 3600)
                }) else {
                    break;
                };
                if should_check
                    && this
                        .update(cx, |view, cx| {
                            view.trigger_updates_only_scan(cx);
                        })
                        .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(crate) fn update_ignore_key(&self, item: &UpdateItem) -> String {
        item.app_id
            .and_then(|aid| self.apps.iter().find(|a| a.id == aid))
            .map(|a| a.bundle_id.to_lowercase())
            .unwrap_or_else(|| item.stable_key())
    }

    pub(crate) fn is_update_hidden(&self, item: &UpdateItem) -> bool {
        let key = self.update_ignore_key(item);
        self.settings.is_update_ignored(&key, &item.to_version)
    }

    pub(crate) fn visible_updates(&self) -> Vec<UpdateItem> {
        self.updates
            .iter()
            .filter(|u| !self.is_update_hidden(u))
            .cloned()
            .collect()
    }

    /// 剔除已更新到目标版本（或更高版本）的陈旧更新项，防止缓存或异步竞态导致重复提示。
    pub(crate) fn prune_stale_updates(&mut self) {
        appcycle_core::brew_api::reconcile_cached_cask_update_sources(&mut self.updates);
        let mut stale_app_ids = Vec::new();
        let active_keys: std::collections::HashSet<String> =
            self.active_updates.keys().cloned().collect();
        self.updates.retain(|u| {
            if active_keys.contains(&u.stable_key()) {
                return true;
            }
            let Some(aid) = u.app_id else {
                return true;
            };
            let Some(app) = self.apps.iter_mut().find(|a| a.id == aid) else {
                return false;
            };
            if let Some((ver, build_ver)) =
                appcycle_core::update_verify::read_app_version_info(&PathBuf::from(&app.path))
            {
                app.version = ver;
                app.build_version = build_ver;
            }
            if !appcycle_core::sparkle::is_newer_than_app(
                &u.to_version,
                &app.version,
                app.build_version.as_deref(),
            ) {
                stale_app_ids.push(aid);
                false
            } else {
                true
            }
        });
        for aid in stale_app_ids {
            if let Some(a) = self.apps.iter_mut().find(|a| a.id == aid) {
                a.new_version = None;
            }
        }
    }

    /// 一键通过 Homebrew 后台安装 `mas` CLI，完成后刷新状态并自动重检更新。
    pub(crate) fn trigger_install_mas(&mut self, cx: &mut Context<Self>) {
        if self.installing_mas {
            return;
        }
        if self.settings.offline_mode {
            self.set_toast("当前处于离线模式，请关闭离线模式后再安装 mas", cx);
            return;
        }
        if !self.is_brew_installed() {
            self.copy_mas_install_cmd(cx);
            return;
        }
        self.installing_mas = true;
        self.set_toast("正在通过 Homebrew 安装 mas CLI…", cx);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let r = appcycle_core::appstore::install_mas_via_homebrew();
                    let ok = appcycle_core::appstore::find_mas().is_some();
                    (r, ok)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.installing_mas = false;
                view.mas_installed = res.1;
                match res.0 {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Update,
                            "安装 mas (Mac App Store CLI)".into(),
                            "来源：Homebrew Formula · 已启用原生 App Store 更新检测".into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.trigger_manual_update_check(cx);
                    }
                    Err(err) => {
                        view.set_toast(err, cx);
                    }
                }
            });
        })
        .detach();
    }

    /// 复制 `brew install mas` 命令到系统剪贴板并给出指引。
    pub(crate) fn copy_mas_install_cmd(&mut self, cx: &mut Context<Self>) {
        if appcycle_core::process::copy_to_clipboard("brew install mas").is_ok() {
            self.set_toast(
                "已复制 `brew install mas`，在终端执行完成后点击「重新检测」即可启用",
                cx,
            );
        } else {
            self.set_toast("复制失败，请在终端手动运行：brew install mas", cx);
        }
    }

    /// 重新检测本机 `mas` 安装状态。
    pub(crate) fn recheck_mas_status(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let ok = cx
                .background_executor()
                .spawn(async move { appcycle_core::appstore::find_mas().is_some() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.mas_installed = ok;
                if ok {
                    view.set_toast("已检测到 mas CLI，正在刷新 App Store 更新…", cx);
                    view.trigger_manual_update_check(cx);
                } else {
                    view.set_toast(
                        "尚未检测到 mas（期望位于 /opt/homebrew/bin/mas 或 /usr/local/bin/mas）",
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    /// 触发单个软件更新条目（自动分发 Toolchain / Mac App Store / Sparkle & 直链 / Homebrew）。
    pub(crate) fn trigger_single_item_update(&mut self, item: UpdateItem, cx: &mut Context<Self>) {
        let ukey = item.stable_key();
        if self.active_updates.contains_key(&ukey) {
            return;
        }
        let item_app_id = item.app_id;
        let name_copy = item.name.clone();
        let pkg_name = item
            .package_name
            .clone()
            .unwrap_or_else(|| item.name.clone());
        let is_cask = item.is_cask;
        let dl_url = item.download_url.clone();
        let cask_missing_on_disk = item.source == UpdateSource::Homebrew
            && is_cask
            && !appcycle_core::brew_api::is_cask_installed_on_disk(&pkg_name);
        let is_sparkle =
            item.source == UpdateSource::Sparkle || (cask_missing_on_disk && dl_url.is_some());
        let is_appstore = item.source == UpdateSource::AppStore;
        let is_toolchain = item.source == UpdateSource::Toolchain;
        let verify_spec = item.verify_spec();
        let target_app = item
            .app_id
            .and_then(|aid| self.apps.iter().find(|a| a.id == aid));
        let target_app_path = target_app.map(|a| a.path.clone());
        let target_bundle_id = target_app.map(|a| a.bundle_id.clone());

        if is_toolchain {
            self.trigger_toolchain_upgrade(ukey, pkg_name, name_copy, cx);
            return;
        }
        if is_appstore {
            let store_url = dl_url.unwrap_or_else(|| "macappstore://showUpdatesPage".into());
            if self.mas_installed && appcycle_core::appstore::is_valid_mas_app_id(&pkg_name) {
                let adam_id = pkg_name;
                let nm = name_copy;
                let to_ver_expected = item.to_version.clone();
                let ukey_done = ukey.clone();
                self.active_updates
                    .insert(ukey, (0.25, "正在调用 mas 升级 App Store 应用…".into()));
                cx.notify();

                cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move {
                            let r = appcycle_core::appstore::upgrade_mas_app(&adam_id);
                            let disk = target_app_path.as_ref().and_then(|p| {
                                appcycle_core::update_verify::read_app_version_info(
                                    std::path::Path::new(p),
                                )
                            });
                            (r, disk)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.active_updates.remove(&ukey_done);
                        let (mas_res, disk_info) = res;
                        let disk_reached = disk_info.as_ref().is_some_and(|(v, bv)| {
                            !appcycle_core::sparkle::is_newer_than_app(
                                &to_ver_expected,
                                v,
                                bv.as_deref(),
                            )
                        });
                        if mas_res.is_ok() && (disk_reached || item_app_id.is_none()) {
                            view.updates.retain(|u| u.stable_key() != ukey_done);
                            if let Some(aid) = item_app_id
                                && let Some(a) = view.apps.iter_mut().find(|a| a.id == aid)
                                && let Some((v, bv)) = disk_info
                            {
                                a.version = v;
                                a.build_version = bv;
                                a.new_version = None;
                            }
                            save_snapshot_cache(&appcycle_core::SystemSnapshot {
                                apps: view.apps.clone(),
                                updates: view.updates.clone(),
                                cleanup_items: view.cleanup_items.clone(),
                                startup_items: view.startup_items.clone(),
                                fda_granted: view.fda_granted,
                            });
                            view.push_history(
                                HistoryKind::Update,
                                format!("升级 {} → {}", nm, to_ver_expected),
                                "来源：Mac App Store (mas)".into(),
                                None,
                            );
                            view.set_toast(
                                format!("{} 已通过 mas 升级至 {}！", nm, to_ver_expected),
                                cx,
                            );
                            view.sync_tray_status(cx);
                        } else if let Err(ref err_msg) = mas_res
                            && (err_msg.contains("已取消管理员授权")
                                || err_msg.contains("密码验证未通过"))
                        {
                            view.set_toast(err_msg.clone(), cx);
                        } else {
                            // macOS 15+/26+ 对 root:wheel 商店包限制普通用户静默覆盖时，无缝接力打开对应 App Store 页并监听完成
                            if let Err(e) = appcycle_core::update_verify::open_store_url(&store_url)
                            {
                                view.set_toast(e, cx);
                                return;
                            }
                            view.watch_pkg_update_completion(ukey_done, nm.clone(), cx);
                            view.set_toast(
                                format!(
                                    "系统要求在 App Store 确认授权，已打开 {} 更新页，完成后列表将自动刷新",
                                    nm
                                ),
                                cx,
                            );
                        }
                    });
                })
                .detach();
                return;
            }
            if let Err(e) = appcycle_core::update_verify::open_store_url(&store_url) {
                self.set_toast(e, cx);
                return;
            }
            self.watch_pkg_update_completion(ukey, name_copy.clone(), cx);
            self.set_toast(
                format!(
                    "已打开 Mac App Store 更新 {}，完成后列表将自动刷新",
                    name_copy
                ),
                cx,
            );
            return;
        }
        if is_sparkle {
            let (Some(url), Some(app_path), Some(bid)) =
                (dl_url, target_app_path, target_bundle_id)
            else {
                self.set_toast("该应用未提供直链安装包，请直接在应用内检查更新", cx);
                return;
            };
            let nm = name_copy;
            let ukey_poll = ukey.clone();
            let ukey_done = ukey.clone();
            self.active_updates
                .insert(ukey, (0.02, "准备下载更新…".into()));
            cx.notify();

            let shared = Arc::new(Mutex::new((0.02f32, "准备下载更新…".to_string())));
            let s_poll = shared.clone();
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                    let snap = s_poll.lock().ok().map(|g| g.clone());
                    let key_check = ukey_poll.clone();
                    let alive = this
                        .update(cx, |view, cx| {
                            if !view.active_updates.contains_key(&key_check) {
                                return false;
                            }
                            if let Some(val) = snap {
                                view.active_updates.insert(key_check, val);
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

            let s_writer = shared;
            let nm_task = nm.clone();
            let backup_enabled = self.settings.auto_backup_before_update;
            let task = cx.background_executor().spawn(async move {
                let confirm =
                    |err: &str| super::snapshot_prompt::continue_without_snapshot(&nm_task, err);
                let backup = if backup_enabled {
                    SnapshotPolicy::ConfirmOnce(&confirm)
                } else {
                    SnapshotPolicy::Disabled
                };
                update_with_snapshot_policy(
                    &app_path,
                    &bid,
                    &nm_task,
                    &url,
                    &verify_spec,
                    backup,
                    |ratio, msg| {
                        if let Ok(mut g) = s_writer.lock() {
                            *g = (ratio, msg.to_string());
                        }
                    },
                )
            });
            cx.spawn(async move |this, cx| {
                let res = task.await;
                let _ = this.update(cx, |view, cx| {
                    view.active_updates.remove(&ukey_done);
                    match res {
                        Ok(UpdateOutcome::Updated { new_version }) => {
                            view.updates.retain(|u| u.stable_key() != ukey_done);
                            if let Some(aid) = item_app_id
                                && let Some(a) = view.apps.iter_mut().find(|a| a.id == aid)
                            {
                                if let Some((v, bv)) =
                                    appcycle_core::update_verify::read_app_version_info(
                                        &PathBuf::from(&a.path),
                                    )
                                {
                                    a.version = v;
                                    a.build_version = bv;
                                } else {
                                    a.version = new_version.clone();
                                }
                                a.new_version = None;
                            }
                            save_snapshot_cache(&appcycle_core::SystemSnapshot {
                                apps: view.apps.clone(),
                                updates: view.updates.clone(),
                                cleanup_items: view.cleanup_items.clone(),
                                startup_items: view.startup_items.clone(),
                                fda_granted: view.fda_granted,
                            });
                            view.push_history(
                                HistoryKind::Update,
                                format!("自动更新 {} → {}", nm, new_version),
                                "来源：直链更新（已校验开发者签名与公证）".into(),
                                None,
                            );
                            view.set_toast(format!("{} 已自动更新至 {}！", nm, new_version), cx);
                            view.sync_tray_status(cx);
                        }
                        Ok(UpdateOutcome::OpenedExternally { message }) => {
                            view.watch_pkg_update_completion(ukey_done, nm, cx);
                            view.set_toast(message, cx);
                        }
                        Err(err) => {
                            view.set_toast(format!("自动更新失败：{}", err), cx);
                        }
                    }
                });
            })
            .detach();
            return;
        }

        let ukey_poll = ukey.clone();
        let ukey_done = ukey.clone();
        self.active_updates
            .insert(ukey, (0.05, "准备执行 brew upgrade…".into()));
        let pkg_label = name_copy;
        cx.notify();

        let shared = Arc::new(Mutex::new((0.05f32, "准备执行 brew upgrade…".to_string())));
        let s_poll = shared.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let snap = s_poll.lock().ok().map(|g| g.clone());
                let key_check = ukey_poll.clone();
                let alive = this
                    .update(cx, |view, cx| {
                        if !view.active_updates.contains_key(&key_check) {
                            return false;
                        }
                        if let Some(val) = snap {
                            view.active_updates.insert(key_check, val);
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

        let s_writer = shared;
        let task = cx.background_executor().spawn(async move {
            upgrade_homebrew_package_with_progress(&pkg_name, is_cask, |ratio, msg| {
                if let Ok(mut g) = s_writer.lock() {
                    *g = (ratio, msg.to_string());
                }
            })
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.active_updates.remove(&ukey_done);
                match res {
                    Ok(msg) => {
                        view.updates.retain(|u| u.stable_key() != ukey_done);
                        if let Some(aid) = item_app_id
                            && let Some(a) = view.apps.iter_mut().find(|a| a.id == aid)
                        {
                            if let Some((v, bv)) =
                                appcycle_core::update_verify::read_app_version_info(&PathBuf::from(
                                    &a.path,
                                ))
                            {
                                a.version = v;
                                a.build_version = bv;
                            }
                            a.new_version = None;
                        }
                        save_snapshot_cache(&appcycle_core::SystemSnapshot {
                            apps: view.apps.clone(),
                            updates: view.updates.clone(),
                            cleanup_items: view.cleanup_items.clone(),
                            startup_items: view.startup_items.clone(),
                            fda_granted: view.fda_granted,
                        });
                        view.push_history(
                            HistoryKind::Update,
                            format!("升级 {}", pkg_label),
                            "来源：Homebrew".into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.sync_tray_status(cx);
                    }
                    Err(err) => {
                        view.set_toast(format!("升级失败：{}", err), cx);
                    }
                }
            });
        })
        .detach();
    }
}
