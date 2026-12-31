use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use appcycle_core::cleanup::{
    CleanupChildEntry, CleanupPeekSnapshot, format_cleanup_report_markdown, peek_cleanup_target,
};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{CleanupItem, CleanupKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, cleanup as i18n, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, progress_bar};

const DEFAULT_PEEK_MAX_CHILDREN: usize = 8;

#[derive(Default)]
struct PeekState {
    expanded_paths: HashSet<String>,
    loading_paths: HashSet<String>,
    cache: HashMap<String, Result<CleanupPeekSnapshot, String>>,
}

thread_local! {
    static PEEK_STATE: RefCell<PeekState> = RefCell::new(PeekState::default());
}

pub(super) fn is_peek_expanded(path: &str) -> bool {
    PEEK_STATE.with(|s| s.borrow().expanded_paths.contains(path))
}

pub(super) fn toggle_peek_expanded(path: &str) -> bool {
    PEEK_STATE.with(|s| {
        let mut guard = s.borrow_mut();
        if guard.expanded_paths.remove(path) {
            false
        } else {
            guard.expanded_paths.insert(path.to_string());
            true
        }
    })
}

pub(super) fn is_peek_loading(path: &str) -> bool {
    PEEK_STATE.with(|s| s.borrow().loading_paths.contains(path))
}

pub(super) fn peek_cached_result(path: &str) -> Option<Result<CleanupPeekSnapshot, String>> {
    PEEK_STATE.with(|s| s.borrow().cache.get(path).cloned())
}

pub(super) fn begin_peek_load(path: &str, force_refresh: bool) -> bool {
    PEEK_STATE.with(|s| {
        let mut guard = s.borrow_mut();
        if guard.loading_paths.contains(path) {
            return false;
        }
        if !force_refresh && guard.cache.contains_key(path) {
            return false;
        }
        guard.loading_paths.insert(path.to_string());
        true
    })
}

pub(super) fn finish_peek_load(path: &str, res: Result<CleanupPeekSnapshot, String>) {
    PEEK_STATE.with(|s| {
        let mut guard = s.borrow_mut();
        guard.loading_paths.remove(path);
        guard.cache.insert(path.to_string(), res);
    });
}

pub(crate) fn invalidate_peek_cache_for_paths(paths: &[String]) {
    if paths.is_empty() {
        return;
    }
    PEEK_STATE.with(|s| {
        let mut guard = s.borrow_mut();
        for path in paths {
            guard.cache.remove(path);
            guard.expanded_paths.remove(path);
            guard.loading_paths.remove(path);
        }
    });
}

pub(super) fn cleanup_scope_label(filter: Option<CleanupKind>, loc: Locale) -> &'static str {
    match filter {
        None => pick_for(loc, "全部清理项", "All Cleanup Items"),
        Some(kind) => kind.label_for(loc),
    }
}

pub(super) fn copy_report_toast(count: usize, total_bytes: u64, loc: Locale) -> String {
    let size = format_size(total_bytes);
    match loc {
        Locale::ZhHans => format!("已复制清理清单（{count} 项，共 {size}）到剪贴板"),
        Locale::En => {
            let unit = if count == 1 { "item" } else { "items" };
            format!("Copied cleanup report ({count} {unit}, {size}) to clipboard")
        }
    }
}

pub(super) fn peek_summary_label(snap: &CleanupPeekSnapshot, loc: Locale) -> String {
    let size = format_size(snap.total_bytes);
    if !snap.is_dir {
        let is_symlink = snap.top_children.first().is_some_and(|c| c.is_symlink);
        return match loc {
            Locale::ZhHans => {
                if is_symlink {
                    format!("符号链接（未跟随）· {size}")
                } else {
                    format!("单个文件 · {size}")
                }
            }
            Locale::En => {
                if is_symlink {
                    format!("Symbolic link (not followed) · {size}")
                } else {
                    format!("Single file · {size}")
                }
            }
        };
    }

    match loc {
        Locale::ZhHans => format!(
            "直接子项 {} · 目录 {} · 文件 {} · 共 {size}",
            snap.direct_entries, snap.dir_count, snap.file_count
        ),
        Locale::En => format!(
            "{} direct · {} dirs · {} files · {size}",
            snap.direct_entries, snap.dir_count, snap.file_count
        ),
    }
}

