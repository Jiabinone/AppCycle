use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::residuals::reset::{ResetCategory, classify_residual_category};
use appcycle_core::residuals::uninstall_plan::{
    UninstallResidualPreset, UninstallResidualSummary, apply_uninstall_preset,
};
use appcycle_core::{AppEntry, ResidualFile, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::modals as tm;
use crate::theme::Palette;
use crate::ui::{badge, checkbox};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UninstallModalExtraState {
    pub(crate) app_id: Option<usize>,
    pub(crate) backup_before_uninstall: bool,
    pub(crate) active_preset: Option<UninstallResidualPreset>,
}

thread_local! {
    static EXTRA_STATE: RefCell<UninstallModalExtraState> =
        RefCell::new(UninstallModalExtraState::default());
}

pub(crate) fn reset_uninstall_modal_extra_state() {
    EXTRA_STATE.with(|cell| {
        *cell.borrow_mut() = UninstallModalExtraState::default();
    });
}

pub(crate) fn sync_modal_extra_state(app_id: usize) {
    EXTRA_STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.app_id != Some(app_id) {
            *state = UninstallModalExtraState {
                app_id: Some(app_id),
                backup_before_uninstall: false,
                active_preset: None,
            };
        }
    });
}

pub(crate) fn current_extra_state(app_id: usize) -> UninstallModalExtraState {
    EXTRA_STATE.with(|cell| {
        let state = *cell.borrow();
        if state.app_id == Some(app_id) {
            state
        } else {
            UninstallModalExtraState {
                app_id: Some(app_id),
                backup_before_uninstall: false,
                active_preset: None,
            }
        }
    })
}

pub(crate) fn set_active_preset(app_id: usize, preset: Option<UninstallResidualPreset>) {
    EXTRA_STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.app_id != Some(app_id) {
            *state = UninstallModalExtraState {
                app_id: Some(app_id),
                backup_before_uninstall: false,
                active_preset: preset,
            };
        } else {
            state.active_preset = preset;
        }
    });
}

pub(crate) fn toggle_backup_before_uninstall(app_id: usize) {
    EXTRA_STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.app_id != Some(app_id) {
            *state = UninstallModalExtraState {
                app_id: Some(app_id),
                backup_before_uninstall: true,
                active_preset: None,
            };
        } else {
            state.backup_before_uninstall = !state.backup_before_uninstall;
        }
    });
}

pub(crate) fn is_backup_enabled_for_app(app_id: usize) -> bool {
    EXTRA_STATE.with(|cell| {
        let state = *cell.borrow();
        state.app_id == Some(app_id) && state.backup_before_uninstall
    })
}

pub(crate) fn compute_shared_paths(apps: &[AppEntry], remove_ids: &[usize]) -> HashSet<String> {
    apps.iter()
        .filter(|a| !remove_ids.contains(&a.id))
        .flat_map(|a| a.residuals.iter().map(|r| r.path.clone()))
        .collect()
}

pub(crate) fn compute_total_reclaim_bytes(
    binary_bytes: u64,
    selected_residual_bytes: u64,
    related_apps: &[(usize, String, u64)],
    related_selected: &HashSet<usize>,
) -> u64 {
    let related_bytes: u64 = related_apps
        .iter()
        .filter(|(rid, _, _)| related_selected.contains(rid))
        .map(|(_, _, rbytes)| *rbytes)
        .fold(0u64, u64::saturating_add);
    binary_bytes
        .saturating_add(selected_residual_bytes)
        .saturating_add(related_bytes)
}

fn preset_id_str(preset: UninstallResidualPreset) -> &'static str {
    match preset {
        UninstallResidualPreset::CleanAll => "uninstall-preset-clean-all",
        UninstallResidualPreset::KeepConfig => "uninstall-preset-keep-config",
        UninstallResidualPreset::AppOnly => "uninstall-preset-app-only",
    }
}

