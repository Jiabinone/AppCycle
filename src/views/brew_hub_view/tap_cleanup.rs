use std::cell::RefCell;
use std::path::Path;
use std::process::Command;

use appcycle_core::HistoryKind;
use appcycle_core::brew_manage::{
    BrewCleanupPreview, is_core_official_tap, preview_brew_cleanup, tap_github_url, untap_brew_repo,
};
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::i18n::Locale;
use appcycle_core::plist_safe::sanitize_terminal_text;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use super::pin_info::{hstack, row_card, txt};
use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

const MAX_CLEANUP_PREVIEW_LINES: usize = 12;

#[derive(Default)]
struct BrewTapCleanupUiState {
    cleanup_preview_open: bool,
    cleanup_preview_loading: bool,
    cleanup_preview: Option<Result<BrewCleanupPreview, String>>,
    pending_untap: Option<String>,
    untap_busy: Option<String>,
}

thread_local! {
    static TAP_CLEANUP_UI: RefCell<BrewTapCleanupUiState> = RefCell::new(BrewTapCleanupUiState::default());
}

fn pill_btn(id: impl Into<SharedString>, label: impl Into<String>, p: Palette) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .text_size(px(11.0))
        .text_color(p.text_muted)
        .hover(move |s| s.border_color(p.accent).text_color(p.text))
        .child(label.into())
}

pub(super) fn format_preview_entry(entry: &str) -> String {
    let clean = sanitize_terminal_text(entry.trim());
    shorten_home(Path::new(&clean))
}

pub(super) fn cleanup_count_badge(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 项待清理"),
        Locale::En => {
            let noun = if count == 1 { "item" } else { "items" };
            format!("{count} {noun}")
        }
    }
}

pub(super) fn format_remaining_hint(remaining: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("… 另有 +{remaining} 项（仅预览前 12 条）"),
        Locale::En => format!("… +{remaining} more (showing first 12)"),
    }
}

pub(super) fn copy_tap_toast(tap: &str, res: &Result<(), String>, loc: Locale) -> String {
    let clean = sanitize_terminal_text(tap);
    match res {
        Ok(()) => match loc {
            Locale::ZhHans => format!("已复制 Tap 名称：{clean}"),
            Locale::En => format!("Copied tap name: {clean}"),
        },
        Err(e) => match loc {
            Locale::ZhHans => format!("复制 Tap 名称失败：{}", sanitize_terminal_text(e)),
            Locale::En => format!("Failed to copy tap name: {}", sanitize_terminal_text(e)),
        },
    }
}

fn open_github_url(url: &str, loc: Locale) -> String {
    let safe_url = sanitize_terminal_text(url);
    if !safe_url.starts_with("https://github.com/") {
        return pick_for(
            loc,
            "无效的 GitHub 仓库链接",
            "Invalid GitHub repository URL",
        )
        .to_string();
    }
    match Command::new("/usr/bin/open").arg(&safe_url).spawn() {
        Ok(_) => match loc {
            Locale::ZhHans => format!("已在浏览器打开 {safe_url}"),
            Locale::En => format!("Opened {safe_url} in browser"),
        },
        Err(e) => match loc {
            Locale::ZhHans => format!("打开 GitHub 失败：{e}"),
            Locale::En => format!("Failed to open GitHub: {e}"),
        },
    }
}

