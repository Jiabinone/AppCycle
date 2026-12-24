use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementInputHandler, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, canvas, div, px,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::search_input::clamp_char_boundary;
use crate::theme::ThemeMode;
use crate::ui::app_icon;
use crate::views::shortcuts_modal::keycap;

#[derive(Clone)]
pub(crate) enum PaletteAction {
    Navigate(NavSection),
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
        let q = self.command_query.trim().to_lowercase();
        let mut items = Vec::new();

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
                                        .child("输入动作名称或应用名（支持中文拼音）…"),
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
