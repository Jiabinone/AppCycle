use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

use appcycle_core::HistoryKind;
use appcycle_core::format_size;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::space_lens::batch_ops::{SpaceBatchRequest, visible_space_entries};
use appcycle_core::space_lens::{
    SpaceBookmark, SpaceEntry, SpaceSnapshot, add_space_bookmark, delete_space_entries_batch,
    load_space_bookmarks, normalize_space_bookmark_path, remove_space_bookmark,
    save_space_bookmarks,
};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{cleanup as i18n, current_locale};
use crate::theme::Palette;
use crate::ui::{card, checkbox};

use super::breakdown_ui::current_space_filter;
use super::{batch_confirm_prompt, batch_done_toast};

#[derive(Default)]
struct SpaceBatchUiState {
    bound_root: Option<String>,
    selected_paths: HashSet<String>,
    pending: Option<Arc<SpaceBatchRequest>>,
    deleting: bool,
    bookmarks_loaded: bool,
    bookmarks: Vec<SpaceBookmark>,
}

thread_local! {
    static SPACE_BATCH_UI_STATE: RefCell<SpaceBatchUiState> =
        RefCell::new(SpaceBatchUiState::default());
}

fn with_state<R>(f: impl FnOnce(&mut SpaceBatchUiState) -> R) -> R {
    SPACE_BATCH_UI_STATE.with(|cell| f(&mut cell.borrow_mut()))
}

fn ensure_bookmarks_loaded(st: &mut SpaceBatchUiState) {
    if !st.bookmarks_loaded {
        st.bookmarks = load_space_bookmarks();
        st.bookmarks_loaded = true;
    }
}

fn sync_root_selection(st: &mut SpaceBatchUiState, root_path: &str) {
    let norm = normalize_space_bookmark_path(root_path);
    if st.bound_root.as_deref() != Some(norm.as_str()) {
        st.bound_root = Some(norm);
        st.selected_paths.clear();
        st.pending = None;
    }
}

fn toggle_select_all_cleanable(entries: &[SpaceEntry], selected: &mut HashSet<String>) -> bool {
    let cleanable: Vec<String> = entries
        .iter()
        .filter(|e| !e.protected)
        .map(|e| e.path.clone())
        .collect();
    if cleanable.is_empty() {
        selected.clear();
        return false;
    }
    let all_selected = cleanable.iter().all(|p| selected.contains(p));
    if all_selected {
        for p in cleanable {
            selected.remove(&p);
        }
        false
    } else {
        for p in cleanable {
            selected.insert(p);
        }
        true
    }
}

pub(super) fn sync_batch_root(root_path: &str) {
    with_state(|st| {
        sync_root_selection(st, root_path);
        st.pending = None;
    });
}

pub(super) fn retain_existing_entries(entries: &[SpaceEntry]) {
    let visible = visible_space_entries(entries, current_space_filter());
    let valid_cleanable: HashSet<&str> = visible
        .iter()
        .filter(|e| !e.protected)
        .map(|e| e.path.as_str())
        .collect();
    with_state(|st| {
        st.selected_paths
            .retain(|p| valid_cleanable.contains(p.as_str()));
        st.pending = None;
    });
}

fn batch_delete_btn_label(loc: Locale, use_trash: bool, count: usize, bytes: u64) -> String {
    let size = format_size(bytes);
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("批量移入废纸篓 ({count} · {size})"),
        (Locale::ZhHans, false) => format!("批量永久删除 ({count} · {size})"),
        (Locale::En, true) => format!("Move {count} to Trash ({size})"),
        (Locale::En, false) => format!("Delete {count} Permanently ({size})"),
    }
}

