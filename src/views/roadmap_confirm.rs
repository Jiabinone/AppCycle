use std::time::Duration;

use appcycle_core::HistoryKind;
use appcycle_core::admin_session::{
    admin_session_remaining_secs, cleanup_expired_admin_session, lock_admin_session,
};
use appcycle_core::extensions::{remove_standalone_extension, scan_all_extensions};
use appcycle_core::format_size;
use appcycle_core::project_purge::{PurgeArtifact, PurgeArtifactKind};
use appcycle_core::rollback::RollbackSnapshot;
use appcycle_core::security_profile::TccService;
use appcycle_core::startup::{remove_startup_items_batch, scan_startup_items};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{Locale, current_locale, pick_for, startup as i18n};
use crate::views::roadmap_state::{
    PendingRoadmapConfirm, PurgeCleanPlan, PurgeUiState, RollbackPruneSelection, StartupRemovalPlan,
};

impl PurgeCleanPlan {
    pub(super) fn matches(&self, state: &PurgeUiState, use_trash: bool) -> bool {
        fn key(item: &PurgeArtifact) -> (&str, PurgeArtifactKind, u64) {
            (&item.artifact_path, item.kind, item.size_bytes)
        }
        let selected = state.items.iter().filter(|i| i.selected).map(key);
        !self.targets.is_empty()
            && self.use_trash == use_trash
            && self.scope == state.completed_scope
            && self.targets.iter().map(key).eq(selected)
    }
}