impl AppCycleView {
    pub(super) fn trigger_managed_brew_untap(&mut self, tap: String, cx: &mut Context<Self>) {
        let already_untapping = TAP_CLEANUP_UI.with(|s| s.borrow().untap_busy.is_some());
        if self.roadmap.brew_hub.busy_msg.is_some() || already_untapping {
            self.set_toast(i18n::toast_task_busy(current_locale()), cx);
            return;
        }
        let loc = current_locale();
        TAP_CLEANUP_UI.with(|s| {
            let mut st = s.borrow_mut();
            st.pending_untap = None;
            st.untap_busy = Some(tap.clone());
        });
        self.roadmap.brew_hub.busy_msg = Some(i18n::busy_untap(loc, &tap));
        self.roadmap.console_open = true;
        cx.notify();

        let tap_bg = tap.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { untap_brew_repo(&tap_bg) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                TAP_CLEANUP_UI.with(|s| {
                    let mut st = s.borrow_mut();
                    if st.untap_busy.as_deref() == Some(tap.as_str()) {
                        st.untap_busy = None;
                    }
                });
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Uninstall,
                            msg.clone(),
                            i18n::tab_brew_console(loc).into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_untap_failed(loc, &e), cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn trigger_brew_cleanup_preview(&mut self, cx: &mut Context<Self>) {
        let should_spawn = TAP_CLEANUP_UI.with(|s| {
            let mut st = s.borrow_mut();
            st.cleanup_preview_open = true;
            if st.cleanup_preview_loading {
                return false;
            }
            st.cleanup_preview_loading = true;
            st.cleanup_preview = None;
            true
        });
        cx.notify();
        if !should_spawn {
            return;
        }

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { preview_brew_cleanup() })
                .await;
            let _ = this.update(cx, |_view, cx| {
                TAP_CLEANUP_UI.with(|s| {
                    let mut st = s.borrow_mut();
                    st.cleanup_preview_loading = false;
                    st.cleanup_preview = Some(res);
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_brew_taps_rows_managed(
        &self,
        taps: &[&String],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (p, loc) = (self.p(), current_locale());
        let (pending_untap, untap_busy) = TAP_CLEANUP_UI.with(|s| {
            let st = s.borrow();
            (st.pending_untap.clone(), st.untap_busy.clone())
        });

        taps.iter()
            .enumerate()
            .map(|(i, tap)| {
                let tap_str = (*tap).clone();
                let official = is_core_official_tap(&tap_str);
                let gh_url = tap_github_url(&tap_str);
                let tap_copy = tap_str.clone();
                let is_busy = untap_busy.as_deref() == Some(tap_str.as_str());
                let is_pending = !is_busy && pending_untap.as_deref() == Some(tap_str.as_str());

                let mut actions = hstack(6.0).flex_shrink_0();
                if let Some(url) = gh_url {
                    actions = actions.child(
                        pill_btn(format!("brew-tap-gh-{i}"), "GitHub ↗", p).on_click(cx.listener(
                            move |this, _, _, cx| {
                                let msg = open_github_url(&url, current_locale());
                                this.set_toast(msg, cx);
                            },
                        )),
                    );
                }
                actions = actions.child(
                    pill_btn(
                        format!("brew-tap-copy-{i}"),
                        pick_for(loc, "复制", "Copy"),
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let loc = current_locale();
                        let res = copy_text_to_clipboard(&tap_copy);
                        this.set_toast(copy_tap_toast(&tap_copy, &res, loc), cx);
                    })),
                );

                let tail: AnyElement = if official {
                    badge(
                        pick_for(loc, "受保护", "Protected"),
                        p.surface_elevated,
                        p.text_subtle,
                    )
                    .into_any_element()
                } else if is_busy {
                    badge(
                        pick_for(loc, "移除中…", "Untapping…"),
                        p.warning_soft,
                        p.warning,
                    )
                    .into_any_element()
                } else if is_pending {
                    let tap_confirm = tap_str.clone();
                    hstack(6.0)
                        .flex_shrink_0()
                        .child(
                            pill_btn(
                                format!("brew-tap-confirm-{i}"),
                                pick_for(loc, "确认移除", "Confirm"),
                                p,
                            )
                            .bg(p.danger_soft)
                            .border_color(p.danger)
                            .text_color(p.danger)
                            .hover(move |s| s.border_color(p.danger).text_color(p.danger))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.trigger_managed_brew_untap(tap_confirm.clone(), cx);
                                },
                            )),
                        )
                        .child(
                            pill_btn(
                                format!("brew-tap-cancel-{i}"),
                                pick_for(loc, "取消", "Cancel"),
                                p,
                            )
                            .on_click(cx.listener(
                                |_this, _, _, cx| {
                                    TAP_CLEANUP_UI.with(|s| s.borrow_mut().pending_untap = None);
                                    cx.notify();
                                },
                            )),
                        )
                        .into_any_element()
                } else {
                    let tap_rm = tap_str.clone();
                    pill_btn(
                        format!("brew-tap-rm-{i}"),
                        pick_for(loc, "移除", "Untap"),
                        p,
                    )
                    .bg(p.danger_soft)
                    .border_color(p.danger)
                    .text_color(p.danger)
                    .hover(move |s| s.border_color(p.danger).text_color(p.danger))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.roadmap.brew_hub.busy_msg.is_some() {
                            this.set_toast(i18n::toast_task_busy(current_locale()), cx);
                            return;
                        }
                        TAP_CLEANUP_UI.with(|s| {
                            s.borrow_mut().pending_untap = Some(tap_rm.clone());
                        });
                        cx.notify();
                    }))
                    .into_any_element()
                };

                row_card(("brew-tap", i), p)
                    .gap(px(10.0))
                    .child(
                        hstack(8.0)
                            .child(if official {
                                badge(
                                    pick_for(loc, "官方源", "Official"),
                                    p.accent_soft,
                                    p.accent_text,
                                )
                            } else {
                                badge(pick_for(loc, "第三方", "Custom"), p.warning_soft, p.warning)
                            })
                            .child(
                                txt(12.0, p.text, sanitize_terminal_text(&tap_str))
                                    .font_weight(FontWeight::MEDIUM),
                            ),
                    )
                    .child(actions.child(tail))
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn render_brew_cleanup_preview_button(
        &self,
        cache_str: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (p, loc) = (self.p(), current_locale());
        let (open, loading) = TAP_CLEANUP_UI.with(|s| {
            let st = s.borrow();
            (st.cleanup_preview_open, st.cleanup_preview_loading)
        });
        let label = if loading {
            pick_for(loc, "预演中…", "Previewing…").to_string()
        } else {
            i18n::btn_clean_cache(loc, cache_str)
        };
        let (bg, border, fg) = if loading || open {
            (p.accent_soft, p.accent, p.accent_text)
        } else {
            (p.surface_elevated, p.border_strong, p.text)
        };

        div()
            .id("btn-brew-cleanup")
            .cursor_pointer()
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(11.0))
            .text_color(fg)
            .hover(move |s| s.border_color(p.accent))
            .on_click(cx.listener(|this, _, _, cx| {
                this.trigger_brew_cleanup_preview(cx);
            }))
            .child(label)
            .into_any_element()
    }

