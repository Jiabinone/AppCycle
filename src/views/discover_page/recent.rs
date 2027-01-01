use appcycle_core::discover::DiscoverSource;
use appcycle_core::discover_hot::{get_hot_keyword_chips, remove_search_keyword};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, InteractiveElement, MouseButton, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for, updates as i18n};

fn removal_notice(changed: bool, loc: Locale) -> &'static str {
    if changed {
        pick_for(loc, "已移除这条搜索记录", "Removed from recent searches")
    } else {
        pick_for(loc, "该记录已移除", "Already removed from recent searches")
    }
}

impl AppCycleView {
    pub(super) fn render_keyword_rows(&self, cx: &mut Context<Self>) -> Div {
        let loc = current_locale();
        let p = self.p();
        let chips = get_hot_keyword_chips(6);
        let first_hot = chips.partition_point(|(_, recent)| *recent);
        let (history, trending) = chips.split_at(first_hot);
        let mut rows = div().flex().flex_wrap().items_center().gap(px(12.0));
        for (recent, group) in [(true, history), (false, trending)] {
            if group.is_empty() {
                continue;
            }
            let label = if recent {
                pick_for(loc, "最近搜索", "Recent")
            } else {
                i18n::label_hot_keywords(loc).trim_end_matches(':')
            };
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(label),
                );
            for (i, (word, _)) in group.iter().enumerate() {
                row = row.child(self.keyword_chip(i, word, recent, cx));
            }
            rows = rows.child(row);
        }
        rows
    }

    fn keyword_chip(&self, i: usize, word: &str, recent: bool, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let search = word.to_owned();
        let label = word.to_owned();
        let id = if recent {
            "discover-recent"
        } else {
            "discover-hot"
        };
        let (bg, fg) = if recent {
            (p.accent_soft, p.accent_text)
        } else {
            (p.surface_elevated, p.text_muted)
        };
        // 搜索与移除是两个独立的点击区域，移除不改动输入框和当前结果。
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .rounded(px(7.0))
            .bg(bg)
            .border_1()
            .border_color(if recent { p.accent } else { p.border })
            .child(
                div()
                    .id((id, i))
                    .cursor_pointer()
                    .max_w(px(166.0))
                    .pl(px(9.0))
                    .pr(px(if recent { 3.0 } else { 9.0 }))
                    .py(px(4.0))
                    .text_size(px(11.0))
                    .text_color(fg)
                    .truncate()
                    .hover(|s| s.text_color(p.text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.clear_text_selection();
                        this.discover_query = search.clone();
                        this.discover_cursor = this.discover_query.len();
                        this.discover_marked_range = None;
                        this.discover_source = DiscoverSource::All;
                        this.submit_discover_search(cx);
                    }))
                    .child(label),
            )
            .when(recent, |d| {
                let remove = word.to_owned();
                d.child(
                    div()
                        .id(("discover-forget", i))
                        .cursor_pointer()
                        .flex_shrink_0()
                        .w(px(22.0))
                        .h(px(22.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .text_color(p.accent_text)
                        .hover(|s| s.bg(p.danger_soft).text_color(p.danger))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            match remove_search_keyword(&remove) {
                                Ok(changed) => {
                                    this.set_toast(removal_notice(changed, current_locale()), cx);
                                }
                                Err(err) => this.set_toast(err, cx),
                            }
                        }))
                        .child("×"),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_removing_a_term_from_stale_history_in_both_languages() {
        for loc in [Locale::ZhHans, Locale::En] {
            assert_ne!(removal_notice(true, loc), removal_notice(false, loc));
            assert!(!removal_notice(true, loc).is_empty());
        }
    }
}
