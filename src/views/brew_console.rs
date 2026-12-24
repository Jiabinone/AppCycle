use appcycle_core::HistoryKind;
use appcycle_core::console_log::{
    clear_console_logs, console_log_count, copy_text_to_clipboard, format_console_logs_plain,
    snapshot_console_logs,
};
use appcycle_core::toolchain::upgrade_toolchain_item;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;

impl AppCycleView {
    pub(crate) fn trigger_toolchain_upgrade(
        &mut self,
        ukey: String,
        pkg_spec: String,
        display_name: String,
        cx: &mut Context<Self>,
    ) {
        if self.active_updates.contains_key(&ukey) {
            return;
        }
        self.active_updates
            .insert(ukey.clone(), (0.25, format!("正在升级 {}…", display_name)));
        self.roadmap.console_open = true;
        cx.notify();

        let ukey_done = ukey.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { upgrade_toolchain_item(&pkg_spec) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.active_updates.remove(&ukey_done);
                match res {
                    Ok(msg) => {
                        view.updates.retain(|u| u.stable_key() != ukey_done);
                        view.push_history(
                            HistoryKind::Update,
                            format!("升级工具链 {}", display_name),
                            msg.clone(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.sync_tray_status(cx);
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_console_toggle_btn(
        &self,
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let cnt = console_log_count();
        let active = self.roadmap.console_open;
        let label = if cnt > 99 {
            "日志 99+".to_string()
        } else if cnt > 0 {
            format!("日志 {}", cnt)
        } else {
            "日志".to_string()
        };
        div()
            .id(id)
            .cursor_pointer()
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(8.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(if active { p.accent_soft } else { p.surface })
            .border_1()
            .border_color(if active { p.accent } else { p.border })
            .text_size(px(11.0))
            .text_color(if active { p.accent_text } else { p.text_muted })
            .hover(|s| s.bg(p.surface_hover))
            .on_click(cx.listener(|this, _, _, cx| {
                this.roadmap.console_open = !this.roadmap.console_open;
                cx.notify();
            }))
            .child(label)
    }

    /// 底部可折叠原始控制台输出抽屉（实时展示 brew / 升级 / 迁移 / 工具链原始输出）。
    pub(crate) fn render_console_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.roadmap.console_open {
            return div().into_any_element();
        }
        let p = self.p();
        let logs = snapshot_console_logs();
        let count = logs.len();

        let recent: Vec<_> = logs.into_iter().rev().take(80).collect();

        div()
            .flex_shrink_0()
            .h(px(190.0))
            .rounded(px(10.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .px(px(12.0))
                    .py(px(7.0))
                    .bg(p.surface_elevated)
                    .border_b_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("实时控制台日志 (Console)"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .child(format!("最近 {} 条（倒序最新在上）", count)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-console-copy")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let txt = format_console_logs_plain();
                                        if txt.is_empty() {
                                            this.set_toast("当前尚无控制台输出", cx);
                                        } else {
                                            match copy_text_to_clipboard(&txt) {
                                                Ok(()) => {
                                                    this.set_toast("已复制控制台完整日志到剪贴板", cx)
                                                }
                                                Err(e) => this.set_toast(e, cx),
                                            }
                                        }
                                    }))
                                    .child("复制日志"),
                            )
                            .child(
                                div()
                                    .id("btn-console-clear")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(|_, _, _, cx| {
                                        clear_console_logs();
                                        cx.notify();
                                    }))
                                    .child("清空"),
                            )
                            .child(
                                div()
                                    .id("btn-console-close")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.roadmap.console_open = false;
                                        cx.notify();
                                    }))
                                    .child("收起"),
                            ),
                    ),
            )
            .child(
                div()
                    .id("console-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .bg(p.bg)
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .children(if recent.is_empty() {
                        vec![
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child("执行 Homebrew 升级、接管、清理、换机导入或工具链更新后，原始输出将实时显示在这里。")
                                .into_any_element(),
                        ]
                    } else {
                        recent
                            .into_iter()
                            .map(|entry| {
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(8.0))
                                    .text_size(px(11.0))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_color(p.text_subtle)
                                            .child(format!("[{}]", entry.tag)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .text_color(if entry.is_error {
                                                p.danger
                                            } else {
                                                p.text_muted
                                            })
                                            .child(entry.line),
                                    )
                                    .into_any_element()
                            })
                            .collect()
                    }),
            )
            .into_any_element()
    }

    /// 全局置顶悬浮 Toast 胶囊（位于所有模态弹窗与遮罩之上，顶部居中不挡任何底部按钮）。
    pub(crate) fn render_toast_banner(
        &self,
        msg: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let has_real_failure =
            msg.contains("失败") && !msg.contains("失败 0 项") && !msg.contains("失败 0 个");
        let tone = if has_real_failure
            || msg.contains("错误")
            || msg.contains("拒绝")
            || msg.contains("无法")
        {
            p.danger
        } else if msg.contains("警告") || msg.contains("请先") || msg.contains("仅支持") {
            p.warning
        } else {
            p.accent
        };
        div()
            .absolute()
            .top(px(16.0))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("toast-banner")
                    .occlude()
                    .cursor_pointer()
                    .max_w(px(620.0))
                    .px(px(14.0))
                    .py(px(9.0))
                    .rounded(px(10.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(tone)
                    .shadow_lg()
                    .text_size(px(12.0))
                    .text_color(p.text)
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toast = None;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(7.0))
                            .h(px(7.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(tone),
                    )
                    .child(div().flex_1().min_w(px(0.0)).overflow_hidden().child(msg))
                    .child(div().flex_shrink_0().text_color(p.text_subtle).child("×")),
            )
    }
}
