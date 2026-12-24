use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::HistoryKind;
use appcycle_core::self_update::{
    APPCYCLE_BUNDLE_ID, SelfUpdateRelease, check_self_update, current_updatable_app_bundle,
    perform_self_update_with_progress, spawn_relaunch_helper,
};
use appcycle_core::update_verify::open_https_url;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, progress_bar};

#[derive(Default)]
pub(crate) struct SelfUpdateUiState {
    pub(crate) checking: bool,
    pub(crate) available: Option<SelfUpdateRelease>,
    pub(crate) modal_open: bool,
    pub(crate) updating: bool,
    pub(crate) progress: Option<(f32, String)>,
    pub(crate) last_error: Option<String>,
}

impl AppCycleView {
    /// 检查 AppCycle 自身新版本；`silent = true` 时仅静默显示侧边栏提示胶囊，不弹窗打扰。
    pub(crate) fn trigger_self_update_check(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.self_update.checking || self.self_update.updating {
            return;
        }
        self.self_update.checking = true;
        self.self_update.last_error = None;
        if !silent {
            self.set_toast("正在检查 AppCycle 新版本…", cx);
        } else {
            cx.notify();
        }

        let current_ver = env!("CARGO_PKG_VERSION");
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_self_update(current_ver) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.self_update.checking = false;
                if view.settings.offline_mode && silent {
                    cx.notify();
                    return;
                }
                match res {
                    Ok(Some(rel)) => {
                        let skipped = view
                            .settings
                            .is_update_ignored(APPCYCLE_BUNDLE_ID, &rel.version);
                        if silent && skipped {
                            cx.notify();
                            return;
                        }
                        let ver = rel.version.clone();
                        view.self_update.available = Some(rel);
                        if !silent {
                            view.self_update.modal_open = true;
                            view.set_toast(format!("发现 AppCycle 新版本 v{}", ver), cx);
                        } else {
                            cx.notify();
                        }
                    }
                    Ok(None) => {
                        view.self_update.available = None;
                        if !silent {
                            view.set_toast(
                                format!("AppCycle v{} 已是最新版本", env!("CARGO_PKG_VERSION")),
                                cx,
                            );
                        } else {
                            cx.notify();
                        }
                    }
                    Err(err) => {
                        view.self_update.last_error = Some(err.clone());
                        if !silent {
                            view.set_toast(err, cx);
                        } else {
                            cx.notify();
                        }
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn start_self_update_install(&mut self, cx: &mut Context<Self>) {
        if self.self_update.updating {
            return;
        }
        let Some(release) = self.self_update.available.clone() else {
            return;
        };
        self.self_update.updating = true;
        self.self_update.last_error = None;
        self.self_update.progress = Some((0.04, "正在准备自更新…".into()));
        cx.notify();

        let shared = Arc::new(Mutex::new((0.04f32, "正在准备自更新…".to_string())));
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let s_poll = shared.clone();
        let d_poll = done.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if d_poll.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let snap = s_poll.lock().ok().map(|g| g.clone());
                let alive = this
                    .update(cx, |view, cx| {
                        if !view.self_update.updating {
                            return false;
                        }
                        if let Some(val) = snap {
                            view.self_update.progress = Some(val);
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        })
        .detach();

        let s_writer = shared.clone();
        let rel_task = release.clone();
        let current_ver = env!("CARGO_PKG_VERSION");
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    perform_self_update_with_progress(&rel_task, current_ver, |ratio, msg| {
                        if let Ok(mut g) = s_writer.lock() {
                            *g = (ratio, msg.to_string());
                        }
                    })
                })
                .await;
            done.store(true, std::sync::atomic::Ordering::Relaxed);

            let _ = this.update(cx, |view, cx| match res {
                Ok(app_path) => {
                    view.self_update.updating = false;
                    view.self_update.progress = Some((1.0, "更新完成，正在重启 AppCycle…".into()));
                    view.push_history(
                        HistoryKind::Update,
                        format!("升级 AppCycle → v{}", release.version),
                        "已通过 SHA-256 + Ed25519 离线公钥验签".into(),
                        None,
                    );
                    if let Err(err) = spawn_relaunch_helper(&app_path) {
                        view.self_update.last_error = Some(err.clone());
                        view.set_toast(format!("已更新完毕，请手动重启 AppCycle：{}", err), cx);
                    } else {
                        cx.quit();
                    }
                }
                Err(err) => {
                    view.self_update.updating = false;
                    view.self_update.progress = None;
                    view.self_update.last_error = Some(err.clone());
                    view.set_toast(format!("自更新失败：{}", err), cx);
                }
            });
        })
        .detach();
    }

