mod selective;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::residuals::reset::{
    execute_selective_reset, select_reset_targets, summarize_reset_categories,
};
use appcycle_core::slimmer::{
    SlimEstimate, audit_app_signature, estimate_universal_slim, slim_universal_app,
};
use appcycle_core::{AppEntry, Arch, HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, modals as tm, pick_for};
use crate::views::roadmap_state::ResetModalUiState;
use crate::views::snapshot_prompt::{
    ConfirmModalAction, NativeConfirmModal, SlimTarget, next_confirm_request_id,
};
use selective::{
    effective_reset_state, render_backup_toggle, render_category_row, render_preset_pills,
    reset_backup_failed_toast, reset_busy_btn, reset_done_with_backup_toast, reset_failed_toast,
    reset_history_detail_with_backup, reset_modal_summary_desc, reset_no_items_hint,
    selected_totals, should_disable_reset_confirm,
};

fn should_disable_slim_confirm(estimate: Result<&SlimEstimate, &str>) -> bool {
    !matches!(
        estimate,
        Ok(est) if est.blocked_reason.is_none() && est.binary_count > 0
    )
}

impl NativeConfirmModal {
    pub(super) fn for_slim(target: SlimTarget) -> Self {
        let loc = current_locale();
        Self {
            req_id: next_confirm_request_id(),
            title: tm::slim_confirm_title(loc, &target.name),
            badge_label: tm::slim_confirm_badge(loc),
            detail: format_slim_estimate_detail(loc, &target.name, None),
            confirm_label: tm::slim_confirm_btn(loc),
            danger: true,
            confirm_disabled: true,
            action: ConfirmModalAction::UniversalSlim(target),
            done_tx: None,
        }
    }

    pub(super) fn apply_slim_estimate(
        &mut self,
        request: u64,
        estimate: Result<&SlimEstimate, &str>,
    ) -> bool {
        // 同一应用关闭再打开也属于不同请求，不能让旧任务启用新弹窗的确认按钮。
        if self.req_id != request {
            return false;
        }
        let ConfirmModalAction::UniversalSlim(target) = &self.action else {
            return false;
        };
        self.detail = format_slim_estimate_detail(current_locale(), &target.name, Some(estimate));
        self.confirm_disabled = should_disable_slim_confirm(estimate);
        true
    }
}

fn slim_target_changed(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "应用已变化，请重新预估",
        "App changed. Estimate again.",
    )
}

fn format_slim_estimate_detail(
    loc: Locale,
    slim_name: &str,
    estimate: Option<Result<&SlimEstimate, &str>>,
) -> String {
    let base = tm::slim_confirm_detail(loc, slim_name);
    let status_line = match estimate {
        None => pick_for(loc, "正在估算可释放空间…", "Estimating reclaimable space…").to_string(),
        Some(Ok(est)) => {
            if let Some(reason) = est.blocked_reason.as_deref() {
                match loc {
                    Locale::ZhHans => format!("前置检查未通过：{}", reason),
                    Locale::En => format!("Pre-check blocked: {}", reason),
                }
            } else if est.binary_count == 0 {
                pick_for(
                    loc,
                    "未检测到可瘦身的 Universal (arm64 + x86_64) 二进制。",
                    "No Universal (arm64 + x86_64) binaries detected to thin.",
                )
                .to_string()
            } else {
                let reclaim = format_size(est.estimated_reclaim_bytes);
                let total = format_size(est.total_universal_bytes);
                match loc {
                    Locale::ZhHans => format!(
                        "检测到 {} 个 Universal 二进制（共 {}），预计可释放 {}",
                        est.binary_count, total, reclaim
                    ),
                    Locale::En => {
                        let noun = if est.binary_count == 1 {
                            "binary"
                        } else {
                            "binaries"
                        };
                        format!(
                            "Detected {} Universal {} ({} total), estimated savings: {}",
                            est.binary_count, noun, total, reclaim
                        )
                    }
                }
            }
        }
        Some(Err(err)) => match loc {
            Locale::ZhHans => format!("空间预估失败：{}", err),
            Locale::En => format!("Space estimation failed: {}", err),
        },
    };
    format!("{}\n\n{}", base, status_line)
}

