use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::{AppCycleView, NavSection};
#[cfg(test)]
use crate::i18n::runtime as i18n_rt;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::runtime_actions::{RuntimeSubTab, SingleKillFollowUp, SingleProcTarget};
use crate::search_ime::ActiveTextSlot;
use crate::text_input_ui::TextSurfaceConfig;
use crate::theme::ThemeMode;
use crate::ui::app_icon;
use crate::views::roadmap_state::{
    CleanupSubTab, DiscoverSubTab, HistorySubTab, SettingsSubTab, StartupSubTab,
};
use crate::views::shortcuts_modal::keycap;

#[path = "command_palette_actions.rs"]
mod actions;
pub(crate) use actions::match_global_commands;

#[derive(Clone)]
pub(crate) enum PaletteAction {
    Navigate(NavSection),
    OpenRuntimeTab(RuntimeSubTab, Option<String>),
    ReleasePort {
        port: u16,
        pid: u32,
        start_tvsec: u64,
        exe_path: String,
        proc_name: String,
        force: bool,
    },
    ToggleFreezeFamily {
        family_key: String,
    },
    RevealAppInFinder {
        path: String,
        name: String,
    },
    RunDoctorCopyReport,
    CheckUpdatesNow,
    OpenTrayPopover,
    OpenMigration,
    OpenBrewHub,
    OpenPurge,
    OpenSpaceLens,
    OpenLargeFiles,
    OpenApfsSnapshots,
    OpenUniversalSlim,
    OpenStorageTrend,
    OpenSecurityAudit,
    OpenSystemDoctor,
    OpenExtensions,
    OpenDefaultApps,
    ToggleConsole,
    Rescan,
    ToggleTheme,
    OpenShortcuts,
    OpenApp(usize),
}

#[derive(Clone)]
pub(crate) struct PaletteItem {
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) tag: &'static str,
    pub(crate) icon: Option<(Option<std::path::PathBuf>, String, u32)>,
    pub(crate) action: PaletteAction,
}

impl AppCycleView {
    pub(crate) fn command_palette_items(&self) -> Vec<PaletteItem> {
        let loc = current_locale();
        let q_raw = self.command_query.trim();
        let q = q_raw.to_lowercase();
        let mut items = Vec::new();

        if let Some(intent) = actions::parse_prefix_intent(q_raw) {
            match intent {
                actions::PalettePrefixIntent::Freeze(needle) => {
                    if self.runtime.snapshot.families.is_empty() {
                        items.push(actions::empty_runtime_snapshot_item(
                            loc,
                            self.runtime.sampling,
                            false,
                        ));
                    } else {
                        items.extend(actions::build_freeze_or_resume_items(
                            &self.runtime.snapshot.families,
                            &needle,
                            false,
                            loc,
                        ));
                    }
                }
                actions::PalettePrefixIntent::Resume(needle) => {
                    if self.runtime.snapshot.families.is_empty() {
                        items.push(actions::empty_runtime_snapshot_item(
                            loc,
                            self.runtime.sampling,
                            true,
                        ));
                    } else {
                        items.extend(actions::build_freeze_or_resume_items(
                            &self.runtime.snapshot.families,
                            &needle,
                            true,
                            loc,
                        ));
                    }
                }
                actions::PalettePrefixIntent::RevealApp(needle) => {
                    items.extend(actions::build_reveal_app_items(&self.apps, &needle, loc));
                }
            }
        }

        items.extend(actions::build_port_items(
            &self.runtime.snapshot.ports,
            q_raw,
            loc,
        ));
        items.extend(actions::match_power_global_commands(loc, q_raw));
        items.extend(match_global_commands(loc, q_raw));

        let app_limit = if q.is_empty() { 5 } else { 10 };
        for app in self
            .apps
            .iter()
            .filter(|a| {
                q.is_empty()
                    || a.name.to_lowercase().contains(&q)
                    || a.bundle_id.to_lowercase().contains(&q)
            })
            .take(app_limit)
        {
            items.push(PaletteItem {
                title: app.name.clone(),
                subtitle: format!("{} · v{}", app.bundle_id, app.version),
                tag: pick_for(loc, "应用", "App"),
                icon: Some((
                    app.icon_png_path.clone(),
                    app.icon_text.clone(),
                    app.icon_color,
                )),
                action: PaletteAction::OpenApp(app.id),
            });
        }

        items
    }

