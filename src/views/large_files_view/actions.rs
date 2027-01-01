use appcycle_core::fs_utils::shorten_home;
use appcycle_core::large_files::LargeFileItem;
use appcycle_core::large_files::folders::item_matches_folder;
use appcycle_core::large_files::report::{
    export_large_files_markdown_to_downloads, format_visible_markdown,
};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::project_purge::pick_directory_path;
use gpui::Context;

use super::hotspots::{
    active_folder_filter, duplicate_path_set, is_duplicates_only, reset_hotspot_filters,
};
use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, large_files as i18n};
use crate::views::roadmap_state::LargeFilesUiState;

pub(super) const STALE_FILE_MIN_DAYS: u32 = 180;

pub(super) fn filter_large_file_items(
    st: &LargeFilesUiState,
    folder_filter: Option<&str>,
    duplicates_only: bool,
) -> Vec<LargeFileItem> {
    let all_items = st
        .report
        .as_ref()
        .map(|r| r.items.as_slice())
        .unwrap_or(&[]);
    let dup_paths = if duplicates_only {
        st.report
            .as_ref()
            .map(|r| duplicate_path_set(&r.duplicate_groups))
            .unwrap_or_default()
    } else {
        Default::default()
    };

    let mut visible: Vec<LargeFileItem> = all_items
        .iter()
        .filter(|i| {
            st.kind_filter.is_none_or(|k| i.kind == k)
                && (!st.stale_only || i.age_days >= STALE_FILE_MIN_DAYS)
                && folder_filter.is_none_or(|folder| item_matches_folder(i, folder))
                && (!duplicates_only || dup_paths.contains(&i.abs_path))
        })
        .cloned()
        .collect();
    visible.sort_by(|a, b| {
        if st.sort_by_age {
            b.age_days
                .cmp(&a.age_days)
                .then_with(|| b.size_bytes.cmp(&a.size_bytes))
        } else {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| b.age_days.cmp(&a.age_days))
        }
        .then_with(|| a.abs_path.cmp(&b.abs_path))
    });
    visible
}

pub(super) fn visible_large_file_items(st: &LargeFilesUiState) -> Vec<LargeFileItem> {
    let folder = active_folder_filter();
    filter_large_file_items(st, folder.as_deref(), is_duplicates_only())
}

pub(super) fn visible_large_file_paths_for_remove(st: &LargeFilesUiState) -> Vec<String> {
    visible_large_file_items(st)
        .into_iter()
        .filter(|i| st.selected_paths.contains(&i.abs_path))
        .map(|i| i.abs_path)
        .collect()
}

