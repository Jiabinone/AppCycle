use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::HistoryKind;
use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::watcher::snapshot_app_paths;
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{apps as t, current_locale};
use crate::views::updates_page::brew_batch_candidate;

impl AppCycleView {
    pub(crate) fn trigger_scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            return;
        }
        let is_empty = self.apps.is_empty();
        self.loading = is_empty;
        self.scanning = true;
        self.scan_progress_ratio = 0.05;
        let prep_lbl = t::scan_preparing(current_locale());
        self.scan_progress_label = prep_lbl.clone();
        cx.notify();

        let progress_shared: Arc<Mutex<(f32, String)>> = Arc::new(Mutex::new((0.05, prep_lbl)));

        // 启动轻量的进度同步定时器（每 120ms 刷新一次 UI，扫描结束后自动退出）
        let p_poll = progress_shared.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let snap = p_poll.lock().ok().map(|g| g.clone());
                let keep_going = this
                    .update(cx, |view, cx| {
                        if !view.scanning {
                            return false;
                        }
                        if let Some((ratio, label)) = snap {
                            view.scan_progress_ratio = ratio;
                            view.scan_progress_label = label;
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        let settings = self.settings.clone();

        // 阶段 1：仅在完全无数据时执行极速首屏扫描（~100-300ms 先铺满应用列表）
        if is_empty {
            let s1 = settings.clone();
            let fast_task = cx
                .background_executor()
                .spawn(async move { appcycle_core::scan_fast(&s1) });
            cx.spawn(async move |this, cx| {
                let fast = fast_task.await;
                let _ = this.update(cx, |view, cx| {
                    if view.apps.is_empty() && !fast.apps.is_empty() {
                        view.selected_app_id = fast.apps.first().map(|a| a.id);
                        view.apps = fast.apps;
                        view.startup_items = fast.startup_items;
                        appcycle_core::i18n_refresh::relocalize_app_state(
                            &mut view.apps,
                            &mut view.cleanup_items,
                            &mut view.startup_items,
                            &mut view.updates,
                            &mut [],
                            current_locale(),
                        );
                        view.fda_granted = fast.fda_granted;
                        view.loading = false;
                        cx.notify();
                    }
                });
            })
            .detach();
        }

        // 阶段 2：后台完整本地扫描（实时推送 cur/total 进度）
        let s2 = settings.clone();
        let p_writer = progress_shared.clone();
        let full_task = cx.background_executor().spawn(async move {
            appcycle_core::scan_local_full_with_progress(&s2, |cur, total, name| {
                let ratio = if total > 0 {
                    0.08 + 0.74 * (cur as f32 / total as f32)
                } else {
                    0.5
                };
                let label = if name.ends_with('…') {
                    name.to_string()
                } else {
                    format!("{}/{} · {}", cur, total, name)
                };
                if let Ok(mut g) = p_writer.lock() {
                    *g = (ratio.clamp(0.05, 0.85), label);
                }
            })
        });

        cx.spawn(async move |this, cx| {
            let snapshot = full_task.await;
            let scan = this.update(cx, |view, cx| {
                let had_apps_before = !view.apps.is_empty();
                let prev_selected_bundle = view.selected_app().map(|a| a.bundle_id.clone());

                view.app_snapshot_map = snapshot_app_paths(&snapshot.apps);
                view.apps = snapshot.apps;
                view.cleanup_items = snapshot.cleanup_items;
                view.startup_items = snapshot.startup_items;
                appcycle_core::i18n_refresh::relocalize_app_state(
                    &mut view.apps,
                    &mut view.cleanup_items,
                    &mut view.startup_items,
                    &mut view.updates,
                    &mut [],
                    current_locale(),
                );
                view.fda_granted = snapshot.fda_granted;
                view.loading = false;
                view.scan_progress_ratio = 0.88;
                view.scan_progress_label = t::scan_checking_updates(current_locale());

                // 仅在首次无缓存冷启动加载时默认选中首项；若用户刚卸载应用处于未选中态（或原选中应用已不存在），保持 None 防止误定位其他应用
                view.selected_app_id = match prev_selected_bundle {
                    Some(bid) => view.apps.iter().find(|a| a.bundle_id == bid).map(|a| a.id),
                    None if !had_apps_before => view.apps.first().map(|a| a.id),
                    None => None,
                };

                if view.settings.offline_mode {
                    // 本次扫描会重新分配应用 ID，旧更新项不能关联到新列表。
                    view.updates.clear();
                    view.scanning = false;
                    view.scan_progress_ratio = 1.0;
                    view.scan_progress_label = t::scan_local_done(current_locale());
                    view.volume_space = appcycle_core::fs_utils::root_volume_space();
                }
                save_snapshot_cache(&appcycle_core::SystemSnapshot {
                    apps: view.apps.clone(),
                    updates: view.updates.clone(),
                    cleanup_items: view.cleanup_items.clone(),
                    startup_items: view.startup_items.clone(),
                    fda_granted: view.fda_granted,
                });
                let trend_apps = view.apps.clone();
                let trend_cleanup = view.cleanup_items.clone();
                cx.spawn(async move |this, cx| {
                    let recorded = cx
                        .background_executor()
                        .spawn(async move {
                            let ok = appcycle_core::storage_trend::record_baseline_if_due(
                                &trend_apps,
                                &trend_cleanup,
                                appcycle_core::storage_trend::DEFAULT_AUTO_RECORD_INTERVAL_SECS,
                            )
                            .unwrap_or(false);
                            ok.then(appcycle_core::storage_trend::load_baselines_with_volume)
                                .and_then(Result::ok)
                        })
                        .await;
                    if let Some((fresh, volume)) = recorded {
                        let _ = this.update(cx, |view, cx| {
                            view.volume_space = volume;
                            view.roadmap.storage_trend.baselines = fresh;
                            if view.roadmap.storage_trend.selected_baseline_id.is_none() {
                                view.roadmap.storage_trend.selected_baseline_id = view
                                    .roadmap
                                    .storage_trend
                                    .baselines
                                    .first()
                                    .map(|b| b.id.clone());
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();

                view.refresh_adopt_candidates(cx);
                view.sync_tray_status(cx);
                cx.notify();
                (!view.settings.offline_mode).then(|| {
                    (
                        view.apps.clone(),
                        view.settings.check_homebrew_updates,
                        view.settings.check_toolchain_updates,
                    )
                })
            });
            let Ok(Some((apps_for_updates, check_brew, check_tc))) = scan else {
                return;
            };

            if let Ok(mut g) = progress_shared.lock() {
                *g = (0.83, t::scan_checking_brew_outdated(current_locale()));
            }

            // 阶段 3：完全独立异步检测更新（细粒度推送每一项进度）
            let p_upd = progress_shared.clone();
            let upd_task = cx.background_executor().spawn(async move {
                let mas_ok = appcycle_core::appstore::find_mas().is_some();
                let tc_inv = appcycle_core::toolchain_probe::inspect_installed_toolchains();
                let (u, p) = appcycle_core::scan_updates_for_apps_full_with_progress(
                    apps_for_updates,
                    check_brew,
                    check_tc,
                    |ratio, label| {
                        if let Ok(mut g) = p_upd.lock() {
                            *g = (ratio.clamp(0.82, 0.99), label.to_string());
                        }
                    },
                );
                (u, p, mas_ok, tc_inv)
            });
            let (updates, patches, mas_ok, tc_inv) = upd_task.await;
            let _ = this.update(cx, |view, cx| {
                view.mas_installed = mas_ok;
                view.toolchain_inventory = tc_inv;
                if view.settings.offline_mode {
                    view.scanning = false;
                    view.scan_progress_ratio = 1.0;
                    view.scan_progress_label = t::scan_local_done(current_locale());
                    cx.notify();
                    return;
                }
                for (id, ver) in patches {
                    if let Some(a) = view.apps.iter_mut().find(|a| a.id == id) {
                        a.new_version = Some(ver);
                    }
                }
                // 温柔差分合并：保留所有当前正在升级中的条目，防止重扫打断或抹掉进度条
                view.scanning = false;
                view.scan_progress_ratio = 1.0;
                view.scan_progress_label = t::scan_done(current_locale());
                view.volume_space = appcycle_core::fs_utils::root_volume_space();
                view.merge_updates_and_notify(updates, false, cx);
            });
        })
        .detach();
    }

    /// 「软件更新」页主动触发的轻量并发更新重检（无需重扫全盘大目录，实时展示多源检测进度并弹出完成提示）。
    pub(crate) fn trigger_manual_update_check(&mut self, cx: &mut Context<Self>) {
        if self.settings.offline_mode {
            self.set_toast(t::offline_update_toast(current_locale()), cx);
            return;
        }
        if self.scanning || self.checking_updates || self.loading {
            return;
        }
        if self.apps.is_empty() {
            self.trigger_scan(cx);
            return;
        }
        self.checking_updates = true;
        let chk_lbl = t::checking_updates_concurrent(current_locale());
        self.update_check_label = chk_lbl.clone();
        self.last_update_check = std::time::Instant::now();
        cx.notify();

        let shared = Arc::new(Mutex::new(chk_lbl));
        let s_poll = shared.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let snap = s_poll.lock().ok().map(|g| g.clone());
                let keep_going = this
                    .update(cx, |view, cx| {
                        if !view.checking_updates {
                            return false;
                        }
                        if let Some(lbl) = snap {
                            view.update_check_label = lbl;
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        let mut apps: Vec<_> = self.apps.clone();
        for a in &mut apps {
            a.new_version = None;
            a.residuals.clear();
            a.residuals.shrink_to_fit();
        }
        let check_brew = self.settings.check_homebrew_updates;
        let check_tc = self.settings.check_toolchain_updates;
        let s_writer = shared;
        cx.spawn(async move |this, cx| {
            let (updates, disk_patches, mas_ok, tc_inv) = cx
                .background_executor()
                .spawn(async move {
                    let disk_patches = appcycle_core::refresh_app_versions_from_disk(&mut apps);
                    let mas_ok = appcycle_core::appstore::find_mas().is_some();
                    let tc_inv = appcycle_core::toolchain_probe::inspect_installed_toolchains();
                    let (u, _) = appcycle_core::scan_updates_for_apps_full_with_progress(
                        apps,
                        check_brew,
                        check_tc,
                        |_, label| {
                            if let Ok(mut g) = s_writer.lock() {
                                *g = label.to_string();
                            }
                        },
                    );
                    (u, disk_patches, mas_ok, tc_inv)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.mas_installed = mas_ok;
                view.toolchain_inventory = tc_inv;
                for (id, ver, build_ver) in disk_patches {
                    if let Some(a) = view.apps.iter_mut().find(|a| a.id == id) {
                        a.version = ver;
                        a.build_version = build_ver;
                    }
                }
                view.checking_updates = false;
                view.update_check_label.clear();
                if view.settings.offline_mode {
                    cx.notify();
                    return;
                }
                view.merge_updates_and_notify(updates, false, cx);
            });
        })
        .detach();
    }

    /// 后台轻量级定时更新检测（仅执行阶段 3 网络检测，不重扫全盘大目录）。
    pub(crate) fn trigger_updates_only_scan(&mut self, cx: &mut Context<Self>) {
        if self.settings.offline_mode
            || self.scanning
            || self.checking_updates
            || self.loading
            || self.apps.is_empty()
        {
            return;
        }
        self.last_update_check = std::time::Instant::now();
        let mut apps: Vec<_> = self.apps.clone();
        for a in &mut apps {
            a.new_version = None;
            a.residuals.clear();
            a.residuals.shrink_to_fit();
        }
        let check_brew = self.settings.check_homebrew_updates;
        let check_tc = self.settings.check_toolchain_updates;
        cx.spawn(async move |this, cx| {
            let (updates, disk_patches) = cx
                .background_executor()
                .spawn(async move {
                    let disk_patches = appcycle_core::refresh_app_versions_from_disk(&mut apps);
                    let (u, _) = appcycle_core::scan_updates_for_apps_full_with_progress(
                        apps,
                        check_brew,
                        check_tc,
                        |_, _| {},
                    );
                    (u, disk_patches)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.settings.offline_mode || view.scanning {
                    return;
                }
                for (id, ver, build_ver) in disk_patches {
                    if let Some(a) = view.apps.iter_mut().find(|a| a.id == id) {
                        a.version = ver;
                        a.build_version = build_ver;
                    }
                }
                view.merge_updates_and_notify(updates, true, cx);
            });
        })
        .detach();
    }

    fn merge_updates_and_notify(
        &mut self,
        updates: Vec<appcycle_core::UpdateItem>,
        silent: bool,
        cx: &mut Context<Self>,
    ) {
        self.last_update_check = std::time::Instant::now();
        let mut merged = Vec::new();
        let mut seen_keys = std::collections::HashSet::new();
        for existing in &self.updates {
            let key = existing.stable_key();
            if self.active_updates.contains_key(&key) {
                seen_keys.insert(key);
                merged.push(existing.clone());
            }
        }
        for fresh in updates {
            let key = fresh.stable_key();
            if seen_keys.insert(key) {
                merged.push(fresh);
            }
        }
        self.updates = merged;
        self.prune_stale_updates();
        // 统一根据合并与去旧后的权威更新表回写每个应用的 `new_version`，保留正在升级项并清除已消失项
        for a in &mut self.apps {
            a.new_version = None;
        }
        for u in &self.updates {
            if let Some(aid) = u.app_id
                && let Some(a) = self.apps.iter_mut().find(|a| a.id == aid)
            {
                a.new_version = Some(u.to_version.clone());
            }
        }
        let visible = self.visible_updates();
        let visible_count = visible.len();
        let ignored_count = self.updates.len().saturating_sub(visible_count);
        let app_count = self.apps.len();

        save_snapshot_cache(&appcycle_core::SystemSnapshot {
            apps: self.apps.clone(),
            updates: self.updates.clone(),
            cleanup_items: self.cleanup_items.clone(),
            startup_items: self.startup_items.clone(),
            fda_granted: self.fda_granted,
        });

        // 仅对「未忽略且尚未通知过的新版本」发送系统通知，绝不重复刷屏
        if self.settings.notify_on_new_updates {
            let newly_found: Vec<_> = visible
                .iter()
                .filter(|u| {
                    let sig = format!("{}:{}", u.stable_key(), u.to_version);
                    self.notified_update_keys.insert(sig)
                })
                .collect();
            if !newly_found.is_empty() {
                let loc = crate::i18n::current_locale();
                let title = crate::i18n::shell::notif_updates_title(loc, newly_found.len());
                let body = if newly_found.len() == 1 {
                    format!("{} → {}", newly_found[0].name, newly_found[0].to_version)
                } else {
                    let names: Vec<String> = newly_found
                        .iter()
                        .take(3)
                        .map(|u| format!("{} {}", u.name, u.to_version))
                        .collect();
                    names.join(crate::i18n::shell::notif_updates_sep(loc))
                };
                crate::notify::send_native_notification(&title, &body);
            }
        }

        if !silent {
            self.set_toast(
                t::scan_complete_toast(current_locale(), app_count, visible_count, ignored_count),
                cx,
            );
        } else {
            cx.notify();
        }
        self.sync_tray_status(cx);
    }

    /// 外部拉起 `.pkg` 安装器后，轻量轮询对应应用的 Info.plist（每 3s 一次，最多 3 分钟）；
    /// 一旦检测到磁盘版本已达到目标版本，自动剔除该更新条目并保存快照。
    pub(crate) fn watch_pkg_update_completion(
        &mut self,
        update_key: String,
        app_name: String,
        cx: &mut Context<Self>,
    ) {
        let Some(upd) = self
            .updates
            .iter()
            .find(|u| u.stable_key() == update_key)
            .cloned()
        else {
            return;
        };
        let Some(aid) = upd.app_id else {
            return;
        };
        let Some(app_path_str) = self
            .apps
            .iter()
            .find(|a| a.id == aid)
            .map(|a| a.path.clone())
        else {
            return;
        };
        let to_ver = upd.to_version.clone();
        cx.spawn(async move |this, cx| {
            for _ in 0..60 {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(3))
                    .await;
                let path_chk = app_path_str.clone();
                let disk_ver = cx
                    .background_executor()
                    .spawn(async move {
                        appcycle_core::update_verify::read_app_version_info(std::path::Path::new(
                            &path_chk,
                        ))
                    })
                    .await;
                if let Some((ver, build_ver)) = disk_ver
                    && !appcycle_core::sparkle::is_newer_than_app(
                        &to_ver,
                        &ver,
                        build_ver.as_deref(),
                    )
                {
                    let disp_ver = appcycle_core::sparkle::display_installed_version(
                        &ver,
                        build_ver.as_deref(),
                        &to_ver,
                    );
                    let name_done = app_name.clone();
                    let _ = this.update(cx, |view, cx| {
                        view.prune_stale_updates();
                        save_snapshot_cache(&appcycle_core::SystemSnapshot {
                            apps: view.apps.clone(),
                            updates: view.updates.clone(),
                            cleanup_items: view.cleanup_items.clone(),
                            startup_items: view.startup_items.clone(),
                            fda_granted: view.fda_granted,
                        });
                        let loc = current_locale();
                        view.push_history(
                            HistoryKind::Update,
                            t::pkg_update_history_title(loc, &name_done, &disp_ver),
                            t::pkg_update_history_detail(loc),
                            None,
                        );
                        view.set_toast(t::pkg_update_toast(loc, &name_done, &disp_ver), cx);
                        view.sync_tray_status(cx);
                    });
                    return;
                }
            }
        })
        .detach();
    }

    /// 逐项执行当前未忽略的 Homebrew 批量升级，实时同步顶部总进度条与每张卡片的细粒度进度。
    pub(crate) fn start_batch_homebrew_upgrade(&mut self, cx: &mut Context<Self>) {
        if self.upgrading_all || self.settings.offline_mode {
            return;
        }
        let before_prune = self.updates.len();
        self.prune_stale_updates();
        if self.updates.len() != before_prune {
            save_snapshot_cache(&appcycle_core::SystemSnapshot {
                apps: self.apps.clone(),
                updates: self.updates.clone(),
                cleanup_items: self.cleanup_items.clone(),
                startup_items: self.startup_items.clone(),
                fda_granted: self.fda_granted,
            });
            self.sync_tray_status(cx);
        }
        let visible = self.visible_updates();
        let queue: Vec<appcycle_core::UpdateItem> = visible
            .iter()
            .filter(|u| {
                let active = self.active_updates.contains_key(&u.stable_key());
                brew_batch_candidate(u, &self.apps, active)
            })
            .cloned()
            .collect();
        if queue.is_empty() {
            if !visible.is_empty() {
                self.set_toast(t::batch_brew_only_toast(current_locale()), cx);
            }
            return;
        }

        let loc = current_locale();
        let total = queue.len();
        self.upgrading_all = true;
        for (idx, item) in queue.iter().enumerate() {
            let key = item.stable_key();
            if idx == 0 {
                self.active_updates
                    .insert(key, (0.05, t::batch_brew_preparing(loc)));
            } else {
                self.active_updates
                    .insert(key, (0.0, t::batch_brew_queued(loc, idx + 1, total)));
            }
        }
        let first_name = queue[0].name.clone();
        self.batch_upgrade_progress = Some((
            1,
            total,
            0.02,
            t::batch_brew_first_progress(loc, &first_name, total),
        ));
        self.set_toast(t::batch_brew_start_toast(loc, total), cx);

        cx.spawn(async move |this, cx| {
            let mut succeeded: Vec<String> = Vec::new();
            let mut failed: Vec<(String, String)> = Vec::new();

            for (idx, item) in queue.into_iter().enumerate() {
                let ukey = item.stable_key();
                let pkg_label = item.name.clone();
                let pkg_name = item
                    .package_name
                    .clone()
                    .unwrap_or_else(|| item.name.clone());
                let is_cask = item.is_cask;
                let item_app_id = item.app_id;

                let prep_item = t::batch_brew_item_preparing(current_locale(), &pkg_label);
                let shared = Arc::new(Mutex::new((0.05f32, prep_item)));
                let done_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));

                let _ = this.update(cx, |view, cx| {
                    let loc = current_locale();
                    let overall = ((idx as f32 + 0.05) / total as f32).clamp(0.02, 0.99);
                    view.active_updates.insert(
                        ukey.clone(),
                        (0.05, t::batch_brew_item_preparing(loc, &pkg_label)),
                    );
                    view.batch_upgrade_progress = Some((
                        idx + 1,
                        total,
                        overall,
                        t::batch_brew_item_upgrading(loc, &pkg_label, idx + 1, total),
                    ));
                    cx.notify();
                });

                let s_poll = shared.clone();
                let d_poll = done_flag.clone();
                let ukey_poll = ukey.clone();
                let label_poll = pkg_label.clone();
                let this_poll = this.clone();
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(120))
                            .await;
                        if d_poll.load(std::sync::atomic::Ordering::Relaxed) {
                            break;
                        }
                        let snap = s_poll.lock().ok().map(|g| g.clone());
                        let alive = this_poll
                            .update(cx, |view, cx| {
                                if !view.upgrading_all {
                                    return false;
                                }
                                if let Some((ratio, msg)) = snap {
                                    let overall = ((idx as f32 + ratio.clamp(0.0, 0.99))
                                        / total as f32)
                                        .clamp(0.02, 0.99);
                                    view.active_updates
                                        .insert(ukey_poll.clone(), (ratio, msg.clone()));
                                    view.batch_upgrade_progress = Some((
                                        idx + 1,
                                        total,
                                        overall,
                                        t::batch_brew_item_progress(
                                            current_locale(),
                                            &label_poll,
                                            idx + 1,
                                            total,
                                            &msg,
                                        ),
                                    ));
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
                let to_ver_expected = item.to_version.clone();
                let app_path = this
                    .update(cx, |view, _| {
                        item_app_id
                            .and_then(|aid| view.apps.iter().find(|a| a.id == aid))
                            .map(|a| a.path.clone())
                    })
                    .ok()
                    .flatten();
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        appcycle_core::homebrew::upgrade_homebrew_package_checked_with_progress(
                            &pkg_name,
                            is_cask,
                            app_path.as_deref().map(std::path::Path::new),
                            Some(&to_ver_expected),
                            |ratio, msg| {
                                if let Ok(mut g) = s_writer.lock() {
                                    *g = (ratio, msg.to_string());
                                }
                            },
                        )
                    })
                    .await;
                done_flag.store(true, std::sync::atomic::Ordering::Relaxed);

                let _ = this.update(cx, |view, cx| {
                    view.active_updates.remove(&ukey);
                    match res {
                        Ok(_) => {
                            succeeded.push(pkg_label.clone());
                            view.updates.retain(|u| u.stable_key() != ukey);
                            if let Some(aid) = item_app_id
                                && let Some(a) = view.apps.iter_mut().find(|a| a.id == aid)
                            {
                                if let Some((v, bv)) =
                                    appcycle_core::update_verify::read_app_version_info(
                                        std::path::Path::new(&a.path),
                                    )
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
                            view.sync_tray_status(cx);
                        }
                        Err(err) => {
                            failed.push((pkg_label.clone(), err));
                        }
                    }
                    let next_overall = ((idx + 1) as f32 / total as f32).clamp(0.05, 1.0);
                    view.batch_upgrade_progress = Some((
                        (idx + 1).min(total),
                        total,
                        next_overall,
                        t::batch_brew_step_done(current_locale(), idx + 1, total),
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
                        t::batch_brew_history_title(loc, ok_cnt, total),
                        t::batch_brew_history_detail(loc, &succeeded, &failed),
                        None,
                    );
                }
                view.set_toast(t::batch_brew_finish_toast(loc, ok_cnt, &failed), cx);
                view.sync_tray_status(cx);
            });
        })
        .detach();
    }
}
