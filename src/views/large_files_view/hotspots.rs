use std::cell::RefCell;
use std::collections::HashSet;

use appcycle_core::format_size;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::large_files::duplicates::DuplicateFileGroup;
use appcycle_core::large_files::folders::{
    LargeFileFolderHotspot, aggregate_large_file_folders, item_matches_folder,
};
use appcycle_core::large_files::{LargeFileItem, LargeFilesReport};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use super::filter_pill_shell;
use crate::app_view::AppCycleView;
use crate::theme::Palette;
use crate::ui::{badge, card, progress_bar};
use crate::views::roadmap_state::{CleanupSubTab, LargeFilesUiState};

const MAX_HOTSPOT_FOLDERS: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct HotspotFilterState {
    selected_folder: Option<String>,
    duplicates_only: bool,
}

thread_local! {
    static HOTSPOT_FILTER_STATE: RefCell<HotspotFilterState> = RefCell::new(HotspotFilterState::default());
}

pub(super) fn active_folder_filter() -> Option<String> {
    HOTSPOT_FILTER_STATE.with(|cell| cell.borrow().selected_folder.clone())
}

pub(super) fn set_folder_filter(folder: Option<String>) {
    HOTSPOT_FILTER_STATE.with(|cell| {
        cell.borrow_mut().selected_folder = folder;
    });
}

pub(super) fn toggle_folder_filter(folder: &str) {
    HOTSPOT_FILTER_STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.selected_folder.as_deref() == Some(folder) {
            state.selected_folder = None;
        } else {
            state.selected_folder = Some(folder.to_string());
        }
    });
}

pub(super) fn is_duplicates_only() -> bool {
    HOTSPOT_FILTER_STATE.with(|cell| cell.borrow().duplicates_only)
}

pub(super) fn toggle_duplicates_only() {
    HOTSPOT_FILTER_STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        state.duplicates_only = !state.duplicates_only;
    });
}

pub(super) fn reset_hotspot_filters() {
    HOTSPOT_FILTER_STATE.with(|cell| {
        *cell.borrow_mut() = HotspotFilterState::default();
    });
}

pub(super) fn reconcile_filters_for_report(report: &LargeFilesReport) {
    let has_multi_folders = aggregate_large_file_folders(&report.items, 2).len() >= 2;
    let has_duplicates = !report.duplicate_groups.is_empty();

    HOTSPOT_FILTER_STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if let Some(folder) = state.selected_folder.as_deref()
            && (!has_multi_folders
                || !report
                    .items
                    .iter()
                    .any(|item| item_matches_folder(item, folder)))
        {
            state.selected_folder = None;
        }
        if !has_duplicates {
            state.duplicates_only = false;
        }
    });
}

pub(super) fn duplicate_path_set(groups: &[DuplicateFileGroup]) -> HashSet<String> {
    let mut paths = HashSet::new();
    for group in groups {
        paths.insert(group.keep_path.clone());
        for path in &group.redundant_paths {
            paths.insert(path.clone());
        }
    }
    paths
}

pub(super) fn count_duplicate_items(items: &[LargeFileItem], dup_paths: &HashSet<String>) -> usize {
    if dup_paths.is_empty() {
        return 0;
    }
    items
        .iter()
        .filter(|item| dup_paths.contains(&item.abs_path))
        .count()
}

pub(super) fn render_duplicates_only_pill(
    dup_count: usize,
    active: bool,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    let label = match loc {
        Locale::ZhHans => format!("仅看重复 ({dup_count})"),
        Locale::En => format!("Duplicates ({dup_count})"),
    };
    filter_pill_shell("lf-duplicates-only", active, p)
        .whitespace_nowrap()
        .on_click(cx.listener(|_, _, _, cx| {
            toggle_duplicates_only();
            cx.notify();
        }))
        .child(label)
}

fn folder_meta(count: usize, pct: u32, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 项 · {pct}%"),
        Locale::En if count == 1 => format!("1 file · {pct}%"),
        Locale::En => format!("{count} files · {pct}%"),
    }
}

fn shared_label(bytes: u64, loc: Locale) -> Option<String> {
    if bytes == 0 {
        return None;
    }
    let size = format_size(bytes);
    Some(match loc {
        Locale::ZhHans => format!("{size} 已计入其他目录"),
        Locale::En => format!("{size} counted in other folders"),
    })
}