fn preset_label(preset: UninstallResidualPreset, loc: Locale) -> &'static str {
    match preset {
        UninstallResidualPreset::CleanAll => pick_for(loc, "全部清理", "Clean All"),
        UninstallResidualPreset::KeepConfig => pick_for(loc, "保留配置", "Keep Config"),
        UninstallResidualPreset::AppOnly => pick_for(loc, "仅删本体", "App Only"),
    }
}

pub(crate) fn category_short_badge(
    category: &str,
    path: &str,
    is_cache: bool,
    loc: Locale,
    p: Palette,
) -> (&'static str, Rgba, Rgba) {
    match classify_residual_category(category, path, is_cache) {
        ResetCategory::Preferences => (
            pick_for(loc, "配置", "Config"),
            p.accent_soft,
            p.accent_text,
        ),
        ResetCategory::AppSupportAndData => {
            (pick_for(loc, "数据", "Data"), p.warning_soft, p.warning)
        }
        ResetCategory::CachesAndLogs => {
            let cat_low = category.trim().to_ascii_lowercase();
            let path_low = path.trim().to_ascii_lowercase();
            let is_log = cat_low.contains("log")
                || cat_low.contains("crash")
                || cat_low.contains("diagnostic")
                || path_low.contains("/logs/")
                || path_low.contains("/crashreporter/")
                || path_low.contains("/diagnosticreports/");
            if is_log {
                (pick_for(loc, "日志", "Logs"), p.track, p.text_muted)
            } else {
                (pick_for(loc, "缓存", "Cache"), p.success_soft, p.success)
            }
        }
        ResetCategory::ContainersAndState => {
            (pick_for(loc, "状态", "State"), p.track, p.text_muted)
        }
    }
}

fn format_summary_counter(
    loc: Locale,
    total_count: usize,
    summary: UninstallResidualSummary,
) -> String {
    let size = format_size(summary.selected_bytes);
    let mut text = match loc {
        Locale::ZhHans => format!(
            "已选 {}/{} 项 · {}",
            summary.selected_count, total_count, size
        ),
        Locale::En => format!(
            "{}/{} selected · {}",
            summary.selected_count, total_count, size
        ),
    };
    if summary.shared_skipped_count > 0 {
        let extra = match loc {
            Locale::ZhHans => format!(" · 共享锁定 {}", summary.shared_skipped_count),
            Locale::En => format!(" · {} shared", summary.shared_skipped_count),
        };
        text.push_str(&extra);
    }
    text
}

fn backup_toggle_hint(loc: Locale, summary: UninstallResidualSummary) -> String {
    if summary.backupable_config_count == 0 {
        return pick_for(
            loc,
            "当前未勾选可备份的配置或应用数据项",
            "No selected preferences or app data to back up",
        )
        .to_string();
    }
    let size = format_size(summary.backupable_config_bytes);
    match loc {
        Locale::ZhHans => format!(
            "将备份 {} 项配置/数据（{}），可在历史记录 → 配置备份中还原",
            summary.backupable_config_count, size
        ),
        Locale::En => {
            let noun = if summary.backupable_config_count == 1 {
                "item"
            } else {
                "items"
            };
            format!(
                "Back up {} config {} ({}) to History → Reset Backups",
                summary.backupable_config_count, noun, size
            )
        }
    }
}

pub(crate) fn uninstall_backup_failed_toast(loc: Locale, name: &str, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("卸载 {} 已中止：配置备份失败（{}）", name, err),
        Locale::En => format!("Uninstall {} aborted: config backup failed ({})", name, err),
    }
}

pub(crate) fn uninstall_history_detail_with_backup(
    loc: Locale,
    use_trash: bool,
    residual_count: usize,
    backup_short: Option<&str>,
) -> String {
    let base = tm::uninstall_history_detail(loc, use_trash, residual_count);
    match backup_short {
        Some(path) => match loc {
            Locale::ZhHans => format!("{} · 已备份配置至 {}", base, path),
            Locale::En => format!("{} · Config backed up to {}", base, path),
        },
        None => base,
    }
}