impl AppCycleView {
    pub(super) fn pick_large_files_folder_action(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.large_files.loading {
            return;
        }
        let prompt = i18n::pick_folder_prompt(current_locale());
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
                view.roadmap.large_files.custom_root = Some(short);
                view.roadmap.large_files.selected_paths.clear();
                view.roadmap.large_files.kind_filter = None;
                reset_hotspot_filters();
                view.trigger_large_files_scan(cx);
            });
        })
        .detach();
    }

    pub(super) fn reset_large_files_roots_action(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.large_files.loading {
            return;
        }
        self.roadmap.large_files.custom_root = None;
        self.roadmap.large_files.selected_paths.clear();
        self.roadmap.large_files.kind_filter = None;
        reset_hotspot_filters();
        self.trigger_large_files_scan(cx);
    }

    pub(super) fn copy_large_files_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(report) = self.roadmap.large_files.report.as_ref() else {
            self.set_toast(i18n::toast_scan_first(loc), cx);
            return;
        };
        let visible = visible_large_file_items(&self.roadmap.large_files);
        let ids = &self.roadmap.large_files.identities;
        let md = format_visible_markdown(report, &visible, ids, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(i18n::toast_copied_md(loc), cx),
            Err(e) => self.set_toast(i18n::toast_copy_md_failed(loc, &e), cx),
        }
    }

    pub(super) fn export_large_files_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(report) = self.roadmap.large_files.report.clone() else {
            self.set_toast(i18n::toast_scan_first(loc), cx);
            return;
        };
        let visible = visible_large_file_items(&self.roadmap.large_files);
        let identities = self.roadmap.large_files.identities.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    export_large_files_markdown_to_downloads(&report, &visible, &identities, loc)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let cur_loc = current_locale();
                match res {
                    Ok(path) => {
                        let disp = shorten_home(&path);
                        view.set_toast(i18n::toast_exported_md(cur_loc, &disp), cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_export_md_failed(cur_loc, &e), cx),
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::large_files_view::duplicates::apply_select_redundant_duplicates;
    use crate::views::large_files_view::hotspots::{set_folder_filter, toggle_duplicates_only};
    use appcycle_core::large_files::duplicates::DuplicateFileGroup;
    use appcycle_core::large_files::{LargeFileKind, LargeFilesReport};

    fn make_item_in(
        folder: &str,
        name: &str,
        kind: LargeFileKind,
        size_bytes: u64,
        age_days: u32,
    ) -> LargeFileItem {
        LargeFileItem {
            id: 1,
            name: name.into(),
            path: format!("{folder}/{name}"),
            abs_path: format!("{folder}/{name}"),
            kind,
            size_bytes,
            age_days,
            age_label: format!("{age_days}d"),
            selected: false,
        }
    }

    fn make_item(name: &str, kind: LargeFileKind, size_bytes: u64, age_days: u32) -> LargeFileItem {
        make_item_in("/Users/demo/Models", name, kind, size_bytes, age_days)
    }

    #[test]
    fn visible_items_and_remove_paths_respect_stale_and_kind_filters() {
        reset_hotspot_filters();
        let fresh_ai = make_item("fresh.gguf", LargeFileKind::AiModel, 500, 179);
        let stale_ai = make_item("stale.gguf", LargeFileKind::AiModel, 300, 180);
        let stale_vid = make_item("old.mp4", LargeFileKind::Video, 900, 240);

        let mut st = LargeFilesUiState {
            min_mb: 100,
            stale_only: true,
            report: Some(LargeFilesReport {
                roots: vec!["~/Models".into()],
                min_bytes: 100 * 1024 * 1024,
                scanned_files: 3,
                truncated: false,
                total_bytes: 1700,
                items: vec![fresh_ai.clone(), stale_ai.clone(), stale_vid.clone()],
                ..Default::default()
            }),
            ..Default::default()
        };
        // Pre-select all 3 items before enabling filters.
        st.selected_paths.insert(fresh_ai.abs_path.clone());
        st.selected_paths.insert(stale_ai.abs_path.clone());
        st.selected_paths.insert(stale_vid.abs_path.clone());

        // stale_only excludes 179-day item and keeps 180-day & 240-day items sorted by size desc.
        let vis_stale = visible_large_file_items(&st);
        assert_eq!(vis_stale.len(), 2);
        assert_eq!(vis_stale[0].name, "old.mp4");
        assert_eq!(vis_stale[1].name, "stale.gguf");
        assert_eq!(
            visible_large_file_paths_for_remove(&st),
            vec![stale_vid.abs_path.clone(), stale_ai.abs_path.clone()]
        );

        // Combining kind_filter = AiModel + stale_only keeps only stale.gguf for both display and delete.
        st.kind_filter = Some(LargeFileKind::AiModel);
        let vis_ai_stale = visible_large_file_items(&st);
        assert_eq!(vis_ai_stale.len(), 1);
        assert_eq!(vis_ai_stale[0].name, "stale.gguf");
        assert_eq!(
            visible_large_file_paths_for_remove(&st),
            vec![stale_ai.abs_path.clone()]
        );
    }

    #[test]
    fn visible_items_and_remove_paths_combine_folder_duplicates_kind_and_stale() {
        reset_hotspot_filters();
        let dl_dup_stale = make_item_in(
            "/Users/demo/Downloads",
            "dup.gguf",
            LargeFileKind::AiModel,
            800,
            200,
        );
        let dl_dup_fresh = make_item_in(
            "/Users/demo/Downloads",
            "dup-fresh.gguf",
            LargeFileKind::AiModel,
            700,
            10,
        );
        let dl_unique_stale = make_item_in(
            "/Users/demo/Downloads",
            "unique.gguf",
            LargeFileKind::AiModel,
            950,
            220,
        );
        let mv_dup_stale = make_item_in(
            "/Users/demo/Movies",
            "dup-copy.gguf",
            LargeFileKind::AiModel,
            800,
            250,
        );
        let dl_dup_vid = make_item_in(
            "/Users/demo/Downloads",
            "clip.mp4",
            LargeFileKind::Video,
            600,
            210,
        );
        let mv_dup_vid = make_item_in(
            "/Users/demo/Movies",
            "clip-copy.mp4",
            LargeFileKind::Video,
            600,
            210,
        );

        let mut st = LargeFilesUiState {
            min_mb: 100,
            stale_only: false,
            report: Some(LargeFilesReport {
                roots: vec!["~/Downloads".into(), "~/Movies".into()],
                min_bytes: 100 * 1024 * 1024,
                scanned_files: 6,
                truncated: false,
                total_bytes: 4450,
                items: vec![
                    dl_dup_stale.clone(),
                    dl_dup_fresh.clone(),
                    dl_unique_stale.clone(),
                    mv_dup_stale.clone(),
                    dl_dup_vid.clone(),
                    mv_dup_vid.clone(),
                ],
                duplicate_groups: vec![
                    DuplicateFileGroup {
                        group_id: 1,
                        size_bytes: 800,
                        paths: vec![dl_dup_stale.abs_path.clone(), mv_dup_stale.abs_path.clone()],
                        keep_path: dl_dup_stale.abs_path.clone(),
                        redundant_paths: vec![mv_dup_stale.abs_path.clone()],
                        reclaimable_bytes: 800,
                    },
                    DuplicateFileGroup {
                        group_id: 2,
                        size_bytes: 700,
                        paths: vec![dl_dup_fresh.abs_path.clone()],
                        keep_path: dl_dup_fresh.abs_path.clone(),
                        redundant_paths: Vec::new(),
                        reclaimable_bytes: 0,
                    },
                    DuplicateFileGroup {
                        group_id: 3,
                        size_bytes: 600,
                        paths: vec![dl_dup_vid.abs_path.clone(), mv_dup_vid.abs_path.clone()],
                        keep_path: dl_dup_vid.abs_path.clone(),
                        redundant_paths: vec![mv_dup_vid.abs_path.clone()],
                        reclaimable_bytes: 600,
                    },
                ],
            }),
            ..Default::default()
        };

        for item in st.report.as_ref().expect("report").items.iter() {
            st.selected_paths.insert(item.abs_path.clone());
        }

        // Folder = Downloads + duplicates_only + kind = AiModel + stale_only
        set_folder_filter(Some("/Users/demo/Downloads".into()));
        toggle_duplicates_only();
        st.kind_filter = Some(LargeFileKind::AiModel);
        st.stale_only = true;

        let visible = visible_large_file_items(&st);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].abs_path, dl_dup_stale.abs_path);
        assert_eq!(
            visible_large_file_paths_for_remove(&st),
            vec![dl_dup_stale.abs_path.clone()]
        );

        // 可见的只有保留项，不能借此把目录外的副本加入清单。
        st.selected_paths.clear();
        assert_eq!(apply_select_redundant_duplicates(&mut st), None);
        assert!(st.selected_paths.is_empty());
        set_folder_filter(Some("/Users/demo/Movies".into()));
        st.selected_paths.insert(dl_dup_stale.abs_path.clone());
        st.selected_paths.insert(dl_unique_stale.abs_path.clone());
        for _ in 0..2 {
            assert_eq!(
                apply_select_redundant_duplicates(&mut st),
                Some((1, 1, 800))
            );
            assert_eq!(st.selected_paths.len(), 2);
            assert!(!st.selected_paths.contains(&dl_dup_stale.abs_path));
            assert!(st.selected_paths.contains(&dl_unique_stale.abs_path));
            assert_eq!(
                visible_large_file_paths_for_remove(&st),
                std::slice::from_ref(&mv_dup_stale.abs_path)
            );
        }
        reset_hotspot_filters();
    }

    #[test]
    fn same_size_replacement_or_new_destination_invalidates_confirmation() {
        use std::collections::HashSet;
        use std::sync::Arc;

        use crate::i18n::Locale;
        use crate::views::large_files_view::LargeRemovalPlan;
        use crate::views::roadmap_state::PendingRoadmapConfirm;

        reset_hotspot_filters();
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
                report: Some(LargeFilesReport {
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
        let open = || PendingRoadmapConfirm::LargeFilesRemove(Arc::new(plan("/a/one", "/a", true)));
        let current = open();
        let (_, _, _, danger) =
            crate::i18n::startup::confirm_modal_copy(Locale::En, &current, false, false);
        assert!(!danger);
        assert!(current.clone().is_current(Some(&current)));
        assert!(!open().is_current(Some(&current)));
        assert!(!current.is_current(None));
    }
}
