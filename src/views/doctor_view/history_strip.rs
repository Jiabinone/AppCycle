use std::sync::{Mutex, MutexGuard, OnceLock};

use appcycle_core::doctor::{
    DoctorFindingSummary, DoctorGrade, DoctorHistoryDiff, DoctorHistoryEntry, DoctorReport,
    MAX_DOCTOR_HISTORY_ENTRIES, clear_doctor_history, latest_diff_from_history,
    load_doctor_history_checked, record_doctor_history,
};
use appcycle_core::models::format_size;
use appcycle_core::plist_safe::sanitize_terminal_text;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px,
};

use super::{action_btn, hstack, txt, vstack};
use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

const MAX_TREND_BARS: usize = 14;
const MIN_DISK_DELTA_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Clone, Default)]
struct HistoryCache {
    entries: Vec<DoctorHistoryEntry>,
    unsaved: bool,
}

impl HistoryCache {
    fn from_load(result: Result<Vec<DoctorHistoryEntry>, String>) -> Self {
        Self {
            unsaved: result.is_err(),
            entries: result.unwrap_or_default(),
        }
    }

    fn keep_temporary(&mut self, report: &DoctorReport) {
        self.unsaved = true;
        self.entries.push(DoctorHistoryEntry::from_report(report));
        let overflow = self
            .entries
            .len()
            .saturating_sub(MAX_DOCTOR_HISTORY_ENTRIES);
        self.entries.drain(..overflow);
    }

    fn warning(&self, loc: Locale) -> Option<&'static str> {
        if !self.unsaved {
            return None;
        }
        Some(if self.entries.is_empty() {
            pick_for(
                loc,
                "无法读取体检历史，原文件已保留",
                "Could not read history. File unchanged.",
            )
        } else {
            pick_for(
                loc,
                "本次未保存，仅本次会话可见",
                "Checkup not saved. This session only.",
            )
        })
    }
}

static HISTORY_CACHE: OnceLock<Mutex<Option<HistoryCache>>> = OnceLock::new();

fn lock_history_cache() -> MutexGuard<'static, Option<HistoryCache>> {
    HISTORY_CACHE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn load_cache() -> HistoryCache {
    HistoryCache::from_load(load_doctor_history_checked())
}

fn cached_doctor_history() -> HistoryCache {
    lock_history_cache().get_or_insert_with(load_cache).clone()
}

pub(super) fn record_and_cache_doctor_run(report: &DoctorReport) {
    let mut guard = lock_history_cache();
    match record_doctor_history(report) {
        Ok(entries) => *guard = Some(HistoryCache::from_load(Ok(entries))),
        Err(_) => guard.get_or_insert_with(load_cache).keep_temporary(report),
    }
}

fn clear_and_uncache_doctor_history() -> Result<(), String> {
    let mut guard = lock_history_cache();
    if let Some(message) = guard.as_ref().and_then(|c| c.warning(current_locale())) {
        return Err(message.into());
    }
    clear_doctor_history()?;
    *guard = Some(HistoryCache::default());
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DeltaTone {
    Positive,
    Negative,
    Warning,
    Neutral,
}

impl DeltaTone {
    fn colors(self, p: Palette) -> (Rgba, Rgba) {
        match self {
            Self::Positive => (p.success_soft, p.success),
            Self::Negative => (p.danger_soft, p.danger),
            Self::Warning => (p.warning_soft, p.warning),
            Self::Neutral => (p.surface, p.text_muted),
        }
    }
}

pub(super) fn recent_history_slice(
    entries: &[DoctorHistoryEntry],
    max_len: usize,
) -> &[DoctorHistoryEntry] {
    &entries[entries.len().saturating_sub(max_len)..]
}

pub(super) fn format_score_delta_badge(delta: i16, loc: Locale) -> (String, DeltaTone) {
    if delta > 0 {
        (format!("+{delta} ↑"), DeltaTone::Positive)
    } else if delta < 0 {
        (format!("{delta} ↓"), DeltaTone::Negative)
    } else {
        (
            pick_for(loc, "持平", "No change").into(),
            DeltaTone::Neutral,
        )
    }
}

pub(super) fn format_disk_delta_badge(
    delta_bytes: i64,
    loc: Locale,
) -> Option<(String, DeltaTone)> {
    let abs = delta_bytes.unsigned_abs();
    if abs < MIN_DISK_DELTA_BYTES {
        return None;
    }
    let mag = format_size(abs);
    if delta_bytes > 0 {
        Some((
            match loc {
                Locale::ZhHans => format!("可用 +{mag}"),
                Locale::En => format!("Disk +{mag}"),
            },
            DeltaTone::Positive,
        ))
    } else {
        Some((
            match loc {
                Locale::ZhHans => format!("可用 -{mag}"),
                Locale::En => format!("Disk -{mag}"),
            },
            DeltaTone::Warning,
        ))
    }
}

pub(super) fn format_finding_summary_line(
    is_resolved: bool,
    items: &[DoctorFindingSummary],
    loc: Locale,
) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let sep = pick_for(loc, "、", ", ");
    let names = items
        .iter()
        .take(2)
        .map(|i| sanitize_terminal_text(&i.title))
        .collect::<Vec<_>>()
        .join(sep);
    let extra = items.len().saturating_sub(2);
    let suffix = if extra > 0 {
        format!(" +{extra}")
    } else {
        String::new()
    };
    Some(match (loc, is_resolved) {
        (Locale::ZhHans, true) => format!("已解决 {} 项：{names}{suffix}", items.len()),
        (Locale::ZhHans, false) => format!("新增 {} 项：{names}{suffix}", items.len()),
        (Locale::En, true) => format!("Resolved {}: {names}{suffix}", items.len()),
        (Locale::En, false) => format!("Added {}: {names}{suffix}", items.len()),
    })
}

