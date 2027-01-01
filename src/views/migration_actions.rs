use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::homebrew::export_apps_json;
use appcycle_core::migration::bundle::BundleImportPreview;
use appcycle_core::migration::{
    BrewfileEntry, build_migration_preview, export_migration_diff_markdown_to_downloads,
    format_migration_diff_markdown, install_brewfile_entry, pick_export_path,
    pick_import_file_path, read_migration_file_from_path, save_text_file_safe,
};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, brew as i18n, current_locale, pick_for};
use crate::views::roadmap_state::MigrationUiState;

pub(crate) use appcycle_core::migration::is_third_party_tap_entry;

#[derive(Clone, Debug, Default)]
pub(super) struct MigrationImport {
    pub(super) id: u64,
    pub(super) bundle: Option<BundleImportPreview>,
    pub(super) reading: bool,
    pub(super) exporting: bool,
    pub(super) restoring_defaults: bool,
    pub(super) merging_sources: bool,
    window_id: u64,
}

impl MigrationUiState {
    pub(super) fn import_busy(&self) -> bool {
        self.installing
            || self.import.reading
            || self.import.restoring_defaults
            || self.import.merging_sources
    }

    // 关闭或换文件时只撤销预览。已经发出的写入任务保留忙碌状态直到回调结束。
    fn clear_import(&mut self) {
        self.import.id = self.import.id.wrapping_add(1);
        self.import.reading = false;
        self.import.bundle = None;
        self.imported_path = None;
        self.imported_entries.clear();
        self.selected_indices.clear();
    }

    pub(super) fn begin_import(&mut self) -> Option<u64> {
        if !self.open || self.import_busy() {
            return None;
        }
        self.clear_import();
        self.import.reading = true;
        Some(self.import.id)
    }

    pub(super) fn finish_import(&mut self, id: u64) -> bool {
        if self.import.id != id || !self.import.reading {
            return false;
        }
        self.import.reading = false;
        self.open && !self.import_busy()
    }

    pub(super) fn accepts_import(&self, id: u64) -> bool {
        self.open && self.import.id == id && self.imported_path.is_some() && !self.import_busy()
    }

    pub(super) fn set_imported_entries(
        &mut self,
        path: String,
        entries: Vec<BrewfileEntry>,
        inferred: bool,
    ) {
        self.imported_path = Some(path);
        self.imported_entries = entries;
        // 应用 JSON 的 Cask 名称仅由名称推断，留给用户手动确认。
        if inferred {
            self.selected_indices.clear();
        } else {
            self.select_missing();
        }
    }

    pub(super) fn select_missing(&mut self) {
        self.selected_indices = self
            .imported_entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                !e.installed && e.is_auto_installable() && !is_third_party_tap_entry(e)
            })
            .map(|(idx, _)| idx)
            .collect();
    }
}

impl AppCycleView {
    pub(crate) fn clear_bundle_import_state(&mut self) {
        self.roadmap.migration.clear_import();
    }

    pub(super) fn dismiss_migration_import(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.roadmap.migration.accepts_import(id) {
            self.clear_bundle_import_state();
            cx.notify();
        }
    }

    pub(crate) fn close_migration_modal(&mut self, cx: &mut Context<Self>) {
        if !self.roadmap.migration.installing {
            self.roadmap.migration.open = false;
            self.clear_bundle_import_state();
            cx.notify();
        }
    }

