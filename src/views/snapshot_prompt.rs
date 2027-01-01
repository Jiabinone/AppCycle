use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use appcycle_core::AppEntry;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, img, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, modals as tm};
use crate::ui::badge;

static CONFIRM_REQ_SEQ: AtomicU64 = AtomicU64::new(1);

pub(super) fn next_confirm_request_id() -> u64 {
    CONFIRM_REQ_SEQ.fetch_add(1, Ordering::Relaxed)
}

/// 应用编号会随重扫变化。跨预估、确认和回写时用路径与包信息识别原目标。
#[derive(Clone)]
pub(crate) struct SlimTarget {
    pub(super) name: String,
    pub(super) path: String,
    bundle_id: String,
    version: String,
    build_version: Option<String>,
}

impl SlimTarget {
    pub(super) fn from_app(app: &AppEntry) -> Self {
        Self {
            name: app.name.clone(),
            path: app.path.clone(),
            bundle_id: app.bundle_id.clone(),
            version: app.version.clone(),
            build_version: app.build_version.clone(),
        }
    }

    pub(super) fn matches(&self, app: &AppEntry) -> bool {
        self.path == app.path
            && self.bundle_id == app.bundle_id
            && self.version == app.version
            && self.build_version == app.build_version
    }
}

pub(crate) enum ConfirmModalAction {
    SyncReply(Option<SyncSender<bool>>),
    UniversalSlim(SlimTarget),
}

pub(crate) struct NativeConfirmModal {
    pub(crate) req_id: u64,
    pub(crate) title: String,
    pub(crate) badge_label: &'static str,
    pub(crate) detail: String,
    pub(crate) confirm_label: String,
    pub(crate) danger: bool,
    pub(crate) confirm_disabled: bool,
    pub(crate) action: ConfirmModalAction,
    pub(crate) done_tx: Option<SyncSender<()>>,
}

impl Drop for NativeConfirmModal {
    fn drop(&mut self) {
        if let ConfirmModalAction::SyncReply(ref mut tx_opt) = self.action
            && let Some(tx) = tx_opt.take()
        {
            let _ = tx.send(false);
        }
        if let Some(done) = self.done_tx.take() {
            let _ = done.send(());
        }
    }
}

struct SyncConfirmReq {
    req_id: u64,
    title: String,
    detail: String,
    confirm_label: String,
    reply_tx: SyncSender<bool>,
}

type SyncConfirmHandler = Arc<dyn Fn(String, String, String) -> Option<bool> + Send + Sync>;

fn confirm_handler_slot() -> &'static Mutex<Option<SyncConfirmHandler>> {
    static SLOT: OnceLock<Mutex<Option<SyncConfirmHandler>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// 在后台更新线程等待用户决定：当 APFS 快照备份失败时是否继续无快照更新。
/// 若 GUI 桥接器已注册，仅通过 AppCycle 内置 GPUI 确认框处理（超时自动视为取消，绝不二次叠加弹出 `osascript`）；
/// 仅在纯无头 CLI 模式下回退系统对话框。
pub(super) fn continue_without_snapshot(name: &str, reason: &str) -> bool {
    let loc = current_locale();
    let short_reason: String = reason
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect();
    let title = tm::snapshot_failed_title(loc, name);
    let detail = tm::snapshot_failed_detail(loc, &short_reason);

    if let Some(handler) = confirm_handler_slot().lock().ok().and_then(|g| g.clone()) {
        return handler(title, detail, tm::snapshot_continue_btn(loc)).unwrap_or(false);
    }

    let prompt = tm::snapshot_osascript_prompt(loc);
    Command::new("/usr/bin/osascript")
        .args(["-e", prompt, "--", name, &short_reason])
        .output()
        .is_ok_and(|out| out.status.success() && out.stdout == b"confirmed\n")
}

/// 当旧版与新版均为未公证开源应用（ad-hoc 签名）、但安装包已通过官方 SHA-256/512 校验时，
/// 弹出显式原生确认框等待用户决定是否替换（超时或关闭一律视为取消）。
pub(super) fn confirm_unnotarized_update(name: &str, new_version: &str) -> bool {
    let loc = current_locale();
    let (title, detail, btn) = match loc {
        appcycle_core::Locale::ZhHans => (
            format!("确认替换未公证开源应用「{}」？", name),
            format!(
                "「{}」的旧版与新版 ({}) 均未经过 Apple 公证（ad-hoc 签名），但安装包已通过官方 SHA-256 完整性校验。\n\n继续将把旧版移入废纸篓并替换为新版；如不确定来源请点击取消。",
                name, new_version
            ),
            "仍要替换".to_string(),
        ),
        appcycle_core::Locale::En => (
            format!("Replace unnotarized open-source app \"{}\"?", name),
            format!(
                "Both the installed and new ({}) versions of \"{}\" are ad-hoc signed without Apple notarization, but the archive passed official SHA-256 integrity verification.\n\nContinuing moves the old app to Trash and installs the new version. Click Cancel if unsure.",
                new_version, name
            ),
            "Replace Anyway".to_string(),
        ),
    };
    if let Some(handler) = confirm_handler_slot().lock().ok().and_then(|g| g.clone()) {
        return handler(title, detail, btn).unwrap_or(false);
    }
    false
}