fn trend_range_subtitle(slice: &[DoctorHistoryEntry], loc: Locale) -> String {
    let n = slice.len();
    let mut parts = vec![match loc {
        Locale::ZhHans => format!("最近 {n} 次"),
        Locale::En if n == 1 => "Last checkup".into(),
        Locale::En => format!("Last {n} runs"),
    }];
    let scores: Vec<_> = slice
        .iter()
        .filter(|entry| !entry.has_partial_results())
        .map(|entry| entry.score)
        .collect();
    if scores.len() != n {
        parts.push(pick_for(loc, "* 部分结果", "* Partial results").into());
    }
    if let (Some(high), Some(low)) = (scores.iter().max(), scores.iter().min()) {
        parts.push(match loc {
            Locale::ZhHans => format!("最高 {high} · 最低 {low}"),
            Locale::En => format!("High {high} · Low {low}"),
        });
    }
    if let Some(latest) = slice.last() {
        parts.push(sanitize_terminal_text(&latest.timestamp_label));
    }
    parts.join(" · ")
}

fn grade_bar_color(grade: DoctorGrade, p: Palette) -> Rgba {
    match grade {
        DoctorGrade::Excellent => p.success,
        DoctorGrade::Good => p.accent,
        DoctorGrade::Fair => p.warning,
        DoctorGrade::Attention => p.danger,
    }
}

