use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::homebrew::{
    BrewUpgradeOutcome, check_disk_app_already_up_to_date, format_app_already_up_to_date,
    upgrade_homebrew_package_checked_with_progress,
};
use appcycle_core::sparkle::{SnapshotPolicy, UpdateOutcome, update_with_policies};
use appcycle_core::update_verify::UnnotarizedPolicy;
use appcycle_core::{HistoryKind, UpdateItem, UpdateSource};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, updates as i18n};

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

    pub(crate) fn persist_snapshot_cache(&self) {
        save_snapshot_cache(&appcycle_core::SystemSnapshot {
            apps: self.apps.clone(),
            updates: self.updates.clone(),
            cleanup_items: self.cleanup_items.clone(),
            startup_items: self.startup_items.clone(),
            fda_granted: self.fda_granted,
        });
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
            self.set_toast(i18n::toast_offline_mas(current_locale()), cx);
            return;
        }
        if !self.is_brew_installed() {
            self.copy_mas_install_cmd(cx);
            return;
        }
        self.installing_mas = true;
        self.set_toast(i18n::toast_installing_mas(current_locale()), cx);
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
                let loc = current_locale();
                view.installing_mas = false;
                view.mas_installed = res.1;
                match res.0 {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Update,
                            i18n::history_install_mas_title(loc).into(),
                            i18n::history_install_mas_detail(loc).into(),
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
        let loc = current_locale();
        if appcycle_core::process::copy_to_clipboard("brew install mas").is_ok() {
            self.set_toast(i18n::toast_mas_cmd_copied(loc), cx);
        } else {
            self.set_toast(i18n::toast_mas_cmd_copy_failed(loc), cx);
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
                let loc = current_locale();
                view.mas_installed = ok;
                if ok {
                    view.set_toast(i18n::toast_mas_detected(loc), cx);
                    view.trigger_manual_update_check(cx);
                } else {
                    view.set_toast(i18n::toast_mas_not_found(loc), cx);
                }
            });
        })
        .detach();
    }

    /// 触发单个软件更新条目（自动分发 Toolchain / Mac App Store / Sparkle & 直链 / Homebrew）。
    pub(crate) fn trigger_single_item_update(&mut self, item: UpdateItem, cx: &mut Context<Self>) {
        if self.settings.offline_mode {
            self.set_toast(i18n::toast_offline_enabled(current_locale()), cx);
            return;
        }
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

        if let Some(cur_ver) = check_disk_app_already_up_to_date(
            target_app_path.as_deref().map(std::path::Path::new),
            Some(&item.to_version),
        ) {
            self.prune_stale_updates();
            self.persist_snapshot_cache();
            self.set_toast(format_app_already_up_to_date(&name_copy, &cur_ver), cx);
            self.sync_tray_status(cx);
            return;
        }

        if is_toolchain {
            self.trigger_toolchain_upgrade(ukey, pkg_name, name_copy, item.to_version, cx);
            return;
        }
        if is_appstore {
            let store_url = dl_url.unwrap_or_else(|| "macappstore://showUpdatesPage".into());
            if self.mas_installed && appcycle_core::appstore::is_valid_mas_app_id(&pkg_name) {
                let adam_id = pkg_name;
                let nm = name_copy;
                let to_ver_expected = item.to_version.clone();
                let ukey_done = ukey.clone();
                self.active_updates.insert(
                    ukey,
                    (0.25, i18n::progress_mas_upgrading(current_locale()).into()),
                );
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
                        let loc = current_locale();
                        view.active_updates.remove(&ukey_done);
                        let (mas_res, disk_info) = res;
                        let disk_reached = disk_info.as_ref().is_some_and(|(v, bv)| {
                            !appcycle_core::sparkle::is_newer_than_app(
                                &to_ver_expected,
                                v,
                                bv.as_deref(),
                            )
                        });
                        let is_auth_cancelled = mas_res.as_ref().err().is_some_and(|err_msg| {
                            let lower = err_msg.to_ascii_lowercase();
                            err_msg.contains("已取消管理员授权")
                                || err_msg.contains("密码验证未通过")
                                || lower.contains("cancelled")
                                || lower.contains("canceled")
                                || lower.contains("authentication failed")
                                || lower.contains("password verification failed")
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
                            view.persist_snapshot_cache();
                            view.push_history(
                                HistoryKind::Update,
                                i18n::history_upgrade_ver(loc, &nm, &to_ver_expected),
                                i18n::history_source_mas(loc).into(),
                                None,
                            );
                            view.set_toast(
                                i18n::toast_mas_upgraded(loc, &nm, &to_ver_expected),
                                cx,
                            );
                            view.sync_tray_status(cx);
                        } else if let Err(ref err_msg) = mas_res
                            && is_auth_cancelled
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
                            view.set_toast(i18n::toast_mas_fallback_store(loc, &nm), cx);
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
                i18n::toast_store_opened_watch(current_locale(), &name_copy),
                cx,
            );
            return;
        }
        if is_sparkle {
            let (Some(url), Some(app_path), Some(bid)) =
                (dl_url, target_app_path, target_bundle_id)
            else {
                self.set_toast(i18n::toast_no_direct_installer(current_locale()), cx);
                return;
            };
            let nm = name_copy;
            let ukey_poll = ukey.clone();
            let ukey_done = ukey.clone();
            let prep_msg = i18n::progress_prepare_download(current_locale());
            self.active_updates.insert(ukey, (0.02, prep_msg.into()));
            cx.notify();

            let shared = Arc::new(Mutex::new((0.02f32, prep_msg.to_string())));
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
                let confirm_unnotarized =
                    |n: &str, v: &str| super::snapshot_prompt::confirm_unnotarized_update(n, v);
                update_with_policies(
                    &app_path,
                    &bid,
                    &nm_task,
                    &url,
                    &verify_spec,
                    backup,
                    UnnotarizedPolicy::ConfirmOnce(&confirm_unnotarized),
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
                    let loc = current_locale();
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
                            view.persist_snapshot_cache();
                            view.push_history(
                                HistoryKind::Update,
                                i18n::history_auto_update_title(loc, &nm, &new_version),
                                i18n::history_source_direct(loc).into(),
                                None,
                            );
                            view.set_toast(i18n::toast_auto_updated(loc, &nm, &new_version), cx);
                            view.sync_tray_status(cx);
                        }
                        Ok(UpdateOutcome::OpenedExternally { message }) => {
                            view.watch_pkg_update_completion(ukey_done, nm, cx);
                            view.set_toast(message, cx);
                        }
                        Err(err) => {
                            view.set_toast(i18n::toast_auto_update_failed(loc, &err), cx);
                        }
                    }
                });
            })
            .detach();
            return;
        }

        let ukey_poll = ukey.clone();
        let ukey_done = ukey.clone();
        let prep_brew = i18n::progress_prepare_brew_upgrade(current_locale());
        self.active_updates.insert(ukey, (0.05, prep_brew.into()));
        let pkg_label = name_copy;
        cx.notify();

        let shared = Arc::new(Mutex::new((0.05f32, prep_brew.to_string())));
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
        let to_ver_expected = item.to_version;
        let task = cx.background_executor().spawn(async move {
            upgrade_homebrew_package_checked_with_progress(
                &pkg_name,
                is_cask,
                target_app_path.as_deref().map(std::path::Path::new),
                Some(&to_ver_expected),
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
                let loc = current_locale();
                view.active_updates.remove(&ukey_done);
                match res {
                    Ok(outcome) => {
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
                        view.persist_snapshot_cache();
                        match outcome {
                            BrewUpgradeOutcome::Upgraded(msg) => {
                                view.push_history(
                                    HistoryKind::Update,
                                    i18n::history_upgrade_pkg(loc, &pkg_label),
                                    i18n::history_source_homebrew(loc).into(),
                                    None,
                                );
                                view.set_toast(msg, cx);
                            }
                            BrewUpgradeOutcome::AlreadyUpToDate {
                                current_version, ..
                            } => {
                                view.set_toast(
                                    format_app_already_up_to_date(&pkg_label, &current_version),
                                    cx,
                                );
                            }
                        }
                        view.sync_tray_status(cx);
                    }
                    Err(err) => {
                        let before = view.updates.len();
                        view.prune_stale_updates();
                        if view.updates.len() != before {
                            view.persist_snapshot_cache();
                            view.sync_tray_status(cx);
                        }
                        view.set_toast(i18n::toast_upgrade_failed(loc, &err), cx);
                    }
                }
            });
        })
        .detach();
    }

    /// 将当前可见待更新列表渲染为 Markdown 并复制到系统剪贴板。
    pub(crate) fn copy_updates_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let visible = self.visible_updates();
        let md = appcycle_core::updates_report::format_updates_markdown(&visible, loc);
        match appcycle_core::process::copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(i18n::toast_copied_md(loc, visible.len()), cx),
            Err(e) => self.set_toast(i18n::toast_action_failed(loc, &e), cx),
        }
    }

    /// 在后台线程将当前可见待更新列表原子导出为 JSON 至 Downloads 目录。
    pub(crate) fn export_updates_json_action(&mut self, cx: &mut Context<Self>) {
        let visible = self.visible_updates();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { appcycle_core::updates_report::export_updates_json(&visible) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(path) => {
                        let short = appcycle_core::fs_utils::shorten_home(&path);
                        view.set_toast(i18n::toast_exported_json(loc, &short), cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_action_failed(loc, &e), cx),
                }
            });
        })
        .detach();
    }

    /// 生成并复制全部待更新开发工具链的终端升级命令脚本。
    pub(crate) fn copy_toolchain_commands_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let visible = self.visible_updates();
        let Some(script) = appcycle_core::updates_report::format_toolchain_upgrade_script(&visible)
        else {
            self.set_toast(i18n::toast_no_tc_cmds(loc), cx);
            return;
        };
        let count = script.lines().count();
        match appcycle_core::process::copy_to_clipboard(&script) {
            Ok(()) => self.set_toast(i18n::toast_copied_tc_cmds(loc, count), cx),
            Err(e) => self.set_toast(i18n::toast_action_failed(loc, &e), cx),
        }
    }

    /// 依次串行升级全部可见开发工具链更新项，复用批量升级锁与顶部进度横幅。
    pub(crate) fn start_batch_toolchain_upgrade(&mut self, cx: &mut Context<Self>) {
        if self.upgrading_all {
            return;
        }
        let loc = current_locale();
        if self.settings.offline_mode {
            self.set_toast(i18n::toast_tc_offline(loc), cx);
            return;
        }
        let visible = self.visible_updates();
        let queue: Vec<UpdateItem> = visible
            .into_iter()
            .filter(|u| {
                u.source == UpdateSource::Toolchain
                    && !self.active_updates.contains_key(&u.stable_key())
            })
            .collect();
        if queue.is_empty() {
            self.set_toast(i18n::toast_no_tc_cmds(loc), cx);
            return;
        }

        let total = queue.len();
        self.upgrading_all = true;
        for (idx, item) in queue.iter().enumerate() {
            let key = item.stable_key();
            let msg = if idx == 0 {
                i18n::tc_batch_progress(loc, &item.name, 1, total)
            } else {
                i18n::tc_batch_queued(loc, idx + 1, total)
            };
            self.active_updates
                .insert(key, (if idx == 0 { 0.15 } else { 0.0 }, msg));
        }
        self.batch_upgrade_progress = Some((
            1,
            total,
            0.05,
            i18n::tc_batch_progress(loc, &queue[0].name, 1, total),
        ));
        self.set_toast(i18n::toast_tc_batch_start(loc, total), cx);

        cx.spawn(async move |this, cx| {
            let mut succeeded: Vec<String> = Vec::new();
            let mut failed: Vec<(String, String)> = Vec::new();

            for (idx, item) in queue.into_iter().enumerate() {
                let ukey = item.stable_key();
                let pkg_label = item.name.clone();
                let pkg_spec = item
                    .package_name
                    .clone()
                    .unwrap_or_default()
                    .trim()
                    .to_string();

                let _ = this.update(cx, |view, cx| {
                    let loc = current_locale();
                    let ratio = ((idx as f32 + 0.15) / total as f32).clamp(0.05, 0.99);
                    let msg = i18n::tc_batch_progress(loc, &pkg_label, idx + 1, total);
                    view.active_updates
                        .insert(ukey.clone(), (0.25, msg.clone()));
                    view.batch_upgrade_progress = Some((idx + 1, total, ratio, msg));
                    cx.notify();
                });

                let res = if pkg_spec.is_empty() {
                    Err(i18n::toast_no_tc_cmds(current_locale()).to_string())
                } else {
                    cx.background_executor()
                        .spawn(async move {
                            appcycle_core::toolchain::upgrade_toolchain_item(&pkg_spec)
                        })
                        .await
                };

                let _ = this.update(cx, |view, cx| {
                    view.active_updates.remove(&ukey);
                    match res {
                        Ok(_) => {
                            succeeded.push(pkg_label.clone());
                            view.updates.retain(|u| u.stable_key() != ukey);
                            view.persist_snapshot_cache();
                            view.sync_tray_status(cx);
                        }
                        Err(err) => failed.push((pkg_label.clone(), err)),
                    }
                    let done_ratio = ((idx + 1) as f32 / total as f32).clamp(0.05, 1.0);
                    view.batch_upgrade_progress = Some((
                        (idx + 1).min(total),
                        total,
                        done_ratio,
                        i18n::tc_batch_progress(
                            current_locale(),
                            &pkg_label,
                            (idx + 1).min(total),
                            total,
                        ),
                    ));
                    cx.notify();
                });
            }

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.upgrading_all = false;
                view.batch_upgrade_progress = None;
                let ok_cnt = succeeded.len();
                if ok_cnt > 0 {
                    view.push_history(
                        HistoryKind::Update,
                        i18n::tc_batch_history_title(loc, ok_cnt, total),
                        i18n::tc_batch_history_detail(loc, &succeeded, &failed),
                        None,
                    );
                }
                view.set_toast(i18n::toast_tc_batch_done(loc, ok_cnt, &failed), cx);
                view.sync_tray_status(cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use appcycle_core::Locale;

    use crate::i18n::updates as i18n;

    #[test]
    fn updates_report_and_batch_toolchain_i18n_align_zh_and_en() {
        assert_eq!(i18n::btn_copy_md(Locale::ZhHans), "复制清单");
        assert_eq!(i18n::btn_copy_md(Locale::En), "Copy MD");
        assert_eq!(i18n::btn_export_json(Locale::ZhHans), "导出 JSON");
        assert_eq!(i18n::btn_export_json(Locale::En), "Export JSON");
        assert_eq!(
            i18n::btn_copy_toolchain_cmds(Locale::ZhHans),
            "复制工具链命令"
        );
        assert_eq!(i18n::btn_copy_toolchain_cmds(Locale::En), "Copy Commands");

        assert_eq!(
            i18n::btn_upgrade_toolchain_all(Locale::ZhHans, 3, false, false),
            "升级工具链 (3)"
        );
        assert_eq!(
            i18n::btn_upgrade_toolchain_all(Locale::En, 3, false, false),
            "Upgrade Toolchain (3)"
        );
        assert_eq!(
            i18n::btn_upgrade_toolchain_all(Locale::En, 3, true, false),
            "Offline"
        );
        assert_eq!(
            i18n::btn_upgrade_toolchain_all(Locale::ZhHans, 3, false, true),
            "批量升级中…"
        );

        assert!(i18n::toolchain_batch_summary(Locale::En, 1).contains("1 dev toolchain update"));
        assert!(i18n::toolchain_batch_summary(Locale::En, 2).contains("2 dev toolchain updates"));

        let done_ok = i18n::toast_tc_batch_done(Locale::En, 2, &[]);
        assert!(done_ok.contains("2 updated"));
        let done_err = i18n::toast_tc_batch_done(
            Locale::ZhHans,
            1,
            &[("ruff".into(), "network error".into())],
        );
        assert!(done_err.contains("成功 1 项，失败 1 项"));
    }
}
