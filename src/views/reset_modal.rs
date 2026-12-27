use appcycle_core::process::quit_app;
use appcycle_core::slimmer::{audit_app_signature, slim_universal_app};
use appcycle_core::trash::remove_item;
use appcycle_core::{AppEntry, Arch, HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use std::path::PathBuf;

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, modals as tm};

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
        self.clear_all_search_focus();
        self.confirm_modal = Some(crate::views::snapshot_prompt::NativeConfirmModal {
            req_id: 0,
            title: tm::slim_confirm_title(loc, &slim_name),
            badge_label: tm::slim_confirm_badge(loc),
            detail: tm::slim_confirm_detail(loc, &slim_name),
            confirm_label: tm::slim_confirm_btn(loc),
            danger: true,
            action: crate::views::snapshot_prompt::ConfirmModalAction::UniversalSlim {
                app_id,
                slim_path,
                slim_name,
            },
            done_tx: None,
        });
        cx.notify();
    }

    pub(crate) fn execute_universal_slim_confirmed(
        &mut self,
        app_id: usize,
        slim_path: String,
        slim_name: String,
        cx: &mut Context<Self>,
    ) {
        self.set_toast(tm::slim_running_toast(current_locale(), &slim_name), cx);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { slim_universal_app(&slim_path) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(freed) => {
                        if let Some(a) = view.apps.iter_mut().find(|a| a.id == app_id) {
                            a.arch = Arch::Arm64;
                            a.binary_size_bytes = a.binary_size_bytes.saturating_sub(freed);
                        }
                        view.reclaimed_total_bytes += freed;
                        let freed_str = format_size(freed);
                        view.push_history(
                            HistoryKind::Clean,
                            tm::slim_history_title(loc, &slim_name),
                            tm::slim_history_detail(loc),
                            Some(format!("-{}", freed_str)),
                        );
                        view.set_toast(tm::slim_done_toast(loc, &slim_name, &freed_str), cx);
                    }
                    Err(err) => {
                        view.set_toast(tm::slim_failed_toast(loc, &err), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn confirm_reset_app(&mut self, app_id: usize, cx: &mut Context<Self>) {
        self.reset_confirm_app_id = None;
        let Some(idx) = self.apps.iter().position(|a| a.id == app_id) else {
            return;
        };
        let app_name = self.apps[idx].name.clone();
        let bundle_id = self.apps[idx].bundle_id.clone();
        let running = self.apps[idx].running;
        if running {
            let _ = quit_app(&bundle_id, &app_name);
            std::thread::sleep(std::time::Duration::from_millis(250));
            self.apps[idx].running = false;
        }
        let use_trash = self.settings.use_trash;
        let mut freed = 0u64;
        let mut removed = 0usize;
        let mut kept = Vec::new();
        for res in std::mem::take(&mut self.apps[idx].residuals) {
            if !res.shared_with.is_empty()
                || !appcycle_core::cleanup::is_safe_residual_target(&res.path)
            {
                kept.push(res);
                continue;
            }
            if remove_item(&res.path, use_trash).is_ok() {
                freed += res.size_bytes;
                removed += 1;
            } else {
                kept.push(res);
            }
        }
        self.apps[idx].residuals = kept;
        self.reclaimed_total_bytes += freed;
        let loc = current_locale();
        let freed_str = format_size(freed);
        self.push_history(
            HistoryKind::Clean,
            tm::reset_history_title(loc, &app_name),
            tm::reset_history_detail(loc, use_trash, removed),
            Some(format!("-{}", freed_str)),
        );
        self.set_toast(
            tm::reset_done_toast(loc, use_trash, &app_name, removed, &freed_str),
            cx,
        );
    }

    pub(crate) fn render_reset_modal(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let app_id = app.id;
        let non_shared: Vec<_> = app
            .residuals
            .iter()
            .filter(|r| r.shared_with.is_empty())
            .collect();
        let non_shared_bytes: u64 = non_shared.iter().map(|r| r.size_bytes).sum();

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
            .on_click(cx.listener(|this, _, _, cx| {
                this.reset_confirm_app_id = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("reset-modal-card")
                    .occlude()
                    .w(px(440.0))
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
                        tm::reset_modal_desc(
                            loc,
                            self.settings.use_trash,
                            &app.name,
                            non_shared.len(),
                            &format_size(non_shared_bytes),
                        ),
                    ))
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
                            .child(
                                div()
                                    .id("reset-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reset_confirm_app_id = None;
                                        cx.notify();
                                    }))
                                    .child(tm::btn_cancel(loc)),
                            )
                            .child(
                                div()
                                    .id("reset-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if self.settings.use_trash {
                                        p.warning
                                    } else {
                                        p.danger
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.confirm_reset_app(app_id, cx);
                                    }))
                                    .child(tm::reset_confirm_btn(loc, self.settings.use_trash)),
                            ),
                    ),
            )
    }
}
