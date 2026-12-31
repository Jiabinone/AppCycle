use std::collections::HashSet;

use appcycle_core::ResidualFile;
use appcycle_core::format_size;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::residuals::reset::{
    ResetCategory, ResetCategorySummary, summarize_reset_categories,
};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::theme::Palette;
use crate::ui::checkbox;
use crate::views::roadmap_state::ResetModalUiState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResetPreset {
    CachesOnly,
    PrefsOnly,
    FullReset,
}

impl ResetPreset {
    pub(crate) const fn all() -> [ResetPreset; 3] {
        [Self::CachesOnly, Self::PrefsOnly, Self::FullReset]
    }

    pub(crate) fn id_str(self) -> &'static str {
        match self {
            Self::CachesOnly => "reset-preset-caches",
            Self::PrefsOnly => "reset-preset-prefs",
            Self::FullReset => "reset-preset-full",
        }
    }

    pub(crate) fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::CachesOnly => pick_for(loc, "仅清缓存", "Caches Only"),
            Self::PrefsOnly => pick_for(loc, "重置偏好", "Prefs Only"),
            Self::FullReset => pick_for(loc, "全部重置", "Full Reset"),
        }
    }
}

pub(crate) fn init_reset_modal_state(
    app_id: usize,
    residuals: &[ResidualFile],
) -> ResetModalUiState {
    let summaries = summarize_reset_categories(residuals);
    let selected_categories: HashSet<ResetCategory> =
        summaries.iter().map(|s| s.category).collect();
    let backup_before_reset = selected_categories.contains(&ResetCategory::Preferences)
        || selected_categories.contains(&ResetCategory::AppSupportAndData);
    ResetModalUiState {
        app_id: Some(app_id),
        selected_categories,
        backup_before_reset,
        busy: false,
    }
}

pub(crate) fn effective_reset_state(
    state: &ResetModalUiState,
    app_id: usize,
    residuals: &[ResidualFile],
) -> ResetModalUiState {
    if state.app_id == Some(app_id) {
        state.clone()
    } else {
        init_reset_modal_state(app_id, residuals)
    }
}

pub(crate) fn preset_categories(
    preset: ResetPreset,
    summaries: &[ResetCategorySummary],
) -> HashSet<ResetCategory> {
    let available: HashSet<ResetCategory> = summaries.iter().map(|s| s.category).collect();
    match preset {
        ResetPreset::CachesOnly => available
            .contains(&ResetCategory::CachesAndLogs)
            .then_some(ResetCategory::CachesAndLogs)
            .into_iter()
            .collect(),
        ResetPreset::PrefsOnly => available
            .contains(&ResetCategory::Preferences)
            .then_some(ResetCategory::Preferences)
            .into_iter()
            .collect(),
        ResetPreset::FullReset => available,
    }
}

pub(crate) fn is_preset_enabled(preset: ResetPreset, summaries: &[ResetCategorySummary]) -> bool {
    !preset_categories(preset, summaries).is_empty()
}

pub(crate) fn is_preset_active(
    preset: ResetPreset,
    summaries: &[ResetCategorySummary],
    selected: &HashSet<ResetCategory>,
) -> bool {
    let target = preset_categories(preset, summaries);
    !target.is_empty() && &target == selected
}

pub(crate) fn apply_reset_preset(
    preset: ResetPreset,
    summaries: &[ResetCategorySummary],
    selected: &mut HashSet<ResetCategory>,
) -> bool {
    let target = preset_categories(preset, summaries);
    if target.is_empty() {
        return false;
    }
    *selected = target;
    true
}

pub(crate) fn selected_totals(
    summaries: &[ResetCategorySummary],
    selected: &HashSet<ResetCategory>,
) -> (usize, u64) {
    summaries
        .iter()
        .filter(|s| selected.contains(&s.category))
        .fold((0usize, 0u64), |(cnt, bytes), s| {
            (cnt + s.item_count, bytes.saturating_add(s.total_bytes))
        })
}

pub(crate) fn should_disable_reset_confirm(
    summaries: &[ResetCategorySummary],
    selected: &HashSet<ResetCategory>,
    busy: bool,
) -> bool {
    busy || selected_totals(summaries, selected).0 == 0
}

pub(crate) fn reset_modal_summary_desc(
    loc: Locale,
    use_trash: bool,
    name: &str,
    count: usize,
    bytes: &str,
) -> String {
    if count == 0 {
        return pick_for(
            loc,
            "当前未勾选任何可重置项；请至少选择一个类别。",
            "No resettable items selected; select at least one category.",
        )
        .to_string();
    }
    crate::i18n::modals::reset_modal_desc(loc, use_trash, name, count, bytes)
}

pub(crate) fn backup_toggle_title(loc: Locale) -> &'static str {
    pick_for(loc, "重置前备份配置", "Back up settings before reset")
}

