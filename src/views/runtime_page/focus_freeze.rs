//! 运行监控「一键减负批量冻结」工具栏操作与子进程命令行/工作目录内联检视器。

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::runtime::{
    AppFamilyUsage, ProcessInspectDetail, format_process_inspect_markdown, freeze_app_family,
    inspect_process_detail, select_heavy_freeze_candidates,
};
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::runtime_actions::RuntimeSubTab;

mod open_files_panel;

const HEAVY_FREEZE_MIN_BYTES: u64 = 300 * 1024 * 1024;
const HEAVY_FREEZE_MAX_COUNT: usize = 5;

static INSPECT_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
enum ProcessInspectLoad {
    Loading,
    Loaded(ProcessInspectDetail),
    Error(String),
}

#[derive(Clone)]
struct ProcessInspectState {
    pid: u32,
    seq: u64,
    load: ProcessInspectLoad,
}

thread_local! {
    static INSPECTED_PROC: RefCell<Option<ProcessInspectState>> = const { RefCell::new(None) };
}

pub(crate) fn is_process_inspected(pid: u32) -> bool {
    INSPECTED_PROC.with(|cell| cell.borrow().as_ref().is_some_and(|st| st.pid == pid))
}

fn clear_inspected_process() {
    INSPECTED_PROC.with(|cell| {
        *cell.borrow_mut() = None;
    });
    open_files_panel::clear_open_files_state();
}

fn format_focus_freeze_label(count: usize, total_bytes: u64, loc: Locale) -> String {
    if count > 0 {
        let size_txt = format_size(total_bytes);
        match loc {
            Locale::ZhHans => format!("❄ 一键减负 ({} · {})", count, size_txt),
            Locale::En => format!("❄ Freeze Heavy ({} · {})", count, size_txt),
        }
    } else {
        pick_for(loc, "❄ 一键减负 · 暂无大户", "❄ Freeze Heavy · None").to_string()
    }
}

impl AppCycleView {
    pub(crate) fn render_focus_freeze_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let plan = select_heavy_freeze_candidates(
            &self.runtime.snapshot,
            HEAVY_FREEZE_MIN_BYTES,
            HEAVY_FREEZE_MAX_COUNT,
        );
        let has_candidates = !plan.candidates.is_empty();
        let label =
            format_focus_freeze_label(plan.candidates.len(), plan.total_footprint_bytes, loc);