    pub(super) fn render_brew_cleanup_preview_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (open, loading, preview) = TAP_CLEANUP_UI.with(|s| {
            let st = s.borrow();
            (
                st.cleanup_preview_open,
                st.cleanup_preview_loading,
                st.cleanup_preview.clone(),
            )
        });
        if !open {
            return None;
        }

        let (p, loc) = (self.p(), current_locale());
        let busy = self.roadmap.brew_hub.busy_msg.is_some();

        let status_badge = if loading {
            badge(
                pick_for(loc, "扫描中…", "Scanning…"),
                p.accent_soft,
                p.accent_text,
            )
        } else {
            match &preview {
                Some(Ok(prev)) if prev.total_count == 0 => {
                    badge(pick_for(loc, "已干净", "Clean"), p.success_soft, p.success)
                }
                Some(Ok(prev)) => badge(
                    cleanup_count_badge(prev.total_count, loc),
                    p.warning_soft,
                    p.warning,
                ),
                Some(Err(_)) => badge(
                    pick_for(loc, "预演失败", "Preview Failed"),
                    p.danger_soft,
                    p.danger,
                ),
                None => badge(
                    pick_for(loc, "待扫描", "Ready"),
                    p.surface_elevated,
                    p.text_muted,
                ),
            }
        };

