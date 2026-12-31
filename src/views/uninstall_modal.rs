#[path = "uninstall_modal/residual_picker.rs"]
mod residual_picker;

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::residuals::uninstall_plan::{
    backup_config_before_uninstall, summarize_uninstall_residuals,
};
use appcycle_core::trash::remove_item;
use appcycle_core::{HistoryKind, format_size, mark_shared_residuals};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use std::collections::HashSet;
use std::path::Path;

use crate::app_view::{AppCycleView, UninstallModal};
use crate::i18n::{current_locale, modals as tm};
use crate::ui::checkbox;

pub(crate) fn dismiss_uninstall_modal_state(
    modal: &mut Option<UninstallModal>,
    modal_related_selected: &mut HashSet<usize>,
) -> bool {
    if modal.take().is_none() {
        return false;
    }
    modal_related_selected.clear();
    residual_picker::reset_uninstall_modal_extra_state();
    true
}

impl AppCycleView {
    pub(crate) fn dismiss_uninstall_modal(&mut self) -> bool {
        dismiss_uninstall_modal_state(&mut self.modal, &mut self.modal_related_selected)
    }

    pub(crate) fn confirm_uninstall(&mut self, cx: &mut Context<Self>) {
        let Some(modal_ref) = self.modal.as_ref() else {
            return;
        };
        let loc = current_locale();
        let modal_app_id = modal_ref.app_id;
        let modal_app_name = modal_ref.app_name.clone();
        let mut remove_ids = vec![modal_app_id];
        for (rid, _, _) in &modal_ref.related_apps {
            if self.modal_related_selected.contains(rid) {
                remove_ids.push(*rid);
            }
        }

        // 计算仍被保留的应用所引用的路径，避免删除关联共享目录
        let remaining_paths = residual_picker::compute_shared_paths(&self.apps, &remove_ids);

        // 若用户勾选了卸载前备份，先执行配置备份；备份失败立即中止卸载并弹 Toast 告警
        let mut backup_short: Option<String> = None;
        if residual_picker::is_backup_enabled_for_app(modal_app_id)
            && let Some(app) = self.apps.iter().find(|a| a.id == modal_app_id)
        {
            match backup_config_before_uninstall(
                &app.name,
                &app.bundle_id,
                &app.residuals,
                &remaining_paths,
            ) {
                Ok(Some(outcome)) if outcome.backed_up_count > 0 => {
                    backup_short = Some(shorten_home(Path::new(&outcome.backup_dir)));
                }
                Ok(_) => {}
                Err(err) => {
                    self.set_toast(
                        residual_picker::uninstall_backup_failed_toast(loc, &modal_app_name, &err),
                        cx,
                    );
                    return;
                }
            }
        }

        if !self.dismiss_uninstall_modal() {
            return;
        }

        let mut total_freed = 0u64;
        let mut total_removed_res = 0usize;
        let mut removed_names = Vec::new();
        let mut removed_res_paths = HashSet::new();

        for target_id in &remove_ids {
            let Some(pos) = self.apps.iter().position(|a| a.id == *target_id) else {
                continue;
            };
            let app_name = self.apps[pos].name.clone();
            let app_bundle_id = self.apps[pos].bundle_id.clone();
            let app_running = self.apps[pos].running;
            let app_path = self.apps[pos].path.clone();
            let app_bin = self.apps[pos].binary_size_bytes;
            let selected_paths: Vec<(String, u64)> = self.apps[pos]
                .residuals
                .iter()
                .filter(|r| r.selected && !remaining_paths.contains(&r.path))
                .map(|r| (r.path.clone(), r.size_bytes))
                .collect();

            let app_path_obj = Path::new(&app_path);
            // 允许卸载标准 .app 目录，以及位于受控目录且自身与目标均不在受保护白名单内的 .app 软链（如 Toolbox / Setapp）
            let is_valid_app_bundle = app_path_obj.extension().and_then(|e| e.to_str())
                == Some("app")
                && !appcycle_core::trash::is_protected_path(app_path_obj)
                && std::fs::symlink_metadata(app_path_obj)
                    .is_ok_and(|m| m.is_dir() || m.file_type().is_symlink());
            if !is_valid_app_bundle {
                self.set_toast(tm::uninstall_invalid_path_toast(loc, &app_name), cx);
                continue;
            }
            if app_running {
                let _ = appcycle_core::process::quit_app(&app_bundle_id, &app_name);
                std::thread::sleep(std::time::Duration::from_millis(350));
            }
            if let Err(err) = remove_item(&app_path, self.settings.use_trash) {
                self.set_toast(tm::uninstall_failed_toast(loc, &app_name, &err), cx);
                continue;
            }
            total_freed = total_freed.saturating_add(app_bin);
            for (p, sz) in selected_paths {
                if appcycle_core::cleanup::is_safe_residual_target(&p)
                    && removed_res_paths.insert(p.clone())
                    && remove_item(&p, self.settings.use_trash).is_ok()
                {
                    total_freed = total_freed.saturating_add(sz);
                    total_removed_res += 1;
                }
            }
            removed_names.push(app_name);
            self.app_snapshot_map.remove(&app_path);
            self.adopt.candidates.remove(target_id);
            self.adopt.batch_selected.remove(target_id);
            self.apps.remove(pos);
            self.updates.retain(|u| u.app_id != Some(*target_id));
        }

        if removed_names.is_empty() {
            return;
        }
        mark_shared_residuals(&mut self.apps);
        self.reclaimed_total_bytes = self.reclaimed_total_bytes.saturating_add(total_freed);
        appcycle_core::cache::save_snapshot_cache(&appcycle_core::SystemSnapshot {
            apps: self.apps.clone(),
            updates: self.updates.clone(),
            cleanup_items: self.cleanup_items.clone(),
            startup_items: self.startup_items.clone(),
            fda_granted: self.fda_granted,
        });
        let summary_name = removed_names.join(tm::name_list_sep(loc));
        let use_trash = self.settings.use_trash;
        let freed_str = format_size(total_freed);
        let backup_ref = backup_short.as_deref();
        self.push_history(
            HistoryKind::Uninstall,
            tm::uninstall_history_title(loc, &summary_name),
            residual_picker::uninstall_history_detail_with_backup(
                loc,
                use_trash,
                total_removed_res,
                backup_ref,
            ),
            Some(format!("-{}", freed_str)),
        );
        // 卸载完成后清空详情选中态，防止右侧自动跳选并暴露其他软件的卸载按钮引发误会或误删
        self.selected_app_id = None;
        self.set_toast(
            residual_picker::uninstall_done_with_backup_toast(
                loc,
                use_trash,
                &summary_name,
                &freed_str,
                backup_ref,
            ),
            cx,
        );
        self.sync_tray_status(cx);
    }

