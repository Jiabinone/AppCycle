use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::cleanup::{
    is_messaging_cache, is_safe_cleanup_target, is_safe_residual_target, matches_running_app,
};
use appcycle_core::trash::remove_item;
use appcycle_core::watcher::snapshot_app_paths;
use appcycle_core::{CleanupItem, HistoryKind, format_size};
use gpui::Context;

use crate::app_view::AppCycleView;

impl AppCycleView {
    pub(crate) fn trigger_scan(&mut self, cx: &mut Context<Self>) {
        // 如果已有缓存/现有列表，保持界面可见做静默实时刷新，绝不闪白或清空！
        let is_empty = self.apps.is_empty();
        self.loading = is_empty;
        self.scanning = true;
        self.scan_progress_ratio = 0.05;
        self.scan_progress_label = "准备扫描本机应用…".into();
        cx.notify();

        let progress_shared: Arc<Mutex<(f32, String)>> =
            Arc::new(Mutex::new((0.05, "准备扫描本机应用…".to_string())));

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
            let apps_for_updates = snapshot.apps.clone();
            let check_brew = settings.check_homebrew_updates;

            let _ = this.update(cx, |view, cx| {
                let prev_selected_bundle = view.selected_app().map(|a| a.bundle_id.clone());
                let app_count = snapshot.apps.len();
                let cleanup_count = snapshot.cleanup_items.len();

                view.app_snapshot_map = snapshot_app_paths(&snapshot.apps);
                view.apps = snapshot.apps;
                view.cleanup_items = snapshot.cleanup_items;
                view.startup_items = snapshot.startup_items;
                view.fda_granted = snapshot.fda_granted;
                view.loading = false;
                view.scan_progress_ratio = 0.88;
                view.scan_progress_label = "检测 Homebrew / Sparkle 更新…".into();

                view.selected_app_id = prev_selected_bundle
                    .and_then(|bid| view.apps.iter().find(|a| a.bundle_id == bid).map(|a| a.id))
                    .or_else(|| view.apps.first().map(|a| a.id));

                save_snapshot_cache(&appcycle_core::SystemSnapshot {
                    apps: view.apps.clone(),
                    updates: view.updates.clone(),
                    cleanup_items: view.cleanup_items.clone(),
                    startup_items: view.startup_items.clone(),
                    fda_granted: view.fda_granted,
                });

                let _ = (app_count, cleanup_count);
                view.refresh_adopt_candidates(cx);
                view.sync_tray_status(cx);
                cx.notify();
            });

            if let Ok(mut g) = progress_shared.lock() {
                *g = (0.83, "检测 Homebrew outdated…".to_string());
            }

            // 阶段 3：完全独立异步检测更新（细粒度推送每一项进度）
            let p_upd = progress_shared.clone();
            let upd_task = cx.background_executor().spawn(async move {
                appcycle_core::scan_updates_for_apps_with_progress(
                    apps_for_updates,
                    check_brew,
                    |ratio, label| {
                        if let Ok(mut g) = p_upd.lock() {
                            *g = (ratio.clamp(0.82, 0.99), label.to_string());
                        }
                    },
                )
            });
            let (updates, patches) = upd_task.await;
            let _ = this.update(cx, |view, cx| {
                for (id, ver) in patches {
                    if let Some(a) = view.apps.iter_mut().find(|a| a.id == id) {
                        a.new_version = Some(ver);
                    }
                }
                // 温柔差分合并：保留所有当前正在升级中的条目，防止重扫打断或抹掉进度条
                view.scanning = false;
                view.scan_progress_ratio = 1.0;
                view.scan_progress_label = "扫描完成".into();
                view.volume_space = appcycle_core::fs_utils::root_volume_space();
                view.merge_updates_and_notify(updates, false, cx);
            });
        })
        .detach();
    }

    /// 后台轻量级定时更新检测（仅执行阶段 3 网络检测，不重扫全盘大目录）。
    pub(crate) fn trigger_updates_only_scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning || self.loading || self.apps.is_empty() {
            return;
        }
        self.last_update_check = std::time::Instant::now();
        let mut apps: Vec<_> = self.apps.clone();
        for a in &mut apps {
            a.residuals.clear();
            a.residuals.shrink_to_fit();
        }
        let check_brew = self.settings.check_homebrew_updates;
        cx.spawn(async move |this, cx| {
            let (updates, feed_pairs) = cx
                .background_executor()
                .spawn(async move {
                    appcycle_core::scan_updates_for_apps_with_progress(apps, check_brew, |_, _| {})
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                for (id, feed) in feed_pairs {
                    if let Some(a) = view.apps.iter_mut().find(|a| a.id == id) {
                        a.sparkle_feed = Some(feed);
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
                let title = format!("发现 {} 项软件更新", newly_found.len());
                let body = if newly_found.len() == 1 {
                    format!("{} → {}", newly_found[0].name, newly_found[0].to_version)
                } else {
                    let names: Vec<String> = newly_found
                        .iter()
                        .take(3)
                        .map(|u| format!("{} {}", u.name, u.to_version))
                        .collect();
                    names.join("、")
                };
                crate::notify::send_native_notification(&title, &body);
            }
        }

        if !silent {
            if visible_count > 0 && ignored_count > 0 {
                self.set_toast(
                    format!(
                        "扫描完成 · {} 款应用，发现 {} 项更新（另已忽略 {} 项）",
                        app_count, visible_count, ignored_count
                    ),
                    cx,
                );
            } else if visible_count > 0 {
                self.set_toast(
                    format!(
                        "扫描完成 · {} 款应用，发现 {} 项更新",
                        app_count, visible_count
                    ),
                    cx,
                );
            } else if ignored_count > 0 {
                self.set_toast(
                    format!(
                        "扫描完成 · {} 款应用，暂无新更新（已忽略 {} 项）",
                        app_count, ignored_count
                    ),
                    cx,
                );
            } else {
                self.set_toast(format!("扫描完成 · 共 {} 款应用，已是最新", app_count), cx);
            }
        } else {
            cx.notify();
        }
        self.sync_tray_status(cx);
    }

    pub(crate) fn clean_app_cache(&mut self, app_id: usize, cx: &mut Context<Self>) {
        let Some(app) = self.apps.iter_mut().find(|a| a.id == app_id) else {
            return;
        };
        let app_name = app.name.clone();
        let cache_targets: Vec<(usize, String, u64)> = app
            .residuals
            .iter()
            .filter(|r| r.is_cache)
            .map(|r| (r.id, r.path.clone(), r.size_bytes))
            .collect();
        if cache_targets.is_empty() {
            self.set_toast(format!("{} 暂无可清理缓存", app_name), cx);
            return;
        }
        let use_trash = self.settings.use_trash;
        let mut freed = 0u64;
        let mut removed_ids = Vec::new();
        for (id, path, sz) in cache_targets {
            if !is_safe_residual_target(&path) {
                continue;
            }
            if remove_item(&path, use_trash).is_ok() {
                freed = freed.saturating_add(sz);
                removed_ids.push(id);
            }
        }
        app.residuals.retain(|r| !removed_ids.contains(&r.id));
        if freed > 0 {
            self.reclaimed_total_bytes = self.reclaimed_total_bytes.saturating_add(freed);
            self.volume_space = appcycle_core::fs_utils::root_volume_space();
            self.push_history(
                HistoryKind::Clean,
                format!("清理 {} 缓存", app_name),
                if use_trash {
                    format!("已将 {} 个缓存目录移入废纸篓", removed_ids.len())
                } else {
                    format!("已永久删除 {} 个缓存目录", removed_ids.len())
                },
                Some(format!("-{}", format_size(freed))),
            );
            self.set_toast(
                if use_trash {
                    format!("已将 {} 的 {} 缓存移入废纸篓", app_name, format_size(freed))
                } else {
                    format!("已永久删除 {} 的 {} 缓存", app_name, format_size(freed))
                },
                cx,
            );
        } else {
            self.set_toast(
                format!("未能清理 {} 缓存（可能被进程占用或无权限）", app_name),
                cx,
            );
        }
    }

    pub(crate) fn run_cleanup(&mut self, cx: &mut Context<Self>) {
        let selected: Vec<CleanupItem> = self
            .cleanup_items
            .iter()
            .filter(|i| i.selected)
            .cloned()
            .collect();
        if selected.is_empty() {
            self.set_toast("请先勾选要清理的项目", cx);
            return;
        }
        let running_apps: Vec<(String, String)> = self
            .apps
            .iter()
            .filter(|a| a.running)
            .map(|a| (a.name.clone(), a.bundle_id.clone()))
            .collect();
        let mut freed = 0u64;
        let mut removed_ids = Vec::new();
        let mut skipped_running = 0usize;
        let mut skipped_unsafe = 0usize;
        let mut skipped_failed = 0usize;
        let mut messaging_warn = 0usize;
        for item in selected {
            if !is_safe_cleanup_target(&item.path) {
                skipped_unsafe += 1;
                continue;
            }
            if matches_running_app(&item, &running_apps) {
                skipped_running += 1;
                continue;
            }
            if is_messaging_cache(&item.path, &item.name) {
                messaging_warn += 1;
            }
            if remove_item(&item.path, self.settings.use_trash).is_ok() {
                freed = freed.saturating_add(item.size_bytes);
                removed_ids.push(item.id);
            } else {
                skipped_failed += 1;
            }
        }
        self.cleanup_items.retain(|i| !removed_ids.contains(&i.id));
        if freed > 0 {
            self.reclaimed_total_bytes = self.reclaimed_total_bytes.saturating_add(freed);
            self.volume_space = appcycle_core::fs_utils::root_volume_space();
            let action_label = if self.settings.use_trash {
                "已移入废纸篓"
            } else {
                "已永久删除"
            };
            self.push_history(
                HistoryKind::Clean,
                format!("深度清理 {} 项文件", removed_ids.len()),
                if self.settings.use_trash {
                    "已移入废纸篓 · 可随时还原".into()
                } else {
                    "已直接永久删除 · 不可还原".into()
                },
                Some(format!("-{}", format_size(freed))),
            );
            let mut msg = format!("{}，预计释放 {}", action_label, format_size(freed));
            if skipped_running > 0 {
                msg.push_str(&format!("（已保护跳过 {} 项运行中应用）", skipped_running));
            }
            if skipped_failed > 0 {
                msg.push_str(&format!(
                    "（跳过 {} 项正在使用或无权限项目）",
                    skipped_failed
                ));
            }
            if messaging_warn > 0 {
                msg.push_str(&format!(
                    "（含 {} 项通讯缓存，建议重启对应应用）",
                    messaging_warn
                ));
            }
            self.set_toast(msg, cx);
        } else if skipped_running > 0 {
            self.set_toast(
                format!(
                    "已保护跳过 {} 项正在运行的应用缓存，请先退出对应应用",
                    skipped_running
                ),
                cx,
            );
        } else if skipped_unsafe > 0 {
            self.set_toast(
                format!("已拦截 {} 项超出安全白名单的路径", skipped_unsafe),
                cx,
            );
        } else {
            self.set_toast("清理失败：请检查权限或文件是否被占用", cx);
        }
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
                        appcycle_core::scanner::read_app_version(std::path::Path::new(&path_chk))
                    })
                    .await;
                if let Some(ver) = disk_ver
                    && !appcycle_core::sparkle::is_newer_version(&to_ver, &ver)
                {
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
                        view.push_history(
                            HistoryKind::Update,
                            format!("完成更新 {} → {}", name_done, ver),
                            "来源：Sparkle（.pkg 安装器已完成）".into(),
                            None,
                        );
                        view.set_toast(
                            format!("{} 已更新至 {}，列表已自动刷新", name_done, ver),
                            cx,
                        );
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
        if self.upgrading_all {
            return;
        }
        let visible = self.visible_updates();
        let queue: Vec<appcycle_core::UpdateItem> = visible
            .iter()
            .filter(|u| {
                u.source == appcycle_core::UpdateSource::Homebrew
                    && !self.active_updates.contains_key(&u.stable_key())
            })
            .cloned()
            .collect();
        if queue.is_empty() {
            if !visible.is_empty() {
                self.set_toast(
                    "批量升级仅支持 Homebrew，Sparkle / App Store 请逐项更新",
                    cx,
                );
            }
            return;
        }

        let total = queue.len();
        self.upgrading_all = true;
        for (idx, item) in queue.iter().enumerate() {
            let key = item.stable_key();
            if idx == 0 {
                self.active_updates
                    .insert(key, (0.05, "准备执行 brew upgrade…".into()));
            } else {
                self.active_updates.insert(
                    key,
                    (0.0, format!("排队中（第 {}/{} 项）…", idx + 1, total)),
                );
            }
        }
        let first_name = queue[0].name.clone();
        self.batch_upgrade_progress = Some((
            1,
            total,
            0.02,
            format!(
                "正在升级 {} (1/{}) · 准备执行 brew upgrade…",
                first_name, total
            ),
        ));
        self.set_toast(format!("开始批量升级 {} 项 Homebrew 软件…", total), cx);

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

                let shared = Arc::new(Mutex::new((0.05f32, format!("准备升级 {}…", pkg_label))));
                let done_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));

                let _ = this.update(cx, |view, cx| {
                    let overall = ((idx as f32 + 0.05) / total as f32).clamp(0.02, 0.99);
                    view.active_updates
                        .insert(ukey.clone(), (0.05, format!("准备升级 {}…", pkg_label)));
                    view.batch_upgrade_progress = Some((
                        idx + 1,
                        total,
                        overall,
                        format!("正在升级 {} ({}/{})…", pkg_label, idx + 1, total),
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
                                        format!(
                                            "正在升级 {} ({}/{}) · {}",
                                            label_poll,
                                            idx + 1,
                                            total,
                                            msg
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
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        appcycle_core::homebrew::upgrade_homebrew_package_with_progress(
                            &pkg_name,
                            is_cask,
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
                                if let Some(v) = appcycle_core::scanner::read_app_version(
                                    std::path::Path::new(&a.path),
                                ) {
                                    a.version = v;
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
                        format!("已完成 {}/{} 项", idx + 1, total),
                    ));
                    cx.notify();
                });
            }

            let _ = this.update(cx, |view, cx| {
                view.upgrading_all = false;
                view.batch_upgrade_progress = None;
                let ok_cnt = succeeded.len();
                let fail_cnt = failed.len();
                if ok_cnt > 0 {
                    let detail = if fail_cnt == 0 {
                        format!("已升级：{}", succeeded.join("、"))
                    } else {
                        let fail_names: Vec<&str> =
                            failed.iter().map(|(n, _)| n.as_str()).collect();
                        format!(
                            "成功 {} 项（{}）· 失败 {} 项（{}）",
                            ok_cnt,
                            succeeded.join("、"),
                            fail_cnt,
                            fail_names.join("、")
                        )
                    };
                    view.push_history(
                        HistoryKind::Update,
                        format!("批量升级 Homebrew ({}/{})", ok_cnt, total),
                        detail,
                        None,
                    );
                }
                let toast = if fail_cnt == 0 {
                    format!("批量升级完成：全部 {} 项 Homebrew 软件已更新", ok_cnt)
                } else if ok_cnt > 0 {
                    let first_err = &failed[0];
                    format!(
                        "批量升级完成：成功 {} 项，失败 {} 项（{}：{}）",
                        ok_cnt, fail_cnt, first_err.0, first_err.1
                    )
                } else {
                    let first_err = &failed[0];
                    format!("批量升级失败（{}）：{}", first_err.0, first_err.1)
                };
                view.set_toast(toast, cx);
                view.sync_tray_status(cx);
            });
        })
        .detach();
    }

    /// 清理 SmartDelete 监听到的残留文件。
    pub(crate) fn clean_pending_removal(&mut self, cx: &mut Context<Self>) {
        let Some(removed) = self.pending_removal.take() else {
            return;
        };
        let use_trash = self.settings.use_trash;
        let (mut freed, mut cleaned) = (0u64, 0usize);
        for r in removed.residuals {
            if is_safe_residual_target(&r.path) && remove_item(&r.path, use_trash).is_ok() {
                freed = freed.saturating_add(r.size_bytes);
                cleaned += 1;
            }
        }
        self.reclaimed_total_bytes = self.reclaimed_total_bytes.saturating_add(freed);
        let mode = if use_trash {
            "移入废纸篓"
        } else {
            "永久删除"
        };
        self.push_history(
            HistoryKind::Clean,
            format!("SmartDelete 清理 {} 残留", removed.app_name),
            format!("{} · {} 项", mode, cleaned),
            Some(format!("-{}", format_size(freed))),
        );
        self.set_toast(
            format!(
                "已{} {} 残留 {}",
                mode,
                removed.app_name,
                format_size(freed)
            ),
            cx,
        );
    }
}