pub(crate) fn uninstall_done_with_backup_toast(
    loc: Locale,
    use_trash: bool,
    names: &str,
    freed: &str,
    backup_short: Option<&str>,
) -> String {
    let base = tm::uninstall_done_toast(loc, use_trash, names, freed);
    match backup_short {
        Some(_) => match loc {
            Locale::ZhHans => format!("{} · 配置已备份至保险箱", base),
            Locale::En => format!("{} · Config backed up to vault", base),
        },
        None => base,
    }
}

fn render_preset_pills(
    app_id: usize,
    has_residuals: bool,
    active_preset: Option<UninstallResidualPreset>,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let mut row = div().flex().items_center().gap(px(6.0)).flex_wrap();
    for preset in UninstallResidualPreset::all() {
        let active = has_residuals && active_preset == Some(preset);
        let (bg, border, fg) = if active {
            (p.accent_soft, p.accent, p.accent_text)
        } else if has_residuals {
            (p.surface_elevated, p.border_strong, p.text_muted)
        } else {
            (p.surface, p.border, p.text_subtle)
        };
        let mut pill = div()
            .id(preset_id_str(preset))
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
            .child(preset_label(preset, loc));
        if has_residuals {
            pill = pill
                .cursor_pointer()
                .hover(|s| s.bg(p.surface_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut remove_ids = vec![app_id];
                    if let Some(ref modal) = this.modal {
                        for (rid, _, _) in &modal.related_apps {
                            if this.modal_related_selected.contains(rid) {
                                remove_ids.push(*rid);
                            }
                        }
                    }
                    let shared_paths = compute_shared_paths(&this.apps, &remove_ids);
                    if let Some(app) = this.apps.iter_mut().find(|a| a.id == app_id) {
                        apply_uninstall_preset(&mut app.residuals, &shared_paths, preset);
                    }
                    set_active_preset(app_id, Some(preset));
                    cx.notify();
                }));
        }
        row = row.child(pill);
    }
    row.into_any_element()
}

fn render_residual_row(
    app_id: usize,
    res: &ResidualFile,
    is_shared: bool,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let res_id = res.id;
    let checked = !is_shared && res.selected;
    let (cat_label, cat_bg, cat_fg) =
        category_short_badge(&res.category, &res.path, res.is_cache, loc, p);
    let display_path = shorten_home(Path::new(&res.path));

    let mut row = div()
        .id(("uninstall-res-row", res_id))
        .px(px(8.0))
        .py(px(6.0))
        .rounded(px(7.0))
        .bg(if checked {
            p.surface_selected
        } else {
            p.surface
        })
        .border_1()
        .border_color(if checked { p.accent } else { p.border })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .when(is_shared, |d| d.opacity(0.65))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap(px(7.0))
                .child(checkbox(checked, p))
                .child(badge(cat_label, cat_bg, cat_fg))
                .when(is_shared, |d| {
                    d.child(badge(
                        pick_for(loc, "共享保留", "Shared"),
                        p.warning_soft,
                        p.warning,
                    ))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .text_color(if is_shared {
                            p.text_subtle
                        } else {
                            p.text_muted
                        })
                        .truncate()
                        .child(display_path),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_muted)
                .child(format_size(res.size_bytes)),
        );

    if !is_shared {
        row = row
            .cursor_pointer()
            .hover(|s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(app) = this.apps.iter_mut().find(|a| a.id == app_id)
                    && let Some(item) = app.residuals.iter_mut().find(|r| r.id == res_id)
                {
                    item.selected = !item.selected;
                    set_active_preset(app_id, None);
                    cx.notify();
                }
            }));
    }
    row.into_any_element()
}

pub(crate) struct ResidualPickerProps<'a> {
    pub(crate) app_id: usize,
    pub(crate) residuals: &'a [ResidualFile],
    pub(crate) shared_paths: &'a HashSet<String>,
    pub(crate) summary: UninstallResidualSummary,
    pub(crate) state: UninstallModalExtraState,
}