    /// 响应 SmartDelete 外部移除事件：同步扣减「全部应用」列表、刷新托盘并在有残留时弹出提醒横幅。
    pub(crate) fn handle_external_removals(
        &mut self,
        removed: Vec<appcycle_core::watcher::AppRemovalEvent>,
        cx: &mut Context<Self>,
    ) {
        let mut removed_ids = Vec::new();
        for ev in &removed {
            self.app_snapshot_map.remove(&ev.app_path);
            for a in &self.apps {
                if a.path == ev.app_path {
                    removed_ids.push(a.id);
                }
            }
        }
        if !removed_ids.is_empty() {
            self.apps.retain(|a| !removed_ids.contains(&a.id));
            self.updates
                .retain(|u| u.app_id.is_none_or(|id| !removed_ids.contains(&id)));
            for id in &removed_ids {
                self.adopt.candidates.remove(id);
                self.adopt.batch_selected.remove(id);
            }
            if self
                .selected_app_id
                .is_some_and(|sid| removed_ids.contains(&sid))
            {
                // 当前选中的应用被外部移除后清空选中态，不自动跳选其他软件
                self.selected_app_id = None;
            }
            appcycle_core::cache::save_snapshot_cache(&appcycle_core::SystemSnapshot {
                apps: self.apps.clone(),
                updates: self.updates.clone(),
                cleanup_items: self.cleanup_items.clone(),
                startup_items: self.startup_items.clone(),
                fda_granted: self.fda_granted,
            });
            self.sync_tray_status(cx);
        }
        if let Some(first) = removed.into_iter().find(|e| !e.residuals.is_empty()) {
            let loc = crate::i18n::current_locale();
            crate::notify::send_native_notification(
                crate::i18n::shell::notif_residual_title(loc),
                &crate::i18n::shell::notif_residual_body(
                    loc,
                    &first.app_name,
                    first.residuals.len(),
                    &format_size(first.total_residual_bytes()),
                ),
            );
            self.pending_removal = Some(first);
        }
        cx.notify();
    }

