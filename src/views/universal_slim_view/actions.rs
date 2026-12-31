use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::{root_volume_space, shorten_home};
use appcycle_core::slimmer::batch::{
    BatchSlimStatus, BatchSlimSummary, UniversalSlimCandidate, UniversalSlimReport,
    export_universal_slim_report_to_downloads, format_slim_report_markdown, scan_universal_apps,
    slim_apps_batch,
};
use appcycle_core::{Arch, HistoryKind, format_size};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};

const MIN_RECLAIM_BYTES: u64 = 1024 * 1024;

pub(crate) fn is_candidate_selectable(c: &UniversalSlimCandidate, is_arm64: bool) -> bool {
    is_arm64 && c.blocked_reason.is_none() && !c.running
}

pub(crate) fn default_selected_paths(
    report: &UniversalSlimReport,
    is_arm64: bool,
) -> HashSet<String> {
    report
        .candidates
        .iter()
        .filter(|c| is_candidate_selectable(c, is_arm64))
        .map(|c| c.app_path.clone())
        .collect()
}

#[cfg(test)]
pub(crate) fn visible_candidates(
    report: &UniversalSlimReport,
    only_eligible: bool,
    is_arm64: bool,
) -> Vec<&UniversalSlimCandidate> {
    report
        .candidates
        .iter()
        .filter(|c| !only_eligible || is_candidate_selectable(c, is_arm64))
        .collect()
}

pub(crate) fn selected_stats(
    report: &UniversalSlimReport,
    selected_paths: &HashSet<String>,
    is_arm64: bool,
) -> (usize, u64) {
    report
        .candidates
        .iter()
        .filter(|c| is_candidate_selectable(c, is_arm64) && selected_paths.contains(&c.app_path))
        .fold((0usize, 0u64), |(cnt, bytes), c| {
            (
                cnt.saturating_add(1),
                bytes.saturating_add(c.estimated_reclaim_bytes),
            )
        })
}

pub(crate) fn selected_candidates_in_order(
    report: &UniversalSlimReport,
    selected_paths: &HashSet<String>,
    is_arm64: bool,
) -> Vec<UniversalSlimCandidate> {
    report
        .candidates
        .iter()
        .filter(|c| is_candidate_selectable(c, is_arm64) && selected_paths.contains(&c.app_path))
        .cloned()
        .collect()
}

pub(crate) fn candidate_block_label(
    c: &UniversalSlimCandidate,
    is_arm64: bool,
    loc: Locale,
) -> Option<String> {
    if !is_arm64 {
        return Some(
            pick_for(
                loc,
                "仅支持 Apple Silicon (arm64)",
                "Apple Silicon (arm64) only",
            )
            .to_string(),
        );
    }
    if let Some(reason) = &c.blocked_reason {
        return Some(reason.clone());
    }
    if c.running {
        return Some(pick_for(loc, "应用运行中（请先退出）", "Running (quit to slim)").to_string());
    }
    None
}

pub(crate) fn merge_batch_item_summary(acc: &mut BatchSlimSummary, item: BatchSlimSummary) {
    acc.attempted = acc.attempted.saturating_add(item.attempted);
    acc.succeeded = acc.succeeded.saturating_add(item.succeeded);
    acc.skipped = acc.skipped.saturating_add(item.skipped);
    acc.failed = acc.failed.saturating_add(item.failed);
    acc.reclaimed_bytes = acc.reclaimed_bytes.saturating_add(item.reclaimed_bytes);
    acc.outcomes.extend(item.outcomes);
}

