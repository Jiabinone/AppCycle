use appcycle_core::autostart::set_login_autostart;
use appcycle_core::icon::clear_icon_cache;
use appcycle_core::{AppSettings, HistoryKind};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::settings as i18n_set;
use crate::theme::{Palette, ThemeMode};
use crate::ui::{badge, card, divider_h, section_header, toggle_switch};
use crate::views::roadmap_state::SettingsSubTab;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingTagTone {
    Neutral,
    Safe,
    Danger,
}

impl AppCycleView {
    pub(crate) fn render_settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = crate::i18n::current_locale();
        let p = self.p();
        let migration_btn = div()
            .id("btn-settings-open-migration")
            .cursor_pointer()
            .px(px(12.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border_strong)
            .hover(|s| s.bg(p.surface_hover))
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_migration_modal(cx);
            }))
            .child(i18n_set::btn_migration(loc));

        if self.roadmap.settings_tab != SettingsSubTab::General {
            let (subtitle, body): (&'static str, AnyElement) = match self.roadmap.settings_tab {
                SettingsSubTab::DefaultApps => (
                    i18n_set::subtitle_default_apps(loc),
                    self.render_default_apps_view(cx).into_any_element(),
                ),
                SettingsSubTab::SecurityAudit => (
                    i18n_set::subtitle_security_audit(loc),
                    self.render_security_audit_view(cx).into_any_element(),
                ),
                SettingsSubTab::SystemDoctor => (
                    crate::i18n::pick_for(
                        loc,
                        "100 分制全机磁盘、快照、缓存、运行态与系统权限综合体检",
                        "100-point system checkup across storage, snapshots, runtime, and permissions",
                    ),
                    self.render_doctor_view(cx).into_any_element(),
                ),
                SettingsSubTab::General => ("", div().into_any_element()),
            };
            return div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    i18n_set::page_title(loc),
                    subtitle.into(),
                    Some(migration_btn.into_any_element()),
                    p,
                ))
                .child(self.render_settings_sub_tabs(cx))
                .child(body)
                .into_any_element();
        }
        let s = &self.settings;
        let settings_path_label = AppSettings::settings_path()
            .map(|p| appcycle_core::fs_utils::shorten_home(&p))
            .unwrap_or_else(|| i18n_set::path_unavailable(loc).into());

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                i18n_set::page_title(loc),
                i18n_set::subtitle_persisted_to(loc, &settings_path_label),
                Some(migration_btn.into_any_element()),
                p,
            ))
            .child(self.render_settings_sub_tabs(cx))
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    // 分组 1：常规与外观
                    .child(settings_group(
                        i18n_set::group_general(loc),
                        vec![
                            self.render_language_setting_row(p, cx),
                            self.setting_toggle_row(
                                "set-dark-mode",
                                i18n_set::dark_mode_title(loc),
                                i18n_set::dark_mode_desc(loc),
                                None,
                                s.dark_mode,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.dark_mode = !this.settings.dark_mode;
                                    this.theme = if this.settings.dark_mode {
                                        ThemeMode::Dark
                                    } else {
                                        ThemeMode::Light
                                    };
                                    this.save_settings(cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-auto-scan",
                                i18n_set::auto_scan_title(loc),
                                i18n_set::auto_scan_desc(loc),
                                None,
                                s.auto_scan_on_launch,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.auto_scan_on_launch =
                                        !this.settings.auto_scan_on_launch;
                                    this.save_settings(cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-login-item",
                                i18n_set::login_item_title(loc),
                                i18n_set::login_item_desc(loc),
                                None,
                                s.launch_at_login,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    let next = !this.settings.launch_at_login;
                                    match set_login_autostart(next) {
                                        Ok(()) => {
                                            this.settings.launch_at_login = next;
                                            this.save_settings(cx);
                                            let msg = i18n_set::login_item_toast(
                                                crate::i18n::current_locale(),
                                                next,
                                            );
                                            this.push_history(
                                                HistoryKind::Config,
                                                msg.into(),
                                                "~/Library/LaunchAgents/com.appcycle.desktop.login.plist".into(),
                                                None,
                                            );
                                            this.set_toast(msg, cx);
                                        }
                                        Err(e) => this.set_toast(e, cx),
                                    }
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-menubar",
                                i18n_set::menubar_title(loc),
                                i18n_set::menubar_desc(loc),
                                None,
                                s.menu_bar_resident,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    let next = !this.settings.menu_bar_resident;
                                    let cur_loc = crate::i18n::current_locale();
                                    if next {
                                        if this.enable_tray(cx) {
                                            this.settings.menu_bar_resident = true;
                                            this.set_toast(
                                                i18n_set::menubar_enabled_toast(cur_loc),
                                                cx,
                                            );
                                        } else {
                                            this.settings.menu_bar_resident = false;
                                        }
                                    } else {
                                        this.settings.menu_bar_resident = false;
                                        this.disable_tray(cx);
                                        this.set_toast(
                                            i18n_set::menubar_disabled_toast(cur_loc),
                                            cx,
                                        );
                                    }
                                    this.save_settings(cx);
                                }),
                            ),
                        ],
                        p,
                    ))
                    // 分组 2：安全与卸载保护
                    .child(settings_group(
                        i18n_set::group_safety(loc),
                        vec![
                            self.setting_toggle_row_with_tone(
                                "set-use-trash",
                                i18n_set::use_trash_title(loc),
                                i18n_set::use_trash_desc(loc),
                                Some(if s.use_trash {
                                    (i18n_set::tag_protected(loc), SettingTagTone::Safe)
                                } else {
                                    (i18n_set::tag_permanent_delete(loc), SettingTagTone::Danger)
                                }),
                                s.use_trash,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    if this.settings.use_trash {
                                        this.confirm_disable_trash_open = true;
                                        cx.notify();
                                    } else {
                                        this.settings.use_trash = true;
                                        this.save_settings(cx);
                                        this.set_toast(
                                            i18n_set::use_trash_reenabled_toast(
                                                crate::i18n::current_locale(),
                                            ),
                                            cx,
                                        );
                                    }
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-confirm-uninstall",
                                i18n_set::confirm_uninstall_title(loc),
                                i18n_set::confirm_uninstall_desc(loc),
                                None,
                                s.confirm_before_uninstall,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.confirm_before_uninstall =
                                        !this.settings.confirm_before_uninstall;
                                    this.save_settings(cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-watch-trash",
                                i18n_set::watch_trash_title(loc),
                                i18n_set::watch_trash_desc(loc),
                                None,
                                s.watch_trash_for_residuals,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.watch_trash_for_residuals =
                                        !this.settings.watch_trash_for_residuals;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        i18n_set::watch_trash_toast(crate::i18n::current_locale()),
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-sudo-touch-id",
                                i18n_set::sudo_touch_id_title(loc),
                                i18n_set::sudo_touch_id_desc(loc),
                                Some(if self.sudo_touch_id_enabled {
                                    i18n_set::sudo_touch_id_tag_on(loc)
                                } else {
                                    "Touch ID"
                                }),
                                self.sudo_touch_id_enabled,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.toggle_sudo_touch_id_setting(cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-protect-sys",
                                i18n_set::protect_sys_title(loc),
                                i18n_set::protect_sys_desc(loc),
                                Some(i18n_set::protect_sys_tag(loc)),
                                s.protect_system_apps,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.set_toast(
                                        i18n_set::protect_sys_toast(crate::i18n::current_locale()),
                                        cx,
                                    );
                                }),
                            ),
                        ],
                        p,
                    ))
                    // 分组 3：扫描范围与过滤
                    .child(settings_group(
                        i18n_set::group_scan(loc),
                        vec![
                            self.setting_toggle_row(
                                "set-offline",
                                i18n_set::offline_mode_title(loc),
                                i18n_set::offline_mode_desc(loc),
                                None,
                                s.offline_mode,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.offline_mode = !this.settings.offline_mode;
                                    if let Err(err) = this.settings.save() {
                                        this.settings.offline_mode = !this.settings.offline_mode;
                                        this.set_toast(err, cx);
                                        return;
                                    }
                                    this.discover_results.clear();
                                    this.self_update.available = None;
                                    this.sync_tray_status(cx);
                                    cx.notify();
                                }),
                            ),
                            div()
                                .px(px(16.0))
                                .py(px(13.0))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.0))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text)
                                                .child(i18n_set::auto_check_title(loc)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .child(i18n_set::auto_check_desc(loc)),
                                        ),
                                )
                                .child(
                                    div().flex().items_center().gap(px(6.0)).children(
                                        [0u64, 2, 6, 24].into_iter().map(|hrs| {
                                            let active = s.auto_check_updates_hours == hrs;
                                            let label = i18n_set::auto_check_option(loc, hrs);
                                            div()
                                                .id(("auto-upd-hrs", hrs))
                                                .cursor_pointer()
                                                .px(px(9.0))
                                                .py(px(4.0))
                                                .rounded(px(999.0))
                                                .bg(if active {
                                                    p.accent_soft
                                                } else {
                                                    p.surface_elevated
                                                })
                                                .border_1()
                                                .border_color(if active {
                                                    p.accent
                                                } else {
                                                    p.border
                                                })
                                                .text_size(px(11.0))
                                                .text_color(if active {
                                                    p.accent_text
                                                } else {
                                                    p.text_muted
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.settings.auto_check_updates_hours = hrs;
                                                    this.save_settings(cx);
                                                    this.set_toast(
                                                        i18n_set::auto_check_toast(
                                                            crate::i18n::current_locale(),
                                                            hrs,
                                                        ),
                                                        cx,
                                                    );
                                                }))
                                                .child(label)
                                        }),
                                    ),
                                )
                                .into_any_element(),
                            self.setting_toggle_row(
                                "set-notify-updates",
                                i18n_set::notify_updates_title(loc),
                                i18n_set::notify_updates_desc(loc),
                                Some(i18n_set::tag_native_notif(loc)),
                                s.notify_on_new_updates,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.notify_on_new_updates =
                                        !this.settings.notify_on_new_updates;
                                    this.save_settings(cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-deep-pro",
                                i18n_set::deep_pro_title(loc),
                                i18n_set::deep_pro_desc(loc),
                                Some("Pro"),
                                s.deep_pro_mode,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.deep_pro_mode = !this.settings.deep_pro_mode;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        i18n_set::deep_pro_toast(
                                            crate::i18n::current_locale(),
                                            this.settings.deep_pro_mode,
                                        ),
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-sys",
                                i18n_set::scan_sys_title(loc),
                                i18n_set::scan_sys_desc(loc),
                                Some(i18n_set::tag_rescan(loc)),
                                s.scan_system_apps,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.scan_system_apps =
                                        !this.settings.scan_system_apps;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        i18n_set::saved_rescan_toast(crate::i18n::current_locale()),
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-brew",
                                i18n_set::scan_brew_title(loc),
                                i18n_set::scan_brew_desc(loc),
                                Some(i18n_set::tag_rescan(loc)),
                                s.check_homebrew_updates,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.check_homebrew_updates =
                                        !this.settings.check_homebrew_updates;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        i18n_set::scan_brew_toast(crate::i18n::current_locale()),
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-dmg",
                                i18n_set::scan_dmg_title(loc),
                                i18n_set::scan_dmg_desc(loc),
                                Some(i18n_set::tag_rescan(loc)),
                                s.scan_download_installers,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.scan_download_installers =
                                        !this.settings.scan_download_installers;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        i18n_set::scan_dmg_toast(crate::i18n::current_locale()),
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-dev",
                                i18n_set::scan_dev_title(loc),
                                i18n_set::scan_dev_desc(loc),
                                Some(i18n_set::tag_rescan(loc)),
                                s.scan_dev_caches,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.scan_dev_caches = !this.settings.scan_dev_caches;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        i18n_set::scan_dev_toast(crate::i18n::current_locale()),
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-auto-backup",
                                i18n_set::auto_backup_title(loc),
                                i18n_set::auto_backup_desc(loc),
                                Some("APFS CoW"),
                                s.auto_backup_before_update,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.auto_backup_before_update =
                                        !this.settings.auto_backup_before_update;
                                    this.save_settings(cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-toolchain-upd",
                                i18n_set::toolchain_title(loc),
                                i18n_set::toolchain_desc(loc),
                                Some(i18n_set::tag_optional(loc)),
                                s.check_toolchain_updates,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.check_toolchain_updates =
                                        !this.settings.check_toolchain_updates;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        i18n_set::toolchain_toast(crate::i18n::current_locale()),
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-mem-pressure-alert",
                                i18n_set::mem_alert_title(loc),
                                i18n_set::mem_alert_desc(loc),
                                Some(i18n_set::tag_low_power(loc)),
                                s.notify_memory_pressure,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.notify_memory_pressure =
                                        !this.settings.notify_memory_pressure;
                                    this.save_settings(cx);
                                }),
                            ),
                            self.render_cli_companion_row(cx),
                        ],
                        p,
                    ))
                    // 分组 3.5：键盘快捷键
                    .child(self.render_shortcuts_settings_section(cx))
                    .child(self.render_settings_profile_card(cx))
                    // 分组 4：维护与关于
                    .child(
                        card(p)
                            .p(px(16.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(concat!(
                                                "AppCycle v",
                                                env!("CARGO_PKG_VERSION"),
                                                " · Rust + GPUI 0.3.0"
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(i18n_set::icon_cache_path_label(loc)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("btn-check-self-update")
                                            .cursor_pointer()
                                            .px(px(11.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(p.accent_soft)
                                            .border_1()
                                            .border_color(p.accent)
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.accent_text)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if this.self_update.available.is_some() {
                                                    this.self_update.modal_open = true;
                                                    cx.notify();
                                                } else {
                                                    this.trigger_self_update_check(false, cx);
                                                }
                                            }))
                                            .child(if self.self_update.checking {
                                                i18n_set::self_update_checking(loc).to_string()
                                            } else if let Some(rel) = &self.self_update.available {
                                                i18n_set::self_update_found(loc, &rel.version)
                                            } else {
                                                i18n_set::self_update_check_btn(loc).to_string()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("btn-clear-icon-cache")
                                            .cursor_pointer()
                                            .px(px(11.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .text_size(px(12.0))
                                            .text_color(p.text)
                                            .hover(|s| s.bg(p.surface_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                match clear_icon_cache() {
                                                    Ok(n) => this.set_toast(
                                                        i18n_set::clear_icon_cache_toast(
                                                            crate::i18n::current_locale(),
                                                            n,
                                                        ),
                                                        cx,
                                                    ),
                                                    Err(e) => this.set_toast(e, cx),
                                                }
                                            }))
                                            .child(i18n_set::clear_icon_cache_btn(loc)),
                                    )
                                    .child(
                                        div()
                                            .id("btn-reset-settings")
                                            .cursor_pointer()
                                            .px(px(11.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .text_size(px(12.0))
                                            .text_color(p.text_muted)
                                            .hover(|s| s.bg(p.surface_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.settings = AppSettings::default();
                                                this.theme = ThemeMode::Dark;
                                                let _ = set_login_autostart(
                                                    this.settings.launch_at_login,
                                                );
                                                if this.settings.menu_bar_resident {
                                                    this.enable_tray(cx);
                                                } else {
                                                    this.disable_tray(cx);
                                                }
                                                this.apply_language_change(cx);
                                                this.set_toast(
                                                    i18n_set::reset_all_toast(
                                                        crate::i18n::current_locale(),
                                                    ),
                                                    cx,
                                                );
                                            }))
                                            .child(i18n_set::reset_all_btn(loc)),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn setting_toggle_row(
        &self,
        id: &'static str,
        title: &'static str,
        desc: &'static str,
        tag: Option<&'static str>,
        enabled: bool,
        p: Palette,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        self.setting_toggle_row_with_tone(
            id,
            title,
            desc,
            tag.map(|t| (t, SettingTagTone::Neutral)),
            enabled,
            p,
            on_click,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn setting_toggle_row_with_tone(
        &self,
        id: &'static str,
        title: &'static str,
        desc: &'static str,
        tag: Option<(&'static str, SettingTagTone)>,
        enabled: bool,
        p: Palette,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        div()
            .py(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .child(title),
                            )
                            .when_some(tag, |d, (t, tone)| {
                                let (bg, fg) = match tone {
                                    SettingTagTone::Danger => (p.danger_soft, p.danger),
                                    SettingTagTone::Safe => (p.success_soft, p.success),
                                    SettingTagTone::Neutral => (p.track, p.text_subtle),
                                };
                                d.child(badge(t, bg, fg))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(desc),
                    ),
            )
            .child(
                div()
                    .id(id)
                    .cursor_pointer()
                    .on_click(on_click)
                    .child(toggle_switch(enabled, false, p)),
            )
            .into_any_element()
    }
}

pub(crate) fn settings_group(
    title: &'static str,
    rows: Vec<AnyElement>,
    p: Palette,
) -> impl IntoElement {
    let mut inner = div().flex().flex_col();
    let total = rows.len();
    for (idx, row) in rows.into_iter().enumerate() {
        inner = inner.child(row);
        if idx + 1 < total {
            inner = inner.child(divider_h(p));
        }
    }
    card(p)
        .px(px(16.0))
        .py(px(12.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .pb(px(2.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent_text)
                .child(title),
        )
        .child(inner)
}
