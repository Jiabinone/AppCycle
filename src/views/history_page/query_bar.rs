//! 操作历史中心二级组合筛选栏与安全保留裁剪操作条。

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use appcycle_core::history::clear_history;
use appcycle_core::history::query::{
    HistoryFilterOptions, HistoryTimeScope, count_reclaimed_entries, filter_history_entries,
    prune_history_keep_latest,
};
use appcycle_core::{HistoryEntry, HistoryKind};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;

const CONFIRM_WINDOW: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HistoryPruneAction {
    Keep30,
    Keep50,
    ClearAll,
}

static RECLAIMED_ONLY: AtomicBool = AtomicBool::new(false);
static TIME_SCOPE: AtomicU8 = AtomicU8::new(0);
static PRUNE_ARMED: LazyLock<Mutex<Option<(HistoryPruneAction, Instant)>>> =
    LazyLock::new(|| Mutex::new(None));

fn encode_time_scope(scope: HistoryTimeScope) -> u8 {
    match scope {
        HistoryTimeScope::All => 0,
        HistoryTimeScope::Today => 1,
        HistoryTimeScope::YesterdayOrToday => 2,
        HistoryTimeScope::Older => 3,
    }
}

fn decode_time_scope(raw: u8) -> HistoryTimeScope {
    match raw {
        1 => HistoryTimeScope::Today,
        2 => HistoryTimeScope::YesterdayOrToday,
        3 => HistoryTimeScope::Older,
        _ => HistoryTimeScope::All,
    }
}

pub(super) fn current_history_filter_options(kind: Option<HistoryKind>) -> HistoryFilterOptions {
    HistoryFilterOptions {
        kind,
        reclaimed_only: RECLAIMED_ONLY.load(Ordering::Relaxed),
        time_scope: decode_time_scope(TIME_SCOPE.load(Ordering::Relaxed)),
    }
}

pub(super) fn filtered_history_owned(
    entries: &[HistoryEntry],
    kind: Option<HistoryKind>,
) -> Vec<HistoryEntry> {
    let opts = current_history_filter_options(kind);
    filter_history_entries(entries, &opts)
        .into_iter()
        .cloned()
        .collect()
}

fn set_reclaimed_only(enabled: bool) {
    RECLAIMED_ONLY.store(enabled, Ordering::Relaxed);
}

fn set_time_scope(scope: HistoryTimeScope) {
    TIME_SCOPE.store(encode_time_scope(scope), Ordering::Relaxed);
}

fn clear_armed() {
    if let Ok(mut guard) = PRUNE_ARMED.lock() {
        *guard = None;
    }
}

fn is_action_armed_at(action: HistoryPruneAction, now: Instant) -> bool {
    let Ok(mut guard) = PRUNE_ARMED.lock() else {
        return false;
    };
    match *guard {
        Some((armed_action, armed_at)) => {
            if now.saturating_duration_since(armed_at) <= CONFIRM_WINDOW {
                armed_action == action
            } else {
                *guard = None;
                false
            }
        }
        None => false,
    }
}

fn is_action_armed(action: HistoryPruneAction) -> bool {
    is_action_armed_at(action, Instant::now())
}

fn arm_action_at(action: HistoryPruneAction, now: Instant) {
    if let Ok(mut guard) = PRUNE_ARMED.lock() {
        *guard = Some((action, now));
    }
}

fn arm_action_with_notify(action: HistoryPruneAction, cx: &mut Context<AppCycleView>) {
    arm_action_at(action, Instant::now());
    cx.notify();
    let timer = cx
        .background_executor()
        .timer(CONFIRM_WINDOW + Duration::from_millis(50));
    cx.spawn(async move |this, cx| {
        timer.await;
        let _ = is_action_armed(action);
        let _ = this.update(cx, |_, cx| {
            cx.notify();
        });
    })
    .detach();
}

pub(super) fn reset_all_history_filters(view: &mut AppCycleView, cx: &mut Context<AppCycleView>) {
    view.history_filter = None;
    set_reclaimed_only(false);
    set_time_scope(HistoryTimeScope::All);
    clear_armed();
    cx.notify();
}

fn format_prune_error(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("历史记录更新失败：{err}"),
        Locale::En => format!("Failed to update history: {err}"),
    }
}