        let can_run = matches!(preview, Some(Ok(ref prev)) if prev.total_count > 0);
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        txt(
                            13.0,
                            p.text,
                            pick_for(loc, "缓存清理干跑预演", "Cache Cleanup Dry-Run Preview"),
                        )
                        .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(status_badge),
            )
            .child(
                hstack(6.0)
                    .flex_shrink_0()
                    .when(can_run, |d| {
                        d.child(
                            pill_btn(
                                "btn-brew-cleanup-confirm",
                                pick_for(loc, "确认执行清理", "Run Cleanup"),
                                p,
                            )
                            .bg(if busy {
                                p.surface_elevated
                            } else {
                                p.warning_soft
                            })
                            .border_color(if busy { p.border } else { p.warning })
                            .text_color(if busy { p.text_subtle } else { p.warning })
                            .hover(move |s| s.border_color(p.warning).text_color(p.warning))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.roadmap.brew_hub.busy_msg.is_some() {
                                    this.set_toast(i18n::toast_task_busy(current_locale()), cx);
                                    return;
                                }
                                TAP_CLEANUP_UI.with(|s| {
                                    let mut st = s.borrow_mut();
                                    st.cleanup_preview_open = false;
                                    st.cleanup_preview = None;
                                });
                                this.trigger_brew_cleanup(cx);
                            })),
                        )
                    })
                    .child(
                        pill_btn("btn-brew-cleanup-close", pick_for(loc, "收起", "Close"), p)
                            .on_click(cx.listener(|_this, _, _, cx| {
                                TAP_CLEANUP_UI
                                    .with(|s| s.borrow_mut().cleanup_preview_open = false);
                                cx.notify();
                            })),
                    ),
            );

        let body: AnyElement = if loading {
            txt(
                12.0,
                p.text_muted,
                pick_for(
                    loc,
                    "正在执行 brew cleanup --dry-run --prune=all 预演可清理项…",
                    "Running brew cleanup --dry-run --prune=all to preview removable items…",
                ),
            )
            .into_any_element()
        } else {
            match preview {
                Some(Err(err)) => div()
                    .rounded(px(8.0))
                    .bg(p.danger_soft)
                    .border_1()
                    .border_color(p.danger)
                    .p(px(10.0))
                    .text_size(px(12.0))
                    .text_color(p.danger)
                    .child(sanitize_terminal_text(&err))
                    .into_any_element(),
                Some(Ok(prev)) if prev.total_count == 0 => txt(
                    12.0,
                    p.text_muted,
                    pick_for(
                        loc,
                        "当前缓存已干净，无需清理。",
                        "Cache is already clean. Nothing to remove.",
                    ),
                )
                .into_any_element(),
                Some(Ok(prev)) => {
                    let count_line = match loc {
                        Locale::ZhHans => format!(
                            "预计移除 {} 个旧版本 Cellar 残留或下载缓存条目",
                            prev.total_count
                        ),
                        Locale::En => format!(
                            "{} stale Cellar or download cache item(s) would be removed",
                            prev.total_count
                        ),
                    };
                    let preview_rows = prev
                        .entries
                        .iter()
                        .take(MAX_CLEANUP_PREVIEW_LINES)
                        .enumerate()
                        .map(|(idx, item)| {
                            div()
                                .id(("brew-cleanup-preview-item", idx))
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .child(format_preview_entry(item))
                        });
                    let remaining = prev.total_count.saturating_sub(MAX_CLEANUP_PREVIEW_LINES);

                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.0))
                                .child(txt(12.0, p.text, count_line))
                                .when_some(prev.summary_hint, |d, hint| {
                                    d.child(badge(
                                        sanitize_terminal_text(&hint),
                                        p.accent_soft,
                                        p.accent_text,
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .id("brew-cleanup-preview-scroll")
                                .max_h(px(210.0))
                                .overflow_y_scroll()
                                .rounded(px(8.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .p(px(10.0))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .children(preview_rows)
                                .when(remaining > 0, |d| {
                                    d.child(txt(
                                        11.0,
                                        p.text_subtle,
                                        format_remaining_hint(remaining, loc),
                                    ))
                                }),
                        )
                        .into_any_element()
                }
                None => txt(
                    12.0,
                    p.text_muted,
                    pick_for(
                        loc,
                        "点击上方「预览清理」开始扫描。",
                        "Click Preview Cleanup above to scan.",
                    ),
                )
                .into_any_element(),
            }
        };

        Some(
            card(p)
                .flex_shrink_0()
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(header)
                .child(body)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_preview_helpers_format_bilingual_labels_and_sanitize() {
        assert_eq!(cleanup_count_badge(3, Locale::ZhHans), "3 项待清理");
        assert_eq!(cleanup_count_badge(1, Locale::En), "1 item");
        assert_eq!(cleanup_count_badge(5, Locale::En), "5 items");

        assert!(format_remaining_hint(7, Locale::ZhHans).contains("+7"));
        assert!(format_remaining_hint(7, Locale::En).contains("+7"));

        let ok_zh = copy_tap_toast("oven-sh/bun", &Ok(()), Locale::ZhHans);
        assert!(ok_zh.contains("oven-sh/bun"));
        let err_en = copy_tap_toast("oven-sh/bun", &Err("pbcopy\x1b[31m".into()), Locale::En);
        assert!(err_en.contains("Failed") && !err_en.contains('\x1b'));

        let sanitized = format_preview_entry("  /opt/homebrew/Cellar/node/20\x1b[0m  ");
        assert_eq!(sanitized, "/opt/homebrew/Cellar/node/20");
    }
}
