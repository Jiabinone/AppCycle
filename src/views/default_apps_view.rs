use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::default_apps::{
    batch_set_code_editor, common_code_editor_candidates, export_default_apps_json,
    format_default_apps_markdown, scan_default_app_slots, set_default_app_for_slot,
};
use appcycle_core::fs_utils::shorten_home;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::ui::{badge, card};
use crate::views::roadmap_state::SettingsSubTab;

mod plan_import_ui;
mod probe_bar;

impl AppCycleView {
    pub(crate) fn render_settings_sub_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = crate::i18n::current_locale();
        let p = self.p();
        let tab = |id: &'static str, target: SettingsSubTab, label: &'static str| {
            let active = self.roadmap.settings_tab == target;
            div()
                .id(id)
                .whitespace_nowrap()
                .flex_shrink_0()
                .cursor_pointer()
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .bg(if active { p.accent_soft } else { p.surface })
                .border_1()
                .border_color(if active { p.accent } else { p.border })
                .text_size(px(12.0))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { p.accent_text } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.roadmap.settings_tab = target;
                    if target == SettingsSubTab::DefaultApps && this.roadmap.default_apps.is_empty()
                    {
                        this.refresh_default_apps(cx);
                    } else if target == SettingsSubTab::SystemDoctor
                        && !this.roadmap.doctor.scanned_once
                        && !this.roadmap.doctor.loading
                    {
                        this.trigger_system_doctor(cx);
                    }
                    cx.notify();
                }))
                .child(label)
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(tab(
                "set-tab-gen",
                SettingsSubTab::General,
                crate::i18n::settings::tab_general(loc),
            ))
            .child(tab(
                "set-tab-def",
                SettingsSubTab::DefaultApps,
                crate::i18n::settings::tab_default_apps(loc),
            ))
            .child(tab(
                "set-tab-audit",
                SettingsSubTab::SecurityAudit,
                crate::i18n::settings::tab_security_audit(loc),
            ))
            .child(tab(
                "set-tab-doctor",
                SettingsSubTab::SystemDoctor,
                pick_for(loc, "健康体检", "System Doctor"),
            ))
    }

    pub(crate) fn render_cli_companion_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = crate::i18n::current_locale();
        let p = self.p();
        let cmd =
            "ln -sf /Applications/AppCycle.app/Contents/MacOS/AppCycle /opt/homebrew/bin/appcycle";
        div()
            .py(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child(crate::i18n::settings::cli_title(loc)),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(crate::i18n::settings::cli_desc(loc)),
                    ),
            )
            .child(
                div()
                    .id("btn-copy-cli-install")
                    .cursor_pointer()
                    .flex_shrink_0()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border_strong)
                    .text_size(px(11.0))
                    .text_color(p.text)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let cur_loc = crate::i18n::current_locale();
                        match copy_text_to_clipboard(cmd) {
                            Ok(()) => {
                                this.set_toast(crate::i18n::settings::cli_copied_toast(cur_loc), cx)
                            }
                            Err(e) => this.set_toast(e, cx),
                        }
                    }))
                    .child(crate::i18n::settings::cli_copy_btn(loc)),
            )
            .into_any_element()
    }

    pub(crate) fn refresh_default_apps(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.default_apps_loading || plan_import_ui::import_busy() {
            return;
        }
        self.roadmap.default_apps_loading = true;
        let apps = self.apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let slots = cx
                .background_executor()
                .spawn(async move { scan_default_app_slots(&apps) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.default_apps = slots;
                view.roadmap.default_apps_loading = false;
                if plan_import_ui::discard_changed_preview(&view.roadmap.default_apps) {
                    view.set_toast(plan_import_ui::changed_message(current_locale()), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_batch_code_editor(
        &mut self,
        bundle_id: String,
        display_name: String,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.default_apps_loading || plan_import_ui::import_busy() {
            return;
        }
        self.roadmap.default_apps_loading = true;
        let slots = self.roadmap.default_apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let bid = bundle_id.clone();
            let res = cx
                .background_executor()
                .spawn(async move { batch_set_code_editor(&slots, &bid) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.default_apps_loading = false;
                let cur_loc = current_locale();
                if res.updated > 0 || res.failed.is_empty() {
                    view.push_history(
                        HistoryKind::Config,
                        match cur_loc {
                            Locale::ZhHans => format!("批量统一代码编辑器 · {}", display_name),
                            Locale::En => format!("Batch code editor · {}", display_name),
                        },
                        match cur_loc {
                            Locale::ZhHans => format!(
                                "已更新 {} 项，跳过 {} 项 ({})",
                                res.updated, res.skipped, bundle_id
                            ),
                            Locale::En => format!(
                                "Updated {}, skipped {} ({})",
                                res.updated, res.skipped, bundle_id
                            ),
                        },
                        None,
                    );
                }
                let toast = if res.failed.is_empty() {
                    match cur_loc {
                        Locale::ZhHans => format!(
                            "已将 {} 设为代码/文本默认应用：更新 {} 项，跳过 {} 项",
                            display_name, res.updated, res.skipped
                        ),
                        Locale::En => format!(
                            "Set {} for code/text types: {} updated, {} skipped",
                            display_name, res.updated, res.skipped
                        ),
                    }
                } else {
                    let first_err = res
                        .failed
                        .first()
                        .map(|(k, e)| format!("{k}: {e}"))
                        .unwrap_or_default();
                    match cur_loc {
                        Locale::ZhHans => format!(
                            "批量设为 {}：更新 {}，跳过 {}，失败 {}（{}）",
                            display_name,
                            res.updated,
                            res.skipped,
                            res.failed.len(),
                            first_err
                        ),
                        Locale::En => format!(
                            "Batch set {}: {} updated, {} skipped, {} failed ({})",
                            display_name,
                            res.updated,
                            res.skipped,
                            res.failed.len(),
                            first_err
                        ),
                    }
                };
                view.set_toast(toast, cx);
                view.refresh_default_apps(cx);
            });
        })
        .detach();
    }

    pub(crate) fn render_default_apps_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let slots = self.roadmap.default_apps.clone();
        let has_slots = !slots.is_empty();
        let slots_md = slots.clone();
        let slots_json = slots.clone();
        let editor_cands = common_code_editor_candidates(&slots);
        let category_filter = probe_bar::current_category_filter();
        let filtered_slots = probe_bar::filter_slots_by_category(&slots, category_filter);
        let loading = self.roadmap.default_apps_loading;
        let busy = loading || plan_import_ui::import_busy();

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                card(p)
                    .p(px(14.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "默认打开方式管理 (LaunchServices)",
                                        "Default Apps (LaunchServices)",
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(pick_for(
                                        loc,
                                        "调用 macOS CoreServices 实时查看与切换浏览器、代码文档（Markdown/JSON/YAML/XML/Shell/HTML）、媒体与归档默认应用。",
                                        "View and switch default macOS apps for browsers, code/docs (Markdown/JSON/YAML/XML/Shell/HTML), media, and archives via CoreServices.",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_shrink_0()
                            .when(has_slots, |bar| {
                                bar.child(
                                    div()
                                        .id("btn-defapps-copy-md")
                                        .whitespace_nowrap()
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(8.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_size(px(11.0))
                                        .text_color(p.text)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let cur_loc = current_locale();
                                            let md =
                                                format_default_apps_markdown(&slots_md, cur_loc);
                                            match copy_text_to_clipboard(&md) {
                                                Ok(()) => this.set_toast(
                                                    pick_for(
                                                        cur_loc,
                                                        "已复制默认应用 Markdown 方案到剪贴板",
                                                        "Copied default apps Markdown plan to clipboard",
                                                    ),
                                                    cx,
                                                ),
                                                Err(e) => this.set_toast(e, cx),
                                            }
                                        }))
                                        .child(pick_for(loc, "复制方案 (MD)", "Copy Plan (MD)")),
                                )
                                .child(
                                    div()
                                        .id("btn-defapps-export-json")
                                        .whitespace_nowrap()
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(8.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_size(px(11.0))
                                        .text_color(p.text)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let cur_loc = current_locale();
                                            match export_default_apps_json(&slots_json) {
                                                Ok(path) => {
                                                    let display_path = shorten_home(&path);
                                                    this.push_history(
                                                        HistoryKind::Config,
                                                        pick_for(
                                                            cur_loc,
                                                            "导出默认应用方案",
                                                            "Exported default apps plan",
                                                        )
                                                        .to_string(),
                                                        display_path.clone(),
                                                        None,
                                                    );
                                                    this.set_toast(
                                                        match cur_loc {
                                                            Locale::ZhHans => format!(
                                                                "已导出方案到 {}",
                                                                display_path
                                                            ),
                                                            Locale::En => format!(
                                                                "Exported plan to {}",
                                                                display_path
                                                            ),
                                                        },
                                                        cx,
                                                    );
                                                }
                                                Err(e) => this.set_toast(e, cx),
                                            }
                                        }))
                                        .child(pick_for(loc, "导出 JSON", "Export JSON")),
                                )
                                .child(
                                    div()
                                        .id("btn-defapps-import-json")
                                        .whitespace_nowrap()
                                        .flex_shrink_0()
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(8.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_size(px(11.0))
                                        .text_color(p.text)
                                        .when(!busy, |d| {
                                            d.cursor_pointer().hover(|s| s.bg(p.surface_hover))
                                        })
                                        .when(busy, |d| d.opacity(0.6))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_import_default_apps_plan(cx);
                                        }))
                                        .child(plan_import_ui::import_label(loc)),
                                )
                            })
                            .child(
                                div()
                                    .id("btn-defapps-refresh")
                                    .whitespace_nowrap()
                                    .flex_shrink_0()
                                    .when(!busy, |d| d.cursor_pointer())
                                    .when(busy, |d| d.opacity(0.6))
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(11.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_default_apps(cx);
                                    }))
                                    .child(if loading {
                                        pick_for(loc, "读取中…", "Loading…")
                                    } else {
                                        pick_for(loc, "刷新", "Refresh")
                                    }),
                            ),
                    ),
            )
            .when_some(self.render_default_apps_import_preview(cx), |col, preview| {
                col.child(preview)
            })
            .child(self.render_probe_bar_section(cx))
            .when(!editor_cands.is_empty(), |col| {
                col.child(
                    card(p)
                        .p(px(12.0))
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
                                            "一键统一代码与文本默认编辑器",
                                            "Batch Set Code & Text Editor",
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .child(pick_for(
                                            loc,
                                            "仅对已注册该应用的代码/文本类型生效",
                                            "Applies to registered code/text slots",
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(editor_cands.into_iter().enumerate().map(
                                    |(idx, (cand, count))| {
                                        let bid = cand.bundle_id.clone();
                                        let disp = cand.display_name.clone();
                                        div()
                                            .id(("def-batch-editor", idx))
                                            .when(!busy, |d| d.cursor_pointer())
                                            .px(px(10.0))
                                            .py(px(4.0))
                                            .rounded(px(7.0))
                                            .border_1()
                                            .border_color(p.accent)
                                            .bg(p.accent_soft)
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.accent_text)
                                            .when(busy, |d| d.opacity(0.6))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_batch_code_editor(
                                                    bid.clone(),
                                                    disp.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child(format!("{} ({})", cand.display_name, count))
                                    },
                                )),
                        ),
                )
            })
            .child(self.render_category_filter_bar(&slots, cx))
            .child(
                div()
                    .id("defapps-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(filtered_slots.into_iter().enumerate().map(|(si, slot)| {
                        let current_bid = slot.current_bundle_id.clone().unwrap_or_default();
                        let spec = slot.spec.clone();
                        let is_url = slot.is_url_scheme;
                        let slot_label = slot.label.clone();

                        card(p)
                            .id(("def-slot", si))
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(badge(
                                                slot.category,
                                                p.surface_elevated,
                                                p.text_muted,
                                            ))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child(slot.label),
                                            ),
                                    )
                                    .child(badge(
                                        match loc {
                                            Locale::ZhHans => {
                                                format!("当前：{}", slot.current_app_name)
                                            }
                                            Locale::En => {
                                                format!("Current: {}", slot.current_app_name)
                                            }
                                        },
                                        p.accent_soft,
                                        p.accent_text,
                                    )),
                            )
                            .child(div().flex().flex_wrap().gap(px(6.0)).children(
                                slot.candidates.into_iter().enumerate().map(|(ci, cand)| {
                                    let active = cand.bundle_id.eq_ignore_ascii_case(&current_bid);
                                    let spec_c = spec.clone();
                                    let bid_c = cand.bundle_id.clone();
                                    let disp_c = cand.display_name.clone();
                                    let lbl_c = slot_label.clone();
                                    div()
                                        .id(("def-cand", si * 100 + ci))
                                        .when(!busy && !active, |d| d.cursor_pointer())
                                        .when(busy, |d| d.opacity(0.6))
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(7.0))
                                        .border_1()
                                        .border_color(if active { p.accent } else { p.border })
                                        .bg(if active {
                                            p.accent_soft
                                        } else {
                                            p.surface_elevated
                                        })
                                        .text_size(px(11.0))
                                        .text_color(if active { p.accent_text } else { p.text })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if active
                                                || this.roadmap.default_apps_loading
                                                || plan_import_ui::import_busy()
                                            {
                                                return;
                                            }
                                            match set_default_app_for_slot(&spec_c, is_url, &bid_c)
                                            {
                                                Ok(()) => {
                                                    let cur_loc = current_locale();
                                                    this.push_history(
                                                        HistoryKind::Config,
                                                        match cur_loc {
                                                            Locale::ZhHans => {
                                                                format!("切换默认应用 · {}", lbl_c)
                                                            }
                                                            Locale::En => {
                                                                format!(
                                                                    "Changed default app · {}",
                                                                    lbl_c
                                                                )
                                                            }
                                                        },
                                                        format!("{} ({})", disp_c, bid_c),
                                                        None,
                                                    );
                                                    this.set_toast(
                                                        match cur_loc {
                                                            Locale::ZhHans => format!(
                                                                "已将「{}」默认打开方式设为 {}",
                                                                lbl_c, disp_c
                                                            ),
                                                            Locale::En => format!(
                                                                "Set default app for \"{}\" to {}",
                                                                lbl_c, disp_c
                                                            ),
                                                        },
                                                        cx,
                                                    );
                                                    this.refresh_default_apps(cx);
                                                }
                                                Err(e) => this.set_toast(e, cx),
                                            }
                                        }))
                                        .child(cand.display_name)
                                }),
                            ))
                    })),
            )
    }
}