pub(crate) fn render_residual_picker_section(
    props: ResidualPickerProps<'_>,
    p: Palette,
    loc: Locale,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let ResidualPickerProps {
        app_id,
        residuals,
        shared_paths,
        summary,
        state,
    } = props;
    let backup_enabled = summary.backupable_config_count > 0;
    let backup_checked = backup_enabled && state.backup_before_uninstall;

    let mut backup_row = div()
        .id("uninstall-backup-config-toggle")
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(9.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(if backup_checked { p.accent } else { p.border })
        .flex()
        .items_start()
        .gap(px(9.0))
        .when(!backup_enabled, |d| d.opacity(0.6))
        .child(div().pt(px(2.0)).child(checkbox(backup_checked, p)))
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
                        .text_color(if backup_enabled { p.text } else { p.text_muted })
                        .child(pick_for(
                            loc,
                            "卸载前备份用户配置到保险箱",
                            "Backup config before uninstall",
                        )),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.text_subtle)
                        .child(backup_toggle_hint(loc, summary)),
                ),
        );
    if backup_enabled {
        backup_row = backup_row
            .cursor_pointer()
            .hover(|s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |_, _, _, cx| {
                toggle_backup_before_uninstall(app_id);
                cx.notify();
            }));
    }

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(pick_for(loc, "残留处理预设", "Residual Presets")),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_subtle)
                        .child(format_summary_counter(loc, residuals.len(), summary)),
                ),
        )
        .child(render_preset_pills(
            app_id,
            !residuals.is_empty(),
            state.active_preset,
            p,
            loc,
            cx,
        ))
        .child(if residuals.is_empty() {
            div()
                .px(px(10.0))
                .py(px(9.0))
                .rounded(px(9.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border)
                .text_size(px(11.0))
                .text_color(p.text_subtle)
                .child(pick_for(
                    loc,
                    "未检测到关联残留文件，将仅卸载应用本体。",
                    "No associated residuals found; only the app bundle will be removed.",
                ))
                .into_any_element()
        } else {
            div()
                .id("uninstall-residuals-scroll")
                .max_h(px(180.0))
                .overflow_y_scroll()
                .rounded(px(9.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border)
                .p(px(6.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(residuals.iter().map(|res| {
                    let is_shared = shared_paths.contains(&res.path);
                    render_residual_row(app_id, res, is_shared, p, loc, cx)
                }))
                .into_any_element()
        })
        .child(backup_row)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;
    use appcycle_core::residuals::uninstall_plan::summarize_uninstall_residuals;
    use appcycle_core::{AppSource, Arch};

    fn mk_res(id: usize, cat: &str, path: &str, sz: u64, selected: bool) -> ResidualFile {
        ResidualFile {
            id,
            category: cat.to_string(),
            path: path.to_string(),
            size_bytes: sz,
            is_cache: cat == "Caches" || cat == "Logs",
            selected,
            shared_with: Vec::new(),
        }
    }

    fn mk_app(id: usize, residuals: Vec<ResidualFile>) -> AppEntry {
        AppEntry {
            id,
            name: format!("App{}", id),
            icon_text: "A".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: format!("com.demo.app{}", id),
            version: "1.0".into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: String::new(),
            path: format!("/Applications/App{}.app", id),
            binary_size_bytes: 1_000,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals,
        }
    }

    #[test]
    fn total_reclaim_bytes_sums_binary_non_shared_residuals_and_selected_related_apps() {
        let residuals = vec![
            mk_res(1, "Caches", "~/Library/Caches/com.demo.app", 1_000, true),
            mk_res(
                2,
                "Preferences",
                "~/Library/Preferences/com.demo.app.plist",
                500,
                false,
            ),
            mk_res(
                3,
                "Application Support",
                "~/Library/Application Support/SharedSuite",
                9_000,
                true,
            ),
        ];
        let shared = HashSet::from(["~/Library/Application Support/SharedSuite".to_string()]);
        let summary = summarize_uninstall_residuals(&residuals, &shared);
        assert_eq!(summary.selected_bytes, 1_000);

        let related_apps = vec![
            (10, "Helper".to_string(), 2_500),
            (11, "Updater".to_string(), 700),
        ];
        let related_selected = HashSet::from([10]);
        let total = compute_total_reclaim_bytes(
            10_000,
            summary.selected_bytes,
            &related_apps,
            &related_selected,
        );
        assert_eq!(total, 10_000 + 1_000 + 2_500);
    }

    #[test]
    fn extra_state_resets_on_app_switch_and_explicit_reset() {
        reset_uninstall_modal_extra_state();
        sync_modal_extra_state(100);
        assert!(!is_backup_enabled_for_app(100));

        toggle_backup_before_uninstall(100);
        set_active_preset(100, Some(UninstallResidualPreset::KeepConfig));
        assert!(is_backup_enabled_for_app(100));
        assert_eq!(
            current_extra_state(100).active_preset,
            Some(UninstallResidualPreset::KeepConfig)
        );

        sync_modal_extra_state(200);
        assert!(!is_backup_enabled_for_app(200));
        assert_eq!(current_extra_state(200).active_preset, None);

        toggle_backup_before_uninstall(200);
        assert!(is_backup_enabled_for_app(200));
        reset_uninstall_modal_extra_state();
        assert!(!is_backup_enabled_for_app(200));
    }

    #[test]
    fn compute_shared_paths_excludes_apps_queued_for_removal() {
        let apps = vec![
            mk_app(
                1,
                vec![mk_res(
                    1,
                    "Application Support",
                    "~/Library/Application Support/SharedSuite",
                    100,
                    false,
                )],
            ),
            mk_app(
                2,
                vec![
                    mk_res(
                        2,
                        "Application Support",
                        "~/Library/Application Support/SharedSuite",
                        100,
                        false,
                    ),
                    mk_res(3, "Caches", "~/Library/Caches/App2", 50, true),
                ],
            ),
        ];

        let keep_app2 = compute_shared_paths(&apps, &[1]);
        assert!(keep_app2.contains("~/Library/Application Support/SharedSuite"));

        let remove_both = compute_shared_paths(&apps, &[1, 2]);
        assert!(!remove_both.contains("~/Library/Application Support/SharedSuite"));
    }

    #[test]
    fn category_short_badge_and_backup_messages_align_bilingually() {
        let p = Palette::for_mode(ThemeMode::Dark);
        let cases = [
            (
                "Preferences",
                "~/Library/Preferences/a.plist",
                false,
                "配置",
                "Config",
            ),
            (
                "Application Support",
                "~/Library/Application Support/A",
                false,
                "数据",
                "Data",
            ),
            ("Caches", "~/Library/Caches/A", true, "缓存", "Cache"),
            ("Logs", "~/Library/Logs/A", true, "日志", "Logs"),
            (
                "Saved Application State",
                "~/Library/Saved Application State/A",
                true,
                "状态",
                "State",
            ),
        ];
        for (cat, path, is_cache, zh, en) in cases {
            assert_eq!(
                category_short_badge(cat, path, is_cache, Locale::ZhHans, p).0,
                zh
            );
            assert_eq!(
                category_short_badge(cat, path, is_cache, Locale::En, p).0,
                en
            );
        }

        assert!(
            uninstall_backup_failed_toast(Locale::ZhHans, "Demo", "disk full").contains("已中止")
        );
        assert!(uninstall_backup_failed_toast(Locale::En, "Demo", "disk full").contains("aborted"));
        assert!(
            uninstall_history_detail_with_backup(Locale::ZhHans, true, 2, Some("~/b"))
                .contains("已备份配置至 ~/b")
        );
        assert!(
            uninstall_history_detail_with_backup(Locale::En, true, 2, Some("~/b"))
                .contains("Config backed up to ~/b")
        );
        assert!(
            uninstall_done_with_backup_toast(Locale::ZhHans, true, "Demo", "10 MB", Some("~/b"))
                .contains("配置已备份至保险箱")
        );
        assert!(
            uninstall_done_with_backup_toast(Locale::En, true, "Demo", "10 MB", Some("~/b"))
                .contains("Config backed up to vault")
        );
    }
}
