use appcycle_core::trash::remove_item;
use appcycle_core::{HistoryKind, format_size, mark_shared_residuals};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use std::collections::HashSet;

use crate::app_view::{AppCycleView, UninstallModal};
use crate::ui::checkbox;

impl AppCycleView {
    pub(crate) fn confirm_uninstall(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.modal.take() else {
            return;
        };
        let mut remove_ids = vec![modal.app_id];
        for (rid, _, _) in &modal.related_apps {
            if self.modal_related_selected.contains(rid) {
                remove_ids.push(*rid);
            }
        }
        self.modal_related_selected.clear();

        // 计算仍被保留的应用所引用的路径，避免删除关联共享目录
        let remaining_paths: HashSet<String> = self
            .apps
            .iter()
            .filter(|a| !remove_ids.contains(&a.id))
            .flat_map(|a| a.residuals.iter().map(|r| r.path.clone()))
            .collect();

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

            let app_path_obj = std::path::Path::new(&app_path);
            // 允许卸载标准 .app 目录，以及位于受控目录且自身与目标均不在受保护白名单内的 .app 软链（如 Toolbox / Setapp）
            let is_valid_app_bundle = app_path_obj.extension().and_then(|e| e.to_str())
                == Some("app")
                && !appcycle_core::trash::is_protected_path(app_path_obj)
                && std::fs::symlink_metadata(app_path_obj)
                    .is_ok_and(|m| m.is_dir() || m.file_type().is_symlink());
            if !is_valid_app_bundle {
                self.set_toast(
                    format!("卸载 {} 失败：目标应用路径异常或受保护", app_name),
                    cx,
                );
                continue;
            }
            if app_running {
                let _ = appcycle_core::process::quit_app(&app_bundle_id, &app_name);
                std::thread::sleep(std::time::Duration::from_millis(350));
            }
            if let Err(err) = remove_item(&app_path, self.settings.use_trash) {
                self.set_toast(format!("卸载 {} 失败：{}", app_name, err), cx);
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
        let summary_name = removed_names.join("、");
        let use_trash = self.settings.use_trash;
        self.push_history(
            HistoryKind::Uninstall,
            format!("卸载 {}", summary_name),
            if use_trash {
                format!("已移入废纸篓 · 含 {} 项残留文件", total_removed_res)
            } else {
                format!("已永久删除 · 含 {} 项残留文件", total_removed_res)
            },
            Some(format!("-{}", format_size(total_freed))),
        );
        // 卸载完成后清空详情选中态，防止右侧自动跳选并暴露其他软件的卸载按钮引发误会或误删
        self.selected_app_id = None;
        self.set_toast(
            if use_trash {
                format!(
                    "已将 {} 及 {} 移入废纸篓",
                    summary_name,
                    format_size(total_freed)
                )
            } else {
                format!(
                    "已永久卸载 {}（释放 {}）",
                    summary_name,
                    format_size(total_freed)
                )
            },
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
            crate::notify::send_native_notification(
                "AppCycle 残留提醒",
                &format!(
                    "检测到已移除 {}，发现 {} 项残留（{}）",
                    first.app_name,
                    first.residuals.len(),
                    format_size(first.total_residual_bytes())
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
        let total = modal.binary_bytes + modal.residual_bytes;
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
                this.modal = None;
                this.modal_related_selected.clear();
                cx.notify();
            }))
            .child(
                div()
                    .id("uninstall-modal-card")
                    .occlude()
                    .w(px(420.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(if self.settings.use_trash {
                                format!("确认将 {} 移入废纸篓？", modal.app_name)
                            } else {
                                format!("确认永久卸载 {}？", modal.app_name)
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(format!(
                                "将{}主程序（{}）及勾选的 {} 项关联残留（{}），总计 {}（{}）。",
                                if self.settings.use_trash {
                                    "通过 macOS 废纸篓安全移除"
                                } else {
                                    "直接永久删除"
                                },
                                format_size(modal.binary_bytes),
                                modal.residual_count,
                                format_size(modal.residual_bytes),
                                format_size(total),
                                if self.settings.use_trash {
                                    "可随时从废纸篓还原"
                                } else {
                                    "无法还原"
                                }
                            )),
                    )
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
                                if ext_cnt > 0 {
                                    format!(
                                        "Bundle ID：{} · 含 {} 项关联系统/应用扩展（可在自启动项→扩展与插件查看）",
                                        modal.bundle_id, ext_cnt
                                    )
                                } else {
                                    format!("Bundle ID：{}", modal.bundle_id)
                                }
                            }),
                    )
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
                                        .child("检测到同系列关联应用（可选一并卸载）："),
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
                                        this.modal = None;
                                        this.modal_related_selected.clear();
                                        cx.notify();
                                    }))
                                    .child("取消"),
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
                                    .child(if self.settings.use_trash {
                                        "移入废纸篓"
                                    } else {
                                        "确认永久删除"
                                    }),
                            ),
                    ),
            )
    }
}
