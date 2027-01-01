use std::sync::{Mutex, OnceLock};

use appcycle_core::format_size;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::space_lens::{
    SpaceBreakdown, SpaceEntry, SpaceEntryFilter, SpaceSnapshot, SpaceTopFile,
    analyze_space_breakdown, scan_dir_top_files,
};
use appcycle_core::trash::reveal_in_finder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{cleanup as i18n, current_locale};
use crate::theme::Palette;
use crate::ui::{badge, card};
use crate::views::roadmap_state::PendingRoadmapConfirm;

const TOP_FILES_LIMIT: usize = 10;

#[derive(Default)]
struct SpaceLensExtraUiState {
    filter: SpaceEntryFilter,
    top_root: Option<String>,
    top_expanded: bool,
    top_request_id: u64,
    top_loading: bool,
    top_result: Option<Result<Vec<SpaceTopFile>, String>>,
}

impl SpaceLensExtraUiState {
    fn invalidate_top_files(&mut self) {
        self.top_request_id = self.top_request_id.wrapping_add(1);
        self.top_loading = false;
        self.top_result = None;
    }

    fn begin_top_scan(&mut self, root: &str) -> Option<u64> {
        if self.top_root.as_deref() == Some(root) && self.top_loading {
            return None;
        }
        self.invalidate_top_files();
        self.top_root = Some(root.to_string());
        self.top_expanded = true;
        self.top_loading = true;
        Some(self.top_request_id)
    }

    fn finish_top_scan(&mut self, id: u64, result: Result<Vec<SpaceTopFile>, String>) {
        if self.top_request_id == id && self.top_loading {
            self.top_loading = false;
            self.top_result = Some(result);
        }
    }
}

static SPACE_EXTRA_UI_STATE: OnceLock<Mutex<SpaceLensExtraUiState>> = OnceLock::new();

