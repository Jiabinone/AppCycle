use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use appcycle_core::autostart::is_login_autostart_enabled;
use appcycle_core::cache::load_snapshot_cache;
use appcycle_core::discover::{DiscoverItem, DiscoverSource};
use appcycle_core::fs_utils::{VolumeSpace, root_volume_space};
use appcycle_core::history::{load_history, save_history};
use appcycle_core::watcher::{AppRemovalEvent, snapshot_app_paths};
use appcycle_core::{
    AppEntry, AppSettings, Arch, CleanupItem, CleanupKind, HistoryEntry, HistoryKind, StartupItem,
    UpdateItem, UpdateSource, deduped_total_bytes, format_size, mark_shared_residuals,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, ScrollHandle, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::theme::{Palette, ThemeMode};
use crate::tray::TrayController;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavSection {
    Apps,
    Discover,
    Updates,
    Cleanup,
    Startup,
    Runtime,
    History,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppFilter {
    All,
    Running,
    Updatable,
    IntelOnly,
    Universal,
    Large,
    Unused,
    WebApps,
    Adoptable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppSort {
    SizeDesc,
    MemoryDesc,
    NameAsc,
    LastOpened,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupFilter {
    All,
    Enabled,
    Disabled,
    Running,
    UserAgent,
    SystemDaemon,
    Missing,
}

#[derive(Clone, Debug)]
pub(crate) struct UninstallModal {
    pub(crate) app_id: usize,
    pub(crate) app_name: String,
    pub(crate) bundle_id: String,
    pub(crate) binary_bytes: u64,
    pub(crate) residual_bytes: u64,
    pub(crate) residual_count: usize,
    pub(crate) related_apps: Vec<(usize, String, u64)>,
}

pub struct AppCycleView {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) theme: ThemeMode,
    pub(crate) settings: AppSettings,
    pub(crate) nav: NavSection,
    pub(crate) loading: bool,
    pub(crate) scanning: bool,
    pub(crate) scan_progress_ratio: f32,
    pub(crate) scan_progress_label: String,
    pub(crate) checking_updates: bool,
    pub(crate) update_check_label: String,
    pub(crate) mas_installed: bool,
    pub(crate) installing_mas: bool,
    pub(crate) toolchain_inventory: appcycle_core::toolchain_probe::ToolchainInventory,
    pub(crate) upgrading_all: bool,
    pub(crate) batch_upgrade_progress: Option<(usize, usize, f32, String)>,
    pub(crate) active_updates: HashMap<String, (f32, String)>,
    pub(crate) apps: Vec<AppEntry>,
    pub(crate) selected_app_id: Option<usize>,
    pub(crate) app_filter: AppFilter,
    pub(crate) app_sort: AppSort,
    pub(crate) search_query: String,
    pub(crate) search_focused: bool,
    pub(crate) search_cursor: usize,
    pub(crate) search_marked_range: Option<Range<usize>>,
    pub(crate) text_selection_anchor: Option<(crate::search_ime::ActiveTextSlot, usize)>,
    pub(crate) dragging_text_slot: Option<crate::search_ime::ActiveTextSlot>,
    pub(crate) text_layouts: Rc<
        RefCell<
            HashMap<crate::search_ime::ActiveTextSlot, crate::text_input_ui::TextLayoutSnapshot>,
        >,
    >,
    pub(crate) text_scroll_x: Rc<RefCell<HashMap<crate::search_ime::ActiveTextSlot, gpui::Pixels>>>,
    pub(crate) group_by_suite: bool,
    pub(crate) expanded_suites: HashSet<String>,
    pub(crate) modal_related_selected: HashSet<usize>,
    pub(crate) apps_scroll_handle: ScrollHandle,
    pub(crate) pending_scroll_app_id: Cell<Option<usize>>,
    pub(crate) updates: Vec<UpdateItem>,
    pub(crate) update_source_filter: UpdateSource,
    pub(crate) show_ignored_updates: bool,
    pub(crate) cleanup_items: Vec<CleanupItem>,
    pub(crate) cleanup_filter: Option<CleanupKind>,
    pub(crate) cleanup_collapsed_groups: HashSet<String>,
    pub(crate) cleanup_modal_open: bool,
    pub(crate) confirm_disable_trash_open: bool,
    pub(crate) shortcuts_modal_open: bool,
    pub(crate) command_palette_open: bool,
    pub(crate) command_query: String,
    pub(crate) command_cursor: usize,
    pub(crate) command_marked_range: Option<Range<usize>>,
    pub(crate) command_selected: usize,
    pub(crate) recording_shortcut: Option<&'static str>,
    pub(crate) top_apps_expanded: bool,
    pub(crate) startup_items: Vec<StartupItem>,
    pub(crate) startup_filter: StartupFilter,
    pub(crate) startup_delete_confirm: Option<StartupItem>,
    pub(crate) reset_confirm_app_id: Option<usize>,
    pub(crate) adopt: crate::views::adopt_actions::AdoptUiState,
    pub(crate) self_update: crate::views::self_update_modal::SelfUpdateUiState,
    pub(crate) roadmap: crate::views::roadmap_state::RoadmapUiState,
    pub(crate) runtime: crate::runtime_actions::RuntimeUiState,
    pub(crate) discover_query: String,
    pub(crate) discover_cursor: usize,
    pub(crate) discover_marked_range: Option<Range<usize>>,
    pub(crate) discover_focused: bool,
    pub(crate) discover_source: DiscoverSource,
    pub(crate) discover_results: Vec<DiscoverItem>,
    pub(crate) discover_loading: bool,
    pub(crate) discover_installing: HashSet<String>,
    pub(crate) custom_source_modal:
        Option<crate::views::custom_source_modal::CustomSourceModalState>,
    pub(crate) sudo_modal: Option<crate::views::sudo_modal::SudoPromptModal>,
    pub(crate) confirm_modal: Option<crate::views::snapshot_prompt::NativeConfirmModal>,
    pub(crate) sudo_touch_id_enabled: bool,
    pub(crate) toggling_sudo_touch_id: bool,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) history_filter: Option<HistoryKind>,
    pub(crate) modal: Option<UninstallModal>,
    pub(crate) toast: Option<String>,
    pub(crate) toast_seq: u64,
    pub(crate) app_snapshot_map: HashMap<String, (String, String)>,
    pub(crate) pending_removal: Option<AppRemovalEvent>,
    pub(crate) reclaimed_total_bytes: u64,
    pub(crate) volume_space: Option<VolumeSpace>,
    pub(crate) fda_granted: bool,
    pub(crate) notified_update_keys: HashSet<String>,
    pub(crate) last_update_check: Instant,
}

impl AppCycleView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut settings = AppSettings::load();
        if let Some(opts) = cx.try_global::<crate::launch_opts::GuiLaunchOptions>() {
            opts.apply_to_settings(&mut settings);
        }
        // 后台目录查询早于首次保存，必须先应用 --no-scan 的会话级离线设置。
        settings.sync_offline_checks();
        crate::i18n::sync_locale(settings.language);
        settings.launch_at_login = is_login_autostart_enabled();
        let initial_theme = if settings.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let auto_scan = settings.auto_scan_on_launch;
        let cached = load_snapshot_cache();
        let has_cache = cached.is_some();
        let (mut init_apps, mut init_updates, mut init_cleanup, mut init_startup) = match cached {
            Some(snap) => (
                snap.apps,
                snap.updates,
                snap.cleanup_items,
                snap.startup_items,
            ),
            None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
        appcycle_core::i18n_refresh::relocalize_app_state(
            &mut init_apps,
            &mut init_cleanup,
            &mut init_startup,
            &mut init_updates,
            &mut [],
            crate::i18n::current_locale(),
        );
        let init_fda = appcycle_core::fs_utils::check_full_disk_access();
        let init_mas = ["/opt/homebrew/bin/mas", "/usr/local/bin/mas"]
            .into_iter()
            .any(|p| std::path::Path::new(p).is_file());
        let init_selected = init_apps.first().map(|a| a.id);

        let initial_history: Vec<HistoryEntry> = load_history()
            .into_iter()
            .filter(|e| !e.title.starts_with("刷新本机快照") && e.title != "AppCycle Core 已启动")
            .collect();
        let init_runtime = crate::runtime_actions::RuntimeUiState::new(&init_apps, &init_startup);
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            theme: initial_theme,
            settings,
            nav: NavSection::Apps,
            loading: auto_scan && !has_cache,
            scanning: false,
            scan_progress_ratio: 0.0,
            scan_progress_label: String::new(),
            checking_updates: false,
            update_check_label: String::new(),
            mas_installed: init_mas,
            installing_mas: false,
            toolchain_inventory: Default::default(),
            upgrading_all: false,
            batch_upgrade_progress: None,
            active_updates: HashMap::new(),
            apps: init_apps,
            selected_app_id: init_selected,
            app_filter: AppFilter::All,
            app_sort: AppSort::SizeDesc,
            search_query: String::new(),
            search_focused: false,
            search_cursor: 0,
            search_marked_range: None,
            text_selection_anchor: None,
            dragging_text_slot: None,
            text_layouts: Rc::new(RefCell::new(HashMap::new())),
            text_scroll_x: Rc::new(RefCell::new(HashMap::new())),
            group_by_suite: true,
            expanded_suites: HashSet::new(),
            modal_related_selected: HashSet::new(),
            apps_scroll_handle: ScrollHandle::new(),
            pending_scroll_app_id: Cell::new(None),
            updates: init_updates,
            update_source_filter: UpdateSource::All,
            show_ignored_updates: false,
            cleanup_items: init_cleanup,
            cleanup_filter: None,
            cleanup_collapsed_groups: HashSet::new(),
            cleanup_modal_open: false,
            confirm_disable_trash_open: false,
            shortcuts_modal_open: false,
            command_palette_open: false,
            command_query: String::new(),
            command_cursor: 0,
            command_marked_range: None,
            command_selected: 0,
            recording_shortcut: None,
            top_apps_expanded: false,
            startup_items: init_startup,
            startup_filter: StartupFilter::All,
            startup_delete_confirm: None,
            reset_confirm_app_id: None,
            adopt: Default::default(),
            self_update: Default::default(),
            roadmap: crate::views::roadmap_state::RoadmapUiState::new(),
            runtime: init_runtime,
            discover_query: String::new(),
            discover_cursor: 0,
            discover_marked_range: None,
            discover_focused: false,
            discover_source: DiscoverSource::All,
            discover_results: Vec::new(),
            discover_loading: false,
            discover_installing: HashSet::new(),
            custom_source_modal: None,
            sudo_modal: None,
            confirm_modal: None,
            sudo_touch_id_enabled: appcycle_core::brew_askpass::is_sudo_touch_id_enabled(),
            toggling_sudo_touch_id: false,
            history: initial_history,
            history_filter: None,
            modal: None,
            toast: None,
            toast_seq: 0,
            app_snapshot_map: HashMap::new(),
            pending_removal: None,
            reclaimed_total_bytes: 0,
            volume_space: root_volume_space(),
            fda_granted: init_fda,
            notified_update_keys: HashSet::new(),
            last_update_check: Instant::now(),
        };
        if has_cache {
            mark_shared_residuals(&mut view.apps);
            view.app_snapshot_map = snapshot_app_paths(&view.apps);
            view.prune_stale_updates();
            view.refresh_adopt_candidates(cx);
        }
        let is_first_launch = cx
            .try_global::<crate::GlobalTrayState>()
            .map(|s| !s.has_launched_once.replace(true))
            .unwrap_or(true);
        if auto_scan && (is_first_launch || !has_cache) {
            view.trigger_scan(cx);
        }
        if view.settings.menu_bar_resident {
            view.enable_tray(cx);
        }
        view.start_trash_watcher(cx);
        view.start_status_poller(cx);
        view.start_runtime_poller(cx);
        view.init_gui_askpass_bridge(cx);
        view.init_gui_confirm_bridge(cx);
        // 启动后台自愈清扫异常中断遗留的孤儿更新临时目录，并盘点本机已安装的开发工具链生态
        cx.spawn(async move |this, cx| {
            let inv = cx
                .background_executor()
                .spawn(async move {
                    let _ = appcycle_core::sparkle::cleanup_stale_update_temp_dirs();
                    appcycle_core::toolchain_probe::inspect_installed_toolchains()
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                v.toolchain_inventory = inv;
                cx.notify();
            });
        })
        .detach();
        view.refresh_runtime_now(false, cx);
        view.start_update_scheduler(cx);
        if !view.settings.offline_mode {
            view.trigger_self_update_check(true, cx);
        }
        view
    }

    pub(crate) fn focus_app_in_list(
        &mut self,
        app_id: usize,
        clear_filters: bool,
        cx: &mut Context<Self>,
    ) {
        self.selected_app_id = Some(app_id);
        self.nav = NavSection::Apps;
        self.search_focused = false;
        if clear_filters {
            self.search_query.clear();
            self.search_cursor = 0;
            self.search_marked_range = None;
            self.text_selection_anchor = None;
            self.app_filter = AppFilter::All;
        }
        if let Some(app) = self.apps.iter().find(|a| a.id == app_id) {
            self.expanded_suites.insert(app.suite_key());
        }
        self.pending_scroll_app_id.set(Some(app_id));
        cx.notify();
    }

    pub(crate) fn enable_tray(&mut self, cx: &mut Context<Self>) -> bool {
        let refs: Vec<&AppEntry> = self.apps.iter().collect();
        let managed = deduped_total_bytes(&refs);
        let upd = self.visible_updates().len();
        let mem = self.runtime.snapshot.memory;
        let mem_str = format_size(mem.used_bytes);
        if let Some(state) = cx.try_global::<crate::GlobalTrayState>().cloned() {
            let mut guard = state.controller.borrow_mut();
            if let Some(ctrl) = guard.as_ref() {
                ctrl.update_status_with_memory(&format_size(managed), upd, mem.pressure, &mem_str);
                return true;
            }
            match TrayController::new(&format_size(managed), upd) {
                Ok(ctrl) => {
                    ctrl.update_status_with_memory(
                        &format_size(managed),
                        upd,
                        mem.pressure,
                        &mem_str,
                    );
                    *guard = Some(ctrl);
                    drop(guard);
                    cx.notify();
                    return true;
                }
                Err(err) => {
                    drop(guard);
                    self.set_toast(err, cx);
                    return false;
                }
            }
        }
        false
    }

    pub(crate) fn disable_tray(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = cx.try_global::<crate::GlobalTrayState>() {
            *state.controller.borrow_mut() = None;
        }
        cx.notify();
    }

    pub(crate) fn sync_tray_status(&self, cx: &gpui::App) {
        if let Some(state) = cx.try_global::<crate::GlobalTrayState>()
            && let Some(tray) = state.controller.borrow().as_ref()
        {
            let refs: Vec<&AppEntry> = self.apps.iter().collect();
            let managed = deduped_total_bytes(&refs);
            let upd = self.visible_updates().len();
            let mem = self.runtime.snapshot.memory;
            tray.update_status_with_memory(
                &format_size(managed),
                upd,
                mem.pressure,
                &format_size(mem.used_bytes),
            );
        }
    }

    pub(crate) fn save_settings(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.settings.save() {
            let loc = crate::i18n::current_locale();
            self.set_toast(
                crate::i18n::shell::toast_save_settings_failed(loc, &err),
                cx,
            );
        } else {
            self.sync_tray_status(cx);
            cx.notify();
        }
    }

    pub(crate) fn apply_language_change(&mut self, cx: &mut Context<Self>) {
        let loc = crate::i18n::sync_locale(self.settings.language);
        appcycle_core::i18n_refresh::relocalize_app_state(
            &mut self.apps,
            &mut self.cleanup_items,
            &mut self.startup_items,
            &mut self.updates,
            &mut self.roadmap.purge.items,
            loc,
        );
        self.cleanup_collapsed_groups.clear();
        self.scan_progress_label.clear();
        self.update_check_label.clear();
        self.roadmap.default_apps.clear();
        self.roadmap.extensions.clear();
        self.roadmap.security_profiles.clear();
        self.roadmap.on_language_change(loc);
        self.roadmap.btm_entries.clear();
        self.roadmap.btm_scanned_once = false;
        if self.nav == NavSection::Settings
            && self.roadmap.settings_tab == crate::views::roadmap_state::SettingsSubTab::DefaultApps
        {
            self.refresh_default_apps(cx);
        }
        crate::refresh_app_menus(cx);
        if let Some(pop) = cx
            .try_global::<crate::GlobalTrayState>()
            .and_then(|s| s.popover_window.borrow().as_ref().cloned())
        {
            let _ = pop.update(cx, |_, _, cx| cx.notify());
        }
        self.save_settings(cx);
    }

    pub(crate) fn p(&self) -> Palette {
        Palette::for_mode(self.theme)
    }

    pub(crate) fn set_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let seq = self.toast_seq;
        self.toast = Some(msg.into());
        cx.notify();

        let timer = cx.background_executor().timer(Duration::from_secs(3));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |view, cx| {
                if view.toast_seq == seq {
                    view.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn push_history(
        &mut self,
        kind: HistoryKind,
        title: String,
        detail: String,
        delta: Option<String>,
    ) {
        self.history.insert(
            0,
            HistoryEntry {
                kind,
                title,
                detail,
                timestamp: appcycle_core::fs_utils::now_timestamp_label(),
                delta_label: delta,
            },
        );
        let _ = save_history(&self.history);
    }

    pub(crate) fn filtered_apps(&self) -> Vec<AppEntry> {
        let q = self.search_query.trim().to_lowercase();
        let mut list: Vec<AppEntry> = self
            .apps
            .iter()
            .filter(|a| {
                if !q.is_empty() {
                    let hit_name = a.name.to_lowercase().contains(&q);
                    let hit_bundle = a.bundle_id.to_lowercase().contains(&q);
                    if !hit_name && !hit_bundle {
                        return false;
                    }
                }
                match self.app_filter {
                    AppFilter::All => true,
                    AppFilter::Running => a.running,
                    AppFilter::Updatable => {
                        if let Some(ref nv) = a.new_version {
                            !self.settings.is_update_ignored(&a.bundle_id, nv)
                        } else {
                            false
                        }
                    }
                    AppFilter::IntelOnly => a.arch == Arch::Intel,
                    AppFilter::Universal => a.arch == Arch::Universal,
                    AppFilter::Large => a.total_size_bytes() >= 500 * 1024 * 1024,
                    AppFilter::Unused => !a.running && a.last_opened_days >= 30,
                    AppFilter::WebApps => a.is_web_app(),
                    AppFilter::Adoptable => self.adopt.candidates.contains_key(&a.id),
                }
            })
            .cloned()
            .collect();

        match self.app_sort {
            AppSort::SizeDesc => list.sort_by_key(|a| std::cmp::Reverse(a.total_size_bytes())),
            AppSort::MemoryDesc => list.sort_by_key(|a| {
                std::cmp::Reverse((
                    self.runtime.app_footprint_bytes(a.id),
                    a.running,
                    a.total_size_bytes(),
                ))
            }),
            AppSort::NameAsc => list.sort_by_key(|a| a.name.to_lowercase()),
            AppSort::LastOpened => list.sort_by_key(|a| std::cmp::Reverse(a.last_opened_days)),
        }
        list
    }

    pub(crate) fn selected_app(&self) -> Option<&AppEntry> {
        self.selected_app_id
            .and_then(|id| self.apps.iter().find(|a| a.id == id))
    }
}

impl Render for AppCycleView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_active_input = self.active_text_slot().is_some();
        if (has_active_input || self.confirm_modal.is_some())
            && !self.focus_handle.is_focused(window)
        {
            self.focus_handle.focus(window, cx);
        }
        let loc = crate::i18n::current_locale();
        let p = self.p();
        let main_content: AnyElement = match self.nav {
            NavSection::Apps => self.render_apps_page(cx).into_any_element(),
            NavSection::Discover => self.render_discover_page(cx).into_any_element(),
            NavSection::Updates => self.render_updates_page(cx).into_any_element(),
            NavSection::Cleanup => self.render_cleanup_page(cx).into_any_element(),
            NavSection::Startup => self.render_startup_page(cx).into_any_element(),
            NavSection::Runtime => self.render_runtime_page(cx).into_any_element(),
            NavSection::History => self.render_history_page(cx).into_any_element(),
            NavSection::Settings => self.render_settings_page(cx).into_any_element(),
        };

        div()
            .id("root")
            .track_focus(&self.focus_handle)
            .when(has_active_input && self.recording_shortcut.is_none(), |d| {
                d.key_context("TextInput")
            })
            .on_action(cx.listener(Self::on_paste_action))
            .on_action(cx.listener(Self::on_copy_action))
            .on_action(cx.listener(Self::on_cut_action))
            .on_action(cx.listener(Self::on_select_all_action))
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, _, cx| {
                this.handle_text_surface_mouse_move(ev, cx);
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.dragging_text_slot = None;
                }),
            )
            .on_drop::<gpui::ExternalPaths>(cx.listener(
                |this, paths: &gpui::ExternalPaths, _, cx| {
                    let Some(first_app) = paths
                        .paths()
                        .iter()
                        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
                    else {
                        let loc = crate::i18n::current_locale();
                        this.set_toast(crate::i18n::shell::drop_not_app_toast(loc), cx);
                        return;
                    };
                    let target_lower = first_app.to_string_lossy().to_lowercase();
                    if let Some(found) = this
                        .apps
                        .iter()
                        .find(|a| a.path.to_lowercase() == target_lower)
                    {
                        let found_id = found.id;
                        let found_name = found.name.clone();
                        let loc = crate::i18n::current_locale();
                        this.focus_app_in_list(found_id, true, cx);
                        this.set_toast(
                            crate::i18n::shell::drop_found_app_toast(loc, &found_name),
                            cx,
                        );
                    } else {
                        let loc = crate::i18n::current_locale();
                        let name = first_app
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or_else(|| crate::i18n::shell::drop_fallback_app_name(loc))
                            .to_string();
                        this.set_toast(crate::i18n::shell::drop_missing_app_toast(loc, &name), cx);
                    }
                },
            ))
            .relative()
            .w_full()
            .h_full()
            .bg(p.bg)
            .text_color(p.text)
            .flex()
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .pt(px(28.0))
                    .px(px(22.0))
                    .pb(px(18.0))
                    .when_some(self.pending_removal.clone(), |d, ev| {
                        let res_bytes = ev.total_residual_bytes();
                        let res_count = ev.residuals.len();
                        let app_name = ev.app_name.clone();
                        d.child(
                            div()
                                .flex_shrink_0()
                                .px(px(14.0))
                                .py(px(10.0))
                                .rounded(px(10.0))
                                .bg(p.warning_soft)
                                .border_1()
                                .border_color(p.warning)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(div().text_size(px(12.0)).text_color(p.text).child(
                                    crate::i18n::shell::smart_delete_banner(
                                        loc,
                                        &app_name,
                                        res_count,
                                        &format_size(res_bytes),
                                    ),
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .id("smart-clean-btn")
                                                .cursor_pointer()
                                                .px(px(10.0))
                                                .py(px(4.0))
                                                .rounded(px(6.0))
                                                .bg(if self.settings.use_trash {
                                                    p.warning
                                                } else {
                                                    p.danger
                                                })
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(0xffffff))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.clean_pending_removal(cx);
                                                }))
                                                .child(if self.settings.use_trash {
                                                    crate::i18n::shell::smart_delete_clean_trash(
                                                        loc,
                                                    )
                                                } else {
                                                    crate::i18n::shell::smart_delete_clean_perm(loc)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("smart-dismiss-btn")
                                                .cursor_pointer()
                                                .text_size(px(11.0))
                                                .text_color(p.text_muted)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.pending_removal = None;
                                                    cx.notify();
                                                }))
                                                .child(crate::i18n::shell::smart_delete_ignore(
                                                    loc,
                                                )),
                                        ),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .w_full()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(main_content),
                    )
                    .child(self.render_console_drawer(cx)),
            )
            .when_some(self.modal.clone(), |d, modal| {
                d.child(self.render_modal(&modal, cx))
            })
            .when(self.cleanup_modal_open, |d| {
                d.child(self.render_cleanup_modal(cx))
            })
            .when(self.confirm_disable_trash_open, |d| {
                d.child(self.render_disable_trash_modal(cx))
            })
            .when(self.shortcuts_modal_open, |d| {
                d.child(self.render_shortcuts_modal(cx))
            })
            .when(self.command_palette_open, |d| {
                d.child(self.render_command_palette(cx))
            })
            .when(self.custom_source_modal.is_some(), |d| {
                d.child(self.render_custom_source_modal(cx))
            })
            .when_some(self.startup_delete_confirm.clone(), |d, item| {
                d.child(self.render_startup_delete_modal(&item, cx))
            })
            .when_some(
                self.reset_confirm_app_id
                    .and_then(|id| self.apps.iter().find(|a| a.id == id).cloned()),
                |d, app| d.child(self.render_reset_modal(&app, cx)),
            )
            .when_some(self.render_adopt_modals(cx), |d, modal| d.child(modal))
            .when_some(self.render_self_update_modal(cx), |d, modal| d.child(modal))
            .when(self.roadmap.migration.open, |d| {
                d.child(self.render_migration_modal(cx))
            })
            .when(self.roadmap.pending_confirm.is_some(), |d| {
                d.child(self.render_roadmap_confirm_modal(cx))
            })
            .when(self.confirm_modal.is_some(), |d| {
                d.child(self.render_native_confirm_modal(cx))
            })
            .when(self.sudo_modal.is_some(), |d| {
                d.child(self.render_sudo_modal(cx))
            })
            .when_some(self.toast.clone(), |d, msg| {
                d.child(self.render_toast_banner(msg, cx))
            })
    }
}
