use appcycle_core::cleanup::{
    is_messaging_cache, is_safe_cleanup_target, is_safe_residual_target, matches_running_app,
};
use appcycle_core::trash::remove_item;
use appcycle_core::{CleanupItem, HistoryKind, format_size};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{apps as t, current_locale};

impl AppCycleView {
    pub(crate) fn clean_app_cache(&mut self, app_id: usize, cx: &mut Context<Self>) {
        let Some(app) = self.apps.iter_mut().find(|a| a.id == app_id) else {
            return;
        };
        let loc = current_locale();
        let app_name = app.name.clone();
        let cache_targets: Vec<(usize, String, u64)> = app
            .residuals
            .iter()
            .filter(|r| r.is_cache)
            .map(|r| (r.id, r.path.clone(), r.size_bytes))
            .collect();
        if cache_targets.is_empty() {
            self.set_toast(t::cache_empty_toast(loc, &app_name), cx);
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
            let freed_str = format_size(freed);
            self.push_history(
                HistoryKind::Clean,
                t::cache_clean_history_title(loc, &app_name),
                t::cache_clean_history_detail(loc, use_trash, removed_ids.len()),
                Some(format!("-{}", freed_str)),
            );
            self.set_toast(
                t::cache_clean_toast(loc, use_trash, &app_name, &freed_str),
                cx,
            );
        } else {
            self.set_toast(t::cache_clean_failed_toast(loc, &app_name), cx);
        }
    }

    pub(crate) fn run_cleanup(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let selected: Vec<CleanupItem> = self
            .cleanup_items
            .iter()
            .filter(|i| i.selected)
            .cloned()
            .collect();
        if selected.is_empty() {
            self.set_toast(t::cleanup_none_selected_toast(loc), cx);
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
        let mut removed_paths = Vec::new();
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
                    removed_paths.push(item.path);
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
        if !removed_paths.is_empty() {
            crate::views::cleanup_page::peek_drawer::invalidate_peek_cache_for_paths(
                &removed_paths,
            );
        }
        if freed > 0 {
            self.reclaimed_total_bytes = self.reclaimed_total_bytes.saturating_add(freed);
            self.volume_space = appcycle_core::fs_utils::root_volume_space();
            let freed_str = format_size(freed);
            self.push_history(
                HistoryKind::Clean,
                t::cleanup_history_title(loc, removed_ids.len()),
                t::cleanup_history_detail(loc, self.settings.use_trash),
                Some(format!("-{}", freed_str)),
            );
            let msg = t::cleanup_result_toast(
                loc,
                self.settings.use_trash,
                &freed_str,
                skipped_running,
                skipped_failed,
                messaging_warn,
            );
            self.set_toast(msg, cx);
        } else if skipped_running > 0 {
            self.set_toast(t::cleanup_skipped_running_toast(loc, skipped_running), cx);
        } else if skipped_unsafe > 0 {
            self.set_toast(t::cleanup_skipped_unsafe_toast(loc, skipped_unsafe), cx);
        } else if let Some(err) = first_err {
            self.set_toast(t::cleanup_failed_err_toast(loc, &err), cx);
        } else {
            self.set_toast(t::cleanup_failed_generic_toast(loc), cx);
        }
    }

    /// 清理 SmartDelete 监听到的残留文件。
    pub(crate) fn clean_pending_removal(&mut self, cx: &mut Context<Self>) {
        let Some(removed) = self.pending_removal.take() else {
            return;
        };
        let loc = current_locale();
        let use_trash = self.settings.use_trash;
        let (mut freed, mut cleaned) = (0u64, 0usize);
        for r in removed.residuals {
            if is_safe_residual_target(&r.path) && remove_item(&r.path, use_trash).is_ok() {
                freed = freed.saturating_add(r.size_bytes);
                cleaned += 1;
            }
        }
        self.reclaimed_total_bytes = self.reclaimed_total_bytes.saturating_add(freed);
        let freed_str = format_size(freed);
        self.push_history(
            HistoryKind::Clean,
            t::smart_delete_history_title(loc, &removed.app_name),
            t::smart_delete_history_detail(loc, use_trash, cleaned),
            Some(format!("-{}", freed_str)),
        );
        self.set_toast(
            t::smart_delete_toast(loc, use_trash, &removed.app_name, &freed_str),
            cx,
        );
    }
}