fn format_batch_toast(summary: &BatchSlimSummary, stopped: bool, loc: Locale) -> String {
    let size_str = format_size(summary.reclaimed_bytes);
    if stopped {
        match loc {
            Locale::ZhHans => format!(
                "已停止批量瘦身：成功 {} 款，释放 {}（跳过 {}，失败 {}）",
                summary.succeeded, size_str, summary.skipped, summary.failed
            ),
            Locale::En => format!(
                "Stopped batch thinning: {} thinned, reclaimed {} ({} skipped, {} failed)",
                summary.succeeded, size_str, summary.skipped, summary.failed
            ),
        }
    } else if summary.failed > 0 {
        match loc {
            Locale::ZhHans => format!(
                "批量瘦身完成：成功 {} 款（释放 {}），跳过 {}，失败 {}",
                summary.succeeded, size_str, summary.skipped, summary.failed
            ),
            Locale::En => format!(
                "Batch thinning finished: {} thinned ({}), {} skipped, {} failed",
                summary.succeeded, size_str, summary.skipped, summary.failed
            ),
        }
    } else {
        match loc {
            Locale::ZhHans => format!(
                "批量瘦身完成：已为 {} 款应用移除冗余 x86_64 架构，释放 {}",
                summary.succeeded, size_str
            ),
            Locale::En => format!(
                "Batch thinning complete: stripped x86_64 from {} apps, reclaimed {}",
                summary.succeeded, size_str
            ),
        }
    }
}