    pub(crate) fn render_modal(
        &self,
        modal: &UninstallModal,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        residual_picker::sync_modal_extra_state(modal.app_id);
        let extra_state = residual_picker::current_extra_state(modal.app_id);

        let mut remove_ids = vec![modal.app_id];
        for (rid, _, _) in &modal.related_apps {
            if self.modal_related_selected.contains(rid) {
                remove_ids.push(*rid);
            }
        }
        let shared_paths = residual_picker::compute_shared_paths(&self.apps, &remove_ids);
        let target_app = self.apps.iter().find(|a| a.id == modal.app_id);
        let residuals = target_app.map(|a| a.residuals.as_slice()).unwrap_or(&[]);
        let summary = summarize_uninstall_residuals(residuals, &shared_paths);
        let (eff_res_count, eff_res_bytes) = if target_app.is_some() {
            (summary.selected_count, summary.selected_bytes)
        } else {
            (modal.residual_count, modal.residual_bytes)
        };
        let total = residual_picker::compute_total_reclaim_bytes(
            modal.binary_bytes,
            eff_res_bytes,
            &modal.related_apps,
            &self.modal_related_selected,
        );

        div()
            .id("uninstall-modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.dismiss_uninstall_modal();
                cx.notify();
            }))
            .child(
                div()
                    .id("uninstall-modal-card")
                    .occlude()
                    .w(px(520.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(tm::uninstall_modal_title(
                                loc,
                                self.settings.use_trash,
                                &modal.app_name,
                            )),
                    )
                    .child(div().text_size(px(12.0)).text_color(p.text_muted).child(
                        tm::uninstall_modal_desc(
                            loc,
                            self.settings.use_trash,
                            &format_size(modal.binary_bytes),
                            eff_res_count,
                            &format_size(eff_res_bytes),
                            &format_size(total),
                        ),
                    ))
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child({
                                let ext_cnt = appcycle_core::extensions::count_extensions_for_app(
                                    &self.roadmap.extensions,
                                    &modal.bundle_id,
                                );
                                tm::uninstall_modal_bundle_info(loc, &modal.bundle_id, ext_cnt)
                            }),
                    )
                    .child(residual_picker::render_residual_picker_section(
                        residual_picker::ResidualPickerProps {
                            app_id: modal.app_id,
                            residuals,
                            shared_paths: &shared_paths,
                            summary,
                            state: extra_state,
                        },
                        p,
                        loc,
                        cx,
                    ))
                    .when(!modal.related_apps.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(10.0))
                                .rounded(px(8.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.warning)
                                        .child(tm::uninstall_related_apps_hint(loc)),
                                )
                                .children(modal.related_apps.iter().map(|(rid, rname, rbytes)| {
                                    let rid = *rid;
                                    let checked = self.modal_related_selected.contains(&rid);
                                    div()
                                        .id(("modal-rel", rid))
                                        .cursor_pointer()
                                        .px(px(6.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .hover(|s| s.bg(p.surface_hover))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.modal_related_selected.remove(&rid) {
                                                this.modal_related_selected.insert(rid);
                                            }
                                            cx.notify();
                                        }))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(checkbox(checked, p))
                                                .child(
                                                    div()
                                                        .text_size(px(12.0))
                                                        .text_color(p.text)
                                                        .child(rname.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .child(format_size(*rbytes)),
                                        )
                                })),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("modal-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dismiss_uninstall_modal();
                                        cx.notify();
                                    }))
                                    .child(tm::btn_cancel(loc)),
                            )
                            .child(
                                div()
                                    .id("modal-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_uninstall(cx);
                                    }))
                                    .child(tm::uninstall_confirm_btn(loc, self.settings.use_trash)),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::residuals::uninstall_plan::UninstallResidualPreset;

    fn sample_modal(app_id: usize) -> UninstallModal {
        UninstallModal {
            app_id,
            app_name: "DemoApp".to_string(),
            bundle_id: "com.example.demo".to_string(),
            binary_bytes: 1024,
            residual_count: 2,
            residual_bytes: 512,
            related_apps: vec![(99, "HelperApp".to_string(), 256)],
        }
    }

    #[test]
    fn dismiss_uninstall_modal_state_resets_related_and_picker_state() {
        residual_picker::reset_uninstall_modal_extra_state();
        let mut modal = Some(sample_modal(7));
        let mut related = HashSet::from([99usize]);
        residual_picker::sync_modal_extra_state(7);
        residual_picker::toggle_backup_before_uninstall(7);
        residual_picker::set_active_preset(7, Some(UninstallResidualPreset::CleanAll));
        assert!(residual_picker::is_backup_enabled_for_app(7));
        assert_eq!(
            residual_picker::current_extra_state(7).active_preset,
            Some(UninstallResidualPreset::CleanAll)
        );

        assert!(dismiss_uninstall_modal_state(&mut modal, &mut related));
        assert!(modal.is_none());
        assert!(related.is_empty());
        assert!(!residual_picker::is_backup_enabled_for_app(7));
        assert_eq!(residual_picker::current_extra_state(7).active_preset, None);
        assert!(!dismiss_uninstall_modal_state(&mut modal, &mut related));
    }
}
