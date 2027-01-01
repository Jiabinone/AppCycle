use std::sync::{Arc, LazyLock, Mutex};

use appcycle_core::HistoryKind;
use appcycle_core::default_apps::plan_import::{
    DefaultAppImportApplyResult, DefaultAppImportPlan, DefaultAppImportStatus,
    apply_default_apps_import_plan, load_default_apps_export_file, plan_default_apps_import,
};
use appcycle_core::default_apps::{DefaultAppSlot, DefaultAppsExport, scan_default_app_slots};
use appcycle_core::discover::pick_import_json_with_prompt;
use appcycle_core::fs_utils::shorten_home;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::ui::{badge, card};

struct ImportPreview {
    plan: DefaultAppImportPlan,
    source_path: String,
    export: DefaultAppsExport,
}

impl ImportPreview {
    fn new(source_path: String, export: DefaultAppsExport, slots: &[DefaultAppSlot]) -> Arc<Self> {
        Arc::new(Self {
            plan: plan_default_apps_import(slots, &export),
            source_path,
            export,
        })
    }

    fn matches(&self, slots: &[DefaultAppSlot]) -> bool {
        plan_default_apps_import(slots, &self.export) == self.plan
    }
}

enum ImportState {
    Idle,
    Reading,
    Ready(Arc<ImportPreview>),
    Applying(Arc<ImportPreview>),
}

impl ImportState {
    fn busy(&self) -> bool {
        matches!(self, Self::Reading | Self::Applying(_))
    }

    fn begin_read(&mut self) -> bool {
        if self.busy() {
            return false;
        }
        *self = Self::Reading;
        true
    }

    fn finish_read(&mut self, preview: Option<Arc<ImportPreview>>) {
        if matches!(self, Self::Reading) {
            *self = preview.map_or(Self::Idle, Self::Ready);
        }
    }

    fn preview(&self) -> Option<(Arc<ImportPreview>, bool)> {
        match self {
            Self::Ready(p) => Some((p.clone(), false)),
            Self::Applying(p) => Some((p.clone(), true)),
            _ => None,
        }
    }

    // 即使两次选择了同一个文件，旧按钮也不能操作新预览。
    fn dismiss(&mut self, expected: &Arc<ImportPreview>) -> bool {
        if !matches!(self, Self::Ready(p) if Arc::ptr_eq(p, expected)) {
            return false;
        }
        *self = Self::Idle;
        true
    }

    fn begin_apply(&mut self, expected: &Arc<ImportPreview>) -> bool {
        if expected.plan.will_change_count == 0 || !self.dismiss(expected) {
            return false;
        }
        *self = Self::Applying(expected.clone());
        true
    }
}

fn with_import_state<R>(f: impl FnOnce(&mut ImportState) -> R) -> R {
    static STATE: LazyLock<Mutex<ImportState>> = LazyLock::new(|| Mutex::new(ImportState::Idle));
    let mut guard = match STATE.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

pub(super) fn import_busy() -> bool {
    with_import_state(|s| s.busy())
}

pub(super) fn discard_changed_preview(slots: &[DefaultAppSlot]) -> bool {
    with_import_state(|s| {
        if matches!(s, ImportState::Ready(p) if !p.matches(slots)) {
            *s = ImportState::Idle;
            return true;
        }
        false
    })
}

pub(super) fn changed_message(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "默认应用已变化，请重新导入方案",
        "Default apps changed. Import the plan again.",
    )
}

pub(super) fn import_label(loc: Locale) -> &'static str {
    with_import_state(|s| match s {
        ImportState::Reading => pick_for(loc, "读取中…", "Reading…"),
        _ => pick_for(loc, "导入方案", "Import Plan"),
    })
}

fn apply_button_label(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("一键应用变更 ({count})"),
        Locale::En => format!("Apply Changes ({count})"),
    }
}

fn format_import_toast(res: &DefaultAppImportApplyResult, loc: Locale) -> String {
    if res.failed.is_empty() {
        match loc {
            Locale::ZhHans => format!(
                "已还原默认应用方案：更新 {} 项，跳过 {} 项",
                res.updated, res.skipped
            ),
            Locale::En => format!(
                "Restored default apps plan: {} updated, {} skipped",
                res.updated, res.skipped
            ),
        }
    } else {
        let first_err = res.failed.first().map(String::as_str).unwrap_or("");
        match loc {
            Locale::ZhHans => format!(
                "还原默认应用方案：更新 {}，跳过 {}，失败 {}（{}）",
                res.updated,
                res.skipped,
                res.failed.len(),
                first_err
            ),
            Locale::En => format!(
                "Restored default apps plan: {} updated, {} skipped, {} failed ({})",
                res.updated,
                res.skipped,
                res.failed.len(),
                first_err
            ),
        }
    }
}