fn render_hotspot_card(
    idx: usize,
    spot: LargeFileFolderHotspot,
    selected: bool,
    shared: u64,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    let click_folder = spot.folder_path.clone();
    let space_folder = spot.folder_path.clone();
    let pct = (spot.share_ratio * 100.0).round() as u32;
    let meta_label = folder_meta(spot.file_count, pct, loc);

    let space_btn = div()
        .id(("lf-hotspot-space", idx))
        .cursor_pointer()
        .flex_shrink_0()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(5.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(10.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.accent_text)
        .whitespace_nowrap()
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.roadmap.cleanup_tab = CleanupSubTab::SpaceLens;
            this.trigger_space_scan(space_folder.clone(), cx);
            cx.notify();
        }))
        .child(pick_for(loc, "空间透视", "Space Lens"));

    div()
        .id(("lf-hotspot-card", idx))
        .cursor_pointer()
        .flex_1()
        .min_w(px(176.0))
        .p(px(9.0))
        .rounded(px(9.0))
        .border_1()
        .border_color(if selected { p.accent } else { p.border })
        .bg(if selected {
            p.accent_soft
        } else {
            p.surface_elevated
        })
        .flex()
        .flex_col()
        .gap(px(6.0))
        .on_click(cx.listener(move |_, _, _, cx| {
            toggle_folder_filter(&click_folder);
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if selected { p.accent_text } else { p.text })
                        .truncate()
                        .child(spot.display_path),
                )
                .child(space_btn),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .whitespace_nowrap()
                        .child(format_size(spot.total_bytes)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.text_muted)
                        .whitespace_nowrap()
                        .child(meta_label),
                ),
        )
        .child(progress_bar(
            spot.share_ratio,
            if selected { p.accent } else { p.accent_text },
            p,
            3.5,
        ))
        .children(shared_label(shared, loc).map(|note| {
            div()
                .text_size(px(10.5))
                .text_color(p.text_muted)
                .child(note)
        }))
}

