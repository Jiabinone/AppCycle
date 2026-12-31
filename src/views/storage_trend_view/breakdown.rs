use appcycle_core::format_size;
use appcycle_core::storage_trend::{
    AppStorageDelta, AppStoragePoint, StorageDiffReport, find_matching_app_id, format_signed_bytes,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, storage_trend as i18n};
use crate::theme::Palette;
use crate::ui::{badge, progress_bar};

use super::{bind_focus_app, elevated_vstack, hstack, padded_card, semi, txt, vstack};

pub(super) const MAX_GROWING_ROWS: usize = 20;
pub(super) const MAX_SHRINKING_ROWS: usize = 10;
pub(super) const HIGH_GROWTH_BYTES: i64 = 500 * 1024 * 1024;

pub(super) fn max_growing_bytes(growing: &[AppStorageDelta]) -> f32 {
    growing
        .first()
        .map(|d| d.total_delta_bytes.max(1))
        .unwrap_or(1) as f32
}

pub(super) fn compute_grow_ratio(delta_bytes: i64, max_bytes: f32) -> f32 {
    (delta_bytes.max(0) as f32 / max_bytes.max(1.0)).clamp(0.05, 1.0)
}

pub(super) fn is_high_growth(delta_bytes: i64) -> bool {
    delta_bytes >= HIGH_GROWTH_BYTES
}

pub(super) fn visible_growing_deltas(growing: &[AppStorageDelta]) -> &[AppStorageDelta] {
    let end = growing.len().min(MAX_GROWING_ROWS);
    &growing[..end]
}

pub(super) fn visible_shrinking_deltas(shrinking: &[AppStorageDelta]) -> &[AppStorageDelta] {
    let end = shrinking.len().min(MAX_SHRINKING_ROWS);
    &shrinking[..end]
}

impl AppCycleView {
    pub(super) fn render_trend_breakdown(
        &self,
        diff: &StorageDiffReport,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let max_g = max_growing_bytes(&diff.growing_apps);
        let grow_rows = visible_growing_deltas(&diff.growing_apps)
            .iter()
            .enumerate()
            .map(|(i, d)| {
                self.render_delta_row(
                    "trend-grow",
                    i,
                    d,
                    Some(compute_grow_ratio(d.total_delta_bytes, max_g)),
                    cx,
                )
            });
        let sec_head = |title: &'static str, len: usize, bg: Rgba, fg: Rgba| {
            hstack(8.0)
                .justify_between()
                .child(semi(title, 14.0, p.text))
                .child(badge(i18n::count_items(loc, len), bg, fg))
        };
        let growing_card = padded_card(p, 10.0)
            .child(sec_head(
                i18n::growing_section_title(loc),
                diff.growing_apps.len(),
                p.warning_soft,
                p.warning,
            ))
            .when(diff.growing_apps.is_empty(), |d| {
                d.child(txt(i18n::growing_empty(loc), 12.0, p.text_subtle).py(px(16.0)))
            })
            .children(grow_rows);

        let shrinking_card = (!diff.shrinking_apps.is_empty()).then(|| {
            let rows = visible_shrinking_deltas(&diff.shrinking_apps)
                .iter()
                .enumerate()
                .map(|(i, d)| self.render_delta_row("trend-shrink", i, d, None, cx));
            padded_card(p, 8.0)
                .child(sec_head(
                    i18n::shrinking_section_title(loc),
                    diff.shrinking_apps.len(),
                    p.success_soft,
                    p.success,
                ))
                .children(rows)
        });

        let changes_card = (!diff.added_apps.is_empty() || !diff.removed_apps.is_empty())
            .then(|| self.render_changes_card(&diff.added_apps, &diff.removed_apps, loc, p, cx));

        vstack(12.0)
            .id("storage-trend-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .child(growing_card)
            .when_some(shrinking_card, |d, el| d.child(el))
            .when_some(changes_card, |d, el| d.child(el))
    }

    fn render_delta_row(
        &self,
        prefix: &'static str,
        idx: usize,
        delta: &AppStorageDelta,
        grow_ratio: Option<f32>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (loc, p) = (current_locale(), self.p());
        let (bg, fg) = match grow_ratio {
            Some(_) if is_high_growth(delta.total_delta_bytes) => (p.danger_soft, p.danger),
            Some(_) => (p.warning_soft, p.warning),
            None => (p.success_soft, p.success),
        };
        let split = i18n::split_detail(
            loc,
            &format_signed_bytes(delta.binary_delta_bytes),
            &format_signed_bytes(delta.data_delta_bytes),
        );
        let app_id = find_matching_app_id(&self.apps, &delta.bundle_id, &delta.name);
        let name_col = hstack(8.0)
            .flex_1()
            .min_w(px(0.0))
            .overflow_hidden()
            .child(
                txt(delta.name.clone(), 13.0, p.text)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
            )
            .when(!delta.bundle_id.is_empty(), |d| {
                d.child(txt(delta.bundle_id.clone(), 11.0, p.text_subtle).truncate())
            });
        let right_col = hstack(8.0)
            .flex_shrink_0()
            .child(txt(split, 11.0, p.text_muted))
            .child(badge(format_signed_bytes(delta.total_delta_bytes), bg, fg));
        let row = elevated_vstack(p, 9.0, 6.0)
            .id((prefix, idx))
            .px(px(10.0))
            .py(px(if grow_ratio.is_some() { 10.0 } else { 8.0 }))
            .child(
                hstack(10.0)
                    .justify_between()
                    .child(name_col)
                    .child(right_col),
            )
            .when_some(grow_ratio, |d, r| d.child(progress_bar(r, fg, p, 5.0)));
        bind_focus_app(row, app_id, p, cx)
    }