fn with_ui_state<R>(f: impl FnOnce(&mut SpaceLensExtraUiState) -> R) -> R {
    let lock = SPACE_EXTRA_UI_STATE.get_or_init(|| Mutex::new(SpaceLensExtraUiState::default()));
    let mut guard = match lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

#[derive(Clone)]
struct TopFilesDrawerSnapshot {
    expanded: bool,
    loading: bool,
    result: Option<Result<Vec<SpaceTopFile>, String>>,
}

pub(super) fn current_space_filter() -> SpaceEntryFilter {
    with_ui_state(|st| st.filter)
}

pub(super) fn sync_top_files_root(root_path: &str) {
    with_ui_state(|st| {
        if st.top_root.as_deref() != Some(root_path) {
            st.top_root = Some(root_path.to_string());
            st.top_expanded = false;
            st.invalidate_top_files();
        }
    });
}

pub(super) fn invalidate_top_files_cache() -> bool {
    with_ui_state(|st| {
        st.invalidate_top_files();
        st.top_expanded
    })
}

fn read_top_drawer_snapshot(root_path: &str) -> TopFilesDrawerSnapshot {
    with_ui_state(|st| {
        if st.top_root.as_deref() != Some(root_path) {
            return TopFilesDrawerSnapshot {
                expanded: false,
                loading: false,
                result: None,
            };
        }
        TopFilesDrawerSnapshot {
            expanded: st.top_expanded,
            loading: st.top_loading,
            result: st.top_result.clone(),
        }
    })
}

fn filter_match_count(entries: &[SpaceEntry], filter: SpaceEntryFilter) -> usize {
    entries
        .iter()
        .filter(|e| match filter {
            SpaceEntryFilter::All => true,
            SpaceEntryFilter::DirsOnly => e.is_dir,
            SpaceEntryFilter::FilesOnly => !e.is_dir,
            SpaceEntryFilter::CleanableOnly => !e.protected,
        })
        .count()
}

impl AppCycleView {
    pub(crate) fn trigger_scan_space_top_files(
        &mut self,
        root_path: String,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.space.current_snapshot().is_none()
            || self.roadmap.space.current_root != root_path
        {
            return;
        }
        let Some(request_id) = with_ui_state(|st| st.begin_top_scan(&root_path)) else {
            return;
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { scan_dir_top_files(&root_path, TOP_FILES_LIMIT) })
                .await;
            let _ = this.update(cx, |_, cx| {
                with_ui_state(|st| st.finish_top_scan(request_id, res));
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_top_files_drawer(&mut self, root_path: String, cx: &mut Context<Self>) {
        let should_scan = with_ui_state(|st| {
            if st.top_root.as_deref() != Some(root_path.as_str()) {
                st.top_root = Some(root_path.clone());
                st.top_expanded = true;
                st.invalidate_top_files();
                return true;
            }
            if st.top_expanded {
                st.top_expanded = false;
                false
            } else {
                st.top_expanded = true;
                st.top_result.is_none() && !st.top_loading
            }
        });
        if should_scan {
            self.trigger_scan_space_top_files(root_path, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn render_space_breakdown_and_toolbar(
        &self,
        snap: &SpaceSnapshot,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let breakdown = analyze_space_breakdown(&snap.entries);
        let active_filter = current_space_filter();
        let top_snap = read_top_drawer_snapshot(&snap.root_path);
        let root_for_toggle = snap.root_path.clone();
        let root_for_rescan = snap.root_path.clone();

        let filters = [
            SpaceEntryFilter::All,
            SpaceEntryFilter::DirsOnly,
            SpaceEntryFilter::FilesOnly,
            SpaceEntryFilter::CleanableOnly,
        ];

        let top_btn_label = if top_snap.loading {
            pick_for(loc, "扫描 Top 文件中…", "Scanning Top Files…").to_string()
        } else if top_snap.expanded {
            pick_for(loc, "收起 Top 文件", "Hide Top Files").to_string()
        } else if let Some(Ok(ref files)) = top_snap.result {
            format!(
                "{} ({})",
                pick_for(loc, "深层 Top 文件", "Top Files"),
                files.len()
            )
        } else {
            pick_for(loc, "深层 Top 文件", "Top Files").to_string()
        };

        card(p)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .children(
                (!breakdown.buckets.is_empty())
                    .then(|| render_breakdown_section(&breakdown, loc, p)),
            )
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
                            .gap(px(6.0))
                            .children(filters.into_iter().enumerate().map(|(i, f)| {
                                let selected = active_filter == f;
                                let count = filter_match_count(&snap.entries, f);
                                div()
                                    .id(("space-filter-pill", i))
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(if selected { p.accent } else { p.border })
                                    .bg(if selected {
                                        p.accent_soft
                                    } else {
                                        p.surface_elevated
                                    })
                                    .text_size(px(11.0))
                                    .font_weight(if selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if selected {
                                        p.accent_text
                                    } else {
                                        p.text_muted
                                    })
                                    .hover(|s| s.border_color(p.accent).text_color(p.text))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        with_ui_state(|st| {
                                            st.filter = f;
                                        });
                                        if let Some(snap) = this.roadmap.space.current_snapshot() {
                                            super::retain_existing_entries(&snap.entries);
                                        }
                                        cx.notify();
                                    }))
                                    .child(format!("{} ({})", f.label_for(loc), count))
                            })),
                    )
                    .child(
                        div()
                            .id("btn-space-top-files-toggle")
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(if top_snap.expanded {
                                p.accent
                            } else {
                                p.border_strong
                            })
                            .bg(if top_snap.expanded {
                                p.accent_soft
                            } else {
                                p.surface_elevated
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if top_snap.expanded {
                                p.accent_text
                            } else {
                                p.text
                            })
                            .hover(|s| s.border_color(p.accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_top_files_drawer(root_for_toggle.clone(), cx);
                            }))
                            .child(top_btn_label),
                    ),
            )
            .children(
                top_snap
                    .expanded
                    .then(|| self.render_top_files_drawer(&top_snap, root_for_rescan, loc, p, cx)),
            )
    }

    fn render_top_files_drawer(
        &self,
        top_snap: &TopFilesDrawerSnapshot,
        root_path: String,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let use_trash = self.settings.use_trash;
        let count_text = match &top_snap.result {
            Some(Ok(files)) => Some(format!("{} / {}", files.len(), TOP_FILES_LIMIT)),
            _ => None,
        };

        div()
            .pt(px(8.0))
            .border_t_1()
            .border_color(p.border)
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
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "当前目录深层 Top 10 大文件",
                                        "Top 10 Largest Files in Tree",
                                    )),
                            )
                            .children(
                                count_text.map(|txt| badge(txt, p.surface_elevated, p.text_muted)),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-space-top-files-rescan")
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.surface_elevated)
                            .text_size(px(10.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_scan_space_top_files(root_path.clone(), cx);
                            }))
                            .child(if top_snap.loading {
                                pick_for(loc, "扫描中…", "Scanning…")
                            } else {
                                pick_for(loc, "重新扫描", "Rescan")
                            }),
                    ),
            )
            .child(if top_snap.loading {
                div()
                    .py(px(10.0))
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .child(pick_for(
                        loc,
                        "正在深层扫描当前目录树中的大文件（已跳过符号链接）…",
                        "Scanning directory tree for largest files (symlinks skipped)…",
                    ))
                    .into_any_element()
            } else if let Some(Err(err)) = &top_snap.result {
                div()
                    .py(px(6.0))
                    .text_size(px(11.0))
                    .text_color(p.danger)
                    .child(err.clone())
                    .into_any_element()
            } else if let Some(Ok(files)) = &top_snap.result {
                if files.is_empty() {
                    div()
                        .py(px(8.0))
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(pick_for(
                            loc,
                            "当前目录树下未发现非空文件。",
                            "No non-empty files found in this directory tree.",
                        ))
                        .into_any_element()
                } else {
                    div()
                        .id("space-top-files-scroll")
                        .max_h(px(260.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(files.iter().enumerate().map(|(idx, f)| {
                            let path_finder = f.path.clone();
                            let path_del = f.path.clone();
                            let sz = f.size_bytes;
                            div()
                                .id(("space-top-file-row", idx))
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .w(px(7.0))
                                                        .h(px(7.0))
                                                        .rounded_full()
                                                        .flex_shrink_0()
                                                        .bg(rgb(f.category.color())),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.text)
                                                        .child(format!("#{} {}", idx + 1, f.name)),
                                                )
                                                .child(badge(
                                                    f.category.label_for(loc),
                                                    p.surface,
                                                    p.text_muted,
                                                ))
                                                .children(f.protected.then(|| {
                                                    badge(
                                                        i18n::space_badge_protected(loc),
                                                        p.surface,
                                                        p.text_subtle,
                                                    )
                                                })),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(p.text_subtle)
                                                .overflow_hidden()
                                                .child(f.rel_path.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .whitespace_nowrap()
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text)
                                                .child(format_size(f.size_bytes)),
                                        )
                                        .child(
                                            div()
                                                .id(("space-top-file-finder", idx))
                                                .flex_shrink_0()
                                                .whitespace_nowrap()
                                                .cursor_pointer()
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(5.0))
                                                .bg(p.surface)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_size(px(10.0))
                                                .text_color(p.text_muted)
                                                .hover(|s| {
                                                    s.border_color(p.accent).text_color(p.text)
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Err(err) = reveal_in_finder(&path_finder)
                                                    {
                                                        this.set_toast(err, cx);
                                                    }
                                                }))
                                                .child("Finder"),
                                        )
                                        .children((!f.protected).then(|| {
                                            div()
                                                .id(("space-top-file-del", idx))
                                                .flex_shrink_0()
                                                .whitespace_nowrap()
                                                .cursor_pointer()
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(5.0))
                                                .bg(p.danger_soft)
                                                .text_size(px(10.0))
                                                .text_color(p.danger)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.roadmap.pending_confirm =
                                                        Some(PendingRoadmapConfirm::SpaceDelete {
                                                            path: path_del.clone(),
                                                            size_bytes: sz,
                                                        });
                                                    cx.notify();
                                                }))
                                                .child(i18n::space_btn_delete(loc, use_trash))
                                        })),
                                )
                        }))
                        .into_any_element()
                }
            } else {
                div().into_any_element()
            })
    }
}

