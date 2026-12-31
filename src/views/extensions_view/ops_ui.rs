use std::cell::RefCell;

use appcycle_core::HistoryKind;
use appcycle_core::extensions::{ExtensionItem, scan_all_extensions};
use appcycle_core::extensions_clean::{
    BatchOrphanCleanSummary, UserOrphanCleanCandidate, batch_remove_user_orphan_extensions,
    collect_user_orphan_cleanup_candidates, is_app_plugin_enabled, is_toggleable_app_plugin,
    toggle_app_plugin,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};

#[derive(Default)]
struct ExtensionsOpsUiState {
    toggling_identifier: Option<String>,
    orphan_batch_confirm_open: bool,
    orphan_batch_busy: bool,
}

thread_local! {
    static EXT_OPS_STATE: RefCell<ExtensionsOpsUiState> =
        RefCell::new(ExtensionsOpsUiState::default());
}

fn current_ops_state() -> (Option<String>, bool, bool) {
    EXT_OPS_STATE.with(|s| {
        let st = s.borrow();
        (
            st.toggling_identifier.clone(),
            st.orphan_batch_confirm_open,
            st.orphan_batch_busy,
        )
    })
}

fn set_toggling_identifier(id: Option<String>) {
    EXT_OPS_STATE.with(|s| {
        s.borrow_mut().toggling_identifier = id;
    });
}

fn set_orphan_batch_confirm_open(open: bool) {
    EXT_OPS_STATE.with(|s| {
        s.borrow_mut().orphan_batch_confirm_open = open;
    });
}

fn toggle_orphan_batch_confirm_open() {
    EXT_OPS_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if !st.orphan_batch_busy {
            st.orphan_batch_confirm_open = !st.orphan_batch_confirm_open;
        }
    });
}

fn set_orphan_batch_busy(busy: bool) {
    EXT_OPS_STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.orphan_batch_busy = busy;
        if busy {
            st.orphan_batch_confirm_open = false;
        }
    });
}

pub(super) fn format_orphan_preview_names(
    candidates: &[UserOrphanCleanCandidate],
    loc: Locale,
) -> String {
    let sep = match loc {
        Locale::ZhHans => "、",
        Locale::En => ", ",
    };
    let head = candidates
        .iter()
        .take(5)
        .map(|c| c.name.as_str())
        .collect::<Vec<_>>()
        .join(sep);
    let extra = candidates.len().saturating_sub(5);
    if extra == 0 {
        head
    } else {
        match loc {
            Locale::ZhHans => format!("{head} 等共 {} 项", candidates.len()),
            Locale::En => format!("{head} (+{extra} more)"),
        }
    }
}

pub(super) fn format_orphan_batch_toast(summary: &BatchOrphanCleanSummary, loc: Locale) -> String {
    let removed = summary.removed.len();
    let skipped = summary.skipped.len();
    let failed = summary.failed.len();

    if removed == 0 && failed > 0 {
        let first_err = summary
            .failed
            .first()
            .map(|(n, e)| format!("{n}: {e}"))
            .unwrap_or_default();
        return match loc {
            Locale::ZhHans => format!("批量清理孤儿扩展失败：{first_err}"),
            Locale::En => format!("Batch orphan cleanup failed: {first_err}"),
        };
    }
    if removed == 0 && skipped > 0 {
        let first_reason = summary
            .skipped
            .first()
            .map(|(n, e)| format!("{n}: {e}"))
            .unwrap_or_default();
        return match loc {
            Locale::ZhHans => format!("已跳过 {skipped} 项受保护孤儿扩展（{first_reason}）"),
            Locale::En => {
                format!("Skipped {skipped} protected orphan extension(s) ({first_reason})")
            }
        };
    }
    if skipped == 0 && failed == 0 {
        return match loc {
            Locale::ZhHans => format!("已将 {removed} 项用户级孤儿扩展移入废纸篓"),
            Locale::En => format!("Moved {removed} user-level orphan extension(s) to Trash"),
        };
    }
    match loc {
        Locale::ZhHans => {
            format!("已移入废纸篓 {removed} 项孤儿扩展（跳过 {skipped} 项，失败 {failed} 项）")
        }
        Locale::En => {
            format!(
                "Moved {removed} orphan extension(s) to Trash ({skipped} skipped, {failed} failed)"
            )
        }
    }
}

