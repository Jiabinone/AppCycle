use appcycle_core::autostart::set_login_autostart;
use appcycle_core::icon::clear_icon_cache;
use appcycle_core::{AppSettings, HistoryKind};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::theme::{Palette, ThemeMode};
use crate::ui::{badge, card, divider_h, section_header, toggle_switch};
use crate::views::roadmap_state::SettingsSubTab;

impl AppCycleView {
    pub(crate) fn render_settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child("换机迁移");

        if self.roadmap.settings_tab == SettingsSubTab::DefaultApps {
            return div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    "设置",
                    "管理常用文件类型与协议的默认打开方式".into(),
                    Some(migration_btn.into_any_element()),
                    p,
                ))
                .child(self.render_settings_sub_tabs(cx))
                .child(self.render_default_apps_view(cx))
                .into_any_element();
        }
        let s = &self.settings;
        let settings_path_label = AppSettings::settings_path()
            .map(|p| appcycle_core::fs_utils::shorten_home(&p))
            .unwrap_or_else(|| "不可用".into());

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                "设置",
                format!("配置自动持久化保存至 {}", settings_path_label),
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
                        "常规与外观",
                        vec![
                            self.setting_toggle_row(
                                "set-dark-mode",
                                "深色外观",
                                "切换深色 / 浅色界面主题，并同步切换配套 App 图标。",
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
                                "启动时自动扫描本机应用",
                                "打开 AppCycle 后立即在后台扫描应用、残留与更新状态。",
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
                                "登录 macOS 时自动启动",
                                "通过用户 LaunchAgent 在登录后自动启动 AppCycle。",
                                None,
                                s.launch_at_login,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    let next = !this.settings.launch_at_login;
                                    match set_login_autostart(next) {
                                        Ok(()) => {
                                            this.settings.launch_at_login = next;
                                            this.save_settings(cx);
                                            let msg = if next {
                                                "已开启登录 macOS 自动启动"
                                            } else {
                                                "已关闭登录 macOS 自动启动"
                                            };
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
                                "常驻菜单栏图标",
                                "在顶部菜单栏显示 AppCycle 快捷入口，实时查看空间与更新数量。",
                                None,
                                s.menu_bar_resident,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    let next = !this.settings.menu_bar_resident;
                                    if next {
                                        if this.enable_tray(cx) {
                                            this.settings.menu_bar_resident = true;
                                            this.set_toast("已开启顶部菜单栏常驻图标", cx);
                                        } else {
                                            this.settings.menu_bar_resident = false;
                                        }
                                    } else {
                                        this.settings.menu_bar_resident = false;
                                        this.disable_tray(cx);
                                        this.set_toast("已关闭菜单栏图标", cx);
                                    }
                                    this.save_settings(cx);
                                }),
                            ),
                        ],
                        p,
                    ))
                    // 分组 2：安全与卸载保护
                    .child(settings_group(
                        "安全与卸载保护",
                        vec![
                            self.setting_toggle_row(
                                "set-use-trash",
                                "默认移入废纸篓（推荐）",
                                "开启时可随时从废纸篓还原；关闭时需二次确认，删除操作将直接永久删除。",
                                Some(if s.use_trash {
                                    "保护中"
                                } else {
                                    "永久删除模式"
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
                                        this.set_toast("已重新开启废纸篓保护模式", cx);
                                    }
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-confirm-uninstall",
                                "卸载前弹出二次确认",
                                "卸载应用前先展示主程序大小、Bundle ID 与勾选残留清单。",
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
                                "监听废纸篓残留提醒",
                                "当你手动把 App 拖进废纸篓时，自动通知并提示一并清理残留。",
                                None,
                                s.watch_trash_for_residuals,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.watch_trash_for_residuals =
                                        !this.settings.watch_trash_for_residuals;
                                    this.save_settings(cx);
                                    this.set_toast("已保存废纸篓监听偏好", cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-protect-sys",
                                "保护系统应用与 com.apple.* 服务",
                                "白名单锁定 /System/、Safari 与 Apple 核心守护进程，禁止卸载。",
                                Some("安全底线"),
                                s.protect_system_apps,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.set_toast("系统核心白名单为安全底线，不可关闭", cx);
                                }),
                            ),
                        ],
                        p,
                    ))
                    // 分组 3：扫描范围与过滤
                    .child(settings_group(
                        "扫描范围与过滤",
                        vec![
                            self.setting_toggle_row(
                                "set-offline",
                                "离线模式",
                                "暂停查新，搜索仅用本地缓存",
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
                                                .child("后台定时检测更新"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.text_subtle)
                                                .child("仅静默检测 Homebrew / App Store / Sparkle 等更新源，不重扫全盘大目录。"),
                                        ),
                                )
                                .child(
                                    div().flex().items_center().gap(px(6.0)).children(
                                        [(0u64, "关闭"), (2, "2 小时"), (6, "6 小时"), (24, "每天")]
                                            .into_iter()
                                            .map(|(hrs, label)| {
                                                let active =
                                                    s.auto_check_updates_hours == hrs;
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
                                                        this.settings.auto_check_updates_hours =
                                                            hrs;
                                                        this.save_settings(cx);
                                                        this.set_toast(
                                                            if hrs == 0 {
                                                                "已关闭后台定时检测更新".into()
                                                            } else {
                                                                format!(
                                                                    "已设为每 {} 小时后台静默检测更新",
                                                                    hrs
                                                                )
                                                            },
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
                                "发现新更新时发送系统通知",
                                "仅对尚未通知过的未忽略新版本提醒一次，绝不重复刷屏。",
                                Some("原生通知"),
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
                                "深度专业模式（深层全盘关联扫描）",
                                "额外索引 Group Containers、Application Scripts、HTTPStorages、WebKit、Cookies、ByHost 及 /Library 系统级目录（系统级与共享容器默认不自动勾选）。",
                                Some("Pro"),
                                s.deep_pro_mode,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.deep_pro_mode = !this.settings.deep_pro_mode;
                                    this.save_settings(cx);
                                    this.set_toast(
                                        if this.settings.deep_pro_mode {
                                            "已开启深度专业模式，点击右上角「立即重新扫描」生效"
                                        } else {
                                            "已关闭深度专业模式"
                                        },
                                        cx,
                                    );
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-sys",
                                "扫描 /System/Applications 系统应用",
                                "关闭后列表更清爽，只展示你安装的第三方软件。",
                                Some("需重扫"),
                                s.scan_system_apps,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.scan_system_apps =
                                        !this.settings.scan_system_apps;
                                    this.save_settings(cx);
                                    this.set_toast("已保存，点击右上角「立即重新扫描」生效", cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-brew",
                                "检测 Homebrew 更新（brew outdated）",
                                "关闭可显著加快扫描速度，适合离线或未使用 Homebrew 的环境。",
                                Some("需重扫"),
                                s.check_homebrew_updates,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.check_homebrew_updates =
                                        !this.settings.check_homebrew_updates;
                                    this.save_settings(cx);
                                    this.set_toast("已保存 Homebrew 检测开关", cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-dmg",
                                "扫描 Downloads 安装包（.dmg / .pkg / .iso）",
                                "在「深度清理」中识别下载目录里安装完遗留的大体积安装包。",
                                Some("需重扫"),
                                s.scan_download_installers,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.scan_download_installers =
                                        !this.settings.scan_download_installers;
                                    this.save_settings(cx);
                                    this.set_toast("已保存安装包扫描开关", cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-scan-dev",
                                "扫描开发者缓存（Cargo / npm / CocoaPods）",
                                "若担心误删本地构建依赖，可关闭此项以仅扫描系统与 Xcode 缓存。",
                                Some("需重扫"),
                                s.scan_dev_caches,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.scan_dev_caches = !this.settings.scan_dev_caches;
                                    this.save_settings(cx);
                                    this.set_toast("已保存开发缓存扫描开关", cx);
                                }),
                            ),
                            self.setting_toggle_row(
                                "set-auto-backup",
                                "更新前自动创建 APFS CoW 快照备份",
                                "备份失败时暂停更新",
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
                                "检测多语言全局工具链更新（rustup / npm / pnpm / cargo）",
                                "默认关闭以保持极速扫描；开启后将在「软件更新 → 开发工具链」展示更新并支持一键升级。",
                                Some("可选"),
                                s.check_toolchain_updates,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.check_toolchain_updates =
                                        !this.settings.check_toolchain_updates;
                                    this.save_settings(cx);
                                    this.set_toast("已保存开发工具链检测开关，重扫后生效", cx);
                                }),
                            ),
                            self.render_cli_companion_row(cx),
                        ],
                        p,
                    ))
                    // 分组 3.5：键盘快捷键
                    .child(self.render_shortcuts_settings_section(cx))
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
                                            .child("图标缓存目录：~/Library/Caches/com.appcycle.desktop/icons"),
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
                                                "检查中…".to_string()
                                            } else if let Some(rel) = &self.self_update.available {
                                                format!("发现 v{}", rel.version)
                                            } else {
                                                "检查更新".to_string()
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
                                                        format!("已清理 {} 个缓存图标文件", n),
                                                        cx,
                                                    ),
                                                    Err(e) => this.set_toast(e, cx),
                                                }
                                            }))
                                            .child("清空图标缓存"),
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
                                                this.save_settings(cx);
                                                this.set_toast("已恢复全部默认设置", cx);
                                            }))
                                            .child("恢复默认"),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_disable_trash_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        div()
            .id("disable-trash-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(|_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.confirm_disable_trash_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("disable-trash-card")
                    .occlude()
                    .w(px(440.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.danger)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.danger)
                            .child("确认关闭废纸篓保护？"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child("关闭后，卸载应用、清理缓存与安装包将直接永久删除文件，无法从废纸篓还原。系统核心白名单仍会保持锁定。"),
                    )
                    .child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.warning_soft)
                            .border_1()
                            .border_color(p.warning)
                            .text_size(px(11.0))
                            .text_color(p.warning)
                            .child("提示：若无特殊释放空间需求，建议保持开启废纸篓保护，随时可在设置中重新打开。"),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("disable-trash-cancel")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_disable_trash_open = false;
                                        cx.notify();
                                    }))
                                    .child("保持开启（推荐）"),
                            )
                            .child(
                                div()
                                    .id("disable-trash-confirm")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(p.danger)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_disable_trash_open = false;
                                        this.settings.use_trash = false;
                                        this.save_settings(cx);
                                        this.set_toast(
                                            "已切换为永久删除模式，删除操作将无法还原",
                                            cx,
                                        );
                                    }))
                                    .child("确认永久删除模式"),
                            ),
                    ),
            )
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
                            .when_some(tag, |d, t| {
                                let is_danger = t == "永久删除模式";
                                let is_safe = t == "保护中";
                                d.child(badge(
                                    t,
                                    if is_danger {
                                        p.danger_soft
                                    } else if is_safe {
                                        p.success_soft
                                    } else {
                                        p.track
                                    },
                                    if is_danger {
                                        p.danger
                                    } else if is_safe {
                                        p.success
                                    } else {
                                        p.text_subtle
                                    },
                                ))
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