fn render_trend_bars(slice: &[DoctorHistoryEntry], p: Palette) -> AnyElement {
    let last_idx = slice.len().saturating_sub(1);
    hstack(6.0)
        .items_end()
        .h(px(50.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(8.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .children(slice.iter().enumerate().map(|(i, entry)| {
            let bar_h = ((f32::from(entry.score) / 100.0) * 20.0).max(4.0);
            let score_color = if i == last_idx { p.text } else { p.text_subtle };
            let (score, color) = if entry.has_partial_results() {
                let tone = if entry.grade == DoctorGrade::Attention {
                    p.danger
                } else {
                    p.warning
                };
                (format!("{}*", entry.score), tone)
            } else {
                (entry.score.to_string(), grade_bar_color(entry.grade, p))
            };
            div()
                .flex_1()
                .min_w(px(8.0))
                .max_w(px(34.0))
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap(px(2.0))
                .child(txt(9.0, score_color, score))
                .child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .h(px(bar_h))
                        .rounded(px(3.0))
                        .bg(color),
                )
        }))
        .into_any_element()
}

fn render_diff_line(dot_color: Rgba, text: String, p: Palette) -> AnyElement {
    hstack(6.0)
        .min_w(px(0.0))
        .child(
            div()
                .flex_shrink_0()
                .w(px(6.0))
                .h(px(6.0))
                .rounded_full()
                .bg(dot_color),
        )
        .child(
            txt(11.0, p.text_muted, text)
                .flex_1()
                .min_w(px(0.0))
                .truncate(),
        )
        .into_any_element()
}

fn render_diff_box(diff: &DoctorHistoryDiff, loc: Locale, p: Palette) -> AnyElement {
    let mut badges = hstack(6.0).flex_wrap();
    if diff.partial {
        let label = pick_for(loc, "仅比较共同完成项", "Shared checks only");
        badges = badges.child(badge(label, p.warning_soft, p.warning).whitespace_nowrap());
    } else {
        let (delta_text, delta_tone) = format_score_delta_badge(diff.score_delta, loc);
        let (d_bg, d_fg) = delta_tone.colors(p);
        badges = badges
            .child(badge(delta_text, d_bg, d_fg).whitespace_nowrap())
            .child(txt(
                11.0,
                p.text_muted,
                format!("{} → {}", diff.previous_score, diff.current_score),
            ));
    }
    if let Some(delta) = diff.disk_delta_bytes
        && let Some((disk_text, disk_tone)) = format_disk_delta_badge(delta, loc)
    {
        let (k_bg, k_fg) = disk_tone.colors(p);
        badges = badges.child(badge(disk_text, k_bg, k_fg).whitespace_nowrap());
    }
    if diff.persisting_count > 0 {
        let persist = match loc {
            Locale::ZhHans => format!("持续 {} 项", diff.persisting_count),
            Locale::En => format!("{} persisting", diff.persisting_count),
        };
        badges = badges.child(txt(10.5, p.text_subtle, persist));
    }

    let mut diff_box = vstack(5.0)
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .child(badges);

    if diff.resolved.is_empty() && diff.added.is_empty() {
        let same = if diff.partial {
            pick_for(
                loc,
                "两次均已检查的诊断项未变",
                "No new or resolved findings in shared checks",
            )
        } else {
            pick_for(
                loc,
                "诊断项与上次一致",
                "Findings unchanged since previous checkup",
            )
        };
        diff_box = diff_box.child(txt(11.0, p.text_muted, same).truncate());
    } else {
        if let Some(line) = format_finding_summary_line(true, &diff.resolved, loc) {
            diff_box = diff_box.child(render_diff_line(p.success, line, p));
        }
        if let Some(line) = format_finding_summary_line(false, &diff.added, loc) {
            diff_box = diff_box.child(render_diff_line(p.danger, line, p));
        }
    }
    diff_box.into_any_element()
}

impl AppCycleView {
    pub(super) fn render_doctor_history_strip(
        &self,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cache = cached_doctor_history();
        let warning = cache.warning(loc);
        let entries = cache.entries;
        if entries.is_empty() {
            return match warning {
                Some(note) => badge(note, p.warning_soft, p.warning).into_any_element(),
                None => div().into_any_element(),
            };
        }
        let slice = recent_history_slice(&entries, MAX_TREND_BARS);
        let subtitle = trend_range_subtitle(slice, loc);
        let clear_btn = action_btn(
            "btn-doctor-history-clear",
            (p.surface_elevated, p.border_strong, p.text_muted),
            pick_for(loc, "清空记录", "Clear"),
        )
        .cursor_pointer()
        .hover(move |s| s.bg(p.surface_hover))
        .on_click(cx.listener(|this, _, _, cx| {
            let cur = current_locale();
            match clear_and_uncache_doctor_history() {
                Ok(()) => this.set_toast(
                    pick_for(
                        cur,
                        "已清空健康体检历史记录",
                        "Cleared system checkup history",
                    ),
                    cx,
                ),
                Err(e) => this.set_toast(e, cx),
            }
            cx.notify();
        }));

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                vstack(2.0)
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        txt(
                            12.5,
                            p.text,
                            pick_for(loc, "健康趋势与变化对比", "Health Trend & Diff"),
                        )
                        .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(txt(10.5, p.text_muted, subtitle).truncate()),
            )
            .child(match warning {
                Some(note) => badge(note, p.warning_soft, p.warning).into_any_element(),
                None => clear_btn.into_any_element(),
            });

        let footer = match latest_diff_from_history(&entries) {
            Some(diff) => render_diff_box(&diff, loc, p),
            None if warning.is_some() => txt(
                11.0,
                p.text_muted,
                pick_for(
                    loc,
                    "请检查历史文件格式、大小和权限",
                    "Check the history file format, size and permissions.",
                ),
            )
            .into_any_element(),
            None => txt(
                11.0,
                p.text_subtle,
                pick_for(
                    loc,
                    "已记录首次体检基线，再次运行体检后将展示前后分数与诊断项变化对比。",
                    "Baseline recorded. Run checkup again to compare score and finding changes.",
                ),
            )
            .truncate()
            .into_any_element(),
        };

        card(p)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(header)
            .child(render_trend_bars(slice, p))
            .child(footer)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(id: &str, title: &str) -> DoctorFindingSummary {
        DoctorFindingSummary {
            id: id.into(),
            title: title.into(),
        }
    }

    #[test]
    fn failed_write_labels_the_session_and_does_not_invent_a_saved_baseline() {
        let mut cache = HistoryCache::from_load(Err("unreadable".into()));
        assert!(cache.entries.is_empty());
        assert!(cache.warning(Locale::En).is_some());
        let report = appcycle_core::doctor::evaluate_doctor_report(
            &appcycle_core::doctor::DoctorInput::default(),
            Locale::En,
        );
        for _ in 0..=MAX_DOCTOR_HISTORY_ENTRIES {
            cache.keep_temporary(&report);
        }
        assert_eq!(cache.entries.len(), MAX_DOCTOR_HISTORY_ENTRIES);
        assert!(
            cache
                .warning(Locale::En)
                .expect("label")
                .contains("not saved")
        );
        assert!(
            cache
                .warning(Locale::ZhHans)
                .expect("提示")
                .contains("未保存")
        );
        let repaired = HistoryCache::from_load(Ok(cache.entries));
        assert!(repaired.warning(Locale::En).is_none());
    }

    #[test]
    fn score_delta_badge_formats_positive_negative_and_zero() {
        assert_eq!(
            format_score_delta_badge(12, Locale::ZhHans),
            ("+12 ↑".into(), DeltaTone::Positive)
        );
        assert_eq!(
            format_score_delta_badge(-5, Locale::En),
            ("-5 ↓".into(), DeltaTone::Negative)
        );
        assert_eq!(
            format_score_delta_badge(0, Locale::ZhHans),
            ("持平".into(), DeltaTone::Neutral)
        );
        assert_eq!(
            format_score_delta_badge(0, Locale::En),
            ("No change".into(), DeltaTone::Neutral)
        );
    }

    #[test]
    fn disk_delta_badge_skips_small_changes_and_formats_significant_deltas() {
        assert!(format_disk_delta_badge(5 * 1024 * 1024, Locale::En).is_none());
        assert!(format_disk_delta_badge(-5 * 1024 * 1024, Locale::ZhHans).is_none());
        let (pos_zh, tone_pos) =
            format_disk_delta_badge(2 * 1024 * 1024 * 1024, Locale::ZhHans).expect("pos");
        assert_eq!(tone_pos, DeltaTone::Positive);
        assert!(pos_zh.starts_with("可用 +"));
        let (neg_en, tone_neg) =
            format_disk_delta_badge(-1024 * 1024 * 1024, Locale::En).expect("neg");
        assert_eq!(tone_neg, DeltaTone::Warning);
        assert!(neg_en.starts_with("Disk -"));
    }

    #[test]
    fn finding_summary_line_collapses_after_two_items_in_both_locales() {
        assert!(format_finding_summary_line(true, &[], Locale::ZhHans).is_none());
        let two = vec![summary("a", "APFS 快照过多"), summary("b", "孤儿进程")];
        assert_eq!(
            format_finding_summary_line(true, &two, Locale::ZhHans).as_deref(),
            Some("已解决 2 项：APFS 快照过多、孤儿进程")
        );
        let three = vec![
            summary("a", "Low disk"),
            summary("b", "High cache"),
            summary("c", "No FDA"),
        ];
        assert_eq!(
            format_finding_summary_line(false, &three, Locale::En).as_deref(),
            Some("Added 3: Low disk, High cache +1")
        );
    }

    #[test]
    fn recent_history_slice_caps_to_latest_n_entries() {
        let entries: Vec<DoctorHistoryEntry> = (0..20)
            .map(|i| DoctorHistoryEntry {
                timestamp_unix: i,
                timestamp_label: format!("t-{i}"),
                score: 80,
                grade: DoctorGrade::Good,
                critical_count: 0,
                warning_count: 0,
                info_count: 0,
                disk_available_bytes: 0,
                disk_total_bytes: Some(500 * 1024 * 1024 * 1024),
                finding_ids: vec![],
                finding_titles: Default::default(),
            })
            .collect();
        let slice = recent_history_slice(&entries, 14);
        assert!(!trend_range_subtitle(slice, Locale::En).contains("Partial"));
        let mut partial = slice.to_vec();
        partial[0].disk_total_bytes = Some(0);
        partial[0].score = 100;
        let label = trend_range_subtitle(&partial, Locale::En);
        assert!(label.contains("Partial") && label.contains("High 80"));
        assert!(!label.contains("High 100"));
        let unknown = trend_range_subtitle(&partial[..1], Locale::ZhHans);
        assert!(unknown.contains("部分结果") && !unknown.contains("最高"));
        assert_eq!(
            (
                slice.len(),
                slice.first().map(|e| e.timestamp_unix),
                slice.last().map(|e| e.timestamp_unix)
            ),
            (14, Some(6), Some(19))
        );
    }
}
