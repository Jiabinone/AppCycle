use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::extensions::ExtensionItem;
use appcycle_core::extensions_clean::{
    export_extensions_json_to_downloads, format_extensions_markdown,
};
use appcycle_core::fs_utils::shorten_home;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};

pub(super) fn is_orphan_query_active(query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.starts_with("orphan:") || q.starts_with("孤儿:") || q.starts_with("孤儿：")
}

pub(super) fn next_orphan_toggle_query(current_query: &str) -> &'static str {
    if is_orphan_query_active(current_query) {
        ""
    } else {
        "orphan:"
    }
}

impl AppCycleView {
    pub(super) fn render_orphan_quick_filter_pill(
        &self,
        orphan_count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let active = is_orphan_query_active(&self.roadmap.extensions_search.query);
        let label = match loc {
            Locale::ZhHans => format!("仅看未匹配宿主 ({})", orphan_count),
            Locale::En => format!("Orphan Only ({})", orphan_count),
        };

        div()
            .id("ext-filter-orphan-only")
            .cursor_pointer()
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(9.0))
            .py(px(4.0))
            .rounded_full()
            .border_1()
            .border_color(p.warning)
            .bg(if active { p.warning } else { p.warning_soft })
            .text_size(px(11.0))
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if active { rgb(0x111216) } else { p.warning })
            .hover(|s| {
                if active {
                    s
                } else {
                    s.bg(p.warning).text_color(rgb(0x111216))
                }
            })
            .on_click(cx.listener(|this, _, window, cx| {
                let next = next_orphan_toggle_query(&this.roadmap.extensions_search.query);
                if !next.is_empty() {
                    this.roadmap.extensions_filter = None;
                }
                this.roadmap.extensions_search.query = next.to_string();
                this.roadmap.extensions_search.cursor = next.len();
                this.roadmap.extensions_search.marked_range = None;
                window.notify_text_input_changed(&this.focus_handle);
                cx.notify();
            }))
            .child(label)
            .into_any_element()
    }

    fn copy_extensions_markdown_action(&mut self, cx: &mut Context<Self>) {
        let items = self.filtered_extensions();
        if items.is_empty() {
            return;
        }
        let loc = current_locale();
        let count = items.len();
        let md = format_extensions_markdown(&items, loc);
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                match loc {
                    Locale::ZhHans => {
                        format!("已复制 {} 条扩展审计清单 (Markdown) 到剪贴板", count)
                    }
                    Locale::En => format!("Copied {} extensions (Markdown) to clipboard", count),
                },
                cx,
            ),
            Err(err) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制扩展清单失败：{}", err),
                    Locale::En => format!("Failed to copy extensions report: {}", err),
                },
                cx,
            ),
        }
    }

    fn export_extensions_json_action(&mut self, cx: &mut Context<Self>) {
        let items: Vec<ExtensionItem> = self.filtered_extensions();
        if items.is_empty() {
            return;
        }
        let count = items.len();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_extensions_json_to_downloads(&items) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(path) => {
                        let short = shorten_home(&path);
                        let title = pick_for(
                            loc,
                            "导出系统扩展安全审计 JSON",
                            "Export Extensions Audit JSON",
                        )
                        .to_string();
                        let detail = match loc {
                            Locale::ZhHans => format!("{} 条扩展 -> {}", count, short),
                            Locale::En => format!("{} extensions -> {}", count, short),
                        };
                        view.push_history(HistoryKind::Config, title, detail, None);
                        view.set_toast(
                            match loc {
                                Locale::ZhHans => format!("已导出扩展审计 JSON 至 {}", short),
                                Locale::En => {
                                    format!("Exported extensions audit JSON to {}", short)
                                }
                            },
                            cx,
                        );
                    }
                    Err(err) => view.set_toast(
                        match loc {
                            Locale::ZhHans => format!("导出扩展 JSON 失败：{}", err),
                            Locale::En => format!("Failed to export extensions JSON: {}", err),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(super) fn render_extensions_report_actions(
        &self,
        has_items: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();

        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id("btn-ext-copy-md")
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(8.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if has_items { p.border_strong } else { p.border })
                    .text_size(px(11.0))
                    .text_color(if has_items {
                        p.text_muted
                    } else {
                        p.text_subtle
                    })
                    .when(!has_items, |d| d.opacity(0.45))
                    .when(has_items, |d| {
                        d.cursor_pointer()
                            .hover(|s| {
                                s.bg(p.surface_hover)
                                    .border_color(p.accent)
                                    .text_color(p.text)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_extensions_markdown_action(cx);
                            }))
                    })
                    .child(pick_for(loc, "复制清单", "Copy MD")),
            )
            .child(
                div()
                    .id("btn-ext-export-json")
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(8.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if has_items { p.border_strong } else { p.border })
                    .text_size(px(11.0))
                    .text_color(if has_items {
                        p.text_muted
                    } else {
                        p.text_subtle
                    })
                    .when(!has_items, |d| d.opacity(0.45))
                    .when(has_items, |d| {
                        d.cursor_pointer()
                            .hover(|s| {
                                s.bg(p.surface_hover)
                                    .border_color(p.accent)
                                    .text_color(p.text)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_extensions_json_action(cx);
                            }))
                    })
                    .child(pick_for(loc, "导出 JSON", "Export JSON")),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orphan_quick_filter_detection_and_toggle_work() {
        assert!(!is_orphan_query_active(""));
        assert!(!is_orphan_query_active("chrome"));
        assert!(is_orphan_query_active("orphan:"));
        assert!(is_orphan_query_active(" ORPHAN:ql "));
        assert!(is_orphan_query_active("孤儿:"));
        assert!(is_orphan_query_active("孤儿：ql"));

        assert_eq!(next_orphan_toggle_query(""), "orphan:");
        assert_eq!(next_orphan_toggle_query("chrome"), "orphan:");
        assert_eq!(next_orphan_toggle_query("orphan:"), "");
        assert_eq!(next_orphan_toggle_query("orphan:ql"), "");
        assert_eq!(next_orphan_toggle_query("孤儿:"), "");
    }
}
