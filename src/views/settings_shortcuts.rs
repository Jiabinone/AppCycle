use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::views::settings_page::settings_group;
use crate::views::shortcuts_modal::{format_cmd_key, keycap};

impl AppCycleView {
    pub(crate) fn render_shortcuts_settings_section(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let s = &self.settings;

        let make_recorder_row = |elem_id: &'static str,
                                 slot: &'static str,
                                 title: &'static str,
                                 desc: &'static str,
                                 current: &str| {
            let is_recording = self.recording_shortcut == Some(slot);
            let combo = format_cmd_key(current);
            div()
                .px(px(16.0))
                .py(px(12.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child(desc),
                        ),
                )
                .child(
                    div()
                        .id(elem_id)
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(7.0))
                        .bg(if is_recording {
                            p.accent_soft
                        } else {
                            p.surface_elevated
                        })
                        .border_1()
                        .border_color(if is_recording {
                            p.accent
                        } else {
                            p.border_strong
                        })
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if is_recording { p.accent_text } else { p.text })
                        .hover(|st| st.border_color(p.accent))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if this.recording_shortcut == Some(slot) {
                                this.recording_shortcut = None;
                            } else {
                                this.recording_shortcut = Some(slot);
                                this.search_focused = false;
                                this.focus_handle.focus(window, cx);
                                this.set_toast("请按下新的 ⌘ + 键位（按 Esc 取消录制）", cx);
                            }
                            cx.notify();
                        }))
                        .child(if is_recording {
                            "按下 ⌘ + 键…".to_string()
                        } else {
                            combo
                        }),
                )
                .into_any_element()
        };

        let quick_ref_row = div()
            .px(px(16.0))
            .py(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(keycap("⌘ 1~7 切页", p))
                    .child(keycap("⌘ / 速查", p))
                    .child(keycap("↑ / ↓ 选应用", p))
                    .child(keycap("Esc 取消/清空", p)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-open-shortcuts-modal")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(7.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .hover(|st| st.border_color(p.accent))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.shortcuts_modal_open = true;
                                cx.notify();
                            }))
                            .child("打开速查"),
                    )
                    .child(
                        div()
                            .id("btn-reset-shortcuts")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(7.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .hover(|st| st.border_color(p.accent))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.recording_shortcut = None;
                                this.settings.shortcuts_enabled = true;
                                this.settings.shortcut_search = "f".into();
                                this.settings.shortcut_rescan = "r".into();
                                this.settings.shortcut_settings = ",".into();
                                this.save_settings(cx);
                                this.set_toast("已恢复默认快捷键", cx);
                            }))
                            .child("恢复默认"),
                    ),
            )
            .into_any_element();

        settings_group(
            "键盘快捷键",
            vec![
                self.setting_toggle_row(
                    "set-shortcuts-enabled",
                    "启用应用内快捷键",
                    "关闭后将忽略 ⌘F / ⌘R / ⌘1~7 / ↑↓ 等快捷键（保留搜索框基础编辑）。",
                    Some("支持 ⌘/ 速查"),
                    s.shortcuts_enabled,
                    p,
                    cx.listener(|this, _, _, cx| {
                        this.settings.shortcuts_enabled = !this.settings.shortcuts_enabled;
                        this.recording_shortcut = None;
                        this.save_settings(cx);
                    }),
                ),
                make_recorder_row(
                    "rec-shortcut-search",
                    "search",
                    "聚焦并全选搜索框",
                    "点击右侧键帽可录制新快捷键。",
                    &s.shortcut_search,
                ),
                make_recorder_row(
                    "rec-shortcut-rescan",
                    "rescan",
                    "重新扫描本机应用",
                    "触发全量扫描与更新检测。",
                    &s.shortcut_rescan,
                ),
                make_recorder_row(
                    "rec-shortcut-settings",
                    "settings",
                    "打开设置页面",
                    "从任意页面快速进入设置。",
                    &s.shortcut_settings,
                ),
                quick_ref_row,
            ],
            p,
        )
    }

    pub(crate) fn render_disable_trash_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        div()
            .id("disable-trash-backdrop")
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
                this.confirm_disable_trash_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("disable-trash-card")
                    .occlude()
                    .w(px(440.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.danger)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.danger)
                            .child("确认关闭废纸篓保护？"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child("关闭后，卸载应用、清理缓存与安装包将直接永久删除文件，无法从废纸篓还原。系统核心白名单仍会保持锁定。"),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.warning_soft)
                            .border_1()
                            .border_color(p.warning)
                            .text_size(px(11.0))
                            .text_color(p.warning)
                            .child("提示：若无特殊释放空间需求，建议保持开启废纸篓保护，随时可在设置中重新打开。"),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("disable-trash-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_disable_trash_open = false;
                                        cx.notify();
                                    }))
                                    .child("保持开启（推荐）"),
                            )
                            .child(
                                div()
                                    .id("disable-trash-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_disable_trash_open = false;
                                        this.settings.use_trash = false;
                                        this.save_settings(cx);
                                        this.set_toast(
                                            "已切换为永久删除模式，删除操作将无法还原",
                                            cx,
                                        );
                                    }))
                                    .child("确认永久删除模式"),
                            ),
                    ),
            )
    }
}
