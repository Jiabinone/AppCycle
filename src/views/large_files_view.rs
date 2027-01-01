use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use appcycle_core::fs_utils::{expand_home, shorten_home};
use appcycle_core::large_files::duplicates::visible_duplicate_groups;
use appcycle_core::large_files::folders::item_matches_folder;
use appcycle_core::large_files::{
    LargeFileIdentities, LargeFileItem, LargeFileKind, default_large_file_roots,
    scan_large_files_for_removal,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba, Stateful,
    StatefulInteractiveElement, Styled, div, px, rgb, rgba,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, large_files as i18n, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card, checkbox};
use crate::views::roadmap_state::{LargeFilesUiState, PendingRoadmapConfirm};

mod actions;
mod duplicates;
mod hotspots;
use actions::{STALE_FILE_MIN_DAYS, visible_large_file_items, visible_large_file_paths_for_remove};
use duplicates::{
    DuplicateLookup, build_duplicate_lookup, render_duplicate_row_badge,
    render_duplicate_summary_banner,
};
use hotspots::{
    active_folder_filter, count_duplicate_items, duplicate_path_set, is_duplicates_only,
    reconcile_filters_for_report, render_duplicates_only_pill, render_folder_hotspots_bar,
};

const ALL_KINDS: &[LargeFileKind] = &[
    LargeFileKind::AiModel,
    LargeFileKind::Video,
    LargeFileKind::Archive,
    LargeFileKind::DiskImage,
    LargeFileKind::Audio,
    LargeFileKind::Document,
    LargeFileKind::Other,
];
const THRESHOLDS: &[(u64, &str)] = &[
    (50, "50 MB"),
    (100, "100 MB"),
    (500, "500 MB"),
    (1024, "1 GB"),
];

fn muted_label(text: &'static str, p: Palette) -> Div {
    div()
        .text_size(px(11.0))
        .text_color(p.text_subtle)
        .child(text)
}

fn kind_colors(kind: LargeFileKind, p: Palette) -> (Rgba, Rgba) {
    match kind {
        LargeFileKind::AiModel => {
            if p.bg.r < 0.5 {
                (rgba(0x06b6d426), rgb(0x22d3ee))
            } else {
                (rgba(0x0891b21a), rgb(0x0e7490))
            }
        }
        LargeFileKind::Video => (p.accent_soft, p.accent_text),
        LargeFileKind::Archive => (p.warning_soft, p.warning),
        LargeFileKind::DiskImage => (p.danger_soft, p.danger),
        LargeFileKind::Audio => (p.success_soft, p.success),
        LargeFileKind::Document => (rgba(0x8b5cf624), rgb(0x8b5cf6)),
        LargeFileKind::Other => (p.track, p.text_muted),
    }
}

pub(super) fn filter_pill_shell(
    id: impl Into<gpui::ElementId>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(9.0))
        .py(px(4.0))
        .rounded_full()
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .bg(if active { p.accent_soft } else { p.surface })
        .text_size(px(11.0))
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active { p.accent_text } else { p.text_muted })
        .whitespace_nowrap()
}

