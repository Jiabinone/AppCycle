use std::ops::Range;
use std::path::PathBuf;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::HistoryKind;
use appcycle_core::brew_askpass::{
    AskpassPromptRequest, is_sudo_touch_id_enabled, register_gui_askpass_cancel_handler,
    register_gui_askpass_handler, set_sudo_touch_id_enabled, zeroize_secret,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementInputHandler, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, Window, canvas, div, img, px,
    rgb,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{current_locale, modals as tm};
use crate::search_ime::ActiveTextSlot;
use crate::search_input::clamp_char_boundary;
use crate::ui::badge;

const MAX_SUDO_PASSWORD_BYTES: usize = 256;

/// RAII 敏感密码投递信封：即使接收端恰好超时退出导致通道内消息未消费被丢弃，`Drop` 亦保证全容量挥发性抹零。
struct SecretReply(String);

impl SecretReply {
    fn take_string(&mut self) -> String {
        let mut out = String::new();
        std::mem::swap(&mut out, &mut self.0);
        out
    }
}

impl Drop for SecretReply {
    fn drop(&mut self) {
        zeroize_secret(&mut self.0);
    }
}

pub(crate) struct SudoPromptModal {
    pub(crate) req_id: u64,
    pub(crate) action_label: String,
    pub(crate) attempt: u8,
    pub(crate) password: String,
    pub(crate) cursor: usize,
    pub(crate) marked_range: Option<Range<usize>>,
    pub(crate) reveal_password: bool,
    reply_tx: Option<SyncSender<Option<SecretReply>>>,
    done_tx: Option<SyncSender<()>>,
}

impl Drop for SudoPromptModal {
    fn drop(&mut self) {
        zeroize_secret(&mut self.password);
        if let Some(tx) = self.reply_tx.take() {
            let _ = tx.send(None);
        }
        if let Some(done) = self.done_tx.take() {
            let _ = done.send(());
        }
    }
}

struct IncomingAskpass {
    req: AskpassPromptRequest,
    reply_tx: SyncSender<Option<SecretReply>>,
}

impl AppCycleView {
    /// 启动待机零轮询、严格 FIFO 串行单飞的 GUI `SUDO_ASKPASS` 事件桥接器。
    pub(crate) fn init_gui_askpass_bridge(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = std::sync::mpsc::channel::<IncomingAskpass>();
        let (cancel_tx, cancel_rx) = std::sync::mpsc::channel::<u64>();
        let cancel_tx_timeout = cancel_tx.clone();

        register_gui_askpass_cancel_handler(Arc::new(move |req_id| {
            let _ = cancel_tx.send(req_id);
        }));

        register_gui_askpass_handler(Arc::new(move |req| {
            let req_id = req.req_id;
            let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel::<Option<SecretReply>>(1);
            if tx.send(IncomingAskpass { req, reply_tx }).is_err() {
                return None;
            }
            match reply_rx.recv_timeout(Duration::from_secs(180)) {
                Ok(Some(mut wrapped)) => Some(wrapped.take_string()),
                Ok(None) => None,
                Err(_) => {
                    let _ = cancel_tx_timeout.send(req_id);
                    None
                }
            }
        }));

        // 取消监听器：当后台超时或 `BrewAskpassGuard::drop` 提前销毁时，即时收起对应 `req_id` 的过期弹窗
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
                    if view.sudo_modal.as_ref().is_some_and(|m| m.req_id == rid) {
                        view.cancel_sudo_modal(cx);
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
                let Some(msg) = incoming else {
                    break;
                };
                let (done_tx, done_rx) = std::sync::mpsc::sync_channel::<()>(1);
                let mounted = this.update(cx, |view, cx| {
                    let has_window = cx
                        .try_global::<crate::GlobalTrayState>()
                        .is_none_or(|st| st.main_window.borrow().is_some());
                    if !has_window {
                        let _ = msg.reply_tx.send(None);
                        return false;
                    }
                    crate::tray::hide_tray_popover_window();
                    crate::tray::set_dock_icon_visible(true);
                    crate::tray::show_main_window();
                    cx.activate(true);
                    view.clear_all_search_focus();
                    view.sudo_modal = Some(SudoPromptModal {
                        req_id: msg.req.req_id,
                        action_label: msg.req.action_label,
                        attempt: msg.req.attempt,
                        password: String::with_capacity(MAX_SUDO_PASSWORD_BYTES),
                        cursor: 0,
                        marked_range: None,
                        reveal_password: false,
                        reply_tx: Some(msg.reply_tx),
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

    pub(crate) fn cancel_sudo_modal(&mut self, cx: &mut Context<Self>) {
        if let Some(mut modal) = self.sudo_modal.take() {
            zeroize_secret(&mut modal.password);
            if let Some(tx) = modal.reply_tx.take() {
                let _ = tx.send(None);
            }
            cx.notify();
        }
    }

    pub(crate) fn submit_sudo_modal(&mut self, cx: &mut Context<Self>) {
        let can_submit = self
            .sudo_modal
            .as_ref()
            .is_some_and(|m| !m.password.is_empty());
        if !can_submit {
            return;
        }
        if let Some(mut modal) = self.sudo_modal.take() {
            let mut secret = String::new();
            std::mem::swap(&mut secret, &mut modal.password);
            let envelope = SecretReply(secret);
            if let Some(tx) = modal.reply_tx.take() {
                let _ = tx.send(Some(envelope));
            }
            cx.notify();
        }
    }

    pub(crate) fn handle_sudo_modal_key(
        &mut self,
        key: &str,
        cmd: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cmd {
            match key.to_ascii_lowercase().as_str() {
                "v" => {
                    if self.paste_into_active_input(window, cx) {
                        cx.stop_propagation();
                    }
                }
                "a" => {
                    if self.select_all_active_input(cx) {
                        cx.stop_propagation();
                    }
                }
                "backspace" => {
                    if let Some(modal) = self.sudo_modal.as_mut() {
                        zeroize_secret(&mut modal.password);
                        modal.cursor = 0;
                        modal.marked_range = None;
                        self.clear_text_selection();
                        window.notify_text_input_changed(&self.focus_handle);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }
                _ => {}
            }
            return;
        }
        // 优先让位 IME 预编辑（如拼音/日文候选态下的回车或 Esc），避免误提交半截拼音或误关弹窗
        if self
            .sudo_modal
            .as_ref()
            .is_some_and(|m| m.marked_range.is_some())
        {
            return;
        }
        if key == "escape" {
            self.clear_text_selection();
            self.cancel_sudo_modal(cx);
            return;
        }
        if matches!(key, "enter" | "return") {
            self.clear_text_selection();
            self.submit_sudo_modal(cx);
            return;
        }
        let sel_all = self.is_slot_selected_all(ActiveTextSlot::SudoPassword);
        let Some(modal) = self.sudo_modal.as_mut() else {
            return;
        };
        match key {
            "backspace" if sel_all || modal.cursor > 0 => {
                if sel_all {
                    zeroize_secret(&mut modal.password);
                    modal.cursor = 0;
                    self.selected_all_slot = None;
                } else {
                    let cur = clamp_char_boundary(&modal.password, modal.cursor);
                    let prev = modal.password[..cur]
                        .chars()
                        .last()
                        .map(|c| c.len_utf8())
                        .unwrap_or(0);
                    let start = cur.saturating_sub(prev);
                    modal.password.replace_range(start..cur, "");
                    modal.cursor = start;
                }
                window.notify_text_input_changed(&self.focus_handle);
                cx.notify();
            }
            "delete" if sel_all || modal.cursor < modal.password.len() => {
                if sel_all {
                    zeroize_secret(&mut modal.password);
                    modal.cursor = 0;
                    self.selected_all_slot = None;
                } else {
                    let cur = clamp_char_boundary(&modal.password, modal.cursor);
                    let next = modal.password[cur..]
                        .chars()
                        .next()
                        .map(|c| c.len_utf8())
                        .unwrap_or(0);
                    modal.password.replace_range(cur..cur + next, "");
                }
                window.notify_text_input_changed(&self.focus_handle);
                cx.notify();
            }
            "left" if sel_all || modal.cursor > 0 => {
                if sel_all {
                    modal.cursor = 0;
                    self.selected_all_slot = None;
                } else {
                    let cur = clamp_char_boundary(&modal.password, modal.cursor);
                    let prev = modal.password[..cur]
                        .chars()
                        .last()
                        .map(|c| c.len_utf8())
                        .unwrap_or(0);
                    modal.cursor = cur.saturating_sub(prev);
                }
                cx.notify();
            }
            "right" if sel_all || modal.cursor < modal.password.len() => {
                if sel_all {
                    modal.cursor = modal.password.len();
                    self.selected_all_slot = None;
                } else {
                    let cur = clamp_char_boundary(&modal.password, modal.cursor);
                    let next = modal.password[cur..]
                        .chars()
                        .next()
                        .map(|c| c.len_utf8())
                        .unwrap_or(0);
                    modal.cursor = cur + next;
                }
                cx.notify();
            }
            "home" => {
                modal.cursor = 0;
                self.selected_all_slot = None;
                cx.notify();
            }
            "end" => {
                modal.cursor = modal.password.len();
                self.selected_all_slot = None;
                cx.notify();
            }
            _ => {}
        }
    }

    /// 在「设置 → 安全与卸载保护」一键切换 macOS 官方 `/etc/pam.d/sudo_local` Touch ID 指纹免密授权。
    pub(crate) fn toggle_sudo_touch_id_setting(&mut self, cx: &mut Context<Self>) {
        if self.toggling_sudo_touch_id {
            return;
        }
        let target_enable = !self.sudo_touch_id_enabled;
        self.toggling_sudo_touch_id = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let res = set_sudo_touch_id_enabled(target_enable);
                    let actual = is_sudo_touch_id_enabled();
                    (res, actual)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.toggling_sudo_touch_id = false;
                view.sudo_touch_id_enabled = outcome.1;
                match outcome.0 {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Config,
                            tm::sudo_touch_id_history_title(current_locale(), outcome.1),
                            "/etc/pam.d/sudo_local (pam_tid.so)".into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                    }
                    Err(err) => view.set_toast(err, cx),
                }
            });
        })
        .detach();
    }

    fn resolve_sudo_target_icon(&self, action_label: &str) -> PathBuf {
        let target = action_label
            .strip_prefix("升级 ")
            .or_else(|| action_label.strip_prefix("安装 "))
            .or_else(|| action_label.strip_prefix("接管 "))
            .or_else(|| action_label.strip_prefix("Upgrade "))
            .or_else(|| action_label.strip_prefix("Install "))
            .or_else(|| action_label.strip_prefix("Adopt "))
            .map(|s| {
                s.strip_suffix(" 更新")
                    .or_else(|| s.strip_suffix(" update"))
                    .or_else(|| s.strip_suffix(" Update"))
                    .unwrap_or(s)
                    .trim()
            });
        if let Some(t) = target
            && !t.is_empty()
        {
            for u in &self.updates {
                let hit = u
                    .package_name
                    .as_deref()
                    .is_some_and(|p| p.eq_ignore_ascii_case(t))
                    || u.name.eq_ignore_ascii_case(t);
                if hit
                    && let Some(aid) = u.app_id
                    && let Some(app) = self.apps.iter().find(|a| a.id == aid)
                    && let Some(ref png) = app.icon_png_path
                    && PathBuf::from(png).is_file()
                {
                    return PathBuf::from(png);
                }
            }
        }
        crate::views::bundled_asset_path(if self.settings.dark_mode {
            "icon_dark_128.png"
        } else {
            "icon_128.png"
        })
    }

    pub(crate) fn render_sudo_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(modal) = self.sudo_modal.as_ref() else {
            return div().into_any_element();
        };
        let p = self.p();
        let loc = current_locale();
        let has_pw = !modal.password.is_empty();
        let reveal = modal.reveal_password;
        let attempt = modal.attempt;
        let action_label = modal.action_label.clone();
        let icon_path = self.resolve_sudo_target_icon(&action_label);

        let cur = clamp_char_boundary(&modal.password, modal.cursor);
        let (left_disp, right_disp) = if reveal {
            (
                modal.password[..cur].to_string(),
                modal.password[cur..].to_string(),
            )
        } else {
            (
                "•".repeat(modal.password[..cur].chars().count()),
                "•".repeat(modal.password[cur..].chars().count()),
            )
        };

        let header = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                img(icon_path)
                    .w(px(42.0))
                    .h(px(42.0))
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
                                    .child(tm::sudo_modal_title(loc)),
                            )
                            .child(badge(
                                tm::sudo_zero_retention_badge(loc),
                                p.success_soft,
                                p.success,
                            )),
                    )
                    .child(div().text_size(px(12.0)).text_color(p.text_muted).child({
                        let is_brew_op = action_label.starts_with("升级 ")
                            || action_label.starts_with("安装 ")
                            || action_label.starts_with("接管 ")
                            || action_label.starts_with("批量升级")
                            || action_label.starts_with("brew ")
                            || action_label.starts_with("Upgrade ")
                            || action_label.starts_with("Install ")
                            || action_label.starts_with("Adopt ")
                            || action_label.starts_with("Batch upgrade");
                        let is_app_update = action_label.ends_with(" 更新")
                            || action_label.ends_with(" update")
                            || action_label.ends_with(" Update");
                        if is_brew_op && !is_app_update {
                            tm::sudo_subtitle_brew(loc, &action_label)
                        } else {
                            tm::sudo_subtitle_app(loc, &action_label)
                        }
                    })),
            );

        let ime_entity = cx.entity().clone();
        let ime_focus = self.focus_handle.clone();
        let input_box = div()
            .id("sudo-password-input-box")
            .relative()
            .h(px(40.0))
            .px(px(12.0))
            .rounded(px(10.0))
            .bg(p.bg)
            .border_1()
            .border_color(p.accent)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_handle.focus(window, cx);
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &ime_focus,
                            ElementInputHandler::new(bounds, ime_entity),
                            cx,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(if !has_pw {
                div()
                    .flex()
                    .items_center()
                    .gap(px(1.0))
                    .child(div().w(px(1.5)).h(px(16.0)).bg(p.accent))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.text_subtle)
                            .child(tm::sudo_password_placeholder(loc)),
                    )
                    .into_any_element()
            } else if self.is_slot_selected_all(ActiveTextSlot::SudoPassword) {
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .px(px(2.0))
                            .rounded(px(3.0))
                            .bg(p.accent_soft)
                            .text_size(px(if reveal { 13.0 } else { 15.0 }))
                            .text_color(p.text)
                            .child(format!("{left_disp}{right_disp}")),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .text_size(px(if reveal { 13.0 } else { 15.0 }))
                    .text_color(p.text)
                    .child(left_disp)
                    .child(div().w(px(1.5)).h(px(16.0)).bg(p.accent))
                    .child(right_disp)
                    .into_any_element()
            })
            .child(
                div()
                    .id("sudo-toggle-reveal-btn")
                    .cursor_pointer()
                    .flex_shrink_0()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(6.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(m) = this.sudo_modal.as_mut() {
                            m.reveal_password = !m.reveal_password;
                        }
                        this.focus_handle.focus(window, cx);
                        cx.notify();
                    }))
                    .child(tm::sudo_reveal_btn(loc, reveal)),
            );

        div()
            .id("sudo-prompt-backdrop")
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
                    this.cancel_sudo_modal(cx);
                }),
            )
            .child(
                div()
                    .id("sudo-prompt-dialog")
                    .occlude()
                    .w(px(430.0))
                    .p(px(20.0))
                    .rounded(px(15.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(header)
                    .when(attempt >= 2, |d| {
                        d.child(
                            div()
                                .px(px(11.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .bg(p.danger_soft)
                                .text_size(px(11.5))
                                .text_color(p.danger)
                                .child(tm::sudo_retry_warning(loc, attempt)),
                        )
                    })
                    .child(input_box)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .child(tm::sudo_security_note(loc)),
                            )
                            .when(
                                !self.sudo_touch_id_enabled && !action_label.contains("Touch ID"),
                                |d| {
                                    d.child(
                                        div()
                                            .id("sudo-modal-goto-touchid")
                                            .cursor_pointer()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.accent_text)
                                            .hover(|s| s.opacity(0.85))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cancel_sudo_modal(cx);
                                                this.nav = NavSection::Settings;
                                                cx.notify();
                                            }))
                                            .child(tm::sudo_touch_id_link(loc)),
                                    )
                                },
                            ),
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
                                    .id("sudo-cancel-btn")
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
                                        this.cancel_sudo_modal(cx);
                                    }))
                                    .child(tm::btn_cancel_esc(loc)),
                            )
                            .child(
                                div()
                                    .id("sudo-submit-btn")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(if has_pw { p.accent } else { p.track })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if has_pw { rgb(0xffffff) } else { p.text_subtle })
                                    .when(has_pw, |d| d.cursor_pointer().hover(|s| s.opacity(0.92)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_sudo_modal(cx);
                                    }))
                                    .child(tm::sudo_submit_btn(loc)),
                            ),
                    ),
            )
            .into_any_element()
    }
}