        let btn = div()
            .id("runtime-focus-freeze-btn")
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(8.0))
            .border_1()
            .text_size(px(12.0));

        if has_candidates {
            btn.cursor_pointer()
                .bg(p.accent_soft)
                .border_color(p.accent)
                .hover(|s| s.bg(p.surface_hover))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.accent_text)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.action_freeze_heavy_families(cx);
                }))
                .child(label)
                .into_any_element()
        } else {
            btn.bg(p.surface)
                .border_color(p.border)
                .text_color(p.text_subtle)
                .child(label)
                .into_any_element()
        }
    }

    pub(crate) fn action_freeze_heavy_families(&mut self, cx: &mut Context<Self>) {
        let plan = select_heavy_freeze_candidates(
            &self.runtime.snapshot,
            HEAVY_FREEZE_MIN_BYTES,
            HEAVY_FREEZE_MAX_COUNT,
        );
        if plan.candidates.is_empty() {
            return;
        }
        let targets: Vec<AppFamilyUsage> = plan
            .candidates
            .iter()
            .filter_map(|cand| {
                self.runtime
                    .snapshot
                    .families
                    .iter()
                    .find(|f| f.family_key == cand.family_key)
                    .cloned()
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let need_ports = self.runtime.tab == RuntimeSubTab::Ports;

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let mut frozen_names: Vec<String> = Vec::new();
                    let mut frozen_bytes: u64 = 0;
                    let mut frozen_procs: usize = 0;
                    let mut first_err: Option<String> = None;

                    for fam in targets {
                        match freeze_app_family(&fam) {
                            Ok(cnt) => {
                                frozen_names.push(fam.display_name);
                                frozen_bytes =
                                    frozen_bytes.saturating_add(fam.total_footprint_bytes);
                                frozen_procs = frozen_procs.saturating_add(cnt);
                            }
                            Err(err) if first_err.is_none() => first_err = Some(err),
                            Err(_) => {}
                        }
                    }
                    (frozen_names, frozen_bytes, frozen_procs, first_err)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                let (frozen_names, frozen_bytes, frozen_procs, first_err) = outcome;
                if !frozen_names.is_empty() {
                    let fam_cnt = frozen_names.len();
                    let size_txt = format_size(frozen_bytes);
                    let names_joined = frozen_names.join(", ");
                    let title = match loc {
                        Locale::ZhHans => format!("运行监控一键减负：冻结 {} 个高负载应用", fam_cnt),
                        Locale::En => format!("Focus Freeze: suspended {} heavy apps", fam_cnt),
                    };
                    let detail = match loc {
                        Locale::ZhHans => format!("{}（共 {} 个进程）", names_joined, frozen_procs),
                        Locale::En => format!("{} ({} processes)", names_joined, frozen_procs),
                    };
                    view.push_history(HistoryKind::Config, title, detail, Some(size_txt.clone()));

                    let toast = match loc {
                        Locale::ZhHans => format!(
                            "已安全冻结 {} 个大内存家族（{}），可随时在上方「恢复全部冻结」一键解冻",
                            fam_cnt, size_txt
                        ),
                        Locale::En => format!(
                            "Safely froze {} heavy app families ({}). Click \"Resume All\" above anytime to restore.",
                            fam_cnt, size_txt
                        ),
                    };
                    view.set_toast(toast, cx);
                    view.refresh_runtime_now(need_ports, cx);
                } else if let Some(err) = first_err {
                    view.set_toast(err, cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_inspect_process_pid(
        &mut self,
        pid: u32,
        exe_path: String,
        cx: &mut Context<Self>,
    ) {
        if is_process_inspected(pid) {
            clear_inspected_process();
            cx.notify();
            return;
        }
        let seq = INSPECT_SEQ.fetch_add(1, Ordering::Relaxed);
        open_files_panel::clear_open_files_state();
        INSPECTED_PROC.with(|cell| {
            *cell.borrow_mut() = Some(ProcessInspectState {
                pid,
                seq,
                load: ProcessInspectLoad::Loading,
            });
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { inspect_process_detail(pid, &exe_path) })
                .await;
            let _ = this.update(cx, |_, cx| {
                let updated = INSPECTED_PROC.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(st) = guard.as_mut() else {
                        return false;
                    };
                    if st.pid != pid || st.seq != seq {
                        return false;
                    }
                    st.load = match res {
                        Ok(detail) => ProcessInspectLoad::Loaded(detail),
                        Err(err) => ProcessInspectLoad::Error(err),
                    };
                    true
                });
                if updated {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_inline_process_inspector(
        &self,
        pid: u32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.render_process_inspector_inner(pid, true, cx)
    }

    pub(crate) fn render_process_inspector_drawer(
        &self,
        pid: u32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.render_process_inspector_inner(pid, false, cx)
    }

    fn render_process_inspector_inner(
        &self,
        pid: u32,
        indented: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = INSPECTED_PROC.with(|cell| {
            cell.borrow()
                .as_ref()
                .filter(|st| st.pid == pid)
                .map(|st| st.load.clone())
        })?;

        let loc = current_locale();
        let p = self.p();
        let pid_id = pid as usize;
        let left_margin = if indented { px(16.0) } else { px(0.0) };

        match state {
            ProcessInspectLoad::Loading => Some(
                div()
                    .ml(left_margin)
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text_subtle)
                    .child(pick_for(
                        loc,
                        "正在读取进程命令行与工作目录…",
                        "Loading process command line and working directory…",
                    ))
                    .into_any_element(),
            ),
            ProcessInspectLoad::Error(err) => Some(
                div()
                    .ml(left_margin)
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(div().text_size(px(11.0)).text_color(p.danger).child(err))
                    .child(
                        div()
                            .id(("rt-insp-err-close", pid_id))
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(10.0))
                            .text_color(p.text_subtle)
                            .on_click(cx.listener(|_, _, _, cx| {
                                clear_inspected_process();
                                cx.notify();
                            }))
                            .child(pick_for(loc, "收起", "Close")),
                    )
                    .into_any_element(),
            ),
            ProcessInspectLoad::Loaded(detail) => {
                let cwd_display = if detail.cwd.trim().is_empty() {
                    pick_for(loc, "（根目录或无权限读取）", "(root or unavailable)").to_string()
                } else {
                    detail.cwd.clone()
                };
                let meta_line = match loc {
                    Locale::ZhHans => format!(
                        "PID {} · PPID {} · 用户 {} · 运行 {}",
                        detail.pid, detail.ppid, detail.user, detail.elapsed
                    ),
                    Locale::En => format!(
                        "PID {} · PPID {} · User {} · Elapsed {}",
                        detail.pid, detail.ppid, detail.user, detail.elapsed
                    ),
                };
                let cmd_for_copy = detail.command_line.clone();
                let detail_for_md = detail.clone();
                let proc_name = open_files_panel::derive_proc_name(
                    &detail.exe_path,
                    &detail.command_line,
                    detail.pid,
                );

                Some(
                    div()
                        .ml(left_margin)
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border_strong)
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .min_w(px(0.0))
                                        .text_size(px(10.5))
                                        .text_color(p.text_muted)
                                        .child(meta_line),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .id(("rt-insp-copy-cmd", pid_id))
                                                .cursor_pointer()
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(4.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border)
                                                .hover(|s| s.bg(p.surface_hover))
                                                .text_size(px(10.0))
                                                .text_color(p.text_muted)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let cur = current_locale();
                                                    match copy_text_to_clipboard(&cmd_for_copy) {
                                                        Ok(()) => this.set_toast(
                                                            pick_for(
                                                                cur,
                                                                "已复制进程完整命令行",
                                                                "Copied full command line",
                                                            ),
                                                            cx,
                                                        ),
                                                        Err(e) => this.set_toast(e, cx),
                                                    }
                                                }))
                                                .child(pick_for(loc, "复制命令", "Copy Cmd")),
                                        )
                                        .child(
                                            div()
                                                .id(("rt-insp-copy-md", pid_id))
                                                .cursor_pointer()
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(4.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border)
                                                .hover(|s| s.bg(p.surface_hover))
                                                .text_size(px(10.0))
                                                .text_color(p.text_muted)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let cur = current_locale();
                                                    let md = format_process_inspect_markdown(
                                                        &detail_for_md,
                                                        cur,
                                                    );
                                                    match copy_text_to_clipboard(&md) {
                                                        Ok(()) => this.set_toast(
                                                            pick_for(
                                                                cur,
                                                                "已复制进程详情 (Markdown)",
                                                                "Copied process details (Markdown)",
                                                            ),
                                                            cx,
                                                        ),
                                                        Err(e) => this.set_toast(e, cx),
                                                    }
                                                }))
                                                .child(pick_for(loc, "复制详情", "Copy MD")),
                                        )
                                        .child(
                                            div()
                                                .id(("rt-insp-close", pid_id))
                                                .cursor_pointer()
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(4.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border)
                                                .hover(|s| s.bg(p.surface_hover))
                                                .text_size(px(10.0))
                                                .text_color(p.text_subtle)
                                                .on_click(cx.listener(|_, _, _, cx| {
                                                    clear_inspected_process();
                                                    cx.notify();
                                                }))
                                                .child(pick_for(loc, "收起", "Close")),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(6.0))
                                .text_size(px(10.5))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(p.text_subtle)
                                        .child(pick_for(loc, "工作目录:", "CWD:")),
                                )
                                .child(
                                    div()
                                        .min_w(px(0.0))
                                        .font_family("Menlo")
                                        .text_color(p.text_muted)
                                        .child(cwd_display),
                                ),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(4.0))
                                .bg(p.bg)
                                .border_1()
                                .border_color(p.border)
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .font_family("Menlo")
                                .text_size(px(10.5))
                                .text_color(p.text)
                                .child(detail.command_line),
                        )
                        .child(self.render_open_files_section(detail.pid, proc_name, cx))
                        .into_any_element(),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_freeze_label_handles_empty_and_populated_bilingual() {
        let empty_zh = format_focus_freeze_label(0, 0, Locale::ZhHans);
        let empty_en = format_focus_freeze_label(0, 0, Locale::En);
        assert!(empty_zh.contains("一键减负"));
        assert!(empty_en.contains("Freeze Heavy"));

        let pop_zh = format_focus_freeze_label(3, 2 * 1024 * 1024 * 1024, Locale::ZhHans);
        let pop_en = format_focus_freeze_label(3, 2 * 1024 * 1024 * 1024, Locale::En);
        assert!(pop_zh.contains("3 ·"));
        assert!(pop_en.contains("3 ·"));
    }

    #[test]
    fn inspected_process_thread_local_toggles_and_clears() {
        clear_inspected_process();
        assert!(!is_process_inspected(42));
        INSPECTED_PROC.with(|cell| {
            *cell.borrow_mut() = Some(ProcessInspectState {
                pid: 42,
                seq: 1,
                load: ProcessInspectLoad::Loading,
            });
        });
        assert!(is_process_inspected(42));
        assert!(!is_process_inspected(43));
        clear_inspected_process();
        assert!(!is_process_inspected(42));
    }
}