    pub(crate) fn execute_palette_action(&mut self, action: PaletteAction, cx: &mut Context<Self>) {
        self.command_palette_open = false;
        self.command_query.clear();
        self.command_cursor = 0;
        self.command_marked_range = None;
        self.command_selected = 0;
        match action {
            PaletteAction::Navigate(nav) => {
                self.nav = nav;
                if nav == NavSection::Runtime {
                    self.refresh_runtime_now(true, cx);
                }
                cx.notify();
            }
            PaletteAction::OpenRuntimeTab(tab, filter_q) => {
                self.nav = NavSection::Runtime;
                self.runtime.tab = tab;
                self.runtime.search.clear();
                if let Some(fq) = filter_q {
                    self.runtime.search.paste_clean(&fq);
                }
                if tab == RuntimeSubTab::SleepBlockers {
                    self.trigger_refresh_sleep_blockers(cx);
                }
                self.refresh_runtime_now(tab == RuntimeSubTab::Ports, cx);
                cx.notify();
            }
            PaletteAction::ReleasePort {
                port,
                pid,
                start_tvsec,
                exe_path,
                proc_name,
                force,
            } => {
                self.action_terminate_single_pid(
                    SingleProcTarget {
                        pid,
                        start_tvsec,
                        exe_path,
                        proc_name,
                    },
                    force,
                    SingleKillFollowUp::ReleasePort(port),
                    cx,
                );
            }
            PaletteAction::ToggleFreezeFamily { family_key } => {
                self.action_toggle_freeze_family(family_key, cx);
            }
            PaletteAction::RevealAppInFinder { path, name } => {
                let loc = current_locale();
                match appcycle_core::trash::reveal_in_finder(&path) {
                    Ok(()) => self.set_toast(
                        match loc {
                            Locale::ZhHans => format!("已在 Finder 中定位 {}（{}）", name, path),
                            Locale::En => format!("Revealed {} in Finder ({})", name, path),
                        },
                        cx,
                    ),
                    Err(e) => self.set_toast(e, cx),
                }
            }
            PaletteAction::RunDoctorCopyReport => {
                let loc = current_locale();
                self.set_toast(
                    pick_for(
                        loc,
                        "正在后台运行全机健康体检…",
                        "Running system health check in background…",
                    ),
                    cx,
                );
                let settings = self.settings.clone();
                cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move {
                            let report = appcycle_core::doctor::run_system_doctor(&settings);
                            let md = appcycle_core::doctor::render_doctor_markdown(&report, loc);
                            let copy_res = appcycle_core::console_log::copy_text_to_clipboard(&md);
                            (report.score, report.findings.len(), copy_res)
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        let loc = current_locale();
                        let (score, issues, copy_res) = res;
                        let msg = match copy_res {
                            Ok(()) => match loc {
                                Locale::ZhHans => format!(
                                    "全机体检完成：健康分 {}/100（发现 {} 项）· Markdown 报告已复制到剪贴板",
                                    score, issues
                                ),
                                Locale::En => format!(
                                    "System Doctor complete: {}/100 ({} {}) · Markdown report copied",
                                    score,
                                    issues,
                                    if issues == 1 { "finding" } else { "findings" }
                                ),
                            },
                            Err(e) => match loc {
                                Locale::ZhHans => format!(
                                    "全机体检完成（{}/100，{} 项），但复制剪贴板失败：{}",
                                    score, issues, e
                                ),
                                Locale::En => format!(
                                    "Doctor complete ({}/100, {} findings), clipboard copy failed: {}",
                                    score, issues, e
                                ),
                            },
                        };
                        view.set_toast(msg, cx);
                    });
                })
                .detach();
            }
            PaletteAction::CheckUpdatesNow => {
                self.nav = NavSection::Updates;
                self.trigger_manual_update_check(cx);
                cx.notify();
            }
            PaletteAction::OpenTrayPopover => {
                cx.defer(|cx| {
                    crate::open_or_toggle_tray_popover(cx);
                });
            }
            PaletteAction::OpenMigration => {
                self.open_migration_modal(cx);
            }
            PaletteAction::OpenBrewHub => {
                self.nav = NavSection::Discover;
                self.roadmap.discover_tab = DiscoverSubTab::BrewHub;
                if self.roadmap.brew_hub.inventory.is_none() {
                    self.refresh_brew_hub(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenPurge => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::ProjectPurge;
                if !self.roadmap.purge.scanned_once {
                    self.trigger_purge_scan(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenSpaceLens => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::SpaceLens;
                if self.roadmap.space.snapshot.is_none() {
                    self.trigger_space_scan("~".into(), cx);
                }
                cx.notify();
            }
            PaletteAction::OpenLargeFiles => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::LargeFiles;
                if !self.roadmap.large_files.scanned_once {
                    self.trigger_large_files_scan(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenApfsSnapshots => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::ApfsSnapshots;
                if !self.roadmap.apfs_snapshots.scanned_once {
                    self.trigger_apfs_snapshots_scan(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenUniversalSlim => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::UniversalSlim;
                if !self.roadmap.universal_slim.scanned_once {
                    self.trigger_universal_slim_scan(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenStorageTrend => {
                self.nav = NavSection::History;
                self.roadmap.history_tab = HistorySubTab::StorageTrend;
                if !self.roadmap.storage_trend.loaded_once {
                    self.trigger_load_storage_trend(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenSecurityAudit => {
                self.nav = NavSection::Settings;
                self.roadmap.settings_tab = SettingsSubTab::SecurityAudit;
                cx.notify();
            }
            PaletteAction::OpenSystemDoctor => {
                self.nav = NavSection::Settings;
                self.roadmap.settings_tab = SettingsSubTab::SystemDoctor;
                if !self.roadmap.doctor.scanned_once && !self.roadmap.doctor.loading {
                    self.trigger_system_doctor(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenExtensions => {
                self.nav = NavSection::Startup;
                self.roadmap.startup_tab = StartupSubTab::Extensions;
                if self.roadmap.extensions.is_empty() {
                    self.refresh_extensions(cx);
                }
                cx.notify();
            }
            PaletteAction::OpenDefaultApps => {
                self.nav = NavSection::Settings;
                self.roadmap.settings_tab = SettingsSubTab::DefaultApps;
                if self.roadmap.default_apps.is_empty() {
                    self.refresh_default_apps(cx);
                }
                cx.notify();
            }
            PaletteAction::ToggleConsole => {
                self.roadmap.console_open = !self.roadmap.console_open;
                cx.notify();
            }
            PaletteAction::Rescan => {
                if !self.scanning {
                    self.trigger_scan(cx);
                }
            }
            PaletteAction::ToggleTheme => {
                self.theme = match self.theme {
                    ThemeMode::Dark => ThemeMode::Light,
                    ThemeMode::Light => ThemeMode::Dark,
                };
                self.settings.dark_mode = self.theme == ThemeMode::Dark;
                self.save_settings(cx);
            }
            PaletteAction::OpenShortcuts => {
                self.shortcuts_modal_open = true;
                cx.notify();
            }
            PaletteAction::OpenApp(id) => {
                self.focus_app_in_list(id, true, cx);
            }
        }
    }

    pub(crate) fn render_command_palette(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let items = self.command_palette_items();
        let sel = if items.is_empty() {
            0
        } else {
            self.command_selected.min(items.len() - 1)
        };

        div()
            .id("cmd-palette-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .justify_center()
            .pt(px(90.0))
            .on_scroll(|_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.command_palette_open = false;
                this.command_query.clear();
                this.command_cursor = 0;
                this.command_marked_range = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("cmd-palette-card")
                    .occlude()
                    .w(px(560.0))
                    .max_h(px(460.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child({
                        let palette_surface = self.render_text_surface(
                            TextSurfaceConfig {
                                id: "cmd-palette-surface".into(),
                                slot: ActiveTextSlot::CommandPalette,
                                text: self.command_query.clone(),
                                placeholder: pick_for(
                                    loc,
                                    "输入动作、应用名，或 :3000 · freeze · reveal · doctor…",
                                    "Type a command, app, or :3000 · freeze · reveal · doctor…",
                                )
                                .to_string(),
                                font_size: 14.0,
                                focused: true,
                                masked: false,
                                selection: self.selection_for_slot(ActiveTextSlot::CommandPalette),
                                marked_range: self.command_marked_range.clone(),
                            },
                            cx,
                        );

                        div()
                            .relative()
                            .h(px(46.0))
                            .px(px(16.0))
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(palette_surface)
                            .child(keycap("Esc", p))
                    })
                    .child(
                        div()
                            .id("cmd-palette-list")
                            .flex_1()
                            .overflow_y_scroll()
                            .p(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .when(items.is_empty(), |d| {
                                d.child(
                                    div()
                                        .p(px(24.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(12.0))
                                        .text_color(p.text_subtle)
                                        .child(pick_for(
                                            loc,
                                            "没有匹配的命令或应用",
                                            "No matching commands or apps",
                                        )),
                                )
                            })
                            .children(items.into_iter().enumerate().map(|(idx, item)| {
                                let is_sel = idx == sel;
                                let action = item.action;
                                div()
                                    .id(("cmd-item", idx))
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(if is_sel { p.accent_soft } else { p.surface })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.execute_palette_action(action.clone(), cx);
                                    }))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .when_some(item.icon, |d, (png, txt, col)| {
                                                d.child(app_icon(png, txt, col, 24.0))
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(1.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(if is_sel {
                                                                p.accent_text
                                                            } else {
                                                                p.text
                                                            })
                                                            .child(item.title),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .overflow_hidden()
                                                            .child(item.subtitle),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(5.0))
                                            .bg(p.surface_elevated)
                                            .text_size(px(10.0))
                                            .text_color(p.text_muted)
                                            .child(item.tag),
                                    )
                            })),
                    )
                    .child(
                        div()
                            .px(px(14.0))
                            .py(px(8.0))
                            .border_t_1()
                            .border_color(p.border)
                            .bg(p.surface_elevated)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .child(pick_for(
                                        loc,
                                        "↑↓ 选择 · Enter 执行 · :3000 端口 · freeze/resume · reveal · doctor",
                                        "↑↓ Select · Enter Run · :3000 port · freeze/resume · reveal · doctor",
                                    )),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .child(pick_for(loc, "⌘ K 切换", "⌘ K Toggle")),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_cjk(s: &str) -> bool {
        s.chars().any(|c| {
            ('\u{4E00}'..='\u{9FFF}').contains(&c) || ('\u{3400}'..='\u{4DBF}').contains(&c)
        })
    }

    #[test]
    fn bilingual_queries_match_core_commands_in_both_locales() {
        for loc in [Locale::ZhHans, Locale::En] {
            for q in ["设置", "settings"] {
                let hits = match_global_commands(loc, q);
                let item = hits
                    .iter()
                    .find(|i| matches!(i.action, PaletteAction::Navigate(NavSection::Settings)));
                assert!(
                    item.is_some(),
                    "query `{q}` should match Settings in {loc:?}"
                );
                if let Some(it) = item {
                    match loc {
                        Locale::ZhHans => {
                            assert_eq!(it.title, "前往 设置");
                            assert_eq!(it.tag, "导航");
                        }
                        Locale::En => {
                            assert_eq!(it.title, "Go to Settings");
                            assert_eq!(it.tag, "Nav");
                        }
                    }
                }
            }

            for q in ["清理", "cleanup"] {
                let hits = match_global_commands(loc, q);
                let item = hits
                    .iter()
                    .find(|i| matches!(i.action, PaletteAction::Navigate(NavSection::Cleanup)));
                assert!(
                    item.is_some(),
                    "query `{q}` should match Cleanup in {loc:?}"
                );
                if let Some(it) = item {
                    match loc {
                        Locale::ZhHans => assert_eq!(it.title, "前往 深度清理"),
                        Locale::En => assert_eq!(it.title, "Go to Cleanup"),
                    }
                }
            }

            for q in ["端口", "port"] {
                let hits = match_global_commands(loc, q);
                let item = hits.iter().find(|i| {
                    matches!(
                        i.action,
                        PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, None)
                    )
                });
                assert!(
                    item.is_some(),
                    "query `{q}` should match Port Inspector in {loc:?}"
                );
                if let Some(it) = item {
                    match loc {
                        Locale::ZhHans => assert_eq!(it.tag, "端口"),
                        Locale::En => {
                            assert_eq!(it.title, "Port Inspector");
                            assert_eq!(it.tag, "Port");
                        }
                    }
                }
            }

            for q in ["运行", "runtime"] {
                let hits = match_global_commands(loc, q);
                assert!(
                    hits.iter()
                        .any(|i| matches!(i.action, PaletteAction::Navigate(NavSection::Runtime))),
                    "query `{q}` should match Runtime in {loc:?}"
                );
            }

            for q in ["brew", "homebrew"] {
                let hits = match_global_commands(loc, q);
                assert!(
                    hits.iter()
                        .any(|i| matches!(i.action, PaletteAction::OpenBrewHub)),
                    "query `{q}` should match Homebrew Hub in {loc:?}"
                );
            }
        }
    }

    #[test]
    fn english_global_commands_contain_no_cjk_characters() {
        let all_en = match_global_commands(Locale::En, "");
        assert_eq!(
            all_en.len(),
            i18n_rt::GLOBAL_CMD_TEXTS.len() + crate::i18n::storage_trend::EVOLUTION_CMD_TEXTS.len()
        );
        for item in all_en {
            assert!(!has_cjk(&item.title), "CJK in EN title: {}", item.title);
            assert!(
                !has_cjk(&item.subtitle),
                "CJK in EN subtitle: {}",
                item.subtitle
            );
            assert!(!has_cjk(item.tag), "CJK in EN tag: {}", item.tag);
        }
        for q in [
            "大文件",
            "large",
            "apfs",
            "快照",
            "趋势",
            "trend",
            "审计",
            "audit",
        ] {
            assert!(
                !match_global_commands(Locale::ZhHans, q).is_empty(),
                "evolution palette query `{q}` should match"
            );
            assert!(
                !match_global_commands(Locale::En, q).is_empty(),
                "evolution palette query `{q}` should match in EN"
            );
        }
    }
}
