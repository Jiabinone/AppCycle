//! 开发者项目清理扩展工具栏：多维排序胶囊、零重扫陈旧智选与 Markdown / JSON 审计导出。

use std::sync::{Mutex, OnceLock};

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::project_purge::report::{
    PurgeSortMode, export_purge_json_to_downloads, format_purge_markdown,
    select_stale_purge_artifacts, sort_purge_groups,
};
use appcycle_core::project_purge::{PurgeProjectGroup, filter_purge_artifacts};
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;

static PURGE_SORT_MODE: OnceLock<Mutex<PurgeSortMode>> = OnceLock::new();

pub(super) fn current_sort_mode() -> PurgeSortMode {
    PURGE_SORT_MODE
        .get_or_init(|| Mutex::new(PurgeSortMode::SizeDesc))
        .lock()
        .map(|g| *g)
        .unwrap_or_default()
}

pub(super) fn set_sort_mode(mode: PurgeSortMode) {
    if let Ok(mut guard) = PURGE_SORT_MODE
        .get_or_init(|| Mutex::new(PurgeSortMode::SizeDesc))
        .lock()
    {
        *guard = mode;
    }
}

pub(super) fn apply_purge_sort(groups: &mut [PurgeProjectGroup]) {
    sort_purge_groups(groups, current_sort_mode());
}

fn sort_pill(id: &'static str, label: &'static str, active: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(9.0))
        .py(px(4.0))
        .rounded_full()
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .bg(if active { p.accent_soft } else { p.surface })
        .text_size(px(11.0))
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active { p.accent_text } else { p.text_muted })
        .child(label)
}