fn secondary_btn_shell(id: &'static str, enabled: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(11.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(12.0))
        .text_color(if enabled { p.text } else { p.text_subtle })
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LargeRemovalPlan {
    pub(crate) files: BTreeMap<String, u64>,
    identities: LargeFileIdentities,
    custom_root: Option<String>,
    roots: Vec<String>,
    pub(crate) use_trash: bool,
}

impl LargeRemovalPlan {
    fn capture(st: &LargeFilesUiState, use_trash: bool) -> Option<Self> {
        let report = st.report.as_ref()?;
        let paths: HashSet<_> = visible_large_file_paths_for_remove(st).into_iter().collect();
        if st.loading || st.removing || paths.is_empty() {
            return None;
        }
        let selected = report.items.iter().filter(|i| paths.contains(&i.abs_path));
        let files = st.identities.accounted_sizes(selected);
        Some(Self {
            files,
            identities: st.identities.clone(),
            custom_root: st.custom_root.clone(),
            roots: report.roots.clone(),
            use_trash,
        })
    }
}

impl AppCycleView {
    fn effective_large_file_min_mb(&self) -> u64 {
        let m = self.roadmap.large_files.min_mb;
        if m == 0 { 100 } else { m }
    }

    pub(crate) fn trigger_large_files_scan(&mut self, cx: &mut Context<Self>) {
        // 扫描范围变化后，旧报告不能再用于导出或勾选删除。
        if matches!(
            self.roadmap.pending_confirm,
            Some(PendingRoadmapConfirm::LargeFilesRemove(_))
        ) {
            self.roadmap.pending_confirm = None;
        }
        self.roadmap.large_files.report = None;
        let previous = std::mem::take(&mut self.roadmap.large_files.identities);
        if self.roadmap.large_files.loading || self.roadmap.large_files.removing {
            cx.notify();
            return;
        }
        let min_mb = self.effective_large_file_min_mb();
        let custom_root = self.roadmap.large_files.custom_root.clone();
        self.roadmap.large_files.min_mb = min_mb;
        self.roadmap.large_files.loading = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (custom_root, res) = cx
                .background_executor()
                .spawn(async move {
                    let dir = custom_root.as_deref().map(expand_home);
                    let result = scan_large_files_for_removal(dir.as_deref(), min_mb, 200);
                    (custom_root, result)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.large_files.loading = false;
                // 扫描期间的多次切换合并为一次，只发布与当前条件匹配的结果。
                if view.effective_large_file_min_mb() != min_mb
                    || view.roadmap.large_files.custom_root != custom_root
                {
                    view.trigger_large_files_scan(cx);
                    return;
                }
                match res {
                    Ok((report, identities)) => {
                        view.roadmap
                            .large_files
                            .selected_paths
                            .retain(|path| previous.same_file(&identities, path));
                        if let Some(kind) = view.roadmap.large_files.kind_filter
                            && !report.items.iter().any(|i| i.kind == kind)
                        {
                            view.roadmap.large_files.kind_filter = None;
                        }
                        reconcile_filters_for_report(&report);
                        view.roadmap.large_files.identities = identities;
                        view.roadmap.large_files.report = Some(report);
                        view.roadmap.large_files.scanned_once = true;
                    }
                    Err(err) => {
                        view.roadmap.large_files.custom_root = None;
                        view.roadmap.large_files.scanned_once = false;
                        view.roadmap.large_files.selected_paths.clear();
                        view.set_toast(err, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn execute_large_files_remove(
        &mut self,
        plan: Arc<LargeRemovalPlan>,
        cx: &mut Context<Self>,
    ) {
        let current = LargeRemovalPlan::capture(&self.roadmap.large_files, self.settings.use_trash);
        if current.as_ref() != Some(plan.as_ref()) {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "文件或设置已变，请重新确认",
                    "Files or settings changed. Review the selection again.",
                ),
                cx,
            );
            return;
        }
        let use_trash = plan.use_trash;
        self.roadmap.large_files.removing = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (result, vol) = cx
                .background_executor()
                .spawn(async move {
                    let paths: Vec<_> = plan.files.keys().cloned().collect();
                    let mut roots = match plan.custom_root.as_deref() {
                        Some(raw) => vec![expand_home(raw)],
                        None => default_large_file_roots(),
                    };
                    roots.retain(|r| plan.roots.contains(&shorten_home(r)));
                    let res = plan.identities.remove(&paths, &roots, use_trash);
                    let vol = if res.removed > 0 {
                        appcycle_core::fs_utils::root_volume_space()
                    } else {
                        None
                    };
                    (res, vol)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                let size_str = format_size(result.reclaimed_bytes);
                view.roadmap.large_files.removing = false;
                view.roadmap.large_files.selected_paths.clear();
                if result.removed > 0 {
                    view.reclaimed_total_bytes = view
                        .reclaimed_total_bytes
                        .saturating_add(result.reclaimed_bytes);
                    if vol.is_some() {
                        view.volume_space = vol;
                    }
                    view.push_history(
                        HistoryKind::Clean,
                        i18n::history_title(loc, result.removed),
                        i18n::history_detail(loc, use_trash, &size_str),
                        Some(format!("-{size_str}")),
                    );
                }
                let toast = if result.errors.is_empty() {
                    i18n::toast_removed(loc, result.removed, &size_str)
                } else {
                    let first = result.errors.first().map(String::as_str).unwrap_or("");
                    i18n::toast_partial(loc, result.removed, &size_str, result.errors.len(), first)
                };
                view.set_toast(toast, cx);
                view.trigger_large_files_scan(cx);
            });
        })
        .detach();
    }

    fn render_large_file_row(
        &self,
        item: LargeFileItem,
        is_selected: bool,
        dup_info: Option<DuplicateLookup>,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let toggle_path = item.abs_path.clone();
        let reveal_path = item.abs_path.clone();
        let linked = self.roadmap.large_files.identities.is_hard_link(&toggle_path);
        let (badge_bg, badge_fg) = kind_colors(item.kind, p);
        let (age_bg, age_fg) = if item.age_days >= 180 {
            (p.warning_soft, p.warning)
        } else {
            (p.surface, p.text_subtle)
        };

        let name_row = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .min_w(px(0.0))
            .child(
                div()
                    .min_w(px(0.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .truncate()
                    .child(item.name),
            )
            .children(dup_info.map(|info| render_duplicate_row_badge(info, loc, p)))
            .children(linked.then(|| {
                badge(pick_for(loc, "硬链接", "Hard link"), p.track, p.text_muted)
            }));

        let info_col = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(1.0))
            .child(name_row)
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.text_subtle)
                    .truncate()
                    .child(item.path),
            );

        let finder_btn = div()
            .id(("lf-finder", item.id))
            .cursor_pointer()
            .px(px(7.0))
            .py(px(3.0))
            .rounded(px(5.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .text_size(px(10.0))
            .text_color(p.text_muted)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                match reveal_in_finder(&reveal_path) {
                    Ok(()) => this.set_toast(i18n::toast_revealed_in_finder(current_locale()), cx),
                    Err(e) => this.set_toast(e, cx),
                }
            }))
            .child(i18n::btn_finder(loc));

        div()
            .id(("lf-item", item.id))
            .cursor_pointer()
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(8.0))
            .bg(if is_selected {
                p.surface_selected
            } else {
                p.surface_elevated
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                let set = &mut this.roadmap.large_files.selected_paths;
                if !set.remove(&toggle_path) {
                    set.insert(toggle_path.clone());
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(checkbox(is_selected, p))
                    .child(badge(item.kind.label_for(loc), badge_bg, badge_fg))
                    .child(info_col),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(badge(item.age_label, age_bg, age_fg))
                    .child(
                        div()
                            .w(px(74.0))
                            .text_right()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(format_size(item.size_bytes)),
                    )
                    .child(finder_btn),
            )
    }

    pub(crate) fn render_large_files_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let st = &self.roadmap.large_files;
        let min_mb = self.effective_large_file_min_mb();

        let all_items = st
            .report
            .as_ref()
            .map(|r| r.items.as_slice())
            .unwrap_or(&[]);
        let truncated = st.report.as_ref().map(|r| r.truncated).unwrap_or(false);
        let has_report = st.report.is_some() && !st.loading;
        let custom_root = st.custom_root.clone();

        let visible = visible_large_file_items(st);
        let total_bytes = st.identities.visible_bytes(&visible);

        let selected = visible
            .iter()
            .filter(|i| st.selected_paths.contains(&i.abs_path));
        let sizes = st.identities.accounted_sizes(selected);
        let selected_count = sizes.len();
        let selected_bytes = sizes.values().copied().fold(0u64, u64::saturating_add);

        let visible_paths: Vec<String> = visible.iter().map(|i| i.abs_path.clone()).collect();
        let all_visible_selected = !visible_paths.is_empty()
            && visible_paths.iter().all(|x| st.selected_paths.contains(x));

        let active_folder = active_folder_filter();
        let dup_only = is_duplicates_only();
        let dup_groups = st
            .report
            .as_ref()
            .map(|r| r.duplicate_groups.as_slice())
            .unwrap_or(&[]);
        let dup_paths = duplicate_path_set(dup_groups);
        let dup_total = count_duplicate_items(&visible, &dup_paths);

        let scoped = all_items.iter().filter(|i| {
            active_folder
                .as_deref()
                .is_none_or(|f| item_matches_folder(i, f))
                && (!dup_only || dup_paths.contains(&i.abs_path))
        });
        let stale_total = scoped
            .clone()
            .filter(|i| i.age_days >= STALE_FILE_MIN_DAYS)
            .count();
        let matching = scoped.filter(|i| !st.stale_only || i.age_days >= STALE_FILE_MIN_DAYS);
        let base_count = matching.clone().count();
        let kind_counts: Vec<_> = ALL_KINDS
            .iter()
            .copied()
            .filter_map(|kind| {
                let cnt = matching.clone().filter(|i| i.kind == kind).count();
                (cnt > 0).then_some((kind, cnt))
            })
            .collect();

        let vis_toggle_paths = visible_paths.clone();
        let remove_disabled = selected_count == 0 || st.removing;
        let remove_bg = if remove_disabled {
            p.track
        } else if self.settings.use_trash {
            p.accent
        } else {
            p.danger
        };
        let remove_btn = div()
            .id("btn-lf-remove")
            .cursor_pointer()
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(remove_bg)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if remove_disabled {
                p.text_subtle
            } else {
                rgb(0xffffff)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                let st = &this.roadmap.large_files;
                let Some(plan) = LargeRemovalPlan::capture(st, this.settings.use_trash) else {
                    this.set_toast(i18n::toast_select_first(current_locale()), cx);
                    return;
                };
                this.roadmap.pending_confirm =
                    Some(PendingRoadmapConfirm::LargeFilesRemove(Arc::new(plan)));
                cx.notify();
            }))
            .child(i18n::btn_remove(
                loc,
                st.removing,
                selected_count,
                &format_size(selected_bytes),
            ));

        let select_btn = secondary_btn_shell("btn-lf-select-visible", !visible_paths.is_empty(), p)
            .on_click(cx.listener(move |this, _, _, cx| {
                if vis_toggle_paths.is_empty() {
                    return;
                }
                let set = &mut this.roadmap.large_files.selected_paths;
                if all_visible_selected {
                    for path in &vis_toggle_paths {
                        set.remove(path);
                    }
                } else {
                    for path in &vis_toggle_paths {
                        set.insert(path.clone());
                    }
                }
                cx.notify();
            }))
            .child(i18n::btn_select_visible(loc, all_visible_selected));

        let rescan_btn = secondary_btn_shell("btn-lf-rescan", true, p)
            .on_click(cx.listener(|this, _, _, cx| this.trigger_large_files_scan(cx)))
            .child(i18n::btn_rescan(loc, st.loading));

        let choose_folder_btn = secondary_btn_shell("btn-lf-choose-folder", !st.loading, p)
            .on_click(cx.listener(|this, _, _, cx| this.pick_large_files_folder_action(cx)))
            .child(i18n::btn_choose_folder(loc));

        let default_folders_btn = custom_root.as_ref().map(|root| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .child(badge(
                    i18n::custom_root_label(loc, root),
                    p.accent_soft,
                    p.accent_text,
                ))
                .child(
                    secondary_btn_shell("btn-lf-default-folders", !st.loading, p)
                        .on_click(
                            cx.listener(|this, _, _, cx| this.reset_large_files_roots_action(cx)),
                        )
                        .child(i18n::btn_default_folders(loc)),
                )
        });

        let copy_md_btn = secondary_btn_shell("btn-lf-copy-md", has_report, p)
            .on_click(cx.listener(|this, _, _, cx| this.copy_large_files_markdown_action(cx)))
            .child(i18n::btn_copy_md(loc));

        let export_md_btn = secondary_btn_shell("btn-lf-export-md", has_report, p)
            .on_click(cx.listener(|this, _, _, cx| this.export_large_files_markdown_action(cx)))
            .child(i18n::btn_export_md(loc));

        let threshold_row = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(muted_label(i18n::threshold_label(loc), p))
            .children(THRESHOLDS.iter().map(|&(mb, label)| {
                filter_pill_shell(("lf-min-mb", mb as usize), min_mb == mb, p)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.roadmap.large_files.min_mb = mb;
                        this.roadmap.large_files.selected_paths.clear();
                        this.trigger_large_files_scan(cx);
                    }))
                    .child(label)
            }));

        let sort_row = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(muted_label(i18n::sort_label(loc), p))
            .child(
                filter_pill_shell("lf-sort-size", !st.sort_by_age, p)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.roadmap.large_files.sort_by_age = false;
                        cx.notify();
                    }))
                    .child(i18n::sort_by_size(loc)),
            )
            .child(
                filter_pill_shell("lf-sort-age", st.sort_by_age, p)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.roadmap.large_files.sort_by_age = true;
                        cx.notify();
                    }))
                    .child(i18n::sort_by_age(loc)),
            );

        let row = |gap: f32| div().flex().flex_wrap().items_center().gap(px(gap));
        let title = i18n::header_title(
            loc,
            visible.len(),
            &format_size(total_bytes),
            st.loading,
            custom_root.as_deref(),
        );
        let hint = i18n::header_hint(loc, truncated, custom_root.as_deref());
        let heading = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(title),
            )
            .child(div().text_size(px(11.0)).text_color(p.text_muted).child(hint));
        let tools = row(8.0).child(rescan_btn).child(select_btn).child(remove_btn);
        let folders = row(6.0).child(choose_folder_btn).children(default_folders_btn);
        let export = row(6.0).child(copy_md_btn).child(export_md_btn);
        let control_card = card(p)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(row(10.0).justify_between().child(heading).child(tools))
            .child(row(8.0).justify_between().child(folders).child(export))
            .child(row(8.0).justify_between().child(threshold_row).child(sort_row));

        let filter_bar = row(6.0)
            .child(
                filter_pill_shell(("lf-kind", 0usize), st.kind_filter.is_none(), p)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.roadmap.large_files.kind_filter = None;
                        cx.notify();
                    }))
                    .child(i18n::filter_all(loc, base_count)),
            )
            .child(
                filter_pill_shell("lf-stale-only", st.stale_only, p)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.roadmap.large_files.stale_only = !this.roadmap.large_files.stale_only;
                        cx.notify();
                    }))
                    .child(i18n::filter_stale(loc, stale_total)),
            )
            .children(
                (!dup_groups.is_empty())
                    .then(|| render_duplicates_only_pill(dup_total, dup_only, loc, p, cx)),
            )
            .children(
                kind_counts
                    .into_iter()
                    .enumerate()
                    .map(|(idx, (kind, cnt))| {
                        filter_pill_shell(("lf-kind", idx + 1), st.kind_filter == Some(kind), p)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.roadmap.large_files.kind_filter = Some(kind);
                                cx.notify();
                            }))
                            .child(i18n::filter_kind(kind.label_for(loc), cnt))
                    }),
            );

        let dup_lookup = build_duplicate_lookup(dup_groups);
        let folder_items = st.identities.folder_allocations(all_items);
        let hotspots_bar = (!st.loading)
            .then(|| {
                render_folder_hotspots_bar(&folder_items, active_folder.as_deref(), loc, p, cx)
            })
            .flatten();
        let actionable = visible_duplicate_groups(dup_groups, &visible);
        let dup_banner = (!st.loading && !st.removing && !actionable.is_empty())
            .then(|| render_duplicate_summary_banner(&actionable, loc, p, cx));

        let list_body = if st.loading || visible.is_empty() {
            let msg = if st.loading {
                i18n::loading_state(loc, custom_root.as_deref())
            } else {
                i18n::empty_state(
                    loc,
                    st.scanned_once,
                    st.kind_filter.is_some()
                        || st.stale_only
                        || active_folder.is_some()
                        || dup_only,
                    min_mb,
                )
            };
            card(p)
                .p(px(28.0))
                .flex()
                .justify_center()
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(p.text_muted)
                        .child(msg),
                )
                .into_any_element()
        } else {
            card(p)
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(visible.into_iter().map(|item| {
                    let is_selected = st.selected_paths.contains(&item.abs_path);
                    let dup_info = dup_lookup.get(&item.abs_path).copied();
                    self.render_large_file_row(item, is_selected, dup_info, loc, p, cx)
                }))
                .into_any_element()
        };

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(control_card)
            .child(filter_bar)
            .children(hotspots_bar)
            .children(dup_banner)
            .child(
                div()
                    .id("lf-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(list_body),
            )
    }
}