impl AppCycleView {
    /// 独立状态轮询器（不受 SmartDelete 开关影响）：
    /// - 每 1 秒驱动管理员临时会话倒计时并在 `Some -> None` 过期边沿刷新 UI；
    /// - 每 6 秒静默复测完全磁盘访问权限状态。
    pub(crate) fn start_status_poller(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut tick = 0u64;
            let mut prev_admin_active = false;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                tick = tick.wrapping_add(1);

                let admin_active = admin_session_remaining_secs().is_some();
                let admin_edge = admin_active != prev_admin_active;
                if prev_admin_active && !admin_active {
                    cx.background_executor()
                        .spawn(async move {
                            cleanup_expired_admin_session();
                        })
                        .detach();
                }
                prev_admin_active = admin_active;

                let fda_probe = if tick.is_multiple_of(6) {
                    Some(
                        cx.background_executor()
                            .spawn(async move { appcycle_core::fs_utils::check_full_disk_access() })
                            .await,
                    )
                } else {
                    None
                };

                let alive = this
                    .update(cx, |view, cx| {
                        let mut notify = false;
                        if let Some(fda_now) = fda_probe
                            && view.fda_granted != fda_now
                        {
                            view.fda_granted = fda_now;
                            notify = true;
                        }
                        if admin_edge || (admin_active && view.nav == NavSection::Startup) {
                            notify = true;
                        }
                        if notify {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    fn execute_startup_batch_remove(&mut self, plan: StartupRemovalPlan, cx: &mut Context<Self>) {
        if self.roadmap.startup_batch_busy {
            return;
        }
        if !plan.matches(
            &self.roadmap.startup_selection,
            &self.startup_items,
            self.settings.use_trash,
        ) {
            self.set_toast(i18n::startup_selection_changed(current_locale()), cx);
            return;
        }
        self.roadmap.startup_batch_busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    // 弹窗期间磁盘上的配置也可能换过，缺少任一目标就整批中止。
                    let before = scan_startup_items();
                    if !plan.present_in(&before) {
                        return Ok((None, before));
                    }
                    let batch = remove_startup_items_batch(&plan.targets, plan.use_trash)?;
                    Ok::<_, String>((Some(batch), scan_startup_items()))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.startup_batch_busy = false;
                match res {
                    Ok((batch, fresh)) => {
                        let loc = current_locale();
                        view.startup_items = fresh;
                        view.roadmap.startup_selection.clear();
                        let Some((removed, errors)) = batch else {
                            view.set_toast(i18n::startup_selection_changed(loc), cx);
                            return;
                        };
                        if removed > 0 {
                            let item_word = if removed == 1 { "item" } else { "items" };
                            view.push_history(
                                HistoryKind::Clean,
                                match loc {
                                    Locale::ZhHans => format!("批量移除自启动项 ({removed} 项)"),
                                    Locale::En => {
                                        format!("Batch removed {removed} startup {item_word}")
                                    }
                                },
                                pick_for(
                                    loc,
                                    "已按确认清单移除启动配置",
                                    "Removed startup configurations from the confirmed list",
                                )
                                .into(),
                                None,
                            );
                        }
                        if errors.is_empty() {
                            let item_word = if removed == 1 { "item" } else { "items" };
                            view.set_toast(
                                match loc {
                                    Locale::ZhHans => format!("已批量移除 {removed} 项自启动配置"),
                                    Locale::En => format!("Removed {removed} startup {item_word}"),
                                },
                                cx,
                            );
                        } else {
                            let err_cnt = errors.len();
                            let first_err = &errors[0];
                            view.set_toast(
                                match loc {
                                    Locale::ZhHans => {
                                        format!("已移除 {removed} 项，{err_cnt} 项跳过/失败：{first_err}")
                                    }
                                    Locale::En => {
                                        format!("Removed {removed}, {err_cnt} skipped/failed: {first_err}")
                                    }
                                },
                                cx,
                            );
                        }
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_extension_remove(
        &mut self,
        name: String,
        path: String,
        is_system: bool,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.extensions_busy {
            return;
        }
        let use_trash = self.settings.use_trash;
        let apps = self.apps.clone();
        self.roadmap.extensions_busy = true;
        cx.notify();

        let path_bg = path.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    remove_standalone_extension(&path_bg, use_trash)?;
                    let fresh = scan_all_extensions(&apps);
                    Ok::<Vec<appcycle_core::extensions::ExtensionItem>, String>(fresh)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.extensions_busy = false;
                match res {
                    Ok(fresh) => {
                        let loc = current_locale();
                        view.roadmap.extensions = fresh;
                        view.push_history(
                            HistoryKind::Clean,
                            match loc {
                                Locale::ZhHans => format!("移除独立插件 {name}"),
                                Locale::En => format!("Removed standalone plugin {name}"),
                            },
                            match (loc, is_system) {
                                (Locale::ZhHans, true) => format!("已清理系统级插件 {path}"),
                                (Locale::ZhHans, false) => format!("已清理用户级插件 {path}"),
                                (Locale::En, true) => format!("Removed system plugin {path}"),
                                (Locale::En, false) => format!("Removed user plugin {path}"),
                            },
                            None,
                        );
                        view.set_toast(
                            match loc {
                                Locale::ZhHans => format!("已移除插件 {name}"),
                                Locale::En => format!("Removed plugin {name}"),
                            },
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_startup_batch_bar(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let loc = current_locale();
        let p = self.p();
        let missing_count = self
            .startup_items
            .iter()
            .filter(|i| i.missing_binary && !i.protected)
            .count();
        let plan = self
            .roadmap
            .startup_selection
            .plan(&self.startup_items, self.settings.use_trash);
        let sel_count = plan.targets.len();
        let sys_count = plan.system_count();
        let busy = self.roadmap.startup_batch_busy;
        let admin_rem = admin_session_remaining_secs();

        if sel_count == 0 && missing_count == 0 && admin_rem.is_none() {
            return div().into_any_element();
        }

        let admin_banner = admin_rem.map(|secs| {
            let mins = secs / 60;
            let rem_s = secs % 60;
            div()
                .px(px(12.0))
                .py(px(7.0))
                .rounded(px(9.0))
                .bg(p.success_soft)
                .border_1()
                .border_color(p.success)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.success)
                        .child(i18n::startup_admin_banner(loc, mins, rem_s)),
                )
                .child(
                    div()
                        .id("btn-admin-lock")
                        .cursor_pointer()
                        .px(px(9.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.success)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.success)
                        .on_click(cx.listener(|_this, _, _, cx| {
                            cx.spawn(async move |this, cx| {
                                cx.background_executor()
                                    .spawn(async move {
                                        lock_admin_session();
                                    })
                                    .await;
                                let _ = this.update(cx, |view, cx| {
                                    view.set_toast(i18n::admin_toast_locked(current_locale()), cx);
                                });
                            })
                            .detach();
                        }))
                        .child(i18n::admin_btn_lock(loc)),
                )
        });

        let batch_row = (sel_count > 0 || missing_count > 0).then(|| {
            div()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(9.0))
                .bg(p.surface)
                .border_1()
                .border_color(if sel_count > 0 { p.accent } else { p.border })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(div().text_size(px(11.0)).text_color(p.text_muted).child(
                    i18n::batch_bar_summary(
                        loc,
                        sel_count,
                        sys_count,
                        missing_count,
                        admin_rem.is_some(),
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children((missing_count > 0).then(|| {
                            div()
                                .id("btn-st-sel-missing")
                                .cursor_pointer()
                                .px(px(9.0))
                                .py(px(4.0))
                                .rounded(px(7.0))
                                .bg(p.warning_soft)
                                .text_size(px(11.0))
                                .text_color(p.warning)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.roadmap.startup_batch_busy {
                                        return;
                                    }
                                    for item in &this.startup_items {
                                        if !item.protected && item.missing_binary {
                                            this.roadmap.startup_selection.select(item);
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(i18n::batch_btn_select_missing(loc, missing_count))
                        }))
                        .children((sel_count > 0).then(|| {
                            div()
                                .id("btn-st-clear-sel")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(7.0))
                                .bg(p.surface_elevated)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.roadmap.startup_batch_busy {
                                        return;
                                    }
                                    this.roadmap.startup_selection.clear();
                                    cx.notify();
                                }))
                                .child(pick_for(loc, "清空", "Clear"))
                        }))
                        .children((sel_count > 0).then(|| {
                            div()
                                .id("btn-st-batch-rm")
                                .cursor_pointer()
                                .px(px(11.0))
                                .py(px(4.0))
                                .rounded(px(7.0))
                                .bg(if busy { p.track } else { p.danger })
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if busy { p.text_subtle } else { rgb(0xffffff) })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.roadmap.startup_batch_busy {
                                        return;
                                    }
                                    this.roadmap.pending_confirm = Some(
                                        PendingRoadmapConfirm::StartupBatchRemove(plan.clone()),
                                    );
                                    cx.notify();
                                }))
                                .child(i18n::batch_btn_remove(loc, busy, sel_count))
                        })),
                )
        });

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .children(admin_banner)
            .children(batch_row)
            .into_any_element()
    }

    /// 统一的危险操作二次确认弹窗（Project Purge / Space Lens / Brew 卸载 / 重置全部 TCC / 批量移除自启动项）。
    pub(crate) fn render_roadmap_confirm_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let Some(confirm) = self.roadmap.pending_confirm.clone() else {
            return div().into_any_element();
        };
        let use_trash = self.settings.use_trash;
        let unlocked = admin_session_remaining_secs().is_some();
        let (title, desc, action_label, danger) =
            i18n::confirm_modal_copy(loc, &confirm, use_trash, unlocked);
        let paths: Vec<_> = match &confirm {
            PendingRoadmapConfirm::PurgeClean { plan } => {
                plan.targets
                    .iter()
                    .map(|i| i.artifact_path.as_str())
                    .collect()
            }
            PendingRoadmapConfirm::LargeFilesRemove(plan) => {
                plan.files.keys().map(String::as_str).collect()
            }
            _ => Vec::new(),
        };
        let paths = (!paths.is_empty()).then(|| {
            div()
                .id("cleanup-confirm-paths")
                .max_h(px(136.0))
                .overflow_y_scroll()
                .bg(p.surface_elevated)
                .rounded(px(8.0))
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .children(paths.into_iter().map(|path| {
                    let text = appcycle_core::plist_safe::sanitize_terminal_text(path);
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.0))
                        .text_color(p.text)
                        .child(text)
                }))
        });
        let backdrop = confirm.clone();
        let cancel = confirm.clone();

        div()
            .id("roadmap-confirm-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if backdrop.is_current(this.roadmap.pending_confirm.as_ref()) {
                        this.roadmap.pending_confirm = None;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("roadmap-confirm-card")
                    .occlude()
                    .w(px(460.0))
                    .p(px(20.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if danger { p.danger } else { p.border_strong })
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if danger { p.danger } else { p.text })
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(desc),
                    )
                    .children(paths)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-rc-cancel")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let pending = this.roadmap.pending_confirm.as_ref();
                                        if cancel.is_current(pending) {
                                            this.roadmap.pending_confirm = None;
                                            cx.notify();
                                        }
                                    }))
                                    .child(i18n::btn_cancel(loc)),
                            )
                            .child(
                                div()
                                    .id("btn-rc-ok")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if danger { p.danger } else { p.accent })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let pending = this.roadmap.pending_confirm.as_ref();
                                        if !confirm.is_current(pending) {
                                            return;
                                        }
                                        this.roadmap.pending_confirm = None;
                                        match confirm.clone() {
                                            PendingRoadmapConfirm::PurgeClean { plan } => {
                                                this.execute_purge_clean(plan, cx);
                                            }
                                            PendingRoadmapConfirm::SpaceDelete {
                                                path,
                                                size_bytes,
                                            } => {
                                                this.trigger_space_delete(path, size_bytes, cx);
                                            }
                                            PendingRoadmapConfirm::LargeFilesRemove(plan) => {
                                                this.execute_large_files_remove(plan, cx);
                                            }
                                            PendingRoadmapConfirm::ApfsThin { gb } => {
                                                this.execute_apfs_thin(gb, cx);
                                            }
                                            PendingRoadmapConfirm::ApfsDelete {
                                                date_token,
                                                ..
                                            } => {
                                                this.execute_apfs_delete(date_token, cx);
                                            }
                                            PendingRoadmapConfirm::ClearStorageBaselines {
                                                ..
                                            } => {
                                                this.execute_clear_storage_baselines(cx);
                                            }
                                            PendingRoadmapConfirm::PruneRollbacks(plan) => {
                                                this.execute_prune_rollback_vault(plan, cx);
                                            }
                                            PendingRoadmapConfirm::RestoreRollbackVault(snap) => {
                                                this.execute_restore_rollback_vault(snap, cx);
                                            }
                                            PendingRoadmapConfirm::BrewUninstall {
                                                name,
                                                is_cask,
                                            } => {
                                                this.trigger_brew_uninstall(name, is_cask, cx);
                                            }
                                            PendingRoadmapConfirm::ResetAllTcc {
                                                bundle_id,
                                                ..
                                            } => {
                                                this.trigger_reset_tcc_async(
                                                    TccService::All,
                                                    bundle_id,
                                                    cx,
                                                );
                                            }
                                            PendingRoadmapConfirm::StartupBatchRemove(plan) => {
                                                this.execute_startup_batch_remove(plan, cx);
                                            }
                                            PendingRoadmapConfirm::RemoveExtension {
                                                name,
                                                path,
                                                is_system,
                                                ..
                                            } => {
                                                this.execute_extension_remove(
                                                    name, path, is_system, cx,
                                                );
                                            }
                                            PendingRoadmapConfirm::RemoveBtmLaunchd {
                                                name,
                                                path,
                                                label,
                                                ..
                                            } => {
                                                this.execute_btm_remove_launchd(
                                                    name, path, label, cx,
                                                );
                                            }
                                            PendingRoadmapConfirm::ResetBtmDatabase => {
                                                this.execute_btm_reset(cx);
                                            }
                                        }
                                    }))
                                    .child(action_label),
                            ),
                    ),
            )
            .into_any_element()
    }
}