fn extra_action_btn(
    id: &'static str,
    label: &'static str,
    highlight: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(if highlight {
            p.accent_soft
        } else {
            p.surface_elevated
        })
        .border_1()
        .border_color(if highlight { p.accent } else { p.border_strong })
        .hover(|s| {
            s.bg(p.surface_hover)
                .border_color(p.accent)
                .text_color(p.text)
        })
        .text_size(px(11.0))
        .font_weight(if highlight {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if highlight { p.accent_text } else { p.text })
        .child(label)
}

impl AppCycleView {
    pub(super) fn select_stale_purge_action(&mut self, cx: &mut Context<Self>) {
        if self.current_purge_roots(cx).is_none() {
            return;
        }
        let loc = current_locale();
        let (matched_count, matched_bytes) = select_stale_purge_artifacts(
            &mut self.roadmap.purge.items,
            self.roadmap.purge.kind_filter,
            30,
        );
        if matched_count > 0 {
            let size_str = format_size(matched_bytes);
            self.set_toast(
                match loc {
                    Locale::ZhHans => {
                        format!("已勾选 {matched_count} 项陈旧产物（共 {size_str}）")
                    }
                    Locale::En => {
                        format!("Selected {matched_count} stale artifacts ({size_str} total)")
                    }
                },
                cx,
            );
        } else {
            self.set_toast(
                pick_for(
                    loc,
                    "当前视图无 ≥30 天未活跃产物",
                    "No artifacts inactive for ≥30 days in current view",
                ),
                cx,
            );
        }
    }

    pub(super) fn copy_purge_report_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(roots) = self.current_purge_roots(cx) else {
            return;
        };
        let visible =
            filter_purge_artifacts(&self.roadmap.purge.items, self.roadmap.purge.kind_filter);
        let md = format_purge_markdown(&visible, &roots, loc);
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制项目清理审计报告 (Markdown) 到剪贴板",
                    "Copied project purge audit report (Markdown) to clipboard",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制审计报告失败：{e}"),
                    Locale::En => format!("Failed to copy audit report: {e}"),
                },
                cx,
            ),
        }
    }

    pub(super) fn export_purge_json_action(&mut self, cx: &mut Context<Self>) {
        let Some(roots) = self.current_purge_roots(cx) else {
            return;
        };
        let visible =
            filter_purge_artifacts(&self.roadmap.purge.items, self.roadmap.purge.kind_filter);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_purge_json_to_downloads(&visible, &roots) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(path) => {
                        let disp = shorten_home(&path);
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(
                                loc,
                                "导出项目清理审计 JSON",
                                "Exported Project Purge Audit JSON",
                            )
                            .into(),
                            disp.clone(),
                            None,
                        );
                        view.set_toast(
                            match loc {
                                Locale::ZhHans => format!("已导出清理报告至 {disp}"),
                                Locale::En => format!("Exported purge report to {disp}"),
                            },
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(
                        match loc {
                            Locale::ZhHans => format!("导出清理报告失败：{e}"),
                            Locale::En => format!("Failed to export purge report: {e}"),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(super) fn render_purge_extra_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let active_mode = current_sort_mode();
        let sort_options = [
            (
                "purge-sort-size",
                PurgeSortMode::SizeDesc,
                pick_for(loc, "按体积", "Size"),
            ),
            (
                "purge-sort-stale",
                PurgeSortMode::StaleDesc,
                pick_for(loc, "最久未动", "Stale"),
            ),
            (
                "purge-sort-name",
                PurgeSortMode::NameAsc,
                pick_for(loc, "按名称", "Name"),
            ),
        ];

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
                            .whitespace_nowrap()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(pick_for(loc, "排序：", "Sort:")),
                    )
                    .children(sort_options.into_iter().map(|(id, mode, label)| {
                        sort_pill(id, label, active_mode == mode, p).on_click(cx.listener(
                            move |_, _, _, cx| {
                                set_sort_mode(mode);
                                cx.notify();
                            },
                        ))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        extra_action_btn(
                            "btn-purge-select-stale",
                            pick_for(loc, "智选陈旧 ≥30天", "Select Stale ≥30d"),
                            true,
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_stale_purge_action(cx);
                        })),
                    )
                    .child(
                        extra_action_btn(
                            "btn-purge-copy-report",
                            pick_for(loc, "复制报告", "Copy Report"),
                            false,
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_purge_report_action(cx);
                        })),
                    )
                    .child(
                        extra_action_btn(
                            "btn-purge-export-json",
                            pick_for(loc, "导出 JSON", "Export JSON"),
                            false,
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_purge_json_action(cx);
                        })),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::project_purge::{PurgeArtifact, PurgeArtifactKind};

    #[test]
    fn sort_mode_persists_and_applies_to_groups() {
        set_sort_mode(PurgeSortMode::StaleDesc);
        assert_eq!(current_sort_mode(), PurgeSortMode::StaleDesc);

        let mut groups = vec![
            PurgeProjectGroup {
                project_name: "zeta".into(),
                project_dir: "~/Code/zeta".into(),
                total_bytes: 900,
                inactive_days: 5,
                items: Vec::<PurgeArtifact>::new(),
            },
            PurgeProjectGroup {
                project_name: "alpha".into(),
                project_dir: "~/Code/alpha".into(),
                total_bytes: 100,
                inactive_days: 60,
                items: Vec::<PurgeArtifact>::new(),
            },
        ];
        apply_purge_sort(&mut groups);
        assert_eq!(groups[0].project_name, "alpha");

        set_sort_mode(PurgeSortMode::NameAsc);
        assert_eq!(current_sort_mode(), PurgeSortMode::NameAsc);
        apply_purge_sort(&mut groups);
        assert_eq!(groups[0].project_name, "alpha");

        // 恢复默认排序模式，避免影响同进程其它用例
        set_sort_mode(PurgeSortMode::SizeDesc);
        assert_eq!(current_sort_mode(), PurgeSortMode::SizeDesc);
        apply_purge_sort(&mut groups);
        assert_eq!(groups[0].project_name, "zeta");
        assert_eq!(PurgeArtifactKind::RustTarget.dir_name(), "target");
    }
}
