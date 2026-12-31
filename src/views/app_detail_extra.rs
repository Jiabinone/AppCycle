mod bundle_anatomy;
mod capabilities;
mod ecosystem;

use std::path::PathBuf;

use appcycle_core::extensions::count_extensions_for_app;
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::rollback::{
    RollbackSnapshot, create_apfs_snapshot, delete_rollback_snapshot, list_rollbacks_for_bundle,
    restore_rollback_snapshot,
};
use appcycle_core::scanner::report::format_app_diagnostics_markdown;
use appcycle_core::security_profile::{
    TccService, inspect_app_security_profile, open_privacy_settings_pane, reset_tcc_permission,
};
use appcycle_core::{AppEntry, HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{apps as t, current_locale};
use crate::ui::badge;
use crate::views::roadmap_state::PendingRoadmapConfirm;

impl AppCycleView {
    pub(crate) fn trigger_refresh_rollbacks_for_bundle(
        &mut self,
        bundle_id: String,
        cx: &mut Context<Self>,
    ) {
        if bundle_id.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let bid_c = bundle_id.clone();
            let snaps = cx
                .background_executor()
                .spawn(async move { list_rollbacks_for_bundle(&bid_c) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.rollbacks.insert(bundle_id, snaps);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_reset_tcc_async(
        &mut self,
        svc: TccService,
        bundle_id: String,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let bid_c = bundle_id.clone();
            let res = cx
                .background_executor()
                .spawn(async move { reset_tcc_permission(svc, &bid_c) })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(msg) => {
                    view.push_history(HistoryKind::Config, msg.clone(), bundle_id, None);
                    view.set_toast(msg, cx);
                }
                Err(e) => view.set_toast(e, cx),
            });
        })
        .detach();
    }
    pub(crate) fn trigger_load_security_profile(&mut self, app: &AppEntry, cx: &mut Context<Self>) {
        let bid = app.bundle_id.clone();
        if bid.is_empty() || self.roadmap.security_loading.contains(&bid) {
            return;
        }
        let path = PathBuf::from(&app.path);
        self.roadmap.security_loading.insert(bid.clone());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let bid_c = bid.clone();
            let (profile, snaps) = cx
                .background_executor()
                .spawn(async move {
                    let p = inspect_app_security_profile(&path, &bid_c);
                    let r = list_rollbacks_for_bundle(&bid_c);
                    (p, r)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.security_loading.remove(&bid);
                view.roadmap.security_profiles.insert(bid.clone(), profile);
                view.roadmap.rollbacks.insert(bid, snaps);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_create_manual_snapshot(
        &mut self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.rollback_busy.is_some() {
            return;
        }
        let path = PathBuf::from(&app.path);
        let bid = app.bundle_id.clone();
        let name = app.name.clone();
        let ver = app.version.clone();
        self.roadmap.rollback_busy = Some(t::snap_creating_busy(current_locale(), &name));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let bid_c = bid.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    let snap = create_apfs_snapshot(&path, &bid_c, &name, &ver)?;
                    let list = list_rollbacks_for_bundle(&bid_c);
                    Ok::<(RollbackSnapshot, Vec<RollbackSnapshot>), String>((snap, list))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.rollback_busy = None;
                let loc = current_locale();
                match res {
                    Ok((snap, list)) => {
                        view.roadmap.rollbacks.insert(bid, list);
                        view.push_history(
                            HistoryKind::Config,
                            t::snap_create_history_title(loc, &snap.app_name),
                            t::snap_create_history_detail(loc, &snap.version),
                            None,
                        );
                        view.set_toast(
                            t::snap_create_toast(loc, &snap.app_name, &snap.version),
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_restore_snapshot(
        &mut self,
        snap: RollbackSnapshot,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.rollback_busy.is_some() {
            return;
        }
        let bid = snap.bundle_id.clone();
        self.roadmap.rollback_busy = Some(t::snap_restoring_busy(
            current_locale(),
            &snap.app_name,
            &snap.version,
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let snap_c = snap.clone();
            let bid_c = bid.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    let msg = restore_rollback_snapshot(&snap_c)?;
                    let updated = list_rollbacks_for_bundle(&bid_c);
                    Ok::<_, String>((msg, updated))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.rollback_busy = None;
                let loc = current_locale();
                match res {
                    Ok((msg, updated)) => {
                        view.push_history(
                            HistoryKind::Update,
                            t::snap_restore_history_title(loc, &snap.app_name),
                            msg.clone(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.roadmap.rollbacks.insert(bid.clone(), updated);
                        view.trigger_scan(cx);
                    }
                    Err(e) => view.set_toast(t::snap_restore_err(loc, &e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_delete_snapshot(
        &mut self,
        snap: RollbackSnapshot,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.rollback_busy.is_some() {
            return;
        }
        let bid = snap.bundle_id.clone();
        let app_name = snap.app_name.clone();
        let ver = snap.version.clone();
        self.roadmap.rollback_busy = Some(t::snap_deleting_busy(current_locale(), &app_name, &ver));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let bid_c = bid.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    delete_rollback_snapshot(&snap)?;
                    Ok::<_, String>(list_rollbacks_for_bundle(&bid_c))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.rollback_busy = None;
                let loc = current_locale();
                match res {
                    Ok(list) => {
                        view.roadmap.rollbacks.insert(bid, list);
                        view.set_toast(t::snap_deleted_toast(loc, &app_name, &ver), cx);
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn copy_app_diagnostics_action(&mut self, app: &AppEntry, cx: &mut Context<Self>) {
        let loc = current_locale();
        let profile = self.roadmap.security_profiles.get(&app.bundle_id);
        let ext_count = count_extensions_for_app(&self.roadmap.extensions, &app.bundle_id);
        let md = format_app_diagnostics_markdown(app, profile, ext_count, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(t::diagnostics_copied_toast(loc, &app.name), cx),
            Err(e) => self.set_toast(t::diagnostics_copy_err_toast(loc, &e), cx),
        }
    }

    /// 渲染应用详情底部的「安全画像 / TCC 隐私排障 / APFS 版本快照回滚」增强区。
    pub(crate) fn render_app_detail_extra(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let bid = app.bundle_id.clone();
        let profile = self.roadmap.security_profiles.get(&bid).cloned();
        let loading_prof = self.roadmap.security_loading.contains(&bid);
        let snaps = self
            .roadmap
            .rollbacks
            .get(&bid)
            .cloned()
            .unwrap_or_default();
        let snaps_loaded = self.roadmap.rollbacks.contains_key(&bid);
        let app_name_tcc = app.name.clone();
        let bid_snap_refresh = bid.clone();
        let ext_count = count_extensions_for_app(&self.roadmap.extensions, &bid);
        let app_clone_1 = app.clone();
        let app_clone_diag = app.clone();
        let app_clone_2 = app.clone();
        let busy = self.roadmap.rollback_busy.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            // 1. 安全画像与 TCC 权限排障卡片
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(t::security_card_title(loc)),
                                    )
                                    .children((ext_count > 0).then(|| {
                                        badge(
                                            t::linked_extensions_badge(loc, ext_count),
                                            p.accent_soft,
                                            p.accent_text,
                                        )
                                    })),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id("btn-copy-app-diagnostics")
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .whitespace_nowrap()
                                            .hover(|s| {
                                                s.bg(p.surface_hover)
                                                    .border_color(p.accent)
                                                    .text_color(p.text)
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy_app_diagnostics_action(
                                                    &app_clone_diag,
                                                    cx,
                                                );
                                            }))
                                            .child(t::btn_copy_diagnostics(loc)),
                                    )
                                    .child(
                                        div()
                                            .id("btn-inspect-security-profile")
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .whitespace_nowrap()
                                            .hover(|s| s.bg(p.surface_hover))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_load_security_profile(
                                                    &app_clone_1,
                                                    cx,
                                                );
                                            }))
                                            .child(t::security_inspect_btn(
                                                loc,
                                                loading_prof,
                                                profile.is_some(),
                                            )),
                                    ),
                            ),
                    )
                    .children(profile.map(|prof| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .child(badge(
                                        prof.notarized_status,
                                        if prof.notarized_ok {
                                            p.success_soft
                                        } else {
                                            p.warning_soft
                                        },
                                        if prof.notarized_ok {
                                            p.success
                                        } else {
                                            p.warning
                                        },
                                    ))
                                    .children((!prof.team_id.is_empty()).then(|| {
                                        badge(
                                            format!("Team {}", prof.team_id),
                                            p.surface,
                                            p.text_muted,
                                        )
                                    }))
                                    .child(badge(
                                        if prof.hardened_runtime {
                                            "Hardened Runtime"
                                        } else {
                                            t::no_hardened_runtime(loc)
                                        },
                                        p.surface,
                                        if prof.hardened_runtime {
                                            p.success
                                        } else {
                                            p.text_subtle
                                        },
                                    ))
                                    .child(badge(
                                        if prof.sandboxed {
                                            "App Sandbox"
                                        } else {
                                            t::not_sandboxed(loc)
                                        },
                                        p.surface,
                                        p.text_muted,
                                    ))
                                    .children(prof.has_system_extension.then(|| {
                                        badge(
                                            t::has_system_extension(loc),
                                            p.warning_soft,
                                            p.warning,
                                        )
                                    })),
                            )
                            .children((!prof.sensitive_entitlements.is_empty()).then(|| {
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(t::entitlements_line(loc, &prof.sensitive_entitlements))
                            }))
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("btn-open-privacy-fda")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(10.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Err(e) = open_privacy_settings_pane("fda") {
                                            this.set_toast(e, cx);
                                        }
                                    }))
                                    .child(t::open_privacy_settings(loc)),
                            )
                            .children(
                                [
                                    (
                                        "tcc-acc",
                                        TccService::Accessibility,
                                        t::tcc_reset_accessibility(loc),
                                    ),
                                    (
                                        "tcc-scr",
                                        TccService::ScreenCapture,
                                        t::tcc_reset_screen(loc),
                                    ),
                                    ("tcc-all", TccService::All, t::tcc_reset_all(loc)),
                                ]
                                .into_iter()
                                .map(|(id, svc, label)| {
                                    let bid_c = bid.clone();
                                    let name_c = app_name_tcc.clone();
                                    div()
                                        .id(id)
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(10.0))
                                        .text_color(p.text_muted)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if svc == TccService::All {
                                                this.roadmap.pending_confirm =
                                                    Some(PendingRoadmapConfirm::ResetAllTcc {
                                                        app_name: name_c.clone(),
                                                        bundle_id: bid_c.clone(),
                                                    });
                                                cx.notify();
                                            } else {
                                                this.trigger_reset_tcc_async(
                                                    svc,
                                                    bid_c.clone(),
                                                    cx,
                                                );
                                            }
                                        }))
                                        .child(label)
                                }),
                            ),
                    ),
            )
            // 2. APFS CoW 更新前快照与一键回滚卡片
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(t::apfs_card_title(loc, snaps.len())),
                                    )
                                    .child(
                                        div().text_size(px(10.0)).text_color(p.text_subtle).child(
                                            busy.unwrap_or_else(|| t::apfs_card_subtitle(loc)),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id("btn-refresh-apfs-snaps")
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_refresh_rollbacks_for_bundle(
                                                    bid_snap_refresh.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child(t::apfs_refresh_btn(loc, snaps_loaded)),
                                    )
                                    .child(
                                        div()
                                            .id("btn-create-apfs-snap")
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_create_manual_snapshot(
                                                    &app_clone_2,
                                                    cx,
                                                );
                                            }))
                                            .child(t::apfs_create_btn(loc)),
                                    ),
                            ),
                    )
                    .children(snaps.into_iter().enumerate().map(|(i, snap)| {
                        let snap_r = snap.clone();
                        let snap_d = snap.clone();
                        div()
                            .id(("snap-row", i))
                            .px(px(9.0))
                            .py(px(6.0))
                            .rounded(px(7.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(badge(
                                        format!("v{}", snap.version),
                                        p.accent_soft,
                                        p.accent_text,
                                    ))
                                    .child(
                                        div().text_size(px(11.0)).text_color(p.text_muted).child(
                                            format!(
                                                "{} · {}",
                                                snap.created_label,
                                                format_size(snap.size_bytes)
                                            ),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id(("btn-snap-restore", i))
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(p.warning_soft)
                                            .text_size(px(11.0))
                                            .text_color(p.warning)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_restore_snapshot(snap_r.clone(), cx);
                                            }))
                                            .child(t::apfs_restore_btn(loc)),
                                    )
                                    .child(
                                        div()
                                            .id(("btn-snap-del", i))
                                            .cursor_pointer()
                                            .px(px(7.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(p.surface_elevated)
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_delete_snapshot(snap_d.clone(), cx);
                                            }))
                                            .child(t::apfs_delete_btn(loc)),
                                    ),
                            )
                    })),
            )
            .child(self.render_app_ecosystem_card(app, cx))
            .child(self.render_bundle_anatomy_card(app, cx))
            .child(self.render_app_capabilities_card(app, cx))
    }
}