impl AppCycleView {
    pub(crate) fn render_web_app_url_banner(
        &self,
        url: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let url_click = url.clone();
        div()
            .id("btn-open-webapp-url")
            .cursor_pointer()
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(p.accent_soft)
            .border_1()
            .border_color(p.accent)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                match appcycle_core::update_verify::open_https_url(&url_click) {
                    Ok(()) => {
                        this.set_toast(tm::webapp_opened_toast(current_locale(), &url_click), cx)
                    }
                    Err(e) => this.set_toast(e, cx),
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(11.0))
                    .text_color(p.accent_text)
                    .overflow_hidden()
                    .child(tm::webapp_bound_url(loc, &url)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.accent_text)
                    .child(tm::webapp_open_btn(loc)),
            )
    }

    pub(crate) fn run_signature_audit(
        &mut self,
        path_clone: String,
        name_clone: String,
        cx: &mut Context<Self>,
    ) {
        self.set_toast(
            tm::sign_audit_running_toast(current_locale(), &name_clone),
            cx,
        );
        let p_buf = PathBuf::from(&path_clone);
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { audit_app_signature(&p_buf) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.set_toast(
                    tm::sign_audit_result_toast(current_locale(), &name_clone, &report),
                    cx,
                );
            });
        })
        .detach();
    }

    pub(crate) fn run_universal_slim(
        &mut self,
        app_id: usize,
        slim_path: String,
        slim_name: String,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        if self.confirm_modal.is_some() || self.sudo_modal.is_some() {
            self.set_toast(tm::finish_active_modal_toast(loc), cx);
            return;
        }
        let Some(app) = self
            .apps
            .iter()
            .find(|a| a.id == app_id && a.path == slim_path && a.name == slim_name)
        else {
            self.set_toast(slim_target_changed(loc), cx);
            return;
        };
        let modal = NativeConfirmModal::for_slim(SlimTarget::from_app(app));
        let request = modal.req_id;
        self.clear_all_search_focus();
        self.confirm_modal = Some(modal);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let estimate_res = cx
                .background_executor()
                .spawn(async move { estimate_universal_slim(&slim_path) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let estimate = estimate_res.as_ref().map_err(String::as_str);
                if let Some(modal) = view.confirm_modal.as_mut()
                    && modal.apply_slim_estimate(request, estimate)
                {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_universal_slim_confirmed(
        &mut self,
        target: SlimTarget,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        let eligible = self.apps.iter().any(|app| {
            target.matches(app)
                && app.arch == Arch::Universal
                && !app.protected
                && !app.is_web_app()
        });
        if !eligible {
            self.set_toast(slim_target_changed(loc), cx);
            return;
        }
        self.set_toast(tm::slim_running_toast(loc, &target.name), cx);
        let slim_path = target.path.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { slim_universal_app(&slim_path) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(freed) => {
                        if let Some(a) = view.apps.iter_mut().find(|a| target.matches(a))
                            && a.arch == Arch::Universal
                        {
                            a.arch = Arch::Arm64;
                            a.binary_size_bytes = a.binary_size_bytes.saturating_sub(freed);
                        }
                        view.reclaimed_total_bytes =
                            view.reclaimed_total_bytes.saturating_add(freed);
                        let freed_str = format_size(freed);
                        view.push_history(
                            HistoryKind::Clean,
                            tm::slim_history_title(loc, &target.name),
                            tm::slim_history_detail(loc),
                            Some(format!("-{}", freed_str)),
                        );
                        view.set_toast(tm::slim_done_toast(loc, &target.name, &freed_str), cx);
                    }
                    Err(err) => {
                        view.set_toast(tm::slim_failed_toast(loc, &err), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn ensure_reset_modal_state(&mut self, app_id: usize) {
        if self.roadmap.reset_modal.app_id == Some(app_id) {
            return;
        }
        if let Some(app) = self.apps.iter().find(|a| a.id == app_id) {
            self.roadmap.reset_modal = selective::init_reset_modal_state(app_id, &app.residuals);
        }
    }

    pub(crate) fn confirm_reset_app(&mut self, app_id: usize, cx: &mut Context<Self>) {
        self.ensure_reset_modal_state(app_id);
        if self.roadmap.reset_modal.busy {
            return;
        }
        let Some(idx) = self.apps.iter().position(|a| a.id == app_id) else {
            self.reset_confirm_app_id = None;
            self.roadmap.reset_modal = ResetModalUiState::default();
            return;
        };
        let selected_cats: Vec<_> = self
            .roadmap
            .reset_modal
            .selected_categories
            .iter()
            .copied()
            .collect();
        let targets = select_reset_targets(&self.apps[idx].residuals, &selected_cats);
        if targets.is_empty() {
            return;
        }

        let app_name = self.apps[idx].name.clone();
        let app_name_bg = app_name.clone();
        let bundle_id = self.apps[idx].bundle_id.clone();
        let running = self.apps[idx].running;
        let use_trash = self.settings.use_trash;
        let backup_before_reset = self.roadmap.reset_modal.backup_before_reset;
        self.roadmap.reset_modal.busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    execute_selective_reset(
                        &app_name_bg,
                        &bundle_id,
                        running,
                        &targets,
                        use_trash,
                        backup_before_reset,
                    )
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.reset_modal = ResetModalUiState::default();
                view.reset_confirm_app_id = None;
                let loc = current_locale();

                if let Some(err) = outcome.backup_error.as_deref() {
                    view.set_toast(reset_backup_failed_toast(loc, &app_name, err), cx);
                    return;
                }

                if let Some(pos) = view.apps.iter().position(|a| a.id == app_id) {
                    if outcome.quit_attempted {
                        view.apps[pos].running = false;
                    }
                    if !outcome.removed_paths.is_empty() {
                        let removed_set: HashSet<&str> =
                            outcome.removed_paths.iter().map(String::as_str).collect();
                        view.apps[pos]
                            .residuals
                            .retain(|r| !removed_set.contains(r.path.as_str()));
                    }
                }

                if outcome.removed_count == 0 && outcome.failed_count > 0 {
                    let err = outcome.last_error.as_deref().unwrap_or("unknown");
                    view.set_toast(reset_failed_toast(loc, &app_name, err), cx);
                    return;
                }

                view.reclaimed_total_bytes = view
                    .reclaimed_total_bytes
                    .saturating_add(outcome.freed_bytes);
                let freed_str = format_size(outcome.freed_bytes);
                let backup_short = outcome
                    .backup
                    .as_ref()
                    .map(|b| shorten_home(Path::new(&b.backup_dir)));
                let backup_ref = backup_short.as_deref();

                view.push_history(
                    HistoryKind::Clean,
                    tm::reset_history_title(loc, &app_name),
                    reset_history_detail_with_backup(
                        loc,
                        use_trash,
                        outcome.removed_count,
                        backup_ref,
                    ),
                    Some(format!("-{}", freed_str)),
                );
                view.set_toast(
                    reset_done_with_backup_toast(
                        loc,
                        use_trash,
                        &app_name,
                        outcome.removed_count,
                        &freed_str,
                        backup_ref,
                    ),
                    cx,
                );
            });
        })
        .detach();
    }

    pub(crate) fn render_reset_modal(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let app_id = app.id;
        let summaries = summarize_reset_categories(&app.residuals);
        let state = effective_reset_state(&self.roadmap.reset_modal, app_id, &app.residuals);
        let (sel_count, sel_bytes) = selected_totals(&summaries, &state.selected_categories);
        let confirm_disabled =
            should_disable_reset_confirm(&summaries, &state.selected_categories, state.busy);
        let busy = state.busy;
        let selective_section = if !summaries.is_empty() {
            let mut cat_rows = Vec::with_capacity(summaries.len());
            for summary in &summaries {
                let checked = state.selected_categories.contains(&summary.category);
                cat_rows.push(render_category_row(
                    app_id, summary, checked, busy, p, loc, cx,
                ));
            }
            Some((
                render_preset_pills(app_id, &summaries, &state, p, loc, cx),
                div().flex().flex_col().gap(px(6.0)).children(cat_rows),
                render_backup_toggle(app_id, state.backup_before_reset, busy, p, loc, cx),
            ))
        } else {
            None
        };

        div()
            .id("reset-modal-backdrop")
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
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.roadmap.reset_modal.busy {
                    return;
                }
                this.reset_confirm_app_id = None;
                this.roadmap.reset_modal = ResetModalUiState::default();
                cx.notify();
            }))
            .child(
                div()
                    .id("reset-modal-card")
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
                            .child(tm::reset_modal_title(loc, &app.name)),
                    )
                    .child(div().text_size(px(12.0)).text_color(p.text_muted).child(
                        reset_modal_summary_desc(
                            loc,
                            self.settings.use_trash,
                            &app.name,
                            sel_count,
                            &format_size(sel_bytes),
                        ),
                    ))
                    .when_some(selective_section, |d, (presets, cats, backup)| {
                        d.child(presets).child(cats).child(backup)
                    })
                    .when(summaries.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(10.0))
                                .rounded(px(9.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(11.5))
                                .text_color(p.text_muted)
                                .child(reset_no_items_hint(loc)),
                        )
                    })
                    .child(
                        div()
                            .p(px(9.0))
                            .rounded(px(8.0))
                            .bg(if self.settings.use_trash {
                                p.surface_elevated
                            } else {
                                p.danger_soft
                            })
                            .border_1()
                            .border_color(if self.settings.use_trash {
                                p.border
                            } else {
                                p.danger
                            })
                            .text_size(px(11.0))
                            .text_color(if self.settings.use_trash {
                                p.text_subtle
                            } else {
                                p.danger
                            })
                            .child(tm::reset_modal_notice(loc, self.settings.use_trash)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child({
                                let mut cancel = div()
                                    .id("reset-cancel")
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(if busy { p.text_subtle } else { p.text })
                                    .child(tm::btn_cancel(loc));
                                if !busy {
                                    cancel = cancel.cursor_pointer().on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.reset_confirm_app_id = None;
                                            this.roadmap.reset_modal = ResetModalUiState::default();
                                            cx.notify();
                                        },
                                    ));
                                }
                                cancel
                            })
                            .child({
                                let btn_label = if busy {
                                    reset_busy_btn(loc)
                                } else {
                                    tm::reset_confirm_btn(loc, self.settings.use_trash)
                                };
                                let (btn_bg, btn_fg) = if confirm_disabled {
                                    (p.track, p.text_subtle)
                                } else if self.settings.use_trash {
                                    (p.warning, rgb(0xffffff))
                                } else {
                                    (p.danger, rgb(0xffffff))
                                };
                                let mut confirm = div()
                                    .id("reset-confirm")
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(btn_bg)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(btn_fg)
                                    .child(btn_label);
                                if !confirm_disabled {
                                    confirm = confirm.cursor_pointer().on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.confirm_reset_app(app_id, cx);
                                        },
                                    ));
                                }
                                confirm
                            }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_slim_estimate_detail_in_both_locales() {
        let pending_zh = format_slim_estimate_detail(Locale::ZhHans, "Demo", None);
        assert!(pending_zh.contains("正在估算可释放空间…"));
        let pending_en = format_slim_estimate_detail(Locale::En, "Demo", None);
        assert!(pending_en.contains("Estimating reclaimable space…"));

        let est_one = SlimEstimate {
            binary_count: 1,
            total_universal_bytes: 200 * 1024 * 1024,
            estimated_reclaim_bytes: 100 * 1024 * 1024,
            blocked_reason: None,
        };
        let en_one = format_slim_estimate_detail(Locale::En, "Demo", Some(Ok(&est_one)));
        assert!(en_one.contains("Detected 1 Universal binary"));
        assert!(en_one.contains("estimated savings:"));

        let est_many = SlimEstimate {
            binary_count: 14,
            total_universal_bytes: 500 * 1024 * 1024,
            estimated_reclaim_bytes: 248 * 1024 * 1024,
            blocked_reason: None,
        };
        let zh_many = format_slim_estimate_detail(Locale::ZhHans, "Demo", Some(Ok(&est_many)));
        assert!(zh_many.contains("检测到 14 个 Universal 二进制"));
        assert!(zh_many.contains("预计可释放"));
        let en_many = format_slim_estimate_detail(Locale::En, "Demo", Some(Ok(&est_many)));
        assert!(en_many.contains("Detected 14 Universal binaries"));

        let empty = SlimEstimate {
            binary_count: 0,
            total_universal_bytes: 0,
            estimated_reclaim_bytes: 0,
            blocked_reason: None,
        };
        assert!(
            format_slim_estimate_detail(Locale::ZhHans, "Demo", Some(Ok(&empty)))
                .contains("未检测到可瘦身")
        );
        assert!(
            format_slim_estimate_detail(Locale::En, "Demo", Some(Ok(&empty)))
                .contains("No Universal")
        );

        let blocked = SlimEstimate {
            binary_count: 0,
            total_universal_bytes: 0,
            estimated_reclaim_bytes: 0,
            blocked_reason: Some("MAS blocked".to_string()),
        };
        assert!(
            format_slim_estimate_detail(Locale::ZhHans, "Demo", Some(Ok(&blocked)))
                .contains("前置检查未通过：MAS blocked")
        );
        assert!(
            format_slim_estimate_detail(Locale::En, "Demo", Some(Ok(&blocked)))
                .contains("Pre-check blocked: MAS blocked")
        );

        assert!(
            format_slim_estimate_detail(Locale::ZhHans, "Demo", Some(Err("boom")))
                .contains("空间预估失败：boom")
        );
        assert!(
            format_slim_estimate_detail(Locale::En, "Demo", Some(Err("boom")))
                .contains("Space estimation failed: boom")
        );
    }

    #[test]
    fn slim_confirm_requires_a_successful_unblocked_estimate() {
        let blocked = SlimEstimate {
            binary_count: 2,
            total_universal_bytes: 200,
            estimated_reclaim_bytes: 100,
            blocked_reason: Some("MAS blocked".to_string()),
        };
        assert!(should_disable_slim_confirm(Ok(&blocked)));

        let zero = SlimEstimate {
            binary_count: 0,
            total_universal_bytes: 0,
            estimated_reclaim_bytes: 0,
            blocked_reason: None,
        };
        assert!(should_disable_slim_confirm(Ok(&zero)));

        let ready = SlimEstimate {
            binary_count: 3,
            total_universal_bytes: 300,
            estimated_reclaim_bytes: 150,
            blocked_reason: None,
        };
        assert!(!should_disable_slim_confirm(Ok(&ready)));
        assert!(should_disable_slim_confirm(Err("estimate failed")));

        let mut modal = NativeConfirmModal {
            req_id: next_confirm_request_id(),
            title: String::new(),
            badge_label: "",
            detail: "pending".into(),
            confirm_label: String::new(),
            danger: true,
            confirm_disabled: true,
            action: ConfirmModalAction::SyncReply(None),
            done_tx: None,
        };
        let request = modal.req_id;
        assert!(!modal.apply_slim_estimate(request, Ok(&ready)));
        assert_eq!(modal.detail, "pending");
        assert!(modal.confirm_disabled);
    }
}
