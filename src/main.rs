mod app_actions;
mod app_actions_clean;
mod app_view;
mod cli;
mod cli_evolution;
mod cli_runtime;
mod i18n;
mod launch_opts;
mod notify;
mod runtime_actions;
mod search_ime;
mod search_input;
mod text_edit;
mod text_input_ui;
mod theme;
mod tray;
mod ui;
mod views;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use app_view::{AppCycleView, NavSection};
use gpui::{
    App, AppContext, Bounds, Entity, Global, KeyBinding, Menu, MenuItem, TitlebarOptions,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, actions, point, px, size,
};

actions!(
    appcycle,
    [QuitApp, PasteText, CopyText, CutText, SelectAllText]
);
use tray::{
    POPOVER_HEIGHT, POPOVER_WIDTH, POPOVER_WINDOW_TITLE, TrayAction, TrayController,
    compute_tray_popover_gpui_origin, hide_all_windows, hide_tray_popover_window,
    is_tray_popover_visible, reposition_tray_popover_window, set_dock_icon_visible,
    show_main_window, show_tray_popover_window,
};
use views::tray_popover::TrayPopoverView;

#[derive(Clone)]
pub(crate) struct GlobalTrayState {
    pub(crate) controller: Rc<RefCell<Option<TrayController>>>,
    pub(crate) main_window: Rc<RefCell<Option<WindowHandle<AppCycleView>>>>,
    pub(crate) main_entity: Rc<RefCell<Option<Entity<AppCycleView>>>>,
    pub(crate) popover_window: Rc<RefCell<Option<WindowHandle<TrayPopoverView>>>>,
    pub(crate) popover_opening: Rc<Cell<bool>>,
    pub(crate) last_popover_blur_close: Rc<Cell<Option<std::time::Instant>>>,
    pub(crate) has_launched_once: Rc<Cell<bool>>,
}

impl Global for GlobalTrayState {}

/// 退出前统一安全清理：自动解冻所有本次会话挂起的进程并销毁临时管理员会话。
pub(crate) fn cleanup_before_quit() {
    let _ = appcycle_core::runtime::thaw_all_frozen_processes();
    appcycle_core::admin_session::lock_admin_session();
}

#[cfg(target_os = "macos")]
fn install_termination_signal_safety_net() {
    use std::ffi::{c_int, c_void};
    use std::sync::atomic::{AtomicI32, Ordering};

    static SIGNAL_PIPE_WR: AtomicI32 = AtomicI32::new(-1);

    unsafe extern "C" {
        fn pipe(fds: *mut c_int) -> c_int;
        fn read(fd: c_int, buf: *mut c_void, nbyte: usize) -> isize;
        fn write(fd: c_int, buf: *const c_void, nbyte: usize) -> isize;
        fn fcntl(fd: c_int, cmd: c_int, arg: c_int) -> c_int;
        fn signal(sig: c_int, handler: usize) -> usize;
        fn __error() -> *mut c_int;
    }

    // 100% POSIX async-signal-safe：信号处理函数内仅向非阻塞自管道写入 1 字节，绝不触碰 Mutex 或堆分配
    extern "C" fn on_term_signal(sig: c_int) {
        let fd = SIGNAL_PIPE_WR.load(Ordering::Relaxed);
        if fd >= 0 {
            let b: u8 = sig as u8;
            unsafe {
                let _ = write(fd, (&b as *const u8).cast::<c_void>(), 1);
            }
        }
    }

    let mut fds = [-1, -1];
    if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
        return;
    }
    const F_SETFD: c_int = 2;
    const F_SETFL: c_int = 4;
    const FD_CLOEXEC: c_int = 1;
    const O_NONBLOCK: c_int = 0x0004;
    unsafe {
        let _ = fcntl(fds[0], F_SETFD, FD_CLOEXEC);
        let _ = fcntl(fds[1], F_SETFD, FD_CLOEXEC);
        let _ = fcntl(fds[1], F_SETFL, O_NONBLOCK);
    }
    SIGNAL_PIPE_WR.store(fds[1], Ordering::Release);
    let rd_fd = fds[0];
    let _ = std::thread::Builder::new()
        .name("appcycle-sig-guard".into())
        .spawn(move || {
            const EINTR: c_int = 4;
            let mut b = 0u8;
            loop {
                let n = unsafe { read(rd_fd, (&mut b as *mut u8).cast::<c_void>(), 1) };
                if n > 0 {
                    cleanup_before_quit();
                    std::process::exit(0);
                }
                if n < 0 {
                    let err = unsafe {
                        let ptr = __error();
                        if ptr.is_null() { 0 } else { *ptr }
                    };
                    if err == EINTR {
                        continue;
                    }
                }
                break;
            }
        });

    const SIGINT: c_int = 2;
    const SIGTERM: c_int = 15;
    unsafe {
        let _ = signal(SIGINT, on_term_signal as *const () as usize);
        let _ = signal(SIGTERM, on_term_signal as *const () as usize);
    }
}

