use appcycle_core::process::{copy_to_clipboard, quit_app};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{AppEntry, Arch, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, UninstallModal};
use crate::ui::{app_icon, badge, card, checkbox, divider_h};
use crate::views::meta_tile;

impl AppCycleView {
    pub(crate) fn render_app_detail(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let (data_bytes, cache_bytes) = (app.data_size_bytes(), app.cache_size_bytes());
        let binary_ratio = app.binary_size_bytes as f32 / app.total_size_bytes().max(1) as f32;
        let selected_res_bytes = app.selected_residual_bytes();
        let selected_res_count = app.residuals.iter().filter(|r| r.selected).count();
        let (app_id, binary_bytes) = (app.id, app.binary_size_bytes);
        let (app_name, app_path, bundle_id) =
            (app.name.clone(), app.path.clone(), app.bundle_id.clone());

        card(p)
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .id("app-detail-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .p(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.0))
                                    .child(app_icon(
                                        app.icon_png_path.clone(),
                                        app.icon_text.clone(),
                                        app.icon_color,
                                        52.0,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(18.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(app.name.clone()),
                                                    )
                                                    .when(app.running, |d| {
                                                        d.child(badge(
                                                            "运行中",
                                                            p.success_soft,
                                                            p.success,
                                                        ))
                                                    })
                                                    .when(
                                                        self.settings.is_app_ignored(&app.bundle_id)
                                                            || app
                                                                .new_version
                                                                .as_deref()
                                                                .is_some_and(|nv| {
                                                                    self.settings.is_update_ignored(
                                                                        &app.bundle_id,
                                                                        nv,
                                                                    )
                                                                }),
                                                        |d| {
                                                            let bid = app.bundle_id.clone();
                                                            let nm = app.name.clone();
                                                            d.child(
                                                                div()
                                                                    .id("btn-unignore-detail")
                                                                    .cursor_pointer()
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.settings
                                                                                .unignore_key(&bid);
                                                                            this.save_settings(cx);
                                                                            this.set_toast(
                                                                                format!(
                                                                                    "已恢复 {} 的更新提醒",
                                                                                    nm
                                                                                ),
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ))
                                                                    .child(badge(
                                                                        "已忽略更新 · 点此恢复",
                                                                        p.track,
                                                                        p.text_muted,
                                                                    )),
                                                            )
                                                        },
                                                    )
                                                    .when(app.protected, |d| {
                                                        d.child(badge(
                                                            "系统保护",
                                                            p.warning_soft,
                                                            p.warning,
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(p.text_muted)
                                                    .child(format!(
                                                        "版本 {}{}",
                                                        app.version,
                                                        app.new_version
                                                            .as_ref()
                                                            .map(|v| format!(
                                                                "  →  有新版本 {}",
                                                                v
                                                            ))
                                                            .unwrap_or_default()
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("copy-bundle-id")
                                                    .cursor_pointer()
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_subtle)
                                                    .hover(|s| s.text_color(p.accent_text))
                                                    .on_click(cx.listener({
                                                        let bid = app.bundle_id.clone();
                                                        move |this, _, _, cx| {
                                                            match copy_to_clipboard(&bid) {
                                                                Ok(()) => this.set_toast(
                                                                    format!("已复制 Bundle ID：{}", bid),
                                                                    cx,
                                                                ),
                                                                Err(e) => this.set_toast(e, cx),
                                                            }
                                                        }
                                                    }))
                                                    .child(format!("{}  ⧉", app.bundle_id)),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(22.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(format_size(app.total_size_bytes())),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(format!("最近活动：{}", app.last_opened_label)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .grid()
                            .grid_cols(2)
                            .gap(px(8.0))
                            .child(meta_tile("安装来源", app.source_label().to_string(), p))
                            .child(meta_tile(
                                "芯片架构",
                                if app.arch == Arch::Universal && !app.is_web_app() {
                                    "Universal（含双架构，可评估瘦身）".into()
                                } else {
                                    app.arch_label().to_string()
                                },
                                p,
                            ))
                            .child(meta_tile(
                                "更新通道",
                                if app.is_web_app() {
                                    "随网站实时更新".into()
                                } else if app.sparkle_feed.is_some() {
                                    "Sparkle 自动更新源已检测".into()
                                } else {
                                    app.signed_by.clone()
                                },
                                p,
                            ))
                            .child(meta_tile("安装位置", app.path.clone(), p)),
                    )
                    .when_some(app.web_app_url.clone(), |d, url| {
                        d.child(self.render_web_app_url_banner(url, cx))
                    })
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
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child("空间构成"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(12.0))
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "本体 {}",
                                                format_size(app.binary_size_bytes)
                                            ))
                                            .child(format!(
                                                "关联数据 {}",
                                                format_size(data_bytes)
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(8.0))
                                    .rounded_full()
                                    .bg(p.warning)
                                    .overflow_hidden()
                                    .flex()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(gpui::relative(binary_ratio.clamp(0.05, 0.98)))
                                            .bg(p.accent),
                                    ),
                            ),
                    )
                    .when(
                        {
                            let my_key = app.suite_key();
                            self.apps
                                .iter()
                                .any(|other| other.id != app.id && other.suite_key() == my_key)
                        },
                        |d| {
                            let my_key = app.suite_key();
                            let siblings: Vec<&AppEntry> = self
                                .apps
                                .iter()
                                .filter(|other| other.id != app.id && other.suite_key() == my_key)
                                .collect();
                            d.child(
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
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(format!(
                                                "同系列应用（{} 款关联）",
                                                siblings.len()
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(8.0))
                                            .children(siblings.into_iter().map(|sib| {
                                                let sib_id = sib.id;
                                                let role = sib.companion_role();
                                                div()
                                                    .id(("sibling-app", sib_id))
                                                    .cursor_pointer()
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .rounded(px(8.0))
                                                    .bg(p.surface)
                                                    .border_1()
                                                    .border_color(p.border)
                                                    .hover(|s| s.border_color(p.accent))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.focus_app_in_list(sib_id, false, cx);
                                                    }))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(app_icon(
                                                        sib.icon_png_path.clone(),
                                                        sib.icon_text.clone(),
                                                        sib.icon_color,
                                                        20.0,
                                                    ))
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .text_color(p.text)
                                                            .child(sib.name.clone()),
                                                    )
                                                    .when_some(role, |dd, r| {
                                                        dd.child(badge(
                                                            r,
                                                            p.accent_soft,
                                                            p.accent_text,
                                                        ))
                                                    })
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .child(format_size(
                                                                sib.total_size_bytes(),
                                                            )),
                                                    )
                                            })),
                                    ),
                            )
                        },
                    )
                    .child(
                        div()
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
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(format!(
                                                "关联文件与缓存 ({})",
                                                app.residuals.len()
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(format!(
                                                "已勾选 {} 项 · {}",
                                                selected_res_count,
                                                format_size(selected_res_bytes)
                                            )),
                                    ),
                            )
                            .when(app.residuals.is_empty(), |d| {
                                d.child(
                                    div()
                                        .p(px(14.0))
                                        .rounded(px(9.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(12.0))
                                        .text_color(p.text_subtle)
                                        .child("未检测到关联残留文件"),
                                )
                            })
                            .children(app.residuals.iter().map(|res| {
                                let res_id = res.id;
                                div()
                                    .id(("res-row", res_id))
                                    .cursor_pointer()
                                    .px(px(11.0))
                                    .py(px(9.0))
                                    .rounded(px(9.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(if res.selected {
                                        p.border_strong
                                    } else {
                                        p.border
                                    })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(a) =
                                            this.apps.iter_mut().find(|a| a.id == app_id)
                                            && let Some(r) =
                                                a.residuals.iter_mut().find(|r| r.id == res_id)
                                        {
                                            r.selected = !r.selected;
                                        }
                                        cx.notify();
                                    }))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .min_w(px(0.0))
                                            .child(checkbox(res.selected, p))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.0))
                                                    .min_w(px(0.0))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.0))
                                                            .child(
                                                                div()
                                                                    .text_size(px(12.0))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(p.text)
                                                                    .child(res.category.clone()),
                                                            )
                                                            .child(badge(
                                                                res.safety_label(),
                                                                if !res.shared_with.is_empty() {
                                                                    p.warning_soft
                                                                } else if res.is_cache {
                                                                    p.success_soft
                                                                } else if res.category == "Preferences"
                                                                    || res.category == "LaunchAgents"
                                                                {
                                                                    p.accent_soft
                                                                } else {
                                                                    p.warning_soft
                                                                },
                                                                if !res.shared_with.is_empty() {
                                                                    p.warning
                                                                } else if res.is_cache {
                                                                    p.success
                                                                } else if res.category == "Preferences"
                                                                    || res.category == "LaunchAgents"
                                                                {
                                                                    p.accent_text
                                                                } else {
                                                                    p.warning
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .child(res.path.clone()),
                                                    )
                                                    .when(!res.shared_with.is_empty(), |d| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .text_color(p.warning)
                                                                .child(format!(
                                                                    "同时被 {} 使用 · 默认不勾选以防误删",
                                                                    res.shared_with.join("、")
                                                                )),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_muted)
                                            .child(format_size(res.size_bytes)),
                                    )
                            })),
                    ),
            )
            .child(divider_h(p))
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(16.0))
                    .py(px(10.0))
                    .bg(p.surface_elevated)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .when_some(self.render_detail_adopt_progress(app_id), |d, bar| {
                        d.child(bar)
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("btn-reveal")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match reveal_in_finder(&app_path) {
                                            Ok(()) => this.set_toast(
                                                format!("已在 Finder 中打开：{}", app_path),
                                                cx,
                                            ),
                                            Err(e) => this.set_toast(e, cx),
                                        }
                                    }))
                                    .child("在 Finder 显示"),
                            )
                            .child(
                                div()
                                    .id("btn-verify-sign")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                                    .on_click(cx.listener({
                                        let path_clone = app.path.clone();
                                        let name_clone = app.name.clone();
                                        move |this, _, _, cx| {
                                            this.run_signature_audit(
                                                path_clone.clone(),
                                                name_clone.clone(),
                                                cx,
                                            );
                                        }
                                    }))
                                    .child("签名体检"),
                            )
                            .when_some(self.render_detail_adopt_button(app_id, cx), |d, btn| {
                                d.child(btn)
                            })
                            .when(
                                app.arch == Arch::Universal && !app.protected && !app.is_web_app(),
                                |d| {
                                let slim_path = app.path.clone();
                                let slim_name = app.name.clone();
                                d.child(
                                    div()
                                        .id("btn-slim-universal")
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.accent)
                                        .text_size(px(11.0))
                                        .text_color(p.accent_text)
                                        .hover(|s| s.bg(p.accent_soft))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.run_universal_slim(
                                                app_id,
                                                slim_path.clone(),
                                                slim_name.clone(),
                                                cx,
                                            );
                                        }))
                                        .child("瘦身 (会重签)"),
                                )
                            })
                            .when(!app.protected && !app.residuals.is_empty(), |d| {
                                d.child(
                                    div()
                                        .id("btn-reset-app")
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .hover(|s| s.border_color(p.warning).text_color(p.warning))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.reset_confirm_app_id = Some(app_id);
                                            cx.notify();
                                        }))
                                        .child("重置配置"),
                                )
                            })
                            .when(app.running && !app.protected, |d| {
                                let bid = app.bundle_id.clone();
                                let nm = app.name.clone();
                                d.child(
                                    div()
                                        .id("btn-quit-app")
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.warning)
                                        .text_size(px(11.0))
                                        .text_color(p.warning)
                                        .hover(|s| s.bg(p.warning_soft))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match quit_app(&bid, &nm) {
                                                Ok(()) => {
                                                    if let Some(a) = this
                                                        .apps
                                                        .iter_mut()
                                                        .find(|a| a.id == app_id)
                                                    {
                                                        a.running = false;
                                                    }
                                                    this.set_toast(
                                                        format!("已发送退出指令：{}", nm),
                                                        cx,
                                                    );
                                                }
                                                Err(e) => {
                                                    this.set_toast(format!("退出失败：{}", e), cx)
                                                }
                                            }
                                        }))
                                        .child("退出应用"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("btn-clean-cache")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(if self.settings.use_trash {
                                        p.border_strong
                                    } else {
                                        p.danger
                                    })
                                    .text_size(px(12.0))
                                    .text_color(if self.settings.use_trash {
                                        p.text
                                    } else {
                                        p.danger
                                    })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.clean_app_cache(app_id, cx);
                                    }))
                                    .child(if self.settings.use_trash {
                                        format!("仅清缓存 ({})", format_size(cache_bytes))
                                    } else {
                                        format!("永久清缓存 ({})", format_size(cache_bytes))
                                    }),
                            )
                            .child(if app.protected {
                                div()
                                    .flex_shrink_0()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.track)
                                    .text_size(px(12.0))
                                    .text_color(p.text_subtle)
                                    .child("受系统保护，不可卸载")
                                    .into_any_element()
                            } else {
                                div()
                                    .id("btn-uninstall")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .hover(|s| s.opacity(0.9))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let my_key = this
                                            .apps
                                            .iter()
                                            .find(|a| a.id == app_id)
                                            .map(|a| a.suite_key())
                                            .unwrap_or_default();
                                        let related_apps: Vec<(usize, String, u64)> = this
                                            .apps
                                            .iter()
                                            .filter(|a| {
                                                a.id != app_id
                                                    && !a.protected
                                                    && !my_key.is_empty()
                                                    && a.suite_key() == my_key
                                            })
                                            .map(|a| (a.id, a.name.clone(), a.binary_size_bytes))
                                            .collect();
                                        this.modal_related_selected.clear();
                                        this.modal = Some(UninstallModal {
                                            app_id,
                                            app_name: app_name.clone(),
                                            bundle_id: bundle_id.clone(),
                                            binary_bytes,
                                            residual_bytes: selected_res_bytes,
                                            residual_count: selected_res_count,
                                            related_apps,
                                        });
                                        if this.settings.confirm_before_uninstall {
                                            cx.notify();
                                        } else {
                                            this.confirm_uninstall(cx);
                                        }
                                    }))
                                    .child(if self.settings.use_trash {
                                        "移入废纸篓卸载"
                                    } else if self.settings.confirm_before_uninstall {
                                        "永久删除卸载"
                                    } else {
                                        "直接永久卸载"
                                    })
                                    .into_any_element()
                            }),
                    ),
            )
    }
}
