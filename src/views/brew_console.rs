use appcycle_core::HistoryKind;
use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::console_log::{
    clear_console_logs, console_log_count, copy_text_to_clipboard, format_console_logs_plain,
    snapshot_console_logs,
};
use appcycle_core::toolchain::upgrade_toolchain_item_to;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};

fn toast_has_failure(lower: &str) -> bool {
    let zh = lower.match_indices("失败").any(|(i, _)| {
        let phrase = &lower[i..];
        !phrase.starts_with("失败 0 项") && !phrase.starts_with("失败 0 个")
    });
    // 只忽略单独的零计数，不能让「10 failed」或另一处失败也失去警示。
    let en = lower.match_indices("failed").any(|(i, _)| {
        let Some(prefix) = lower[..i].strip_suffix("0 ") else {
            return true;
        };
        prefix.ends_with(|c: char| c.is_ascii_alphanumeric())
    });
    zh || en
        || lower.starts_with("invalid ")
        || lower.contains("格式无效")
        || [
            "错误",
            "拒绝",
            "无法",
            "已中止",
            "error",
            "denied",
            "rejected",
            "blocked",
            "aborted",
            "cannot ",
            "unable ",
            "could not ",
        ]
        .iter()
        .any(|word| lower.contains(*word))
}

impl AppCycleView {
    pub(crate) fn trigger_toolchain_upgrade(
        &mut self,
        ukey: String,
        pkg_spec: String,
        display_name: String,
        target_version: String,
        cx: &mut Context<Self>,
    ) {
        if self.active_updates.contains_key(&ukey) {
            return;
        }
        self.active_updates.insert(
            ukey.clone(),
            (
                0.25,
                i18n::progress_upgrading_tool(current_locale(), &display_name),
            ),
        );
        self.roadmap.console_open = true;
        cx.notify();

        let ukey_done = ukey.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { upgrade_toolchain_item_to(&pkg_spec, Some(&target_version)) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.active_updates.remove(&ukey_done);
                match res {
                    Ok(msg) => {
                        view.updates.retain(|u| u.stable_key() != ukey_done);
                        save_snapshot_cache(&appcycle_core::SystemSnapshot {
                            apps: view.apps.clone(),
                            updates: view.updates.clone(),
                            cleanup_items: view.cleanup_items.clone(),
                            startup_items: view.startup_items.clone(),
                            fda_granted: view.fda_granted,
                        });
                        view.push_history(
                            HistoryKind::Update,
                            i18n::history_upgrade_toolchain(loc, &display_name),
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
        let loc = crate::i18n::current_locale();
        let label = crate::i18n::shell::console_btn_label(loc, cnt);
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
        let loc = current_locale();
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
                                    .child(pick_for(loc, "实时控制台日志 (Console)", "Live Console")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .child(i18n::console_count(loc, count)),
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
                                        let loc = current_locale();
                                        let txt = format_console_logs_plain();
                                        if txt.is_empty() {
                                            this.set_toast(
                                                pick_for(
                                                    loc,
                                                    "当前尚无控制台输出",
                                                    "No console output yet",
                                                ),
                                                cx,
                                            );
                                        } else {
                                            match copy_text_to_clipboard(&txt) {
                                                Ok(()) => this.set_toast(
                                                    pick_for(
                                                        loc,
                                                        "已复制控制台完整日志到剪贴板",
                                                        "Copied full console log to clipboard",
                                                    ),
                                                    cx,
                                                ),
                                                Err(e) => this.set_toast(e, cx),
                                            }
                                        }
                                    }))
                                    .child(pick_for(loc, "复制日志", "Copy Log")),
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
                                    .child(i18n::btn_clear(loc)),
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
                                    .child(pick_for(loc, "收起", "Hide")),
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
                                .child(pick_for(
                                    loc,
                                    "执行 Homebrew 升级、接管、清理、换机导入或工具链更新后，原始输出将实时显示在这里。",
                                    "Raw output from Homebrew upgrades, adoption, cleanup, migration, and toolchain updates appears here in real time.",
                                ))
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
        let lower = msg.to_ascii_lowercase();
        let tone = if toast_has_failure(&lower) {
            p.danger
        } else if msg.contains("警告")
            || msg.contains("请先")
            || msg.contains("仅支持")
            || lower.contains("warning")
            || lower.contains("please ")
            || lower.contains("only ")
        {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aborted_operations_and_nonzero_failures_are_errors_in_both_languages() {
        for text in [
            "目标程序路径已变化，已中止操作。请刷新后重试。",
            "The executable changed. Operation aborted. Refresh and try again.",
            "Could not copy report",
            "已处理 10 项，失败 10 项",
            "10 failed",
            "0 failed, 20 failed",
            "Failed to write",
            "Invalid storage trend data at line 1, column 37",
            "空间趋势格式无效（第 1 行，第 37 列）",
        ] {
            assert!(toast_has_failure(&text.to_ascii_lowercase()), "{text}");
        }
        for text in [
            "0 failed",
            "4 updated (0 failed)",
            "失败 0 项",
            "失败 0 个",
            "已完成",
            "Exported to ~/Downloads/invalid cases.json",
        ] {
            assert!(!toast_has_failure(text), "{text}");
        }
    }
}