    fn render_changes_card(
        &self,
        added: &[AppStoragePoint],
        removed: &[AppStoragePoint],
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut card_div =
            padded_card(p, 10.0).child(semi(i18n::added_removed_section_title(loc), 14.0, p.text));
        let groups = [
            (true, added, i18n::added_group_label(loc, added.len())),
            (
                false,
                removed,
                i18n::removed_group_label(loc, removed.len()),
            ),
        ];
        for (is_added, list, title) in groups {
            if list.is_empty() {
                continue;
            }
            let chips = list.iter().enumerate().map(|(i, a)| {
                let sign = if is_added { '+' } else { '-' };
                let lbl = format!("{sign} {} · {}", a.name, format_size(a.total_bytes()));
                if is_added {
                    let id = find_matching_app_id(&self.apps, &a.bundle_id, &a.name);
                    let chip = badge(lbl, p.accent_soft, p.accent_text)
                        .id(("trend-added-chip", i))
                        .border_1()
                        .border_color(p.border);
                    bind_focus_app(chip, id, p, cx).into_any_element()
                } else {
                    badge(lbl, p.danger_soft, p.danger).into_any_element()
                }
            });
            card_div = card_div.child(
                vstack(6.0)
                    .child(txt(title, 11.0, p.text_subtle))
                    .child(div().flex().flex_wrap().gap(px(6.0)).children(chips)),
            );
        }
        card_div
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta(name: &str, total: i64) -> AppStorageDelta {
        AppStorageDelta {
            bundle_id: format!("com.example.{name}"),
            name: name.to_string(),
            baseline_total_bytes: 100,
            current_total_bytes: 100_i64.saturating_add(total).max(0) as u64,
            binary_delta_bytes: 0,
            data_delta_bytes: total,
            total_delta_bytes: total,
        }
    }

    #[test]
    fn grow_ratio_and_max_bytes_handle_boundaries() {
        assert_eq!(max_growing_bytes(&[]), 1.0);
        assert_eq!(max_growing_bytes(&[delta("zero", 0)]), 1.0);
        assert_eq!(max_growing_bytes(&[delta("neg", -42)]), 1.0);
        assert_eq!(
            max_growing_bytes(&[delta("top", 1024), delta("low", 256)]),
            1024.0
        );

        // Negative/zero/tiny deltas clamp to 0.05 floor; over-max clamps to 1.0 ceiling.
        assert!((compute_grow_ratio(-10, 1000.0) - 0.05).abs() < 1e-6);
        assert!((compute_grow_ratio(0, 1000.0) - 0.05).abs() < 1e-6);
        assert!((compute_grow_ratio(10, 1000.0) - 0.05).abs() < 1e-6);
        assert!((compute_grow_ratio(500, 1000.0) - 0.5).abs() < 1e-6);
        assert!((compute_grow_ratio(1500, 1000.0) - 1.0).abs() < 1e-6);
        assert!((compute_grow_ratio(100, 0.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn high_growth_and_visible_caps_enforce_thresholds() {
        assert!(!is_high_growth(HIGH_GROWTH_BYTES - 1));
        assert!(is_high_growth(HIGH_GROWTH_BYTES));
        assert!(is_high_growth(HIGH_GROWTH_BYTES + 1));

        let growing: Vec<_> = (0..25).map(|i| delta(&format!("g{i}"), 100 - i)).collect();
        assert_eq!(visible_growing_deltas(&growing).len(), MAX_GROWING_ROWS);

        let shrinking: Vec<_> = (0..15).map(|i| delta(&format!("s{i}"), -100 + i)).collect();
        assert_eq!(
            visible_shrinking_deltas(&shrinking).len(),
            MAX_SHRINKING_ROWS
        );
    }

    #[test]
    fn sync_selection_handles_empty_missing_and_valid() {
        use appcycle_core::storage_trend::StorageBaseline;
        let mk = |id: &str| StorageBaseline {
            id: id.into(),
            epoch_secs: 100,
            timestamp_label: id.into(),
            volume_total_bytes: 0,
            volume_available_bytes: 0,
            total_apps_bytes: 0,
            total_cleanup_bytes: 0,
            app_count: 0,
            apps: vec![],
        };
        let mut sel = Some("stale".into());
        super::super::sync_selection(&[], &mut sel);
        assert_eq!(sel, None);
        let list = [mk("b1"), mk("b2")];
        for (init, exp) in [
            (None, Some("b1")),
            (Some("x"), Some("b1")),
            (Some("b2"), Some("b2")),
        ] {
            let mut cur = init.map(str::to_string);
            super::super::sync_selection(&list, &mut cur);
            assert_eq!(cur.as_deref(), exp);
        }
    }
}