fn execute_keep_latest(
    view: &mut AppCycleView,
    keep_latest: usize,
    cx: &mut Context<AppCycleView>,
) {
    let loc = current_locale();
    clear_armed();
    match prune_history_keep_latest(&view.history, keep_latest) {
        Ok(plan) => {
            view.history = plan.kept_entries;
            view.history_limited = false;
            view.set_toast(
                match loc {
                    Locale::ZhHans => format!(
                        "已保留最近 {} 条，安全清理 {} 条旧记录",
                        plan.kept_count, plan.pruned_count
                    ),
                    Locale::En => format!(
                        "Kept latest {} entries, pruned {} older entries",
                        plan.kept_count, plan.pruned_count
                    ),
                },
                cx,
            );
        }
        Err(err) => view.set_toast(format_prune_error(loc, &err), cx),
    }
}

pub(super) fn render_clear_history_button(
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let armed = is_action_armed(HistoryPruneAction::ClearAll);
    let label = if armed {
        pick_for(loc, "确认清空？", "Confirm Clear?")
    } else {
        pick_for(loc, "清空记录", "Clear History")
    };
    div()
        .id("clear-history")
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(if armed { p.danger } else { p.surface })
        .border_1()
        .border_color(if armed { p.danger } else { p.border_strong })
        .text_size(px(12.0))
        .font_weight(if armed {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if armed { rgb(0xffffff) } else { p.text_muted })
        .hover(|s| {
            if armed {
                s.bg(p.danger)
            } else {
                s.bg(p.surface_hover)
                    .border_color(p.danger)
                    .text_color(p.danger)
            }
        })
        .on_click(cx.listener(|this, _, _, cx| {
            let loc = current_locale();
            if is_action_armed(HistoryPruneAction::ClearAll) {
                clear_armed();
                match clear_history() {
                    Ok(()) => {
                        this.history.clear();
                        this.history_limited = false;
                        this.set_toast(
                            pick_for(loc, "已清空操作记录", "Activity history cleared"),
                            cx,
                        );
                    }
                    Err(err) => this.set_toast(format_prune_error(loc, &err), cx),
                }
            } else {
                arm_action_with_notify(HistoryPruneAction::ClearAll, cx);
                this.set_toast(
                    pick_for(
                        loc,
                        "5 秒内再次点击「确认清空？」将清空全部操作记录",
                        "Click “Confirm Clear?” again within 5s to clear all history",
                    ),
                    cx,
                );
            }
        }))
        .child(label)
        .into_any_element()
}

fn render_retention_prune_btn(
    id: &'static str,
    action: HistoryPruneAction,
    keep_latest: usize,
    total_len: usize,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let armed = is_action_armed(action);
    let prune_cnt = total_len.saturating_sub(keep_latest);
    let label = if armed {
        match loc {
            Locale::ZhHans => format!("确认留 {keep_latest} 条 (-{prune_cnt})？"),
            Locale::En => format!("Confirm Keep {keep_latest} (-{prune_cnt})?"),
        }
    } else {
        match loc {
            Locale::ZhHans => format!("仅留近 {keep_latest} 条"),
            Locale::En => format!("Keep {keep_latest}"),
        }
    };

    div()
        .id(id)
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(7.0))
        .bg(if armed {
            p.warning_soft
        } else {
            p.surface_elevated
        })
        .border_1()
        .border_color(if armed { p.warning } else { p.border_strong })
        .text_size(px(11.0))
        .font_weight(if armed {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if armed { p.warning } else { p.text_muted })
        .hover(|s| {
            if armed {
                s.bg(p.warning).text_color(rgb(0xffffff))
            } else {
                s.bg(p.surface_hover)
                    .border_color(p.warning)
                    .text_color(p.text)
            }
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            let loc = current_locale();
            if is_action_armed(action) {
                execute_keep_latest(this, keep_latest, cx);
            } else {
                let will_prune = this.history.len().saturating_sub(keep_latest);
                arm_action_with_notify(action, cx);
                this.set_toast(
                    match loc {
                        Locale::ZhHans => format!(
                            "5 秒内再次点击确认：将保留最近 {keep_latest} 条并清理 {will_prune} 条旧记录"
                        ),
                        Locale::En => format!(
                            "Click again within 5s: keep latest {keep_latest} and prune {will_prune} old entries"
                        ),
                    },
                    cx,
                );
            }
        }))
        .child(label)
        .into_any_element()
}