fn format_import_history(
    res: &DefaultAppImportApplyResult,
    source_path: &str,
    loc: Locale,
) -> (String, String) {
    let title = pick_for(
        loc,
        "导入并还原默认应用方案",
        "Imported & restored default apps plan",
    )
    .to_string();
    let detail = if res.failed.is_empty() {
        match loc {
            Locale::ZhHans => format!(
                "已更新 {} 项，跳过 {} 项（{}）",
                res.updated, res.skipped, source_path
            ),
            Locale::En => format!(
                "Updated {}, skipped {} ({})",
                res.updated, res.skipped, source_path
            ),
        }
    } else {
        match loc {
            Locale::ZhHans => format!(
                "已更新 {} 项，跳过 {} 项，失败 {} 项（{}）",
                res.updated,
                res.skipped,
                res.failed.len(),
                source_path
            ),
            Locale::En => format!(
                "Updated {}, skipped {}, failed {} ({})",
                res.updated,
                res.skipped,
                res.failed.len(),
                source_path
            ),
        }
    };
    (title, detail)
}

impl AppCycleView {
    pub(crate) fn trigger_import_default_apps_plan(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.default_apps_loading
            || self.roadmap.default_apps.is_empty()
            || !with_import_state(ImportState::begin_read)
        {
            return;
        }
        cx.notify();
        let prompt = pick_for(
            current_locale(),
            "选择默认应用方案 JSON 文件",
            "Choose a default apps plan (JSON)",
        );
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let path = pick_import_json_with_prompt(prompt)?;
                    Some((shorten_home(&path), load_default_apps_export_file(&path)))
                })
                .await;
            let updated = this.update(cx, |view, cx| {
                let preview = match outcome {
                    Some((source, Ok(export))) => Some(ImportPreview::new(
                        source,
                        export,
                        &view.roadmap.default_apps,
                    )),
                    Some((_, Err(err))) => {
                        view.set_toast(err, cx);
                        None
                    }
                    None => None,
                };
                with_import_state(|s| s.finish_read(preview));
                cx.notify();
            });
            if updated.is_err() {
                with_import_state(|s| s.finish_read(None));
            }
        })
        .detach();
    }

    fn apply_imported_default_apps_plan(
        &mut self,
        preview: &Arc<ImportPreview>,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.default_apps_loading || !with_import_state(|s| s.begin_apply(preview)) {
            return;
        }
        let source_path = preview.source_path.clone();
        let preview = preview.clone();
        let apps = self.apps.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    // 预览期间系统默认关联和候选应用可能变化，重算差异后再写入。
                    let current = scan_default_app_slots(&apps);
                    preview
                        .matches(&current)
                        .then(|| apply_default_apps_import_plan(&preview.plan))
                })
                .await;
            with_import_state(|s| *s = ImportState::Idle);
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                if let Some(res) = result {
                    let (title, detail) = format_import_history(&res, &source_path, loc);
                    view.push_history(HistoryKind::Config, title, detail, None);
                    view.set_toast(format_import_toast(&res, loc), cx);
                } else {
                    view.set_toast(changed_message(loc), cx);
                }
                view.refresh_default_apps(cx);
            });
        })
        .detach();
    }

    pub(crate) fn render_default_apps_import_preview(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (preview, applying) = with_import_state(|s| s.preview())?;
        let plan = &preview.plan;
        let cancel_preview = preview.clone();
        let apply_preview = preview.clone();
        let loc = current_locale();
        let p = self.p();
        let can_apply =
            plan.will_change_count > 0 && !applying && !self.roadmap.default_apps_loading;
        let subtitle = if plan.exported_at.trim().is_empty() {
            preview.source_path.clone()
        } else {
            format!("{} · {}", preview.source_path, plan.exported_at)
        };

        let will_change_entries: Vec<_> = plan
            .entries
            .iter()
            .filter(|e| e.status == DefaultAppImportStatus::WillChange)
            .cloned()
            .collect();
        let uninstalled_entries: Vec<_> = plan
            .entries
            .iter()
            .filter(|e| e.status == DefaultAppImportStatus::UninstalledOnHost)
            .cloned()
            .collect();
        let extra_uninstalled = uninstalled_entries.len().saturating_sub(4);

        let will_change_badge = match loc {
            Locale::ZhHans => format!("待变更 {}", plan.will_change_count),
            Locale::En => format!("To Change {}", plan.will_change_count),
        };
        let matched_badge = match loc {
            Locale::ZhHans => format!("已匹配 {}", plan.already_matched_count),
            Locale::En => format!("Matched {}", plan.already_matched_count),
        };
        let uninstalled_badge = match loc {
            Locale::ZhHans => format!("本机未装 {}", plan.uninstalled_count),
            Locale::En => format!("Not Installed {}", plan.uninstalled_count),
        };
        let other_badge = match loc {
            Locale::ZhHans => format!("其他跳过 {}", plan.skipped_other_count),
            Locale::En => format!("Skipped {}", plan.skipped_other_count),
        };

        let apply_text = if applying {
            pick_for(loc, "应用中…", "Applying…").to_string()
        } else {
            apply_button_label(plan.will_change_count, loc)
        };

        Some(
            card(p)
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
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
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(pick_for(
                                            loc,
                                            "导入方案差异预览",
                                            "Import Plan Diff Preview",
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(subtitle),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .id("btn-defapps-import-cancel")
                                        .whitespace_nowrap()
                                        .flex_shrink_0()
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(8.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .when(!applying, |d| {
                                            d.cursor_pointer()
                                                .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                                        })
                                        .when(applying, |d| d.opacity(0.6))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            if with_import_state(|s| s.dismiss(&cancel_preview)) {
                                                cx.notify();
                                            }
                                        }))
                                        .child(pick_for(loc, "取消", "Cancel")),
                                )
                                .child(
                                    div()
                                        .id("btn-defapps-import-apply")
                                        .whitespace_nowrap()
                                        .flex_shrink_0()
                                        .px(px(11.0))
                                        .py(px(5.0))
                                        .rounded(px(8.0))
                                        .border_1()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .when(can_apply, |d| {
                                            d.cursor_pointer()
                                                .bg(p.accent)
                                                .border_color(p.accent)
                                                .text_color(rgb(0xffffff))
                                        })
                                        .when(!can_apply, |d| {
                                            d.bg(p.surface_elevated)
                                                .border_color(p.border)
                                                .text_color(p.text_subtle)
                                                .opacity(0.65)
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if can_apply {
                                                this.apply_imported_default_apps_plan(
                                                    &apply_preview,
                                                    cx,
                                                );
                                            }
                                        }))
                                        .child(apply_text),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(badge(
                            will_change_badge,
                            if plan.will_change_count > 0 {
                                p.accent_soft
                            } else {
                                p.surface_elevated
                            },
                            if plan.will_change_count > 0 {
                                p.accent_text
                            } else {
                                p.text_muted
                            },
                        ))
                        .child(badge(matched_badge, p.success_soft, p.success))
                        .child(badge(
                            uninstalled_badge,
                            if plan.uninstalled_count > 0 {
                                p.warning_soft
                            } else {
                                p.surface_elevated
                            },
                            if plan.uninstalled_count > 0 {
                                p.warning
                            } else {
                                p.text_muted
                            },
                        ))
                        .when(plan.skipped_other_count > 0, |row| {
                            row.child(badge(other_badge, p.surface_elevated, p.text_muted))
                        }),
                )
                .when(!will_change_entries.is_empty(), |col| {
                    col.child(
                        div()
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .p(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .children(will_change_entries.into_iter().map(|entry| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .text_size(px(11.0))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(entry.slot_label),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .text_color(p.text_muted)
                                                    .child(entry.current_app_name),
                                            )
                                            .child(div().text_color(p.text_subtle).child("→"))
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.accent_text)
                                                    .child(entry.target_app_name),
                                            ),
                                    )
                            })),
                    )
                })
                .when(plan.will_change_count == 0, |col| {
                    col.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(pick_for(
                                loc,
                                "当前本机默认应用已与该方案一致，或目标应用均未安装，无需变更。",
                                "Current default apps already match this plan, or target apps are not installed on this Mac.",
                            )),
                    )
                })
                .when(!uninstalled_entries.is_empty(), |col| {
                    col.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .children(uninstalled_entries.into_iter().take(4).map(|entry| {
                                let hint = match loc {
                                    Locale::ZhHans => format!(
                                        "本机未安装已跳过：{}（{}）",
                                        entry.slot_label, entry.target_app_name
                                    ),
                                    Locale::En => format!(
                                        "Skipped (not installed): {} ({})",
                                        entry.slot_label, entry.target_app_name
                                    ),
                                };
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.warning)
                                    .child(hint)
                            }))
                            .when(extra_uninstalled > 0, |inner| {
                                let more = match loc {
                                    Locale::ZhHans => {
                                        format!("另有 {} 项本机未安装已跳过", extra_uninstalled)
                                    }
                                    Locale::En => {
                                        format!("+{extra_uninstalled} more uninstalled skipped")
                                    }
                                };
                                inner.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(more),
                                )
                            }),
                    )
                })
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::default_apps::DefaultAppCandidate;

    fn example() -> (Arc<ImportPreview>, Vec<DefaultAppSlot>) {
        let mut slot = DefaultAppSlot {
            id: "json".into(),
            category: "Code".into(),
            label: "JSON".into(),
            spec: "public.json".into(),
            is_url_scheme: false,
            current_bundle_id: Some("org.demo.reader".into()),
            current_app_name: "Reader".into(),
            candidates: vec![DefaultAppCandidate {
                bundle_id: "org.demo.editor".into(),
                display_name: "Editor".into(),
            }],
        };
        let slots = vec![slot.clone()];
        slot.current_bundle_id = Some("org.demo.editor".into());
        let export = DefaultAppsExport {
            exported_at: String::new(),
            slot_count: 1,
            slots: vec![slot],
        };
        let preview = ImportPreview::new("plan.json".into(), export, &slots);
        (preview, slots)
    }

    #[test]
    fn reading_clears_old_preview_and_excludes_other_requests() {
        let (old, _) = example();
        let mut state = ImportState::Ready(old.clone());
        assert!(state.begin_read());
        assert!(state.preview().is_none());
        assert!(!state.begin_read());
        assert!(!state.begin_apply(&old));
        state.finish_read(None);
        assert!(!state.busy());
        assert!(state.preview().is_none());
        assert!(state.begin_read());
        let (new, _) = example();
        state.finish_read(Some(new.clone()));
        assert!(!state.dismiss(&old));
        assert!(!state.begin_apply(&old));
        assert!(state.begin_apply(&new));
        assert!(!state.begin_read());
        assert!(!state.begin_apply(&new));
        assert!(!state.dismiss(&new));
    }

    #[test]
    fn apply_requires_unchanged_targets_and_current_handlers() {
        let (preview, slots) = example();
        assert_eq!(preview.plan.will_change_count, 1);
        assert!(preview.matches(&slots));
        let mut changed = slots.clone();
        changed[0].current_bundle_id = Some("org.demo.other".into());
        assert!(!preview.matches(&changed));
        let mut removed = slots;
        removed[0].candidates.clear();
        assert!(!preview.matches(&removed));
        assert!(!preview.matches(&[]));
        let mut state = ImportState::Ready(preview.clone());
        assert!(state.dismiss(&preview));
        assert!(!state.begin_apply(&preview));
    }

    #[test]
    fn plan_import_ui_strings_cover_both_locales() {
        assert_eq!(apply_button_label(3, Locale::ZhHans), "一键应用变更 (3)");
        assert_eq!(apply_button_label(3, Locale::En), "Apply Changes (3)");

        let ok_res = DefaultAppImportApplyResult {
            updated: 2,
            skipped: 14,
            failed: Vec::new(),
        };
        assert!(format_import_toast(&ok_res, Locale::ZhHans).contains("更新 2 项"));
        assert!(format_import_toast(&ok_res, Locale::En).contains("2 updated"));

        let (zh_title, zh_detail) =
            format_import_history(&ok_res, "~/Downloads/plan.json", Locale::ZhHans);
        let (en_title, en_detail) =
            format_import_history(&ok_res, "~/Downloads/plan.json", Locale::En);
        assert!(zh_title.contains("导入") && zh_detail.contains("~/Downloads/plan.json"));
        assert!(en_title.contains("Imported") && en_detail.contains("~/Downloads/plan.json"));

        let err_res = DefaultAppImportApplyResult {
            updated: 1,
            skipped: 14,
            failed: vec!["HTTPS: error".to_string()],
        };
        assert!(format_import_toast(&err_res, Locale::ZhHans).contains("失败 1"));
        assert!(format_import_toast(&err_res, Locale::En).contains("1 failed"));
    }
}