pub(super) fn render_folder_hotspots_bar(
    state: &LargeFilesUiState,
    selected_folder: Option<&str>,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Option<Div> {
    let items = &state.report.as_ref()?.items;
    let allocation = state.identities.folder_allocations(items);
    let hotspots = aggregate_large_file_folders(&allocation, MAX_HOTSPOT_FOLDERS);
    if hotspots.len() < 2 {
        return None;
    }

    let reset_btn = selected_folder.map(|_| {
        div()
            .id("btn-lf-all-folders")
            .cursor_pointer()
            .px(px(8.0))
            .py(px(3.0))
            .rounded_full()
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border_strong)
            .text_size(px(11.0))
            .text_color(p.text)
            .whitespace_nowrap()
            .on_click(cx.listener(|_, _, _, cx| {
                set_folder_filter(None);
                cx.notify();
            }))
            .child(pick_for(loc, "全部目录", "All Folders"))
    });

    let mut cards = Vec::with_capacity(hotspots.len());
    for (idx, spot) in hotspots.into_iter().enumerate() {
        let is_selected = selected_folder == Some(spot.folder_path.as_str());
        let shared = state.identities.counted_elsewhere(items, &spot);
        cards.push(render_hotspot_card(
            idx,
            spot,
            is_selected,
            shared,
            loc,
            p,
            cx,
        ));
    }

    Some(
        card(p)
            .px(px(14.0))
            .py(px(10.0))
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
                            .child(badge(
                                pick_for(loc, "热点目录 Top 5", "Top Folders"),
                                p.accent_soft,
                                p.accent_text,
                            ))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(pick_for(
                                        loc,
                                        "点击目录筛选",
                                        "Select a folder to filter",
                                    )),
                            ),
                    )
                    .children(reset_btn),
            )
            .child(div().flex().flex_wrap().gap(px(8.0)).children(cards)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::large_files::LargeFileKind;

    fn make_item(abs_path: &str, kind: LargeFileKind, size_bytes: u64) -> LargeFileItem {
        let name = abs_path.rsplit('/').next().unwrap_or("file").to_string();
        LargeFileItem {
            id: 1,
            name,
            path: abs_path.into(),
            abs_path: abs_path.into(),
            kind,
            size_bytes,
            age_days: 10,
            age_label: "10d".into(),
            selected: false,
        }
    }

    fn make_dup_group(keep: &str, redundant: &str) -> DuplicateFileGroup {
        DuplicateFileGroup {
            group_id: 1,
            size_bytes: 500,
            paths: vec![keep.to_string(), redundant.to_string()],
            keep_path: keep.to_string(),
            redundant_paths: vec![redundant.to_string()],
            reclaimable_bytes: 500,
        }
    }

    #[test]
    fn shared_bytes_and_singular_folder_labels_are_explicit() {
        assert_eq!(folder_meta(1, 25, Locale::En), "1 file · 25%");
        assert_eq!(folder_meta(2, 40, Locale::En), "2 files · 40%");
        assert_eq!(folder_meta(1, 25, Locale::ZhHans), "1 项 · 25%");
        assert!(shared_label(0, Locale::En).is_none());
        let shared = shared_label(52 * 1024 * 1024, Locale::En).expect("shared");
        assert_eq!(shared, "52.0 MB counted in other folders");
    }

    #[test]
    fn toggle_and_reset_hotspot_filters_update_thread_local_state() {
        reset_hotspot_filters();
        assert_eq!(active_folder_filter(), None);
        assert!(!is_duplicates_only());

        toggle_folder_filter("/tmp/Downloads");
        assert_eq!(active_folder_filter().as_deref(), Some("/tmp/Downloads"));
        toggle_folder_filter("/tmp/Downloads");
        assert_eq!(active_folder_filter(), None);

        toggle_folder_filter("/tmp/Movies");
        toggle_duplicates_only();
        assert_eq!(active_folder_filter().as_deref(), Some("/tmp/Movies"));
        assert!(is_duplicates_only());

        reset_hotspot_filters();
        assert_eq!(active_folder_filter(), None);
        assert!(!is_duplicates_only());
    }

    #[test]
    fn reconcile_filters_keeps_valid_and_clears_stale_or_single_folder_state() {
        reset_hotspot_filters();
        set_folder_filter(Some("/tmp/Downloads".into()));
        toggle_duplicates_only();

        // Two distinct folders + duplicate groups -> both filters remain active.
        let valid_report = LargeFilesReport {
            items: vec![
                make_item("/tmp/Downloads/a.dmg", LargeFileKind::DiskImage, 500),
                make_item("/tmp/Movies/b.mp4", LargeFileKind::Video, 500),
            ],
            duplicate_groups: vec![make_dup_group("/tmp/Downloads/a.dmg", "/tmp/Movies/b.mp4")],
            ..Default::default()
        };
        reconcile_filters_for_report(&valid_report);
        assert_eq!(active_folder_filter().as_deref(), Some("/tmp/Downloads"));
        assert!(is_duplicates_only());

        // Only one folder left + empty duplicate groups -> both filters reset.
        let single_folder_report = LargeFilesReport {
            items: vec![make_item(
                "/tmp/Downloads/a.dmg",
                LargeFileKind::DiskImage,
                500,
            )],
            duplicate_groups: Vec::new(),
            ..Default::default()
        };
        reconcile_filters_for_report(&single_folder_report);
        assert_eq!(active_folder_filter(), None);
        assert!(!is_duplicates_only());

        // Missing selected folder even with >=2 folders -> folder resets, duplicates_only kept if present.
        set_folder_filter(Some("/tmp/OldFolder".into()));
        toggle_duplicates_only();
        reconcile_filters_for_report(&valid_report);
        assert_eq!(active_folder_filter(), None);
        assert!(is_duplicates_only());

        reset_hotspot_filters();
    }

    #[test]
    fn duplicate_path_set_and_count_include_keep_and_redundant_paths() {
        let items = vec![
            make_item("/tmp/Downloads/a.dmg", LargeFileKind::DiskImage, 500),
            make_item("/tmp/Movies/b.mp4", LargeFileKind::Video, 500),
            make_item("/tmp/Desktop/unique.zip", LargeFileKind::Archive, 900),
        ];
        let groups = vec![make_dup_group("/tmp/Downloads/a.dmg", "/tmp/Movies/b.mp4")];
        let set = duplicate_path_set(&groups);
        assert_eq!(set.len(), 2);
        assert_eq!(count_duplicate_items(&items, &set), 2);
    }
}
