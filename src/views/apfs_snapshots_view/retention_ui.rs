use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use appcycle_core::apfs_snapshots::retention::{
    ApfsBatchPruneResult, ApfsRetentionPlan, ApfsRetentionPolicy, current_local_epoch_secs,
    format_retention_plan_summary, plan_apfs_retention, prune_apfs_snapshots_by_tokens,
};
use appcycle_core::apfs_snapshots::{
    ApfsSnapshotsReport, format_snapshot_date, list_local_apfs_snapshots,
};
use appcycle_core::fs_utils::root_volume_space;
use appcycle_core::{HistoryKind, Locale};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};
use crate::views::roadmap_state::CleanupSubTab;

#[derive(Clone, Debug, PartialEq, Eq)]
struct RetentionReview {
    plan: ApfsRetentionPlan,
    // 排除列表顺序、相对年龄等展示变化，同时识别日期相同但来源不同的快照。
    identities: BTreeMap<String, (String, String)>,
}

impl RetentionReview {
    fn capture(
        report: &ApfsSnapshotsReport,
        policy: ApfsRetentionPolicy,
        now: u64,
    ) -> Option<Self> {
        if !report.available || report.error.is_some() || report.volume != "/" {
            return None;
        }
        let plan = plan_apfs_retention(&report.snapshots, policy, now);
        if plan.keep_tokens.is_empty() || plan.total_count != report.snapshots.len() {
            return None;
        }
        let mut identities = BTreeMap::new();
        for snapshot in &report.snapshots {
            if snapshot.volume != report.volume || snapshot.id.trim().is_empty() {
                return None;
            }
            identities.insert(
                snapshot.date_token.clone(),
                (snapshot.id.clone(), snapshot.source.clone()),
            );
        }
        Some(Self { plan, identities })
    }

    fn matches(&self, report: &ApfsSnapshotsReport, now: u64) -> bool {
        Self::capture(report, self.plan.policy, now).as_ref() == Some(self)
    }
}

#[derive(Debug, Default)]
struct RetentionUiState {
    policy: ApfsRetentionPolicy,
    pending: Option<(u64, Arc<RetentionReview>)>,
}

impl RetentionUiState {
    fn clear(&mut self) {
        self.pending = None;
    }

    fn set_policy(&mut self, policy: ApfsRetentionPolicy) {
        self.policy = policy;
        self.clear();
    }

    fn begin(&mut self, owner: u64, request: Arc<RetentionReview>) -> bool {
        if self.pending.is_some()
            || request.plan.policy != self.policy
            || request.plan.delete_tokens.is_empty()
        {
            return false;
        }
        self.pending = Some((owner, request));
        true
    }

    fn take(&mut self, owner: u64, request: &Arc<RetentionReview>) -> bool {
        let is_current = self
            .pending
            .as_ref()
            .is_some_and(|(id, active)| *id == owner && Arc::ptr_eq(active, request));
        if !is_current {
            return false;
        }
        self.clear();
        true
    }

    fn reconcile(&mut self, owner: u64, review: &RetentionReview) -> Option<Arc<RetentionReview>> {
        if let Some((id, active)) = &self.pending
            && owner == *id
            && active.as_ref() == review
            && self.policy == review.plan.policy
        {
            return Some(active.clone());
        }
        self.clear();
        None
    }
}

pub(super) fn clear_confirmation() {
    with_retention_state(RetentionUiState::clear);
}

pub(super) fn reviewing_dates() -> bool {
    with_retention_state(|state| state.pending.is_some())
}

fn stale_notice(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "无法核实原快照清单，裁剪已中止。请重新扫描",
        "Could not verify the original snapshots. Pruning aborted. Rescan to review.",
    )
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
        Locale::ZhHans => {
            format!("删除以下 {delete_count} 份快照，保留 {keep_count} 份？无法撤销。")
        }
        Locale::En if delete_count == 1 => {
            format!("Delete this snapshot and keep {keep_count}? This cannot be undone.")
        }
        Locale::En => format!(
            "Delete these {delete_count} snapshots and keep {keep_count}? This cannot be undone."
        ),
    }
}

