use appcycle_core::proc_ffi::SystemMemorySnapshot;
use appcycle_core::{deduped_total_bytes, format_size};
use gpui::{
    Context, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, Rgba, StatefulInteractiveElement, Styled, Window, div, img, px, rgb,
};

use crate::app_view::NavSection;
use crate::theme::{Palette, ThemeMode};
use crate::ui::{badge, progress_bar};
use crate::views::bundled_asset_path;
use crate::views::roadmap_state::{CleanupSubTab, DiscoverSubTab};
use crate::views::tray_runtime_card::PopoverTopConsumer;

/// 菜单栏快捷状态浮窗（紧凑轻量 Popover，贴近屏幕右上角菜单栏正下方弹出）。
pub struct TrayPopoverView {
    focus_handle: FocusHandle,
    was_active: bool,
}

impl TrayPopoverView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let was_active = window.is_window_active();
        cx.observe_window_activation(window, |view, window, cx| {
            if window.is_window_active() {
                view.was_active = true;
            } else if view.was_active {
                view.was_active = false;
                crate::close_tray_popover_from_blur(cx);
            }
        })
        .detach();
        Self {
            focus_handle,
            was_active,
        }
    }

    pub fn reset_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.was_active = false;
        self.focus_handle.focus(window, cx);
    }

    pub(crate) fn mark_inactive(&mut self) {
        self.was_active = false;
    }
}

struct PopoverSnapshot {
    theme_mode: ThemeMode,
    app_count: usize,
    managed_bytes: u64,
    update_total_count: usize,
    update_names: Vec<(String, String)>,
    clean_bytes: u64,
    startup_enabled: usize,
    scanning: bool,
    scan_pct: u32,
    vol: Option<appcycle_core::fs_utils::VolumeSpace>,
    mem: SystemMemorySnapshot,
    top_consumers: Vec<PopoverTopConsumer>,
}

impl Default for PopoverSnapshot {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            app_count: 0,
            managed_bytes: 0,
            update_total_count: 0,
            update_names: Vec::new(),
            clean_bytes: 0,
            startup_enabled: 0,
            scanning: false,
            scan_pct: 0,
            vol: None,
            mem: SystemMemorySnapshot::default(),
            top_consumers: Vec::new(),
        }
    }
}