#[cfg(not(target_os = "macos"))]
fn install_termination_signal_safety_net() {}

/// 隐藏快捷状态面板（采用 `orderOut` 复用窗口，永不销毁 `NSView`，避免 macOS AppKit `_NSTouchBarFinderObservation` 崩溃）。
pub(crate) fn close_tray_popover() {
    hide_tray_popover_window();
}

/// 由窗口失焦自动触发的隐藏，记录时间戳以防左键再次点击图标时先关后开。
pub(crate) fn close_tray_popover_from_blur(cx: &App) {
    if let Some(state) = cx.try_global::<GlobalTrayState>() {
        state
            .last_popover_blur_close
            .set(Some(std::time::Instant::now()));
    }
    hide_tray_popover_window();
}

pub(crate) fn open_or_toggle_tray_popover(cx: &mut App) {
    open_or_toggle_tray_popover_inner(cx, false);
}

fn open_or_toggle_tray_popover_inner(cx: &mut App, from_tray_left_click: bool) {
    let state = cx.global::<GlobalTrayState>().clone();
    if state.popover_opening.get() {
        return;
    }
    if is_tray_popover_visible() {
        state.last_popover_blur_close.set(None);
        hide_tray_popover_window();
        return;
    }
    if from_tray_left_click
        && tray::should_suppress_toggle_after_blur(
            state.last_popover_blur_close.get(),
            std::time::Instant::now(),
        )
    {
        state.last_popover_blur_close.set(None);
        return;
    }
    state.last_popover_blur_close.set(None);
    if let Some(ent) = state.main_entity.borrow().clone() {
        ent.update(cx, |view, cx| view.refresh_runtime_now(false, cx));
    }
    // 先释放 RefCell 的只读借用，复用失败时才能清空失效句柄。
    let existing_popover = state.popover_window.borrow().as_ref().cloned();
    if let Some(pop) = existing_popover {
        let ok = pop
            .update(cx, |view, window, cx| {
                view.reset_focus(window, cx);
                window.activate_window();
                cx.notify();
            })
            .is_ok();
        if ok && show_tray_popover_window() {
            cx.activate(true);
            return;
        }
        *state.popover_window.borrow_mut() = None;
    }
    state.popover_opening.set(true);
    let pop_w = px(POPOVER_WIDTH as f32);
    let pop_h = px(POPOVER_HEIGHT as f32);
    let bounds =
        if let Some((x, y)) = compute_tray_popover_gpui_origin(POPOVER_WIDTH, POPOVER_HEIGHT) {
            Bounds::new(point(px(x as f32), px(y as f32)), size(pop_w, pop_h))
        } else if let Some(disp) = cx.primary_display() {
            let db = disp.bounds();
            let x = (db.origin.x + db.size.width - pop_w - px(14.0)).max(db.origin.x + px(12.0));
            let y = db.origin.y + px(36.0);
            Bounds::new(point(x, y), size(pop_w, pop_h))
        } else {
            Bounds::centered(None, size(pop_w, pop_h), cx)
        };
    let pop_slot = state.popover_window.clone();
    let opening = state.popover_opening.clone();
    let task = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            kind: WindowKind::PopUp,
            titlebar: None,
            is_resizable: false,
            focus: true,
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title(POPOVER_WINDOW_TITLE);
            reposition_tray_popover_window(POPOVER_WIDTH, POPOVER_HEIGHT);
            let view = cx.new(|cx| TrayPopoverView::new(window, cx));
            // 始终以隐藏代替销毁 NSWindow，彻底杜绝 macOS _NSTouchBarFinderObservation KVO 崩溃
            window.on_window_should_close(cx, move |_window, _cx| {
                hide_tray_popover_window();
                false
            });
            view
        },
    );
    cx.spawn(async move |_cx| {
        if let Ok(handle) = task.await {
            *pop_slot.borrow_mut() = Some(handle);
        }
        opening.set(false);
    })
    .detach();
    cx.activate(true);
}