fn format_prune_toast(loc: Locale, res: &ApfsBatchPruneResult, keep_count: usize) -> String {
    let removed = crate::i18n::apfs_snapshots::metric_count_value(loc, res.deleted);
    if res.failed.is_empty() {
        return match loc {
            Locale::ZhHans => {
                format!(
                    "已批量裁剪 {} 份旧快照（保留最新 {keep_count} 份）",
                    res.deleted
                )
            }
            Locale::En => format!("Pruned {removed} (kept {keep_count})"),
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
            "Pruned {removed}, {} failed ({first_err})",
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
    let removed = crate::i18n::apfs_snapshots::metric_count_value(loc, res.deleted);
    let detail = if res.failed.is_empty() {
        match loc {
            Locale::ZhHans => {
                format!("已清理 {} 份旧快照，保留最新 {keep_count} 份", res.deleted)
            }
            Locale::En => format!("Deleted {removed}, kept {keep_count}"),
        }
    } else {
        match loc {
            Locale::ZhHans => format!(
                "已清理 {} 份旧快照，失败 {} 份，保留最新 {keep_count} 份",
                res.deleted,
                res.failed.len()
            ),
            Locale::En => format!(
                "Deleted {removed}, {} failed, kept {keep_count}",
                res.failed.len()
            ),
        }
    };
    let meta = match loc {
        Locale::ZhHans => format!("-{} 份", res.deleted),
        Locale::En => format!("-{removed}"),
    };
    (title, detail, meta)
}

impl AppCycleView {
    pub(super) fn render_apfs_retention_card(
        &self,
        p: Palette,
        loc: Locale,
        report: &ApfsSnapshotsReport,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let owner = cx.entity_id().as_u64();
        let policy = with_retention_state(|s| s.policy);
        let Some(review) = RetentionReview::capture(report, policy, current_local_epoch_secs())
        else {
            clear_confirmation();
            return div().into_any_element();
        };
        let pending = if disabled {
            clear_confirmation();
            None
        } else {
            with_retention_state(|state| state.reconcile(owner, &review))
        };
        let plan = &review.plan;
        let summary_text = format_retention_plan_summary(plan, loc);
        let delete_count = plan.delete_tokens.len();
        let keep_count = plan.keep_tokens.len();
        let can_prune = !disabled && delete_count > 0 && pending.is_none();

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
                            .child(pick_for(loc, "快照保留策略", "Snapshot Retention")),
                    )
                    .child(badge(
                        pick_for(loc, "保留最新一份", "Newest snapshot protected"),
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
                        let active = policy == preset;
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
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if disabled || !this.retention_ready() {
                                    return;
                                }
                                with_retention_state(|st| st.set_policy(preset));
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
        .on_click(cx.listener(move |this, _, _, cx| {
            if !can_prune || !this.retention_ready() {
                return;
            }
            if !this.retention_matches(&review) {
                this.set_toast(stale_notice(current_locale()), cx);
                return;
            }
            with_retention_state(|state| state.begin(owner, Arc::new(review.clone())));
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

        let confirm_bar = pending.map(|request| {
            let cancel = request.clone();
            let dates = div().flex().flex_wrap().gap(px(6.0)).children(
                request.plan.delete_tokens.iter().filter_map(|token| {
                    let date = format_snapshot_date(token)?;
                    Some(
                        div()
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(p.surface)
                            .child(date),
                    )
                }),
            );
            let cancel_btn = retention_btn(
                "btn-apfs-retention-cancel",
                pick_for(loc, "取消", "Cancel").to_string(),
                true,
                (p.surface_elevated, p.border_strong, p.text),
                p,
            )
            .hover(|s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |_, _, _, cx| {
                with_retention_state(|st| st.take(owner, &cancel));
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
                if !with_retention_state(|st| st.take(owner, &request)) {
                    return;
                }
                this.execute_apfs_retention_prune(request.clone(), cx);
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
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.danger)
                        .child(confirm_prompt_text(loc, delete_count, keep_count))
                        .child(
                            div()
                                .id("apfs-confirm-dates")
                                .max_h(px(100.0))
                                .overflow_y_scroll()
                                .text_size(px(11.0))
                                .text_color(p.text)
                                .child(dates),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .child(cancel_btn)
                        .child(confirm_btn),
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

    fn retention_ready(&self) -> bool {
        let state = &self.roadmap.apfs_snapshots;
        self.nav == NavSection::Cleanup
            && self.roadmap.cleanup_tab == CleanupSubTab::ApfsSnapshots
            && self.roadmap.pending_confirm.is_none()
            && !state.loading
            && !state.busy
    }

    fn retention_matches(&self, request: &RetentionReview) -> bool {
        self.roadmap
            .apfs_snapshots
            .report
            .as_ref()
            .is_some_and(|r| request.matches(r, current_local_epoch_secs()))
    }

    fn execute_apfs_retention_prune(
        &mut self,
        request: Arc<RetentionReview>,
        cx: &mut Context<Self>,
    ) {
        if !self.retention_ready() || !self.retention_matches(&request) {
            self.set_toast(stale_notice(current_locale()), cx);
            return;
        }
        let keep_count = request.plan.keep_tokens.len();
        self.roadmap.apfs_snapshots.busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (result, report, vol_space) = cx
                .background_executor()
                .spawn(async move {
                    // 确认期间可能产生新快照，也可能正好跨过 24 小时保留边界。
                    let fresh = list_local_apfs_snapshots();
                    if !request.matches(&fresh, current_local_epoch_secs()) {
                        return (None, fresh, root_volume_space());
                    }
                    let res = prune_apfs_snapshots_by_tokens(&request.plan.delete_tokens);
                    let rep = list_local_apfs_snapshots();
                    let vol = root_volume_space();
                    (Some(res), rep, vol)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.apfs_snapshots.busy = false;
                view.roadmap.apfs_snapshots.scanned_once = true;
                view.roadmap.apfs_snapshots.report = Some(report);
                view.volume_space = vol_space;

                let Some(result) = result else {
                    view.set_toast(stale_notice(loc), cx);
                    return;
                };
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
    use appcycle_core::apfs_snapshots::ApfsSnapshot;

    const NOW: u64 = 1_704_153_600; // 2024-01-02 00:00:00，本地民用时间基准

    fn report() -> ApfsSnapshotsReport {
        let snapshots = [
            "2024-01-02-000000",
            "2024-01-01-000000",
            "2023-12-30-220000",
        ]
        .into_iter()
        .map(|date| ApfsSnapshot {
            id: format!("com.apple.TimeMachine.{date}.local"),
            date_token: date.into(),
            display_time: date.into(),
            age_label: String::new(),
            volume: "/".into(),
            source: "Time Machine".into(),
        })
        .collect();
        ApfsSnapshotsReport {
            volume: "/".into(),
            available: true,
            snapshots,
            ..Default::default()
        }
    }

    #[test]
    fn rejects_same_count_swaps_unavailable_reports_and_expired_plans() {
        let original = report();
        let policy = ApfsRetentionPolicy::KeepWithinHours(24);
        let request = RetentionReview::capture(&original, policy, NOW).expect("preview");
        assert_eq!(request.plan.delete_tokens, ["2023-12-30-220000"]);
        assert!(request.matches(&original, NOW));
        assert!(!request.matches(&original, NOW + 1));
        let mut fresh = original.clone();
        fresh.snapshots.reverse();
        fresh.snapshots[0].age_label = "1d ago".into();
        assert!(request.matches(&fresh, NOW));
        for i in [0, 2] {
            let mut other = original.clone();
            other.snapshots[i].id = other.snapshots[i].date_token.clone();
            assert!(!request.matches(&other, NOW));
        }
        let mut replaced = original.clone();
        replaced.snapshots[2].date_token = "2023-12-30-230000".into();
        assert!(!request.matches(&replaced, NOW));
        let mut failed = original.clone();
        failed.available = false;
        assert!(!request.matches(&failed, NOW));
        failed.available = true;
        failed.error = Some("unavailable".into());
        assert!(!request.matches(&failed, NOW));
        let mut wrong_volume = original;
        wrong_volume.snapshots[0].volume = "/other".into();
        assert!(!request.matches(&wrong_volume, NOW));
    }

    #[test]
    fn only_the_current_confirmation_can_be_consumed_once() {
        let report = report();
        let policy = ApfsRetentionPolicy::KeepLatest(1);
        let mut state = RetentionUiState::default();
        state.set_policy(policy);
        let make = || Arc::new(RetentionReview::capture(&report, policy, NOW).expect("review"));
        let first = make();
        assert!(state.begin(4, first.clone()));
        assert!(state.take(4, &first));
        let second = make();
        assert!(state.begin(4, second.clone()));
        let shown = state.reconcile(4, &make()).expect("same plan");
        assert!(Arc::ptr_eq(&shown, &second));
        assert!(!state.take(4, &first));
        assert!(!state.take(5, &second));
        assert!(state.take(4, &second));
        assert!(!state.take(4, &second));
        assert!(state.begin(4, make()));
        state.set_policy(ApfsRetentionPolicy::KeepLatest(3));
        assert!(state.pending.is_none());
        assert!(!state.begin(4, make()));
        state.set_policy(policy);
        assert!(state.begin(4, make()));
        state.clear();
        assert!(state.pending.is_none());
        assert!(state.begin(4, make()));
        assert!(state.reconcile(5, &make()).is_none());
        assert!(state.pending.is_none());
        assert!(state.begin(4, make()));
        let mut replacement = (*make()).clone();
        replacement.identities.clear();
        assert!(state.reconcile(4, &replacement).is_none());
        assert!(state.pending.is_none());
        let compliant = RetentionReview::capture(&report, ApfsRetentionPolicy::KeepLatest(7), NOW)
            .expect("nothing to delete");
        state.set_policy(compliant.plan.policy);
        assert!(!state.begin(4, Arc::new(compliant)));
    }

    #[test]
    fn retention_ui_labels_and_toasts_cover_zh_and_en() {
        assert_eq!(prune_button_label(Locale::ZhHans, 0), "已符合策略");
        assert_eq!(prune_button_label(Locale::En, 0), "Compliant");
        assert_eq!(prune_button_label(Locale::ZhHans, 4), "批量裁剪 (4)");
        assert_eq!(prune_button_label(Locale::En, 4), "Prune Old (4)");
        assert!(confirm_prompt_text(Locale::ZhHans, 2, 3).contains("无法撤销"));
        assert!(confirm_prompt_text(Locale::En, 1, 3).contains("this snapshot"));
        assert!(stale_notice(Locale::En).contains("aborted"));
        assert!(stale_notice(Locale::ZhHans).contains("已中止"));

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
        assert!(format_prune_toast(Locale::En, &partial, 3).contains("1 snapshot,"));
        let (_, detail, delta) = format_prune_history(Locale::En, &partial, 3);
        assert!(detail.contains("1 snapshot,"));
        assert_eq!(delta, "-1 snapshot");

        let (title_zh, detail_zh, meta_zh) = format_prune_history(Locale::ZhHans, &ok_res, 2);
        let (title_en, detail_en, meta_en) = format_prune_history(Locale::En, &ok_res, 2);
        assert!(!title_zh.is_empty() && detail_zh.contains("3") && meta_zh == "-3 份");
        assert!(!title_en.is_empty() && detail_en.contains("3") && meta_en == "-3 snapshots");
    }
}
