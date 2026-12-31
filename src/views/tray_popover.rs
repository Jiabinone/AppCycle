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
use crate::views::tray_runtime_card::{
    PopoverActivePort, PopoverRuntimeCardData, PopoverTopConsumer, count_frozen_families,
    select_popover_active_ports, select_popover_top_consumers,
};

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
        let view = Self {
            focus_handle,
            was_active,
        };
        view.ensure_popover_ports_fresh(cx);
        view
    }

    pub fn reset_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.was_active = false;
        self.focus_handle.focus(window, cx);
        self.ensure_popover_ports_fresh(cx);
    }

    /// 浮窗首次打开或重获焦点时，若主实体尚未扫描监听端口且未排队扫描，异步触发一次端口保鲜。
    pub(crate) fn ensure_popover_ports_fresh(&self, cx: &mut Context<Self>) {
        cx.defer(|cx| {
            if let Some(state) = cx.try_global::<crate::GlobalTrayState>().cloned()
                && let Some(ent) = state.main_entity.borrow().clone()
            {
                ent.update(cx, |view, cx| {
                    if should_request_popover_port_scan(
                        view.runtime.ports_scanned,
                        view.runtime.pending_refresh_ports,
                    ) {
                        view.refresh_runtime_now(true, cx);
                    }
                });
            }
        });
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
    frozen_family_count: usize,
    active_port_count: usize,
    active_ports: Vec<PopoverActivePort>,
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
            frozen_family_count: 0,
            active_port_count: 0,
            active_ports: Vec::new(),
        }
    }
}

fn should_request_popover_port_scan(
    ports_scanned: bool,
    pending_refresh_ports: Option<bool>,
) -> bool {
    !ports_scanned && pending_refresh_ports != Some(true)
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
                    let top_consumers = select_popover_top_consumers(&v.runtime.snapshot.families);
                    let frozen_family_count = count_frozen_families(&v.runtime.snapshot.families);
                    let (active_port_count, active_ports) =
                        select_popover_active_ports(&v.runtime.snapshot.ports);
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
                        frozen_family_count,
                        active_port_count,
                        active_ports,
                    }
                })
            })
            .unwrap_or_default();

        let loc = crate::i18n::current_locale();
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
            .unwrap_or_else(|| {
                (
                    crate::i18n::shell::popover_unknown(loc).into(),
                    0.0,
                    p.accent,
                )
            });

        let clean_sub = if snap.clean_bytes > 0 {
            crate::i18n::shell::popover_clean_sub_bytes(loc, &format_size(snap.clean_bytes))
        } else {
            crate::i18n::shell::popover_clean_sub_empty(loc).into()
        };
        let startup_sub = crate::i18n::shell::popover_startup_sub(loc, snap.startup_enabled);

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
                                crate::i18n::shell::popover_app_count(loc, snap.app_count),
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
                                    .child(crate::i18n::shell::popover_hide(loc)),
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
                                    .child(crate::i18n::shell::sidebar_disk_available(loc)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(crate::i18n::shell::popover_remaining(loc, &avail_str)),
                            ),
                    )
                    .child(progress_bar(used_ratio, bar_color, p, 5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.0))
                            .child(div().text_color(p.text_subtle).child(
                                crate::i18n::shell::sidebar_sub_cleanable(
                                    loc,
                                    &format_size(snap.managed_bytes),
                                    &format_size(snap.clean_bytes),
                                ),
                            ))
                            .child(
                                div()
                                    .text_color(p.accent_text)
                                    .child(crate::i18n::shell::popover_space_lens_link(loc)),
                            ),
                    ),
            )
            // 统一内存压力与 Top 大户快退卡片
            .child(self.render_tray_runtime_card(
                PopoverRuntimeCardData {
                    mem: snap.mem,
                    top_consumers: snap.top_consumers,
                    frozen_family_count: snap.frozen_family_count,
                    active_port_count: snap.active_port_count,
                    active_ports: snap.active_ports,
                },
                p,
                cx,
            ))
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
                                    .child(crate::i18n::shell::popover_updates_title(
                                        loc,
                                        snap.update_total_count,
                                    )),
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
                                    .child(crate::i18n::shell::popover_view_all(loc)),
                            ),
                    )
                    .children(if snap.update_names.is_empty() {
                        vec![
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child(if snap.scanning {
                                    crate::i18n::shell::popover_updates_scanning(loc)
                                } else {
                                    crate::i18n::shell::popover_updates_empty(loc)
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
                            crate::i18n::shell::popover_tile_cleanup(loc),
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
                            crate::i18n::shell::popover_tile_purge(loc),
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
                            crate::i18n::shell::popover_tile_brew(loc),
                            crate::i18n::shell::popover_tile_brew_sub(loc).into(),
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
                            crate::i18n::shell::popover_tile_startup(loc),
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
                            .child(crate::i18n::shell::popover_open_main(loc)),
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
                            .child(crate::i18n::shell::popover_quit(loc)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::should_request_popover_port_scan;

    #[test]
    fn popover_port_scan_requests_only_when_unscanned_and_not_already_queued() {
        assert!(should_request_popover_port_scan(false, None));
        assert!(should_request_popover_port_scan(false, Some(false)));
        assert!(!should_request_popover_port_scan(false, Some(true)));
        assert!(!should_request_popover_port_scan(true, None));
        assert!(!should_request_popover_port_scan(true, Some(false)));
    }
}
