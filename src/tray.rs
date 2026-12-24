use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/tray_icon_36.rgba");
const TRAY_ICON_SIZE: u32 = 36;

pub enum TrayAction {
    OpenPopover,
    Show,
    OpenUpdates,
    OpenMigration,
    ToggleTheme,
    Rescan,
    Quit,
}

pub struct TrayController {
    tray: TrayIcon,
    stats_item: MenuItem,
    updates_item: MenuItem,
    popover_id: MenuId,
    show_id: MenuId,
    updates_id: MenuId,
    migration_id: MenuId,
    theme_id: MenuId,
    rescan_id: MenuId,
    quit_id: MenuId,
}

impl TrayController {
    pub fn new(managed_size: &str, update_count: usize) -> Result<Self, String> {
        let menu = Menu::new();
        let popover_item = MenuItem::new("打开快捷状态面板", true, None);
        let show_item = MenuItem::new("打开 AppCycle 主窗口", true, None);
        let updates_label = if update_count > 0 {
            format!("查看可用更新 ({} 项)", update_count)
        } else {
            "当前无可用更新".to_string()
        };
        let updates_item = MenuItem::new(updates_label, update_count > 0, None);
        let migration_item = MenuItem::new("换机迁移 (Brewfile)…", true, None);
        let theme_item = MenuItem::new("切换深色 / 浅色模式", true, None);
        let rescan_item = MenuItem::new("立即重新扫描", true, None);
        let stats_item = MenuItem::new(format!("已管理空间：{}", managed_size), false, None);
        let quit_item = MenuItem::new("退出 AppCycle", true, None);

        let popover_id = popover_item.id().clone();
        let show_id = show_item.id().clone();
        let updates_id = updates_item.id().clone();
        let migration_id = migration_item.id().clone();
        let theme_id = theme_item.id().clone();
        let rescan_id = rescan_item.id().clone();
        let quit_id = quit_item.id().clone();

        let _ = menu.append(&popover_item);
        let _ = menu.append(&show_item);
        let _ = menu.append(&updates_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&migration_item);
        let _ = menu.append(&theme_item);
        let _ = menu.append(&rescan_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&stats_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        // macOS 原生 Retina Template 图标（36x36 @2x = 18x18pt，系统自动反色适配深/浅菜单栏）
        let icon = Icon::from_rgba_with_scale(
            TRAY_ICON_RGBA.to_vec(),
            TRAY_ICON_SIZE,
            TRAY_ICON_SIZE,
            2.0,
        )
        .map_err(|e| format!("加载菜单栏图标失败: {}", e))?;

        let tooltip = if update_count > 0 {
            format!("AppCycle · {} 项可用更新", update_count)
        } else {
            "AppCycle · macOS 软件生命周期管理".to_string()
        };

        let title = if update_count > 0 {
            format!(" {}", update_count)
        } else {
            String::new()
        };

        let tray = TrayIconBuilder::new()
            .with_icon_templated(icon)
            .with_title(title)
            .with_tooltip(tooltip)
            .with_menu(Box::new(menu))
            .build()
            .map_err(|e| format!("创建菜单栏图标失败: {}", e))?;

        Ok(Self {
            tray,
            stats_item,
            updates_item,
            popover_id,
            show_id,
            updates_id,
            migration_id,
            theme_id,
            rescan_id,
            quit_id,
        })
    }

    pub fn update_status(&self, managed_size: &str, update_count: usize) {
        self.stats_item
            .set_text(format!("已管理空间：{}", managed_size));
        if update_count > 0 {
            self.updates_item
                .set_text(format!("查看可用更新 ({} 项)", update_count));
            self.updates_item.set_enabled(true);
            self.tray.set_title(Some(format!(" {}", update_count)));
        } else {
            self.updates_item.set_text("当前无可用更新");
            self.updates_item.set_enabled(false);
            self.tray.set_title(Some(""));
        }
        let tooltip = if update_count > 0 {
            format!("AppCycle · {} 项可用更新", update_count)
        } else {
            "AppCycle · macOS 软件生命周期管理".to_string()
        };
        let _ = self.tray.set_tooltip(Some(tooltip));
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        let ev = MenuEvent::receiver().try_recv().ok()?;
        if ev.id == self.popover_id {
            Some(TrayAction::OpenPopover)
        } else if ev.id == self.show_id {
            Some(TrayAction::Show)
        } else if ev.id == self.updates_id {
            Some(TrayAction::OpenUpdates)
        } else if ev.id == self.migration_id {
            Some(TrayAction::OpenMigration)
        } else if ev.id == self.theme_id {
            Some(TrayAction::ToggleTheme)
        } else if ev.id == self.rescan_id {
            Some(TrayAction::Rescan)
        } else if ev.id == self.quit_id {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }
}

/// 控制 macOS 程序坞（Dock）图标显隐：
/// - `false`：切换为 `Accessory` 模式，移出 Dock，仅保留顶部菜单栏托盘图标；
/// - `true`：切换回 `Regular` 模式，恢复 Dock 图标与窗口激活能力。
pub fn set_dock_icon_visible(visible: bool) {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            let policy = if visible {
                NSApplicationActivationPolicy::Regular
            } else {
                NSApplicationActivationPolicy::Accessory
            };
            let _ = app.setActivationPolicy(policy);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = visible;
}

/// 触发当前主窗口的原生 `performClose:`，与点击左上角红叉走完全一致的关闭流程。
pub fn perform_close_key_window() {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            if let Some(win) = app.keyWindow() {
                win.performClose(None);
            }
        }
    }
}

pub const MAIN_WINDOW_TITLE: &str = "AppCycle";
pub const POPOVER_WINDOW_TITLE: &str = "AppCyclePopover";

/// 隐藏所有 AppCycle 窗口（主窗口 + 快捷面板）而不销毁 `NSView`，
/// 规避 macOS AppKit `_NSTouchBarFinderObservation` 在关窗销毁视图时的 KVO 崩溃。
pub fn hide_all_windows() {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.isVisible() && !win.class().to_string().contains("StatusBar") {
                    win.orderOut(None);
                }
            }
        }
    }
}

/// 隐藏快捷状态面板（不销毁 NSWindow，避免 macOS `_NSTouchBarFinderObservation` 崩溃）。
pub fn hide_tray_popover_window() {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.title().to_string() == POPOVER_WINDOW_TITLE {
                    win.orderOut(None);
                }
            }
        }
    }
}

/// 将已创建的快捷状态面板置前显示。
pub fn show_tray_popover_window() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.title().to_string() == POPOVER_WINDOW_TITLE {
                    win.makeKeyAndOrderFront(None);
                    return true;
                }
            }
        }
    }
    false
}

/// 检测快捷状态面板当前是否可见。
pub fn is_tray_popover_visible() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.title().to_string() == POPOVER_WINDOW_TITLE && win.isVisible() {
                    return true;
                }
            }
        }
    }
    false
}

/// 将已隐藏的 AppCycle 主窗口重新置前显示（精确匹配主窗口标题，绝不误拉出已隐藏的快捷面板）。
pub fn show_main_window() {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.title().to_string() == MAIN_WINDOW_TITLE {
                    win.makeKeyAndOrderFront(None);
                }
            }
        }
    }
}
