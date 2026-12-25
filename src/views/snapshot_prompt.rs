use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, img, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::badge;

static CONFIRM_REQ_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) enum ConfirmModalAction {
    SyncReply(Option<SyncSender<bool>>),
    UniversalSlim {
        app_id: usize,
        slim_path: String,
        slim_name: String,
    },
}

pub(crate) struct NativeConfirmModal {
    pub(crate) req_id: u64,
    pub(crate) title: String,
    pub(crate) badge_label: &'static str,
    pub(crate) detail: String,
    pub(crate) confirm_label: String,
    pub(crate) danger: bool,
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
    let short_reason: String = reason
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect();
    let title = format!("{} 更新前快照未完成", name);
    let detail = format!(
        "原因：{}\n\n若继续更新，本次升级将无法通过 APFS 历史快照一键回滚。",
        short_reason
    );

    if let Some(handler) = confirm_handler_slot().lock().ok().and_then(|g| g.clone()) {
        return handler(title, detail, "继续无快照更新".into()).unwrap_or(false);
    }

    const PROMPT: &str = r#"on run argv
        set appName to item 1 of argv
        set errReason to item 2 of argv
        set msg to appName & " 的快照创建失败。" & return & "原因：" & errReason & return & return & "继续后无法通过本次快照回滚。"
        set choice to display dialog msg with title "AppCycle" buttons {"取消", "继续更新"} default button "取消" cancel button "取消" with icon note giving up after 120
        if not (gave up of choice) and (button returned of choice) is "继续更新" then return "confirmed"
    end run"#;
    Command::new("/usr/bin/osascript")
        .args(["-e", PROMPT, "--", name, &short_reason])
        .output()
        .is_ok_and(|out| out.status.success() && out.stdout == b"confirmed\n")
}

impl AppCycleView {
    /// 启动待机零轮询、严格 FIFO 串行单飞的后台确认框事件桥接器。
    pub(crate) fn init_gui_confirm_bridge(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = std::sync::mpsc::channel::<SyncConfirmReq>();
        let (cancel_tx, cancel_rx) = std::sync::mpsc::channel::<u64>();
        let cancel_tx_timeout = cancel_tx.clone();

        if let Ok(mut slot) = confirm_handler_slot().lock() {
            *slot = Some(Arc::new(move |title, detail, confirm_label| {
                let req_id = CONFIRM_REQ_SEQ.fetch_add(1, Ordering::Relaxed);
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
                        badge_label: "回滚快照提示",
                        detail: req.detail,
                        confirm_label: req.confirm_label,
                        danger: false,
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
                ConfirmModalAction::UniversalSlim { ref slim_name, .. } => {
                    self.set_toast(format!("已取消瘦身 {}", slim_name), cx);
                }
            }
            cx.notify();
        }
    }

    pub(crate) fn accept_native_confirm_modal(&mut self, cx: &mut Context<Self>) {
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
            ConfirmModalAction::UniversalSlim {
                ref app_id,
                ref slim_path,
                ref slim_name,
            } => {
                self.execute_universal_slim_confirmed(
                    *app_id,
                    slim_path.clone(),
                    slim_name.clone(),
                    cx,
                );
            }
        }
    }

    pub(crate) fn render_native_confirm_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(modal) = self.confirm_modal.as_ref() else {
            return div().into_any_element();
        };
        let p = self.p();
        let danger = modal.danger;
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
                                    .child("取消 (Esc)"),
                            )
                            .child(
                                div()
                                    .id("native-confirm-ok-btn")
                                    .cursor_pointer()
                                    .px(px(15.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(if danger { p.danger } else { p.accent })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .hover(|s| s.opacity(0.92))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.accept_native_confirm_modal(cx);
                                    }))
                                    .child(modal.confirm_label.clone()),
                            ),
                    ),
            )
            .into_any_element()
    }
}
