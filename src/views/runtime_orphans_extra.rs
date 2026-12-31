//! 运行监控「孤儿与后台暗桩」扩展工具栏：智能类别分流胶囊、审计导出与两段式安全批量清理。

use std::cell::RefCell;
use std::path::Path;

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::runtime::orphans_audit::{
    OrphanAuditSummary, OrphanKindFilter, collect_safe_batch_orphan_targets,
    export_orphans_audit_json_to_downloads, format_orphans_audit_markdown,
    summarize_orphan_processes,
};
use appcycle_core::runtime::terminate_single_process;
use appcycle_core::{HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;

#[derive(Default)]
struct OrphansToolbarState {
    kind_filter: OrphanKindFilter,
    batch_confirm_armed: bool,
    batch_running: bool,
}

thread_local! {
    static ORPHANS_TOOLBAR_STATE: RefCell<OrphansToolbarState> =
        RefCell::new(OrphansToolbarState::default());
}

pub(super) fn current_kind_filter() -> OrphanKindFilter {
    ORPHANS_TOOLBAR_STATE.with(|s| s.borrow().kind_filter)
}

fn set_kind_filter(filter: OrphanKindFilter) {
    ORPHANS_TOOLBAR_STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.kind_filter = filter;
        st.batch_confirm_armed = false;
    });
}

fn set_batch_confirm_armed(armed: bool) {
    ORPHANS_TOOLBAR_STATE.with(|s| s.borrow_mut().batch_confirm_armed = armed);
}

fn set_batch_running(running: bool) {
    ORPHANS_TOOLBAR_STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.batch_running = running;
        if running {
            st.batch_confirm_armed = false;
        }
    });
}

fn toolbar_action_btn(id: &'static str, label: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .whitespace_nowrap()
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .hover(|s| {
            s.bg(p.surface_hover)
                .border_color(p.accent)
                .text_color(p.text)
        })
        .text_size(px(11.0))
        .text_color(p.text_muted)
        .child(label)
}

fn filter_chip_text(filter: OrphanKindFilter, summary: &OrphanAuditSummary, loc: Locale) -> String {
    let count = match filter {
        OrphanKindFilter::All => summary.total_count,
        OrphanKindFilter::UninstalledResidual => summary.uninstalled_count,
        OrphanKindFilter::BackgroundAgent => summary.background_agent_count,
    };
    format!("{} ({})", filter.label_for(loc), count)
}

