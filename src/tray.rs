use std::time::{Duration, Instant};

use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/tray_icon_36.rgba");
const TRAY_ICON_SIZE: u32 = 36;
const BLUR_TOGGLE_DEBOUNCE_MS: u64 = 320;

pub enum TrayAction {
    /// 左键单击托盘图标（受失焦自动关闭防抖保护）
    TogglePopover,
    /// 右键菜单显式点击「快捷状态面板」
    OpenPopover,
    Show,
    OpenUpdates,
    OpenSettings,
    Quit,
}

fn updates_menu_label(loc: crate::i18n::Locale, update_count: usize) -> String {
    crate::i18n::shell::tray_updates_label(loc, update_count)
}

/// 面板因窗口失焦自动关闭后的极短时间内，抑制同一击左键点击图标重新弹起面板。
pub(crate) fn should_suppress_toggle_after_blur(last_blur: Option<Instant>, now: Instant) -> bool {
    last_blur.is_some_and(|ts| {
        now.saturating_duration_since(ts) < Duration::from_millis(BLUR_TOGGLE_DEBOUNCE_MS)
    })
}

pub struct TrayController {
    tray: TrayIcon,
    show_item: MenuItem,
    popover_item: MenuItem,
    updates_item: MenuItem,
    settings_item: MenuItem,
    quit_item: MenuItem,
    popover_id: MenuId,
    show_id: MenuId,
    updates_id: MenuId,
    settings_id: MenuId,
    quit_id: MenuId,
}