fn render_child_row(
    parent_path: &str,
    idx: usize,
    child: CleanupChildEntry,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> impl IntoElement {
    let (tag, tag_bg, tag_fg, bar_fill) = if child.is_symlink {
        ("[LINK]", p.warning_soft, p.warning, p.warning)
    } else if child.is_dir {
        ("[DIR]", p.accent_soft, p.accent_text, p.accent)
    } else {
        ("[FILE]", p.track, p.text_muted, p.text_subtle)
    };
    let ratio = (child.share_pct / 100.0).clamp(0.02, 1.0);
    let pct_text = format!("{:.1}%", child.share_pct);
    let size_text = format_size(child.size_bytes);
    let reveal_path = child.path.clone();

    div()
        .id(SharedString::from(format!(
            "clean-peek-child-{parent_path}-{idx}"
        )))
        .cursor_pointer()
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            if let Err(e) = reveal_in_finder(&reveal_path) {
                this.set_toast(i18n::toast_reveal_failed(current_locale(), &e), cx);
            }
        }))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap(px(7.0))
                .child(badge(tag, tag_bg, tag_fg))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.5))
                        .text_color(p.text)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(child.name),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(80.0))
                        .child(progress_bar(ratio, bar_fill, p, 5.0)),
                )
                .child(
                    div()
                        .w(px(42.0))
                        .text_right()
                        .text_size(px(10.5))
                        .text_color(p.text_subtle)
                        .child(pct_text),
                )
                .child(
                    div()
                        .w(px(68.0))
                        .text_right()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .child(size_text),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.text_subtle)
                        .child(pick_for(loc, "定位 ↗", "Reveal ↗")),
                ),
        )
}

impl AppCycleView {
    pub(super) fn trigger_peek_scan(
        &self,
        path: String,
        force_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        if !begin_peek_load(&path, force_refresh) {
            return;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let scan_path = path.clone();
            let res = cx
                .background_executor()
                .spawn(async move { peek_cleanup_target(&scan_path, DEFAULT_PEEK_MAX_CHILDREN) })
                .await;
            finish_peek_load(&path, res);
            let _ = this.update(cx, |_, cx| {
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_cleanup_copy_report_btn(
        &self,
        items: &[CleanupItem],
        current_filter: Option<CleanupKind>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let items_snapshot = items.to_vec();

        div()
            .id("btn-copy-cleanup-report")
            .cursor_pointer()
            .px(px(11.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .text_size(px(12.0))
            .text_color(p.text_muted)
            .hover(|s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                let cur_loc = current_locale();
                let count = items_snapshot.len();
                let total_bytes: u64 = items_snapshot
                    .iter()
                    .map(|i| i.size_bytes)
                    .fold(0u64, u64::saturating_add);
                let scope = cleanup_scope_label(current_filter, cur_loc);
                let md = format_cleanup_report_markdown(&items_snapshot, scope, cur_loc);
                match copy_to_clipboard(&md) {
                    Ok(()) => this.set_toast(copy_report_toast(count, total_bytes, cur_loc), cx),
                    Err(e) => this.set_toast(
                        match cur_loc {
                            Locale::ZhHans => format!("复制清理清单失败：{e}"),
                            Locale::En => format!("Failed to copy cleanup report: {e}"),
                        },
                        cx,
                    ),
                }
            }))
            .child(pick_for(loc, "复制清单", "Copy Report"))
    }

    pub(super) fn render_cleanup_row_action_btns(
        &self,
        id: usize,
        path: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let expanded = is_peek_expanded(path);
        let peek_path = path.to_string();
        let finder_path = path.to_string();

        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id(("clean-peek", id))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(6.0))
                    .bg(if expanded {
                        p.accent_soft
                    } else {
                        p.surface_elevated
                    })
                    .border_1()
                    .border_color(if expanded { p.accent } else { p.border })
                    .text_size(px(11.0))
                    .font_weight(if expanded {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if expanded {
                        p.accent_text
                    } else {
                        p.text_muted
                    })
                    .hover(|s| {
                        if expanded {
                            s
                        } else {
                            s.border_color(p.accent)
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let now_expanded = toggle_peek_expanded(&peek_path);
                        if now_expanded {
                            this.trigger_peek_scan(peek_path.clone(), false, cx);
                        }
                        cx.notify();
                    }))
                    .child(if expanded {
                        pick_for(loc, "收起", "Hide")
                    } else {
                        pick_for(loc, "检视", "Peek")
                    }),
            )
            .child(
                div()
                    .id(("clean-finder", id))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(6.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .hover(|s| s.border_color(p.accent))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Err(e) = reveal_in_finder(&finder_path) {
                            this.set_toast(i18n::toast_reveal_failed(current_locale(), &e), cx);
                        }
                    }))
                    .child(i18n::btn_reveal(loc)),
            )
    }

    pub(super) fn render_cleanup_peek_drawer(
        &self,
        path: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let loading = is_peek_loading(path);
        let cached = peek_cached_result(path);
        let refresh_path = path.to_string();

        let header_left = match (&loading, &cached) {
            (true, _) => div()
                .text_size(px(11.5))
                .text_color(p.text_muted)
                .child(pick_for(
                    loc,
                    "正在分析目录构成…",
                    "Inspecting folder contents…",
                ))
                .into_any_element(),
            (false, Some(Ok(snap))) => div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_wrap()
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .child(peek_summary_label(snap, loc)),
                )
                .when(snap.truncated, |d| {
                    d.child(badge(
                        pick_for(loc, "已截断前 512 项", "Capped at 512 entries"),
                        p.warning_soft,
                        p.warning,
                    ))
                })
                .into_any_element(),
            (false, Some(Err(_))) => div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.danger)
                .child(pick_for(loc, "目录透视失败", "Failed to inspect target"))
                .into_any_element(),
            (false, None) => div()
                .text_size(px(11.5))
                .text_color(p.text_subtle)
                .child(pick_for(
                    loc,
                    "点击「重新扫描」分析目录构成",
                    "Click Refresh to inspect contents",
                ))
                .into_any_element(),
        };