pub(crate) fn backup_toggle_hint(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "先备份至 ~/Library/Application Support/AppCycle/reset-backups/（跳过符号链接与超大缓存）",
        "Saves a copy to ~/Library/Application Support/AppCycle/reset-backups/ (skips symlinks & huge caches)",
    )
}

pub(crate) fn reset_busy_btn(loc: Locale) -> &'static str {
    pick_for(loc, "正在重置…", "Resetting…")
}

pub(crate) fn reset_no_items_hint(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "未发现可安全重置的非共享配置或缓存（共享目录已自动跳过）。",
        "No non-shared configs or caches are safe to reset (shared folders are skipped).",
    )
}

pub(crate) fn reset_backup_failed_toast(loc: Locale, name: &str, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("重置 {} 已中止：备份失败（{}）", name, err),
        Locale::En => format!("Reset {} aborted: backup failed ({})", name, err),
    }
}

pub(crate) fn reset_failed_toast(loc: Locale, name: &str, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("重置 {} 失败：{}", name, err),
        Locale::En => format!("Failed to reset {}: {}", name, err),
    }
}

pub(crate) fn reset_history_detail_with_backup(
    loc: Locale,
    use_trash: bool,
    removed: usize,
    backup_short: Option<&str>,
) -> String {
    let base = crate::i18n::modals::reset_history_detail(loc, use_trash, removed);
    match backup_short {
        Some(path) => match loc {
            Locale::ZhHans => format!("{} · 备份：{}", base, path),
            Locale::En => format!("{} · Backup: {}", base, path),
        },
        None => base,
    }
}

pub(crate) fn reset_done_with_backup_toast(
    loc: Locale,
    use_trash: bool,
    name: &str,
    removed: usize,
    freed: &str,
    backup_short: Option<&str>,
) -> String {
    let base = crate::i18n::modals::reset_done_toast(loc, use_trash, name, removed, freed);
    match backup_short {
        Some(path) => match loc {
            Locale::ZhHans => format!("{} · 已备份至 {}", base, path),
            Locale::En => format!("{} · Backed up to {}", base, path),
        },
        None => base,
    }
}

fn item_count_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{} 项", count),
        Locale::En => {
            if count == 1 {
                "1 item".to_string()
            } else {
                format!("{} items", count)
            }
        }
    }
}

pub(crate) fn render_preset_pills(
    app_id: usize,
    summaries: &[ResetCategorySummary],
    state: &ResetModalUiState,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> impl IntoElement + use<> {
    let mut row = div().flex().items_center().gap(px(6.0)).flex_wrap();
    for preset in ResetPreset::all() {
        let enabled = is_preset_enabled(preset, summaries) && !state.busy;
        let active = is_preset_active(preset, summaries, &state.selected_categories);
        let (bg, border, fg) = if active {
            (p.accent_soft, p.accent, p.accent_text)
        } else if enabled {
            (p.surface_elevated, p.border_strong, p.text_muted)
        } else {
            (p.surface, p.border, p.text_subtle)
        };
        let mut pill = div()
            .id(preset.id_str())
            .px(px(10.0))
            .py(px(4.0))
            .rounded(px(999.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(11.0))
            .font_weight(if active {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(fg)
            .child(preset.label_for(loc));
        if enabled {
            pill = pill
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ensure_reset_modal_state(app_id);
                    if let Some(app) = this.apps.iter().find(|a| a.id == app_id) {
                        let sums = summarize_reset_categories(&app.residuals);
                        if apply_reset_preset(
                            preset,
                            &sums,
                            &mut this.roadmap.reset_modal.selected_categories,
                        ) {
                            cx.notify();
                        }
                    }
                }));
        }
        row = row.child(pill);
    }
    row
}

pub(crate) fn render_category_row(
    app_id: usize,
    summary: &ResetCategorySummary,
    checked: bool,
    busy: bool,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> impl IntoElement + use<> {
    let cat = summary.category;
    let id_str = match cat {
        ResetCategory::CachesAndLogs => "reset-cat-caches",
        ResetCategory::Preferences => "reset-cat-prefs",
        ResetCategory::AppSupportAndData => "reset-cat-support",
        ResetCategory::ContainersAndState => "reset-cat-containers",
    };
    let preview = summary.sample_paths.first().cloned().unwrap_or_default();
    let mut row = div()
        .id(id_str)
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(9.0))
        .bg(if checked {
            p.surface_selected
        } else {
            p.surface_elevated
        })
        .border_1()
        .border_color(if checked { p.accent } else { p.border })
        .flex()
        .items_start()
        .gap(px(10.0))
        .child(div().pt(px(2.0)).child(checkbox(checked, p)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child(cat.label_for(loc)),
                                )
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(5.0))
                                        .bg(p.surface)
                                        .text_size(px(10.0))
                                        .text_color(p.text_muted)
                                        .child(item_count_badge(loc, summary.item_count)),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_muted)
                                .child(format_size(summary.total_bytes)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_subtle)
                        .truncate()
                        .child(preview),
                ),
        );
    if !busy {
        row = row
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ensure_reset_modal_state(app_id);
                let sel = &mut this.roadmap.reset_modal.selected_categories;
                if !sel.remove(&cat) {
                    sel.insert(cat);
                }
                cx.notify();
            }));
    }
    row
}

