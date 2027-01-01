use appcycle_core::HistoryKind;
use appcycle_core::default_apps::plan_import::apply_default_apps_import_plan;
use appcycle_core::default_apps::{plan_default_apps_import, scan_default_app_slots};
use appcycle_core::fs_utils::{compact_local_timestamp_now, shorten_home};
use appcycle_core::migration::bundle::{
    BundleImportPreview, analyze_bundle_import, build_mac_migration_bundle,
    export_mac_migration_bundle_to_path, format_bundle_runbook_markdown,
    load_mac_migration_bundle_from_path, merge_bundle_custom_sources,
};
use appcycle_core::migration::{pick_export_path, pick_import_file_path};
use appcycle_core::process::copy_to_clipboard;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::ui::badge;

fn bundle_action_btn(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    accent: bool,
    p: crate::theme::Palette,
) -> gpui::Stateful<gpui::Div> {
    let base = div()
        .id(id)
        .when(enabled, |d| d.cursor_pointer())
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(7.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .child(label);
    if !enabled {
        base.bg(p.track).text_color(p.text_subtle)
    } else if accent {
        base.bg(p.accent).text_color(rgb(0xffffff))
    } else {
        base.bg(p.surface_elevated)
            .border_1()
            .border_color(p.border_strong)
            .text_color(p.text)
    }
}

impl AppCycleView {
    pub(crate) fn export_full_bundle_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        if self.roadmap.migration.import.exporting {
            return;
        }
        self.roadmap.migration.import.exporting = true;
        let apps = self.apps.clone();
        let default_name = format!("AppCycle-Mac-Bundle-{}.json", compact_local_timestamp_now());
        let prompt = pick_for(
            loc,
            "选择导出全栈 Mac 换机档案的位置",
            "Choose where to export Full-Stack Mac Migration Bundle",
        );

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) = pick_export_path(&default_name, prompt) else {
                        return Ok(None);
                    };
                    let bundle = build_mac_migration_bundle(&apps);
                    export_mac_migration_bundle_to_path(&bundle, &path)?;
                    Ok::<Option<String>, String>(Some(shorten_home(&path)))
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.roadmap.migration.import.exporting = false;
                let cur_loc = current_locale();
                match res {
                    Ok(Some(disp)) => {
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(
                                cur_loc,
                                "导出全栈换机档案",
                                "Exported Full-Stack Migration Bundle",
                            )
                            .into(),
                            disp.clone(),
                            None,
                        );
                        view.set_toast(
                            match cur_loc {
                                Locale::ZhHans => format!("已导出全栈换机档案至 {}", disp),
                                Locale::En => {
                                    format!("Exported full-stack migration bundle to {}", disp)
                                }
                            },
                            cx,
                        );
                    }
                    Ok(None) => {}
                    Err(err) => view.set_toast(
                        match cur_loc {
                            Locale::ZhHans => format!("导出全栈档案失败：{}", err),
                            Locale::En => format!("Failed to export bundle: {}", err),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(crate) fn import_full_bundle_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(id) = self.roadmap.migration.begin_import() else {
            return;
        };
        cx.notify();
        let local_apps = self.apps.clone();
        let prompt = pick_for(
            loc,
            "选择要导入的 AppCycle 全栈换机档案 (.json)",
            "Select an AppCycle Full-Stack Migration Bundle (.json) to import",
        );

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) = pick_import_file_path(prompt) else {
                        return Ok(None);
                    };
                    let disp = shorten_home(&path);
                    let bundle = load_mac_migration_bundle_from_path(&path)?;
                    let preview = analyze_bundle_import(&bundle, &local_apps);
                    Ok::<Option<(String, BundleImportPreview)>, String>(Some((disp, preview)))
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                if !view.roadmap.migration.finish_import(id) {
                    return;
                }
                cx.notify();
                let cur_loc = current_locale();
                match res {
                    Ok(Some((disp, mut preview))) => {
                        let entries = std::mem::take(&mut preview.brewfile_entries);
                        let brew_total = entries.len();
                        let will_chg = preview.default_apps_plan.will_change_count;
                        let new_src = preview.new_custom_source_count;
                        let tc_cnt = preview.toolchain_ecosystem_count;

                        let st = &mut view.roadmap.migration;
                        st.set_imported_entries(disp, entries, false);
                        st.import.bundle = Some(preview);
                        view.set_toast(
                            match cur_loc {
                                Locale::ZhHans => format!(
                                    "已载入全栈档案：Brewfile {} 项，默认应用待变更 {} 项，新增源 {} 项，工具链 {} 类",
                                    brew_total, will_chg, new_src, tc_cnt
                                ),
                                Locale::En => format!(
                                    "Loaded bundle: {} Brewfile, {} default app changes, {} new sources, {} toolchains",
                                    brew_total, will_chg, new_src, tc_cnt
                                ),
                            },
                            cx,
                        );
                    }
                    Ok(None) => {}
                    Err(err) => view.set_toast(
                        match cur_loc {
                            Locale::ZhHans => format!("导入全栈档案失败：{}", err),
                            Locale::En => format!("Failed to import bundle: {}", err),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    fn restore_bundle_default_apps_action(&mut self, id: u64, cx: &mut Context<Self>) {
        let st = &mut self.roadmap.migration;
        if !st.accepts_import(id) {
            return;
        }
        let Some(pre) = st.import.bundle.as_ref() else {
            return;
        };
        if pre.default_apps_plan.will_change_count == 0 {
            return;
        }
        let plan = pre.default_apps_plan.clone();
        let export_data = pre.bundle.default_apps.clone();
        let src_path = st.imported_path.clone().unwrap_or_default();
        st.import.restoring_defaults = true;
        let apps = self.apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (applied, refreshed_plan) = cx
                .background_executor()
                .spawn(async move {
                    let current = scan_default_app_slots(&apps);
                    let checked = plan_default_apps_import(&current, &export_data);
                    if checked != plan {
                        return (None, checked);
                    }
                    let res = apply_default_apps_import_plan(&plan);
                    let slots = scan_default_app_slots(&apps);
                    let next_plan = plan_default_apps_import(&slots, &export_data);
                    (Some(res), next_plan)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                let st = &mut view.roadmap.migration;
                st.import.restoring_defaults = false;
                if st.accepts_import(id)
                    && let Some(pre) = st.import.bundle.as_mut()
                {
                    pre.default_apps_plan = refreshed_plan;
                }
                cx.notify();
                let cur_loc = current_locale();
                let Some(applied) = applied else {
                    view.set_toast(
                        pick_for(
                            cur_loc,
                            "默认应用已变化，请重新核对",
                            "Default apps changed. Review the plan again.",
                        ),
                        cx,
                    );
                    view.refresh_default_apps(cx);
                    return;
                };
                let detail = match cur_loc {
                    Locale::ZhHans => format!(
                        "更新 {} 项，跳过 {} 项，失败 {} 项（{}）",
                        applied.updated,
                        applied.skipped,
                        applied.failed.len(),
                        src_path
                    ),
                    Locale::En => format!(
                        "Updated {}, skipped {}, failed {} ({})",
                        applied.updated,
                        applied.skipped,
                        applied.failed.len(),
                        src_path
                    ),
                };
                view.push_history(
                    HistoryKind::Config,
                    pick_for(
                        cur_loc,
                        "换机档案还原默认应用",
                        "Restored Default Apps from Bundle",
                    )
                    .into(),
                    detail.clone(),
                    None,
                );
                view.set_toast(detail, cx);
                view.refresh_default_apps(cx);
            });
        })
        .detach();
    }

    fn merge_bundle_sources_action(&mut self, id: u64, cx: &mut Context<Self>) {
        let st = &mut self.roadmap.migration;
        if !st.accepts_import(id) {
            return;
        }
        let Some(pre) = st.import.bundle.as_ref() else {
            return;
        };
        if pre.new_custom_source_count == 0 {
            return;
        }
        let sources = pre.bundle.custom_sources.clone();
        st.import.merging_sources = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { merge_bundle_custom_sources(&sources) })
                .await;

            let _ = this.update(cx, |view, cx| {
                let st = &mut view.roadmap.migration;
                st.import.merging_sources = false;
                cx.notify();
                let cur_loc = current_locale();
                match res {
                    Ok(added) => {
                        if st.accepts_import(id)
                            && let Some(pre) = st.import.bundle.as_mut()
                        {
                            pre.new_custom_source_count = 0;
                        }
                        view.refresh_discover_if_custom(cx);
                        let msg = match cur_loc {
                            Locale::ZhHans => format!("已合并 {} 条新增自定义软件源", added),
                            Locale::En => format!("Merged {} new custom software sources", added),
                        };
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(
                                cur_loc,
                                "合并换机档案自定义源",
                                "Merged Custom Sources from Bundle",
                            )
                            .into(),
                            msg.clone(),
                            None,
                        );
                        view.set_toast(msg, cx);
                    }
                    Err(err) => view.set_toast(
                        match cur_loc {
                            Locale::ZhHans => format!("合并自定义源失败：{}", err),
                            Locale::En => format!("Failed to merge custom sources: {}", err),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    fn copy_bundle_runbook_action(&mut self, id: u64, cx: &mut Context<Self>) {
        let loc = current_locale();
        let st = &self.roadmap.migration;
        if !st.accepts_import(id) {
            return;
        }
        let Some(pre) = st.import.bundle.as_ref() else {
            return;
        };
        let md = format_bundle_runbook_markdown(&pre.bundle, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制全栈换机手册 (Markdown) 到剪贴板",
                    "Copied Full-Stack Migration Runbook (Markdown) to clipboard",
                ),
                cx,
            ),
            Err(err) => self.set_toast(err, cx),
        }
    }

    pub(crate) fn render_bundle_import_summary_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let st = &self.roadmap.migration;
        let pre = st.import.bundle.as_ref()?;
        let source_path = st.imported_path.clone()?;
        let id = st.import.id;
        let ready = st.accepts_import(id);
        let loc = current_locale();
        let p = self.p();
        let dp = &pre.default_apps_plan;
        let can_restore = dp.will_change_count > 0 && ready;
        let can_merge = pre.new_custom_source_count > 0 && ready;

        Some(
            div()
                .p(px(10.0))
                .rounded(px(9.0))
                .bg(p.bg)
                .border_1()
                .border_color(p.border_strong)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(pick_for(
                                    loc,
                                    "全栈换机档案差异摘要",
                                    "Full-Stack Bundle Diff Summary",
                                )),
                        )
                        .child(div().text_size(px(10.0)).text_color(p.text_subtle).child(
                            if pre.bundle.generated_at.trim().is_empty() {
                                source_path
                            } else {
                                format!("{} · {}", source_path, pre.bundle.generated_at)
                            },
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(badge(
                            match loc {
                                Locale::ZhHans => format!(
                                    "默认应用：待变更 {} · 已匹配 {} · 缺失 {}",
                                    dp.will_change_count,
                                    dp.already_matched_count,
                                    dp.uninstalled_count
                                ),
                                Locale::En => format!(
                                    "Defaults: {} change · {} matched · {} missing",
                                    dp.will_change_count,
                                    dp.already_matched_count,
                                    dp.uninstalled_count
                                ),
                            },
                            if dp.will_change_count > 0 {
                                p.accent_soft
                            } else {
                                p.surface_elevated
                            },
                            if dp.will_change_count > 0 {
                                p.accent
                            } else {
                                p.text_muted
                            },
                        ))
                        .child(badge(
                            match loc {
                                Locale::ZhHans => {
                                    format!("新增自定义源 {}", pre.new_custom_source_count)
                                }
                                Locale::En => {
                                    format!("New Sources {}", pre.new_custom_source_count)
                                }
                            },
                            if pre.new_custom_source_count > 0 {
                                p.success_soft
                            } else {
                                p.surface_elevated
                            },
                            if pre.new_custom_source_count > 0 {
                                p.success
                            } else {
                                p.text_muted
                            },
                        ))
                        .child(badge(
                            match loc {
                                Locale::ZhHans => format!(
                                    "旧机工具链 {} 类 ({} 项)",
                                    pre.toolchain_ecosystem_count, pre.toolchain_package_count
                                ),
                                Locale::En => format!(
                                    "Toolchains {} ({} items)",
                                    pre.toolchain_ecosystem_count, pre.toolchain_package_count
                                ),
                            },
                            p.surface_elevated,
                            p.text_muted,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            bundle_action_btn(
                                "btn-mig-bundle-restore-defaults",
                                pick_for(loc, "还原关联", "Restore Defaults"),
                                can_restore,
                                true,
                                p,
                            )
                            .when(can_restore, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    this.restore_bundle_default_apps_action(id, cx);
                                }))
                            }),
                        )
                        .child(
                            bundle_action_btn(
                                "btn-mig-bundle-merge-sources",
                                pick_for(loc, "合并来源", "Merge Sources"),
                                can_merge,
                                false,
                                p,
                            )
                            .when(can_merge, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    this.merge_bundle_sources_action(id, cx);
                                }))
                            }),
                        )
                        .child(
                            bundle_action_btn(
                                "btn-mig-bundle-copy-runbook",
                                pick_for(loc, "复制手册", "Copy Runbook"),
                                ready,
                                false,
                                p,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_bundle_runbook_action(id, cx);
                            })),
                        ),
                )
                .into_any_element(),
        )
    }
}
