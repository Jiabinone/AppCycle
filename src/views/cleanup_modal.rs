use appcycle_core::cleanup::{is_messaging_cache, matches_running_app};
use appcycle_core::{CleanupItem, CleanupKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::badge;

impl AppCycleView {
    pub(crate) fn render_cleanup_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let selected: Vec<CleanupItem> = self
            .cleanup_items
            .iter()
            .filter(|i| i.selected)
            .cloned()
            .collect();
        let total_bytes: u64 = selected.iter().map(|i| i.size_bytes).sum();
        let total_count = selected.len();

        let cache_cnt = selected
            .iter()
            .filter(|i| i.kind == CleanupKind::Cache)
            .count();
        let orphan_cnt = selected
            .iter()
            .filter(|i| i.kind == CleanupKind::Orphan)
            .count();
        let inst_cnt = selected
            .iter()
            .filter(|i| i.kind == CleanupKind::Installer)
            .count();
        let ai_cnt = selected
            .iter()
            .filter(|i| i.kind == CleanupKind::AiModel)
            .count();
        let xcode_cnt = selected
            .iter()
            .filter(|i| i.kind == CleanupKind::Xcode)
            .count();
        let container_cnt = selected
            .iter()
            .filter(|i| i.kind == CleanupKind::Container)
            .count();
        let special_cnt = ai_cnt + xcode_cnt + container_cnt;

        let running_apps: Vec<(String, String)> = self
            .apps
            .iter()
            .filter(|a| a.running)
            .map(|a| (a.name.clone(), a.bundle_id.clone()))
            .collect();
        let running_skip_cnt = selected
            .iter()
            .filter(|i| matches_running_app(i, &running_apps))
            .count();
        let msg_cnt = selected
            .iter()
            .filter(|i| i.kind == CleanupKind::Cache && is_messaging_cache(&i.path, &i.name))
            .count();

        let preview_limit = 6usize;
        let overflow_cnt = total_count.saturating_sub(preview_limit);
        let preview_items: Vec<CleanupItem> = selected.into_iter().take(preview_limit).collect();

        let mut summary_parts = Vec::new();
        if cache_cnt > 0 {
            summary_parts.push(format!("缓存 {} 项", cache_cnt));
        }
        if orphan_cnt > 0 {
            summary_parts.push(format!("孤儿残留 {} 项", orphan_cnt));
        }
        if inst_cnt > 0 {
            summary_parts.push(format!("安装包 {} 项", inst_cnt));
        }
        if ai_cnt > 0 {
            summary_parts.push(format!("AI 模型 {} 项", ai_cnt));
        }
        if xcode_cnt > 0 {
            summary_parts.push(format!("Xcode/模拟器 {} 项", xcode_cnt));
        }
        if container_cnt > 0 {
            summary_parts.push(format!("Docker/容器 {} 项", container_cnt));
        }

        div()
            .id("clean-modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.cleanup_modal_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("clean-modal-card")
                    .occlude()
                    .w(px(500.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(if self.settings.use_trash {
                                        format!("确认将 {} 项移入废纸篓？", total_count)
                                    } else {
                                        format!("确认永久删除 {} 项？", total_count)
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.accent_text)
                                    .child(format_size(total_bytes)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(format!(
                                "包含：{}。{}",
                                summary_parts.join(" · "),
                                if self.settings.use_trash {
                                    "所有文件均通过 macOS 废纸篓移除，可随时还原。"
                                } else {
                                    "当前已关闭废纸篓保护，文件将被直接永久删除，无法还原！"
                                }
                            )),
                    )
                    .when(special_cnt > 0, |d| {
                        d.child(
                            div()
                                .p(px(10.0))
                                .rounded(px(8.0))
                                .bg(p.danger_soft)
                                .border_1()
                                .border_color(p.danger)
                                .text_size(px(11.0))
                                .text_color(p.danger)
                                .child(format!(
                                    "高危专项提醒：已勾选 {} 项 AI 本地模型 / Xcode 模拟器 / 容器数据，删除后可能需要重新下载数十 GB 镜像或丢失未提交容器卷，请先退出 Docker / OrbStack / Xcode 并确认无误！",
                                    special_cnt
                                )),
                        )
                    })
                    .when(running_skip_cnt > 0 || msg_cnt > 0, |d| {
                        d.child(
                            div()
                                .p(px(10.0))
                                .rounded(px(8.0))
                                .bg(p.warning_soft)
                                .border_1()
                                .border_color(p.warning)
                                .text_size(px(11.0))
                                .text_color(p.warning)
                                .child(format!(
                                    "{}{}",
                                    if running_skip_cnt > 0 {
                                        format!(
                                            "自动保护：{} 项运行中的应用缓存将被跳过。",
                                            running_skip_cnt
                                        )
                                    } else {
                                        String::new()
                                    },
                                    if msg_cnt > 0 {
                                        format!(
                                            " 提示：含 {} 项通讯缓存，建议清理后重启对应应用。",
                                            msg_cnt
                                        )
                                    } else {
                                        String::new()
                                    }
                                )),
                        )
                    })
                    .child(
                        div()
                            .p(px(8.0))
                            .rounded(px(9.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .children(preview_items.into_iter().map(|it| {
                                let (bg, fg) = match it.kind {
                                    CleanupKind::Cache => (p.accent_soft, p.accent_text),
                                    CleanupKind::Orphan
                                    | CleanupKind::Xcode
                                    | CleanupKind::Container => (p.warning_soft, p.warning),
                                    CleanupKind::AiModel => (p.danger_soft, p.danger),
                                    CleanupKind::Installer => (p.track, p.text_muted),
                                };
                                div()
                                    .px(px(6.0))
                                    .py(px(3.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(badge(it.kind.label(), bg, fg))
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(p.text)
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .child(it.name),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(format_size(it.size_bytes)),
                                    )
                            }))
                            .when(overflow_cnt > 0, |d| {
                                d.child(
                                    div()
                                        .px(px(6.0))
                                        .pt(px(2.0))
                                        .text_size(px(11.0))
                                        .text_color(p.text_subtle)
                                        .child(format!("…… 另有 {} 项已勾选内容", overflow_cnt)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("clean-modal-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cleanup_modal_open = false;
                                        cx.notify();
                                    }))
                                    .child("取消"),
                            )
                            .child(
                                div()
                                    .id("clean-modal-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cleanup_modal_open = false;
                                        this.run_cleanup(cx);
                                    }))
                                    .child(if self.settings.use_trash {
                                        "确认移入废纸篓"
                                    } else {
                                        "确认永久删除"
                                    }),
                            ),
                    ),
            )
    }
}