        let mut drawer = div()
            .id(SharedString::from(format!("clean-peek-drawer-{path}")))
            .w_full()
            .rounded(px(9.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .p(px(11.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(header_left)
                    .child(
                        div()
                            .id(SharedString::from(format!("clean-peek-refresh-{path}")))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.5))
                            .rounded(px(6.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.0))
                            .text_color(if loading { p.text_subtle } else { p.text_muted })
                            .hover(|s| if loading { s } else { s.border_color(p.accent) })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if !is_peek_loading(&refresh_path) {
                                    this.trigger_peek_scan(refresh_path.clone(), true, cx);
                                }
                            }))
                            .child(if loading {
                                pick_for(loc, "扫描中…", "Scanning…")
                            } else {
                                pick_for(loc, "重新扫描", "Refresh")
                            }),
                    ),
            );

        if !loading {
            match cached {
                Some(Err(err)) => {
                    drawer =
                        drawer.child(div().text_size(px(11.5)).text_color(p.danger).child(err));
                }
                Some(Ok(snap)) if snap.top_children.is_empty() => {
                    let empty_hint = if snap.is_dir {
                        pick_for(
                            loc,
                            "当前目录为空或无可读取子项。",
                            "Directory is empty or has no readable entries.",
                        )
                    } else {
                        pick_for(
                            loc,
                            "该清理项为单个文件，可点击「定位」在 Finder 中查看。",
                            "This target is a single file. Use Reveal to inspect it in Finder.",
                        )
                    };
                    drawer = drawer.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.text_subtle)
                            .child(empty_hint),
                    );
                }
                Some(Ok(snap)) => {
                    let rows = snap.top_children.into_iter().enumerate().map(|(idx, c)| {
                        render_child_row(path, idx, c, p, loc, cx).into_any_element()
                    });
                    drawer = drawer.child(div().flex().flex_col().gap(px(4.0)).children(rows));
                }
                None => {}
            }
        }

        drawer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_and_loading_state_machine_handles_cache_and_force_refresh() {
        let key = "~/Library/Caches/com.appcycle.test-peek-drawer";
        assert!(!is_peek_expanded(key));
        assert!(toggle_peek_expanded(key));
        assert!(is_peek_expanded(key));
        assert!(!toggle_peek_expanded(key));
        assert!(!is_peek_expanded(key));

        assert!(begin_peek_load(key, false));
        assert!(is_peek_loading(key));
        assert!(!begin_peek_load(key, false));
        assert!(!begin_peek_load(key, true));

        let snap = CleanupPeekSnapshot {
            target_path: key.into(),
            exists: true,
            is_dir: true,
            total_bytes: 2 * 1024 * 1024,
            direct_entries: 4,
            file_count: 3,
            dir_count: 1,
            truncated: false,
            top_children: Vec::new(),
        };
        finish_peek_load(key, Ok(snap.clone()));
        assert!(!is_peek_loading(key));
        assert_eq!(peek_cached_result(key), Some(Ok(snap)));

        assert!(!begin_peek_load(key, false));
        assert!(begin_peek_load(key, true));
        finish_peek_load(key, Err("temporary error".into()));
        assert!(!is_peek_loading(key));
    }

    #[test]
    fn bilingual_helpers_format_scope_toast_and_summary() {
        assert_eq!(cleanup_scope_label(None, Locale::ZhHans), "全部清理项");
        assert_eq!(cleanup_scope_label(None, Locale::En), "All Cleanup Items");
        assert_eq!(
            cleanup_scope_label(Some(CleanupKind::Xcode), Locale::En),
            CleanupKind::Xcode.label_for(Locale::En)
        );

        let zh_toast = copy_report_toast(3, 1024 * 1024, Locale::ZhHans);
        assert!(zh_toast.contains("3 项"));
        assert!(zh_toast.contains("1.0 MB"));

        let en_toast_one = copy_report_toast(1, 2048, Locale::En);
        assert!(en_toast_one.contains("1 item"));
        assert!(en_toast_one.contains("2 KB"));

        let dir_snap = CleanupPeekSnapshot {
            target_path: "~/Library/Caches/demo".into(),
            exists: true,
            is_dir: true,
            total_bytes: 5 * 1024 * 1024,
            direct_entries: 10,
            file_count: 7,
            dir_count: 3,
            truncated: false,
            top_children: Vec::new(),
        };
        let zh_sum = peek_summary_label(&dir_snap, Locale::ZhHans);
        assert!(zh_sum.contains("直接子项 10"));
        assert!(zh_sum.contains("目录 3"));
        assert!(zh_sum.contains("文件 7"));

        let en_sum = peek_summary_label(&dir_snap, Locale::En);
        assert!(en_sum.contains("10 direct"));
        assert!(en_sum.contains("3 dirs"));
        assert!(en_sum.contains("7 files"));
    }

    #[test]
    fn invalidate_peek_cache_for_paths_clears_only_target_entries() {
        let target_cached = "~/Library/Caches/com.appcycle.invalidate-cached";
        let target_loading = "~/Library/Caches/com.appcycle.invalidate-loading";
        let untouched = "~/Library/Caches/com.appcycle.keep-intact";

        let mk_snap = |p: &str| CleanupPeekSnapshot {
            target_path: p.into(),
            exists: true,
            is_dir: true,
            total_bytes: 1024,
            direct_entries: 1,
            file_count: 1,
            dir_count: 0,
            truncated: false,
            top_children: Vec::new(),
        };

        assert!(toggle_peek_expanded(target_cached));
        assert!(begin_peek_load(target_cached, false));
        finish_peek_load(target_cached, Ok(mk_snap(target_cached)));

        assert!(toggle_peek_expanded(target_loading));
        assert!(begin_peek_load(target_loading, false));

        assert!(toggle_peek_expanded(untouched));
        assert!(begin_peek_load(untouched, false));
        finish_peek_load(untouched, Ok(mk_snap(untouched)));

        // 空切片不应影响已有状态
        invalidate_peek_cache_for_paths(&[]);
        assert!(is_peek_expanded(target_cached));
        assert!(peek_cached_result(target_cached).is_some());

        invalidate_peek_cache_for_paths(&[target_cached.to_string(), target_loading.to_string()]);

        assert!(!is_peek_expanded(target_cached));
        assert!(!is_peek_loading(target_cached));
        assert!(peek_cached_result(target_cached).is_none());

        assert!(!is_peek_expanded(target_loading));
        assert!(!is_peek_loading(target_loading));
        assert!(peek_cached_result(target_loading).is_none());

        assert!(is_peek_expanded(untouched));
        assert!(!is_peek_loading(untouched));
        assert!(peek_cached_result(untouched).is_some());

        // 清理测试痕迹
        invalidate_peek_cache_for_paths(&[untouched.to_string()]);
    }
}
