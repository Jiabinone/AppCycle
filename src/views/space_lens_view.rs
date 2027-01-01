use appcycle_core::fs_utils::shorten_home;
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::project_purge::pick_directory_path;
use appcycle_core::space_lens::batch_ops::visible_space_entries;
use appcycle_core::space_lens::{
    delete_space_entry, export_space_snapshot_markdown, format_space_snapshot_markdown,
    parent_space_root, preset_space_roots, scan_space_directory, space_breadcrumbs,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

mod batch_bookmarks;
mod breakdown_ui;

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, cleanup as i18n, current_locale, pick_for};
use crate::ui::{badge, card, progress_bar};
use crate::views::roadmap_state::PendingRoadmapConfirm;
use batch_bookmarks::{retain_existing_entries, sync_batch_root};
use breakdown_ui::{current_space_filter, invalidate_top_files_cache, sync_top_files_root};

fn batch_confirm_prompt(loc: Locale, use_trash: bool, count: usize, bytes: u64) -> String {
    let size = format_size(bytes);
    let noun = if count == 1 { "item" } else { "items" };
    match (loc, use_trash) {
        (Locale::ZhHans, true) => {
            format!("确认将选中的 {count} 项（预计释放 {size}）移入废纸篓？")
        }
        (Locale::ZhHans, false) => {
            format!("确认永久删除选中的 {count} 项（预计释放 {size}）？此操作不可撤销。")
        }
        (Locale::En, true) => format!("Move {count} selected {noun} ({size}) to Trash?"),
        (Locale::En, false) => {
            format!("Permanently delete {count} selected {noun} ({size})? This cannot be undone.")
        }
    }
}

fn batch_done_toast(
    loc: Locale,
    use_trash: bool,
    deleted: usize,
    reclaimed: u64,
    failed: &[(String, String)],
) -> String {
    let size = format_size(reclaimed);
    if failed.is_empty() {
        return match (loc, use_trash) {
            (Locale::ZhHans, true) => format!("已批量移入废纸篓 {deleted} 项（释放 {size}）"),
            (Locale::ZhHans, false) => format!("已批量永久删除 {deleted} 项（释放 {size}）"),
            (Locale::En, true) => {
                let noun = if deleted == 1 { "item" } else { "items" };
                format!("Moved {deleted} {noun} to Trash ({size} reclaimed)")
            }
            (Locale::En, false) => {
                let noun = if deleted == 1 { "item" } else { "items" };
                format!("Permanently deleted {deleted} {noun} ({size} reclaimed)")
            }
        };
    }
    let fail_count = failed.len();
    let first_err = failed.first().map(|(_, e)| e.as_str()).unwrap_or_default();
    if deleted == 0 {
        return match loc {
            Locale::ZhHans => format!("批量清理失败（{fail_count} 项）：{first_err}"),
            Locale::En => format!("Batch cleanup failed ({fail_count}): {first_err}"),
        };
    }
    match loc {
        Locale::ZhHans => {
            format!("已清理 {deleted} 项（释放 {size}），{fail_count} 项失败：{first_err}")
        }
        Locale::En => {
            format!("Cleaned {deleted} items ({size} reclaimed), {fail_count} failed: {first_err}")
        }
    }
}