    /// 侧边栏底部的新版本轻量提醒胶囊（静默检测到新版时才显示）。
    pub(crate) fn render_self_update_pill(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let rel = self.self_update.available.as_ref()?;
        let p = self.p();
        let ver = rel.version.clone();
        Some(
            div()
                .id("sidebar-self-update-pill")
                .cursor_pointer()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(8.0))
                .bg(p.accent_soft)
                .border_1()
                .border_color(p.accent)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.self_update.modal_open = true;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.accent_text)
                        .child(format!("↑ 发现新版 v{}", ver)),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(p.accent_text)
                        .child("查看"),
                )
                .into_any_element(),
        )
    }

    /// 渲染 AppCycle 自更新详情与一键更新弹窗。
    pub(crate) fn render_self_update_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.self_update.modal_open {
            return None;
        }
        let rel = self.self_update.available.as_ref()?;
        let p = self.p();
        let can_in_place =
            rel.supports_verified_in_place_update() && current_updatable_app_bundle().is_some();
        let html_url = rel.html_url.clone();
        let skip_ver = rel.version.clone();
        let notes = if rel.notes.is_empty() {
            "请查看 GitHub Release 页面了解完整更新内容。".to_string()
        } else {
            rel.notes.clone()
        };

        Some(
            div()
                .id("self-update-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .bg(p.overlay)
                .flex()
                .items_center()
                .justify_center()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.self_update.updating {
                        this.self_update.modal_open = false;
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .id("self-update-card")
                        .occlude()
                        .w(px(500.0))
                        .max_h(px(520.0))
                        .rounded(px(14.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border_strong)
                        .p(px(20.0))
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(format!(
                                            "AppCycle 新版本 v{}",
                                            rel.version
                                        )),
                                )
                                .child(badge(
                                    format!("v{} → v{}", env!("CARGO_PKG_VERSION"), rel.version),
                                    p.accent_soft,
                                    p.accent_text,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(badge(
                                    if rel.supports_verified_in_place_update() {
                                        "SHA-256 + Ed25519 公钥验签"
                                    } else {
                                        "未附带 .sig 签名（仅支持网页下载）"
                                    },
                                    if rel.supports_verified_in_place_update() {
                                        p.success_soft
                                    } else {
                                        p.warning_soft
                                    },
                                    if rel.supports_verified_in_place_update() {
                                        p.success
                                    } else {
                                        p.warning
                                    },
                                ))
                                .child(badge("原子替换 · 失败自动回滚", p.track, p.text_muted)),
                        )
                        .child(
                            div()
                                .id("self-update-notes")
                                .max_h(px(210.0))
                                .overflow_y_scroll()
                                .p(px(11.0))
                                .rounded(px(9.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .child(notes),
                        )
                        .when_some(self.self_update.progress.clone(), |d, (ratio, msg)| {
                            let pct = (ratio * 100.0).round() as u32;
                            d.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(11.0))
                                            .child(div().text_color(p.accent_text).child(msg))
                                            .child(
                                                div()
                                                    .text_color(p.text_muted)
                                                    .child(format!("{}%", pct)),
                                            ),
                                    )
                                    .child(progress_bar(ratio, p.accent, p, 5.0)),
                            )
                        })
                        .when_some(self.self_update.last_error.clone(), |d, err| {
                            d.child(
                                div()
                                    .p(px(9.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger_soft)
                                    .border_1()
                                    .border_color(p.danger)
                                    .text_size(px(11.0))
                                    .text_color(p.danger)
                                    .child(err),
                            )
                        })
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(p.text_subtle)
                                .child(if can_in_place {
                                    "提示：公开 Release 使用 10 年期固定证书签名（同证书升级可直接继承完全磁盘访问权限）；若从 v0.1.6 及更早版本升级，首次切换后在系统设置重新确认一次权限即可。"
                                } else {
                                    "当前运行路径不支持原地替换（或该版本未附带离线签名），可点击下方前往 GitHub 手动下载或通过 Homebrew Tap 升级。"
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("self-upd-skip")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(8.0))
                                        .text_size(px(11.0))
                                        .text_color(p.text_subtle)
                                        .hover(|s| s.text_color(p.text))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.self_update.updating {
                                                return;
                                            }
                                            this.settings.skip_version(APPCYCLE_BUNDLE_ID, &skip_ver);
                                            this.self_update.modal_open = false;
                                            this.self_update.available = None;
                                            this.save_settings(cx);
                                            this.set_toast(
                                                format!("已跳过 AppCycle v{}", skip_ver),
                                                cx,
                                            );
                                        }))
                                        .child("跳过此版"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .id("self-upd-github")
                                                .cursor_pointer()
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                .rounded(px(8.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border_strong)
                                                .text_size(px(12.0))
                                                .text_color(p.text)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Err(e) = open_https_url(&html_url) {
                                                        this.set_toast(e, cx);
                                                    }
                                                }))
                                                .child("前往 GitHub ↗"),
                                        )
                                        .when(can_in_place, |d| {
                                            d.child(
                                                div()
                                                    .id("self-upd-install")
                                                    .cursor_pointer()
                                                    .px(px(14.0))
                                                    .py(px(6.0))
                                                    .rounded(px(8.0))
                                                    .bg(if self.self_update.updating {
                                                        p.track
                                                    } else {
                                                        p.accent
                                                    })
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if self.self_update.updating {
                                                        p.text_subtle
                                                    } else {
                                                        rgb(0xffffff)
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.start_self_update_install(cx);
                                                    }))
                                                    .child(if self.self_update.updating {
                                                        "更新中…"
                                                    } else {
                                                        "一键更新并重启"
                                                    }),
                                            )
                                        }),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