fn disabled_protected_checkbox(p: Palette) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.0))
        .h(px(16.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(p.border)
        .bg(p.track)
        .text_size(px(10.0))
        .text_color(p.text_subtle)
        .child("—")
}

impl AppCycleView {
    pub(super) fn pin_space_bookmark_action(&mut self, raw_dir: &str, cx: &mut Context<Self>) {
        let loc = current_locale();
        let mut next = with_state(|st| {
            ensure_bookmarks_loaded(st);
            st.bookmarks.clone()
        });
        match add_space_bookmark(&mut next, raw_dir) {
            Ok(true) => match save_space_bookmarks(&next) {
                Ok(()) => {
                    let norm = normalize_space_bookmark_path(raw_dir);
                    with_state(|st| {
                        st.bookmarks = next;
                        st.bookmarks_loaded = true;
                    });
                    self.set_toast(
                        match loc {
                            Locale::ZhHans => format!("已收藏常用目录：{norm}"),
                            Locale::En => format!("Pinned folder bookmark: {norm}"),
                        },
                        cx,
                    );
                }
                Err(e) => self.set_toast(e, cx),
            },
            Ok(false) => {
                self.set_toast(
                    pick_for(loc, "该目录已在快捷书签中", "Folder is already bookmarked"),
                    cx,
                );
            }
            Err(e) => self.set_toast(e, cx),
        }
    }

    pub(super) fn remove_space_bookmark_action(&mut self, dir: &str, cx: &mut Context<Self>) {
        let loc = current_locale();
        let mut next = with_state(|st| {
            ensure_bookmarks_loaded(st);
            st.bookmarks.clone()
        });
        if !remove_space_bookmark(&mut next, dir) {
            return;
        }
        match save_space_bookmarks(&next) {
            Ok(()) => {
                let norm = normalize_space_bookmark_path(dir);
                with_state(|st| {
                    st.bookmarks = next;
                    st.bookmarks_loaded = true;
                });
                self.set_toast(
                    match loc {
                        Locale::ZhHans => format!("已移除书签：{norm}"),
                        Locale::En => format!("Removed bookmark: {norm}"),
                    },
                    cx,
                );
            }
            Err(e) => self.set_toast(e, cx),
        }
    }

    pub(super) fn render_space_bookmarks_pills(
        &self,
        cur_root: &str,
        preset_paths: &[String],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let loc = current_locale();
        let p = self.p();
        let bookmarks = with_state(|st| {
            ensure_bookmarks_loaded(st);
            st.bookmarks.clone()
        });
        let norm_cur = normalize_space_bookmark_path(cur_root);
        let is_preset = preset_paths
            .iter()
            .any(|rp| normalize_space_bookmark_path(rp) == norm_cur);
        let is_bookmarked = bookmarks
            .iter()
            .any(|bm| normalize_space_bookmark_path(&bm.path) == norm_cur);

        let mut elements: Vec<AnyElement> = Vec::new();
        for (i, bm) in bookmarks.into_iter().enumerate() {
            let active =
                !norm_cur.is_empty() && normalize_space_bookmark_path(&bm.path) == norm_cur;
            let bm_open = bm.path.clone();
            let bm_rm = bm.path.clone();
            elements.push(
                div()
                    .id(("space-bm-pill", i))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .pl(px(9.0))
                    .pr(px(5.0))
                    .py(px(3.0))
                    .rounded_full()
                    .border_1()
                    .border_color(if active { p.accent } else { p.border })
                    .bg(if active { p.accent_soft } else { p.surface })
                    .child(
                        div()
                            .id(("space-bm-open", i))
                            .cursor_pointer()
                            .text_size(px(11.0))
                            .text_color(if active { p.accent_text } else { p.text_muted })
                            .hover(|s| s.text_color(p.text))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_space_scan(bm_open.clone(), cx);
                            }))
                            .child(bm.label),
                    )
                    .child(
                        div()
                            .id(("space-bm-rm", i))
                            .cursor_pointer()
                            .px(px(3.0))
                            .rounded_full()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .hover(|s| s.text_color(p.danger))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.remove_space_bookmark_action(&bm_rm, cx);
                            }))
                            .child("×"),
                    )
                    .into_any_element(),
            );
        }

        if !norm_cur.is_empty() && !is_preset && !is_bookmarked {
            let pin_dir = norm_cur;
            elements.push(
                div()
                    .id("btn-space-pin-bookmark")
                    .cursor_pointer()
                    .px(px(9.0))
                    .py(px(4.0))
                    .rounded_full()
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.surface_elevated)
                    .text_size(px(11.0))
                    .text_color(p.accent_text)
                    .hover(|s| s.border_color(p.accent).bg(p.accent_soft))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pin_space_bookmark_action(&pin_dir, cx);
                    }))
                    .child(pick_for(loc, "★ 收藏目录", "★ Pin Folder"))
                    .into_any_element(),
            );
        }

        elements
    }

    pub(super) fn render_space_row_checkbox(
        &self,
        row_idx: usize,
        entry: &SpaceEntry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        if entry.protected {
            return div()
                .flex_shrink_0()
                .p(px(2.0))
                .child(disabled_protected_checkbox(p))
                .into_any_element();
        }
        let path_key = entry.path.clone();
        let checked = with_state(|st| st.selected_paths.contains(&path_key));
        div()
            .id(("space-row-chk", row_idx))
            .cursor_pointer()
            .flex_shrink_0()
            .p(px(2.0))
            .on_click(cx.listener(move |_, _, _, cx| {
                with_state(|st| {
                    if !st.selected_paths.remove(&path_key) {
                        st.selected_paths.insert(path_key.clone());
                    }
                    st.pending = None;
                });
                cx.notify();
            }))
            .child(checkbox(checked, p))
            .into_any_element()
    }

    fn trigger_space_batch_delete(
        &mut self,
        request: Arc<SpaceBatchRequest>,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = self.roadmap.space.current_snapshot() else {
            return;
        };
        let use_trash = self.settings.use_trash;
        let started = with_state(|st| {
            if st.deleting
                || request.plan.targets.is_empty()
                || !st.pending.as_ref().is_some_and(|p| Arc::ptr_eq(p, &request))
            {
                return false;
            }
            st.pending = None;
            let current = SpaceBatchRequest::new(
                snapshot,
                &st.selected_paths,
                current_space_filter(),
                use_trash,
            );
            if current != *request {
                return false;
            }
            st.deleting = true;
            true
        });
        if !started {
            cx.notify();
            return;
        }
        cx.notify();

        let cur_root = snapshot.root_path.clone();
        let request_id = self.roadmap.space.request_id;
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { delete_space_entries_batch(&request.plan.targets, use_trash) })
                .await;
            let _ = this.update(cx, |view, cx| {
                with_state(|st| {
                    st.deleting = false;
                    if view.roadmap.space.request_id == request_id {
                        st.pending = None;
                        st.selected_paths.clear();
                    }
                });

                let loc = current_locale();
                if report.deleted_count > 0 {
                    view.reclaimed_total_bytes = view
                        .reclaimed_total_bytes
                        .saturating_add(report.reclaimed_bytes);
                    view.volume_space = appcycle_core::fs_utils::root_volume_space();
                    let size_str = format_size(report.reclaimed_bytes);
                    let detail = match loc {
                        Locale::ZhHans => {
                            format!("批量清理 {} 项（{}）", report.deleted_count, cur_root)
                        }
                        Locale::En => {
                            let noun = if report.deleted_count == 1 {
                                "item"
                            } else {
                                "items"
                            };
                            format!(
                                "Batch cleaned {} {} ({})",
                                report.deleted_count, noun, cur_root
                            )
                        }
                    };
                    view.push_history(
                        HistoryKind::Clean,
                        i18n::space_history_title(loc).into(),
                        detail,
                        Some(format!("-{size_str}")),
                    );
                }

                view.set_toast(
                    batch_done_toast(
                        loc,
                        use_trash,
                        report.deleted_count,
                        report.reclaimed_bytes,
                        &report.failed,
                    ),
                    cx,
                );

                if report.deleted_count > 0
                    && view.roadmap.space.may_refresh_after_delete(&cur_root)
                {
                    view.trigger_space_scan(cur_root, cx);
                } else {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render_space_batch_bar(
        &self,
        snap: &SpaceSnapshot,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let filter = current_space_filter();
        let visible = visible_space_entries(&snap.entries, filter);
        let cleanable_count = visible.iter().filter(|e| !e.protected).count();
        let (selected_snapshot, deleting) =
            with_state(|st| (st.selected_paths.clone(), st.deleting));
        if cleanable_count == 0 && !deleting {
            return None;
        }

        let loc = current_locale();
        let p = self.p();
        let use_trash = self.settings.use_trash;
        let action = if use_trash { p.accent } else { p.danger };
        let tint = if use_trash { p.accent_soft } else { p.danger_soft };
        let request = SpaceBatchRequest::new(snap, &selected_snapshot, filter, use_trash);
        let selected_count = request.plan.targets.len();
        let selected_bytes = request.plan.total_bytes;
        let pending = with_state(|st| {
            if deleting || st.pending.as_deref() != Some(&request) {
                st.pending = None;
            }
            st.pending.clone()
        });
        let all_cleanable_selected = cleanable_count > 0
            && visible
                .iter()
                .filter(|e| !e.protected)
                .all(|e| selected_snapshot.contains(&e.path));

        let visible_for_toggle = visible;
        let summary_text = match loc {
            Locale::ZhHans => format!("当前可清理 {cleanable_count} 项 · 已选 {selected_count} 项"),
            Locale::En => format!("{cleanable_count} removable here · {selected_count} selected"),
        };

        Some(
            card(p)
                .px(px(12.0))
                .py(px(9.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(summary_text),
                                )
                                .child(
                                    div()
                                        .id("btn-space-batch-toggle-all")
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(7.0))
                                        .border_1()
                                        .border_color(if all_cleanable_selected {
                                            p.accent
                                        } else {
                                            p.border
                                        })
                                        .bg(if all_cleanable_selected {
                                            p.accent_soft
                                        } else {
                                            p.surface_elevated
                                        })
                                        .text_size(px(11.0))
                                        .text_color(if all_cleanable_selected {
                                            p.accent_text
                                        } else {
                                            p.text
                                        })
                                        .hover(|s| s.border_color(p.accent))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            with_state(|st| {
                                                if !st.deleting {
                                                    toggle_select_all_cleanable(
                                                        &visible_for_toggle,
                                                        &mut st.selected_paths,
                                                    );
                                                    st.pending = None;
                                                }
                                            });
                                            cx.notify();
                                        }))
                                        .child(if all_cleanable_selected {
                                            pick_for(loc, "清空", "Clear")
                                        } else {
                                            pick_for(loc, "全选可删", "Select All")
                                        }),
                                )
                                .children((selected_count > 0 && !all_cleanable_selected).then(
                                    || {
                                        div()
                                            .id("btn-space-batch-clear")
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .border_1()
                                            .border_color(p.border)
                                            .bg(p.surface_elevated)
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                                            .on_click(cx.listener(|_, _, _, cx| {
                                                with_state(|st| {
                                                    if !st.deleting {
                                                        st.selected_paths.clear();
                                                        st.pending = None;
                                                    }
                                                });
                                                cx.notify();
                                            }))
                                            .child(pick_for(loc, "清空", "Clear"))
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .children(deleting.then(|| {
                                    div()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(7.0))
                                        .bg(p.track)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(pick_for(loc, "正在批量清理…", "Cleaning selected…"))
                                }))
                                .children((!deleting && selected_count > 0).then(|| {
                                    div()
                                        .id("btn-space-batch-delete")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(7.0))
                                        .bg(tint)
                                        .border_1()
                                        .border_color(action)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if use_trash { p.accent_text } else { p.text })
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            with_state(|st| {
                                                if !st.selected_paths.is_empty() && !st.deleting {
                                                    st.pending = Some(Arc::new(request.clone()));
                                                }
                                            });
                                            cx.notify();
                                        }))
                                        .child(batch_delete_btn_label(
                                            loc,
                                            use_trash,
                                            selected_count,
                                            selected_bytes,
                                        ))
                                })),
                        ),
                )
                .children(pending.map(|confirmed| {
                    div()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(8.0))
                        .bg(tint)
                        .border_1()
                        .border_color(action)
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .child(batch_confirm_prompt(
                                    loc,
                                    use_trash,
                                    selected_count,
                                    selected_bytes,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("btn-space-batch-cancel")
                                        .cursor_pointer()
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            with_state(|st| st.pending = None);
                                            cx.notify();
                                        }))
                                        .child(pick_for(loc, "取消", "Cancel")),
                                )
                                .child(
                                    div()
                                        .id("btn-space-batch-confirm")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(action)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xffffff))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.trigger_space_batch_delete(
                                                confirmed.clone(),
                                                cx,
                                            );
                                        }))
                                        .child(i18n::btn_confirm_clean(loc, use_trash)),
                                ),
                        )
                }))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(name: &str, path: &str, protected: bool) -> SpaceEntry {
        SpaceEntry {
            name: name.into(),
            path: path.into(),
            is_dir: true,
            size_bytes: 1024,
            ratio: 0.5,
            protected,
            color: 0x2563eb,
        }
    }

    #[test]
    fn trash_confirmation_names_the_destination_without_claiming_free_space() {
        for (loc, trash, permanent) in [
            (Locale::ZhHans, "废纸篓", "永久"),
            (Locale::En, "Trash", "Permanently"),
        ] {
            let prompt = batch_confirm_prompt(loc, true, 2, 4096);
            assert!(prompt.contains(trash) && prompt.contains(&format_size(4096)));
            assert!(i18n::btn_confirm_clean(loc, true).contains(trash));
            assert!(i18n::btn_confirm_clean(loc, false).contains(permanent));
            let done = batch_done_toast(loc, true, 2, 4096, &[]);
            let (_, desc, _, _) = i18n::confirm_purge_clean(loc, 2, "4 KB", true);
            for text in [prompt, desc, done] {
                assert!(!text.contains("释放") && !text.contains("reclaim"));
            }
        }
    }

    #[test]
    fn sync_root_selection_clears_when_root_changes_and_preserves_same_root() {
        let mut st = SpaceBatchUiState::default();
        sync_root_selection(&mut st, "~/Downloads");
        st.selected_paths.insert("~/Downloads/foo".into());
        let snap = SpaceSnapshot {
            root_path: "~/Downloads".into(),
            entries: vec![mk_entry("foo", "~/Downloads/foo", false)],
            ..Default::default()
        };
        st.pending = Some(Arc::new(SpaceBatchRequest::new(
            &snap,
            &st.selected_paths,
            appcycle_core::space_lens::SpaceEntryFilter::All,
            true,
        )));

        // Same root (even with trailing slash) preserves selection
        sync_root_selection(&mut st, "~/Downloads/");
        assert_eq!(st.selected_paths.len(), 1);
        assert!(st.pending.is_some());

        // Switching to another directory clears selection and pending confirm
        sync_root_selection(&mut st, "~/Documents");
        assert!(st.selected_paths.is_empty());
        assert!(st.pending.is_none());
    }

    #[test]
    fn toggle_select_all_cleanable_skips_protected_and_toggles_cleanly() {
        let entries = vec![
            mk_entry("build", "~/Proj/build", false),
            mk_entry("dist", "~/Proj/dist", false),
            mk_entry("System", "/System", true),
        ];
        let mut selected = HashSet::new();

        // First toggle selects all non-protected entries
        assert!(toggle_select_all_cleanable(&entries, &mut selected));
        assert_eq!(selected.len(), 2);
        assert!(selected.contains("~/Proj/build"));
        assert!(selected.contains("~/Proj/dist"));
        assert!(!selected.contains("/System"));

        // Second toggle clears them
        assert!(!toggle_select_all_cleanable(&entries, &mut selected));
        assert!(selected.is_empty());

        // Partial selection upgrades to full selection on toggle
        selected.insert("~/Proj/build".into());
        assert!(toggle_select_all_cleanable(&entries, &mut selected));
        assert_eq!(selected.len(), 2);
    }
}
