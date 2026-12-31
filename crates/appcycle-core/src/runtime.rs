//! 面向应用全生命周期的运行态聚合引擎：
//! - 应用家族聚合（按 `.app` 宿主与 `ppid` 祖先链归并所有 `Helper / Renderer / 语言服务器` 子进程）；
//! - 基于 `mach_timebase_info` 时间差分的精准 `CPU %` 采样器；
//! - 孤儿残余进程与无主窗常驻后台暗桩交叉检测（联动 `StartupItem` 与残留路径）；
//! - 零 `lsof` 本地监听端口雷达（含项目 `cwd` 与宿主应用映射）；
//! - 全局冻结注册表（`SIGSTOP` / `SIGCONT`）及 AppCycle 退出自动解冻安全网。

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::fs_utils::shorten_home;
use crate::models::{AppEntry, StartupItem, icon_color_for_name, icon_fallback_text};
use crate::proc_ffi::{
    PortProtocol, RawProcSample, SystemMemorySnapshot, current_uid, is_critical_protected_process,
    is_protected_bundle_or_app_name, normalize_cryptex_app_path, query_proc_cwd,
    read_system_memory_snapshot, sample_all_processes_cached, scan_listening_ports_for_pids,
};
use crate::proc_protect::{is_standard_cli_or_system_binary, startup_program_matches_exe};
use crate::runtime_control::prune_dead_frozen_pids;