impl AppCycleView {
    /// 启动待机零轮询、严格 FIFO 串行单飞的后台确认框事件桥接器。
    pub(crate) fn init_gui_confirm_bridge(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = std::sync::mpsc::channel::<SyncConfirmReq>();
        let (cancel_tx, cancel_rx) = std::sync::mpsc::channel::<u64>();
        let cancel_tx_timeout = cancel_tx.clone();

        if let Ok(mut slot) = confirm_handler_slot().lock() {
            *slot = Some(Arc::new(move |title, detail, confirm_label| {
                let req_id = next_confirm_request_id();
                let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel::<bool>(1);
                tx.send(SyncConfirmReq {
                    req_id,
                    title,
                    detail,
                    confirm_label,
                    reply_tx,
                })
                .ok()?;
                match reply_rx.recv_timeout(Duration::from_secs(120)) {
                    Ok(v) => Some(v),
                    Err(_) => {
                        let _ = cancel_tx_timeout.send(req_id);
                        None
                    }
                }
            }));
        }

        let cancel_rx_shared = Arc::new(Mutex::new(cancel_rx));
        cx.spawn(async move |this, cx| {
            loop {
                let c_rx = cancel_rx_shared.clone();
                let rid_opt = cx
                    .background_executor()
                    .spawn(async move { c_rx.lock().ok().and_then(|g| g.recv().ok()) })
                    .await;
                let Some(rid) = rid_opt else {
                    break;
                };
                let alive = this.update(cx, |view, cx| {
                    if view.confirm_modal.as_ref().is_some_and(|m| m.req_id == rid) {
                        view.cancel_native_confirm_modal(cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        let rx_shared = Arc::new(Mutex::new(rx));
        cx.spawn(async move |this, cx| {
            loop {
                let rx_clone = rx_shared.clone();
                let incoming = cx
                    .background_executor()
                    .spawn(async move { rx_clone.lock().ok().and_then(|g| g.recv().ok()) })
                    .await;
                let Some(req) = incoming else {
                    break;
                };
                let (done_tx, done_rx) = std::sync::mpsc::sync_channel::<()>(1);
                let mounted = this.update(cx, |view, cx| {
                    let has_window = cx
                        .try_global::<crate::GlobalTrayState>()
                        .is_none_or(|st| st.main_window.borrow().is_some());
                    if !has_window {
                        let _ = req.reply_tx.send(false);
                        return false;
                    }
                    crate::tray::hide_tray_popover_window();
                    crate::tray::set_dock_icon_visible(true);
                    crate::tray::show_main_window();
                    cx.activate(true);
                    view.clear_all_search_focus();
                    view.confirm_modal = Some(NativeConfirmModal {
                        req_id: req.req_id,
                        title: req.title,
                        badge_label: tm::snapshot_badge(current_locale()),
                        detail: req.detail,
                        confirm_label: req.confirm_label,
                        danger: false,
                        confirm_disabled: false,
                        action: ConfirmModalAction::SyncReply(Some(req.reply_tx)),
                        done_tx: Some(done_tx),
                    });
                    cx.notify();
                    true
                });
                match mounted {
                    Ok(true) => {
                        cx.background_executor()
                            .spawn(async move {
                                let _ = done_rx.recv();
                            })
                            .await;
                    }
                    Ok(false) => continue,
                    Err(_) => break,
                }
            }
        })
        .detach();
    }

    pub(crate) fn cancel_native_confirm_modal(&mut self, cx: &mut Context<Self>) {
        if let Some(mut modal) = self.confirm_modal.take() {
            match modal.action {
                ConfirmModalAction::SyncReply(ref mut tx_opt) => {
                    if let Some(tx) = tx_opt.take() {
                        let _ = tx.send(false);
                    }
                }
                ConfirmModalAction::UniversalSlim(ref target) => {
                    self.set_toast(tm::slim_cancelled_toast(current_locale(), &target.name), cx);
                }
            }
            cx.notify();
        }
    }

    pub(crate) fn accept_native_confirm_modal(&mut self, cx: &mut Context<Self>) {
        if self
            .confirm_modal
            .as_ref()
            .is_some_and(|m| m.confirm_disabled)
        {
            return;
        }
        let Some(mut modal) = self.confirm_modal.take() else {
            return;
        };
        match modal.action {
            ConfirmModalAction::SyncReply(ref mut tx_opt) => {
                if let Some(tx) = tx_opt.take() {
                    let _ = tx.send(true);
                }
                cx.notify();
            }
            ConfirmModalAction::UniversalSlim(ref target) => {
                self.execute_universal_slim_confirmed(target.clone(), cx);
            }
        }
    }

    pub(crate) fn render_native_confirm_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(modal) = self.confirm_modal.as_ref() else {
            return div().into_any_element();
        };
        let p = self.p();
        let danger = modal.danger;
        let disabled = modal.confirm_disabled;
        let icon_path = crate::views::bundled_asset_path(if self.settings.dark_mode {
            "icon_dark_128.png"
        } else {
            "icon_128.png"
        });

        div()
            .id("native-confirm-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x00000090))
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.cancel_native_confirm_modal(cx);
                }),
            )
            .child(
                div()
                    .id("native-confirm-dialog")
                    .occlude()
                    .w(px(450.0))
                    .p(px(20.0))
                    .rounded(px(15.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if danger { p.danger } else { p.border_strong })
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                img(icon_path)
                                    .w(px(40.0))
                                    .h(px(40.0))
                                    .rounded(px(10.0))
                                    .flex_shrink_0(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(15.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child(modal.title.clone()),
                                            )
                                            .child(badge(
                                                modal.badge_label,
                                                if danger {
                                                    p.danger_soft
                                                } else {
                                                    p.warning_soft
                                                },
                                                if danger { p.danger } else { p.warning },
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .line_height(px(18.5))
                            .text_color(p.text_muted)
                            .child(modal.detail.clone()),
                    )
                    .child(
                        div()
                            .pt(px(4.0))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(9.0))
                            .child(
                                div()
                                    .id("native-confirm-cancel-btn")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_native_confirm_modal(cx);
                                    }))
                                    .child(tm::btn_cancel_esc(current_locale())),
                            )
                            .child({
                                let ok_btn = div()
                                    .id("native-confirm-ok-btn")
                                    .px(px(15.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM);
                                if disabled {
                                    ok_btn
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_color(p.text_subtle)
                                } else {
                                    ok_btn
                                        .cursor_pointer()
                                        .bg(if danger { p.danger } else { p.accent })
                                        .text_color(rgb(0xffffff))
                                        .hover(|s| s.opacity(0.92))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.accept_native_confirm_modal(cx);
                                        }))
                                }
                                .child(modal.confirm_label.clone())
                            }),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::{AppSource, Arch};

    #[test]
    fn slim_target_survives_renumbering_but_rejects_changed_identity() {
        let mut app = AppEntry {
            id: 7,
            name: "Demo".into(),
            icon_text: "D".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: "org.demo".into(),
            version: "1".into(),
            build_version: Some("100".into()),
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Universal,
            signed_by: String::new(),
            path: "/Applications/Demo.app".into(),
            binary_size_bytes: 1024,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        };
        let target = SlimTarget::from_app(&app);
        let original = NativeConfirmModal::for_slim(target.clone());
        let mut reopened = NativeConfirmModal::for_slim(target.clone());
        assert!(reopened.confirm_disabled);
        let estimate = appcycle_core::slimmer::SlimEstimate {
            binary_count: 1,
            total_universal_bytes: 1024,
            estimated_reclaim_bytes: 512,
            blocked_reason: None,
        };
        assert!(!reopened.apply_slim_estimate(original.req_id, Ok(&estimate)));
        assert!(reopened.confirm_disabled);
        let current = reopened.req_id;
        assert!(reopened.apply_slim_estimate(current, Ok(&estimate)));
        assert!(!reopened.confirm_disabled);

        app.path = "/Applications/Other.app".into();
        assert!(!target.matches(&app));
        app.path.clone_from(&target.path);
        app.id = 99;
        assert!(target.matches(&app));
        app.bundle_id = "org.other".into();
        assert!(!target.matches(&app));
        app.bundle_id.clone_from(&target.bundle_id);
        app.build_version = Some("101".into());
        assert!(!target.matches(&app));
    }
}
