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

impl AppCycleView {
    pub(crate) fn render_web_app_url_banner(
        &self,
        url: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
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
                    Ok(()) => this.set_toast(format!("已在浏览器打开：{}", url_click), cx),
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
                    .child(format!("绑定网址：{}", url)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.accent_text)
                    .child("打开 ↗"),
            )
    }

    pub(crate) fn run_signature_audit(
        &mut self,
        path_clone: String,
        name_clone: String,
        cx: &mut Context<Self>,
    ) {
        self.set_toast(format!("正在体检 {} 的签名与公证…", name_clone), cx);
        let p_buf = PathBuf::from(&path_clone);
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { audit_app_signature(&p_buf) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.set_toast(format!("{}：{}", name_clone, report), cx);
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
        let escaped_name = appcycle_core::fs_utils::escape_applescript_string(&slim_name);
        let script = format!(
            "display dialog \"瘦身「{}」会剥离 x86_64 分片，并使用本地 Ad-hoc 签名重签。这会丢失原厂 Developer ID 签名、Apple 公证以及部分 Entitlements，可能导致应用无法打开或 iCloud/钥匙串权限失效。确认仍要继续吗？\" with title \"AppCycle 瘦身风险提示\" buttons {{\"取消\", \"仍要瘦身\"}} default button \"取消\" with icon caution",
            escaped_name
        );
        self.set_toast(format!("请先确认「{}」的瘦身风险提示…", slim_name), cx);
        cx.spawn(async move |this, cx| {
            let confirmed = cx
                .background_executor()
                .spawn(async move {
                    let out = std::process::Command::new("/usr/bin/osascript")
                        .arg("-e")
                        .arg(&script)
                        .output();
                    match out {
                        Ok(o) if o.status.success() => {
                            String::from_utf8_lossy(&o.stdout).contains("仍要瘦身")
                        }
                        _ => false,
                    }
                })
                .await;
            if !confirmed {
                let _ = this.update(cx, |view, cx| {
                    view.set_toast(format!("已取消瘦身 {}", slim_name), cx);
                });
                return;
            }
            let _ = this.update(cx, |view, cx| {
                view.set_toast(format!("正在瘦身 {}（剥离 x86_64 分片）…", slim_name), cx);
            });
            let res = cx
                .background_executor()
                .spawn(async move { slim_universal_app(&slim_path) })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(freed) => {
                    if let Some(a) = view.apps.iter_mut().find(|a| a.id == app_id) {
                        a.arch = Arch::Arm64;
                        a.binary_size_bytes = a.binary_size_bytes.saturating_sub(freed);
                    }
                    view.reclaimed_total_bytes += freed;
                    view.push_history(
                        HistoryKind::Clean,
                        format!("瘦身 {}", slim_name),
                        "剥离 Universal 中的 x86_64 分片（已重签 Ad-hoc）".into(),
                        Some(format!("-{}", format_size(freed))),
                    );
                    view.set_toast(
                        format!(
                            "{} 瘦身完成，释放 {}（已重签 Ad-hoc）",
                            slim_name,
                            format_size(freed)
                        ),
                        cx,
                    );
                }
                Err(err) => {
                    view.set_toast(format!("瘦身失败：{}", err), cx);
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
        let mode_label = if use_trash {
            "已移入废纸篓"
        } else {
            "已永久删除"
        };
        self.push_history(
            HistoryKind::Clean,
            format!("重置应用 {}", app_name),
            format!("保留本体 · {} {} 项关联配置与缓存", mode_label, removed),
            Some(format!("-{}", format_size(freed))),
        );
        self.set_toast(
            format!(
                "已重置 {}（保留本体），{} {} 项（{}）",
                app_name,
                mode_label,
                removed,
                format_size(freed)
            ),
            cx,
        );
    }

    pub(crate) fn render_reset_modal(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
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
                            .child(format!("重置「{}」为初始状态？", app.name)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(format!(
                                "将保留 {} 本体，{}{} 项非共享配置与缓存（预计释放 {}）。共享数据目录会自动跳过以防影响其他应用。",
                                app.name,
                                if self.settings.use_trash {
                                    "移入废纸篓 "
                                } else {
                                    "永久删除 "
                                },
                                non_shared.len(),
                                format_size(non_shared_bytes)
                            )),
                    )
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
                            .child(if self.settings.use_trash {
                                "所有配置与缓存将移入废纸篓，需要时可随时还原。"
                            } else {
                                "当前已关闭废纸篓保护：重置将直接永久删除配置与缓存，无法还原！"
                            }),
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
                                    .child("取消"),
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
                                    .child(if self.settings.use_trash {
                                        "确认重置"
                                    } else {
                                        "确认永久重置"
                                    }),
                            ),
                    ),
            )
    }
}