impl AppCycleView {
    pub(super) fn render_app_plugin_toggle_btn(
        &self,
        item: &ExtensionItem,
        row_idx: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !is_toggleable_app_plugin(item) {
            return None;
        }
        let loc = current_locale();
        let p = self.p();
        let (toggling_id, _, batch_busy) = current_ops_state();
        let is_this_toggling = toggling_id.as_deref() == Some(item.identifier.as_str());
        let any_busy = toggling_id.is_some() || batch_busy || self.roadmap.extensions_busy;
        let currently_enabled = is_app_plugin_enabled(item);
        let next_enable = !currently_enabled;
        let identifier = item.identifier.clone();
        let name = item.name.clone();

        let label = if is_this_toggling {
            pick_for(loc, "切换中…", "Working…")
        } else if currently_enabled {
            pick_for(loc, "停用", "Disable")
        } else {
            pick_for(loc, "启用", "Enable")
        };

        Some(
            div()
                .id(("ext-toggle-plugin", row_idx))
                .flex_shrink_0()
                .whitespace_nowrap()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .border_1()
                .bg(if currently_enabled {
                    p.surface_elevated
                } else {
                    p.accent_soft
                })
                .border_color(if currently_enabled {
                    p.border
                } else {
                    p.accent
                })
                .text_size(px(11.0))
                .text_color(if currently_enabled {
                    p.text_muted
                } else {
                    p.accent_text
                })
                .when(any_busy, |d| d.opacity(0.55))
                .when(!any_busy, |d| {
                    d.cursor_pointer()
                        .hover(move |s| {
                            if currently_enabled {
                                s.border_color(p.warning).text_color(p.text)
                            } else {
                                s.bg(p.accent).text_color(rgb(0xffffff))
                            }
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.execute_app_plugin_toggle(
                                identifier.clone(),
                                name.clone(),
                                next_enable,
                                cx,
                            );
                        }))
                })
                .child(label)
                .into_any_element(),
        )
    }

    pub(super) fn render_orphan_batch_toolbar_button(
        &self,
        all: &[ExtensionItem],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let candidates = collect_user_orphan_cleanup_candidates(all);
        if candidates.is_empty() {
            return None;
        }
        let loc = current_locale();
        let p = self.p();
        let count = candidates.len();
        let (toggling_id, confirm_open, batch_busy) = current_ops_state();
        let busy = toggling_id.is_some() || batch_busy || self.roadmap.extensions_busy;

        let label = match loc {
            Locale::ZhHans => format!("批量清理用户孤儿 ({count})"),
            Locale::En => format!("Clean User Orphans ({count})"),
        };

        Some(
            div()
                .id("btn-ext-clean-user-orphans")
                .flex_shrink_0()
                .whitespace_nowrap()
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(8.0))
                .bg(if confirm_open {
                    p.warning
                } else {
                    p.warning_soft
                })
                .border_1()
                .border_color(p.warning)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if confirm_open {
                    rgb(0x111216)
                } else {
                    p.warning
                })
                .when(busy, |d| d.opacity(0.55))
                .when(!busy, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.bg(p.warning).text_color(rgb(0x111216)))
                        .on_click(cx.listener(|_, _, _, cx| {
                            toggle_orphan_batch_confirm_open();
                            cx.notify();
                        }))
                })
                .child(label)
                .into_any_element(),
        )
    }

    pub(super) fn render_orphan_batch_confirm_bar(
        &self,
        all: &[ExtensionItem],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (toggling_id, confirm_open, batch_busy) = current_ops_state();
        if !confirm_open && !batch_busy {
            return None;
        }
        let candidates = collect_user_orphan_cleanup_candidates(all);
        if candidates.is_empty() {
            return None;
        }
        let loc = current_locale();
        let p = self.p();
        let busy = toggling_id.is_some() || batch_busy || self.roadmap.extensions_busy;
        let count = candidates.len();
        let preview = format_orphan_preview_names(&candidates, loc);

        let title = match loc {
            Locale::ZhHans => format!("确认批量清理 {count} 项用户级孤儿扩展？"),
            Locale::En => format!("Clean {count} user-level orphan extension(s)?"),
        };
        let preview_line = match loc {
            Locale::ZhHans => format!("待清理条目：{preview}"),
            Locale::En => format!("Items: {preview}"),
        };
        let safety_note = pick_for(
            loc,
            "仅清理 ~/Library 下的独立残留扩展（绝不触碰 /Library/ 系统级目录），移入废纸篓后可随时恢复。",
            "Only targets standalone leftovers under ~/Library (never touches /Library/ system directories); moved to Trash reversibly.",
        );

        Some(
            div()
                .id("ext-orphan-batch-confirm-bar")
                .flex_shrink_0()
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(10.0))
                .bg(p.warning_soft)
                .border_1()
                .border_color(p.warning)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.warning)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text)
                                .child(preview_line),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .child(safety_note),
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
                                .id("btn-ext-orphan-batch-cancel")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(7.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border_strong)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .when(busy, |d| d.opacity(0.55))
                                .when(!busy, |d| {
                                    d.cursor_pointer()
                                        .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            set_orphan_batch_confirm_open(false);
                                            cx.notify();
                                        }))
                                })
                                .child(pick_for(loc, "取消", "Cancel")),
                        )
                        .child(
                            div()
                                .id("btn-ext-orphan-batch-confirm")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .px(px(12.0))
                                .py(px(5.0))
                                .rounded(px(7.0))
                                .bg(p.danger)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xffffff))
                                .when(busy, |d| d.opacity(0.55))
                                .when(!busy, |d| {
                                    d.cursor_pointer().hover(|s| s.opacity(0.9)).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.execute_orphan_batch_clean(cx);
                                        }),
                                    )
                                })
                                .child(if batch_busy {
                                    pick_for(loc, "清理中…", "Cleaning…")
                                } else {
                                    pick_for(loc, "确认清理", "Confirm")
                                }),
                        ),
                )
                .into_any_element(),
        )
    }

    fn execute_app_plugin_toggle(
        &mut self,
        identifier: String,
        name: String,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        let (toggling_id, _, batch_busy) = current_ops_state();
        if toggling_id.is_some() || batch_busy || self.roadmap.extensions_busy {
            return;
        }
        set_toggling_identifier(Some(identifier.clone()));
        let apps = self.apps.clone();
        cx.notify();

        let id_bg = identifier.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let msg = toggle_app_plugin(&id_bg, enable)?;
                    let fresh = scan_all_extensions(&apps);
                    Ok::<(String, Vec<ExtensionItem>), String>((msg, fresh))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                set_toggling_identifier(None);
                let loc = current_locale();
                match res {
                    Ok((msg, fresh)) => {
                        view.roadmap.extensions = fresh;
                        let title = match (loc, enable) {
                            (Locale::ZhHans, true) => format!("启用 App 扩展 {name}"),
                            (Locale::ZhHans, false) => format!("停用 App 扩展 {name}"),
                            (Locale::En, true) => format!("Enabled App Plugin {name}"),
                            (Locale::En, false) => format!("Disabled App Plugin {name}"),
                        };
                        view.push_history(HistoryKind::Config, title, identifier, None);
                        view.set_toast(msg, cx);
                    }
                    Err(err) => view.set_toast(err, cx),
                }
            });
        })
        .detach();
    }

    fn execute_orphan_batch_clean(&mut self, cx: &mut Context<Self>) {
        let (toggling_id, _, batch_busy) = current_ops_state();
        if toggling_id.is_some() || batch_busy || self.roadmap.extensions_busy {
            return;
        }
        let items = self.roadmap.extensions.clone();
        if collect_user_orphan_cleanup_candidates(&items).is_empty() {
            set_orphan_batch_confirm_open(false);
            cx.notify();
            return;
        }
        let apps = self.apps.clone();
        set_orphan_batch_busy(true);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let summary = batch_remove_user_orphan_extensions(&items);
                    let fresh = (!summary.removed.is_empty()).then(|| scan_all_extensions(&apps));
                    (summary, fresh)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                set_orphan_batch_busy(false);
                let (summary, fresh_opt) = outcome;
                let loc = current_locale();
                if let Some(fresh) = fresh_opt {
                    view.roadmap.extensions = fresh;
                }
                if !summary.removed.is_empty() {
                    let count = summary.removed.len();
                    let title = match loc {
                        Locale::ZhHans => format!("批量清理 {count} 项用户级孤儿扩展"),
                        Locale::En => {
                            format!("Batch cleaned {count} user-level orphan extension(s)")
                        }
                    };
                    let detail = summary.removed.join(", ");
                    view.push_history(HistoryKind::Clean, title, detail, None);
                }
                view.set_toast(format_orphan_batch_toast(&summary, loc), cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(name: &str) -> UserOrphanCleanCandidate {
        UserOrphanCleanCandidate {
            name: name.to_string(),
            path: format!("~/Library/QuickLook/{name}.qlgenerator"),
        }
    }

    #[test]
    fn preview_names_formats_up_to_five_and_truncates_beyond() {
        let two = vec![cand("Alpha"), cand("Beta")];
        assert_eq!(
            format_orphan_preview_names(&two, Locale::ZhHans),
            "Alpha、Beta"
        );
        assert_eq!(format_orphan_preview_names(&two, Locale::En), "Alpha, Beta");

        let seven = vec![
            cand("A"),
            cand("B"),
            cand("C"),
            cand("D"),
            cand("E"),
            cand("F"),
            cand("G"),
        ];
        assert_eq!(
            format_orphan_preview_names(&seven, Locale::ZhHans),
            "A、B、C、D、E 等共 7 项"
        );
        assert_eq!(
            format_orphan_preview_names(&seven, Locale::En),
            "A, B, C, D, E (+2 more)"
        );
    }

    #[test]
    fn batch_toast_formats_removed_skipped_and_failed_bilingually() {
        let all_ok = BatchOrphanCleanSummary {
            removed: vec!["A".into(), "B".into()],
            ..Default::default()
        };
        assert_eq!(
            format_orphan_batch_toast(&all_ok, Locale::ZhHans),
            "已将 2 项用户级孤儿扩展移入废纸篓"
        );
        assert_eq!(
            format_orphan_batch_toast(&all_ok, Locale::En),
            "Moved 2 user-level orphan extension(s) to Trash"
        );

        let mixed = BatchOrphanCleanSummary {
            removed: vec!["A".into()],
            skipped: vec![("B".into(), "symlink".into())],
            failed: vec![("C".into(), "io err".into())],
        };
        assert_eq!(
            format_orphan_batch_toast(&mixed, Locale::ZhHans),
            "已移入废纸篓 1 项孤儿扩展（跳过 1 项，失败 1 项）"
        );
        assert_eq!(
            format_orphan_batch_toast(&mixed, Locale::En),
            "Moved 1 orphan extension(s) to Trash (1 skipped, 1 failed)"
        );

        let only_skipped = BatchOrphanCleanSummary {
            skipped: vec![("Sogou".into(), "running".into())],
            ..Default::default()
        };
        assert!(format_orphan_batch_toast(&only_skipped, Locale::En).contains("Skipped 1"));
    }

    #[test]
    fn thread_local_ops_state_transitions_work() {
        set_toggling_identifier(Some("com.vendor.ext".into()));
        assert_eq!(current_ops_state().0.as_deref(), Some("com.vendor.ext"));
        set_toggling_identifier(None);
        assert_eq!(current_ops_state().0, None);

        set_orphan_batch_confirm_open(false);
        toggle_orphan_batch_confirm_open();
        assert!(current_ops_state().1);
        set_orphan_batch_busy(true);
        assert!(!current_ops_state().1);
        assert!(current_ops_state().2);
        set_orphan_batch_busy(false);
        assert!(!current_ops_state().2);
    }
}
