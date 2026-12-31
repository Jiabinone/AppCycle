use appcycle_core::fs_utils::shorten_home;
use appcycle_core::large_files::LargeFileItem;
use appcycle_core::large_files::report::{
    export_large_files_markdown_to_downloads, format_large_files_markdown,
};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::project_purge::pick_directory_path;
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, large_files as i18n};
use crate::views::roadmap_state::LargeFilesUiState;

pub(super) const STALE_FILE_MIN_DAYS: u32 = 180;

pub(super) fn visible_large_file_items(st: &LargeFilesUiState) -> Vec<LargeFileItem> {
    let all_items = st
        .report
        .as_ref()
        .map(|r| r.items.as_slice())
        .unwrap_or(&[]);
    let mut visible: Vec<LargeFileItem> = all_items
        .iter()
        .filter(|i| {
            st.kind_filter.is_none_or(|k| i.kind == k)
                && (!st.stale_only || i.age_days >= STALE_FILE_MIN_DAYS)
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
        self.trigger_large_files_scan(cx);
    }

    pub(super) fn copy_large_files_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(report) = self.roadmap.large_files.report.as_ref() else {
            self.set_toast(i18n::toast_scan_first(loc), cx);
            return;
        };
        let visible = visible_large_file_items(&self.roadmap.large_files);
        let md = format_large_files_markdown(report, &visible, loc);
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
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(
                    async move { export_large_files_markdown_to_downloads(&report, &visible, loc) },
                )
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
    use appcycle_core::large_files::{LargeFileKind, LargeFilesReport};

    fn make_item(name: &str, kind: LargeFileKind, size_bytes: u64, age_days: u32) -> LargeFileItem {
        LargeFileItem {
            id: 1,
            name: name.into(),
            path: format!("~/Models/{name}"),
            abs_path: format!("/Users/demo/Models/{name}"),
            kind,
            size_bytes,
            age_days,
            age_label: format!("{age_days}d"),
            selected: false,
        }
    }

    #[test]
    fn visible_items_and_remove_paths_respect_stale_and_kind_filters() {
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
}