    pub(crate) fn open_migration_modal(&mut self, cx: &mut Context<Self>) {
        let st = &mut self.roadmap.migration;
        if st.open {
            return;
        }
        st.open = true;
        st.preview = None;
        st.loading_preview = true;
        st.import.window_id = st.import.window_id.wrapping_add(1);
        let window_id = st.import.window_id;
        let apps = self.apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let preview = cx
                .background_executor()
                .spawn(async move { build_migration_preview(&apps) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let st = &mut view.roadmap.migration;
                if !st.open || st.import.window_id != window_id {
                    return;
                }
                st.preview = Some(preview);
                st.loading_preview = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn export_brewfile_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(preview) = self.roadmap.migration.preview.clone() else {
            self.set_toast(
                pick_for(
                    loc,
                    "正在生成 Brewfile 预览，请稍候",
                    "Generating Brewfile preview, please wait",
                ),
                cx,
            );
            return;
        };
        let prompt = pick_for(
            loc,
            "选择导出 AppCycle 换机 Brewfile 的位置",
            "Choose where to export AppCycle Brewfile",
        );
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) = pick_export_path("Brewfile", prompt) else {
                        return Ok(None);
                    };
                    save_text_file_safe(&path, &preview.brewfile_text)?;
                    Ok::<Option<String>, String>(Some(path.to_string_lossy().to_string()))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(Some(p)) => {
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(loc, "导出换机 Brewfile", "Exported Migration Brewfile")
                                .into(),
                            p.clone(),
                            None,
                        );
                        view.set_toast(i18n::toast_exported_brewfile(loc, &p), cx);
                    }
                    Ok(None) => {}
                    Err(err) => view.set_toast(i18n::toast_export_failed(loc, &err), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn export_apps_json_action(&mut self, cx: &mut Context<Self>) {
        let apps = self.apps.clone();
        let prompt = pick_for(
            current_locale(),
            "选择导出完整应用清单 JSON 的位置",
            "Choose where to export full app list JSON",
        );
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let json = export_apps_json(&apps)?;
                    let Some(path) = pick_export_path("appcycle-apps.json", prompt) else {
                        return Ok(None);
                    };
                    save_text_file_safe(&path, &json)?;
                    Ok::<Option<String>, String>(Some(path.to_string_lossy().to_string()))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(Some(p)) => {
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(loc, "导出完整应用清单 JSON", "Exported Full App List JSON")
                                .into(),
                            p.clone(),
                            None,
                        );
                        view.set_toast(i18n::toast_exported_json(loc, &p), cx);
                    }
                    Ok(None) => {}
                    Err(err) => view.set_toast(i18n::toast_export_failed(loc, &err), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn import_brewfile_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(id) = self.roadmap.migration.begin_import() else {
            return;
        };
        cx.notify();
        let local_apps = self.apps.clone();
        let prompt = pick_for(
            loc,
            "选择要导入的 Brewfile 或 AppCycle JSON 清单（与本机自动比对差异）",
            "Select a Brewfile or AppCycle JSON list to compare with this Mac",
        );
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) = pick_import_file_path(prompt) else {
                        return Ok(None);
                    };
                    let (is_json, entries) = read_migration_file_from_path(&path, &local_apps)?;
                    Ok::<Option<(String, bool, Vec<BrewfileEntry>)>, String>(Some((
                        path.to_string_lossy().to_string(),
                        is_json,
                        entries,
                    )))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                if !view.roadmap.migration.finish_import(id) {
                    return;
                }
                cx.notify();
                let loc = current_locale();
                match res {
                    Ok(Some((path, is_json, entries))) => {
                        let total_cnt = entries.len();
                        let missing_cnt = entries.iter().filter(|e| !e.installed).count();
                        let installable_missing = entries
                            .iter()
                            .filter(|e| !e.installed && e.is_auto_installable())
                            .count();
                        let skipped_third_party = entries
                            .iter()
                            .filter(|e| !e.installed && is_third_party_tap_entry(e))
                            .count();
                        let st = &mut view.roadmap.migration;
                        st.set_imported_entries(path, entries, is_json);
                        let sel_cnt = st.selected_indices.len();
                        let toast = i18n::toast_mig_loaded(
                            loc,
                            is_json,
                            total_cnt,
                            missing_cnt,
                            installable_missing,
                            sel_cnt,
                            skipped_third_party,
                        );
                        view.set_toast(toast, cx);
                    }
                    Ok(None) => {}
                    Err(err) => view.set_toast(i18n::toast_import_failed(loc, &err), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn copy_migration_diff_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        if self.roadmap.migration.imported_entries.is_empty() {
            self.set_toast(
                pick_for(
                    loc,
                    "请先导入 Brewfile 或 JSON 清单",
                    "Please import a Brewfile or JSON manifest first",
                ),
                cx,
            );
            return;
        }
        let md = format_migration_diff_markdown(&self.roadmap.migration.imported_entries, loc);
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制换机差异待办清单 (Markdown) 到剪贴板",
                    "Copied migration diff checklist (Markdown) to clipboard",
                ),
                cx,
            ),
            Err(err) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制差异清单失败：{}", err),
                    Locale::En => format!("Failed to copy diff checklist: {}", err),
                },
                cx,
            ),
        }
    }

    pub(crate) fn export_migration_diff_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        if self.roadmap.migration.imported_entries.is_empty() {
            self.set_toast(
                pick_for(
                    loc,
                    "请先导入 Brewfile 或 JSON 清单",
                    "Please import a Brewfile or JSON manifest first",
                ),
                cx,
            );
            return;
        }
        let entries = self.roadmap.migration.imported_entries.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_migration_diff_markdown_to_downloads(&entries, loc) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let cur_loc = current_locale();
                match res {
                    Ok(path) => {
                        let disp = shorten_home(&path);
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(
                                cur_loc,
                                "导出换机差异待办清单",
                                "Exported Migration Diff Checklist",
                            )
                            .into(),
                            disp.clone(),
                            None,
                        );
                        view.set_toast(
                            match cur_loc {
                                Locale::ZhHans => {
                                    format!("已导出换机差异清单至 {}", disp)
                                }
                                Locale::En => {
                                    format!("Exported migration diff checklist to {}", disp)
                                }
                            },
                            cx,
                        );
                    }
                    Err(err) => view.set_toast(i18n::toast_export_failed(cur_loc, &err), cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn start_migration_install(&mut self, id: u64, cx: &mut Context<Self>) {
        if !self.roadmap.migration.accepts_import(id) {
            return;
        }
        let mut queue: Vec<(usize, BrewfileEntry)> = self
            .roadmap
            .migration
            .imported_entries
            .iter()
            .enumerate()
            .filter(|(idx, e)| {
                !e.installed
                    && e.is_auto_installable()
                    && self.roadmap.migration.selected_indices.contains(idx)
            })
            .map(|(idx, e)| (idx, e.clone()))
            .collect();
        let loc = current_locale();
        if queue.is_empty() {
            self.set_toast(
                pick_for(
                    loc,
                    "请先勾选要安装的条目",
                    "Please select at least one entry to install",
                ),
                cx,
            );
            return;
        }
        // Tap 优先安装，其次 Formula，最后 Cask 与 MAS
        queue.sort_by_key(|(_, e)| e.kind as u8);

        let cancel = Arc::new(AtomicBool::new(false));
        self.roadmap.migration.installing = true;
        self.roadmap.migration.cancel_flag = Some(cancel.clone());
        self.roadmap.migration.install_progress = Some((
            0,
            queue.len(),
            pick_for(loc, "准备导入安装…", "Preparing migration install…").into(),
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let total = queue.len();
            let mut ok_count = 0usize;
            let mut fail_count = 0usize;
            let mut first_error: Option<String> = None;

            for (pos, (entry_idx, entry)) in queue.into_iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let name = entry.name.clone();
                let _ = this.update(cx, |view, cx| {
                    view.roadmap.migration.install_progress = Some((
                        pos + 1,
                        total,
                        i18n::progress_mig_installing(current_locale(), &name),
                    ));
                    cx.notify();
                });

                let res = cx
                    .background_executor()
                    .spawn(async move { install_brewfile_entry(&entry) })
                    .await;

                let _ = this.update(cx, |view, cx| match res {
                    Ok(_) => {
                        ok_count += 1;
                        if let Some(slot) =
                            view.roadmap.migration.imported_entries.get_mut(entry_idx)
                        {
                            slot.installed = true;
                        }
                        view.roadmap.migration.selected_indices.remove(&entry_idx);
                        cx.notify();
                    }
                    Err(err) => {
                        fail_count += 1;
                        if first_error.is_none() {
                            first_error = Some(err);
                        }
                    }
                });
            }

            let stopped = cancel.load(Ordering::Relaxed);
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.migration.installing = false;
                view.roadmap.migration.install_progress = None;
                view.roadmap.migration.cancel_flag = None;
                let summary = i18n::mig_install_summary(
                    loc,
                    stopped,
                    ok_count,
                    fail_count,
                    first_error.as_deref(),
                );
                view.push_history(
                    HistoryKind::Install,
                    pick_for(loc, "换机迁移导入", "Migration Import").into(),
                    summary.clone(),
                    Some(i18n::history_mig_badge(loc, ok_count)),
                );
                view.set_toast(summary, cx);
                if ok_count > 0 {
                    view.trigger_scan(cx);
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::default_apps::DefaultAppsExport;
    use appcycle_core::migration::bundle::{
        BUNDLE_SCHEMA_VERSION, MacMigrationBundle, analyze_bundle_import_with_context,
    };
    use appcycle_core::migration::parse_brewfile;

    fn opened() -> MigrationUiState {
        MigrationUiState {
            open: true,
            ..Default::default()
        }
    }

    #[test]
    fn new_read_drops_the_previous_bundle_and_its_install_selection() {
        let mut st = opened();
        let bundle = MacMigrationBundle {
            schema_version: BUNDLE_SCHEMA_VERSION,
            generated_at: String::new(),
            brewfile_text: String::new(),
            default_apps: DefaultAppsExport {
                exported_at: String::new(),
                slot_count: 0,
                slots: Vec::new(),
            },
            custom_sources: Vec::new(),
            toolchains: Vec::new(),
        };
        let first = st.begin_import().expect("first");
        assert!(st.finish_import(first));
        st.import.bundle = Some(analyze_bundle_import_with_context(&bundle, &[], &[], &[]));
        let entries =
            parse_brewfile("brew \"demo\"\ntap \"third/party\"\ncask \"third/party/gui\"");
        st.set_imported_entries("before.json".into(), entries.clone(), false);
        assert!(st.accepts_import(first));
        assert_eq!(st.selected_indices, std::collections::HashSet::from([0]));
        let second = st.begin_import().expect("second");
        assert!(!st.accepts_import(first));
        assert!(st.import.bundle.is_none() && st.imported_path.is_none());
        assert!(st.imported_entries.is_empty() && st.selected_indices.is_empty());
        assert!(st.begin_import().is_none());
        assert!(st.finish_import(second));
        assert!(!st.accepts_import(second));
        assert!(!st.finish_import(second));
        let third = st.begin_import().expect("after cancel");
        assert!(st.finish_import(third));
        st.set_imported_entries("apps.json".into(), entries, true);
        assert!(st.selected_indices.is_empty());
        assert!(st.accepts_import(third));
        assert!(!st.accepts_import(first));
    }

    #[test]
    fn closed_and_reopened_windows_ignore_late_results_and_block_overlapping_writes() {
        let mut st = opened();
        let old = st.begin_import().expect("first");
        st.open = false;
        st.clear_import();
        assert!(st.begin_import().is_none());
        st.open = true;
        let current = st.begin_import().expect("second");
        assert!(!st.finish_import(old));
        assert!(st.import.reading);
        assert!(st.finish_import(current));
        st.imported_path = Some("current.json".into());
        st.installing = true;
        assert!(st.begin_import().is_none());
        st.installing = false;
        st.import.restoring_defaults = true;
        assert!(st.begin_import().is_none());
        st.import.restoring_defaults = false;
        st.import.merging_sources = true;
        assert!(st.begin_import().is_none());
        assert!(!st.accepts_import(current));
        assert_eq!(st.imported_path.as_deref(), Some("current.json"));
    }
}
