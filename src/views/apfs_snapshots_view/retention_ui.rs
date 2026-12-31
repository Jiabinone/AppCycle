use std::sync::{Mutex, OnceLock};

use appcycle_core::apfs_snapshots::retention::{
    ApfsBatchPruneResult, ApfsRetentionPolicy, current_local_epoch_secs,
    format_retention_plan_summary, plan_apfs_retention, prune_apfs_snapshots_by_tokens,
};
use appcycle_core::apfs_snapshots::{ApfsSnapshot, list_local_apfs_snapshots};
use appcycle_core::fs_utils::root_volume_space;
use appcycle_core::{HistoryKind, Locale};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

#[derive(Clone, Copy, Debug, Default)]
struct RetentionUiState {
    policy: ApfsRetentionPolicy,
    confirming: bool,
}

static RETENTION_UI_STATE: OnceLock<Mutex<RetentionUiState>> = OnceLock::new();

fn with_retention_state<R>(f: impl FnOnce(&mut RetentionUiState) -> R) -> R {
    let cell = RETENTION_UI_STATE.get_or_init(|| Mutex::new(RetentionUiState::default()));
    let mut guard = match cell.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

const RETENTION_PRESETS: [(ApfsRetentionPolicy, &str, &str); 3] = [
    (
        ApfsRetentionPolicy::KeepLatest(3),
        "保留最近 3 份",
        "Keep Latest 3",
    ),
    (
        ApfsRetentionPolicy::KeepLatest(7),
        "保留最近 7 份",
        "Keep Latest 7",
    ),
    (
        ApfsRetentionPolicy::KeepWithinHours(24),
        "仅保留 24 小时内",
        "Keep Last 24h",
    ),
];

fn prune_button_label(loc: Locale, delete_count: usize) -> String {
    if delete_count == 0 {
        return pick_for(loc, "已符合策略", "Compliant").to_string();
    }
    match loc {
        Locale::ZhHans => format!("批量裁剪 ({delete_count})"),
        Locale::En => format!("Prune Old ({delete_count})"),
    }
}

fn confirm_prompt_text(loc: Locale, delete_count: usize, keep_count: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "确认删除 {delete_count} 份旧快照，保留最新 {keep_count} 份？（不影响外部备份盘）"
        ),
        Locale::En => format!(
            "Delete {delete_count} old snapshot(s) and keep latest {keep_count}? (External backups unaffected)"
        ),
    }
}

fn format_prune_toast(loc: Locale, res: &ApfsBatchPruneResult, keep_count: usize) -> String {
    if res.failed.is_empty() {
        return match loc {
            Locale::ZhHans => {
                format!(
                    "已批量裁剪 {} 份旧快照（保留最新 {keep_count} 份）",
                    res.deleted
                )
            }
            Locale::En => {
                format!("Pruned {} old snapshot(s) (kept {keep_count})", res.deleted)
            }
        };
    }
    let first_err = res
        .failed
        .first()
        .map(|(_, err)| err.as_str())
        .unwrap_or("");
    if res.deleted == 0 {
        return match loc {
            Locale::ZhHans => format!("批量裁剪失败（{} 份）：{first_err}", res.failed.len()),
            Locale::En => format!("Batch prune failed ({}): {first_err}", res.failed.len()),
        };
    }
    match loc {
        Locale::ZhHans => format!(
            "已清理 {} 份旧快照，{} 份失败（{first_err}）",
            res.deleted,
            res.failed.len()
        ),
        Locale::En => format!(
            "Pruned {} snapshot(s), {} failed ({first_err})",
            res.deleted,
            res.failed.len()
        ),
    }
}

