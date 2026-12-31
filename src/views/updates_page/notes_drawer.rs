use std::cell::RefCell;
use std::collections::HashSet;

use appcycle_core::UpdateItem;
use appcycle_core::i18n::Locale;
use appcycle_core::updates_report::notes::{
    build_update_notes_preview, clean_inline_notes_text, format_update_item_brief_markdown,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, updates as i18n};
use crate::ui::badge;

thread_local! {
    static EXPANDED_NOTES: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

pub(super) fn is_notes_expanded(stable_key: &str) -> bool {
    EXPANDED_NOTES.with(|set| set.borrow().contains(stable_key))
}

pub(super) fn toggle_notes_expanded(stable_key: &str) {
    EXPANDED_NOTES.with(|set| {
        let mut guard = set.borrow_mut();
        if !guard.remove(stable_key) {
            guard.insert(stable_key.to_string());
        }
    });
}

pub(super) fn clean_inline_notes(raw: &str) -> String {
    clean_inline_notes_text(raw)
}

impl AppCycleView {
    pub(super) fn render_update_notes_toggle_btn(
        &self,
        item: &UpdateItem,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let ukey = item.stable_key();
        let expanded = is_notes_expanded(&ukey);

        div()
            .id(("upd-notes-toggle", item.id))
            .cursor_pointer()
            .px(px(9.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(if expanded { p.accent_soft } else { p.surface })
            .border_1()
            .border_color(if expanded { p.accent } else { p.border })
            .text_size(px(11.0))
            .font_weight(if expanded {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .whitespace_nowrap()
            .text_color(if expanded {
                p.accent_text
            } else {
                p.text_muted
            })
            .hover(|s| if expanded { s } else { s.bg(p.surface_hover) })
            .on_click(cx.listener(move |_, _, _, cx| {
                toggle_notes_expanded(&ukey);
                cx.notify();
            }))
            .child(if expanded {
                pick_for(loc, "收起", "Hide")
            } else {
                pick_for(loc, "详情", "Details")
            })
    }

    pub(super) fn render_update_notes_drawer(
        &self,
        item: &UpdateItem,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let preview = build_update_notes_preview(item, loc);
        let item_for_copy = item.clone();
        let name_for_open = item.name.clone();

        div()
            .w_full()
            .rounded(px(10.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_wrap()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(loc, "变更说明", "Release Notes")),
                            )
                            .when(preview.has_security_hint, |d| {
                                d.child(badge(
                                    pick_for(loc, "安全更新", "Security"),
                                    p.warning_soft,
                                    p.warning,
                                ))
                            })
                            .when(preview.has_breaking_hint, |d| {
                                d.child(badge(
                                    pick_for(loc, "注意变更", "Breaking"),
                                    p.danger_soft,
                                    p.danger,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when_some(preview.release_page_url.clone(), |d, url| {
                                let nm = name_for_open.clone();
                                d.child(
                                    div()
                                        .id(("upd-release-page", item.id))
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.5))
                                        .rounded(px(7.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .whitespace_nowrap()
                                        .text_color(p.text)
                                        .hover(|s| s.bg(p.surface_hover))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let cur_loc = current_locale();
                                            match appcycle_core::update_verify::open_https_url(&url)
                                            {
                                                Ok(()) => {
                                                    let msg = if cur_loc == Locale::ZhHans {
                                                        format!("已在浏览器打开 {nm} 官方发布页")
                                                    } else {
                                                        format!("Opened release page for {nm}")
                                                    };
                                                    this.set_toast(msg, cx);
                                                }
                                                Err(e) => this.set_toast(e, cx),
                                            }
                                        }))
                                        .child(pick_for(loc, "打开发布页 ↗", "Release Page ↗")),
                                )
                            })
                            .child(
                                div()
                                    .id(("upd-copy-brief", item.id))
                                    .cursor_pointer()
                                    .px(px(9.0))
                                    .py(px(4.5))
                                    .rounded(px(7.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .whitespace_nowrap()
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let cur_loc = current_locale();
                                        let md = format_update_item_brief_markdown(
                                            &item_for_copy,
                                            cur_loc,
                                        );
                                        match appcycle_core::process::copy_to_clipboard(&md) {
                                            Ok(()) => {
                                                let msg = if cur_loc == Locale::ZhHans {
                                                    format!(
                                                        "已复制 {} 变更信息到剪贴板",
                                                        item_for_copy.name
                                                    )
                                                } else {
                                                    format!(
                                                        "Copied release info for {}",
                                                        item_for_copy.name
                                                    )
                                                };
                                                this.set_toast(msg, cx);
                                            }
                                            Err(e) => this.set_toast(
                                                i18n::toast_action_failed(cur_loc, &e),
                                                cx,
                                            ),
                                        }
                                    }))
                                    .child(pick_for(loc, "复制信息", "Copy Info")),
                            ),
                    ),
            )
            .when(preview.bullets.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.text_muted)
                        .child(preview.clean_summary.clone()),
                )
            })
            .when(!preview.bullets.is_empty(), |d| {
                d.child(div().flex().flex_col().gap(px(4.0)).children(
                    preview.bullets.into_iter().map(|bullet| {
                        div()
                            .flex()
                            .items_start()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.0))
                                    .text_color(p.text_subtle)
                                    .child("•"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .child(bullet),
                            )
                    }),
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_notes_expanded_toggles_state_by_stable_key() {
        let key = "Homebrew:test-notes-drawer-item";
        assert!(!is_notes_expanded(key));
        toggle_notes_expanded(key);
        assert!(is_notes_expanded(key));
        toggle_notes_expanded(key);
        assert!(!is_notes_expanded(key));
    }
}
