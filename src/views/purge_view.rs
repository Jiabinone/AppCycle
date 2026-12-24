use appcycle_core::fs_utils::shorten_home;
use appcycle_core::project_purge::{
    clean_purge_artifacts, default_purge_roots, group_purge_artifacts, pick_directory_path,
    scan_project_artifacts,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, card, checkbox};
use crate::views::roadmap_state::{CleanupSubTab, PendingRoadmapConfirm};

impl AppCycleView {
    pub(crate) fn select_visible_cleanup_non_special(
        &mut self,
        visible_ids: &[usize],
        cx: &mut Context<Self>,
    ) {
        let mut skipped_special = 0usize;
        for item in &mut self.cleanup_items {
            if visible_ids.contains(&item.id) {
                if matches!(
                    item.kind,
                    appcycle_core::CleanupKind::AiModel
                        | appcycle_core::CleanupKind::Xcode
                        | appcycle_core::CleanupKind::Container
                ) {
                    skipped_special += 1;
                } else {
                    item.selected = true;
                }
            }
        }
        if skipped_special > 0 {
            self.set_toast(
                format!(
                    "已跳过 {} 项高危专项（AI 模型/Xcode/容器），请逐项手动勾选",
                    skipped_special
                ),
                cx,
            );
        } else {
            cx.notify();
        }
    }