impl AppCycleView {
    pub(crate) fn trigger_space_scan(&mut self, root_path: String, cx: &mut Context<Self>) {
        if root_path.trim().is_empty() {
            return;
        }
        sync_top_files_root(&root_path);
        let refresh_top = invalidate_top_files_cache();
        sync_batch_root(&root_path);
        if matches!(
            self.roadmap.pending_confirm,
            Some(PendingRoadmapConfirm::SpaceDelete { .. })
        ) {
            self.roadmap.pending_confirm = None;
        }
        let request = self.roadmap.space.begin_scan(root_path.clone());
        cx.notify();
        let Some(id) = request else {
            return;
        };

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { scan_space_directory(&root_path) })
                .await;
            let _ = this.update(cx, |view, cx| {
                if !view.roadmap.space.finish_scan(id, res) {
                    view.trigger_space_scan(view.roadmap.space.current_root.clone(), cx);
                    return;
                }
                if let Some(snap) = view.roadmap.space.current_snapshot() {
                    sync_top_files_root(&snap.root_path);
                    sync_batch_root(&snap.root_path);
                    retain_existing_entries(&snap.entries);
                    if refresh_top {
                        view.trigger_scan_space_top_files(snap.root_path.clone(), cx);
                    }
                } else {
                    retain_existing_entries(&[]);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_space_delete(
        &mut self,
        target_path: String,
        size_bytes: u64,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.space.current_snapshot().is_none() {
            return;
        }
        let use_trash = self.settings.use_trash;
        let cur_root = self.roadmap.space.current_root.clone();
        cx.spawn(async move |this, cx| {
            let p_del = target_path.clone();
            let res = cx
                .background_executor()
                .spawn(async move { delete_space_entry(&p_del, use_trash) })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(()) => {
                    let loc = current_locale();
                    let size_str = format_size(size_bytes);
                    view.reclaimed_total_bytes =
                        view.reclaimed_total_bytes.saturating_add(size_bytes);
                    view.volume_space = appcycle_core::fs_utils::root_volume_space();
                    view.push_history(
                        HistoryKind::Clean,
                        i18n::space_history_title(loc).into(),
                        target_path.clone(),
                        Some(format!("-{}", size_str)),
                    );
                    view.set_toast(
                        i18n::space_toast_deleted(loc, use_trash, &target_path, &size_str),
                        cx,
                    );
                    if view.roadmap.space.may_refresh_after_delete(&cur_root) {
                        view.trigger_space_scan(cur_root, cx);
                    }
                }
                Err(e) => view.set_toast(e, cx),
            });
        })
        .detach();
    }

    pub(crate) fn pick_space_root_action(&mut self, cx: &mut Context<Self>) {
        let prompt = pick_for(
            current_locale(),
            "选择要透视分析的目录",
            "Choose a folder to analyze disk usage",
        );
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move { pick_directory_path(prompt) })
                .await;
            let Some(dir) = picked else {
                return;
            };
            let short = shorten_home(&dir);
            let _ = this.update(cx, |view, cx| {
                view.trigger_space_scan(short, cx);
            });
        })
        .detach();
    }

    pub(crate) fn copy_space_markdown_action(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.roadmap.space.current_snapshot() else {
            return;
        };
        let loc = current_locale();
        let md = format_space_snapshot_markdown(snap, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制目录占用清单 (Markdown) 到剪贴板",
                    "Copied disk usage Markdown report to clipboard",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制目录占用清单失败：{}", e),
                    Locale::En => format!("Failed to copy disk usage report: {}", e),
                },
                cx,
            ),
        }
    }

    pub(crate) fn export_space_markdown_action(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.roadmap.space.current_snapshot().cloned() else {
            return;
        };
        let loc = current_locale();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_space_snapshot_markdown(&snap, loc) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(path) => {
                        let disp = shorten_home(&path);
                        view.set_toast(
                            match loc {
                                Locale::ZhHans => format!("已导出目录占用清单至 {}", disp),
                                Locale::En => format!("Exported disk usage report to {}", disp),
                            },
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(
                        match loc {
                            Locale::ZhHans => format!("导出目录占用清单失败：{}", e),
                            Locale::En => format!("Failed to export disk usage report: {}", e),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_space_lens_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let st = &self.roadmap.space;
        let presets = preset_space_roots();
        let preset_paths: Vec<String> = presets.iter().map(|(_, rp)| rp.clone()).collect();
        let cur_root = if st.current_root.is_empty() {
            "~".to_string()
        } else {
            st.current_root.clone()
        };
        let parent_root = parent_space_root(&cur_root);
        let cur_finder = cur_root.clone();
        let snapshot = st.current_snapshot();
        let has_snapshot = snapshot.is_some();
        let crumbs = space_breadcrumbs(&cur_root);

        let treemap_blocks = snapshot.map(|snap| {
            let top: Vec<_> = snap.entries.iter().take(8).cloned().collect();
            let top_sum: f32 = top.iter().map(|e| e.ratio.max(0.05)).sum::<f32>().max(0.01);
            div().flex().flex_col().gap(px(8.0)).child(
                div()
                    .w_full()
                    .h(px(72.0))
                    .rounded(px(10.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .gap(px(2.0))
                    .bg(p.bg)
                    .children(top.into_iter().enumerate().map(|(i, e)| {
                        let weight = (e.ratio.max(0.05) / top_sum).max(0.06);
                        let pct = (e.ratio * 100.0).round() as u32;
                        let next_path = e.path.clone();
                        let is_dir = e.is_dir;
                        div()
                            .id(("tm-block", i))
                            .flex_grow(weight)
                            .min_w(px(52.0))
                            .h_full()
                            .p(px(8.0))
                            .bg(rgb(e.color))
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .justify_between()
                            .overflow_hidden()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if is_dir {
                                    this.trigger_space_scan(next_path.clone(), cx);
                                } else {
                                    let _ = reveal_in_finder(&next_path);
                                }
                            }))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .overflow_hidden()
                                    .child(e.name),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(rgb(0xf1f5f9))
                                    .child(format!("{} · {}%", format_size(e.size_bytes), pct)),
                            )
                    })),
            )
        });

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                card(p)
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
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
                                    .children(presets.into_iter().enumerate().map(|(i, (lbl, rp))| {
                                        let active = cur_root == rp;
                                        let rp_c = rp.clone();
                                        div()
                                            .id(("space-preset", i))
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(if active { p.accent } else { p.border })
                                            .bg(if active { p.accent_soft } else { p.surface })
                                            .text_size(px(11.0))
                                            .text_color(if active {
                                                p.accent_text
                                            } else {
                                                p.text_muted
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_space_scan(rp_c.clone(), cx);
                                            }))
                                            .child(lbl)
                                    }))
                                    .children(self.render_space_bookmarks_pills(
                                        &cur_root,
                                        &preset_paths,
                                        cx,
                                    ))
                                    .child(
                                        div()
                                            .id("btn-space-pick-dir")
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .bg(p.surface_elevated)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .hover(|s| s.border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.pick_space_root_action(cx);
                                            }))
                                            .child(pick_for(
                                                loc,
                                                "选择目录…",
                                                "Choose Folder…",
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .children(has_snapshot.then(|| {
                                        div()
                                            .id("btn-space-copy-md")
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(5.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy_space_markdown_action(cx);
                                            }))
                                            .child(pick_for(
                                                loc,
                                                "复制清单 (MD)",
                                                "Copy Report (MD)",
                                            ))
                                    }))
                                    .children(has_snapshot.then(|| {
                                        div()
                                            .id("btn-space-export-md")
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(5.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .hover(|s| s.border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.export_space_markdown_action(cx);
                                            }))
                                            .child(pick_for(loc, "导出 MD", "Export MD"))
                                    }))
                                    .child(
                                        div()
                                            .id("btn-space-refresh")
                                            .cursor_pointer()
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let r = if this.roadmap.space.current_root.is_empty() {
                                                    "~".into()
                                                } else {
                                                    this.roadmap.space.current_root.clone()
                                                };
                                                this.trigger_space_scan(r, cx);
                                            }))
                                            .child(i18n::space_btn_refresh(loc, st.loading)),
                                    ),
                            ),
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
                                    .gap(px(4.0))
                                    .children(parent_root.map(|parent| {
                                        div()
                                            .id("btn-space-up")
                                            .cursor_pointer()
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(5.0))
                                            .border_1()
                                            .border_color(p.border)
                                            .bg(p.surface_elevated)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .hover(|s| s.border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_space_scan(parent.clone(), cx);
                                            }))
                                            .child(pick_for(loc, "↑ 上级", "↑ Up"))
                                    }))
                                    .children(crumbs.into_iter().enumerate().map(|(i, (name, path))| {
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .children((i > 0).then(|| {
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_subtle)
                                                    .child("/")
                                            }))
                                            .child(
                                                div()
                                                    .id(("space-crumb", i))
                                                    .cursor_pointer()
                                                    .px(px(6.0))
                                                    .py(px(2.0))
                                                    .rounded(px(5.0))
                                                    .bg(p.surface_elevated)
                                                    .text_size(px(11.0))
                                                    .text_color(p.text)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.trigger_space_scan(path.clone(), cx);
                                                    }))
                                                    .child(name),
                                            )
                                    }))
                                    .children(snapshot.map(|snap| {
                                        div()
                                            .ml(px(8.0))
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent_text)
                                            .child(i18n::space_total_summary(
                                                loc,
                                                &format_size(snap.total_bytes),
                                                snap.entries.len(),
                                            ))
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-space-cur-finder")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(5.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(10.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.border_color(p.accent).text_color(p.text))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Err(err) = reveal_in_finder(&cur_finder) {
                                            this.set_toast(err, cx);
                                        }
                                    }))
                                    .child("Finder"),
                            ),
                    )
                    .children(treemap_blocks),
            )
            .children(snapshot.map(|snap| self.render_space_breakdown_and_toolbar(snap, cx)))
            .children(snapshot.and_then(|snap| self.render_space_batch_bar(snap, cx)))
            .child(
                div()
                    .id("space-list-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(if st.loading {
                        vec![
                            card(p)
                                .p(px(28.0))
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(p.text_muted)
                                        .child(i18n::space_loading(loc)),
                                )
                                .into_any_element(),
                        ]
                    } else if let Some(ref err) = st.error {
                        vec![
                            card(p)
                                .p(px(24.0))
                                .child(div().text_size(px(12.0)).text_color(p.danger).child(err.clone()))
                                .into_any_element(),
                        ]
                    } else if let Some(snap) = snapshot {
                        let filtered = visible_space_entries(&snap.entries, current_space_filter());
                        if filtered.is_empty() {
                            vec![
                                card(p)
                                    .p(px(20.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(p.text_muted)
                                            .child(if snap.entries.is_empty() {
                                                pick_for(
                                                    loc,
                                                    "当前目录下暂无非空子项。",
                                                    "No non-empty items in this directory.",
                                                )
                                            } else {
                                                pick_for(
                                                    loc,
                                                    "当前筛选条件下暂无匹配项。",
                                                    "No matching items for the current filter.",
                                                )
                                            }),
                                    )
                                    .into_any_element(),
                            ]
                        } else {
                            filtered
                                .into_iter()
                                .enumerate()
                                .map(|(i, e)| {
                                let path_drill = e.path.clone();
                                let path_finder = e.path.clone();
                                let path_del = e.path.clone();
                                let sz = e.size_bytes;
                                let is_dir = e.is_dir;
                                div()
                                    .id(("space-row", i))
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .rounded(px(9.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(10.0))
                                            .child(self.render_space_row_checkbox(i, &e, cx))
                                            .child(
                                                div()
                                                    .id(("space-open", i))
                                                    .cursor_pointer()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if is_dir {
                                                            this.trigger_space_scan(
                                                                path_drill.clone(),
                                                                cx,
                                                            );
                                                        } else {
                                                            let _ = reveal_in_finder(&path_drill);
                                                        }
                                                    }))
                                                    .child(
                                                        div()
                                                            .w(px(8.0))
                                                            .h(px(8.0))
                                                            .rounded_full()
                                                            .bg(rgb(e.color)),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(if e.is_dir {
                                                                format!("{}/", e.name)
                                                            } else {
                                                                e.name.clone()
                                                            }),
                                                    )
                                                    .children(e.protected.then(|| {
                                                        badge(
                                                            i18n::space_badge_protected(loc),
                                                            p.surface_elevated,
                                                            p.text_subtle,
                                                        )
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(format_size(e.size_bytes)),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("space-finder", i))
                                                            .cursor_pointer()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            .rounded(px(5.0))
                                                            .bg(p.surface_elevated)
                                                            .text_size(px(10.0))
                                                            .text_color(p.text_muted)
                                                            .on_click(cx.listener(
                                                                move |_, _, _, _| {
                                                                    let _ = reveal_in_finder(
                                                                        &path_finder,
                                                                    );
                                                                },
                                                            ))
                                                            .child("Finder"),
                                                    )
                                                    .children((!e.protected).then(|| {
                                                        div()
                                                            .id(("space-del", i))
                                                            .cursor_pointer()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            .rounded(px(5.0))
                                                            .bg(p.danger_soft)
                                                            .text_size(px(10.0))
                                                            .text_color(p.danger)
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.roadmap.pending_confirm =
                                                                        Some(
                                                                            PendingRoadmapConfirm::SpaceDelete {
                                                                                path: path_del
                                                                                    .clone(),
                                                                                size_bytes: sz,
                                                                            },
                                                                        );
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(i18n::space_btn_delete(
                                                                loc,
                                                                self.settings.use_trash,
                                                            ))
                                                    })),
                                            ),
                                    )
                                    .child(progress_bar(e.ratio.max(0.01), rgb(e.color), p, 4.0))
                                    .into_any_element()
                            })
                            .collect()
                        }
                    } else {
                        vec![
                            card(p)
                                .p(px(24.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(p.text_muted)
                                        .child(i18n::space_empty_hint(loc)),
                                )
                                .into_any_element(),
                        ]
                    }),
            )
    }
}
