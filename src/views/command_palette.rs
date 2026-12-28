use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementInputHandler, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, canvas, div, px,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{Locale, current_locale, pick_for, runtime as i18n_rt};
use crate::runtime_actions::{RuntimeSubTab, SingleKillFollowUp, SingleProcTarget};
use crate::search_ime::ActiveTextSlot;
use crate::search_input::clamp_char_boundary;
use crate::theme::ThemeMode;
use crate::ui::app_icon;
use crate::views::roadmap_state::{CleanupSubTab, DiscoverSubTab, SettingsSubTab, StartupSubTab};
use crate::views::shortcuts_modal::keycap;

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
    OpenTrayPopover,
    OpenMigration,
    OpenBrewHub,
    OpenPurge,
    OpenSpaceLens,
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

fn global_command_actions() -> [PaletteAction; 20] {
    [
        PaletteAction::Rescan,
        PaletteAction::Navigate(NavSection::Discover),
        PaletteAction::Navigate(NavSection::Updates),
        PaletteAction::Navigate(NavSection::Cleanup),
        PaletteAction::Navigate(NavSection::Startup),
        PaletteAction::Navigate(NavSection::Runtime),
        PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, None),
        PaletteAction::OpenRuntimeTab(RuntimeSubTab::Orphans, None),
        PaletteAction::OpenTrayPopover,
        PaletteAction::Navigate(NavSection::History),
        PaletteAction::Navigate(NavSection::Settings),
        PaletteAction::ToggleTheme,
        PaletteAction::OpenMigration,
        PaletteAction::OpenBrewHub,
        PaletteAction::OpenPurge,
        PaletteAction::OpenSpaceLens,
        PaletteAction::OpenExtensions,
        PaletteAction::OpenDefaultApps,
        PaletteAction::ToggleConsole,
        PaletteAction::OpenShortcuts,
    ]
}

/// 纯函数：按中英双语关键词检索内置全局命令，并依据 `loc` 渲染标题、副标题与分类标签。
pub(crate) fn match_global_commands(loc: Locale, query: &str) -> Vec<PaletteItem> {
    let q = query.trim().to_lowercase();
    i18n_rt::GLOBAL_CMD_TEXTS
        .iter()
        .zip(global_command_actions())
        .filter(|(spec, _)| spec.matches_query(&q))
        .map(|(spec, action)| PaletteItem {
            title: spec.title(loc).to_string(),
            subtitle: spec.subtitle(loc).to_string(),
            tag: spec.tag(loc),
            icon: None,
            action,
        })
        .collect()
}

impl AppCycleView {
    pub(crate) fn command_palette_items(&self) -> Vec<PaletteItem> {
        let loc = current_locale();
        let q_raw = self.command_query.trim();
        let q = q_raw.to_lowercase();
        let mut items = Vec::new();

        // `:3000` / `port 3000` / `端口 3000` / 纯端口号秒查杀：按需毫秒级直读内核监听 Socket FD
        let port_needle = q
            .strip_prefix(':')
            .or_else(|| q.strip_prefix("port "))
            .or_else(|| q.strip_prefix("端口 "))
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
            .or_else(|| {
                (q.len() >= 2 && q.len() <= 5 && q.chars().all(|c| c.is_ascii_digit()))
                    .then_some(q.as_str())
            });
        if let Some(p_digits) = port_needle {
            let mut hit_any = false;
            for pt in self
                .runtime
                .snapshot
                .ports
                .iter()
                .filter(|pt| pt.port.to_string().contains(p_digits))
                .take(6)
            {
                hit_any = true;
                let addr_loc = pt
                    .project_cwd
                    .clone()
                    .unwrap_or_else(|| pt.bind_addr.clone());
                if !pt.is_protected {
                    items.push(PaletteItem {
                        title: i18n_rt::palette_release_port_title(
                            loc,
                            pt.port,
                            &pt.process_name,
                            pt.pid,
                        ),
                        subtitle: format!(
                            "{} {} · {}",
                            pt.protocol.label(),
                            pt.bind_addr,
                            addr_loc
                        ),
                        tag: pick_for(loc, "端口查杀", "Kill Port"),
                        icon: None,
                        action: PaletteAction::ReleasePort {
                            port: pt.port,
                            pid: pt.pid,
                            start_tvsec: pt.start_tvsec,
                            exe_path: pt.exe_path.clone(),
                            proc_name: pt.process_name.clone(),
                            force: false,
                        },
                    });
                }
                items.push(PaletteItem {
                    title: i18n_rt::palette_inspect_port_title(loc, pt.port, &pt.process_name),
                    subtitle: i18n_rt::palette_inspect_port_sub(loc, pt.port),
                    tag: pick_for(loc, "端口", "Port"),
                    icon: None,
                    action: PaletteAction::OpenRuntimeTab(
                        RuntimeSubTab::Ports,
                        Some(pt.port.to_string()),
                    ),
                });
            }
            if !hit_any && q_raw.starts_with(':') {
                items.push(PaletteItem {
                    title: i18n_rt::palette_port_idle_title(loc, p_digits),
                    subtitle: pick_for(
                        loc,
                        "回车前往「运行监控 -> 本地端口雷达」查看本机全部活跃端口",
                        "Press Enter to view all active ports in Runtime -> Port Inspector",
                    )
                    .into(),
                    tag: pick_for(loc, "空闲", "Idle"),
                    icon: None,
                    action: PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, None),
                });
            }
        }