pub(crate) fn render_backup_toggle(
    app_id: usize,
    checked: bool,
    busy: bool,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> impl IntoElement + use<> {
    let mut row = div()
        .id("reset-backup-toggle")
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(9.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(if checked { p.accent } else { p.border })
        .flex()
        .items_start()
        .gap(px(10.0))
        .child(div().pt(px(2.0)).child(checkbox(checked, p)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(backup_toggle_title(loc)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.text_subtle)
                        .child(backup_toggle_hint(loc)),
                ),
        );
    if !busy {
        row = row
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ensure_reset_modal_state(app_id);
                this.roadmap.reset_modal.backup_before_reset =
                    !this.roadmap.reset_modal.backup_before_reset;
                cx.notify();
            }));
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_res(id: usize, cat: &str, path: &str, sz: u64, is_cache: bool) -> ResidualFile {
        ResidualFile {
            id,
            category: cat.to_string(),
            path: path.to_string(),
            size_bytes: sz,
            is_cache,
            selected: true,
            shared_with: Vec::new(),
        }
    }

    #[test]
    fn initializes_defaults_with_backup_enabled_only_when_settings_or_support_present() {
        let with_prefs = vec![
            mk_res(1, "Caches", "~/Library/Caches/com.demo.app", 1024, true),
            mk_res(
                2,
                "Preferences",
                "~/Library/Preferences/com.demo.app.plist",
                256,
                false,
            ),
        ];
        let s1 = init_reset_modal_state(42, &with_prefs);
        assert_eq!(s1.app_id, Some(42));
        assert!(s1.backup_before_reset);
        assert!(
            s1.selected_categories
                .contains(&ResetCategory::CachesAndLogs)
        );
        assert!(s1.selected_categories.contains(&ResetCategory::Preferences));

        let cache_only = vec![mk_res(
            1,
            "Caches",
            "~/Library/Caches/com.demo.app",
            1024,
            true,
        )];
        let s2 = init_reset_modal_state(43, &cache_only);
        assert!(!s2.backup_before_reset);
        assert_eq!(s2.selected_categories.len(), 1);
    }

    #[test]
    fn preset_switching_and_confirm_disable_logic() {
        let residuals = vec![
            mk_res(1, "Caches", "~/Library/Caches/com.demo.app", 2048, true),
            mk_res(
                2,
                "Preferences",
                "~/Library/Preferences/com.demo.app.plist",
                512,
                false,
            ),
            mk_res(
                3,
                "Application Support",
                "~/Library/Application Support/Demo",
                4096,
                false,
            ),
        ];
        let summaries = summarize_reset_categories(&residuals);
        let mut selected: HashSet<ResetCategory> = summaries.iter().map(|s| s.category).collect();

        assert!(is_preset_active(
            ResetPreset::FullReset,
            &summaries,
            &selected
        ));
        assert!(!should_disable_reset_confirm(&summaries, &selected, false));
        assert!(should_disable_reset_confirm(&summaries, &selected, true));

        assert!(apply_reset_preset(
            ResetPreset::CachesOnly,
            &summaries,
            &mut selected
        ));
        assert!(is_preset_active(
            ResetPreset::CachesOnly,
            &summaries,
            &selected
        ));
        assert_eq!(selected_totals(&summaries, &selected), (1, 2048));

        assert!(apply_reset_preset(
            ResetPreset::PrefsOnly,
            &summaries,
            &mut selected
        ));
        assert!(is_preset_active(
            ResetPreset::PrefsOnly,
            &summaries,
            &selected
        ));
        assert_eq!(selected_totals(&summaries, &selected), (1, 512));

        assert!(apply_reset_preset(
            ResetPreset::FullReset,
            &summaries,
            &mut selected
        ));
        assert_eq!(
            selected_totals(&summaries, &selected),
            (3, 2048 + 512 + 4096)
        );

        selected.clear();
        assert!(should_disable_reset_confirm(&summaries, &selected, false));

        // Disabled preset when Preferences do not exist
        let cache_summaries = summarize_reset_categories(&residuals[..1]);
        assert!(!is_preset_enabled(ResetPreset::PrefsOnly, &cache_summaries));
        assert!(!apply_reset_preset(
            ResetPreset::PrefsOnly,
            &cache_summaries,
            &mut selected
        ));
    }
}
