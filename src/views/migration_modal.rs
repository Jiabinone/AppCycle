use std::sync::atomic::Ordering;

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use appcycle_core::migration::summarize_migration_diff;

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, brew as i18n, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, checkbox};
use crate::views::migration_actions::is_third_party_tap_entry;

#[path = "migration_bundle.rs"]
mod migration_bundle;

fn mig_toolbar_btn(
    id: &'static str,
    label: &'static str,
    bordered: bool,
    muted: bool,
    p: Palette,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(7.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(p.surface_elevated)
        .text_size(px(11.0))
        .text_color(if muted { p.text_muted } else { p.text })
        .child(label);
    if bordered {
        base.border_1().border_color(p.border)
    } else {
        base
    }
}

impl AppCycleView {
    pub(crate) fn render_migration_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let st = &self.roadmap.migration;
        if !st.open {
            return div().into_any_element();
        }
        let preview_summary = if let Some(ref pre) = st.preview {
            i18n::mig_preview_summary(
                loc,
                pre.tap_count,
                pre.formula_count,
                pre.cask_count,
                pre.appstore_count,
                pre.manual_count,
            )
        } else {
            pick_for(loc, "正在扫描本机软件栈…", "Scanning local software stack…").into()
        };
        const MAX_PREVIEW_LINES: usize = 2000;
        let total_preview_lines = st
            .preview
            .as_ref()
            .map(|pre| pre.brewfile_text.lines().count())
            .unwrap_or(0);
        let preview_lines: Vec<String> = st
            .preview
            .as_ref()
            .map(|pre| {
                pre.brewfile_text
                    .lines()
                    .take(MAX_PREVIEW_LINES)
                    .map(|l| l.to_string())
                    .collect()
            })
            .unwrap_or_default();
        let truncated_lines = total_preview_lines.saturating_sub(preview_lines.len());

        let imported = st.imported_entries.clone();
        let diff_summary = summarize_migration_diff(&imported);
        let selected_count = st.selected_indices.len();
        let missing_count = diff_summary.missing_total;
        let has_third_party = imported.iter().any(is_third_party_tap_entry);
        let has_bundle_preview = self.has_bundle_import_preview();
        let installing = st.installing;

        div()
            .id("migration-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.close_migration_modal(cx);
                }),
            )
            .child(
                div()
                    .id("migration-dialog")
                    .occlude()
                    .w(px(720.0))
                    .max_h(px(620.0))
                    .p(px(20.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(pick_for(
                                                loc,
                                                "换机迁移中心 · Brewfile 导入与导出",
                                                "Migration Hub · Brewfile Import & Export",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(preview_summary),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-close-migration")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(7.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_migration_modal(cx);
                                    }))
                                    .child(pick_for(loc, "关闭", "Close")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-mig-export-brewfile")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.accent)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_brewfile_action(cx);
                                    }))
                                    .child(pick_for(loc, "导出 Brewfile", "Export Brewfile")),
                            )
                            .child(
                                div()
                                    .id("btn-mig-export-json")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_apps_json_action(cx);
                                    }))
                                    .child(pick_for(loc, "导出完整 JSON 清单", "Export Full JSON")),
                            )
                            .child(
                                div()
                                    .id("btn-mig-import")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.success_soft)
                                    .border_1()
                                    .border_color(p.success)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.success)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.import_brewfile_action(cx);
                                    }))
                                    .child(pick_for(
                                        loc,
                                        "导入 Brewfile / JSON 并比对…",
                                        "Import Brewfile / JSON…",
                                    )),
                            )
                            .child(
                                div()
                                    .id("btn-mig-export-bundle")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_full_bundle_action(cx);
                                    }))
                                    .child(pick_for(
                                        loc,
                                        "导出全栈档案",
                                        "Export Full Bundle",
                                    )),
                            )
                            .child(
                                div()
                                    .id("btn-mig-import-bundle")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.accent_soft)
                                    .border_1()
                                    .border_color(p.accent)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.accent)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.import_full_bundle_action(cx);
                                    }))
                                    .child(pick_for(
                                        loc,
                                        "导入全栈档案…",
                                        "Import Bundle…",
                                    )),
                            ),
                    )
                    .when_some(self.render_bundle_import_summary_card(cx), |d, card| {
                        d.child(card)
                    })
                    .when_some(st.install_progress.clone(), |d, (cur, total, label)| {
                        d.child(
                            div()
                                .px(px(12.0))
                                .py(px(8.0))
                                .rounded(px(8.0))
                                .bg(p.accent_soft)
                                .border_1()
                                .border_color(p.accent)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(p.text)
                                        .child(i18n::mig_progress(loc, cur, total, &label)),
                                )
                                .child(
                                    div()
                                        .id("btn-mig-stop")
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(6.0))
                                        .bg(p.danger_soft)
                                        .text_size(px(11.0))
                                        .text_color(p.danger)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(flag) = &this.roadmap.migration.cancel_flag
                                            {
                                                flag.store(true, Ordering::Relaxed);
                                                this.set_toast(
                                                    pick_for(
                                                        current_locale(),
                                                        "将在当前包完成后停止后续导入",
                                                        "Will stop remaining imports after the current package",
                                                    ),
                                                    cx,
                                                );
                                            }
                                        }))
                                        .child(i18n::btn_stop_queue(loc, false)),
                                ),
                        )
                    })
                    .child(if imported.is_empty() && has_bundle_preview {
                        div()
                            .p(px(12.0))
                            .rounded(px(9.0))
                            .bg(p.bg)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .child(pick_for(
                                        loc,
                                        "此全栈档案不含 Brewfile 条目；请使用上方按钮还原默认应用、合并自定义源或复制换机手册。",
                                        "This bundle has no Brewfile entries; use the actions above to restore defaults, merge sources, or copy the runbook.",
                                    )),
                            )
                            .child(
                                mig_toolbar_btn(
                                    "btn-mig-bundle-back",
                                    pick_for(loc, "返回预览", "Back to Preview"),
                                    true,
                                    false,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_bundle_import_state();
                                    this.roadmap.migration.imported_path = None;
                                    cx.notify();
                                })),
                            )
                            .into_any_element()
                    } else if imported.is_empty() {
                        div()
                            .flex_1()
                            .min_h(px(240.0))
                            .max_h(px(380.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(i18n::mig_preview_header(
                                                loc,
                                                total_preview_lines,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("btn-mig-copy-preview")
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(ref pre) =
                                                    this.roadmap.migration.preview
                                                {
                                                    match appcycle_core::process::copy_to_clipboard(
                                                        &pre.brewfile_text,
                                                    ) {
                                                        Ok(()) => this.set_toast(
                                                            pick_for(
                                                                current_locale(),
                                                                "已复制完整 Brewfile 到剪贴板",
                                                                "Copied full Brewfile to clipboard",
                                                            ),
                                                            cx,
                                                        ),
                                                        Err(e) => this.set_toast(e, cx),
                                                    }
                                                }
                                            }))
                                            .child(pick_for(loc, "复制全文", "Copy All")),
                                    ),
                            )
                            .child(
                                div()
                                    .id("mig-preview-box")
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .overflow_y_scroll()
                                    .p(px(12.0))
                                    .rounded(px(9.0))
                                    .bg(p.bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .children(preview_lines.into_iter().map(|line| {
                                        if line.is_empty() {
                                            div().flex_shrink_0().h(px(6.0)).into_any_element()
                                        } else {
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(11.0))
                                                .text_color(if line.starts_with('#') {
                                                    p.text_subtle
                                                } else {
                                                    p.text
                                                })
                                                .child(line)
                                                .into_any_element()
                                        }
                                    }))
                                    .when(truncated_lines > 0, |d| {
                                        d.child(
                                            div()
                                                .flex_shrink_0()
                                                .pt(px(6.0))
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .child(i18n::mig_preview_truncated(
                                                    loc,
                                                    truncated_lines,
                                                )),
                                        )
                                    }),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_h(px(220.0))
                            .max_h(px(340.0))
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
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(i18n::mig_import_summary(
                                                loc,
                                                imported.len(),
                                                missing_count,
                                                selected_count,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(
                                                mig_toolbar_btn(
                                                    "btn-mig-sel-missing",
                                                    pick_for(loc, "仅选可装缺失", "Select Missing"),
                                                    false,
                                                    false,
                                                    p,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let set = this
                                                        .roadmap
                                                        .migration
                                                        .imported_entries
                                                        .iter()
                                                        .enumerate()
                                                        .filter(|(_, e)| {
                                                            !e.installed
                                                                && e.is_auto_installable()
                                                                && !is_third_party_tap_entry(e)
                                                        })
                                                        .map(|(i, _)| i)
                                                        .collect();
                                                    this.roadmap.migration.selected_indices = set;
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                mig_toolbar_btn(
                                                    "btn-mig-clear",
                                                    i18n::btn_clear(loc),
                                                    false,
                                                    true,
                                                    p,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.roadmap.migration.selected_indices.clear();
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                mig_toolbar_btn(
                                                    "btn-mig-copy-diff",
                                                    pick_for(loc, "复制差异清单", "Copy Diff"),
                                                    true,
                                                    false,
                                                    p,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.copy_migration_diff_markdown_action(cx);
                                                })),
                                            )
                                            .child(
                                                mig_toolbar_btn(
                                                    "btn-mig-export-md",
                                                    pick_for(loc, "导出 Markdown", "Export MD"),
                                                    true,
                                                    false,
                                                    p,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.export_migration_diff_markdown_action(cx);
                                                })),
                                            )
                                            .child(
                                                mig_toolbar_btn(
                                                    "btn-mig-back-preview",
                                                    pick_for(loc, "返回预览", "Back to Preview"),
                                                    false,
                                                    true,
                                                    p,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if !this.roadmap.migration.installing {
                                                        this.roadmap
                                                            .migration
                                                            .imported_entries
                                                            .clear();
                                                        this.roadmap
                                                            .migration
                                                            .selected_indices
                                                            .clear();
                                                        this.roadmap.migration.imported_path = None;
                                                        this.clear_bundle_import_state();
                                                        cx.notify();
                                                    }
                                                })),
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
                                        match loc {
                                            Locale::ZhHans => format!(
                                                "已就绪 {}",
                                                diff_summary.installed_count
                                            ),
                                            Locale::En => format!(
                                                "Ready {}",
                                                diff_summary.installed_count
                                            ),
                                        },
                                        p.success_soft,
                                        p.success,
                                    ))
                                    .child(badge(
                                        match loc {
                                            Locale::ZhHans => format!(
                                                "缺失可装 {}",
                                                diff_summary.missing_auto_installable
                                            ),
                                            Locale::En => format!(
                                                "Auto-install {}",
                                                diff_summary.missing_auto_installable
                                            ),
                                        },
                                        p.warning_soft,
                                        p.warning,
                                    ))
                                    .child(badge(
                                        match loc {
                                            Locale::ZhHans => format!(
                                                "需手动/MAS {}",
                                                diff_summary.missing_manual_or_mas
                                            ),
                                            Locale::En => format!(
                                                "Manual/MAS {}",
                                                diff_summary.missing_manual_or_mas
                                            ),
                                        },
                                        p.surface_elevated,
                                        p.text_muted,
                                    ))
                                    .when(diff_summary.third_party_tap_count > 0, |d| {
                                        d.child(badge(
                                            match loc {
                                                Locale::ZhHans => format!(
                                                    "第三方 Tap {}",
                                                    diff_summary.third_party_tap_count
                                                ),
                                                Locale::En => format!(
                                                    "3rd-Party Tap {}",
                                                    diff_summary.third_party_tap_count
                                                ),
                                            },
                                            p.warning_soft,
                                            p.warning,
                                        ))
                                    }),
                            )
                            .when(has_third_party, |d| {
                                d.child(
                                    div()
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(7.0))
                                        .bg(p.warning_soft)
                                        .border_1()
                                        .border_color(p.warning)
                                        .text_size(px(11.0))
                                        .text_color(p.warning)
                                        .child(pick_for(
                                            loc,
                                            "安全提示：第三方 Tap 或带 `/` 的外部仓库包会执行外部 Ruby 脚本，默认不自动勾选，请确认来源可信后再手动勾选。",
                                            "Security notice: Third-party taps or external repo packages (with `/`) run external Ruby scripts and are unchecked by default. Verify trust before selecting.",
                                        )),
                                )
                            })
                            .child(
                                div()
                                    .id("mig-import-scroll")
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .overflow_y_scroll()
                                    .p(px(8.0))
                                    .rounded(px(9.0))
                                    .bg(p.bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .children(imported.into_iter().enumerate().map(|(idx, e)| {
                                        let checked = st.selected_indices.contains(&idx);
                                        let auto_ok = e.is_auto_installable();
                                        div()
                                            .id(("mig-row", idx))
                                            .flex_shrink_0()
                                            .when(auto_ok, |d| d.cursor_pointer())
                                            .px(px(8.0))
                                            .py(px(6.0))
                                            .rounded(px(7.0))
                                            .bg(p.surface)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .when(auto_ok, |d| {
                                                d.on_click(cx.listener(move |this, _, _, cx| {
                                                    if this.roadmap.migration.installing {
                                                        return;
                                                    }
                                                    let set = &mut this
                                                        .roadmap
                                                        .migration
                                                        .selected_indices;
                                                    if !set.remove(&idx) {
                                                        set.insert(idx);
                                                    }
                                                    cx.notify();
                                                }))
                                            })
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .when(auto_ok, |d| d.child(checkbox(checked, p)))
                                                    .child(badge(
                                                        e.kind.label(),
                                                        p.surface_elevated,
                                                        p.text_muted,
                                                    ))
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .text_color(p.text)
                                                            .child(e.name.clone()),
                                                    ),
                                            )
                                            .child(if e.installed {
                                                badge(
                                                    pick_for(loc, "已安装", "Installed"),
                                                    p.success_soft,
                                                    p.success,
                                                )
                                            } else if auto_ok {
                                                badge(
                                                    pick_for(loc, "缺失", "Missing"),
                                                    p.warning_soft,
                                                    p.warning,
                                                )
                                            } else {
                                                badge(
                                                    pick_for(
                                                        loc,
                                                        "缺失 · 仅核对",
                                                        "Missing · Reference",
                                                    ),
                                                    p.surface_elevated,
                                                    p.text_muted,
                                                )
                                            })
                                    })),
                            )
                            .child(
                                div().flex().justify_end().child(
                                    div()
                                        .id("btn-mig-run-install")
                                        .cursor_pointer()
                                        .px(px(14.0))
                                        .py(px(7.0))
                                        .rounded(px(8.0))
                                        .bg(if selected_count == 0 || installing {
                                            p.track
                                        } else {
                                            p.accent
                                        })
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if selected_count == 0 || installing {
                                            p.text_subtle
                                        } else {
                                            rgb(0xffffff)
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.start_migration_install(cx);
                                        }))
                                        .child(i18n::btn_mig_run_install(
                                            loc,
                                            installing,
                                            selected_count,
                                        )),
                                ),
                            )
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }
}