impl Render for TrayPopoverView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.try_global::<crate::GlobalTrayState>().cloned();
        let snap = state
            .as_ref()
            .and_then(|s| s.main_entity.borrow().clone())
            .map(|ent| {
                ent.read_with(cx, |v, _| {
                    let refs: Vec<_> = v.apps.iter().collect();
                    let managed_bytes = deduped_total_bytes(&refs);
                    let visible = v.visible_updates();
                    let update_total_count = visible.len();
                    let update_names: Vec<(String, String)> = visible
                        .into_iter()
                        .take(3)
                        .map(|u| (u.name, u.to_version))
                        .collect();
                    let clean_bytes: u64 = v.cleanup_items.iter().map(|c| c.size_bytes).sum();
                    let startup_enabled = v.startup_items.iter().filter(|i| i.enabled).count();
                    let scan_pct = (v.scan_progress_ratio * 100.0).round().clamp(0.0, 99.0) as u32;
                    let top_consumers: Vec<PopoverTopConsumer> = v
                        .runtime
                        .snapshot
                        .families
                        .iter()
                        .filter(|f| !f.is_protected && f.total_footprint_bytes > 0)
                        .take(2)
                        .map(|f| PopoverTopConsumer {
                            family_key: f.family_key.clone(),
                            name: f.display_name.clone(),
                            footprint_bytes: f.total_footprint_bytes,
                            process_count: f.process_count,
                        })
                        .collect();
                    PopoverSnapshot {
                        theme_mode: v.theme,
                        app_count: v.apps.len(),
                        managed_bytes,
                        update_total_count,
                        update_names,
                        clean_bytes,
                        startup_enabled,
                        scanning: v.scanning,
                        scan_pct,
                        vol: v.volume_space,
                        mem: v.runtime.snapshot.memory,
                        top_consumers,
                    }
                })
            })
            .unwrap_or_default();

        let p = Palette::for_mode(snap.theme_mode);
        let (avail_str, used_ratio, bar_color) = snap
            .vol
            .map(|v| {
                let free = v.free_ratio();
                let c = if free < 0.05 {
                    p.danger
                } else if free < 0.15 {
                    p.warning
                } else {
                    p.accent
                };
                (
                    format_size(v.available_bytes),
                    v.used_ratio().clamp(0.04, 1.0),
                    c,
                )
            })
            .unwrap_or_else(|| ("未知".into(), 0.0, p.accent));

        let clean_sub = if snap.clean_bytes > 0 {
            format!("可释放 {}", format_size(snap.clean_bytes))
        } else {
            "当前缓存很干净".into()
        };
        let startup_sub = format!("{} 项已启用 · 含 BTM/扩展", snap.startup_enabled);

        let tile = |id: &'static str,
                    icon: &'static str,
                    icon_bg: Rgba,
                    icon_fg: Rgba,
                    title: &'static str,
                    sub: String| {
            div()
                .id(id)
                .cursor_pointer()
                .flex_1()
                .min_w(px(0.0))
                .p(px(10.0))
                .rounded(px(10.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border)
                .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
                .flex()
                .items_center()
                .gap(px(9.0))
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .flex_shrink_0()
                        .rounded(px(7.0))
                        .bg(icon_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.0))
                        .text_color(icon_fg)
                        .child(icon),
                )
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
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(p.text_subtle)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(sub),
                        ),
                )
        };

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.modifiers.platform && event.keystroke.key == "q" {
                    crate::cleanup_before_quit();
                    cx.quit();
                    return;
                }
                if event.keystroke.key == "escape" {
                    this.was_active = false;
                    crate::close_tray_popover();
                }
            }))
            .w_full()
            .h_full()
            .p(px(12.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .flex()
            .flex_col()
            .gap(px(8.0))
            // 顶部品牌栏 + 轻量工具按钮（主题切换 / 刷新 / 收起）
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
                            .gap(px(7.0))
                            .child(
                                img(bundled_asset_path(match snap.theme_mode {
                                    ThemeMode::Dark => "icon_dark_128.png",
                                    ThemeMode::Light => "icon_128.png",
                                }))
                                .w(px(20.0))
                                .h(px(20.0))
                                .flex_shrink_0(),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("AppCycle"),
                            )
                            .child(badge(
                                format!("{} 款", snap.app_count),
                                p.accent_soft,
                                p.accent_text,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("pop-toggle-theme")
                                    .cursor_pointer()
                                    .h(px(24.0))
                                    .px(px(7.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .on_click(move |_, _, cx| {
                                        if let Some(s) =
                                            cx.try_global::<crate::GlobalTrayState>().cloned()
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
                                    })
                                    .child(match snap.theme_mode {
                                        ThemeMode::Dark => "☀",
                                        ThemeMode::Light => "☾",
                                    }),
                            )
                            .child(
                                div()
                                    .id("pop-rescan-mini")
                                    .cursor_pointer()
                                    .h(px(24.0))
                                    .px(px(7.0))
                                    .rounded(px(6.0))
                                    .bg(if snap.scanning {
                                        p.accent_soft
                                    } else {
                                        p.surface_elevated
                                    })
                                    .border_1()
                                    .border_color(if snap.scanning { p.accent } else { p.border })
                                    .hover(|s| s.bg(p.surface_hover))
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .text_color(if snap.scanning {
                                        p.accent_text
                                    } else {
                                        p.text_muted
                                    })
                                    .on_click(move |_, _, cx| {
                                        if let Some(s) =
                                            cx.try_global::<crate::GlobalTrayState>().cloned()
                                            && let Some(ent) = s.main_entity.borrow().clone()
                                        {
                                            ent.update(cx, |view, cx| {
                                                if !view.scanning {
                                                    view.trigger_scan(cx);
                                                }
                                            });
                                        }
                                    })
                                    .child(if snap.scanning {
                                        format!("{}%", snap.scan_pct)
                                    } else {
                                        "↻".into()
                                    }),
                            )
                            .child(
                                div()
                                    .id("pop-close")
                                    .cursor_pointer()
                                    .h(px(24.0))
                                    .px(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(|this, _, _, _| {
                                        this.was_active = false;
                                        crate::close_tray_popover();
                                    }))
                                    .child("收起"),
                            ),
                    ),
            )
            // 可点击本机空间卡片（直达空间透视）
            .child(
                div()
                    .id("pop-disk-card")
                    .cursor_pointer()
                    .p(px(9.0))
                    .rounded(px(10.0))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border)
                    .hover(|s| s.border_color(p.accent))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.was_active = false;
                        crate::close_tray_popover();
                        cx.defer(|cx| {
                            crate::open_or_focus_main_window(cx, Some(NavSection::Cleanup), false);
                            if let Some(s) = cx.try_global::<crate::GlobalTrayState>().cloned()
                                && let Some(ent) = s.main_entity.borrow().clone()
                            {
                                ent.update(cx, |view, cx| {
                                    view.roadmap.cleanup_tab = CleanupSubTab::SpaceLens;
                                    if view.roadmap.space.snapshot.is_none()
                                        && !view.roadmap.space.loading
                                    {
                                        let root = if view.roadmap.space.current_root.is_empty() {
                                            "~".to_string()
                                        } else {
                                            view.roadmap.space.current_root.clone()
                                        };
                                        view.trigger_space_scan(root, cx);
                                    }
                                    cx.notify();
                                });
                            }
                        });
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("本机可用空间"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format!("剩余 {}", avail_str)),
                            ),
                    )
                    .child(progress_bar(used_ratio, bar_color, p, 5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.0))
                            .child(div().text_color(p.text_subtle).child(format!(
                                "应用 {} · 可清 {}",
                                format_size(snap.managed_bytes),
                                format_size(snap.clean_bytes)
                            )))
                            .child(div().text_color(p.accent_text).child("空间透视 →")),
                    ),
            )
            // 统一内存压力与 Top 大户快退卡片
            .child(self.render_tray_runtime_card(snap.mem, snap.top_consumers, p, cx))
            // 待更新速览
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(10.0))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if snap.update_total_count > 0 {
                                        p.accent_text
                                    } else {
                                        p.text
                                    })
                                    .child(if snap.update_total_count > 0 {
                                        format!("待更新软件 ({} 项)", snap.update_total_count)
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.was_active = false;
                                        crate::close_tray_popover();
                                        cx.defer(|cx| {
                                            crate::open_or_focus_main_window(
                                                cx,
                                                Some(NavSection::Updates),
                                                false,
                                            );
                                        });
                                    }))
                                    .child("查看全部 →"),
                            ),
                    )
                    .children(if snap.update_names.is_empty() {
                        vec![
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child(if snap.scanning {
                                    "正在后台检测可用更新…"
                                } else {
                                    "当前所有检测源均已是最新版本"
                                })
                                .into_any_element(),
                        ]
                    } else {
                        snap.update_names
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
            // 2x2 高频核心入口（带微图标 + 实时活数据）
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        tile(
                            "pop-go-cleanup",
                            "✦",
                            p.accent_soft,
                            p.accent_text,
                            "深度清理",
                            clean_sub,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.was_active = false;
                            crate::close_tray_popover();
                            cx.defer(|cx| {
                                crate::open_or_focus_main_window(
                                    cx,
                                    Some(NavSection::Cleanup),
                                    false,
                                );
                                if let Some(s) = cx.try_global::<crate::GlobalTrayState>().cloned()
                                    && let Some(ent) = s.main_entity.borrow().clone()
                                {
                                    ent.update(cx, |view, cx| {
                                        view.roadmap.cleanup_tab = CleanupSubTab::System;
                                        cx.notify();
                                    });
                                }
                            });
                        })),
                    )
                    .child(
                        tile(
                            "pop-go-purge",
                            "◫",
                            p.warning_soft,
                            p.warning,
                            "项目产物清理",
                            "target / node_modules".into(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.was_active = false;
                            crate::close_tray_popover();
                            cx.defer(|cx| {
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
                            });
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        tile(
                            "pop-go-brew",
                            "⌘",
                            p.success_soft,
                            p.success,
                            "Homebrew 控制台",
                            "服务 · 依赖 · Tap 管理".into(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.was_active = false;
                            crate::close_tray_popover();
                            cx.defer(|cx| {
                                crate::open_or_focus_main_window(
                                    cx,
                                    Some(NavSection::Discover),
                                    false,
                                );
                                if let Some(s) = cx.try_global::<crate::GlobalTrayState>().cloned()
                                    && let Some(ent) = s.main_entity.borrow().clone()
                                {
                                    ent.update(cx, |view, cx| {
                                        view.roadmap.discover_tab = DiscoverSubTab::BrewHub;
                                        if view.roadmap.brew_hub.inventory.is_none() {
                                            view.refresh_brew_hub(cx);
                                        }
                                        cx.notify();
                                    });
                                }
                            });
                        })),
                    )
                    .child(
                        tile(
                            "pop-go-startup",
                            "⚡",
                            p.accent_soft,
                            p.accent_text,
                            "自启动与后台",
                            startup_sub,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.was_active = false;
                            crate::close_tray_popover();
                            cx.defer(|cx| {
                                crate::open_or_focus_main_window(
                                    cx,
                                    Some(NavSection::Startup),
                                    false,
                                );
                            });
                        })),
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
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.was_active = false;
                                crate::close_tray_popover();
                                cx.defer(|cx| {
                                    crate::open_or_focus_main_window(cx, None, false);
                                });
                            }))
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
                            .hover(|s| s.bg(p.surface_hover))
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .on_click(|_, _, cx| {
                                crate::cleanup_before_quit();
                                cx.quit();
                            })
                            .child("退出"),
                    ),
            )
    }
}
