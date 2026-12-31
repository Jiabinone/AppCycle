//! 运行监控诊断报告操作：一键复制 Markdown 诊断报告到剪贴板，以及后台原子导出 JSON 快照至 Downloads。

use std::path::Path;

use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::runtime::{export_runtime_json_to_downloads, format_runtime_markdown};
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::runtime_actions::RuntimeSubTab;
use crate::theme::Palette;

fn runtime_report_btn(id: &'static str, label: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(9.0))
        .py(px(5.0))
        .rounded(px(8.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .hover(|s| {
            s.bg(p.surface_hover)
                .border_color(p.accent)
                .text_color(p.text)
        })
        .text_size(px(12.0))
        .text_color(p.text_muted)
        .child(label)
}

impl AppCycleView {
    pub(super) fn action_copy_runtime_report(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let only_orphans = self.runtime.tab == RuntimeSubTab::Orphans;
        let md = format_runtime_markdown(
            &self.runtime.snapshot,
            self.runtime.sort_by_cpu,
            only_orphans,
            25,
            loc,
        );
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制运行监控诊断报告 (Markdown) 到剪贴板",
                    "Copied runtime diagnostic report (Markdown) to clipboard",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制诊断报告失败：{}", e),
                    Locale::En => format!("Failed to copy diagnostic report: {}", e),
                },
                cx,
            ),
        }
    }

    pub(super) fn action_export_runtime_json(&mut self, cx: &mut Context<Self>) {
        let snap = self.runtime.snapshot.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_runtime_json_to_downloads(&snap) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(path) => {
                        let disp = shorten_home(Path::new(&path));
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(
                                loc,
                                "导出运行态诊断快照 JSON",
                                "Exported Runtime Diagnostics JSON",
                            )
                            .into(),
                            disp.clone(),
                            None,
                        );
                        view.set_toast(
                            match loc {
                                Locale::ZhHans => format!("已导出运行态快照至 {}", disp),
                                Locale::En => format!("Exported runtime snapshot to {}", disp),
                            },
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(
                        match loc {
                            Locale::ZhHans => format!("导出运行态快照失败：{}", e),
                            Locale::En => format!("Failed to export runtime snapshot: {}", e),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(super) fn render_runtime_report_actions(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();

        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                runtime_report_btn(
                    "runtime-copy-report-btn",
                    pick_for(loc, "复制诊断", "Copy Report"),
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.action_copy_runtime_report(cx);
                })),
            )
            .child(
                runtime_report_btn(
                    "runtime-export-json-btn",
                    pick_for(loc, "导出 JSON", "Export JSON"),
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.action_export_runtime_json(cx);
                })),
            )
            .into_any_element()
    }
}
