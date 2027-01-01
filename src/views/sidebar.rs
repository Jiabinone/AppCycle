use appcycle_core::{AppEntry, deduped_total_bytes, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, img, px, rgb,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::theme::ThemeMode;
use crate::ui::{badge, card, progress_bar};
use crate::views::bundled_asset_path;

impl AppCycleView {
    pub(crate) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = crate::i18n::current_locale();
        let p = self.p();
        let app_count = self.apps.len();
        let update_count = self.visible_updates().len();
        let cleanup_bytes: u64 = self.cleanup_items.iter().map(|i| i.size_bytes).sum();
        let all_refs: Vec<&AppEntry> = self.apps.iter().collect();
        let total_managed_bytes = deduped_total_bytes(&all_refs);
        let startup_enabled = self.startup_items.iter().filter(|i| i.enabled).count();
        let mem = self.runtime.snapshot.memory;
        let runtime_pill = match mem.pressure {
            appcycle_core::proc_ffi::MemoryPressure::Critical => {
                crate::i18n::shell::runtime_critical(loc).into()
            }
            appcycle_core::proc_ffi::MemoryPressure::Warning => {
                crate::i18n::shell::runtime_high(loc).into()
            }
            appcycle_core::proc_ffi::MemoryPressure::Normal => {
                if mem.used_bytes > 0 {
                    format_size(mem.used_bytes)
                } else {
                    crate::i18n::shell::runtime_normal(loc).into()
                }
            }
        };
        let runtime_highlight = mem.pressure == appcycle_core::proc_ffi::MemoryPressure::Critical;

        let nav_items: Vec<(NavSection, &'static str, &'static str, String, bool)> = vec![
            (
                NavSection::Apps,
                "◫",
                crate::i18n::shell::nav_apps(loc),
                app_count.to_string(),
                false,
            ),
            (
                NavSection::Discover,
                "⊕",
                crate::i18n::shell::nav_discover(loc),
                crate::i18n::shell::nav_discover_pill(loc).into(),
                false,
            ),
            (
                NavSection::Updates,
                "↻",
                crate::i18n::shell::nav_updates(loc),
                update_count.to_string(),
                update_count > 0,
            ),
            (
                NavSection::Cleanup,
                "✦",
                crate::i18n::shell::nav_cleanup(loc),
                if cleanup_bytes > 0 {
                    format_size(cleanup_bytes)
                } else {
                    crate::i18n::shell::nav_cleanup_clean(loc).into()
                },
                false,
            ),
            (
                NavSection::Startup,
                "⚡",
                crate::i18n::shell::nav_startup(loc),
                startup_enabled.to_string(),
                false,
            ),
            (
                NavSection::Runtime,
                "◉",
                crate::i18n::shell::nav_runtime(loc),
                runtime_pill,
                runtime_highlight,
            ),
            (
                NavSection::History,
                "◷",
                crate::i18n::shell::nav_history(loc),
                self.history.len().to_string(),
                false,
            ),
            (
                NavSection::Settings,
                "⚙",
                crate::i18n::shell::nav_settings(loc),
                String::new(),
                false,
            ),
        ];

        div()
            .flex_shrink_0()
            .w(px(208.0))
            .h_full()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .pt(px(38.0))
            .px(px(12.0))
            .pb(px(14.0))
            .child(
                div()
                    .px(px(8.0))
                    .pb(px(16.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        img(bundled_asset_path(match self.theme {
                            ThemeMode::Dark => "icon_dark_128.png",
                            ThemeMode::Light => "icon_128.png",
                        }))
                        .w(px(34.0))
                        .h(px(34.0))
                        .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("AppCycle"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .child(crate::i18n::shell::sidebar_subtitle(loc)),
                            ),
                    ),
            )
            .child(
                div().flex_1().flex().flex_col().gap(px(4.0)).children(
                    nav_items
                        .into_iter()
                        .enumerate()
                        .map(|(idx, (section, icon, label, pill, highlight))| {
                            let active = self.nav == section;
                            div()
                                .id(("nav-item", idx))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(8.0))
                                .bg(if active {
                                    p.surface_selected
                                } else {
                                    gpui::rgba(0x00000000)
                                })
                                .hover(|s| {
                                    s.bg(if active {
                                        p.surface_selected
                                    } else {
                                        p.surface_hover
                                    })
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.clear_all_search_focus();
                                    this.nav = section;
                                    if section == NavSection::Discover
                                        && this.discover_results.is_empty()
                                        && !this.discover_loading
                                    {
                                        this.trigger_discover_search(cx);
                                    } else if section == NavSection::Runtime {
                                        this.refresh_runtime_now(true, cx);
                                    } else if section == NavSection::Updates {
                                        let before = this.updates.len();
                                        this.prune_stale_updates();
                                        if this.updates.len() != before {
                                            this.persist_snapshot_cache();
                                            this.sync_tray_status(cx);
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(9.0))
                                        .child(
                                            div()
                                                .w(px(16.0))
                                                .text_size(px(13.0))
                                                .text_color(if active {
                                                    p.accent
                                                } else {
                                                    p.text_muted
                                                })
                                                .child(icon),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(if active {
                                                    FontWeight::MEDIUM
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if active {
                                                    p.text
                                                } else {
                                                    p.text_muted
                                                })
                                                .child(label),
                                        ),
                                )
                                .when(!pill.is_empty(), |d| {
                                    d.child(badge(
                                        pill,
                                        if highlight {
                                            p.accent
                                        } else if active {
                                            p.accent_soft
                                        } else {
                                            p.track
                                        },
                                        if highlight {
                                            rgb(0xffffff)
                                        } else if active {
                                            p.accent_text
                                        } else {
                                            p.text_subtle
                                        },
                                    ))
                                })
                        }),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .when(self.scanning, |d| {
                        let pct = (self.scan_progress_ratio * 100.0).round() as u32;
                        d.child(
                            card(p)
                                .p(px(10.0))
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
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.accent_text)
                                                .child(crate::i18n::shell::sidebar_scanning(loc)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(p.text_muted)
                                                .child(format!("{}%", pct)),
                                        ),
                                )
                                .child(progress_bar(self.scan_progress_ratio, p.accent, p, 4.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(p.text_subtle)
                                        .overflow_hidden()
                                        .child(self.scan_progress_label.clone()),
                                ),
                        )
                    })
                    .child({
                        let (title, main_val, ratio, bar_color) = match self.volume_space {
                            Some(vs) => {
                                let used_ratio = vs.used_ratio();
                                let free_ratio = vs.free_ratio();
                                let color = if free_ratio < 0.05 {
                                    p.danger
                                } else if free_ratio < 0.15 {
                                    p.warning
                                } else {
                                    p.accent
                                };
                                (
                                    crate::i18n::shell::sidebar_disk_available(loc),
                                    format_size(vs.available_bytes),
                                    used_ratio.clamp(0.04, 1.0),
                                    color,
                                )
                            }
                            None => (
                                crate::i18n::shell::sidebar_disk_managed(loc),
                                format_size(total_managed_bytes),
                                (total_managed_bytes as f32 / (200.0 * 1024.0 * 1024.0 * 1024.0))
                                    .clamp(0.06, 0.96),
                                p.accent,
                            ),
                        };
                        let sub_text = if self.reclaimed_total_bytes > 0 {
                            crate::i18n::shell::sidebar_sub_reclaimed(
                                loc,
                                &format_size(self.reclaimed_total_bytes),
                                &format_size(total_managed_bytes),
                            )
                        } else if cleanup_bytes > 0 {
                            crate::i18n::shell::sidebar_sub_cleanable(
                                loc,
                                &format_size(total_managed_bytes),
                                &format_size(cleanup_bytes),
                            )
                        } else {
                            crate::i18n::shell::sidebar_sub_apps_only(
                                loc,
                                &format_size(total_managed_bytes),
                            )
                        };
                        div()
                            .id("sidebar-disk-health")
                            .cursor_pointer()
                            .p(px(12.0))
                            .rounded(px(12.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .hover(|s| s.border_color(p.accent))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nav = NavSection::Cleanup;
                                this.search_focused = false;
                                cx.notify();
                            }))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_muted)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(main_val),
                                    ),
                            )
                            .child(progress_bar(ratio, bar_color, p, 5.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(if self.reclaimed_total_bytes > 0 {
                                        p.success
                                    } else {
                                        p.text_subtle
                                    })
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(sub_text),
                            )
                    })
                    .when_some(self.render_self_update_pill(cx), |d, pill| d.child(pill))
                    .when(!self.settings.use_trash, |d| {
                        d.child(
                            div()
                                .id("sidebar-perm-delete-warn")
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .bg(p.danger_soft)
                                .border_1()
                                .border_color(p.danger)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.nav = NavSection::Settings;
                                    this.search_focused = false;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.danger)
                                        .child(crate::i18n::shell::sidebar_perm_delete(loc)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(p.danger)
                                        .child(crate::i18n::shell::sidebar_restore(loc)),
                                ),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .min_w(px(0.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("fda-pill")
                                    .cursor_pointer()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .px(px(7.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if self.fda_granted {
                                        p.success_soft
                                    } else {
                                        p.warning_soft
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let now_granted =
                                            appcycle_core::fs_utils::check_full_disk_access();
                                        if now_granted != this.fda_granted {
                                            this.fda_granted = now_granted;
                                            cx.notify();
                                        }
                                        let cur_loc = crate::i18n::current_locale();
                                        if !this.fda_granted {
                                            let _ = std::process::Command::new("/usr/bin/open")
                                                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
                                                .status();
                                            this.set_toast(
                                                crate::i18n::shell::fda_open_settings_toast(
                                                    cur_loc,
                                                ),
                                                cx,
                                            );
                                        } else {
                                            this.set_toast(
                                                crate::i18n::shell::fda_already_granted_toast(
                                                    cur_loc,
                                                ),
                                                cx,
                                            );
                                        }
                                    }))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .w(px(6.0))
                                            .h(px(6.0))
                                            .rounded_full()
                                            .bg(if self.fda_granted {
                                                p.success
                                            } else {
                                                p.warning
                                            }),
                                    )
                                    .child(
                                        div()
                                            .whitespace_nowrap()
                                            .text_size(px(11.0))
                                            .text_color(if self.fda_granted {
                                                p.success
                                            } else {
                                                p.warning
                                            })
                                            .child(if self.fda_granted {
                                                crate::i18n::shell::fda_granted_label(loc)
                                            } else {
                                                crate::i18n::shell::fda_missing_label(loc)
                                            }),
                                    ),
                            )
                            .child(self.render_console_toggle_btn("sidebar-console-btn", cx))
                            .child(
                                div()
                                    .id("theme-toggle")
                                    .cursor_pointer()
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.theme = match this.theme {
                                            ThemeMode::Dark => ThemeMode::Light,
                                            ThemeMode::Light => ThemeMode::Dark,
                                        };
                                        this.settings.dark_mode = this.theme == ThemeMode::Dark;
                                        this.save_settings(cx);
                                    }))
                                    .child(match self.theme {
                                        ThemeMode::Dark => crate::i18n::shell::theme_to_light(loc),
                                        ThemeMode::Light => crate::i18n::shell::theme_to_dark(loc),
                                    }),
                            ),
                    ),
            )
    }
}