        items.extend(match_global_commands(loc, q_raw));

        let app_limit = if q.is_empty() { 5 } else { 10 };
        let mut matched_apps = 0usize;
        for app in &self.apps {
            if matched_apps >= app_limit {
                break;
            }
            if !q.is_empty()
                && !app.name.to_lowercase().contains(&q)
                && !app.bundle_id.to_lowercase().contains(&q)
            {
                continue;
            }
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
            matched_apps += 1;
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
                        let ime_entity = cx.entity().clone();
                        let ime_focus = self.focus_handle.clone();
                        let text_content: AnyElement = if self.command_query.is_empty() {
                            div()
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .w(px(1.5))
                                        .h(px(16.0))
                                        .mr(px(2.0))
                                        .bg(p.accent)
                                        .flex_shrink_0(),
                                )
                                .child(div().text_size(px(14.0)).text_color(p.text_subtle).child(
                                    pick_for(
                                        loc,
                                        "输入动作、应用名或 :端口号（如 :3000）…",
                                        "Type a command, app name, or :port (e.g. :3000)…",
                                    ),
                                ))
                                .into_any_element()
                        } else if self.is_slot_selected_all(ActiveTextSlot::CommandPalette) {
                            div()
                                .flex()
                                .items_center()
                                .px(px(2.0))
                                .rounded(px(3.0))
                                .bg(p.accent_soft)
                                .text_size(px(14.0))
                                .text_color(p.text)
                                .child(self.command_query.clone())
                                .into_any_element()
                        } else if let Some(marked) = self.command_marked_range.clone() {
                            let s = &self.command_query;
                            let start = clamp_char_boundary(s, marked.start);
                            let end = clamp_char_boundary(s, marked.end).max(start);
                            let before = s[..start].to_string();
                            let comp = s[start..end].to_string();
                            let after = s[end..].to_string();
                            div()
                                .flex()
                                .items_center()
                                .text_size(px(14.0))
                                .text_color(p.text)
                                .when(!before.is_empty(), |d| d.child(before))
                                .child(
                                    div()
                                        .border_b_1()
                                        .border_color(p.accent)
                                        .text_color(p.text)
                                        .child(comp),
                                )
                                .when(!after.is_empty(), |d| d.child(after))
                                .into_any_element()
                        } else {
                            let s = &self.command_query;
                            let cur = clamp_char_boundary(s, self.command_cursor);
                            let before = s[..cur].to_string();
                            let after = s[cur..].to_string();
                            div()
                                .flex()
                                .items_center()
                                .text_size(px(14.0))
                                .text_color(p.text)
                                .when(!before.is_empty(), |d| d.child(before))
                                .child(div().w(px(1.5)).h(px(16.0)).bg(p.accent).flex_shrink_0())
                                .when(!after.is_empty(), |d| d.child(after))
                                .into_any_element()
                        };

                        div()
                            .relative()
                            .px(px(16.0))
                            .py(px(12.0))
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, cx| {
                                        window.handle_input(
                                            &ime_focus,
                                            ElementInputHandler::new(bounds, ime_entity),
                                            cx,
                                        );
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(div().flex_1().min_w(px(0.0)).child(text_content))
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
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(pick_for(
                                loc,
                                "↑↓ 选择 · Enter 执行 · Backspace 删除",
                                "↑↓ Select · Enter Run · Backspace Delete",
                            ))
                            .child(pick_for(loc, "⌘ K 切换", "⌘ K Toggle")),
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
        assert_eq!(all_en.len(), i18n_rt::GLOBAL_CMD_TEXTS.len());
        for item in all_en {
            assert!(!has_cjk(&item.title), "CJK in EN title: {}", item.title);
            assert!(
                !has_cjk(&item.subtitle),
                "CJK in EN subtitle: {}",
                item.subtitle
            );
            assert!(!has_cjk(item.tag), "CJK in EN tag: {}", item.tag);
        }
    }
}