pub(super) fn render_history_secondary_bar(
    view: &AppCycleView,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let loc = current_locale();
    let p = view.p();
    let opts = current_history_filter_options(view.history_filter);
    let reclaimed_count = count_reclaimed_entries(&view.history);
    let total_len = view.history.len();

    let scopes = [
        (HistoryTimeScope::All, pick_for(loc, "全部时间", "All Time")),
        (HistoryTimeScope::Today, pick_for(loc, "今天", "Today")),
        (
            HistoryTimeScope::YesterdayOrToday,
            pick_for(loc, "近两天", "Recent"),
        ),
        (HistoryTimeScope::Older, pick_for(loc, "更早", "Earlier")),
    ];

    let reclaimed_label = match loc {
        Locale::ZhHans => format!("仅看释放空间 ({reclaimed_count})"),
        Locale::En => format!("Reclaimed Only ({reclaimed_count})"),
    };

    div()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(10.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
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
                .children(scopes.into_iter().enumerate().map(|(i, (scope, label))| {
                    let active = opts.time_scope == scope;
                    div()
                        .id(("hist-time-scope", i))
                        .cursor_pointer()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .px(px(9.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(if active {
                            p.accent_soft
                        } else {
                            p.surface_elevated
                        })
                        .border_1()
                        .border_color(if active { p.accent } else { p.border_strong })
                        .text_size(px(11.0))
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if active { p.accent_text } else { p.text_muted })
                        .hover(|s| {
                            s.bg(if active {
                                p.accent_soft
                            } else {
                                p.surface_hover
                            })
                        })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            set_time_scope(scope);
                            cx.notify();
                        }))
                        .child(label)
                }))
                .child(
                    div()
                        .id("hist-reclaimed-only-toggle")
                        .cursor_pointer()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .px(px(9.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(if opts.reclaimed_only {
                            p.success_soft
                        } else {
                            p.surface_elevated
                        })
                        .border_1()
                        .border_color(if opts.reclaimed_only {
                            p.success
                        } else {
                            p.border_strong
                        })
                        .text_size(px(11.0))
                        .font_weight(if opts.reclaimed_only {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if opts.reclaimed_only {
                            p.success
                        } else {
                            p.text_muted
                        })
                        .hover(|s| {
                            if opts.reclaimed_only {
                                s.bg(p.success_soft)
                            } else {
                                s.bg(p.surface_hover)
                                    .border_color(p.success)
                                    .text_color(p.text)
                            }
                        })
                        .on_click(cx.listener(|_, _, _, cx| {
                            let next = !RECLAIMED_ONLY.load(Ordering::Relaxed);
                            set_reclaimed_only(next);
                            cx.notify();
                        }))
                        .child(reclaimed_label),
                )
                .when(opts.has_active_filters(), |d| {
                    d.child(
                        div()
                            .id("hist-reset-filters-btn")
                            .cursor_pointer()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .hover(|s| {
                                s.bg(p.surface_hover)
                                    .border_color(p.accent)
                                    .text_color(p.text)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                reset_all_history_filters(this, cx);
                            }))
                            .child(pick_for(loc, "重置筛选", "Reset")),
                    )
                }),
        )
        .when(total_len > 30, |d| {
            d.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(render_retention_prune_btn(
                        "hist-prune-keep-30",
                        HistoryPruneAction::Keep30,
                        30,
                        total_len,
                        p,
                        loc,
                        cx,
                    ))
                    .when(total_len > 50, |r| {
                        r.child(render_retention_prune_btn(
                            "hist-prune-keep-50",
                            HistoryPruneAction::Keep50,
                            50,
                            total_len,
                            p,
                            loc,
                            cx,
                        ))
                    }),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    static STATE_TEST_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

    #[test]
    fn test_query_bar_atomic_filter_and_two_step_confirm_state() {
        let _guard = STATE_TEST_LOCK.lock().expect("lock query bar state test");
        set_reclaimed_only(false);
        set_time_scope(HistoryTimeScope::All);
        clear_armed();

        assert_eq!(
            current_history_filter_options(None),
            HistoryFilterOptions {
                kind: None,
                reclaimed_only: false,
                time_scope: HistoryTimeScope::All,
            }
        );

        set_reclaimed_only(true);
        set_time_scope(HistoryTimeScope::YesterdayOrToday);
        assert_eq!(
            current_history_filter_options(Some(HistoryKind::Clean)),
            HistoryFilterOptions {
                kind: Some(HistoryKind::Clean),
                reclaimed_only: true,
                time_scope: HistoryTimeScope::YesterdayOrToday,
            }
        );

        let t0 = Instant::now();
        assert!(!is_action_armed_at(HistoryPruneAction::Keep30, t0));
        arm_action_at(HistoryPruneAction::Keep30, t0);
        assert!(is_action_armed_at(
            HistoryPruneAction::Keep30,
            t0 + Duration::from_secs(2)
        ));
        assert!(!is_action_armed_at(
            HistoryPruneAction::Keep50,
            t0 + Duration::from_secs(2)
        ));
        assert!(!is_action_armed_at(
            HistoryPruneAction::Keep30,
            t0 + Duration::from_secs(6)
        ));

        set_reclaimed_only(false);
        set_time_scope(HistoryTimeScope::All);
        clear_armed();
    }
}