fn format_prune_history(
    loc: Locale,
    res: &ApfsBatchPruneResult,
    keep_count: usize,
) -> (String, String, String) {
    let title = pick_for(
        loc,
        "按保留策略批量裁剪 APFS 快照",
        "Batch pruned APFS snapshots by policy",
    )
    .to_string();
    let detail = if res.failed.is_empty() {
        match loc {
            Locale::ZhHans => {
                format!("已清理 {} 份旧快照，保留最新 {keep_count} 份", res.deleted)
            }
            Locale::En => {
                format!("Deleted {} old snapshot(s), kept {keep_count}", res.deleted)
            }
        }
    } else {
        match loc {
            Locale::ZhHans => format!(
                "已清理 {} 份旧快照，失败 {} 份，保留最新 {keep_count} 份",
                res.deleted,
                res.failed.len()
            ),
            Locale::En => format!(
                "Deleted {} old snapshot(s), {} failed, kept {keep_count}",
                res.deleted,
                res.failed.len()
            ),
        }
    };
    let meta = match loc {
        Locale::ZhHans => format!("-{} 份", res.deleted),
        Locale::En => format!("-{} snapshots", res.deleted),
    };
    (title, detail, meta)
}

impl AppCycleView {
    pub(super) fn render_apfs_retention_card(
        &self,
        p: Palette,
        loc: Locale,
        snapshots: &[ApfsSnapshot],
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui_state = with_retention_state(|s| *s);
        let plan = plan_apfs_retention(snapshots, ui_state.policy, current_local_epoch_secs());
        let summary_text = format_retention_plan_summary(&plan, loc);
        let delete_count = plan.delete_tokens.len();
        let keep_count = plan.keep_tokens.len();
        let can_prune = !disabled && delete_count > 0;
        let show_confirm = ui_state.confirming && can_prune;

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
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
                            .child(pick_for(loc, "智能保留裁剪", "Smart Retention Prune")),
                    )
                    .child(badge(
                        pick_for(loc, "始终保底最新 1 份", "Always keeps latest 1"),
                        p.success_soft,
                        p.success,
                    )),
            );

        let pills =
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .children(RETENTION_PRESETS.into_iter().enumerate().map(
                    |(idx, (preset, zh, en))| {
                        let active = ui_state.policy == preset;
                        let (bg, border, fg) = if active {
                            (p.accent_soft, p.accent, p.accent_text)
                        } else {
                            (p.surface_elevated, p.border_strong, p.text_muted)
                        };
                        div()
                            .id(("apfs-retention-pill", idx))
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded_full()
                            .bg(bg)
                            .border_1()
                            .border_color(border)
                            .text_size(px(12.0))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(fg)
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .when(!disabled, |el| {
                                el.cursor_pointer().when(!active, |el| {
                                    el.hover(|s| s.bg(p.surface_hover).text_color(p.text))
                                })
                            })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                if disabled {
                                    return;
                                }
                                with_retention_state(|st| {
                                    st.policy = preset;
                                    st.confirming = false;
                                });
                                cx.notify();
                            }))
                            .child(pick_for(loc, zh, en))
                    },
                ));

        let (btn_bg, btn_border, btn_fg) = if can_prune {
            (p.warning_soft, p.warning, p.warning)
        } else {
            (p.surface_elevated, p.border, p.text_subtle)
        };
        let prune_btn = retention_btn(
            "btn-apfs-retention-prune",
            prune_button_label(loc, delete_count),
            can_prune,
            (btn_bg, btn_border, btn_fg),
            p,
        )
        .on_click(cx.listener(move |_, _, _, cx| {
            if !can_prune {
                return;
            }
            with_retention_state(|st| {
                st.confirming = true;
            });
            cx.notify();
        }));

        let preview_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.0))
                    .text_size(px(12.0))
                    .text_color(if delete_count > 0 {
                        p.text
                    } else {
                        p.text_muted
                    })
                    .child(summary_text),
            )
            .child(prune_btn);

        let delete_tokens = plan.delete_tokens;
        let confirm_bar = show_confirm.then(|| {
            let cancel_btn = retention_btn(
                "btn-apfs-retention-cancel",
                pick_for(loc, "取消", "Cancel").to_string(),
                true,
                (p.surface_elevated, p.border_strong, p.text),
                p,
            )
            .hover(|s| s.bg(p.surface_hover))
            .on_click(cx.listener(|_, _, _, cx| {
                with_retention_state(|st| {
                    st.confirming = false;
                });
                cx.notify();
            }));

            let confirm_btn = retention_btn(
                "btn-apfs-retention-confirm",
                pick_for(loc, "确认裁剪", "Confirm Prune").to_string(),
                true,
                (p.danger, p.danger, rgb(0xffffff)),
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.roadmap.apfs_snapshots.busy || this.roadmap.apfs_snapshots.loading {
                    return;
                }
                with_retention_state(|st| {
                    st.confirming = false;
                });
                this.execute_apfs_retention_prune(delete_tokens.clone(), keep_count, cx);
            }));

            div()
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(9.0))
                .bg(p.danger_soft)
                .border_1()
                .border_color(p.danger)
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(200.0))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.danger)
                        .child(confirm_prompt_text(loc, delete_count, keep_count)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .child(confirm_btn)
                        .child(cancel_btn),
                )
        });

        card(p)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(header)
            .child(pills)
            .child(preview_row)
            .children(confirm_bar)
            .into_any_element()
    }

    pub(super) fn execute_apfs_retention_prune(
        &mut self,
        delete_tokens: Vec<String>,
        keep_count: usize,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.apfs_snapshots.busy || delete_tokens.is_empty() {
            return;
        }
        self.roadmap.apfs_snapshots.busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (result, report, vol_space) = cx
                .background_executor()
                .spawn(async move {
                    let res = prune_apfs_snapshots_by_tokens(&delete_tokens);
                    let rep = list_local_apfs_snapshots();
                    let vol = root_volume_space();
                    (res, rep, vol)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.apfs_snapshots.busy = false;
                view.roadmap.apfs_snapshots.scanned_once = true;
                view.roadmap.apfs_snapshots.report = Some(report);
                view.volume_space = vol_space;

                if result.deleted > 0 {
                    let (title, detail, meta) = format_prune_history(loc, &result, keep_count);
                    view.push_history(HistoryKind::Clean, title, detail, Some(meta));
                }
                view.set_toast(format_prune_toast(loc, &result, keep_count), cx);
                cx.notify();
            });
        })
        .detach();
    }
}

