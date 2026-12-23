mod app_actions;
mod app_view;
mod notify;
mod search_input;
mod theme;
mod tray;
mod ui;
mod views;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use app_view::{AppCycleView, NavSection};
use gpui::{
    App, AppContext, Bounds, Entity, Global, TitlebarOptions, WindowBounds, WindowHandle,
    WindowOptions, px, size,
};
use tray::{TrayAction, TrayController, hide_all_windows, set_dock_icon_visible, show_main_window};

#[derive(Clone)]
pub(crate) struct GlobalTrayState {
    pub(crate) controller: Rc<RefCell<Option<TrayController>>>,
    pub(crate) main_window: Rc<RefCell<Option<WindowHandle<AppCycleView>>>>,
    pub(crate) main_entity: Rc<RefCell<Option<Entity<AppCycleView>>>>,
    pub(crate) has_launched_once: Rc<Cell<bool>>,
}

impl Global for GlobalTrayState {}

fn open_or_focus_main_window(cx: &mut App, nav_override: Option<NavSection>, rescan: bool) {
    set_dock_icon_visible(true);
    let state = cx.global::<GlobalTrayState>().clone();

    if let Some(handle) = state.main_window.borrow().as_ref().cloned() {
        let updated = handle.update(cx, |view, window, cx| {
            if let Some(nav) = nav_override {
                view.nav = nav;
            }
            if rescan && !view.scanning {
                view.trigger_scan(cx);
            }
            window.activate_window();
            cx.notify();
        });
        if updated.is_ok() {
            show_main_window();
            cx.activate(true);
            return;
        }
        *state.main_window.borrow_mut() = None;
        *state.main_entity.borrow_mut() = None;
    }

    let bounds = Bounds::centered(None, size(px(1180.0), px(760.0)), cx);
    let ent_slot = state.main_entity.clone();
    let tray_slot = state.controller.clone();

    let win_slot_done = state.main_window.clone();
    let open_task = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(1080.0), px(640.0))),
            titlebar: Some(TitlebarOptions {
                title: Some("AppCycle".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        },
        move |window, cx| {
            let entity = cx.new(AppCycleView::new);
            if let Some(nav) = nav_override {
                entity.update(cx, |view, _| {
                    view.nav = nav;
                });
            }
            if rescan {
                entity.update(cx, |view, cx| {
                    if !view.scanning {
                        view.trigger_scan(cx);
                    }
                });
            }
            let weak = entity.downgrade();
            let tray_slot_close = tray_slot.clone();
            window.on_window_should_close(cx, move |_window, cx| {
                let keep_resident = weak
                    .read_with(cx, |view, _| view.settings.menu_bar_resident)
                    .unwrap_or(false)
                    && tray_slot_close.borrow().is_some();
                if keep_resident {
                    // 常驻模式：隐藏窗口并移出 Dock，保留右上角托盘图标。
                    // 不真销毁 NSView 以规避 macOS AppKit _NSTouchBarFinderObservation KVO 崩溃。
                    hide_all_windows();
                    set_dock_icon_visible(false);
                    return false;
                }
                true
            });
            *ent_slot.borrow_mut() = Some(entity.clone());
            entity
        },
    );
    cx.spawn(async move |_cx| {
        if let Ok(handle) = open_task.await {
            *win_slot_done.borrow_mut() = Some(handle);
        }
    })
    .detach();
    cx.activate(true);
}

fn main() {
    let app = gpui_platform::application();
    app.on_reopen(|cx| {
        open_or_focus_main_window(cx, None, false);
    });
    app.run(|cx: &mut App| {
        let tray_state = GlobalTrayState {
            controller: Rc::new(RefCell::new(None)),
            main_window: Rc::new(RefCell::new(None)),
            main_entity: Rc::new(RefCell::new(None)),
            has_launched_once: Rc::new(Cell::new(false)),
        };
        cx.set_global(tray_state.clone());
        notify::request_notification_permission();

        // 全局托盘轮询器：不随主窗口销毁而停止，确保待机态点击托盘随时可唤回
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let action = tray_state
                    .controller
                    .borrow()
                    .as_ref()
                    .and_then(|t| t.poll_action());
                let Some(act) = action else {
                    continue;
                };
                cx.update(|cx| match act {
                    TrayAction::Show => open_or_focus_main_window(cx, None, false),
                    TrayAction::OpenUpdates => {
                        open_or_focus_main_window(cx, Some(NavSection::Updates), false);
                    }
                    TrayAction::Rescan => open_or_focus_main_window(cx, None, true),
                    TrayAction::Quit => cx.quit(),
                });
            }
        })
        .detach();

        open_or_focus_main_window(cx, None, false);
    });
}