impl TrayController {
    pub fn new(managed_size: &str, update_count: usize) -> Result<Self, String> {
        let loc = crate::i18n::current_locale();
        let menu = Menu::new();
        let show_item = MenuItem::new(crate::i18n::shell::tray_open_app(loc), true, None);
        let popover_item = MenuItem::new(crate::i18n::shell::tray_quick_panel(loc), true, None);
        let updates_item = MenuItem::new(updates_menu_label(loc, update_count), true, None);
        let settings_item = MenuItem::new(crate::i18n::shell::tray_settings(loc), true, None);
        let quit_item = MenuItem::new(crate::i18n::shell::menu_quit(loc), true, None);

        let show_id = show_item.id().clone();
        let popover_id = popover_item.id().clone();
        let updates_id = updates_item.id().clone();
        let settings_id = settings_item.id().clone();
        let quit_id = quit_item.id().clone();

        let _ = menu.append(&show_item);
        let _ = menu.append(&popover_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&updates_item);
        let _ = menu.append(&settings_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        // macOS 原生 Retina Template 图标（36x36 @2x = 18x18pt，系统自动反色适配深/浅菜单栏）
        let icon = Icon::from_rgba_with_scale(
            TRAY_ICON_RGBA.to_vec(),
            TRAY_ICON_SIZE,
            TRAY_ICON_SIZE,
            2.0,
        )
        .map_err(|e| crate::i18n::shell::tray_err_icon(loc, &e))?;

        let tooltip = crate::i18n::shell::tray_tooltip_init(loc, managed_size, update_count);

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
            .with_menu_on_left_click(false)
            .with_menu_on_right_click(true)
            .build()
            .map_err(|e| crate::i18n::shell::tray_err_build(loc, &e))?;

        Ok(Self {
            tray,
            show_item,
            popover_item,
            updates_item,
            settings_item,
            quit_item,
            popover_id,
            show_id,
            updates_id,
            settings_id,
            quit_id,
        })
    }

    pub fn update_status_with_memory(
        &self,
        managed_size: &str,
        update_count: usize,
        pressure: appcycle_core::proc_ffi::MemoryPressure,
        mem_used: &str,
    ) {
        let loc = crate::i18n::current_locale();
        self.show_item
            .set_text(crate::i18n::shell::tray_open_app(loc));
        self.popover_item
            .set_text(crate::i18n::shell::tray_quick_panel(loc));
        self.updates_item
            .set_text(updates_menu_label(loc, update_count));
        self.updates_item.set_enabled(true);
        self.settings_item
            .set_text(crate::i18n::shell::tray_settings(loc));
        self.quit_item.set_text(crate::i18n::shell::menu_quit(loc));
        let critical = pressure == appcycle_core::proc_ffi::MemoryPressure::Critical;
        if update_count > 0 {
            let badge = if critical {
                format!(" {}!", update_count)
            } else {
                format!(" {}", update_count)
            };
            self.tray.set_title(Some(badge));
        } else {
            self.tray.set_title(Some(if critical { " !" } else { "" }));
        }
        let tooltip = if critical {
            crate::i18n::shell::tray_tooltip_critical(loc, mem_used, managed_size)
        } else if update_count > 0 {
            crate::i18n::shell::tray_tooltip_updates(loc, update_count, mem_used, managed_size)
        } else {
            crate::i18n::shell::tray_tooltip_normal(loc, mem_used, managed_size)
        };
        let _ = self.tray.set_tooltip(Some(tooltip));
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        if let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.popover_id {
                return Some(TrayAction::OpenPopover);
            } else if ev.id == self.show_id {
                return Some(TrayAction::Show);
            } else if ev.id == self.updates_id {
                return Some(TrayAction::OpenUpdates);
            } else if ev.id == self.settings_id {
                return Some(TrayAction::OpenSettings);
            } else if ev.id == self.quit_id {
                return Some(TrayAction::Quit);
            }
        }

        // 排空所有积压的悬停/移动事件，仅响应左键释放（避免 Control+左键触发右键菜单时误弹面板）
        let mut left_click_up = false;
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                left_click_up = true;
            }
        }
        if left_click_up {
            return Some(TrayAction::TogglePopover);
        }
        None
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
pub const POPOVER_WIDTH: f64 = 364.0;
pub const POPOVER_HEIGHT: f64 = 548.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect2D {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect2D {
    fn contains_point(self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

/// 在 AppKit 全局逻辑坐标系（左下角原点、Y 向上）下计算快捷面板左下角坐标：
/// - 水平以锚点中心（优先菜单栏图标中心，兜底鼠标 X）对齐，并裁剪到目标屏 `visibleFrame` 内；
/// - 垂直紧贴菜单栏 / 状态栏下沿留 6pt 呼吸间距，自动适配刘海屏、普通屏与多显示器。
fn compute_popover_appkit_origin(
    visible_frame: Rect2D,
    anchor_center_x: f64,
    anchor_bottom_y: Option<f64>,
    pop_w: f64,
    pop_h: f64,
) -> (f64, f64) {
    const EDGE_MARGIN: f64 = 10.0;
    const TOP_GAP: f64 = 6.0;

    let min_x = visible_frame.x + EDGE_MARGIN;
    let max_x = (visible_frame.x + visible_frame.w - pop_w - EDGE_MARGIN).max(min_x);
    let x = (anchor_center_x - pop_w / 2.0).clamp(min_x, max_x);

    let vis_top = visible_frame.y + visible_frame.h;
    let top_edge = anchor_bottom_y.map(|b| b.min(vis_top)).unwrap_or(vis_top) - TOP_GAP;
    let min_y = visible_frame.y + EDGE_MARGIN;
    let max_y = (vis_top - pop_h - TOP_GAP).max(min_y);
    let y = (top_edge - pop_h).clamp(min_y, max_y);
    (x, y)
}

/// 将 AppKit 坐标（左下角原点）转换为 GPUI 坐标（主屏左上角原点）。
fn appkit_origin_to_gpui_top_left(
    appkit_x: f64,
    appkit_y: f64,
    pop_h: f64,
    primary_screen_height: f64,
) -> (f64, f64) {
    (appkit_x, primary_screen_height - (appkit_y + pop_h))
}

#[cfg(target_os = "macos")]
fn resolve_popover_appkit_and_primary_height(pop_w: f64, pop_h: f64) -> Option<(f64, f64, f64)> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEvent, NSScreen};

    let mtm = MainThreadMarker::new()?;
    let screens = NSScreen::screens(mtm);
    if screens.is_empty() {
        return None;
    }
    let primary_h = screens.objectAtIndex(0).frame().size.height;
    let mouse = NSEvent::mouseLocation();

    let to_rect = |r: objc2_foundation::NSRect| Rect2D {
        x: r.origin.x,
        y: r.origin.y,
        w: r.size.width,
        h: r.size.height,
    };

    // 1. 定位鼠标当前所在的显示器（兼容主屏、外接副屏与负坐标布局）
    let mut target_screen = None;
    for screen in screens.iter() {
        if to_rect(screen.frame()).contains_point(mouse.x, mouse.y) {
            target_screen = Some(screen);
            break;
        }
    }
    let target_screen = target_screen
        .or_else(|| NSScreen::mainScreen(mtm))
        .unwrap_or_else(|| screens.objectAtIndex(0));
    let screen_frame = to_rect(target_screen.frame());
    let visible_frame = to_rect(target_screen.visibleFrame());

    // 2. 优先锚定落在当前显示器上的 AppCycle NSStatusBarWindow 图标矩形
    let app = NSApplication::sharedApplication(mtm);
    let mut status_anchor: Option<(f64, f64)> = None;
    for win in app.windows() {
        if !win.class().to_string().contains("StatusBar") {
            continue;
        }
        let wf = to_rect(win.frame());
        if wf.w <= 0.0 || wf.h <= 0.0 {
            continue;
        }
        let cx = wf.x + wf.w / 2.0;
        let cy = wf.y + wf.h / 2.0;
        if screen_frame.contains_point(cx, cy) {
            status_anchor = Some((cx, wf.y));
            break;
        }
    }

    let (anchor_cx, anchor_bottom_y) = match status_anchor {
        Some((cx, bottom_y)) => (cx, Some(bottom_y)),
        // 若被 Ice/Bartender 代理隐藏或副屏镜像栏未暴露 StatusBarWindow，则以鼠标 X + 该屏菜单栏底边兜底
        None => (mouse.x, None),
    };

    let (ax, ay) =
        compute_popover_appkit_origin(visible_frame, anchor_cx, anchor_bottom_y, pop_w, pop_h);
    Some((ax, ay, primary_h))
}

/// 计算快捷状态面板在 GPUI 全局坐标系下的左上角 `(x, y)`，用于首次创建窗口定位。
pub fn compute_tray_popover_gpui_origin(pop_w: f64, pop_h: f64) -> Option<(f64, f64)> {
    #[cfg(target_os = "macos")]
    {
        let (ax, ay, primary_h) = resolve_popover_appkit_and_primary_height(pop_w, pop_h)?;
        Some(appkit_origin_to_gpui_top_left(ax, ay, pop_h, primary_h))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (pop_w, pop_h);
        None
    }
}

/// 将已创建的快捷状态面板动态重定位到当前菜单栏图标正下方。
pub fn reposition_tray_popover_window(pop_w: f64, pop_h: f64) {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        use objc2_foundation::NSPoint;

        let Some((ax, ay, _)) = resolve_popover_appkit_and_primary_height(pop_w, pop_h) else {
            return;
        };
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.title().to_string() == POPOVER_WINDOW_TITLE {
                    win.setFrameOrigin(NSPoint::new(ax, ay));
                    break;
                }
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (pop_w, pop_h);
}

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

/// 将已创建的快捷状态面板重新锚定到菜单栏图标正下方并置前显示。
pub fn show_tray_popover_window() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        use objc2_foundation::NSPoint;

        let target_origin =
            resolve_popover_appkit_and_primary_height(POPOVER_WIDTH, POPOVER_HEIGHT)
                .map(|(ax, ay, _)| NSPoint::new(ax, ay));
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.title().to_string() == POPOVER_WINDOW_TITLE {
                    if let Some(origin) = target_origin {
                        win.setFrameOrigin(origin);
                    }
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

/// 检测主窗口当前是否可见且未最小化到 Dock。
pub fn is_main_window_visible() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            for win in app.windows() {
                if win.title().to_string() == MAIN_WINDOW_TITLE
                    && win.isVisible()
                    && !win.isMiniaturized()
                {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popover_centers_under_mid_menubar_icon_on_notch_display() {
        // 1512x982 刘海屏，顶部菜单栏高 37pt，底部 Dock 高 60pt
        let vis = Rect2D {
            x: 0.0,
            y: 60.0,
            w: 1512.0,
            h: 885.0, // vis_top = 945.0
        };
        let (x, y) = compute_popover_appkit_origin(vis, 1100.0, Some(945.0), 364.0, 382.0);
        assert_eq!(x, 1100.0 - 182.0);
        assert_eq!(y, 945.0 - 6.0 - 382.0);
        let (gx, gy) = appkit_origin_to_gpui_top_left(x, y, 382.0, 982.0);
        assert_eq!(gx, x);
        // 顶部距离 = 37pt 菜单栏 + 6pt 间距 = 43pt
        assert_eq!(gy, 43.0);
    }

    #[test]
    fn popover_clamps_to_right_edge_when_icon_near_corner() {
        let vis = Rect2D {
            x: 0.0,
            y: 0.0,
            w: 1440.0,
            h: 876.0,
        };
        let (x, y) = compute_popover_appkit_origin(vis, 1420.0, Some(876.0), 364.0, 382.0);
        assert_eq!(x, 1440.0 - 364.0 - 10.0);
        assert_eq!(y, 876.0 - 6.0 - 382.0);
    }

    #[test]
    fn popover_supports_negative_origin_secondary_display() {
        // 位于主屏左侧的外接副屏（x = -1920..0, 菜单栏 24pt）
        let vis = Rect2D {
            x: -1920.0,
            y: 0.0,
            w: 1920.0,
            h: 1056.0,
        };
        let (x, y) = compute_popover_appkit_origin(vis, -300.0, None, 364.0, 382.0);
        assert_eq!(x, -300.0 - 182.0);
        assert_eq!(y, 1056.0 - 6.0 - 382.0);

        // 图标靠副屏最左边缘时也正确裁剪
        let (lx, _) = compute_popover_appkit_origin(vis, -1910.0, None, 364.0, 382.0);
        assert_eq!(lx, -1920.0 + 10.0);
    }

    #[test]
    fn updates_menu_label_reflects_count() {
        assert_eq!(
            updates_menu_label(crate::i18n::Locale::ZhHans, 0),
            "检查更新"
        );
        assert_eq!(
            updates_menu_label(crate::i18n::Locale::ZhHans, 3),
            "查看可用更新 (3)"
        );
        assert_eq!(
            updates_menu_label(crate::i18n::Locale::En, 0),
            "Check for Updates"
        );
        assert_eq!(
            updates_menu_label(crate::i18n::Locale::En, 3),
            "View Updates (3)"
        );
    }

    #[test]
    fn blur_debounce_suppresses_immediate_left_click_reopen() {
        let now = Instant::now();
        assert!(!should_suppress_toggle_after_blur(None, now));
        assert!(should_suppress_toggle_after_blur(
            Some(now - Duration::from_millis(120)),
            now
        ));
        assert!(!should_suppress_toggle_after_blur(
            Some(now - Duration::from_millis(320)),
            now
        ));
        assert!(!should_suppress_toggle_after_blur(
            Some(now - Duration::from_millis(500)),
            now
        ));
    }
}