impl AppCycleView {
    pub(crate) fn trigger_universal_slim_scan(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.universal_slim.scanning || self.roadmap.universal_slim.running {
            return;
        }
        let apps = self.apps.clone();
        self.roadmap.universal_slim.scanning = true;
        self.roadmap.universal_slim.confirm_armed = false;
        self.roadmap.universal_slim.error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { scan_universal_apps(&apps, MIN_RECLAIM_BYTES, None) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let selected = default_selected_paths(&report, cfg!(target_arch = "aarch64"));
                view.roadmap.universal_slim.selected_paths = selected;
                view.roadmap.universal_slim.report = Some(report);
                view.roadmap.universal_slim.scanning = false;
                view.roadmap.universal_slim.scanned_once = true;
                view.roadmap.universal_slim.confirm_armed = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn start_universal_batch_slim(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        if self.roadmap.universal_slim.running || self.roadmap.universal_slim.scanning {
            return;
        }
        if !cfg!(target_arch = "aarch64") {
            self.set_toast(
                pick_for(
                    loc,
                    "仅支持在 Apple Silicon (ARM64) Mac 上执行批量瘦身",
                    "Batch thinning is only supported on Apple Silicon (ARM64) Macs",
                ),
                cx,
            );
            return;
        }
        let Some(report) = self.roadmap.universal_slim.report.as_ref() else {
            self.set_toast(
                pick_for(
                    loc,
                    "请先扫描可瘦身应用",
                    "Please scan for Universal apps first",
                ),
                cx,
            );
            return;
        };
        let queue =
            selected_candidates_in_order(report, &self.roadmap.universal_slim.selected_paths, true);
        if queue.is_empty() {
            self.roadmap.universal_slim.confirm_armed = false;
            self.set_toast(
                pick_for(
                    loc,
                    "请先勾选至少一个可瘦身的 Universal 应用",
                    "Please select at least one eligible Universal app first",
                ),
                cx,
            );
            return;
        }

        let total = queue.len();
        let cancel = Arc::new(AtomicBool::new(false));
        self.roadmap.universal_slim.running = true;
        self.roadmap.universal_slim.confirm_armed = false;
        self.roadmap.universal_slim.cancel_flag = Some(cancel.clone());
        self.roadmap.universal_slim.last_summary = None;
        self.roadmap.universal_slim.error = None;
        self.roadmap.universal_slim.progress = Some((
            0,
            total,
            pick_for(loc, "准备批量瘦身…", "Preparing batch thinning…").to_string(),
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let mut summary = BatchSlimSummary {
                attempted: 0,
                succeeded: 0,
                skipped: 0,
                failed: 0,
                reclaimed_bytes: 0,
                outcomes: Vec::with_capacity(total),
            };

            for (idx, cand) in queue.into_iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let app_name = cand.app_name.clone();
                let _ = this.update(cx, |view, cx| {
                    view.roadmap.universal_slim.progress = Some((idx + 1, total, app_name));
                    cx.notify();
                });

                let item_summary = cx
                    .background_executor()
                    .spawn(async move { slim_apps_batch(std::slice::from_ref(&cand)) })
                    .await;
                merge_batch_item_summary(&mut summary, item_summary);
            }

            let stopped = cancel.load(Ordering::Relaxed);
            let vol = if summary.succeeded > 0 {
                cx.background_executor()
                    .spawn(async move { root_volume_space() })
                    .await
            } else {
                None
            };

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.universal_slim.running = false;
                view.roadmap.universal_slim.progress = None;
                view.roadmap.universal_slim.cancel_flag = None;
                view.roadmap.universal_slim.confirm_armed = false;

                if summary.succeeded > 0 {
                    let size_str = format_size(summary.reclaimed_bytes);
                    view.reclaimed_total_bytes = view
                        .reclaimed_total_bytes
                        .saturating_add(summary.reclaimed_bytes);
                    if vol.is_some() {
                        view.volume_space = vol;
                    }
                    for outcome in &summary.outcomes {
                        if outcome.status == BatchSlimStatus::Succeeded
                            && let Some(app) =
                                view.apps.iter_mut().find(|a| a.path == outcome.app_path)
                        {
                            app.arch = Arch::Arm64;
                            app.binary_size_bytes =
                                app.binary_size_bytes.saturating_sub(outcome.reclaimed_bytes);
                        }
                    }
                    let title = match loc {
                        Locale::ZhHans => {
                            format!("批量瘦身 {} 款 Universal 应用", summary.succeeded)
                        }
                        Locale::En => format!("Thinned {} Universal apps", summary.succeeded),
                    };
                    let detail = match loc {
                        Locale::ZhHans => format!(
                            "保留 arm64 架构并重签：成功 {} · 跳过 {} · 失败 {} · 释放 {}",
                            summary.succeeded, summary.skipped, summary.failed, size_str
                        ),
                        Locale::En => format!(
                            "Thinned to arm64 & re-signed: {} succeeded · {} skipped · {} failed · reclaimed {}",
                            summary.succeeded, summary.skipped, summary.failed, size_str
                        ),
                    };
                    view.push_history(
                        HistoryKind::Clean,
                        title,
                        detail,
                        Some(format!("-{size_str}")),
                    );
                }

                let toast = format_batch_toast(&summary, stopped, loc);
                view.roadmap.universal_slim.last_summary = Some(summary);
                view.set_toast(toast, cx);
                view.trigger_universal_slim_scan(cx);
            });
        })
        .detach();
    }

    pub(crate) fn copy_universal_slim_markdown(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(report) = self.roadmap.universal_slim.report.as_ref() else {
            self.set_toast(
                pick_for(
                    loc,
                    "请先扫描 Universal 应用",
                    "Please scan Universal apps first",
                ),
                cx,
            );
            return;
        };
        let md = format_slim_report_markdown(report, usize::MAX, loc);
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制 Universal 瘦身报告 (Markdown)",
                    "Copied Universal slim report (Markdown)",
                ),
                cx,
            ),
            Err(err) => self.set_toast(err, cx),
        }
    }

    pub(crate) fn export_universal_slim_markdown(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(report) = self.roadmap.universal_slim.report.clone() else {
            self.set_toast(
                pick_for(
                    loc,
                    "请先扫描 Universal 应用",
                    "Please scan Universal apps first",
                ),
                cx,
            );
            return;
        };
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_universal_slim_report_to_downloads(&report, loc) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let cur_loc = current_locale();
                match res {
                    Ok(path) => {
                        let disp = shorten_home(Path::new(&path));
                        let msg = match cur_loc {
                            Locale::ZhHans => format!("已导出瘦身报告：{}", disp),
                            Locale::En => format!("Exported slim report: {}", disp),
                        };
                        view.set_toast(msg, cx);
                    }
                    Err(err) => view.set_toast(err, cx),
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::slimmer::batch::BatchSlimItemOutcome;

    fn mk_cand(
        name: &str,
        running: bool,
        blocked: Option<&str>,
        reclaim: u64,
    ) -> UniversalSlimCandidate {
        UniversalSlimCandidate {
            app_name: name.to_string(),
            bundle_id: format!("com.example.{}", name.to_lowercase()),
            version: "1.0.0".to_string(),
            app_path: format!("/Applications/{name}.app"),
            running,
            binary_count: 2,
            total_universal_bytes: reclaim * 2,
            estimated_reclaim_bytes: reclaim,
            blocked_reason: blocked.map(str::to_string),
        }
    }

    #[test]
    fn default_selection_and_block_labels_respect_arm64_running_and_blocked() {
        let report = UniversalSlimReport {
            scanned_apps: 4,
            eligible_count: 2,
            blocked_count: 1,
            total_universal_bytes: 600,
            total_reclaim_bytes: 300,
            candidates: vec![
                mk_cand("ReadyApp", false, None, 100),
                mk_cand("RunningApp", true, None, 150),
                mk_cand("BlockedApp", false, Some("App Store"), 50),
            ],
        };

        let sel_arm = default_selected_paths(&report, true);
        assert_eq!(sel_arm.len(), 1);
        assert!(sel_arm.contains("/Applications/ReadyApp.app"));

        let sel_intel = default_selected_paths(&report, false);
        assert!(sel_intel.is_empty());

        assert_eq!(
            candidate_block_label(&report.candidates[0], true, Locale::En),
            None
        );
        assert!(candidate_block_label(&report.candidates[0], false, Locale::En).is_some());
        assert!(candidate_block_label(&report.candidates[1], true, Locale::ZhHans).is_some());
        assert_eq!(
            candidate_block_label(&report.candidates[2], true, Locale::En).as_deref(),
            Some("App Store")
        );
    }

    #[test]
    fn visible_candidates_and_selected_stats_filter_and_order_correctly() {
        let report = UniversalSlimReport {
            scanned_apps: 3,
            eligible_count: 2,
            blocked_count: 0,
            total_universal_bytes: 900,
            total_reclaim_bytes: 450,
            candidates: vec![
                mk_cand("First", false, None, 200),
                mk_cand("Active", true, None, 150),
                mk_cand("Second", false, None, 100),
            ],
        };

        let all = visible_candidates(&report, false, true);
        assert_eq!(all.len(), 3);
        let eligible = visible_candidates(&report, true, true);
        assert_eq!(eligible.len(), 2);
        assert_eq!(eligible[0].app_name, "First");
        assert_eq!(eligible[1].app_name, "Second");

        let mut selected = HashSet::new();
        selected.insert("/Applications/First.app".to_string());
        selected.insert("/Applications/Active.app".to_string());
        selected.insert("/Applications/Second.app".to_string());

        let (cnt, bytes) = selected_stats(&report, &selected, true);
        assert_eq!((cnt, bytes), (2, 300));

        let ordered = selected_candidates_in_order(&report, &selected, true);
        let names: Vec<&str> = ordered.iter().map(|c| c.app_name.as_str()).collect();
        assert_eq!(names, vec!["First", "Second"]);
    }

    #[test]
    fn merge_batch_item_summary_accumulates_counts_reclaimed_and_outcomes() {
        let mut acc = BatchSlimSummary {
            attempted: 0,
            succeeded: 0,
            skipped: 0,
            failed: 0,
            reclaimed_bytes: 0,
            outcomes: Vec::new(),
        };
        merge_batch_item_summary(
            &mut acc,
            BatchSlimSummary {
                attempted: 1,
                succeeded: 1,
                skipped: 0,
                failed: 0,
                reclaimed_bytes: 4096,
                outcomes: vec![BatchSlimItemOutcome {
                    app_name: "A".into(),
                    bundle_id: "a".into(),
                    app_path: "/Applications/A.app".into(),
                    status: BatchSlimStatus::Succeeded,
                    reclaimed_bytes: 4096,
                    message: "ok".into(),
                }],
            },
        );
        merge_batch_item_summary(
            &mut acc,
            BatchSlimSummary {
                attempted: 1,
                succeeded: 0,
                skipped: 0,
                failed: 1,
                reclaimed_bytes: 0,
                outcomes: vec![BatchSlimItemOutcome {
                    app_name: "B".into(),
                    bundle_id: "b".into(),
                    app_path: "/Applications/B.app".into(),
                    status: BatchSlimStatus::Failed,
                    reclaimed_bytes: 0,
                    message: "err".into(),
                }],
            },
        );
        assert_eq!(acc.attempted, 2);
        assert_eq!(acc.succeeded, 1);
        assert_eq!(acc.failed, 1);
        assert_eq!(acc.reclaimed_bytes, 4096);
        assert_eq!(acc.outcomes.len(), 2);
    }
}
