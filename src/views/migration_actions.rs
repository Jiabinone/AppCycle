use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::homebrew::export_apps_json;
use appcycle_core::migration::{
    BrewfileEntry, build_migration_preview, export_migration_diff_markdown_to_downloads,
    format_migration_diff_markdown, install_brewfile_entry, pick_export_path,
    pick_import_file_path, read_migration_file_from_path, save_text_file_safe,
};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, brew as i18n, current_locale, pick_for};

pub(crate) use appcycle_core::migration::is_third_party_tap_entry;

impl AppCycleView {
    pub(crate) fn close_migration_modal(&mut self, cx: &mut Context<Self>) {
        if !self.roadmap.migration.installing {
            self.roadmap.migration.open = false;
            self.clear_bundle_import_state();
            cx.notify();
        }
    }

    pub(crate) fn open_migration_modal(&mut self, cx: &mut Context<Self>) {
        self.roadmap.migration.open = true;
        self.roadmap.migration.loading_preview = true;
        let apps = self.apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let preview = cx
                .background_executor()
                .spawn(async move { build_migration_preview(&apps) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.migration.preview = Some(preview);
                view.roadmap.migration.loading_preview = false;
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
        if self.roadmap.migration.installing {
            self.set_toast(
                pick_for(
                    loc,
                    "批量安装进行中，请等待完成或先点击「停止后续」",
                    "Batch install in progress. Wait for completion or click Stop Queue",
                ),
                cx,
            );
            return;
        }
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
                let loc = current_locale();
                match res {
                    Ok(Some((path, is_json, entries))) => {
                        if view.roadmap.migration.installing {
                            view.set_toast(
                                pick_for(
                                    loc,
                                    "批量安装进行中，已忽略新导入文件",
                                    "Batch install in progress; ignored newly imported file",
                                ),
                                cx,
                            );
                            return;
                        }
                        // JSON 导入中的 Cask 名称按应用名推断，出于安全考虑默认不自动勾选，交由用户核实后勾选
                        let auto_sel: Vec<usize> = if is_json {
                            Vec::new()
                        } else {
                            entries
                                .iter()
                                .enumerate()
                                .filter(|(_, e)| {
                                    !e.installed
                                        && e.is_auto_installable()
                                        && !is_third_party_tap_entry(e)
                                })
                                .map(|(idx, _)| idx)
                                .collect()
                        };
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
                        let sel_cnt = auto_sel.len();
                        view.roadmap.migration.imported_path = Some(path);
                        view.roadmap.migration.imported_entries = entries;
                        view.roadmap.migration.selected_indices = auto_sel.into_iter().collect();
                        view.clear_bundle_import_state();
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

    pub(crate) fn start_migration_install(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.migration.installing {
            return;
        }
        let mut queue: Vec<(usize, BrewfileEntry)> = self
            .roadmap
            .migration
            .imported_entries
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.roadmap.migration.selected_indices.contains(idx))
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