    pub(crate) fn render_cleanup_sub_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let tab = |id: &'static str, target: CleanupSubTab, label: &'static str| {
            let active = self.roadmap.cleanup_tab == target;
            div()
                .id(id)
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
                    this.roadmap.cleanup_tab = target;
                    if target == CleanupSubTab::ProjectPurge && !this.roadmap.purge.scanned_once {
                        this.trigger_purge_scan(cx);
                    } else if target == CleanupSubTab::SpaceLens
                        && this.roadmap.space.snapshot.is_none()
                    {
                        this.trigger_space_scan("~".into(), cx);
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
                "clean-tab-sys",
                CleanupSubTab::System,
                "系统与专项清理",
            ))
            .child(tab(
                "clean-tab-purge",
                CleanupSubTab::ProjectPurge,
                "项目构建产物 (Purge)",
            ))
            .child(tab(
                "clean-tab-space",
                CleanupSubTab::SpaceLens,
                "空间透视 (Space Lens)",
            ))
    }

    pub(crate) fn effective_purge_roots(&self) -> Vec<String> {
        if self.settings.purge_roots.is_empty() {
            default_purge_roots()
        } else {
            self.settings.purge_roots.clone()
        }
    }

    pub(crate) fn trigger_purge_scan(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.purge.loading {
            return;
        }
        let roots = self.effective_purge_roots();
        let days = self.roadmap.purge.min_inactive_days;
        self.roadmap.purge.loading = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let items = cx
                .background_executor()
                .spawn(async move { scan_project_artifacts(&roots, days) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.purge.items = items;
                view.roadmap.purge.loading = false;
                view.roadmap.purge.scanned_once = true;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn add_purge_root_action(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    pick_directory_path("选择要扫描构建产物的代码根目录")
                })
                .await;
            let Some(dir) = picked else {
                return;
            };
            let short = shorten_home(&dir);
            let _ = this.update(cx, |view, cx| {
                if view.settings.purge_roots.is_empty() {
                    view.settings.purge_roots = default_purge_roots();
                }
                if !view.settings.purge_roots.iter().any(|r| r == &short) {
                    view.settings.purge_roots.push(short.clone());
                    view.save_settings(cx);
                    view.set_toast(format!("已添加代码目录 {}", short), cx);
                    view.trigger_purge_scan(cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_purge_clean(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.purge.cleaning {
            return;
        }
        let targets: Vec<_> = self
            .roadmap
            .purge
            .items
            .iter()
            .filter(|i| i.selected)
            .cloned()
            .collect();
        if targets.is_empty() {
            self.set_toast("请先勾选要清理的构建产物目录", cx);
            return;
        }
        let roots = self.effective_purge_roots();
        let use_trash = self.settings.use_trash;
        self.roadmap.purge.cleaning = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (cleaned, reclaimed, errors) = cx
                .background_executor()
                .spawn(async move { clean_purge_artifacts(&targets, &roots, use_trash) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.purge.cleaning = false;
                if cleaned > 0 {
                    view.reclaimed_total_bytes =
                        view.reclaimed_total_bytes.saturating_add(reclaimed);
                    view.volume_space = appcycle_core::fs_utils::root_volume_space();
                    let action = if use_trash {
                        "移入废纸篓"
                    } else {
                        "永久删除"
                    };
                    view.push_history(
                        HistoryKind::Clean,
                        format!("项目构建产物清理 ({} 项)", cleaned),
                        format!("{}，共释放 {}", action, format_size(reclaimed)),
                        Some(format!("-{}", format_size(reclaimed))),
                    );
                }
                if errors.is_empty() {
                    view.set_toast(
                        format!(
                            "已清理 {} 个构建目录，释放 {}",
                            cleaned,
                            format_size(reclaimed)
                        ),
                        cx,
                    );
                } else {
                    view.set_toast(
                        format!(
                            "已清理 {} 项（释放 {}），{} 项失败：{}",
                            cleaned,
                            format_size(reclaimed),
                            errors.len(),
                            errors[0]
                        ),
                        cx,
                    );
                }
                view.trigger_purge_scan(cx);
            });
        })
        .detach();
    }

    pub(crate) fn render_purge_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let st = &self.roadmap.purge;
        let roots = self.effective_purge_roots();
        let groups = group_purge_artifacts(&st.items);
        let selected_count = st.items.iter().filter(|i| i.selected).count();
        let selected_bytes: u64 = st
            .items
            .iter()
            .filter(|i| i.selected)
            .map(|i| i.size_bytes)
            .sum();
        let total_bytes: u64 = st.items.iter().map(|i| i.size_bytes).sum();

        let day_pill = |days: u32, label: &'static str| {
            let active = st.min_inactive_days == days;
            div()
                .id(("purge-days", days as usize))
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded_full()
                .border_1()
                .border_color(if active { p.accent } else { p.border })
                .bg(if active { p.accent_soft } else { p.surface })
                .text_size(px(11.0))
                .text_color(if active { p.accent_text } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.roadmap.purge.min_inactive_days = days;
                    this.trigger_purge_scan(cx);
                }))
                .child(label)
        };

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
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(format!(
                                                "Project Purge · 发现 {} 处构建产物（共 {}）",
                                                st.items.len(),
                                                format_size(total_bytes)
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child("精准识别 target / node_modules / .venv / .next / .gradle / Pods / dist / build（仅含项目标记文件防误删）"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("btn-purge-rescan")
                                            .cursor_pointer()
                                            .px(px(11.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .text_size(px(12.0))
                                            .text_color(p.text)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.trigger_purge_scan(cx);
                                            }))
                                            .child(if st.loading { "扫描中…" } else { "扫描项目产物" }),
                                    )
                                    .child(
                                        div()
                                            .id("btn-purge-clean")
                                            .cursor_pointer()
                                            .px(px(12.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(if selected_count == 0 || st.cleaning {
                                                p.track
                                            } else if self.settings.use_trash {
                                                p.accent
                                            } else {
                                                p.danger
                                            })
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if selected_count == 0 || st.cleaning {
                                                p.text_subtle
                                            } else {
                                                rgb(0xffffff)
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if selected_count == 0 || this.roadmap.purge.cleaning
                                                {
                                                    this.set_toast(
                                                        "请先勾选要清理的构建产物目录",
                                                        cx,
                                                    );
                                                    return;
                                                }
                                                this.roadmap.pending_confirm = Some(
                                                    PendingRoadmapConfirm::PurgeClean {
                                                        count: selected_count,
                                                        total_bytes: selected_bytes,
                                                    },
                                                );
                                                cx.notify();
                                            }))
                                            .child(if st.cleaning {
                                                "清理中…".to_string()
                                            } else if self.settings.use_trash {
                                                format!(
                                                    "移入废纸篓 ({} · {})",
                                                    selected_count,
                                                    format_size(selected_bytes)
                                                )
                                            } else {
                                                format!(
                                                    "永久删除 ({} · {})",
                                                    selected_count,
                                                    format_size(selected_bytes)
                                                )
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child("扫描目录："),
                                    )
                                    .children(roots.into_iter().enumerate().map(|(i, r)| {
                                        let r_rm = r.clone();
                                        div()
                                            .id(("purge-root", i))
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border)
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(r)
                                            .child(
                                                div()
                                                    .id(("purge-root-x", i))
                                                    .cursor_pointer()
                                                    .text_color(p.text_subtle)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if this.settings.purge_roots.is_empty() {
                                                            this.settings.purge_roots =
                                                                default_purge_roots();
                                                        }
                                                        this.settings
                                                            .purge_roots
                                                            .retain(|x| x != &r_rm);
                                                        this.save_settings(cx);
                                                        this.trigger_purge_scan(cx);
                                                    }))
                                                    .child("×"),
                                            )
                                    }))
                                    .child(
                                        div()
                                            .id("btn-purge-add-root")
                                            .cursor_pointer()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(p.accent_soft)
                                            .text_size(px(11.0))
                                            .text_color(p.accent_text)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.add_purge_root_action(cx);
                                            }))
                                            .child("+ 添加代码目录"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(day_pill(0, "全部项目"))
                                    .child(day_pill(7, "静置 ≥7天"))
                                    .child(day_pill(14, "静置 ≥14天"))
                                    .child(day_pill(30, "静置 ≥30天")),
                            ),
                    ),
            )
            .child(
                div()
                    .id("purge-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(if st.loading {
                        vec![
                            card(p)
                                .p(px(28.0))
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(p.text_muted)
                                        .child("正在并发统计代码目录中的构建产物真实磁盘占用…"),
                                )
                                .into_any_element(),
                        ]
                    } else if groups.is_empty() {
                        vec![
                            card(p)
                                .p(px(28.0))
                                .flex()
                                .justify_center()
                                .child(div().text_size(px(13.0)).text_color(p.text_muted).child(
                                    if st.scanned_once {
                                        "当前筛选条件下未发现可清理的大型项目构建产物（可尝试切到「全部项目」或添加代码目录）。"
                                    } else {
                                        "点击右上角「扫描项目产物」开始排查 node_modules / target / .venv 等构建黑洞。"
                                    },
                                ))
                                .into_any_element(),
                        ]
                    } else {
                        groups
                            .into_iter()
                            .enumerate()
                            .map(|(gi, grp)| {
                                card(p)
                                    .id(("purge-grp", gi))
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
                                                    .child(
                                                        div()
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(grp.project_name),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .child(grp.project_dir),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.accent_text)
                                                    .child(format_size(grp.total_bytes)),
                                            ),
                                    )
                                    .children(grp.items.into_iter().map(|item| {
                                        let id = item.id;
                                        let path_rev = item.artifact_path.clone();
                                        div()
                                            .id(("purge-item", id))
                                            .cursor_pointer()
                                            .px(px(10.0))
                                            .py(px(7.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(slot) = this
                                                    .roadmap
                                                    .purge
                                                    .items
                                                    .iter_mut()
                                                    .find(|x| x.id == id)
                                                {
                                                    slot.selected = !slot.selected;
                                                    cx.notify();
                                                }
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(checkbox(item.selected, p))
                                                    .child(badge(
                                                        item.kind.label(),
                                                        p.accent_soft,
                                                        p.accent_text,
                                                    ))
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_muted)
                                                            .child(item.artifact_path),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .child(item.age_label),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(format_size(item.size_bytes)),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("purge-finder", id))
                                                            .cursor_pointer()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            .rounded(px(5.0))
                                                            .bg(p.surface)
                                                            .border_1()
                                                            .border_color(p.border)
                                                            .text_size(px(10.0))
                                                            .text_color(p.text_muted)
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    let _ = reveal_in_finder(
                                                                        &path_rev,
                                                                    );
                                                                    this.set_toast(
                                                                        "已在 Finder 中显示",
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child("Finder"),
                                                    ),
                                            )
                                    }))
                                    .into_any_element()
                            })
                            .collect()
                    }),
            )
    }
}