pub use crate::proc_ports::{export_ports_json, format_ports_markdown, port_browser_url};
#[path = "runtime/inspector.rs"]
pub mod inspector;
pub mod open_files;
pub mod orphans_audit;
#[path = "runtime/ports_exposure.rs"]
pub mod ports_exposure;
#[path = "runtime/report.rs"]
mod report;
pub mod sleep_blockers;
pub mod telemetry_history;
pub use crate::runtime_control::{
    force_kill_family, format_port_endpoint, freeze_app_family, quit_family_graceful,
    recover_stale_frozen_processes_on_startup, registered_frozen_count, terminate_single_process,
    thaw_all_frozen_processes, thaw_app_family,
};
pub use inspector::{
    HeavyFreezeCandidate, HeavyFreezePlan, ProcessInspectDetail, format_process_inspect_markdown,
    inspect_process_detail, parse_ps_inspect_line, select_heavy_freeze_candidates,
};
pub use open_files::{
    OpenFileCategory, OpenFileEntry, ProcessOpenFilesSummary, format_open_files_markdown,
    inspect_process_open_files, parse_lsof_field_output,
};
pub use report::{
    RuntimeExportReport, RuntimeReportSummary, export_runtime_json_to_dir,
    export_runtime_json_to_downloads, format_runtime_markdown, summarize_runtime_snapshot,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessMember {
    pub pid: u32,
    pub ppid: u32,
    #[serde(default)]
    pub start_tvsec: u64,
    pub name: String,
    pub exe_path: String,
    pub footprint_bytes: u64,
    pub cpu_pct: f32,
    pub is_frozen: bool,
    pub is_rosetta: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppFamilyUsage {
    pub family_key: String,
    pub display_name: String,
    pub app_id: Option<usize>,
    pub bundle_id: Option<String>,
    pub app_path: Option<String>,
    #[serde(skip)]
    pub icon_png_path: Option<PathBuf>,
    pub icon_text: String,
    pub icon_color: u32,
    pub lead_pid: u32,
    pub total_footprint_bytes: u64,
    pub total_cpu_pct: f32,
    pub process_count: usize,
    pub frozen_count: usize,
    pub has_rosetta: bool,
    pub is_protected: bool,
    pub is_user_owned: bool,
    pub members: Vec<ProcessMember>,
}

impl AppFamilyUsage {
    /// 只要家族内存在至少 1 个挂起（`SSTOP`）进程，即视为存在冻结态以便用户一键恢复。
    pub fn is_frozen(&self) -> bool {
        self.frozen_count > 0
    }

    pub fn is_partially_frozen(&self) -> bool {
        self.frozen_count > 0 && self.frozen_count < self.process_count
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrphanProcessKind {
    /// 可执行文件位于废纸篓、孤儿 Library 目录或不属于任何已安装 `.app` 的第三方残留守护进程
    UninstalledResidual,
    /// 主程序窗口未打开，仅后台 Helper / Agent / LoginItem 独立常驻运行
    BackgroundAgent,
}

impl OrphanProcessKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::UninstalledResidual => crate::i18n::pick("疑似卸载残留", "Uninstall Leftover"),
            Self::BackgroundAgent => crate::i18n::pick("后台常驻暗桩", "Background Agent"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrphanProcessItem {
    pub pid: u32,
    #[serde(default)]
    pub start_tvsec: u64,
    pub name: String,
    pub exe_path: String,
    #[serde(skip)]
    pub icon_png_path: Option<PathBuf>,
    pub icon_text: String,
    pub icon_color: u32,
    pub kind: OrphanProcessKind,
    pub footprint_bytes: u64,
    pub cpu_pct: f32,
    pub matched_startup_id: Option<usize>,
    pub matched_startup_label: Option<String>,
    pub is_protected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ListeningPortItem {
    pub port: u16,
    pub protocol: PortProtocol,
    pub bind_addr: String,
    pub pid: u32,
    #[serde(default)]
    pub start_tvsec: u64,
    pub process_name: String,
    pub exe_path: String,
    #[serde(skip)]
    pub icon_png_path: Option<PathBuf>,
    pub icon_text: String,
    pub icon_color: u32,
    pub project_cwd: Option<String>,
    pub host_family_name: Option<String>,
    pub host_app_id: Option<usize>,
    pub footprint_bytes: u64,
    pub is_protected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortKillOutcome {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub released: bool,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RuntimeSnapshot {
    pub memory: SystemMemorySnapshot,
    pub families: Vec<AppFamilyUsage>,
    pub orphans: Vec<OrphanProcessItem>,
    pub ports: Vec<ListeningPortItem>,
    pub total_processes: usize,
    pub frozen_family_count: usize,
}

/// 提取路径中最外层的宿主 `.app` 包路径（自动将嵌套在 `Frameworks/.../Helpers/*.app` 内的子进程归入顶层 `.app`）。
pub fn extract_outermost_app_bundle(exe_path: &str) -> Option<&str> {
    let idx = exe_path.find(".app/Contents/")?;
    Some(&exe_path[..idx + 4])
}

/// 判断可执行文件是否为宿主 `.app` 的主二进制（即 `<Bundle>.app/Contents/MacOS/<Exe>`，不含嵌套 Helper `.app` 或 `LoginItems`）。
fn is_primary_app_binary(exe_path: &str, outer_bundle: &str) -> bool {
    let Some(rel) = exe_path.strip_prefix(outer_bundle) else {
        return false;
    };
    let Some(after_macos) = rel.strip_prefix("/Contents/MacOS/") else {
        return false;
    };
    !after_macos.is_empty() && !after_macos.contains('/')
}

/// 沿 `ppid` 与 macOS XPC `responsible_pid` 向上回溯（最多 32 跳，带栈环检测与单轮记忆化缓存），
/// 自动将 `launchd` (`ppid=1`) 代拉起的 `WebKit.WebContent` 等沙盒渲染进程精准归并至真实宿主 `.app`（如 Safari 或 Tauri 应用）。
fn resolve_ancestor_app_bundle_memo(
    pid: u32,
    by_pid: &HashMap<u32, &RawProcSample>,
    memo: &mut HashMap<u32, Option<String>>,
) -> Option<String> {
    if let Some(cached) = memo.get(&pid) {
        return cached.clone();
    }
    let mut visited = [0u32; 32];
    let mut cur = pid;
    let mut found: Option<String> = None;

    for hop in 0..32 {
        if visited[..hop].contains(&cur) {
            break;
        }
        visited[hop] = cur;

        if hop > 0
            && let Some(cached) = memo.get(&cur)
        {
            found = match cached {
                Some(b) if b.starts_with("/System/Library/CoreServices/") => None,
                other => other.clone(),
            };
            break;
        }

        let Some(proc_info) = by_pid.get(&cur) else {
            break;
        };
        if let Some(raw_bundle) = extract_outermost_app_bundle(&proc_info.exe_path) {
            let is_toolchain = proc_info.exe_path.contains(".app/Contents/Developer/");
            let bundle = normalize_cryptex_app_path(raw_bundle);
            if hop == 0 && !is_toolchain {
                found = Some(bundle);
                break;
            }
            if hop > 0 && bundle.starts_with("/System/Library/CoreServices/") {
                found = None;
                break;
            }
            if !is_toolchain {
                found = Some(bundle);
                break;
            }
        }
        let next_parent = if proc_info.ppid > 1 && proc_info.ppid != cur {
            proc_info.ppid
        } else if proc_info.responsible_pid > 1 && proc_info.responsible_pid != cur {
            proc_info.responsible_pid
        } else {
            break;
        };
        cur = next_parent;
    }

    memo.insert(pid, found.clone());
    found
}

pub struct RuntimeSampler {
    prev_at: Option<Instant>,
    prev_cpu_ns: HashMap<u32, u64>,
    rosetta_cache: HashMap<(u32, u64), bool>,
}

impl Default for RuntimeSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeSampler {
    pub fn new() -> Self {
        Self {
            prev_at: None,
            prev_cpu_ns: HashMap::new(),
            rosetta_cache: HashMap::new(),
        }
    }

    pub fn sample(
        &mut self,
        apps: &[AppEntry],
        startup_items: &[StartupItem],
        include_ports: bool,
    ) -> RuntimeSnapshot {
        let now = Instant::now();
        let raw_procs = sample_all_processes_cached(&mut self.rosetta_cache);
        let dt_ns = self
            .prev_at
            .map(|t| now.saturating_duration_since(t).as_nanos() as f64)
            .unwrap_or(0.0);

        let mut next_cpu_map = HashMap::with_capacity(raw_procs.len());
        let mut cpu_pct_by_pid: HashMap<u32, f32> = HashMap::with_capacity(raw_procs.len());
        for p in &raw_procs {
            next_cpu_map.insert(p.pid, p.cpu_time_ns);
            let pct = if dt_ns >= 10_000_000.0
                && let Some(&prev_ns) = self.prev_cpu_ns.get(&p.pid)
                && p.cpu_time_ns >= prev_ns
            {
                (((p.cpu_time_ns - prev_ns) as f64 / dt_ns) * 100.0).clamp(0.0, 6400.0) as f32
            } else {
                0.0
            };
            cpu_pct_by_pid.insert(p.pid, pct);
        }
        self.prev_at = Some(now);
        self.prev_cpu_ns = next_cpu_map;

        let live_by_pid: HashMap<u32, &RawProcSample> =
            raw_procs.iter().map(|p| (p.pid, p)).collect();
        prune_dead_frozen_pids(&live_by_pid);

        build_runtime_snapshot(
            read_system_memory_snapshot(),
            &raw_procs,
            &cpu_pct_by_pid,
            apps,
            startup_items,
            include_ports,
        )
    }
}

/// 单次独立采样（供 CLI `appcycle ps` / `appcycle ports` 使用，自动执行一次 120ms 差分以获取实时 CPU%）。
pub fn sample_runtime_once(
    apps: &[AppEntry],
    startup_items: &[StartupItem],
    include_ports: bool,
    with_cpu_delta: bool,
) -> RuntimeSnapshot {
    let mut sampler = RuntimeSampler::new();
    let first = sampler.sample(apps, startup_items, include_ports && !with_cpu_delta);
    if !with_cpu_delta {
        return first;
    }
    std::thread::sleep(Duration::from_millis(120));
    sampler.sample(apps, startup_items, include_ports)
}

pub(crate) fn build_runtime_snapshot(
    memory: SystemMemorySnapshot,
    raw_procs: &[RawProcSample],
    cpu_pct_by_pid: &HashMap<u32, f32>,
    apps: &[AppEntry],
    startup_items: &[StartupItem],
    include_ports: bool,
) -> RuntimeSnapshot {
    let my_uid = current_uid();
    let by_pid: HashMap<u32, &RawProcSample> = raw_procs.iter().map(|p| (p.pid, p)).collect();

    let mut app_by_path_lower: HashMap<String, &AppEntry> = HashMap::with_capacity(apps.len());
    for app in apps {
        let norm_low = normalize_cryptex_app_path(&app.path).to_lowercase();
        app_by_path_lower.insert(norm_low, app);
    }
    let mut icon_convert_budget = 32usize;
    let mut ancestor_memo: HashMap<u32, Option<String>> = HashMap::with_capacity(raw_procs.len());

    // 1. 将所有进程按宿主 `.app`（含 32 跳记忆化祖先回溯）或独立二进制分组为家族
    let mut groups: HashMap<String, Vec<&RawProcSample>> = HashMap::new();
    let mut pid_to_family_key: HashMap<u32, String> = HashMap::with_capacity(raw_procs.len());

    for p in raw_procs {
        if p.uid != my_uid && p.phys_footprint_bytes == 0 && !p.exe_path.contains(".app/Contents/")
        {
            continue;
        }
        let family_key = if let Some(bundle) =
            resolve_ancestor_app_bundle_memo(p.pid, &by_pid, &mut ancestor_memo)
        {
            bundle
        } else if !p.exe_path.is_empty() {
            format!("bin:{}", p.exe_path)
        } else {
            format!("proc:{}:{}", p.name, p.pid)
        };
        pid_to_family_key.insert(p.pid, family_key.clone());
        groups.entry(family_key).or_default().push(p);
    }

    let mut families = Vec::with_capacity(groups.len());
    let mut family_meta_by_key: HashMap<String, (String, Option<usize>)> = HashMap::new();

    for (fkey, members_raw) in groups {
        let is_app_bundle = !fkey.starts_with("bin:") && !fkey.starts_with("proc:");
        let matched_app = if is_app_bundle {
            app_by_path_lower
                .get(&fkey.trim_end_matches('/').to_lowercase())
                .copied()
        } else {
            None
        };

        let mut members: Vec<ProcessMember> = members_raw
            .iter()
            .map(|m| ProcessMember {
                pid: m.pid,
                ppid: m.ppid,
                start_tvsec: m.start_tvsec,
                name: m.name.clone(),
                exe_path: m.exe_path.clone(),
                footprint_bytes: m.phys_footprint_bytes,
                cpu_pct: cpu_pct_by_pid.get(&m.pid).copied().unwrap_or(0.0),
                is_frozen: m.is_frozen(),
                is_rosetta: m.is_rosetta,
            })
            .collect();
        members.sort_by_key(|m| std::cmp::Reverse(m.footprint_bytes));

        let total_footprint_bytes: u64 = members.iter().map(|m| m.footprint_bytes).sum();
        let total_cpu_pct: f32 = members.iter().map(|m| m.cpu_pct).sum();
        // 过滤无内存数据且非用户 `.app` 的底层系统空壳条目
        if total_footprint_bytes == 0 && matched_app.is_none() {
            continue;
        }

        let display_name = if let Some(app) = matched_app {
            app.name.clone()
        } else if is_app_bundle {
            fkey.rsplit('/')
                .next()
                .and_then(|s| s.strip_suffix(".app"))
                .unwrap_or(&fkey)
                .to_string()
        } else {
            members
                .first()
                .map(|m| m.name.clone())
                .unwrap_or_else(|| fkey.clone())
        };

        let lead_sample = members_raw
            .iter()
            .find(|m| {
                is_app_bundle
                    && is_primary_app_binary(&normalize_cryptex_app_path(&m.exe_path), &fkey)
            })
            .or_else(|| {
                members_raw
                    .iter()
                    .filter(|m| m.uid == my_uid)
                    .max_by_key(|m| m.phys_footprint_bytes)
            })
            .or_else(|| members_raw.iter().max_by_key(|m| m.phys_footprint_bytes));
        let lead_pid = lead_sample.map(|m| m.pid).unwrap_or(0);

        let frozen_count = members.iter().filter(|m| m.is_frozen).count();
        let has_rosetta = members.iter().any(|m| m.is_rosetta);
        let is_user_owned = lead_sample.is_some_and(|m| m.uid == my_uid);

        let (icon_png_path, icon_text, icon_color, app_id, bundle_id, app_path) =
            if let Some(app) = matched_app {
                let png = app.icon_png_path.clone().or_else(|| {
                    crate::runtime_icons::resolve_runtime_icon_and_bundle(
                        &app.name,
                        Some(&app.bundle_id),
                        Some(&app.path),
                        &app.path,
                        apps,
                        &mut icon_convert_budget,
                    )
                    .1
                });
                (
                    png,
                    app.icon_text.clone(),
                    app.icon_color,
                    Some(app.id),
                    Some(app.bundle_id.clone()),
                    Some(app.path.clone()),
                )
            } else {
                let primary_exe = members
                    .iter()
                    .find(|m| m.pid == lead_pid)
                    .or_else(|| members.first())
                    .map(|m| m.exe_path.as_str())
                    .unwrap_or("");
                let app_path_opt = is_app_bundle.then(|| fkey.clone());
                let (resolved_bid, resolved_png) =
                    crate::runtime_icons::resolve_runtime_icon_and_bundle(
                        &display_name,
                        None,
                        app_path_opt.as_deref(),
                        primary_exe,
                        apps,
                        &mut icon_convert_budget,
                    );
                (
                    resolved_png,
                    icon_fallback_text(&display_name),
                    icon_color_for_name(&display_name),
                    None,
                    resolved_bid,
                    app_path_opt,
                )
            };

        // 解耦「磁盘防卸载保护 (app.protected)」与「运行态核心禁退保护 (is_protected)」：
        // - `.app` 家族由宿主路径、Bundle ID 及主进程决定（允许正常退出 Safari / Mail 等普通自带应用，且不被归并入内的 WebKit 系统框架 XPC 子进程反向锁死）；
        // - 独立守护/命令行家族由成员是否命中底层系统核心进程决定。
        let is_protected = if is_app_bundle {
            !is_user_owned
                || fkey.starts_with("/System/Library/")
                || is_protected_bundle_or_app_name(
                    bundle_id.as_deref().unwrap_or(""),
                    &display_name,
                )
                || lead_sample
                    .is_some_and(|m| is_critical_protected_process(m.pid, &m.exe_path, &m.name))
        } else {
            !is_user_owned
                || members_raw
                    .iter()
                    .filter(|m| m.uid == my_uid)
                    .any(|m| is_critical_protected_process(m.pid, &m.exe_path, &m.name))
        };

        family_meta_by_key.insert(fkey.clone(), (display_name.clone(), app_id));
        families.push(AppFamilyUsage {
            family_key: fkey,
            display_name,
            app_id,
            bundle_id,
            app_path,
            icon_png_path,
            icon_text,
            icon_color,
            lead_pid,
            total_footprint_bytes,
            total_cpu_pct,
            process_count: members.len(),
            frozen_count,
            has_rosetta,
            is_protected,
            is_user_owned,
            members,
        });
    }

    families.sort_by_key(|f| std::cmp::Reverse(f.total_footprint_bytes));
    let frozen_family_count = families.iter().filter(|f| f.is_frozen()).count();

    // 2. 检测孤儿残余进程与后台无主窗常驻暗桩
    let mut orphans = detect_orphan_and_lingering_processes(
        raw_procs,
        &by_pid,
        &mut ancestor_memo,
        cpu_pct_by_pid,
        &app_by_path_lower,
        startup_items,
        my_uid,
    );
    for o in &mut orphans {
        if o.icon_png_path.is_none() {
            o.icon_png_path = crate::runtime_icons::resolve_runtime_icon_and_bundle(
                &o.name,
                None,
                None,
                &o.exe_path,
                apps,
                &mut icon_convert_budget,
            )
            .1;
        }
    }

    // 3. 零 lsof 监听端口雷达
    let ports = if include_ports {
        let user_pids: Vec<u32> = raw_procs
            .iter()
            .filter(|p| p.uid == my_uid)
            .map(|p| p.pid)
            .collect();
        let raw_ports = scan_listening_ports_for_pids(&user_pids);
        let mut cwd_cache: HashMap<u32, Option<String>> = HashMap::new();
        let mut items = Vec::with_capacity(raw_ports.len());
        for rp in raw_ports {
            let Some(&proc_info) = by_pid.get(&rp.pid) else {
                continue;
            };
            let cwd = cwd_cache
                .entry(rp.pid)
                .or_insert_with(|| {
                    query_proc_cwd(rp.pid).map(|p| shorten_home(std::path::Path::new(&p)))
                })
                .clone();
            let (host_family_name, host_app_id) = pid_to_family_key
                .get(&rp.pid)
                .and_then(|k| family_meta_by_key.get(k))
                .map(|(n, id)| (Some(n.clone()), *id))
                .unwrap_or((None, None));
            let port_icon = host_app_id
                .and_then(|aid| apps.iter().find(|a| a.id == aid))
                .and_then(|a| a.icon_png_path.clone())
                .or_else(|| {
                    crate::runtime_icons::resolve_runtime_icon_and_bundle(
                        &proc_info.name,
                        None,
                        None,
                        &proc_info.exe_path,
                        apps,
                        &mut icon_convert_budget,
                    )
                    .1
                });
            let is_protected =
                is_critical_protected_process(rp.pid, &proc_info.exe_path, &proc_info.name);
            items.push(ListeningPortItem {
                port: rp.port,
                protocol: rp.protocol,
                bind_addr: rp.bind_addr,
                pid: rp.pid,
                start_tvsec: proc_info.start_tvsec,
                process_name: proc_info.name.clone(),
                exe_path: proc_info.exe_path.clone(),
                icon_png_path: port_icon,
                icon_text: icon_fallback_text(&proc_info.name),
                icon_color: icon_color_for_name(&proc_info.name),
                project_cwd: cwd,
                host_family_name,
                host_app_id,
                footprint_bytes: proc_info.phys_footprint_bytes,
                is_protected,
            });
        }
        items
    } else {
        Vec::new()
    };

    RuntimeSnapshot {
        memory,
        families,
        orphans,
        ports,
        total_processes: raw_procs.len(),
        frozen_family_count,
    }
}

fn detect_orphan_and_lingering_processes(
    raw_procs: &[RawProcSample],
    by_pid: &HashMap<u32, &RawProcSample>,
    ancestor_memo: &mut HashMap<u32, Option<String>>,
    cpu_pct_by_pid: &HashMap<u32, f32>,
    app_by_path_lower: &HashMap<String, &AppEntry>,
    startup_items: &[StartupItem],
    my_uid: u32,
) -> Vec<OrphanProcessItem> {
    // 统计哪些顶层 `.app` 当前有主界面二进制正在运行（同步归一化 Cryptex 路径，避免 Safari 误判）
    let mut active_primary_bundles: HashSet<String> = HashSet::new();
    for p in raw_procs {
        if let Some(outer) = extract_outermost_app_bundle(&p.exe_path)
            && is_primary_app_binary(&p.exe_path, outer)
        {
            active_primary_bundles.insert(outer.trim_end_matches('/').to_lowercase());
            active_primary_bundles.insert(normalize_cryptex_app_path(outer).to_lowercase());
        }
    }

    // 预构建已安装应用的 (running, suite_key) 索引，避免在内层进程循环中反复分配字符串
    let installed_suites: Vec<(bool, String)> = app_by_path_lower
        .values()
        .filter_map(|a| {
            let sk = a.suite_key();
            (sk.len() >= 3).then_some((a.running, sk))
        })
        .collect();

    let mut out = Vec::new();
    for p in raw_procs {
        if p.uid != my_uid || p.exe_path.is_empty() {
            continue;
        }
        if is_critical_protected_process(p.pid, &p.exe_path, &p.name) {
            continue;
        }
        if p.exe_path.starts_with("/System/") || p.exe_path.contains(".appex/Contents/MacOS/") {
            continue;
        }
        if !p.exe_path.contains("/.Trash/")
            && let Some(anc) = resolve_ancestor_app_bundle_memo(p.pid, by_pid, ancestor_memo)
            && active_primary_bundles.contains(&anc.trim_end_matches('/').to_lowercase())
        {
            continue;
        }

        let matched_startup = startup_items.iter().find(|s| {
            s.running_pid == Some(p.pid)
                || s.program_path
                    .as_deref()
                    .is_some_and(|prog| startup_program_matches_exe(prog, &p.exe_path))
        });

        let exe_low = p.exe_path.to_lowercase();
        let kind = if p.exe_path.contains("/.Trash/") {
            Some(OrphanProcessKind::UninstalledResidual)
        } else if let Some(outer) = extract_outermost_app_bundle(&p.exe_path) {
            let key = normalize_cryptex_app_path(outer).to_lowercase();
            let installed_in_standard_dir = app_by_path_lower.contains_key(&key)
                || key.starts_with("/applications/")
                || key.contains("/applications/");
            if !installed_in_standard_dir
                && (p.exe_path.contains("/Library/Application Support/")
                    || p.exe_path.contains("/Library/Caches/")
                    || p.exe_path.contains("/Library/PrivilegedHelperTools/"))
            {
                let vendor_active = installed_suites
                    .iter()
                    .any(|(running, sk)| *running && exe_low.contains(sk.as_str()));
                if !vendor_active {
                    Some(OrphanProcessKind::BackgroundAgent)
                } else {
                    None
                }
            } else if app_by_path_lower.contains_key(&key) && !active_primary_bundles.contains(&key)
            {
                Some(OrphanProcessKind::BackgroundAgent)
            } else {
                None
            }
        } else if (p.exe_path.contains("/Library/Application Support/")
            || p.exe_path.contains("/Library/Caches/")
            || p.exe_path.contains("/Users/") && p.exe_path.contains("/Library/"))
            && !is_standard_cli_or_system_binary(&p.exe_path, &p.name)
        {
            let has_related_installed = installed_suites
                .iter()
                .any(|(_, sk)| exe_low.contains(sk.as_str()));
            if has_related_installed {
                Some(OrphanProcessKind::BackgroundAgent)
            } else {
                Some(OrphanProcessKind::UninstalledResidual)
            }
        } else if matched_startup.is_some_and(|s| !s.name.starts_with("com.apple."))
            && !is_standard_cli_or_system_binary(&p.exe_path, &p.name)
        {
            Some(OrphanProcessKind::BackgroundAgent)
        } else {
            None
        };

        if let Some(kind) = kind {
            out.push(OrphanProcessItem {
                pid: p.pid,
                start_tvsec: p.start_tvsec,
                name: p.name.clone(),
                exe_path: p.exe_path.clone(),
                icon_png_path: None,
                icon_text: icon_fallback_text(&p.name),
                icon_color: icon_color_for_name(&p.name),
                kind,
                footprint_bytes: p.phys_footprint_bytes,
                cpu_pct: cpu_pct_by_pid.get(&p.pid).copied().unwrap_or(0.0),
                matched_startup_id: matched_startup.map(|s| s.id),
                matched_startup_label: matched_startup.map(|s| s.display_name()),
                is_protected: false,
            });
        }
    }

    out.sort_by_key(|o| {
        (
            o.kind != OrphanProcessKind::UninstalledResidual,
            std::cmp::Reverse(o.footprint_bytes),
        )
    });
    out
}
