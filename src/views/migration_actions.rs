use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use appcycle_core::HistoryKind;
use appcycle_core::homebrew::export_apps_json;
use appcycle_core::migration::{
    BrewfileEntry, BrewfileEntryKind, build_migration_preview, install_brewfile_entry,
    pick_export_path, pick_import_file_path, read_migration_file_from_path, save_text_file_safe,
};
use gpui::Context;

use crate::app_view::AppCycleView;

pub(crate) fn is_third_party_tap_entry(entry: &BrewfileEntry) -> bool {
    entry.kind == BrewfileEntryKind::Tap || entry.name.contains('/')
}

impl AppCycleView {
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
        let Some(preview) = self.roadmap.migration.preview.clone() else {
            self.set_toast("正在生成 Brewfile 预览，请稍候", cx);
            return;
        };
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) =
                        pick_export_path("Brewfile", "选择导出 AppCycle 换机 Brewfile 的位置")
                    else {
                        return Ok(None);
                    };
                    save_text_file_safe(&path, &preview.brewfile_text)?;
                    Ok::<Option<String>, String>(Some(path.to_string_lossy().to_string()))
                })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(Some(p)) => {
                    view.push_history(
                        HistoryKind::Config,
                        "导出换机 Brewfile".into(),
                        p.clone(),
                        None,
                    );
                    view.set_toast(format!("已导出 Brewfile 至 {}", p), cx);
                }
                Ok(None) => {}
                Err(err) => view.set_toast(format!("导出失败：{}", err), cx),
            });
        })
        .detach();
    }

    pub(crate) fn export_apps_json_action(&mut self, cx: &mut Context<Self>) {
        let apps = self.apps.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let json = export_apps_json(&apps)?;
                    let Some(path) =
                        pick_export_path("appcycle-apps.json", "选择导出完整应用清单 JSON 的位置")
                    else {
                        return Ok(None);
                    };
                    save_text_file_safe(&path, &json)?;
                    Ok::<Option<String>, String>(Some(path.to_string_lossy().to_string()))
                })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(Some(p)) => {
                    view.push_history(
                        HistoryKind::Config,
                        "导出完整应用清单 JSON".into(),
                        p.clone(),
                        None,
                    );
                    view.set_toast(format!("已导出 JSON 清单至 {}", p), cx);
                }
                Ok(None) => {}
                Err(err) => view.set_toast(format!("导出失败：{}", err), cx),
            });
        })
        .detach();
    }

    pub(crate) fn import_brewfile_action(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.migration.installing {
            self.set_toast("批量安装进行中，请等待完成或先点击「停止后续」", cx);
            return;
        }
        let local_apps = self.apps.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) = pick_import_file_path(
                        "选择要导入的 Brewfile 或 AppCycle JSON 清单（与本机自动比对差异）",
                    ) else {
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
            let _ = this.update(cx, |view, cx| match res {
                Ok(Some((path, is_json, entries))) => {
                    if view.roadmap.migration.installing {
                        view.set_toast("批量安装进行中，已忽略新导入文件", cx);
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
                    let toast = if is_json {
                        if installable_missing > 0 {
                            format!(
                                "已载入 JSON 清单（共 {} 款，已装 {} 款，缺失 {} 款；{} 款按名推断的 Cask 请核对后手动勾选）",
                                total_cnt,
                                total_cnt.saturating_sub(missing_cnt),
                                missing_cnt,
                                installable_missing
                            )
                        } else {
                            format!(
                                "已载入 JSON 清单（共 {} 款，本机已装 {} 款，缺失 {} 款）",
                                total_cnt,
                                total_cnt.saturating_sub(missing_cnt),
                                missing_cnt
                            )
                        }
                    } else if skipped_third_party > 0 {
                        format!(
                            "已载入 Brewfile，自动勾选 {} 项官方缺失软件（{} 项第三方 Tap 未默认勾选）",
                            sel_cnt, skipped_third_party
                        )
                    } else {
                        format!("已载入 Brewfile，自动勾选 {} 项缺失软件", sel_cnt)
                    };
                    view.set_toast(toast, cx);
                }
                Ok(None) => {}
                Err(err) => view.set_toast(format!("导入失败：{}", err), cx),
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
        if queue.is_empty() {
            self.set_toast("请先勾选要安装的条目", cx);
            return;
        }
        // Tap 优先安装，其次 Formula，最后 Cask 与 MAS
        queue.sort_by_key(|(_, e)| e.kind as u8);

        let cancel = Arc::new(AtomicBool::new(false));
        self.roadmap.migration.installing = true;
        self.roadmap.migration.cancel_flag = Some(cancel.clone());
        self.roadmap.migration.install_progress = Some((0, queue.len(), "准备导入安装…".into()));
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
                    view.roadmap.migration.install_progress =
                        Some((pos + 1, total, format!("正在安装 {}…", name)));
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
                view.roadmap.migration.installing = false;
                view.roadmap.migration.install_progress = None;
                view.roadmap.migration.cancel_flag = None;
                let mut summary = match (stopped, fail_count) {
                    (true, 0) => format!("已停止导入：已完成 {} 项", ok_count),
                    (true, f) => format!("已停止导入：完成 {} 项，失败 {} 项", ok_count, f),
                    (false, 0) => format!("换机导入完成：成功 {} 项", ok_count),
                    (false, f) => format!("换机导入完成：成功 {} 项，失败 {} 项", ok_count, f),
                };
                if let Some(err) = first_error {
                    summary.push_str(&format!("（首条失败：{}）", err));
                }
                view.push_history(
                    HistoryKind::Install,
                    "换机迁移导入".into(),
                    summary.clone(),
                    Some(format!("+{} 项", ok_count)),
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
