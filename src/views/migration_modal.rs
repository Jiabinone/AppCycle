use std::sync::atomic::Ordering;

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, checkbox};
use crate::views::migration_actions::is_third_party_tap_entry;

impl AppCycleView {
    pub(crate) fn render_migration_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let st = &self.roadmap.migration;
        if !st.open {
            return div().into_any_element();
        }
        let preview_summary = if let Some(ref pre) = st.preview {
            format!(
                "Tap {} · CLI Formula {} · 桌面 Cask {} · App Store {} · 手动安装 {}",
                pre.tap_count,
                pre.formula_count,
                pre.cask_count,
                pre.appstore_count,
                pre.manual_count
            )
        } else {
            "正在扫描本机软件栈…".into()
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
        let selected_count = st.selected_indices.len();
        let missing_count = imported.iter().filter(|e| !e.installed).count();
        let has_third_party = imported.iter().any(is_third_party_tap_entry);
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
                    if !this.roadmap.migration.installing {
                        this.roadmap.migration.open = false;
                        cx.notify();
                    }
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
                                            .child("换机迁移中心 · Brewfile 导入与导出"),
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
                                        if !this.roadmap.migration.installing {
                                            this.roadmap.migration.open = false;
                                            cx.notify();
                                        }
                                    }))
                                    .child("关闭"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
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
                                    .child("导出 Brewfile"),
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
                                    .child("导出完整 JSON 清单"),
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
                                    .child("导入 Brewfile / JSON 并比对…"),
                            ),
                    )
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
                                        .child(format!("进度 {}/{} · {}", cur, total, label)),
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
                                                this.set_toast("将在当前包完成后停止后续导入", cx);
                                            }
                                        }))
                                        .child("停止后续"),
                                ),
                        )
                    })
                    .child(if imported.is_empty() {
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
                                        div().text_size(px(11.0)).text_color(p.text_muted).child(
                                            if total_preview_lines > 0 {
                                                format!(
                                                    "完整 Brewfile 预览（共 {} 行，上下滚动查看全部）",
                                                    total_preview_lines
                                                )
                                            } else {
                                                "正在生成 Brewfile 预览…".into()
                                            },
                                        ),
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
                                                            "已复制完整 Brewfile 到剪贴板",
                                                            cx,
                                                        ),
                                                        Err(e) => this.set_toast(e, cx),
                                                    }
                                                }
                                            }))
                                            .child("复制全文"),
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
                                                .child(format!(
                                                    "… 预览已省略末尾 {} 行（导出与复制仍包含全部内容）",
                                                    truncated_lines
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
                                    .child(
                                        div().text_size(px(11.0)).text_color(p.text_muted).child(
                                            format!(
                                                "共解析 {} 项（缺失 {} 项，已选 {} 项）",
                                                imported.len(),
                                                missing_count,
                                                selected_count
                                            ),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .id("btn-mig-sel-missing")
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(p.surface_elevated)
                                                    .text_size(px(11.0))
                                                    .text_color(p.text)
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
                                                        this.roadmap.migration.selected_indices =
                                                            set;
                                                        cx.notify();
                                                    }))
                                                    .child("仅选可装缺失"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-mig-clear")
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(p.surface_elevated)
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_muted)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.roadmap
                                                            .migration
                                                            .selected_indices
                                                            .clear();
                                                        cx.notify();
                                                    }))
                                                    .child("清空"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-mig-back-preview")
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(p.surface_elevated)
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_muted)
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
                                                            this.roadmap.migration.imported_path =
                                                                None;
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child("返回预览"),
                                            ),
                                    ),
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
                                        .child("安全提示：第三方 Tap 或带 `/` 的外部仓库包会执行外部 Ruby 脚本，默认不自动勾选，请确认来源可信后再手动勾选。"),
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
                                                badge("已安装", p.success_soft, p.success)
                                            } else if auto_ok {
                                                badge("缺失", p.warning_soft, p.warning)
                                            } else {
                                                badge("缺失 · 仅核对", p.surface_elevated, p.text_muted)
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
                                        .child(if installing {
                                            "批量安装中…".to_string()
                                        } else {
                                            format!("批量安装已选 ({} 项)", selected_count)
                                        }),
                                ),
                            )
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }
}