pub(crate) fn open_or_focus_main_window(
    cx: &mut App,
    nav_override: Option<NavSection>,
    rescan: bool,
) {
    close_tray_popover();
    let allow_activate = cx
        .try_global::<launch_opts::GuiLaunchOptions>()
        .map(|o| !o.no_activate)
        .unwrap_or(true);
    if allow_activate {
        set_dock_icon_visible(true);
    }
    let state = cx.global::<GlobalTrayState>().clone();

    let existing_window = state.main_window.borrow().as_ref().cloned();
    if let Some(handle) = existing_window {
        let updated = handle.update(cx, |view, window, cx| {
            if let Some(nav) = nav_override {
                view.nav = nav;
            }
            if rescan && !view.scanning {
                view.trigger_scan(cx);
            }
            if allow_activate {
                window.activate_window();
            }
            cx.notify();
        });
        if updated.is_ok() {
            show_main_window();
            if allow_activate {
                cx.activate(true);
            }
            return;
        }
        *state.main_window.borrow_mut() = None;
        *state.main_entity.borrow_mut() = None;
    }

    let bounds = Bounds::centered(None, size(px(1180.0), px(760.0)), cx);
    let ent_slot = state.main_entity.clone();
    let tray_slot = state.controller.clone();

    let win_slot_done = state.main_window.clone();
    let win_slot_for_close = state.main_window.clone();
    let open_task = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(1080.0), px(640.0))),
            focus: allow_activate,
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
            let win_slot_close = win_slot_for_close.clone();
            let ent_slot_close = ent_slot.clone();
            window.on_window_should_close(cx, move |_window, cx| {
                let _ = weak.update(cx, |view, cx| {
                    view.cancel_sudo_modal(cx);
                    view.cancel_native_confirm_modal(cx);
                });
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
                *win_slot_close.borrow_mut() = None;
                *ent_slot_close.borrow_mut() = None;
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
    if allow_activate {
        cx.activate(true);
    }
}

pub(crate) fn refresh_app_menus(cx: &mut App) {
    let loc = i18n::current_locale();
    cx.set_menus([
        Menu::new("AppCycle").items([MenuItem::action(i18n::shell::menu_quit(loc), QuitApp)]),
        Menu::new(i18n::shell::menu_edit(loc)).items([
            MenuItem::action(i18n::shell::menu_cut(loc), CutText),
            MenuItem::action(i18n::shell::menu_copy(loc), CopyText),
            MenuItem::action(i18n::shell::menu_paste(loc), PasteText),
            MenuItem::action(i18n::shell::menu_select_all(loc), SelectAllText),
        ]),
    ]);
}

fn main() -> ExitCode {
    if let Some(code) = cli::try_run_cli() {
        return code;
    }
    let gui_launch_opts = match launch_opts::parse_current_args() {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let _ = appcycle_core::runtime::recover_stale_frozen_processes_on_startup();
    install_termination_signal_safety_net();
    let app = gpui_platform::application();
    app.on_reopen(|cx| {
        open_or_focus_main_window(cx, None, false);
    });
    app.run(move |cx: &mut App| {
        let tray_state = GlobalTrayState {
            controller: Rc::new(RefCell::new(None)),
            main_window: Rc::new(RefCell::new(None)),
            main_entity: Rc::new(RefCell::new(None)),
            popover_window: Rc::new(RefCell::new(None)),
            popover_opening: Rc::new(Cell::new(false)),
            last_popover_blur_close: Rc::new(Cell::new(None)),
            has_launched_once: Rc::new(Cell::new(false)),
        };
        cx.set_global(gui_launch_opts.clone());
        cx.set_global(tray_state.clone());
        cx.on_app_quit(|_cx| {
            cleanup_before_quit();
            async {}
        })
        .detach();
        cx.on_action(|_: &QuitApp, cx| {
            cleanup_before_quit();
            cx.quit();
        });
        let effective_lang =
            gui_launch_opts.effective_language(appcycle_core::AppSettings::load().language);
        i18n::sync_locale(effective_lang);
        cx.bind_keys([
            KeyBinding::new("cmd-q", QuitApp, None),
            KeyBinding::new("cmd-v", PasteText, Some("TextInput")),
            KeyBinding::new("cmd-shift-v", PasteText, Some("TextInput")),
            KeyBinding::new("cmd-c", CopyText, Some("TextInput")),
            KeyBinding::new("cmd-x", CutText, Some("TextInput")),
            KeyBinding::new("cmd-a", SelectAllText, Some("TextInput")),
        ]);
        refresh_app_menus(cx);
        if !gui_launch_opts.no_activate {
            notify::request_notification_permission();
        }

        // 全局托盘轮询器：不随主窗口销毁而停止，确保待机态点击托盘随时可唤回
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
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
                    TrayAction::TogglePopover => open_or_toggle_tray_popover_inner(cx, true),
                    TrayAction::OpenPopover => open_or_toggle_tray_popover_inner(cx, false),
                    TrayAction::Show => open_or_focus_main_window(cx, None, false),
                    TrayAction::OpenUpdates => {
                        open_or_focus_main_window(cx, Some(NavSection::Updates), false);
                        if let Some(ent) = tray_state.main_entity.borrow().clone() {
                            ent.update(cx, |view, cx| {
                                if view.visible_updates().is_empty()
                                    && !view.scanning
                                    && !view.checking_updates
                                {
                                    view.trigger_manual_update_check(cx);
                                }
                            });
                        }
                    }
                    TrayAction::OpenSettings => {
                        open_or_focus_main_window(cx, Some(NavSection::Settings), false);
                    }
                    TrayAction::Quit => {
                        cleanup_before_quit();
                        cx.quit();
                    }
                });
            }
        })
        .detach();

        open_or_focus_main_window(cx, gui_launch_opts.initial_nav, false);
    });
    ExitCode::SUCCESS
}
