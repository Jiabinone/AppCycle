use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementInputHandler, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, canvas, div, px,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::runtime_actions::{RuntimeSubTab, SingleKillFollowUp, SingleProcTarget};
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

impl AppCycleView {
    pub(crate) fn command_palette_items(&self) -> Vec<PaletteItem> {
        let q_raw = self.command_query.trim();
        let q = q_raw.to_lowercase();
        let mut items = Vec::new();

        // `:3000` / `port 3000` / 纯端口号秒查杀：按需毫秒级直读内核监听 Socket FD
        let port_needle = q
            .strip_prefix(':')
            .or_else(|| q.strip_prefix("port "))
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
                let loc = pt
                    .project_cwd
                    .clone()
                    .unwrap_or_else(|| pt.bind_addr.clone());
                if !pt.is_protected {
                    items.push(PaletteItem {
                        title: format!(
                            "释放端口 :{} · {} (PID {})",
                            pt.port, pt.process_name, pt.pid
                        ),
                        subtitle: format!("{} {} · {}", pt.protocol.label(), pt.bind_addr, loc),
                        tag: "端口查杀",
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
                    title: format!("在端口雷达中查看 :{} ({})", pt.port, pt.process_name),
                    subtitle: format!("打开运行监控 -> 本地端口雷达并筛选 :{}", pt.port),
                    tag: "端口",
                    icon: None,
                    action: PaletteAction::OpenRuntimeTab(
                        RuntimeSubTab::Ports,
                        Some(pt.port.to_string()),
                    ),
                });
            }
            if !hit_any && q_raw.starts_with(':') {
                items.push(PaletteItem {
                    title: format!("端口 :{} 当前无监听进程", p_digits),
                    subtitle: "回车前往「运行监控 -> 本地端口雷达」查看本机全部活跃端口".into(),
                    tag: "空闲",
                    icon: None,
                    action: PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, None),
                });
            }
        }

        let globals = vec![
            (
                "重新扫描本机应用",
                "刷新应用列表、更新与清理建议",
                "动作",
                PaletteAction::Rescan,
            ),
            (
                "前往 发现软件",
                "多源搜索并安装 Cask / CLI / GitHub / 自定义软件",
                "导航",
                PaletteAction::Navigate(NavSection::Discover),
            ),
            (
                "前往 软件更新",
                "查看 Homebrew / App Store / Sparkle 更新",
                "导航",
                PaletteAction::Navigate(NavSection::Updates),
            ),
            (
                "前往 深度清理",
                "扫描缓存、孤儿残留与安装包",
                "导航",
                PaletteAction::Navigate(NavSection::Cleanup),
            ),
            (
                "前往 自启动项",
                "管理 LaunchAgents 与系统 Daemon",
                "导航",
                PaletteAction::Navigate(NavSection::Startup),
            ),
            (
                "前往 运行监控",
                "实时查看统一内存压力、应用家族进程总账与冻结治理",
                "导航",
                PaletteAction::Navigate(NavSection::Runtime),
            ),
            (
                "本地端口雷达 (Port Inspector)",
                "零 lsof 秒查并释放 :3000 / :5173 / :8080 等占用端口",
                "端口",
                PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, None),
            ),
            (
                "孤儿与后台暗桩进程排查",
                "揪出已卸载残余进程与主软件未打开的常驻后台守护",
                "监控",
                PaletteAction::OpenRuntimeTab(RuntimeSubTab::Orphans, None),
            ),
            (
                "打开 菜单栏快捷状态面板 (Popover)",
                "在菜单栏下方弹出统一内存、空间与待更新快捷浮窗",
                "托盘",
                PaletteAction::OpenTrayPopover,
            ),
            (
                "前往 操作记录",
                "查看清理、卸载与配置变更历史",
                "导航",
                PaletteAction::Navigate(NavSection::History),
            ),
            (
                "前往 设置",
                "调整常驻托盘、安全策略与快捷键",
                "导航",
                PaletteAction::Navigate(NavSection::Settings),
            ),
            (
                "切换 深色 / 浅色主题",
                "立即切换界面外观模式",
                "外观",
                PaletteAction::ToggleTheme,
            ),
            (
                "换机迁移 · Brewfile 导入与导出",
                "导出当前软件栈 Brewfile 或导入差异安装",
                "迁移",
                PaletteAction::OpenMigration,
            ),
            (
                "打开 Homebrew 深度控制台",
                "查看 leaves 主动包、孤儿依赖 autoremove 与服务启停",
                "Brew",
                PaletteAction::OpenBrewHub,
            ),
            (
                "项目构建产物清理 (Project Purge)",
                "扫描 node_modules / target / .venv / Pods 释放数十 GB",
                "清理",
                PaletteAction::OpenPurge,
            ),
            (
                "空间透视 (Space Lens)",
                "图形化 Treemap 钻取目录真实物理磁盘占用",
                "空间",
                PaletteAction::OpenSpaceLens,
            ),
            (
                "系统扩展与浏览器插件管理",
                "查看 systemextensions / pluginkit / 浏览器扩展",
                "扩展",
                PaletteAction::OpenExtensions,
            ),
            (
                "默认打开方式管理",
                "一键切换浏览器、Markdown、JSON 与 PDF 默认应用",
                "系统",
                PaletteAction::OpenDefaultApps,
            ),
            (
                "展开 / 收起实时控制台日志 (Console)",
                "查看 brew 升级、迁移与工具链原始终端输出",
                "日志",
                PaletteAction::ToggleConsole,
            ),
            (
                "打开 快捷键速查",
                "查看所有应用内效率快捷键",
                "帮助",
                PaletteAction::OpenShortcuts,
            ),
        ];

        for (title, sub, tag, action) in globals {
            if q.is_empty() || title.to_lowercase().contains(&q) || sub.to_lowercase().contains(&q)
            {
                items.push(PaletteItem {
                    title: title.to_string(),
                    subtitle: sub.to_string(),
                    tag,
                    icon: None,
                    action,
                });
            }
        }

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
                tag: "应用",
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
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .text_color(p.text_subtle)
                                        .child("输入动作、应用名或 :端口号（如 :3000）…"),
                                )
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
                                        .child("没有匹配的命令或应用"),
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
                            .child("↑↓ 选择 · Enter 执行 · Backspace 删除")
                            .child("⌘ K 切换"),
                    ),
            )
    }
}