fn render_breakdown_section(
    breakdown: &SpaceBreakdown,
    loc: Locale,
    p: Palette,
) -> impl IntoElement {
    let segs = breakdown.buckets.iter().take(6).enumerate().map(|(i, b)| {
        div()
            .id(("space-bd-seg", i))
            .flex_grow(b.ratio.max(0.02))
            .min_w(px(6.0))
            .h_full()
            .bg(rgb(b.category.color()))
    });

    let legends = breakdown.buckets.iter().take(6).enumerate().map(|(i, b)| {
        let pct = (b.ratio * 100.0).clamp(0.0, 100.0);
        div()
            .id(("space-bd-legend", i))
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(
                div()
                    .w(px(7.0))
                    .h(px(7.0))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(rgb(b.category.color())),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .whitespace_nowrap()
                    .child(format!(
                        "{} {:.1}% ({})",
                        b.category.label_for(loc),
                        pct,
                        format_size(b.size_bytes)
                    )),
            )
    });

    div()
        .flex()
        .flex_col()
        .gap(px(7.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(pick_for(loc, "类型占用构成", "Type Breakdown")),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_subtle)
                        .child(format_size(breakdown.total_bytes)),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(10.0))
                .rounded_full()
                .overflow_hidden()
                .bg(p.track)
                .border_1()
                .border_color(p.border)
                .flex()
                .gap(px(1.5))
                .children(segs),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.0))
                .children(legends),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_top_file_requests_cannot_replace_a_reopened_drawer() {
        let mut state = SpaceLensExtraUiState::default();
        let first = state.begin_top_scan("~/A").expect("first");
        assert!(state.begin_top_scan("~/A").is_none());
        state.invalidate_top_files();
        let latest = state.begin_top_scan("~/A").expect("second");
        state.finish_top_scan(first, Err("old error".into()));
        assert!(state.top_loading && state.top_result.is_none());
        state.finish_top_scan(latest, Ok(Vec::new()));
        assert!(!state.top_loading);
        assert!(matches!(state.top_result, Some(Ok(_))));
    }

    #[test]
    fn sync_top_files_root_resets_cached_drawer_when_root_changes() {
        sync_top_files_root("~/Downloads");
        with_ui_state(|st| {
            st.top_expanded = true;
            st.top_loading = true;
            st.top_result = Some(Ok(Vec::new()));
        });
        sync_top_files_root("~/Downloads");
        let same = read_top_drawer_snapshot("~/Downloads");
        assert!(same.expanded);
        assert!(same.loading);
        assert!(same.result.is_some());

        sync_top_files_root("~/Documents");
        let switched = read_top_drawer_snapshot("~/Documents");
        assert!(!switched.expanded);
        assert!(!switched.loading);
        assert!(switched.result.is_none());
    }
}