fn retention_btn(
    id: impl Into<gpui::ElementId>,
    label: String,
    enabled: bool,
    colors: (Rgba, Rgba, Rgba),
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    let (active_bg, active_border, active_fg) = colors;
    div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(if enabled {
            active_bg
        } else {
            p.surface_elevated
        })
        .border_1()
        .border_color(if enabled { active_border } else { p.border })
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if enabled { active_fg } else { p.text_subtle })
        .whitespace_nowrap()
        .flex_shrink_0()
        .when(enabled, |el| el.cursor_pointer())
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_ui_labels_and_toasts_cover_zh_and_en() {
        assert_eq!(prune_button_label(Locale::ZhHans, 0), "已符合策略");
        assert_eq!(prune_button_label(Locale::En, 0), "Compliant");
        assert_eq!(prune_button_label(Locale::ZhHans, 4), "批量裁剪 (4)");
        assert_eq!(prune_button_label(Locale::En, 4), "Prune Old (4)");

        let ok_res = ApfsBatchPruneResult {
            deleted: 3,
            failed: Vec::new(),
        };
        assert!(format_prune_toast(Locale::ZhHans, &ok_res, 2).contains("3 份"));
        assert!(format_prune_toast(Locale::En, &ok_res, 2).contains("Pruned 3"));

        let partial = ApfsBatchPruneResult {
            deleted: 1,
            failed: vec![("2026-06-10-080000".to_string(), "denied".to_string())],
        };
        assert!(format_prune_toast(Locale::ZhHans, &partial, 3).contains("1 份失败"));
        assert!(format_prune_toast(Locale::En, &partial, 3).contains("1 failed"));

        let (title_zh, detail_zh, meta_zh) = format_prune_history(Locale::ZhHans, &ok_res, 2);
        let (title_en, detail_en, meta_en) = format_prune_history(Locale::En, &ok_res, 2);
        assert!(!title_zh.is_empty() && detail_zh.contains("3") && meta_zh == "-3 份");
        assert!(!title_en.is_empty() && detail_en.contains("3") && meta_en == "-3 snapshots");
    }
}
