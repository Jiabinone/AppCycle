//! 「运行监控」休眠拦截雷达子页：实时态势横幅、类别筛选、安全终止非受保护进程与 Markdown 报告复制。

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::proc_ffi::query_pid_live_identity;
use appcycle_core::runtime::sleep_blockers::{
    SleepBlockerCategory, SleepBlockerFilter, SleepBlockerItem, SleepBlockersSnapshot,
    filter_sleep_blockers, format_sleep_blockers_markdown, is_sleep_blocker_protected,
    scan_sleep_blockers,
};
use appcycle_core::runtime::terminate_single_process;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

#[derive(Clone, Default)]
struct SleepBlockersUiState {
    snapshot: SleepBlockersSnapshot,
    filter: SleepBlockerFilter,
    has_scanned: bool,
    loading: bool,
    error: Option<String>,
    busy_pid: Option<u32>,
}

static SLEEP_BLOCKERS_UI: OnceLock<Mutex<SleepBlockersUiState>> = OnceLock::new();

fn lock_state() -> std::sync::MutexGuard<'static, SleepBlockersUiState> {
    SLEEP_BLOCKERS_UI
        .get_or_init(|| Mutex::new(SleepBlockersUiState::default()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn format_tab_label(loc: Locale, has_scanned: bool, active_count: usize) -> String {
    if has_scanned && active_count > 0 {
        match loc {
            Locale::ZhHans => format!("休眠拦截 ({})", active_count),
            Locale::En => format!("Sleep Blockers ({})", active_count),
        }
    } else {
        pick_for(loc, "休眠拦截", "Sleep Blockers").to_string()
    }
}

pub(super) fn tab_label(loc: Locale) -> String {
    let st = lock_state();
    format_tab_label(loc, st.has_scanned, st.snapshot.items.len())
}

pub(super) fn is_sleep_blockers_loading() -> bool {
    lock_state().loading
}

fn filter_count(items: &[SleepBlockerItem], filter: SleepBlockerFilter) -> usize {
    items.iter().filter(|item| filter.matches(item)).count()
}

fn format_item_meta(item: &SleepBlockerItem, loc: Locale) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(cpid) = item.created_for_pid {
        parts.push(match loc {
            Locale::ZhHans => format!("代持 PID {}", cpid),
            Locale::En => format!("Created for PID: {}", cpid),
        });
    }
    if let Some(ref det) = item.details {
        parts.push(format!("{}{det}", pick_for(loc, "详情：", "Details: ")));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn category_badge_colors(cat: SleepBlockerCategory, p: Palette) -> (gpui::Rgba, gpui::Rgba) {
    match cat {
        SleepBlockerCategory::SystemSleep => (p.danger_soft, p.danger),
        SleepBlockerCategory::DisplaySleep => (p.warning_soft, p.warning),
        SleepBlockerCategory::DiskOrNetwork => (p.accent_soft, p.accent_text),
        SleepBlockerCategory::BackgroundTask | SleepBlockerCategory::Other => {
            (p.surface_elevated, p.text_muted)
        }
    }
}

fn format_blocker_banner_text(snap: &SleepBlockersSnapshot, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "检测到活跃休眠拦截：系统休眠 {} · 空闲休眠 {} · 阻止息屏 {}（共 {} 条断言）",
            snap.prevent_system_sleep_count,
            snap.prevent_user_idle_system_sleep_count,
            snap.prevent_user_idle_display_sleep_count,
            snap.items.len()
        ),
        Locale::En => format!(
            "Active sleep blockers: SystemSleep {} · IdleSystem {} · DisplaySleep {} ({} {})",
            snap.prevent_system_sleep_count,
            snap.prevent_user_idle_system_sleep_count,
            snap.prevent_user_idle_display_sleep_count,
            snap.items.len(),
            if snap.items.len() == 1 {
                "assertion"
            } else {
                "assertions"
            }
        ),
    }
}

impl AppCycleView {
    pub(super) fn ensure_sleep_blockers_loaded(&mut self, cx: &mut Context<Self>) {
        let should_scan = {
            let st = lock_state();
            !st.has_scanned && !st.loading
        };
        if should_scan {
            self.trigger_refresh_sleep_blockers(cx);
        }
    }

    pub(crate) fn trigger_refresh_sleep_blockers(&mut self, cx: &mut Context<Self>) {
        {
            let mut st = lock_state();
            if st.loading {
                return;
            }
            st.loading = true;
            st.error = None;
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { scan_sleep_blockers() })
                .await;

            let _ = this.update(cx, |_view, cx| {
                {
                    let mut st = lock_state();
                    st.loading = false;
                    st.has_scanned = true;
                    match res {
                        Ok(snap) => {
                            st.snapshot = snap;
                            st.error = None;
                        }
                        Err(err) => {
                            st.error = Some(err);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn action_copy_sleep_blockers_report(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let snap = lock_state().snapshot.clone();
        let md = format_sleep_blockers_markdown(&snap, loc);
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制休眠拦截审计报告 (Markdown) 到剪贴板",
                    "Copied sleep blockers report (Markdown) to clipboard",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制休眠拦截报告失败：{}", e),
                    Locale::En => format!("Failed to copy sleep blockers report: {}", e),
                },
                cx,
            ),
        }
    }

    fn action_quit_sleep_blocker(
        &mut self,
        pid: u32,
        proc_name: String,
        assertion_type: String,
        cx: &mut Context<Self>,
    ) {
        {
            let mut st = lock_state();
            if st.busy_pid.is_some() {
                return;
            }
            st.busy_pid = Some(pid);
        }
        cx.notify();

        let loc = current_locale();
        cx.spawn(async move |this, cx| {
            let a_type = assertion_type.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some((start_tvsec, live_exe, live_name)) = query_pid_live_identity(pid)
                    else {
                        return Err(pick_for(
                            loc,
                            "目标进程已退出或不存在，正在刷新断言列表",
                            "Target process already exited; refreshing list",
                        )
                        .to_string());
                    };
                    if is_sleep_blocker_protected(pid, &proc_name, &live_exe)
                        || is_sleep_blocker_protected(pid, &live_name, &live_exe)
                    {
                        return Err(pick_for(
                            loc,
                            "该进程属于受保护系统核心进程，已安全拒绝终止",
                            "Target process is system-protected; termination blocked",
                        )
                        .to_string());
                    }
                    terminate_single_process(pid, Some(start_tvsec), &live_exe, &live_name, false)?;
                    std::thread::sleep(Duration::from_millis(250));
                    Ok::<String, String>(live_name)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                {
                    let mut st = lock_state();
                    if st.busy_pid == Some(pid) {
                        st.busy_pid = None;
                    }
                }
                let cur_loc = current_locale();
                match res {
                    Ok(live_name) => {
                        view.push_history(
                            HistoryKind::Clean,
                            match cur_loc {
                                Locale::ZhHans => format!("终止休眠拦截进程：{}", live_name),
                                Locale::En => format!("Terminated Sleep Blocker: {}", live_name),
                            },
                            match cur_loc {
                                Locale::ZhHans => format!("PID {} · {}", pid, a_type),
                                Locale::En => format!("PID {} · {}", pid, a_type),
                            },
                            None,
                        );
                        view.set_toast(
                            match cur_loc {
                                Locale::ZhHans => {
                                    format!("已发送退出信号至 {} (PID {})", live_name, pid)
                                }
                                Locale::En => {
                                    format!("Sent quit signal to {} (PID {})", live_name, pid)
                                }
                            },
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
                view.trigger_refresh_sleep_blockers(cx);
            });
        })
        .detach();
    }

    fn render_sleep_blockers_banner(
        &self,
        st: &SleepBlockersUiState,
        loc: Locale,
        p: Palette,
    ) -> AnyElement {
        if let Some(ref err) = st.error {
            return div()
                .px(px(14.0))
                .py(px(9.0))
                .border_b_1()
                .border_color(p.border)
                .bg(p.danger_soft)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.danger)
                .child(err.clone())
                .into_any_element();
        }

        if !st.has_scanned && st.loading {
            return div()
                .px(px(14.0))
                .py(px(9.0))
                .border_b_1()
                .border_color(p.border)
                .bg(p.surface_elevated)
                .text_size(px(11.0))
                .text_color(p.text_muted)
                .child(pick_for(
                    loc,
                    "正在调用 pmset 扫描电源断言…",
                    "Scanning power assertions via pmset…",
                ))
                .into_any_element();
        }

        let snap = &st.snapshot;
        if snap.system_sleep_blocked || snap.display_sleep_blocked {
            let (bg, fg) = if snap.prevent_system_sleep_count > 0 {
                (p.danger_soft, p.danger)
            } else {
                (p.warning_soft, p.warning)
            };
            div()
                .px(px(14.0))
                .py(px(9.0))
                .border_b_1()
                .border_color(p.border)
                .bg(bg)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .child(format_blocker_banner_text(snap, loc))
                .into_any_element()
        } else {
            div()
                .px(px(14.0))
                .py(px(9.0))
                .border_b_1()
                .border_color(p.border)
                .bg(p.success_soft)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.success)
                .child(pick_for(
                    loc,
                    "当前无活跃休眠拦截，Mac 可正常进入休眠",
                    "No active sleep blockers; Mac can sleep normally",
                ))
                .into_any_element()
        }
    }

    fn render_sleep_blockers_toolbar(
        &self,
        st: &SleepBlockersUiState,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filters = [
            SleepBlockerFilter::All,
            SleepBlockerFilter::SystemSleep,
            SleepBlockerFilter::DisplaySleep,
            SleepBlockerFilter::Actionable,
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
                    .children(filters.into_iter().enumerate().map(|(i, f)| {
                        let active = st.filter == f;
                        let count = filter_count(&st.snapshot.items, f);
                        div()
                            .id(("sleep-blocker-filter", i))
                            .cursor_pointer()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(if active { p.accent_soft } else { p.surface })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .hover(|s| s.bg(p.surface_hover))
                            .text_size(px(11.0))
                            .text_color(if active { p.accent_text } else { p.text_muted })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                lock_state().filter = f;
                                cx.notify();
                            }))
                            .child(format!("{} ({})", f.label_for(loc), count))
                    })),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("sleep-blockers-refresh-btn")
                            .cursor_pointer()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(if st.loading { p.accent_soft } else { p.surface })
                            .border_1()
                            .border_color(if st.loading {
                                p.accent
                            } else {
                                p.border_strong
                            })
                            .hover(|s| s.bg(p.surface_hover))
                            .text_size(px(11.0))
                            .text_color(if st.loading {
                                p.accent_text
                            } else {
                                p.text_muted
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_refresh_sleep_blockers(cx);
                            }))
                            .child(if st.loading {
                                pick_for(loc, "刷新中…", "Refreshing…")
                            } else {
                                pick_for(loc, "↻ 刷新", "↻ Refresh")
                            }),
                    )
                    .child(
                        div()
                            .id("sleep-blockers-copy-report-btn")
                            .cursor_pointer()
                            .flex_shrink_0()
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
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.action_copy_sleep_blockers_report(cx);
                            }))
                            .child(pick_for(loc, "复制报告", "Copy Report")),
                    ),
            )
            .into_any_element()
    }

    fn render_sleep_blocker_row(
        &self,
        idx: usize,
        item: &SleepBlockerItem,
        busy_pid: Option<u32>,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (cat_bg, cat_fg) = category_badge_colors(item.category, p);
        let reason = if item.reason.trim().is_empty() {
            pick_for(loc, "未提供具体原因", "No reason specified").to_string()
        } else {
            item.reason.clone()
        };
        let meta = format_item_meta(item, loc);
        let pid = item.pid;
        let is_busy = busy_pid == Some(pid);
        let proc_name = item.process_name.clone();
        let a_type = item.assertion_type.clone();

        div()
            .p(px(11.0))
            .rounded(px(9.0))
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .child(item.process_name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .child(format!("PID {}", pid)),
                            )
                            .child(badge(item.category.label_for(loc), cat_bg, cat_fg))
                            .child(badge(
                                item.duration_label.clone(),
                                p.surface_elevated,
                                p.text_muted,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(format!("{} · {}", item.assertion_type, reason)),
                    )
                    .when_some(meta, |d, line| {
                        d.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(line),
                        )
                    }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(if item.protected {
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(pick_for(loc, "系统受保护", "Protected"))
                            .into_any_element()
                    } else {
                        div()
                            .id(("sleep-blocker-quit", idx))
                            .cursor_pointer()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(if is_busy { p.accent_soft } else { p.surface })
                            .border_1()
                            .border_color(if is_busy { p.accent } else { p.border_strong })
                            .hover(|s| {
                                s.bg(p.danger_soft)
                                    .border_color(p.danger)
                                    .text_color(p.danger)
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_busy { p.accent_text } else { p.text })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if is_busy {
                                    return;
                                }
                                this.action_quit_sleep_blocker(
                                    pid,
                                    proc_name.clone(),
                                    a_type.clone(),
                                    cx,
                                );
                            }))
                            .child(if is_busy {
                                pick_for(loc, "结束中…", "Quitting…")
                            } else {
                                pick_for(loc, "结束", "Quit")
                            })
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }

    pub(crate) fn render_runtime_sleep_blockers_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let st = lock_state().clone();
        let query = self.runtime.search.query.trim().trim_start_matches(':');
        let list = filter_sleep_blockers(&st.snapshot.items, st.filter, query);
        let all_empty = st.snapshot.items.is_empty();

        card(p)
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(self.render_sleep_blockers_toolbar(&st, loc, p, cx))
            .child(self.render_sleep_blockers_banner(&st, loc, p))
            .child(
                div()
                    .id("runtime-sleep-blockers-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .when(list.is_empty(), |d| {
                        d.child(
                            div()
                                .py(px(44.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if all_empty && st.has_scanned {
                                            p.success
                                        } else {
                                            p.text_subtle
                                        })
                                        .child(if !st.has_scanned && st.loading {
                                            pick_for(
                                                loc,
                                                "正在扫描电源断言…",
                                                "Scanning power assertions…",
                                            )
                                        } else if all_empty {
                                            pick_for(
                                                loc,
                                                "未检测到休眠拦截断言",
                                                "No sleep-blocking assertions detected",
                                            )
                                        } else {
                                            pick_for(
                                                loc,
                                                "没有匹配的休眠断言",
                                                "No matching sleep assertions",
                                            )
                                        }),
                                )
                                .when(all_empty && st.has_scanned && st.error.is_none(), |d| {
                                    d.child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(pick_for(
                                                loc,
                                                "当前没有进程持有阻止休眠或亮屏的 pmset 断言",
                                                "No processes currently hold pmset sleep or display assertions",
                                            )),
                                    )
                                }),
                        )
                    })
                    .children(list.into_iter().enumerate().map(|(idx, item)| {
                        self.render_sleep_blocker_row(idx, item, st.busy_pid, loc, p, cx)
                    })),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_blockers_tab_label_shows_badge_only_when_scanned_and_non_empty() {
        assert_eq!(format_tab_label(Locale::ZhHans, false, 3), "休眠拦截");
        assert_eq!(format_tab_label(Locale::En, false, 3), "Sleep Blockers");
        assert_eq!(format_tab_label(Locale::ZhHans, true, 0), "休眠拦截");
        assert_eq!(format_tab_label(Locale::En, true, 0), "Sleep Blockers");
        assert_eq!(format_tab_label(Locale::ZhHans, true, 4), "休眠拦截 (4)");
        assert_eq!(format_tab_label(Locale::En, true, 4), "Sleep Blockers (4)");
    }

    #[test]
    fn sleep_blockers_meta_and_banner_formatting_works_in_both_locales() {
        let item = SleepBlockerItem {
            pid: 87531,
            process_name: "caffeinate".into(),
            assertion_type: "PreventUserIdleSystemSleep".into(),
            category: SleepBlockerCategory::SystemSleep,
            reason: "caffeinate command-line tool".into(),
            duration_secs: 3600,
            duration_label: "01:00:00".into(),
            details: Some("caffeinate asserting".into()),
            created_for_pid: Some(87528),
            protected: false,
        };
        let meta_zh = format_item_meta(&item, Locale::ZhHans).unwrap();
        assert!(meta_zh.contains("代持 PID 87528"));
        assert!(meta_zh.contains("详情：caffeinate asserting"));

        let meta_en = format_item_meta(&item, Locale::En).unwrap();
        assert!(meta_en.contains("Created for PID: 87528"));
        assert!(meta_en.contains("Details: caffeinate asserting"));

        let snap = SleepBlockersSnapshot {
            system_sleep_blocked: true,
            display_sleep_blocked: false,
            prevent_system_sleep_count: 1,
            prevent_user_idle_system_sleep_count: 2,
            prevent_user_idle_display_sleep_count: 0,
            items: vec![item],
        };
        let banner_en = format_blocker_banner_text(&snap, Locale::En);
        assert!(banner_en.contains("SystemSleep 1"));
        assert!(banner_en.contains("1 assertion)"));
        assert!(format_blocker_banner_text(&snap, Locale::ZhHans).contains("阻止息屏"));
    }
}
