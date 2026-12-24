use appcycle_core::{deduped_total_bytes, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::app_view::NavSection;
use crate::theme::{Palette, ThemeMode};
use crate::ui::{badge, progress_bar};
use crate::views::roadmap_state::CleanupSubTab;

/// 菜单栏快捷状态浮窗（紧凑轻量 Popover，点击托盘随时唤出）。
pub struct TrayPopoverView;

impl TrayPopoverView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for TrayPopoverView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.try_global::<crate::GlobalTrayState>().cloned();
        let (
            theme_mode,
            app_count,
            managed_bytes,
            update_total_count,
            update_names,
            clean_bytes,
            scanning,
            vol,
        ) = state
            .as_ref()
            .and_then(|s| s.main_entity.borrow().clone())
            .map(|ent| {
                ent.read_with(cx, |v, _| {
                    let refs: Vec<_> = v.apps.iter().collect();
                    let managed = deduped_total_bytes(&refs);
                    let visible = v.visible_updates();
                    let total_upds = visible.len();
                    let upds: Vec<(String, String)> = visible
                        .into_iter()
                        .take(4)
                        .map(|u| (u.name, u.to_version))
                        .collect();
                    let clean: u64 = v.cleanup_items.iter().map(|c| c.size_bytes).sum();
                    (
                        v.theme,
                        v.apps.len(),
                        managed,
                        total_upds,
                        upds,
                        clean,
                        v.scanning,
                        v.volume_space,
                    )
                })
            })
            .unwrap_or((ThemeMode::Dark, 0, 0, 0, Vec::new(), 0, false, None));

        let p = Palette::for_mode(theme_mode);
        let (avail_str, used_ratio) = vol
            .map(|v| (format_size(v.available_bytes), v.used_ratio()))
            .unwrap_or_else(|| ("未知".into(), 0.0));
        let update_count = update_total_count;

        let tile = |id: &'static str, title: &'static str, sub: &'static str| {
            div()
                .id(id)
                .cursor_pointer()
                .flex_1()
                .p(px(10.0))
                .rounded(px(9.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border)
                .hover(|s| s.bg(p.surface_hover))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(p.text_subtle)
                        .child(sub),
                )
        };

        div()
            .w_full()
            .h_full()
            .p(px(14.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("AppCycle 快捷面板"),
                            )
                            .child(badge(
                                format!("{} 款应用", app_count),
                                p.accent_soft,
                                p.accent_text,
                            )),
                    )
                    .child(
                        div()
                            .id("pop-close")
                            .cursor_pointer()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(p.surface_elevated)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .on_click(move |_, _, cx| {
                                crate::close_tray_popover(cx);
                            })
                            .child("收起"),
                    ),
            )
            // 本机空间摘要
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(9.0))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(11.0)).text_color(p.text_muted).child(
                                format!(
                                    "已管理 {} · 可清 {}",
                                    format_size(managed_bytes),
                                    format_size(clean_bytes)
                                ),
                            ))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format!("剩余 {}", avail_str)),
                            ),
                    )
                    .child(progress_bar(used_ratio, p.accent, p, 5.0)),
            )
            // 待更新速览
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(9.0))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(if update_count > 0 {
                                        format!("待更新软件 ({} 项)", update_count)
                                    } else {
                                        "软件更新状态".into()
                                    }),
                            )
                            .child(
                                div()
                                    .id("pop-open-updates")
                                    .cursor_pointer()
                                    .text_size(px(11.0))
                                    .text_color(p.accent_text)
                                    .on_click(move |_, _, cx| {
                                        crate::close_tray_popover(cx);
                                        crate::open_or_focus_main_window(
                                            cx,
                                            Some(NavSection::Updates),
                                            false,
                                        );
                                    })
                                    .child("查看全部 →"),
                            ),
                    )
                    .children(if update_names.is_empty() {
                        vec![
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child(if scanning {
                                    "正在后台检测更新…"
                                } else {
                                    "当前所有检测源均已是最新版本"
                                })
                                .into_any_element(),
                        ]
                    } else {
                        update_names
                            .into_iter()
                            .map(|(n, v)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(11.0))
                                    .child(div().text_color(p.text).child(n))
                                    .child(
                                        div().text_color(p.accent_text).child(format!("→ {}", v)),
                                    )
                                    .into_any_element()
                            })
                            .collect()
                    }),
            )
            // 快捷操作 2x2
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        tile("pop-go-purge", "项目产物清理", "node_modules / target").on_click(
                            move |_, _, cx| {
                                crate::close_tray_popover(cx);
                                crate::open_or_focus_main_window(
                                    cx,
                                    Some(NavSection::Cleanup),
                                    false,
                                );
                                if let Some(s) = cx.try_global::<crate::GlobalTrayState>().cloned()
                                    && let Some(ent) = s.main_entity.borrow().clone()
                                {
                                    ent.update(cx, |view, cx| {
                                        view.roadmap.cleanup_tab = CleanupSubTab::ProjectPurge;
                                        if !view.roadmap.purge.scanned_once {
                                            view.trigger_purge_scan(cx);
                                        }
                                        cx.notify();
                                    });
                                }
                            },
                        ),
                    )
                    .child(
                        tile("pop-go-mig", "换机迁移", "Brewfile 导入导出").on_click(
                            move |_, _, cx| {
                                crate::close_tray_popover(cx);
                                crate::open_or_focus_main_window(cx, Some(NavSection::Apps), false);
                                if let Some(s) = cx.try_global::<crate::GlobalTrayState>().cloned()
                                    && let Some(ent) = s.main_entity.borrow().clone()
                                {
                                    ent.update(cx, |view, cx| {
                                        view.open_migration_modal(cx);
                                    });
                                }
                            },
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        tile(
                            "pop-toggle-theme",
                            if theme_mode == ThemeMode::Dark {
                                "切换浅色模式"
                            } else {
                                "切换深色模式"
                            },
                            "实时同步界面主题",
                        )
                        .on_click(move |_, _, cx| {
                            if let Some(s) = cx.try_global::<crate::GlobalTrayState>().cloned()
                                && let Some(ent) = s.main_entity.borrow().clone()
                            {
                                ent.update(cx, |view, cx| {
                                    view.settings.dark_mode = !view.settings.dark_mode;
                                    view.theme = if view.settings.dark_mode {
                                        ThemeMode::Dark
                                    } else {
                                        ThemeMode::Light
                                    };
                                    view.save_settings(cx);
                                });
                            }
                        }),
                    )
                    .child(
                        tile("pop-rescan", "立即全盘扫描", "刷新应用与更新状态").on_click(
                            move |_, _, cx| {
                                crate::close_tray_popover(cx);
                                crate::open_or_focus_main_window(cx, None, true);
                            },
                        ),
                    ),
            )
            // 底部主操作条
            .child(
                div()
                    .mt_auto()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("pop-open-main")
                            .cursor_pointer()
                            .flex_1()
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(p.accent)
                            .flex()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xffffff))
                            .on_click(move |_, _, cx| {
                                crate::close_tray_popover(cx);
                                crate::open_or_focus_main_window(cx, None, false);
                            })
                            .child("打开 AppCycle 主窗口"),
                    )
                    .child(
                        div()
                            .id("pop-quit")
                            .cursor_pointer()
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .on_click(|_, _, cx| {
                                appcycle_core::admin_session::lock_admin_session();
                                cx.quit();
                            })
                            .child("退出"),
                    ),
            )
    }
}
