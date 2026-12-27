use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, runtime as i18n_rt};
use crate::theme::Palette;

pub(crate) fn keycap(label: &str, p: Palette) -> impl IntoElement {
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(5.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .child(label.to_string())
}

pub(crate) fn format_cmd_key(key: &str) -> String {
    let k = if key == "," {
        ",".to_string()
    } else {
        key.to_uppercase()
    };
    format!("⌘ {}", k)
}

impl AppCycleView {
    pub(crate) fn render_shortcuts_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let s = &self.settings;
        let labels = i18n_rt::shortcut_row_labels(loc);
        let combos: [String; 17] = [
            format_cmd_key(&s.shortcut_search),
            format_cmd_key(&s.shortcut_rescan),
            format_cmd_key(&s.shortcut_settings),
            "⌘ W".into(),
            "⌘ Q".into(),
            "⌘ K".into(),
            "⌘ /".into(),
            "⌘ 1".into(),
            "⌘ 2".into(),
            "⌘ 3".into(),
            "⌘ 4".into(),
            "⌘ 5".into(),
            "⌘ 6".into(),
            "⌘ 7".into(),
            "↑ / ↓".into(),
            "Esc".into(),
            "⌘ A / C / X / V".into(),
        ];
        let rows: Vec<(&str, String)> = labels.into_iter().zip(combos).collect();

        div()
            .id("shortcuts-modal-backdrop")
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
                this.shortcuts_modal_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("shortcuts-modal-card")
                    .occlude()
                    .w(px(460.0))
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
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(loc, "键盘快捷键速查", "Keyboard Shortcuts")),
                            )
                            .child(div().text_size(px(11.0)).text_color(p.text_subtle).child(
                                if s.shortcuts_enabled {
                                    pick_for(loc, "按 Esc 或 ⌘/ 关闭", "Press Esc or ⌘/ to close")
                                } else {
                                    pick_for(loc, "已在设置中禁用", "Disabled in Settings")
                                },
                            )),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(10.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(7.0))
                            .children(rows.into_iter().map(|(label, combo)| {
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(p.text_muted)
                                            .child(label),
                                    )
                                    .child(keycap(&combo, p))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .id("shortcuts-goto-settings")
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .text_color(p.accent_text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.shortcuts_modal_open = false;
                                        this.nav = crate::app_view::NavSection::Settings;
                                        cx.notify();
                                    }))
                                    .child(pick_for(
                                        loc,
                                        "前往设置自定义键位 →",
                                        "Customize in Settings →",
                                    )),
                            )
                            .child(
                                div()
                                    .id("shortcuts-modal-close")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.shortcuts_modal_open = false;
                                        cx.notify();
                                    }))
                                    .child(pick_for(loc, "关闭", "Close")),
                            ),
                    ),
            )
    }
}
