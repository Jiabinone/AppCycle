use appcycle_core::cleanup::{
    is_messaging_cache, is_safe_cleanup_target, is_safe_residual_target, matches_running_app,
};
use appcycle_core::trash::remove_item;
use appcycle_core::{CleanupItem, HistoryKind, format_size};
use gpui::Context;

use crate::app_view::AppCycleView;

impl AppCycleView {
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
        let mut first_err: Option<String> = None;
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
            match remove_item(&item.path, self.settings.use_trash) {
                Ok(()) => {
                    freed = freed.saturating_add(item.size_bytes);
                    removed_ids.push(item.id);
                }
                Err(e) => {
                    skipped_failed += 1;
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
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
        } else if let Some(err) = first_err {
            self.set_toast(format!("清理失败：{}", err), cx);
        } else {
            self.set_toast("清理失败：请检查权限或文件是否被占用", cx);
        }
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