pub(crate) fn confirm_prune_rollbacks_copy(
    loc: Locale,
    plan: &RollbackPruneSelection,
) -> (String, String, &'static str, bool) {
    let count = plan.targets().len();
    let total_bytes = plan
        .targets()
        .iter()
        .fold(0u64, |sum, snap| sum.saturating_add(snap.size_bytes));
    let size_text = format_size(total_bytes);
    let title = match loc {
        Locale::ZhHans => format!("确认清理 {count} 份冗余回滚快照？"),
        Locale::En => format!(
            "Prune {count} redundant rollback {}?",
            if count == 1 { "snapshot" } else { "snapshots" }
        ),
    };
    let desc = match loc {
        Locale::ZhHans => format!(
            "将永久删除这些旧版与孤儿快照并释放约 {size_text}（每款仍在机应用保留最新 1 份，已卸载应用的快照会全部清除），此操作不可撤销。"
        ),
        Locale::En => format!(
            "Permanently deletes redundant snapshots freeing ~{size_text} (keeps the latest 1 per installed app and removes all snapshots for uninstalled apps). This cannot be undone."
        ),
    };
    (
        title,
        desc,
        pick_for(loc, "确认清理", "Prune Snapshots"),
        true,
    )
}

pub(crate) fn confirm_restore_rollback_copy(
    loc: Locale,
    snap: &RollbackSnapshot,
) -> (String, String, &'static str, bool) {
    let size_text = format_size(snap.size_bytes);
    let title = match loc {
        Locale::ZhHans => format!("确认将 {} 恢复到 v{}？", snap.app_name, snap.version),
        Locale::En => format!("Restore {} to v{}?", snap.app_name, snap.version),
    };
    let desc = match loc {
        Locale::ZhHans => format!(
            "将校验快照签名与 CDHash（{} · {size_text}）并原子替换 {}。若该应用正在运行，建议先退出后再恢复。",
            snap.created_label, snap.original_path
        ),
        Locale::En => format!(
            "Verifies snapshot signature & CDHash ({} · {size_text}) and atomically replaces {}. Quit the app first if it is currently running.",
            snap.created_label, snap.original_path
        ),
    };
    (
        title,
        desc,
        pick_for(loc, "确认恢复", "Restore Version"),
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn snapshot(id: &str, size_bytes: u64) -> RollbackSnapshot {
        RollbackSnapshot {
            id: id.into(),
            app_name: "Demo".into(),
            bundle_id: "org.demo".into(),
            version: "1".into(),
            original_path: "/Applications/Demo.app".into(),
            snapshot_app_path: format!("/tmp/{id}/Demo.app"),
            created_ts: 100,
            created_label: "Today".into(),
            size_bytes,
            cdhash: None,
        }
    }

    #[test]
    fn purge_confirmation_requires_original_targets_scope_and_destination() {
        let mut state = PurgeUiState::default();
        state.completed_scope.roots.push("~/Code".into());
        state.items.push(PurgeArtifact {
            id: 1,
            project_name: "Demo".into(),
            project_dir: "~/Code/Demo".into(),
            artifact_path: "~/Code/Demo/target".into(),
            kind: PurgeArtifactKind::RustTarget,
            size_bytes: 4096,
            inactive_days: 30,
            age_label: String::new(),
            selected: true,
        });
        let plan = PurgeCleanPlan::capture(&state, true);
        let dialog = PendingRoadmapConfirm::PurgeClean { plan: plan.clone() };
        let other = PendingRoadmapConfirm::PurgeClean {
            plan: PurgeCleanPlan::capture(&state, true),
        };
        assert!(dialog.clone().is_current(Some(&dialog)));
        assert!(!dialog.is_current(Some(&other)));
        assert!(!dialog.is_current(None));
        assert!(plan.matches(&state, true));
        assert!(!plan.matches(&state, false));
        for loc in [Locale::ZhHans, Locale::En] {
            let (title, desc, _, danger) = i18n::confirm_modal_copy(loc, &dialog, false, false);
            assert!(title.contains(pick_for(loc, "废纸篓", "Trash")));
            assert!(desc.contains(&format_size(4096)) && !danger);
        }
        state.completed_scope.days = 7;
        assert!(!plan.matches(&state, true));
        state.completed_scope.days = 0;
        state.items[0].selected = false;
        assert!(!plan.matches(&state, true));
        state.items[0].selected = true;
        state.items[0].artifact_path = "~/Code/Other/target".into();
        assert!(!plan.matches(&state, true));
        assert_eq!(plan.targets[0].artifact_path, "~/Code/Demo/target");
    }

    #[test]
    fn prune_confirmation_cannot_transfer_to_changed_or_reopened_targets() {
        let installed = HashSet::from(["org.other".to_string()]);
        let original = snapshot("one", 2048);
        let items = [original.clone()];
        let plan = RollbackPruneSelection::new(&items, &installed).expect("plan");
        assert!(plan.matches(&items, &installed));
        assert!(!plan.matches(&[], &installed));
        assert!(!plan.matches(&items, &HashSet::new()));
        assert!(!plan.matches(&[snapshot("two", 2048)], &installed));
        assert!(!plan.matches(&[original.clone(), snapshot("two", 1)], &installed));
        let mut changed = original;
        changed.version = "2".into();
        assert!(!plan.matches(&[changed], &installed));
        let active = PendingRoadmapConfirm::PruneRollbacks(plan.clone());
        assert!(plan.is_current(Some(&active)));
        assert!(!plan.is_current(None));
        let reopened = RollbackPruneSelection::new(&items, &installed).expect("new plan");
        assert!(!reopened.is_current(Some(&active)));
    }

    #[test]
    fn prune_confirmation_reports_the_frozen_targets_in_both_languages() {
        let installed = HashSet::from(["org.other".to_string()]);
        let items = [snapshot("a", u64::MAX), snapshot("b", 2048)];
        let plan = RollbackPruneSelection::new(&items, &installed).expect("plan");
        let request = PendingRoadmapConfirm::PruneRollbacks(plan);
        let size = format_size(u64::MAX);
        for loc in [Locale::ZhHans, Locale::En] {
            let (title, desc, _, danger) = i18n::confirm_modal_copy(loc, &request, true, false);
            assert!(title.contains('2') && desc.contains(&size));
            assert!(desc.contains(pick_for(loc, "不可撤销", "cannot be undone")));
            assert!(danger);
        }
    }
}
