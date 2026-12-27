use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{AppLanguage, settings as i18n_set};
use crate::theme::Palette;
use crate::views::settings_page::settings_group;
use crate::views::shortcuts_modal::{format_cmd_key, keycap};

impl AppCycleView {
    pub(crate) fn render_language_setting_row(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let loc = crate::i18n::current_locale();
        let current = self.settings.language;
        let opts = [
            ("lang-system", AppLanguage::System),
            ("lang-zh", AppLanguage::ZhHans),
            ("lang-en", AppLanguage::En),
        ];
        div()
            .py(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child(i18n_set::language_title(loc)),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(i18n_set::language_desc(loc)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(6.0))
                    .children(opts.into_iter().map(|(id, opt)| {
                        let active = current == opt;
                        div()
                            .id(id)
                            .cursor_pointer()
                            .whitespace_nowrap()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(if active {
                                p.accent_soft
                            } else {
                                p.surface_elevated
                            })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .text_size(px(11.0))
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active { p.accent_text } else { p.text_muted })
                            .hover(|st| st.border_color(p.accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.language = opt;
                                this.apply_language_change(cx);
                                let active_loc = crate::i18n::current_locale();
                                this.set_toast(
                                    i18n_set::language_switched_toast(opt, active_loc),
                                    cx,
                                );
                            }))
                            .child(i18n_set::language_option_label(opt, loc))
                    })),
            )
            .into_any_element()
    }

    pub(crate) fn render_shortcuts_settings_section(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let loc = crate::i18n::current_locale();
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
                                this.set_toast(
                                    i18n_set::shortcut_press_toast(crate::i18n::current_locale()),
                                    cx,
                                );
                            }
                            cx.notify();
                        }))
                        .child(if is_recording {
                            i18n_set::shortcut_recording(loc).to_string()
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
                    .child(keycap(i18n_set::keycap_switch_pages(loc), p))
                    .child(keycap(i18n_set::keycap_cheat_sheet(loc), p))
                    .child(keycap(i18n_set::keycap_select_app(loc), p))
                    .child(keycap(i18n_set::keycap_esc(loc), p)),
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
                            .child(i18n_set::btn_open_cheat_sheet(loc)),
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
                                this.set_toast(
                                    i18n_set::shortcuts_reset_toast(crate::i18n::current_locale()),
                                    cx,
                                );
                            }))
                            .child(i18n_set::btn_restore_shortcuts(loc)),
                    ),
            )
            .into_any_element();

        settings_group(
            i18n_set::group_shortcuts(loc),
            vec![
                self.setting_toggle_row(
                    "set-shortcuts-enabled",
                    i18n_set::shortcuts_enable_title(loc),
                    i18n_set::shortcuts_enable_desc(loc),
                    Some(i18n_set::shortcuts_enable_tag(loc)),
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
                    i18n_set::shortcut_search_title(loc),
                    i18n_set::shortcut_search_desc(loc),
                    &s.shortcut_search,
                ),
                make_recorder_row(
                    "rec-shortcut-rescan",
                    "rescan",
                    i18n_set::shortcut_rescan_title(loc),
                    i18n_set::shortcut_rescan_desc(loc),
                    &s.shortcut_rescan,
                ),
                make_recorder_row(
                    "rec-shortcut-settings",
                    "settings",
                    i18n_set::shortcut_settings_title(loc),
                    i18n_set::shortcut_settings_desc(loc),
                    &s.shortcut_settings,
                ),
                quick_ref_row,
            ],
            p,
        )
    }

    pub(crate) fn render_disable_trash_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = crate::i18n::current_locale();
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
                            .child(i18n_set::disable_trash_title(loc)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(i18n_set::disable_trash_body(loc)),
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
                            .child(i18n_set::disable_trash_warn(loc)),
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
                                    .child(i18n_set::disable_trash_keep(loc)),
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
                                            i18n_set::disable_trash_toast(
                                                crate::i18n::current_locale(),
                                            ),
                                            cx,
                                        );
                                    }))
                                    .child(i18n_set::disable_trash_confirm(loc)),
                            ),
                    ),
            )
    }
}
