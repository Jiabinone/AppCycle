use std::sync::{Mutex, OnceLock};

use appcycle_core::HistoryKind;
use appcycle_core::default_apps::plan_import::{
    DefaultAppImportApplyResult, DefaultAppImportPlan, DefaultAppImportStatus,
    apply_default_apps_import_plan, load_default_apps_export_file, plan_default_apps_import,
};
use appcycle_core::discover::pick_import_json_path;
use appcycle_core::fs_utils::shorten_home;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::ui::{badge, card};

#[derive(Clone, Debug, Default)]
pub(crate) struct DefaultAppsImportUiState {
    pub(crate) plan: Option<DefaultAppImportPlan>,
    pub(crate) source_path: Option<String>,
    pub(crate) applying: bool,
}

static IMPORT_UI_STATE: OnceLock<Mutex<DefaultAppsImportUiState>> = OnceLock::new();

fn with_import_state<R>(f: impl FnOnce(&mut DefaultAppsImportUiState) -> R) -> R {
    let cell = IMPORT_UI_STATE.get_or_init(|| Mutex::new(DefaultAppsImportUiState::default()));
    let mut guard = match cell.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

pub(crate) fn is_import_applying() -> bool {
    with_import_state(|s| s.applying)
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
            || is_import_applying()
            || self.roadmap.default_apps.is_empty()
        {
            return;
        }
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let path = pick_import_json_path()?;
                    let display_path = shorten_home(&path);
                    let loaded = load_default_apps_export_file(&path);
                    Some((display_path, loaded))
                })
                .await;

            if let Some((display_path, loaded)) = outcome {
                let _ = this.update(cx, |view, cx| match loaded {
                    Ok(export) => {
                        let plan = plan_default_apps_import(&view.roadmap.default_apps, &export);
                        with_import_state(|state| {
                            state.plan = Some(plan);
                            state.source_path = Some(display_path);
                            state.applying = false;
                        });
                        cx.notify();
                    }
                    Err(err) => view.set_toast(err, cx),
                });
            }
        })
        .detach();
    }

    pub(crate) fn apply_imported_default_apps_plan(&mut self, cx: &mut Context<Self>) {
        let maybe_task = with_import_state(|state| {
            if state.applying {
                return None;
            }
            let plan = state.plan.as_ref()?.clone();
            if plan.will_change_count == 0 {
                return None;
            }
            state.applying = true;
            Some((plan, state.source_path.clone().unwrap_or_default()))
        });
        let Some((plan, source_path)) = maybe_task else {
            return;
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { apply_default_apps_import_plan(&plan) })
                .await;

            let _ = this.update(cx, |view, cx| {
                with_import_state(|state| {
                    state.plan = None;
                    state.source_path = None;
                    state.applying = false;
                });
                let cur_loc = current_locale();
                let (title, detail) = format_import_history(&res, &source_path, cur_loc);
                view.push_history(HistoryKind::Config, title, detail, None);
                view.set_toast(format_import_toast(&res, cur_loc), cx);
                view.refresh_default_apps(cx);
            });
        })
        .detach();
    }

    pub(crate) fn dismiss_imported_default_apps_plan(&mut self, cx: &mut Context<Self>) {
        let dismissed = with_import_state(|state| {
            if state.applying {
                return false;
            }
            let had = state.plan.is_some() || state.source_path.is_some();
            state.plan = None;
            state.source_path = None;
            had
        });
        if dismissed {
            cx.notify();
        }
    }

    pub(crate) fn render_default_apps_import_preview(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (plan, source_path, applying) = with_import_state(|state| {
            (
                state.plan.clone(),
                state.source_path.clone().unwrap_or_default(),
                state.applying,
            )
        });
        let plan = plan?;

        let loc = current_locale();
        let p = self.p();
        let can_apply = plan.will_change_count > 0 && !applying;

        let subtitle = if plan.exported_at.trim().is_empty() {
            source_path
        } else {
            format!("{} · {}", source_path, plan.exported_at)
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
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.dismiss_imported_default_apps_plan(cx);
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
                                                this.apply_imported_default_apps_plan(cx);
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
