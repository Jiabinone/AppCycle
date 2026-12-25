use std::time::Duration;

use appcycle_core::admin_session::{
    admin_session_remaining_secs, cleanup_expired_admin_session, lock_admin_session,
};
use appcycle_core::extensions::{remove_standalone_extension, scan_all_extensions};
use appcycle_core::security_profile::TccService;
use appcycle_core::startup::{remove_startup_items_batch, scan_startup_items};
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::views::roadmap_state::PendingRoadmapConfirm;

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
    pub(crate) fn execute_startup_batch_remove(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.startup_batch_busy {
            return;
        }
        let pairs: Vec<(String, String)> = self
            .startup_items
            .iter()
            .filter(|i| !i.protected && self.roadmap.startup_selected_ids.contains(&i.id))
            .map(|i| (i.path.clone(), i.name.clone()))
            .collect();
        if pairs.is_empty() {
            self.set_toast("请先勾选要移除的自启动项", cx);
            return;
        }
        let use_trash = self.settings.use_trash;
        self.roadmap.startup_batch_busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let batch = remove_startup_items_batch(&pairs, use_trash)?;
                    let fresh = scan_startup_items();
                    Ok::<((usize, Vec<String>), Vec<appcycle_core::StartupItem>), String>((
                        batch, fresh,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.startup_batch_busy = false;
                match res {
                    Ok(((removed, errors), fresh)) => {
                        view.startup_items = fresh;
                        view.roadmap.startup_selected_ids.clear();
                        if removed > 0 {
                            view.push_history(
                                HistoryKind::Clean,
                                format!("批量移除自启动项 ({} 项)", removed),
                                "系统级项目已合并为单次管理员授权移除".into(),
                                None,
                            );
                        }
                        if errors.is_empty() {
                            view.set_toast(format!("已批量移除 {} 项自启动配置", removed), cx);
                        } else {
                            view.set_toast(
                                format!(
                                    "已移除 {} 项，{} 项跳过/失败：{}",
                                    removed,
                                    errors.len(),
                                    errors[0]
                                ),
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
                        view.roadmap.extensions = fresh;
                        view.push_history(
                            HistoryKind::Clean,
                            format!("移除独立插件 {}", name),
                            format!(
                                "已清理{} {}",
                                if is_system {
                                    "系统级插件"
                                } else {
                                    "用户级插件"
                                },
                                path
                            ),
                            None,
                        );
                        view.set_toast(format!("已移除插件 {}", name), cx);
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_startup_batch_bar(
        &self,
        missing_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.p();
        let selected_items: Vec<_> = self
            .startup_items
            .iter()
            .filter(|i| !i.protected && self.roadmap.startup_selected_ids.contains(&i.id))
            .collect();
        let sel_count = selected_items.len();
        let sys_count = selected_items
            .iter()
            .filter(|i| i.path.starts_with("/Library/"))
            .count();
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
                .child(div().text_size(px(11.0)).text_color(p.success).child(format!(
                    "会话级管理员授权已解锁（剩余 {}:{:02}）· 期间单个或批量操作 LaunchDaemon 均免重复输密码，退出自动销毁",
                    mins, rem_s
                )))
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
                                    view.set_toast("已立即锁定并销毁临时管理员会话", cx);
                                });
                            })
                            .detach();
                        }))
                        .child("立即锁定"),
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
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(if sel_count > 0 {
                            if sys_count > 0 {
                                if admin_rem.is_some() {
                                    format!(
                                        "已选 {} 项（含 {} 项系统 Daemon · 已在 5 分钟授权会话内，免密直接执行）",
                                        sel_count, sys_count
                                    )
                                } else {
                                    format!(
                                        "已选 {} 项（含 {} 项系统 Daemon · 批量移除仅需输入 1 次管理员密码）",
                                        sel_count, sys_count
                                    )
                                }
                            } else {
                                format!("已选 {} 项用户级 Agent（免密码直接移除）", sel_count)
                            }
                        } else {
                            format!(
                                "检测到 {} 项失效自启动配置，可多选后一次授权批量移除",
                                missing_count
                            )
                        }),
                )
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
                                    for item in &this.startup_items {
                                        if !item.protected && item.missing_binary {
                                            this.roadmap.startup_selected_ids.insert(item.id);
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(format!("选中全部失效项 ({})", missing_count))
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
                                    this.roadmap.startup_selected_ids.clear();
                                    cx.notify();
                                }))
                                .child("清空")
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
                                    this.roadmap.pending_confirm =
                                        Some(PendingRoadmapConfirm::StartupBatchRemove {
                                            total: sel_count,
                                            sys_count,
                                        });
                                    cx.notify();
                                }))
                                .child(if busy {
                                    "批量移除中…".to_string()
                                } else {
                                    format!("批量移除 ({} 项)", sel_count)
                                })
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
        let p = self.p();
        let Some(confirm) = self.roadmap.pending_confirm.clone() else {
            return div().into_any_element();
        };
        let use_trash = self.settings.use_trash;
        let (title, desc, action_label, danger) = match &confirm {
            PendingRoadmapConfirm::PurgeClean { count, total_bytes } => (
                if use_trash {
                    format!("确认将 {} 处项目构建产物移入废纸篓？", count)
                } else {
                    format!("确认永久删除 {} 处项目构建产物？", count)
                },
                format!(
                    "预计释放 {}。{}",
                    format_size(*total_bytes),
                    if use_trash {
                        "清理后可从废纸篓还原或随时重新构建。"
                    } else {
                        "当前处于永久删除模式，目录树将被直接不可逆移除！"
                    }
                ),
                if use_trash {
                    "确认移入废纸篓"
                } else {
                    "确认永久删除"
                },
                !use_trash,
            ),
            PendingRoadmapConfirm::SpaceDelete { path, size_bytes } => (
                if use_trash {
                    "确认将此目录/文件移入废纸篓？".to_string()
                } else {
                    "确认永久删除此目录/文件？".to_string()
                },
                format!(
                    "目标：{}（占用 {}）。{}",
                    path,
                    format_size(*size_bytes),
                    if use_trash {
                        "可通过废纸篓还原。"
                    } else {
                        "当前处于永久删除模式，操作不可撤销！"
                    }
                ),
                if use_trash {
                    "确认移入废纸篓"
                } else {
                    "确认永久删除"
                },
                true,
            ),
            PendingRoadmapConfirm::BrewUninstall { name, is_cask } => (
                format!(
                    "确认卸载 Homebrew {} {}？",
                    if *is_cask { "Cask" } else { "Formula" },
                    name
                ),
                format!(
                    "将执行 `brew uninstall {} -- {}`，过程输出会记录到实时控制台日志。",
                    if *is_cask { "--cask" } else { "--formula" },
                    name
                ),
                "确认卸载",
                true,
            ),
            PendingRoadmapConfirm::BrewUntap { tap } => (
                format!("确认移出 Homebrew Tap 源 {}？", tap),
                format!(
                    "将执行 `brew untap -- {}` 移出该第三方仓库（不加 `--force`，若仍有活跃已装软件依赖该 Tap，Homebrew 会自动阻止移出）。",
                    tap
                ),
                "确认移出 Tap",
                true,
            ),
            PendingRoadmapConfirm::ResetAllTcc {
                app_name,
                bundle_id,
            } => (
                format!("确认重置 {} 的全部系统隐私权限？", app_name),
                format!(
                    "将执行 `tccutil reset All {}`，重置后该应用下次访问磁盘、辅助功能、录屏、摄像头等均需重新授权。",
                    bundle_id
                ),
                "确认重置权限",
                true,
            ),
            PendingRoadmapConfirm::StartupBatchRemove { total, sys_count } => (
                format!("确认批量移除选中的 {} 项自启动配置？", total),
                if *sys_count > 0 {
                    format!(
                        "其中包含 {} 项系统级 LaunchDaemon，将合并为单次管理员密码授权执行 bootout 并移除，无需逐项重复输密码。",
                        sys_count
                    )
                } else {
                    "全部为用户级 LaunchAgent，将免密码卸载并移除 plist 配置文件。".into()
                },
                if *sys_count > 0 {
                    "授权并批量移除"
                } else {
                    "确认批量移除"
                },
                true,
            ),
            PendingRoadmapConfirm::RemoveExtension {
                name,
                path,
                is_system,
                is_orphan,
            } => {
                let unlocked = admin_session_remaining_secs().is_some();
                let hint = if *is_system {
                    if unlocked {
                        "该插件位于系统目录，将复用当前 5 分钟会话级管理员授权直接移除（免重复输密码，不可放入废纸篓）。"
                    } else {
                        "该插件位于系统目录，将请求一次管理员密码授权并直接移除（授权后 5 分钟内免重复输密码，不可放入废纸篓）。"
                    }
                } else if use_trash {
                    "该插件位于用户目录，将免密码移入废纸篓，可随时还原。"
                } else {
                    "该插件位于用户目录，当前处于永久删除模式，操作不可撤销。"
                };
                let ime_note = if path.contains("/Library/Input Methods/") {
                    "\n提示：若当前正在使用该输入法，请先切换为其他输入法后再移除。"
                } else {
                    ""
                };
                let orphan_note = if *is_orphan {
                    "\n未在已安装应用或输入法中找到关联宿主（可能是已卸载软件的残留，也可能是独立安装的第三方插件），请核对路径后再确认。"
                } else {
                    ""
                };
                (
                    format!(
                        "确认移除{}{}？",
                        if *is_orphan {
                            "未匹配宿主的插件 "
                        } else {
                            "独立插件 "
                        },
                        name
                    ),
                    format!("目标路径：{}。\n{}{}{}", path, hint, orphan_note, ime_note),
                    if *is_system && !unlocked {
                        "授权并移除"
                    } else {
                        "确认移除"
                    },
                    true,
                )
            }
            PendingRoadmapConfirm::RemoveBtmLaunchd {
                name,
                path,
                is_system,
                ..
            } => {
                let unlocked = admin_session_remaining_secs().is_some();
                (
                    format!("确认移除 {} 关联的后台配置？", name),
                    format!(
                        "目标配置：{}。\n{}",
                        path,
                        if *is_system {
                            if unlocked {
                                "将复用当前 5 分钟管理员会话执行 bootout 并移除该系统级 LaunchDaemon 配置（免重复输密码）。"
                            } else {
                                "将请求一次管理员授权并移除该系统级 LaunchDaemon 配置（授权后 5 分钟内免重复输密码）。"
                            }
                        } else {
                            "该项为用户级 LaunchAgent，将免密码卸载并移除配置。"
                        }
                    ),
                    if *is_system && !unlocked {
                        "授权并移除"
                    } else {
                        "确认移除"
                    },
                    true,
                )
            }
            PendingRoadmapConfirm::ResetBtmDatabase => (
                "高危操作：确认重置系统 BTM 后台许可数据库？".into(),
                "将执行 `sfltool resetbtm` 清空所有应用的登录项与后台活动许可记录。\n重置后，系统设置中的幽灵残留项将被彻底清除，但现有常用应用（如代理、输入法、密码管理器）的后台许可需重新允许，且建议重启 Mac 使系统完整重建。\n安全限制：此高危操作不复用 5 分钟会话，每次均需独立 Touch ID 指纹或管理员密码确认。".into(),
                "指纹/密码确认并重置 BTM",
                true,
            ),
        };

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
                cx.listener(|this, _, _, cx| {
                    this.roadmap.pending_confirm = None;
                    cx.notify();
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.roadmap.pending_confirm = None;
                                        cx.notify();
                                    }))
                                    .child("取消"),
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
                                        this.roadmap.pending_confirm = None;
                                        match confirm.clone() {
                                            PendingRoadmapConfirm::PurgeClean { .. } => {
                                                this.execute_purge_clean(cx);
                                            }
                                            PendingRoadmapConfirm::SpaceDelete {
                                                path,
                                                size_bytes,
                                            } => {
                                                this.trigger_space_delete(path, size_bytes, cx);
                                            }
                                            PendingRoadmapConfirm::BrewUninstall {
                                                name,
                                                is_cask,
                                            } => {
                                                this.trigger_brew_uninstall(name, is_cask, cx);
                                            }
                                            PendingRoadmapConfirm::BrewUntap { tap } => {
                                                this.trigger_brew_untap(tap, cx);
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
                                            PendingRoadmapConfirm::StartupBatchRemove {
                                                ..
                                            } => {
                                                this.execute_startup_batch_remove(cx);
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
