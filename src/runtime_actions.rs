//! GUI 运行态监控状态机、按需零功耗轮询器、内存红线哨兵及进程家族控制动作。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use appcycle_core::proc_ffi::{
    MemoryPressure, query_pid_live_identity, read_system_memory_snapshot,
};
use appcycle_core::process::{is_user_canceled_quit_error, quit_app};
use appcycle_core::runtime::{
    AppFamilyUsage, RuntimeSampler, RuntimeSnapshot, force_kill_family, freeze_app_family,
    quit_family_graceful, terminate_single_process, thaw_all_frozen_processes, thaw_app_family,
};
use appcycle_core::{AppEntry, HistoryKind, StartupItem, format_size};
use gpui::Context;

use crate::app_view::{AppCycleView, NavSection, StartupFilter, UninstallModal};
use crate::i18n::{current_locale, runtime as i18n_rt};
use crate::views::roadmap_state::{StartupSubTab, TextInputField};

#[derive(Clone, Debug)]
pub(crate) enum SingleKillFollowUp {
    None,
    ReleasePort(u16),
    GotoStartup(String),
}

#[derive(Clone, Debug)]
pub(crate) struct SingleProcTarget {
    pub(crate) pid: u32,
    pub(crate) start_tvsec: u64,
    pub(crate) exe_path: String,
    pub(crate) proc_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum RuntimeSubTab {
    #[default]
    Families,
    Orphans,
    Ports,
    SleepBlockers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum PortCategoryFilter {
    #[default]
    All,
    WebFrontend,
    BackendApi,
    DatabaseCache,
}

impl PortCategoryFilter {
    pub(crate) fn matches(self, port: u16) -> bool {
        match self {
            Self::All => true,
            Self::WebFrontend => {
                matches!(
                    port,
                    3000..=3010 | 4173 | 4200 | 4321 | 5173..=5180 | 8000 | 8080 | 8888
                )
            }
            Self::BackendApi => {
                matches!(
                    port,
                    4000 | 5000..=5010 | 7000..=7999 | 8001..=8999 | 9000..=9099
                )
            }
            Self::DatabaseCache => {
                matches!(
                    port,
                    1433 | 3306 | 5432 | 5433 | 6379 | 6380 | 8123 | 9200 | 27017
                )
            }
        }
    }
}

#[derive(Clone)]
pub(crate) struct RuntimeUiState {
    pub(crate) snapshot: RuntimeSnapshot,
    pub(crate) tab: RuntimeSubTab,
    pub(crate) port_filter: PortCategoryFilter,
    pub(crate) sort_by_cpu: bool,
    pub(crate) expanded_families: HashSet<String>,
    pub(crate) search: TextInputField,
    pub(crate) sampling: bool,
    pub(crate) ports_scanned: bool,
    pub(crate) pending_refresh_ports: Option<bool>,
    pub(crate) pending_critical_alert: bool,
    pub(crate) confirm_kill_token: Option<String>,
    pub(crate) confirm_kill_seq: u64,
    pub(crate) pending_unresponsive: Option<(String, String)>,
    pub(crate) last_pressure_alert_at: Option<Instant>,
    pub(crate) family_by_app_id: HashMap<usize, usize>,
    sampler: Arc<Mutex<RuntimeSampler>>,
}

impl RuntimeUiState {
    /// 零阻塞首屏初始化：仅执行一次微秒级 `sysctl` 系统内存快照，不阻塞 UI 首帧渲染（完整进程树由异步首采填充）。
    pub(crate) fn new(_apps: &[AppEntry], _startup_items: &[StartupItem]) -> Self {
        let snapshot = RuntimeSnapshot {
            memory: read_system_memory_snapshot(),
            ..Default::default()
        };
        Self {
            snapshot,
            tab: RuntimeSubTab::Families,
            port_filter: PortCategoryFilter::All,
            sort_by_cpu: false,
            expanded_families: HashSet::new(),
            search: TextInputField::default(),
            sampling: false,
            ports_scanned: false,
            pending_refresh_ports: None,
            pending_critical_alert: false,
            confirm_kill_token: None,
            confirm_kill_seq: 0,
            pending_unresponsive: None,
            last_pressure_alert_at: None,
            family_by_app_id: HashMap::new(),
            sampler: Arc::new(Mutex::new(RuntimeSampler::new())),
        }
    }

    pub(crate) fn family_for_app(&self, app_id: usize) -> Option<&AppFamilyUsage> {
        let &idx = self.family_by_app_id.get(&app_id)?;
        self.snapshot.families.get(idx)
    }

    pub(crate) fn app_footprint_bytes(&self, app_id: usize) -> u64 {
        self.family_for_app(app_id)
            .map(|f| f.total_footprint_bytes)
            .unwrap_or(0)
    }
}

fn build_app_id_index(families: &[AppFamilyUsage]) -> HashMap<usize, usize> {
    let mut map = HashMap::with_capacity(families.len());
    for (idx, f) in families.iter().enumerate() {
        if let Some(aid) = f.app_id {
            map.insert(aid, idx);
        }
    }
    map
}

fn slim_apps_for_runtime(apps: &[AppEntry]) -> Vec<AppEntry> {
    apps.iter()
        .map(|a| {
            let mut copy = a.clone();
            copy.residuals.clear();
            copy.residuals.shrink_to_fit();
            copy
        })
        .collect()
}

fn is_safe_relaunch_app_bundle(path: &str) -> bool {
    let p = path.trim();
    if !p.starts_with('/') || !p.ends_with(".app") {
        return false;
    }
    std::fs::symlink_metadata(Path::new(p)).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
}

impl AppCycleView {
    pub(crate) fn start_trash_watcher(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut tick = 0u64;
            loop {
                cx.background_executor().timer(Duration::from_secs(6)).await;
                tick = tick.wrapping_add(1);
                let any_vis =
                    crate::tray::is_main_window_visible() || crate::tray::is_tray_popover_visible();
                // 窗口完全隐藏或最小化待机时自动降频至 30s 检查一次
                if !any_vis && !tick.is_multiple_of(5) {
                    continue;
                }
                let Ok(maybe_snap) = this.update(cx, |view, _| {
                    if !view.settings.watch_trash_for_residuals
                        || view.loading
                        || view.app_snapshot_map.is_empty()
                    {
                        return None;
                    }
                    Some(view.app_snapshot_map.clone())
                }) else {
                    break;
                };
                let Some(snap) = maybe_snap else {
                    continue;
                };
                let removed = cx
                    .background_executor()
                    .spawn(async move { appcycle_core::watcher::detect_removed_apps(&snap) })
                    .await;
                if removed.is_empty() {
                    continue;
                }
                if this
                    .update(cx, |view, cx| {
                        view.handle_external_removals(removed, cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    /// 按需零功耗运行态采样循环：
    /// - 仅在快捷面板可见，或主窗口可见（非最小化）且处于「运行监控 / 全部应用」页时，每 2.5s 增量刷新；
    /// - 窗口隐藏或最小化待机时 **0 进程表轮询**；若开启内存临界提醒，仅每 45s 读一次微秒级 `sysctl`。
    pub(crate) fn start_runtime_poller(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut idle_ticks = 0u64;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(2500))
                    .await;

                let popover_vis = crate::tray::is_tray_popover_visible();
                let main_vis = crate::tray::is_main_window_visible();

                let Ok(action) = this.update(cx, |view, _| {
                    if view.runtime.sampling {
                        return None;
                    }
                    let active_page =
                        main_vis && matches!(view.nav, NavSection::Runtime | NavSection::Apps);
                    if popover_vis || active_page {
                        let need_ports = main_vis
                            && view.nav == NavSection::Runtime
                            && view.runtime.tab == RuntimeSubTab::Ports;
                        Some((true, need_ports))
                    } else {
                        Some((false, false))
                    }
                }) else {
                    break;
                };

                let Some((should_sample, include_ports)) = action else {
                    continue;
                };

                if should_sample {
                    idle_ticks = 0;
                    let _ = this.update(cx, |view, cx| {
                        view.refresh_runtime_now(include_ports, cx);
                    });
                    continue;
                }

                // 待机零进程表轮询：仅每 18 个周期（45 秒）做一次微秒级 sysctl 内存水位探针
                idle_ticks = idle_ticks.wrapping_add(1);
                if !idle_ticks.is_multiple_of(18) {
                    continue;
                }
                let mem = cx
                    .background_executor()
                    .spawn(async move { read_system_memory_snapshot() })
                    .await;

                let _ = this.update(cx, |view, cx| {
                    view.runtime.snapshot.memory = mem;
                    crate::views::runtime_page::telemetry_sparkline::record_memory_probe(mem);
                    view.sync_tray_status(cx);
                    if !view.settings.notify_memory_pressure
                        || mem.pressure != MemoryPressure::Critical
                    {
                        return;
                    }
                    let cooled_down = view
                        .runtime
                        .last_pressure_alert_at
                        .map(|t| t.elapsed() >= Duration::from_secs(1800))
                        .unwrap_or(true);
                    if cooled_down {
                        view.runtime.last_pressure_alert_at = Some(Instant::now());
                        view.runtime.pending_critical_alert = true;
                        view.refresh_runtime_now(false, cx);
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn refresh_runtime_now(&mut self, include_ports: bool, cx: &mut Context<Self>) {
        if self.runtime.sampling {
            let prev = self.runtime.pending_refresh_ports.unwrap_or(false);
            self.runtime.pending_refresh_ports = Some(prev || include_ports);
            return;
        }
        self.runtime.sampling = true;
        let sampler = self.runtime.sampler.clone();
        let apps = slim_apps_for_runtime(&self.apps);
        let startups = self.startup_items.clone();

        cx.spawn(async move |this, cx| {
            let snap = cx
                .background_executor()
                .spawn(async move {
                    let mut guard = sampler.lock().unwrap_or_else(|e| e.into_inner());
                    guard.sample(&apps, &startups, include_ports)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.runtime.sampling = false;
                let mut s = snap;
                if include_ports {
                    view.runtime.ports_scanned = true;
                } else if !view.runtime.snapshot.ports.is_empty() {
                    // 仅保留本次快照中仍存活的同 (pid, start_tvsec) 监听端口，剔除已退出进程的陈旧幽灵端口
                    let mut alive_pids: HashMap<u32, u64> = HashMap::new();
                    for fam in &s.families {
                        for m in &fam.members {
                            alive_pids.insert(m.pid, m.start_tvsec);
                        }
                    }
                    s.ports = view
                        .runtime
                        .snapshot
                        .ports
                        .iter()
                        .filter(|pt| {
                            alive_pids
                                .get(&pt.pid)
                                .is_some_and(|&st| pt.start_tvsec == 0 || st == pt.start_tvsec)
                        })
                        .cloned()
                        .collect();
                }

                if view.runtime.pending_critical_alert {
                    view.runtime.pending_critical_alert = false;
                    if s.memory.pressure == MemoryPressure::Critical {
                        let loc = crate::i18n::current_locale();
                        let top_desc = s
                            .families
                            .iter()
                            .find(|f| !f.is_protected)
                            .map(|f| {
                                crate::i18n::shell::notif_mem_critical_top(
                                    loc,
                                    &f.display_name,
                                    &format_size(f.total_footprint_bytes),
                                )
                            })
                            .unwrap_or_else(|| {
                                crate::i18n::shell::notif_mem_critical_fallback(loc).into()
                            });
                        let title = crate::i18n::shell::notif_mem_critical_title(
                            loc,
                            &format_size(s.memory.swap_used_bytes),
                        );
                        crate::notify::send_native_notification(&title, &top_desc);
                    }
                }

                crate::views::runtime_page::telemetry_sparkline::record_runtime_snapshot(&s);
                view.apply_runtime_snapshot(s, cx);
                if let Some(queued_ports) = view.runtime.pending_refresh_ports.take() {
                    view.refresh_runtime_now(queued_ports, cx);
                }
            });
        })
        .detach();
    }

    /// 强退 / 强杀二次点击防误触：首次点击装备令牌（3 秒后自动复位）并返回 `false`，3 秒内第二次点击返回 `true`。
    pub(crate) fn arm_or_confirm_force_kill(
        &mut self,
        token: String,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.runtime.confirm_kill_token.as_deref() == Some(token.as_str()) {
            self.runtime.confirm_kill_token = None;
            return true;
        }
        self.runtime.confirm_kill_seq = self.runtime.confirm_kill_seq.wrapping_add(1);
        let seq = self.runtime.confirm_kill_seq;
        self.runtime.confirm_kill_token = Some(token);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update(cx, |view, cx| {
                if view.runtime.confirm_kill_seq == seq {
                    view.runtime.confirm_kill_token = None;
                    cx.notify();
                }
            });
        })
        .detach();
        false
    }

    pub(crate) fn apply_runtime_snapshot(&mut self, snap: RuntimeSnapshot, cx: &mut Context<Self>) {
        let index = build_app_id_index(&snap.families);
        for app in &mut self.apps {
            app.running = index.contains_key(&app.id);
        }
        if let Some((ref key, _)) = self.runtime.pending_unresponsive
            && !snap.families.iter().any(|f| &f.family_key == key)
        {
            self.runtime.pending_unresponsive = None;
        }
        self.runtime.family_by_app_id = index;
        self.runtime.snapshot = snap;
        self.sync_tray_status(cx);
        cx.notify();
        if let Some(state) = cx.try_global::<crate::GlobalTrayState>().cloned()
            && let Some(pop) = state.popover_window.borrow().as_ref().cloned()
        {
            let _ = pop.update(cx, |_, _, cx| cx.notify());
        }
    }

    pub(crate) fn action_quit_family(
        &mut self,
        family_key: String,
        restart_after: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(family) = self
            .runtime
            .snapshot
            .families
            .iter()
            .find(|f| f.family_key == family_key)
            .cloned()
        else {
            return;
        };
        let display_name = family.display_name.clone();
        let app_path = family.app_path.clone();
        let freed_est = family.total_footprint_bytes;
        let orig_lead_pid = family.lead_pid;
        let orig_lead_start = family
            .members
            .iter()
            .find(|m| m.pid == orig_lead_pid)
            .or_else(|| family.members.first())
            .map(|m| m.start_tvsec)
            .unwrap_or(0);
        let need_ports = self.runtime.tab == RuntimeSubTab::Ports;

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    quit_family_graceful(&family)?;
                    if restart_after
                        && let Some(ref path) = app_path
                        && is_safe_relaunch_app_bundle(path)
                    {
                        std::thread::sleep(Duration::from_millis(850));
                        let _ = Command::new("/usr/bin/open")
                            .args(["-a", "--"])
                            .arg(path)
                            .status();
                    }
                    Ok::<(), String>(())
                })
                .await;

            let user_canceled = res
                .as_ref()
                .err()
                .is_some_and(|e| is_user_canceled_quit_error(e));

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(()) => {
                        let est = format_size(freed_est);
                        if restart_after {
                            view.push_history(
                                HistoryKind::Config,
                                i18n_rt::hist_relaunch_title(loc, &display_name),
                                i18n_rt::hist_relaunch_detail(loc, &est),
                                None,
                            );
                            view.set_toast(i18n_rt::toast_relaunched(loc, &display_name), cx);
                        } else {
                            view.set_toast(
                                i18n_rt::toast_quit_requested(loc, &display_name, &est),
                                cx,
                            );
                        }
                        view.refresh_runtime_now(need_ports, cx);
                    }
                    Err(e) => {
                        if !restart_after && !user_canceled {
                            view.runtime.pending_unresponsive =
                                Some((family_key.clone(), display_name.clone()));
                        }
                        view.set_toast(i18n_rt::toast_action_err(loc, &display_name, &e), cx);
                    }
                }
            });

            // Phase 4：若非重启且非用户主动点击“取消保存”，4 秒后直接复核原 (lead_pid, start_tvsec) 内核身份是否仍存活
            if !restart_after && !user_canceled && orig_lead_pid > 1 {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                let still_same_alive = cx
                    .background_executor()
                    .spawn(async move {
                        query_pid_live_identity(orig_lead_pid).is_some_and(|(live_st, _, _)| {
                            orig_lead_start == 0 || live_st == orig_lead_start
                        })
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.refresh_runtime_now(need_ports, cx);
                    if still_same_alive {
                        view.runtime.pending_unresponsive = Some((family_key, display_name));
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn action_force_kill_family(&mut self, family_key: String, cx: &mut Context<Self>) {
        let Some(family) = self
            .runtime
            .snapshot
            .families
            .iter()
            .find(|f| f.family_key == family_key)
            .cloned()
        else {
            return;
        };
        let name = family.display_name.clone();
        let mem = family.total_footprint_bytes;
        let need_ports = self.runtime.tab == RuntimeSubTab::Ports;
        self.runtime.pending_unresponsive = None;

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { force_kill_family(&family) })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(cnt) => {
                    let loc = current_locale();
                    // 进程内存仅记入详情，避免被历史汇总计作已释放的磁盘空间。
                    view.push_history(
                        HistoryKind::Clean,
                        i18n_rt::hist_force_kill_title(loc, &name),
                        i18n_rt::hist_force_kill_detail(loc, cnt, &format_size(mem)),
                        None,
                    );
                    view.set_toast(i18n_rt::toast_force_killed(loc, &name, cnt), cx);
                    view.refresh_runtime_now(need_ports, cx);
                }
                Err(e) => view.set_toast(e, cx),
            });
        })
        .detach();
    }

    pub(crate) fn action_toggle_freeze_family(
        &mut self,
        family_key: String,
        cx: &mut Context<Self>,
    ) {
        let Some(family) = self
            .runtime
            .snapshot
            .families
            .iter()
            .find(|f| f.family_key == family_key)
            .cloned()
        else {
            return;
        };
        let was_frozen = family.is_frozen();
        let name = family.display_name.clone();
        let need_ports = self.runtime.tab == RuntimeSubTab::Ports;

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if was_frozen {
                        thaw_app_family(&family)
                    } else {
                        freeze_app_family(&family)
                    }
                })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(cnt) => {
                    let loc = current_locale();
                    let msg = if was_frozen {
                        i18n_rt::toast_thawed(loc, &name, cnt)
                    } else {
                        i18n_rt::toast_frozen(loc, &name, cnt)
                    };
                    view.set_toast(msg, cx);
                    view.refresh_runtime_now(need_ports, cx);
                }
                Err(e) => view.set_toast(e, cx),
            });
        })
        .detach();
    }

    pub(crate) fn action_thaw_all_families(&mut self, cx: &mut Context<Self>) {
        let need_ports = self.runtime.tab == RuntimeSubTab::Ports;
        cx.spawn(async move |this, cx| {
            let cnt = cx
                .background_executor()
                .spawn(async move { thaw_all_frozen_processes() })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.set_toast(i18n_rt::toast_thawed_all(loc, cnt), cx);
                view.refresh_runtime_now(need_ports, cx);
            });
        })
        .detach();
    }

    pub(crate) fn action_terminate_single_pid(
        &mut self,
        target: SingleProcTarget,
        force: bool,
        follow_up: SingleKillFollowUp,
        cx: &mut Context<Self>,
    ) {
        let is_port = matches!(follow_up, SingleKillFollowUp::ReleasePort(_));
        let need_ports = self.runtime.tab == RuntimeSubTab::Ports || is_port;
        let SingleProcTarget {
            pid,
            start_tvsec,
            exe_path,
            proc_name,
        } = target;
        let exp = Some(start_tvsec);
        cx.spawn(async move |this, cx| {
            let p_exe = exe_path.clone();
            let p_name = proc_name.clone();
            let res = cx
                .background_executor()
                .spawn(async move { terminate_single_process(pid, exp, &p_exe, &p_name, force) })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(()) => {
                    let loc = current_locale();
                    match follow_up {
                        SingleKillFollowUp::ReleasePort(port) => {
                            view.push_history(
                                HistoryKind::Clean,
                                i18n_rt::hist_release_port_title(loc, port),
                                i18n_rt::hist_term_proc_detail(loc, &proc_name, pid),
                                None,
                            );
                            view.set_toast(
                                i18n_rt::toast_released_port(loc, port, &proc_name, pid),
                                cx,
                            );
                        }
                        SingleKillFollowUp::GotoStartup(label) => {
                            view.nav = NavSection::Startup;
                            view.roadmap.startup_tab = StartupSubTab::Launchd;
                            view.startup_filter = StartupFilter::All;
                            view.set_toast(
                                i18n_rt::toast_killed_goto_startup(loc, &proc_name, &label),
                                cx,
                            );
                        }
                        SingleKillFollowUp::None => {
                            view.set_toast(
                                i18n_rt::toast_terminated_proc(loc, &proc_name, pid),
                                cx,
                            );
                        }
                    }
                    view.refresh_runtime_now(need_ports, cx);
                }
                Err(e) => view.set_toast(e, cx),
            });
        })
        .detach();
    }

    pub(crate) fn action_quit_app_entry(
        &mut self,
        app_id: usize,
        bundle_id: String,
        app_name: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(fk) = self
            .runtime
            .family_for_app(app_id)
            .map(|f| f.family_key.clone())
        {
            self.action_quit_family(fk, false, cx);
            return;
        }
        cx.spawn(async move |this, cx| {
            let b = bundle_id.clone();
            let n = app_name.clone();
            let res = cx
                .background_executor()
                .spawn(async move { quit_app(&b, &n) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok(()) => {
                        if let Some(a) = view.apps.iter_mut().find(|a| a.id == app_id) {
                            a.running = false;
                        }
                        view.set_toast(i18n_rt::toast_quit_sent(loc, &app_name), cx);
                        view.refresh_runtime_now(false, cx);
                    }
                    Err(e) => view.set_toast(i18n_rt::toast_action_err(loc, &app_name, &e), cx),
                }
            });
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_uninstall_for_app(
        &mut self,
        app_id: usize,
        app_name: String,
        bundle_id: String,
        binary_bytes: u64,
        residual_bytes: u64,
        residual_count: usize,
        cx: &mut Context<Self>,
    ) {
        let my_key = self
            .apps
            .iter()
            .find(|a| a.id == app_id)
            .map(|a| a.suite_key())
            .unwrap_or_default();
        let related_apps: Vec<(usize, String, u64)> = self
            .apps
            .iter()
            .filter(|a| {
                a.id != app_id && !a.protected && !my_key.is_empty() && a.suite_key() == my_key
            })
            .map(|a| (a.id, a.name.clone(), a.binary_size_bytes))
            .collect();
        self.modal_related_selected.clear();
        self.modal = Some(UninstallModal {
            app_id,
            app_name,
            bundle_id,
            binary_bytes,
            residual_bytes,
            residual_count,
            related_apps,
        });
        if self.settings.confirm_before_uninstall {
            cx.notify();
        } else {
            self.confirm_uninstall(cx);
        }
    }
}
