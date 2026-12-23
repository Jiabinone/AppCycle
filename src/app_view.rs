use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use appcycle_core::autostart::is_login_autostart_enabled;
use appcycle_core::cache::load_snapshot_cache;
use appcycle_core::discover::{DiscoverItem, DiscoverSource};
use appcycle_core::fs_utils::{VolumeSpace, root_volume_space};
use appcycle_core::history::{load_history, save_history};
use appcycle_core::sparkle::is_newer_version;
use appcycle_core::trash::remove_item;
use appcycle_core::watcher::{AppRemovalEvent, detect_removed_apps, snapshot_app_paths};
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppSort {
    SizeDesc,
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
    pub(crate) upgrading_all: bool,
    pub(crate) active_updates: HashMap<String, (f32, String)>,
    pub(crate) apps: Vec<AppEntry>,
    pub(crate) selected_app_id: Option<usize>,
    pub(crate) app_filter: AppFilter,
    pub(crate) app_sort: AppSort,
    pub(crate) search_query: String,
    pub(crate) search_focused: bool,
    pub(crate) search_cursor: usize,
    pub(crate) search_marked_range: Option<Range<usize>>,
    pub(crate) search_selected_all: bool,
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
        settings.launch_at_login = is_login_autostart_enabled();
        let initial_theme = if settings.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let auto_scan = settings.auto_scan_on_launch;
        let cached = load_snapshot_cache();
        let has_cache = cached.is_some();
        let (init_apps, init_updates, init_cleanup, init_startup) = match cached {
            Some(snap) => (
                snap.apps,
                snap.updates,
                snap.cleanup_items,
                snap.startup_items,
            ),
            None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
        let init_fda = appcycle_core::fs_utils::check_full_disk_access();
        let init_selected = init_apps.first().map(|a| a.id);

        let initial_history: Vec<HistoryEntry> = load_history()
            .into_iter()
            .filter(|e| !e.title.starts_with("刷新本机快照") && e.title != "AppCycle Core 已启动")
            .collect();
        let mut view = Self {
            focus_handle: cx.focus_handle(),
            theme: initial_theme,
            settings,
            nav: NavSection::Apps,
            loading: auto_scan && !has_cache,
            scanning: false,
            scan_progress_ratio: 0.0,
            scan_progress_label: String::new(),
            upgrading_all: false,
            active_updates: HashMap::new(),
            apps: init_apps,
            selected_app_id: init_selected,
            app_filter: AppFilter::All,
            app_sort: AppSort::SizeDesc,
            search_query: String::new(),
            search_focused: false,
            search_cursor: 0,
            search_marked_range: None,
            search_selected_all: false,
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
            discover_query: String::new(),
            discover_cursor: 0,
            discover_marked_range: None,
            discover_focused: false,
            discover_source: DiscoverSource::All,
            discover_results: Vec::new(),
            discover_loading: false,
            discover_installing: HashSet::new(),
            custom_source_modal: None,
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
        view.start_update_scheduler(cx);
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
            self.search_selected_all = false;
            self.app_filter = AppFilter::All;
        }
        if let Some(app) = self.apps.iter().find(|a| a.id == app_id) {
            self.expanded_suites.insert(app.suite_key());
        }
        self.pending_scroll_app_id.set(Some(app_id));
        cx.notify();
    }

    pub(crate) fn enable_tray(&mut self, cx: &mut Context<Self>) {
        let refs: Vec<&AppEntry> = self.apps.iter().collect();
        let managed = deduped_total_bytes(&refs);
        let upd = self.visible_updates().len();
        if let Some(state) = cx.try_global::<crate::GlobalTrayState>().cloned() {
            let mut guard = state.controller.borrow_mut();
            if let Some(ctrl) = guard.as_ref() {
                ctrl.update_status(&format_size(managed), upd);
                return;
            }
            match TrayController::new(&format_size(managed), upd) {
                Ok(ctrl) => {
                    *guard = Some(ctrl);
                    drop(guard);
                    cx.notify();
                }
                Err(err) => {
                    drop(guard);
                    self.set_toast(err, cx);
                }
            }
        }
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
            tray.update_status(&format_size(managed), upd);
        }
    }

    fn start_trash_watcher(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(6)).await;
                let maybe_snap = this
                    .update(cx, |view, _| {
                        if !view.settings.watch_trash_for_residuals
                            || view.loading
                            || view.app_snapshot_map.is_empty()
                        {
                            return None;
                        }
                        Some(view.app_snapshot_map.clone())
                    })
                    .ok()
                    .flatten();

                let Some(snap) = maybe_snap else {
                    continue;
                };

                let removed = cx
                    .background_executor()
                    .spawn(async move { detect_removed_apps(&snap) })
                    .await;

                if removed.is_empty() {
                    continue;
                }

                let _ = this.update(cx, |view, cx| {
                    for ev in &removed {
                        view.app_snapshot_map
                            .retain(|_, (name, _)| name != &ev.app_name);
                    }
                    if let Some(first) = removed.into_iter().next() {
                        crate::notify::send_native_notification(
                            "AppCycle 残留提醒",
                            &format!(
                                "检测到已移除 {}，发现 {} 项残留（{}）",
                                first.app_name,
                                first.residuals.len(),
                                format_size(first.total_residual_bytes())
                            ),
                        );
                        view.pending_removal = Some(first);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn start_update_scheduler(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                let should_check = this
                    .update(cx, |view, _| {
                        let hours = view.settings.auto_check_updates_hours;
                        if hours == 0
                            || view.scanning
                            || view.loading
                            || view.upgrading_all
                            || !view.active_updates.is_empty()
                            || view.apps.is_empty()
                        {
                            return false;
                        }
                        view.last_update_check.elapsed() >= Duration::from_secs(hours * 3600)
                    })
                    .unwrap_or(false);
                if should_check {
                    let _ = this.update(cx, |view, cx| {
                        view.trigger_updates_only_scan(cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn update_ignore_key(&self, item: &UpdateItem) -> String {
        item.app_id
            .and_then(|aid| self.apps.iter().find(|a| a.id == aid))
            .map(|a| a.bundle_id.to_lowercase())
            .unwrap_or_else(|| item.stable_key())
    }

    pub(crate) fn is_update_hidden(&self, item: &UpdateItem) -> bool {
        let key = self.update_ignore_key(item);
        self.settings.is_update_ignored(&key, &item.to_version)
    }

    pub(crate) fn visible_updates(&self) -> Vec<UpdateItem> {
        self.updates
            .iter()
            .filter(|u| !self.is_update_hidden(u))
            .cloned()
            .collect()
    }

    /// 剔除已更新到目标版本（或更高版本）的陈旧更新项，防止缓存或异步竞态导致重复提示。
    pub(crate) fn prune_stale_updates(&mut self) {
        let mut stale_app_ids = Vec::new();
        let active_keys: std::collections::HashSet<String> =
            self.active_updates.keys().cloned().collect();
        self.updates.retain(|u| {
            if active_keys.contains(&u.stable_key()) {
                return true;
            }
            let Some(aid) = u.app_id else {
                return true;
            };
            let Some(app) = self.apps.iter_mut().find(|a| a.id == aid) else {
                return false;
            };
            // 若磁盘 Info.plist 已更新（如用户刚通过一键更新或软件自身升级），立即同步最新版本号
            if let Some(ver) = appcycle_core::scanner::read_app_version(&PathBuf::from(&app.path)) {
                app.version = ver;
            }
            if !is_newer_version(&u.to_version, &app.version) {
                stale_app_ids.push(aid);
                false
            } else {
                true
            }
        });
        for aid in stale_app_ids {
            if let Some(a) = self.apps.iter_mut().find(|a| a.id == aid) {
                a.new_version = None;
            }
        }
    }

    pub(crate) fn save_settings(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.settings.save() {
            self.set_toast(format!("保存设置失败：{}", err), cx);
        } else {
            cx.notify();
        }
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
                    AppFilter::WebApps => a.is_safari_web_app(),
                }
            })
            .cloned()
            .collect();

        match self.app_sort {
            AppSort::SizeDesc => list.sort_by_key(|a| std::cmp::Reverse(a.total_size_bytes())),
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let main_content: AnyElement = match self.nav {
            NavSection::Apps => self.render_apps_page(cx).into_any_element(),
            NavSection::Discover => self.render_discover_page(cx).into_any_element(),
            NavSection::Updates => self.render_updates_page(cx).into_any_element(),
            NavSection::Cleanup => self.render_cleanup_page(cx).into_any_element(),
            NavSection::Startup => self.render_startup_page(cx).into_any_element(),
            NavSection::History => self.render_history_page(cx).into_any_element(),
            NavSection::Settings => self.render_settings_page(cx).into_any_element(),
        };

        div()
            .id("root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_drop::<gpui::ExternalPaths>(cx.listener(
                |this, paths: &gpui::ExternalPaths, _, cx| {
                    let Some(first_app) = paths
                        .paths()
                        .iter()
                        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
                    else {
                        this.set_toast("请拖入 .app 应用包以定位并管理其残留", cx);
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
                        this.focus_app_in_list(found_id, true, cx);
                        this.set_toast(
                            format!("已定位 {}，可直接清理缓存、重置或卸载", found_name),
                            cx,
                        );
                    } else {
                        let name = first_app
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("应用")
                            .to_string();
                        this.set_toast(
                            format!("未在扫描列表中找到 {}，请先点击重新扫描", name),
                            cx,
                        );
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
                                .child(div().text_size(px(12.0)).text_color(p.text).child(format!(
                                    "SmartDelete：检测到已移除 {}，发现 {} 项残留（{}）",
                                    app_name,
                                    res_count,
                                    format_size(res_bytes)
                                )))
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
                                                .bg(p.warning)
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(0xffffff))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(removed) =
                                                        this.pending_removal.take()
                                                    {
                                                        let mut freed = 0u64;
                                                        let mut cleaned = 0usize;
                                                        for r in removed.residuals {
                                                            if remove_item(
                                                                &r.path,
                                                                this.settings.use_trash,
                                                            )
                                                            .is_ok()
                                                            {
                                                                freed += r.size_bytes;
                                                                cleaned += 1;
                                                            }
                                                        }
                                                        this.reclaimed_total_bytes += freed;
                                                        this.push_history(
                                                            HistoryKind::Clean,
                                                            format!(
                                                                "SmartDelete 清理 {} 残留",
                                                                removed.app_name
                                                            ),
                                                            format!("移入废纸篓 · {} 项", cleaned),
                                                            Some(format!(
                                                                "-{}",
                                                                format_size(freed)
                                                            )),
                                                        );
                                                        this.set_toast(
                                                            format!(
                                                                "已清理 {} 残留 {}",
                                                                removed.app_name,
                                                                format_size(freed)
                                                            ),
                                                            cx,
                                                        );
                                                    }
                                                }))
                                                .child("一键清理"),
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
                                                .child("忽略"),
                                        ),
                                ),
                        )
                    })
                    .child(main_content),
            )
            .when_some(self.toast.clone(), |d, msg| {
                d.child(
                    div()
                        .id("toast-banner")
                        .cursor_pointer()
                        .absolute()
                        .bottom(px(72.0))
                        .right(px(32.0))
                        .max_w(px(580.0))
                        .px(px(14.0))
                        .py(px(9.0))
                        .rounded(px(10.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.accent)
                        .text_size(px(12.0))
                        .text_color(p.text)
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toast = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(p.accent),
                        )
                        .child(div().flex_1().min_w(px(0.0)).overflow_hidden().child(msg))
                        .child(div().flex_shrink_0().text_color(p.text_subtle).child("×")),
                )
            })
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
    }
}