#[cfg(test)]
mod removal_tests {
    use super::*;

    #[test]
    fn same_size_replacement_or_new_destination_invalidates_confirmation() {
        hotspots::reset_hotspot_filters();
        let plan = |path: &str, root: &str, use_trash| {
            let item = LargeFileItem {
                id: 1,
                name: "demo".into(),
                path: path.into(),
                abs_path: path.into(),
                kind: LargeFileKind::Other,
                size_bytes: 4096,
                age_days: 1,
                age_label: String::new(),
                selected: false,
            };
            let st = LargeFilesUiState {
                custom_root: Some(root.into()),
                report: Some(appcycle_core::large_files::LargeFilesReport {
                    roots: vec![root.into()],
                    items: vec![item],
                    ..Default::default()
                }),
                selected_paths: HashSet::from([path.into(), "/hidden".into()]),
                ..Default::default()
            };
            LargeRemovalPlan::capture(&st, use_trash).expect("visible file")
        };
        let first = plan("/a/one", "/a", true);
        assert_eq!(first.files.len(), 1);
        assert_ne!(first, plan("/a/two", "/a", true));
        assert_ne!(first, plan("/a/one", "/", true));
        assert_ne!(first, plan("/a/one", "/a", false));
        let open = || {
            PendingRoadmapConfirm::LargeFilesRemove(Arc::new(plan("/a/one", "/a", true)))
        };
        let current = open();
        let (_, _, _, danger) =
            crate::i18n::startup::confirm_modal_copy(Locale::En, &current, false, false);
        assert!(!danger);
        assert!(current.clone().is_current(Some(&current)));
        assert!(!open().is_current(Some(&current)));
        assert!(!current.is_current(None));
    }
}