fn summary_footprint_text(summary: &OrphanAuditSummary, loc: Locale) -> String {
    let total = format_size(summary.total_footprint_bytes);
    if summary.cleanable_footprint_bytes > 0 {
        let cleanable = format_size(summary.cleanable_footprint_bytes);
        match loc {
            Locale::ZhHans => format!("总占用 {total} · 可安全释放 {cleanable}"),
            Locale::En => format!("Total {total} · Cleanable {cleanable}"),
        }
    } else {
        match loc {
            Locale::ZhHans => format!("总占用 {total}"),
            Locale::En => format!("Total {total}"),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct BatchKillOutcome {
    killed: usize,
    skipped: usize,
    failed: usize,
    reclaimed_bytes: u64,
    first_err: Option<String>,
}

fn format_batch_kill_toast(out: &BatchKillOutcome, loc: Locale) -> String {
    let reclaimed = format_size(out.reclaimed_bytes);
    if out.killed == 0
        && out.failed > 0
        && let Some(ref err) = out.first_err
    {
        return match loc {
            Locale::ZhHans => format!("批量清理未成功：{err}"),
            Locale::En => format!("Batch cleanup failed: {err}"),
        };
    }
    match loc {
        Locale::ZhHans => format!(
            "已安全终结 {} 项卸载残留（释放 {}）· 跳过 {} · 失败 {}",
            out.killed, reclaimed, out.skipped, out.failed
        ),
        Locale::En => format!(
            "Ended {} leftover processes ({} freed) · Skipped {} · Failed {}",
            out.killed, reclaimed, out.skipped, out.failed
        ),
    }
}

fn is_skip_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    [
        "reused",
        "protected",
        "another system user",
        "复用",
        "保护",
        "其他系统用户",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn run_batch_kill_targets(targets: Vec<(u32, u64, String, String, u64)>) -> BatchKillOutcome {
    let mut out = BatchKillOutcome::default();
    for (pid, start_tvsec, exe_path, name, footprint) in targets {
        if pid <= 1 || start_tvsec == 0 || exe_path.trim().is_empty() {
            out.skipped += 1;
            continue;
        }
        match terminate_single_process(pid, Some(start_tvsec), &exe_path, &name, false) {
            Ok(()) => {
                out.killed += 1;
                out.reclaimed_bytes = out.reclaimed_bytes.saturating_add(footprint);
            }
            Err(e) if is_skip_error(&e) => out.skipped += 1,
            Err(e) => {
                out.failed += 1;
                if out.first_err.is_none() {
                    out.first_err = Some(e);
                }
            }
        }
    }
    out
}

impl AppCycleView {
    fn copy_orphans_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let md = format_orphans_audit_markdown(
            &self.runtime.snapshot.orphans,
            current_kind_filter(),
            loc,
        );
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制孤儿进程审计报告 (Markdown) 到剪贴板",
                    "Copied orphan process audit report (Markdown) to clipboard",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                format!(
                    "{}{e}",
                    pick_for(loc, "复制审计报告失败：", "Failed to copy audit report: ")
                ),
                cx,
            ),
        }
    }

    fn export_orphans_json_action(&mut self, cx: &mut Context<Self>) {
        let orphans = self.runtime.snapshot.orphans.clone();
        let filter = current_kind_filter();
        let loc = current_locale();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_orphans_audit_json_to_downloads(&orphans, filter, loc) })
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
                                "导出孤儿进程审计 JSON",
                                "Exported Orphan Process Audit JSON",
                            )
                            .into(),
                            disp.clone(),
                            None,
                        );
                        view.set_toast(
                            format!(
                                "{}{disp}",
                                pick_for(loc, "已导出孤儿审计至 ", "Exported orphan audit to ")
                            ),
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(
                        format!(
                            "{}{e}",
                            pick_for(loc, "导出孤儿审计失败：", "Failed to export orphan audit: ")
                        ),
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    fn execute_batch_kill_uninstalled_orphans(&mut self, cx: &mut Context<Self>) {
        if ORPHANS_TOOLBAR_STATE.with(|s| s.borrow().batch_running) {
            return;
        }
        let targets: Vec<(u32, u64, String, String, u64)> =
            collect_safe_batch_orphan_targets(&self.runtime.snapshot.orphans)
                .into_iter()
                .map(|o| {
                    (
                        o.pid,
                        o.start_tvsec,
                        o.exe_path.clone(),
                        o.name.clone(),
                        o.footprint_bytes,
                    )
                })
                .collect();
        if targets.is_empty() {
            set_batch_confirm_armed(false);
            cx.notify();
            return;
        }

        set_batch_running(true);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { run_batch_kill_targets(targets) })
                .await;

            let _ = this.update(cx, |view, cx| {
                set_batch_running(false);
                let loc = current_locale();
                if outcome.killed > 0 {
                    let delta = (outcome.reclaimed_bytes > 0)
                        .then(|| format!("-{}", format_size(outcome.reclaimed_bytes)));
                    view.push_history(
                        HistoryKind::Clean,
                        pick_for(
                            loc,
                            "批量清理孤儿卸载残留进程",
                            "Batch Clean Uninstall Leftover Processes",
                        )
                        .into(),
                        format_batch_kill_toast(&outcome, loc),
                        delta,
                    );
                }
                view.set_toast(format_batch_kill_toast(&outcome, loc), cx);
                view.refresh_runtime_now(false, cx);
            });
        })
        .detach();
    }

    pub(super) fn render_orphans_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let summary = summarize_orphan_processes(&self.runtime.snapshot.orphans);
        let (active_filter, confirm_armed, running) = ORPHANS_TOOLBAR_STATE.with(|s| {
            let st = s.borrow();
            (st.kind_filter, st.batch_confirm_armed, st.batch_running)
        });
        let clean_count = summary.safe_batch_cleanable_count;
        let armed = !running && clean_count > 0 && confirm_armed;
        let chips = [
            OrphanKindFilter::All,
            OrphanKindFilter::UninstalledResidual,
            OrphanKindFilter::BackgroundAgent,
        ];

        div()
            .px(px(12.0))
            .py(px(8.0))
            .border_b_1()
            .border_color(p.border)
            .bg(p.surface_elevated)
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
                    .children(chips.into_iter().enumerate().map(|(i, filter)| {
                        let active = active_filter == filter;
                        div()
                            .id(("orphans-kind-chip", i))
                            .cursor_pointer()
                            .whitespace_nowrap()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(if active { p.accent_soft } else { p.surface })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .hover(|s| {
                                s.bg(if active {
                                    p.accent_soft
                                } else {
                                    p.surface_hover
                                })
                            })
                            .text_size(px(11.0))
                            .text_color(if active { p.accent_text } else { p.text_muted })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                set_kind_filter(filter);
                                cx.notify();
                            }))
                            .child(filter_chip_text(filter, &summary, loc))
                    }))
                    .child(
                        div()
                            .ml(px(4.0))
                            .whitespace_nowrap()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(summary_footprint_text(&summary, loc)),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        toolbar_action_btn(
                            "orphans-copy-report-btn",
                            pick_for(loc, "复制审计", "Copy Report"),
                            p,
                        )
                        .on_click(
                            cx.listener(|this, _, _, cx| this.copy_orphans_markdown_action(cx)),
                        ),
                    )
                    .child(
                        toolbar_action_btn(
                            "orphans-export-json-btn",
                            pick_for(loc, "导出 JSON", "Export JSON"),
                            p,
                        )
                        .on_click(
                            cx.listener(|this, _, _, cx| this.export_orphans_json_action(cx)),
                        ),
                    )
                    .when(!armed, |d| {
                        let enabled = !running && clean_count > 0;
                        let label = if running {
                            pick_for(loc, "清理中…", "Cleaning…").to_string()
                        } else {
                            match loc {
                                Locale::ZhHans => format!("一键清理残留 ({clean_count})"),
                                Locale::En => format!("Clean Leftovers ({clean_count})"),
                            }
                        };
                        d.child(
                            div()
                                .id("orphans-batch-clean-btn")
                                .whitespace_nowrap()
                                .px(px(9.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(if enabled { p.danger_soft } else { p.surface })
                                .border_1()
                                .border_color(if enabled { p.danger } else { p.border })
                                .text_size(px(11.0))
                                .text_color(if enabled { p.danger } else { p.text_subtle })
                                .when(!enabled, |b| b.opacity(0.45))
                                .when(enabled, |b| {
                                    b.cursor_pointer()
                                        .hover(|s| s.bg(p.danger).text_color(rgb(0xffffff)))
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            set_batch_confirm_armed(true);
                                            cx.notify();
                                        }))
                                })
                                .child(label),
                        )
                    })
                    .when(armed, |d| {
                        let confirm_lbl = match loc {
                            Locale::ZhHans => format!("确认终结 {clean_count} 项"),
                            Locale::En => format!("Confirm Kill {clean_count}"),
                        };
                        d.child(
                            div()
                                .id("orphans-batch-confirm-btn")
                                .cursor_pointer()
                                .whitespace_nowrap()
                                .px(px(9.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.danger)
                                .border_1()
                                .border_color(p.danger)
                                .text_size(px(11.0))
                                .text_color(rgb(0xffffff))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.execute_batch_kill_uninstalled_orphans(cx);
                                }))
                                .child(confirm_lbl),
                        )
                        .child(
                            toolbar_action_btn(
                                "orphans-batch-cancel-btn",
                                pick_for(loc, "取消", "Cancel"),
                                p,
                            )
                            .on_click(cx.listener(|_, _, _, cx| {
                                set_batch_confirm_armed(false);
                                cx.notify();
                            })),
                        )
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_state_filter_change_resets_confirm_armed() {
        set_kind_filter(OrphanKindFilter::All);
        set_batch_confirm_armed(true);
        assert!(ORPHANS_TOOLBAR_STATE.with(|s| s.borrow().batch_confirm_armed));
        set_kind_filter(OrphanKindFilter::UninstalledResidual);
        assert_eq!(current_kind_filter(), OrphanKindFilter::UninstalledResidual);
        assert!(!ORPHANS_TOOLBAR_STATE.with(|s| s.borrow().batch_confirm_armed));
        set_kind_filter(OrphanKindFilter::All);
    }

    #[test]
    fn batch_toast_formats_bilingual_summary_and_failure() {
        let ok_out = BatchKillOutcome {
            killed: 3,
            skipped: 1,
            failed: 0,
            reclaimed_bytes: 96 * 1024 * 1024,
            first_err: None,
        };
        assert!(format_batch_kill_toast(&ok_out, Locale::ZhHans).contains("3 项卸载残留"));
        assert!(
            format_batch_kill_toast(&ok_out, Locale::En).contains("Ended 3 leftover processes")
        );

        let err_out = BatchKillOutcome {
            killed: 0,
            skipped: 0,
            failed: 1,
            reclaimed_bytes: 0,
            first_err: Some("permission denied".to_string()),
        };
        assert!(format_batch_kill_toast(&err_out, Locale::En).contains("permission denied"));
    }

    #[test]
    fn run_batch_kill_targets_skips_invalid_entries_safely() {
        let out = run_batch_kill_targets(vec![
            (
                1,
                100,
                "/sbin/launchd".to_string(),
                "launchd".to_string(),
                1024,
            ),
            (
                500,
                0,
                "/tmp/missing".to_string(),
                "ghost".to_string(),
                2048,
            ),
            (501, 100, "   ".to_string(), "empty".to_string(), 4096),
        ]);
        assert_eq!(
            out,
            BatchKillOutcome {
                killed: 0,
                skipped: 3,
                failed: 0,
                reclaimed_bytes: 0,
                first_err: None
            }
        );
    }
}
