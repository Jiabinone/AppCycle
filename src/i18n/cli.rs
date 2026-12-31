//! CLI 帮助与人类可读输出文案（Ticket 06A）。

use std::fmt::Display;

use crate::i18n::{Locale, pick_for};

pub fn err_write_stdout(err: impl Display, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("写入标准输出失败: {}", err),
        Locale::En => format!("Failed to write stdout: {}", err),
    }
}

pub fn help_text(version: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "\
AppCycle v{} — macOS 原生应用全生命周期管理 CLI

用法:
  appcycle                           启动图形界面
  appcycle scan [--json]             扫描本机应用、清理项与自启动状态
  appcycle updates [--json] [--toolchain]
                                     检测全部可用更新（可选含多语言开发工具链）
  appcycle adopt [--json]            检测可安全接管到 Homebrew 的手动应用
  appcycle purge [--days N] [--apply] [--yes] [--json]
                                     扫描项目构建产物（默认仅预览，加 --apply 清理；--days 0 或永久模式需加 --yes）
  appcycle export [brewfile|json]    导出换机 Brewfile 或完整应用清单 JSON
  appcycle apps [--search <q>] [--arch ...] [--source ...] [--running] [--min-mb N] [--unused-days N] [--sort ...] [--limit N] [--json | --markdown | --csv]
  appcycle apps inspect <name-or-bundle-id> [--security] [--json | --markdown]
                                     多维筛选盘点已安装应用，或深度检视单个应用元数据与安全配置
  appcycle brew [inventory | doctor [--strict] | services [--running | --stopped] | info <pkg> | cleanup [--dry-run] | autoremove | brewfile] [--json | --markdown]
                                     Homebrew 全景盘点、环境诊断、服务清单、包详情、清理预演与 Brewfile 导出
  appcycle extensions [--json]       列出系统扩展、App 插件与浏览器扩展
  appcycle space [PATH] [--json]     分析指定目录真实物理空间占比（默认 ~）
  appcycle rollbacks [--json]        列出所有 APFS 更新前快照
  appcycle defaults [--json]         查看常用文件类型与协议默认打开方式
  appcycle ps [--orphans] [--cpu] [--limit N] [--json] [--markdown]
  appcycle ps --sleep-blockers [--actionable] [--limit N] [--json | --markdown]
                                     查看统一内存压力、应用家族内存排行、孤儿进程或休眠拦截断言
  appcycle ports [PORT] [--exposed | --loopback] [--kill] [--force] [--json | --markdown]
  appcycle ports --release-dev --yes [--exposed | --loopback] [--force] [--json]
                                     零 lsof 审计端口暴露面、查杀单端口或安全批量释放开发端口
  appcycle large-files [--dir <PATH>] [--min-mb N] [--limit N] [--kind <KIND>] [--stale-days N] [--duplicates] [--json | --markdown]
                                     扫描个人或自定义目录超大/陈旧/重复文件（默认 >= 100 MB）
  appcycle snapshots [--create] [--prune-keep N | --prune-older-days N] [--apply --yes] [--json | --markdown]
                                     列出、创建 APFS 本地快照，或按保留策略预演与安全批量裁剪
  appcycle trend [--record] [--json] 对比历史磁盘空间增长趋势或记录当前基线
  appcycle audit [--duplicates-only] [--include-system] [--json]
                                     审计全机应用签名、公证、隐私权限与重复安装副本
  appcycle doctor [--json] [--markdown] [--strict]
                                     执行全机健康体检（评分、诊断清单与修复建议；--strict 遇严重项返回非零）
  appcycle clean [--kind ...] [--all] [--limit N] [--apply] [--yes] [--json | --markdown]
                                     安全清理应用缓存、孤儿残留、安装包、Xcode 与 AI 模型缓存
  appcycle slim [--min-mb N] [--app <name_or_bundle_id>] [--limit N] [--apply --yes] [--json | --markdown]
                                     盘点并批量瘦身 Universal (arm64 + x86_64) 应用冗余 Intel 切片
  appcycle startup [--broken | --enabled | --disabled | --btm [--zombies]] [--json | --markdown]
  appcycle startup (--enable | --disable) <label> [--json]
                                     审计 launchd 自启动项与 BTM 后台任务，或安全启停用户级 LaunchAgent
  appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]
                                     离线盘点开发工具链生态、按生态检查过期更新或安全批量升级
  appcycle --version                 输出版本号",
            version
        ),
        Locale::En => format!(
            "\
AppCycle v{} — Native macOS App Lifecycle Management CLI

Usage:
  appcycle                           Launch the desktop app
  appcycle scan [--json]             Scan installed apps, cleanup items, and startup items
  appcycle updates [--json] [--toolchain]
                                     Check all available updates (optionally include toolchains)
  appcycle adopt [--json]            Find manually installed apps adoptable by Homebrew
  appcycle purge [--days N] [--apply] [--yes] [--json]
                                     Scan stale build artifacts (dry-run by default; pass --apply to clean; --days 0 or permanent delete requires --yes)
  appcycle export [brewfile|json]    Export a migration Brewfile or full app inventory JSON
  appcycle apps [--search <q>] [--arch ...] [--source ...] [--running] [--min-mb N] [--unused-days N] [--sort ...] [--limit N] [--json | --markdown | --csv]
  appcycle apps inspect <name-or-bundle-id> [--security] [--json | --markdown]
                                     Filter/inventory installed apps, or deep-inspect app metadata and security
  appcycle brew [inventory | doctor [--strict] | services [--running | --stopped] | info <pkg> | cleanup [--dry-run] | autoremove | brewfile] [--json | --markdown]
                                     Homebrew inventory, doctor diagnostics, services, package info, cleanup/dry-run, and Brewfile
  appcycle extensions [--json]       List system extensions, app plugins, and browser extensions
  appcycle space [PATH] [--json]     Analyze physical disk usage for a directory (default: ~)
  appcycle rollbacks [--json]        List all APFS pre-update snapshots
  appcycle defaults [--json]         Show default handlers for common file types and URL schemes
  appcycle ps [--orphans] [--cpu] [--limit N] [--json] [--markdown]
  appcycle ps --sleep-blockers [--actionable] [--limit N] [--json | --markdown]
                                     Inspect memory pressure, app families, orphans, or sleep blockers
  appcycle ports [PORT] [--exposed | --loopback] [--kill] [--force] [--json | --markdown]
  appcycle ports --release-dev --yes [--exposed | --loopback] [--force] [--json]
                                     Audit listening port exposure (no lsof), kill a port, or safely batch-release dev ports
  appcycle large-files [--dir <PATH>] [--min-mb N] [--limit N] [--kind <KIND>] [--stale-days N] [--duplicates] [--json | --markdown]
                                     Scan personal or custom folders for large, stale, or duplicate files (default >= 100 MB)
  appcycle snapshots [--create] [--prune-keep N | --prune-older-days N] [--apply --yes] [--json | --markdown]
                                     List/create local APFS snapshots, or dry-run and safely prune by retention policy
  appcycle trend [--record] [--json] Compare storage growth against baseline or record a baseline
  appcycle audit [--duplicates-only] [--include-system] [--json]
                                     Audit app signatures, notarization, entitlements, and duplicate installs
  appcycle doctor [--json] [--markdown] [--strict]
                                     Run full system health check (score, findings, fixes; --strict exits non-zero on critical)
  appcycle clean [--kind ...] [--all] [--limit N] [--apply] [--yes] [--json | --markdown]
                                     Safely clean app caches, orphans, installers, Xcode, and AI model caches
  appcycle slim [--min-mb N] [--app <name_or_bundle_id>] [--limit N] [--apply --yes] [--json | --markdown]
                                     Inspect and batch-thin redundant x86_64 slices from Universal apps
  appcycle startup [--broken | --enabled | --disabled | --btm [--zombies]] [--json | --markdown]
  appcycle startup (--enable | --disable) <label> [--json]
                                     Audit launchd startup items & BTM tasks, or safely toggle user LaunchAgents
  appcycle toolchain [--outdated] [--eco <name>] [--apply --yes] [--json | --markdown]
                                     Audit installed dev toolchains offline, check outdated tools, or safely batch-upgrade
  appcycle --version                 Print version",
            version
        ),
    }
}

pub fn err_flag_missing_value(flag: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("选项 {} 缺少参数值", flag),
        Locale::En => format!("Option {} requires a value", flag),
    }
}

pub fn err_unknown_option(opt: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("未知选项：{}（使用 appcycle --help 查看支持的参数）", opt),
        Locale::En => format!(
            "Unknown option: {} (run `appcycle --help` to see supported options)",
            opt
        ),
    }
}

pub fn err_flag_missing_u32(flag: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("选项 {} 缺少非负整数参数值", flag),
        Locale::En => format!("Option {} requires a non-negative integer value", flag),
    }
}

pub fn err_flag_invalid_u32(flag: &str, val: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("选项 {} 的值 \"{}\" 不是有效的非负整数", flag, val),
        Locale::En => format!(
            "Value \"{}\" for option {} is not a valid non-negative integer",
            val, flag
        ),
    }
}

pub fn err_flag_duplicate(flag: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("选项 {} 重复指定，请仅传入一次", flag),
        Locale::En => format!("Option {} was specified more than once", flag),
    }
}

pub fn scan_summary(
    app_count: usize,
    app_size: &str,
    cleanup_count: usize,
    cleanup_size: &str,
    startup_count: usize,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "已扫描 {} 款应用（去重占用 {}）· {} 项可清理（{}）· {} 项自启动配置",
            app_count, app_size, cleanup_count, cleanup_size, startup_count
        ),
        Locale::En => format!(
            "Scanned {} {} ({} deduplicated) · {} cleanup {} ({}) · {} startup {}",
            app_count,
            if app_count == 1 { "app" } else { "apps" },
            app_size,
            cleanup_count,
            if cleanup_count == 1 { "item" } else { "items" },
            cleanup_size,
            startup_count,
            if startup_count == 1 { "item" } else { "items" },
        ),
    }
}

pub fn err_offline_mode(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "离线模式已开启，未检测更新",
        "Offline mode is enabled; update checks were skipped",
    )
}

pub fn updates_all_latest(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "所有已检测软件均为最新版本。",
        "All checked software is up to date.",
    )
}

pub fn updates_found_header(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("发现 {} 项可用更新：", count),
        Locale::En => format!(
            "Found {} available {}:",
            count,
            if count == 1 { "update" } else { "updates" }
        ),
    }
}

pub fn adopt_found_header(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("发现 {} 款可安全接管到 Homebrew 的应用：", count),
        Locale::En => format!(
            "Found {} {} safely adoptable by Homebrew:",
            count,
            if count == 1 { "app" } else { "apps" }
        ),
    }
}

pub fn err_purge_safety_block(permanent_delete: bool, loc: Locale) -> String {
    match (loc, permanent_delete) {
        (Locale::ZhHans, true) => {
            "安全拦截：当前已关闭废纸篓保护（将永久删除），请在核对预览清单后追加 --yes 明确确认执行。"
                .into()
        }
        (Locale::ZhHans, false) => {
            "安全拦截：当前指定了 --days 0（包含当天活跃项目），请在核对预览清单后追加 --yes 明确确认执行。"
                .into()
        }
        (Locale::En, true) => {
            "Safety check: Trash protection is disabled (permanent deletion). Review the preview and pass --yes to confirm."
                .into()
        }
        (Locale::En, false) => {
            "Safety check: --days 0 includes active projects modified today. Review the preview and pass --yes to confirm."
                .into()
        }
    }
}

pub fn purge_applied_summary(
    cleaned: usize,
    reclaimed: &str,
    err_count: usize,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "已清理 {} 个项目构建目录，释放 {}（失败 {} 项）",
            cleaned, reclaimed, err_count
        ),
        Locale::En => format!(
            "Cleaned {} build {}, reclaimed {} ({} failed)",
            cleaned,
            if cleaned == 1 {
                "directory"
            } else {
                "directories"
            },
            reclaimed,
            err_count
        ),
    }
}

pub fn purge_preview_header(
    roots: &[String],
    count: usize,
    days: u32,
    total_size: &str,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "在 {:?} 扫描到 {} 处静置 ≥{} 天的构建产物（共 {}，加 --apply 执行清理）：",
            roots, count, days, total_size
        ),
        Locale::En => format!(
            "Found {} build {} idle for ≥{} {} in {:?} ({} total; pass --apply to clean):",
            count,
            if count == 1 { "artifact" } else { "artifacts" },
            days,
            if days == 1 { "day" } else { "days" },
            roots,
            total_size
        ),
    }
}

pub fn err_export_too_many_args(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "export 子命令最多接受一个格式参数（brewfile 或 json）",
        "The `export` subcommand accepts at most one format argument (brewfile or json)",
    )
}

pub fn err_export_unsupported_format(fmt: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("不支持的导出格式：{}（仅支持 brewfile 或 json）", fmt),
        Locale::En => format!(
            "Unsupported export format: {} (expected `brewfile` or `json`)",
            fmt
        ),
    }
}

pub fn err_brew_too_many_args(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "brew 子命令参数过多（支持：inventory / doctor / services / info <pkg> / cleanup / autoremove / brewfile）",
        "Too many arguments for `brew` (expected: inventory / doctor / services / info <pkg> / cleanup / autoremove / brewfile)",
    )
}

#[allow(clippy::too_many_arguments)]
pub fn brew_inventory_summary(
    brew_path: &str,
    leaves: usize,
    auto_deps: usize,
    casks: usize,
    autoremove: usize,
    cache_size: &str,
    services: usize,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "Homebrew ({}) · 主动包 {} · 自动依赖 {} · Cask {} · 孤儿依赖 {} · 缓存 {} · 服务 {}",
            brew_path, leaves, auto_deps, casks, autoremove, cache_size, services
        ),
        Locale::En => format!(
            "Homebrew ({}) · Leaves {} · Auto-deps {} · Casks {} · Autoremove {} · Cache {} · Services {}",
            brew_path, leaves, auto_deps, casks, autoremove, cache_size, services
        ),
    }
}

pub fn err_brew_unsupported_sub(sub: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "不支持的 brew 子命令：{}（支持 inventory / doctor / services / info / cleanup / autoremove / brewfile）",
            sub
        ),
        Locale::En => format!(
            "Unsupported brew action: {} (expected inventory / doctor / services / info / cleanup / autoremove / brewfile)",
            sub
        ),
    }
}

pub fn extensions_found_header(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("共检测到 {} 项第三方系统/应用/浏览器扩展：", count),
        Locale::En => format!(
            "Found {} third-party system, app, and browser {}:",
            count,
            if count == 1 {
                "extension"
            } else {
                "extensions"
            }
        ),
    }
}

pub fn err_space_too_many_args(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "space 子命令最多接受一个目录路径参数",
        "The `space` subcommand accepts at most one directory path",
    )
}

pub fn space_header(root_path: &str, total_size: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("空间透视 {} · 总计 {}：", root_path, total_size),
        Locale::En => format!("Space Lens {} · Total {}:", root_path, total_size),
    }
}

pub fn rollbacks_empty(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前无 APFS 更新前快照。",
        "No APFS pre-update snapshots found.",
    )
}

pub fn err_unknown_subcommand(cmd: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("未知子命令：{}（使用 appcycle --help 查看全部命令）", cmd),
        Locale::En => format!(
            "Unknown subcommand: {} (run `appcycle --help` to see all commands)",
            cmd
        ),
    }
}

// ── CLI Runtime (ps / ports) ─────────────────────────────────────────────────

pub fn err_limit_must_be_positive(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选项 --limit 必须大于 0",
        "Option --limit must be greater than 0",
    )
}

#[allow(clippy::too_many_arguments)]
pub fn ps_memory_summary(
    pressure: &str,
    used: &str,
    total: &str,
    app: &str,
    wired: &str,
    compressed: &str,
    swap_used: &str,
    swap_total: &str,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "统一内存压力：{} · 已用 {} / {}（App {} · 联动 {} · 压缩 {}）· Swap {} / {}",
            pressure, used, total, app, wired, compressed, swap_used, swap_total
        ),
        Locale::En => format!(
            "Memory Pressure: {} · Used {} / {} (App {} · Wired {} · Compressed {}) · Swap {} / {}",
            pressure, used, total, app, wired, compressed, swap_used, swap_total
        ),
    }
}

pub fn ps_no_orphans(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前未检测到孤儿残余进程或第三方后台常驻暗桩。",
        "No orphan processes or background daemons detected.",
    )
}

pub fn ps_orphans_header(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("检测到 {} 项孤儿与后台暗桩进程：", count),
        Locale::En => format!(
            "Detected {} orphan and background {}:",
            count,
            if count == 1 { "process" } else { "processes" }
        ),
    }
}

pub fn ps_startup_tag(label: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(" [自启动: {}]", label),
        Locale::En => format!(" [Startup: {}]", label),
    }
}

pub fn ps_families_header(
    shown: usize,
    total_families: usize,
    total_procs: usize,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "活跃应用家族 Top {}（共 {} 款家族 / {} 个进程）：",
            shown, total_families, total_procs
        ),
        Locale::En => format!(
            "Top {} Active App Families ({} families / {} processes):",
            shown, total_families, total_procs
        ),
    }
}

pub fn ps_tag_procs(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("{}进程", count),
        Locale::En => format!("{} procs", count),
    }
}

pub fn ps_tag_rosetta(loc: Locale) -> &'static str {
    pick_for(loc, "Intel转译", "Rosetta")
}

pub fn ps_tag_frozen(loc: Locale) -> &'static str {
    pick_for(loc, "已冻结", "Frozen")
}

pub fn err_ports_too_many_args(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "ports 子命令最多接受一个端口号参数（例如：appcycle ports 3000）",
        "The `ports` subcommand accepts at most one port number (e.g., `appcycle ports 3000`)",
    )
}

pub fn err_invalid_port(raw: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("无效端口号 \"{}\"（有效范围 1..=65535）", raw),
        Locale::En => format!("Invalid port \"{}\" (valid range: 1..=65535)", raw),
    }
}

pub fn err_ports_kill_needs_port(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "安全拦截：使用 --kill 或 --force 释放端口时必须显式指定端口号（例如：appcycle ports 3000 --kill）",
        "Safety check: specify a port number when using --kill or --force (e.g., `appcycle ports 3000 --kill`)",
    )
}

pub fn ports_no_listener(port: u16, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("端口 :{} 当前无监听进程。", port),
        Locale::En => format!("No process is listening on port :{}.", port),
    }
}

pub fn ports_kill_exited(force: bool, loc: Locale) -> String {
    if force {
        pick_for(
            loc,
            "已发送 SIGKILL 并确认进程退出",
            "Sent SIGKILL and confirmed process exit",
        )
        .into()
    } else {
        pick_for(
            loc,
            "已发送 SIGTERM 并确认进程退出",
            "Sent SIGTERM and confirmed process exit",
        )
        .into()
    }
}

pub fn ports_kill_still_running(loc: Locale) -> String {
    pick_for(
        loc,
        "信号已送达但进程尚未退出（可追加 --force 强制释放）",
        "Signal delivered, but process has not exited yet (retry with --force)",
    )
    .into()
}

pub fn ports_released_line(port: u16, proc_name: &str, pid: u32, msg: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "已释放端口 :{} · {} (PID {}) — {}",
            port, proc_name, pid, msg
        ),
        Locale::En => format!(
            "Released port :{} · {} (PID {}) — {}",
            port, proc_name, pid, msg
        ),
    }
}

pub fn ports_release_failed_line(
    port: u16,
    proc_name: &str,
    pid: u32,
    msg: &str,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "释放端口 :{} 未完成 · {} (PID {})：{}",
            port, proc_name, pid, msg
        ),
        Locale::En => format!(
            "Failed to release port :{} · {} (PID {}): {}",
            port, proc_name, pid, msg
        ),
    }
}

pub fn ports_idle(port: u16, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("端口 :{} 当前空闲。", port),
        Locale::En => format!("Port :{} is currently free.", port),
    }
}

pub fn ports_none_detected(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前未检测到用户态本地监听端口。",
        "No local listening ports detected.",
    )
}

pub fn ports_found_header(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("检测到 {} 个本地监听端口：", count),
        Locale::En => format!(
            "Found {} local listening {}:",
            count,
            if count == 1 { "port" } else { "ports" }
        ),
    }
}

pub fn err_ps_actionable_needs_sleep_blockers(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选项 --actionable 仅允许与 --sleep-blockers 搭配使用",
        "Option --actionable can only be used together with --sleep-blockers",
    )
}

pub fn err_ps_sleep_blockers_orphans_conflict(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选项 --sleep-blockers 与 --orphans 不能同时使用",
        "Options --sleep-blockers and --orphans cannot be used together",
    )
}

pub fn err_ports_exposure_conflict(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选项 --exposed 与 --loopback 不能同时使用，请择一指定",
        "Options --exposed and --loopback cannot be used together",
    )
}

pub fn err_ports_release_dev_conflict(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "安全拦截：--release-dev 不能与单端口 <PORT> 或 --kill 同时使用",
        "Safety check: --release-dev cannot be used with a specific <PORT> or --kill",
    )
}

pub fn err_ports_release_dev_needs_yes(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "安全拦截：--release-dev 将批量终止非受保护监听进程。请先运行 `appcycle ports` 预览暴露清单，再追加 --yes 确认执行。",
        "Safety check: --release-dev batch-terminates non-protected listening processes. Preview with `appcycle ports` first, then pass --yes to confirm.",
    )
}

// ── CLI Doctor ────────────────────────────────────────────────────────────────

pub fn err_doctor_unexpected_arg(arg: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("doctor 子命令不接受位置参数：{}", arg),
        Locale::En => format!(
            "The `doctor` subcommand does not accept positional arguments: {}",
            arg
        ),
    }
}

pub fn err_doctor_conflicting_formats(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选项 --json 与 --markdown 不能同时使用，请择一指定",
        "Options --json and --markdown cannot be used together",
    )
}

pub fn doctor_header(score: u8, grade: &str, generated_at: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "AppCycle 全机健康体检 · 评分 {}/100（{}）· {}",
            score, grade, generated_at
        ),
        Locale::En => format!(
            "AppCycle System Doctor · Score {}/100 ({}) · {}",
            score, grade, generated_at
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn doctor_metrics_line_storage(
    avail: &str,
    total: &str,
    free_pct: f32,
    snapshots: usize,
    cleanable: &str,
    loc: Locale,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "  存储: 可用 {} / {} ({:.1}%) · APFS 快照 {} · 可清理 {}",
            avail, total, free_pct, snapshots, cleanable
        ),
        Locale::En => format!(
            "  Storage: {} / {} free ({:.1}%) · APFS snapshots {} · Cleanable {}",
            avail, total, free_pct, snapshots, cleanable
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn doctor_metrics_line_system(
    apps: usize,
    duplicates: usize,
    pressure: &str,
    orphans: usize,
    broken_startup: usize,
    fda_granted: bool,
    loc: Locale,
) -> String {
    let fda = if fda_granted {
        pick_for(loc, "已授权", "Granted")
    } else {
        pick_for(loc, "未授权", "Missing")
    };
    match loc {
        Locale::ZhHans => format!(
            "  系统: 应用 {} · 重复组 {} · 内存压力 {} · 孤儿进程 {} · 失效启动项 {} · FDA {}",
            apps, duplicates, pressure, orphans, broken_startup, fda
        ),
        Locale::En => format!(
            "  System: {} apps · {} duplicate groups · Memory {} · {} orphans · {} broken startup · FDA {}",
            apps, duplicates, pressure, orphans, broken_startup, fda
        ),
    }
}

pub fn doctor_no_findings(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "未发现异常诊断项，整机运行健康。",
        "No diagnostic issues found. Your Mac looks healthy.",
    )
}

pub fn doctor_findings_header(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("诊断发现（共 {} 项）：", count),
        Locale::En => format!(
            "Findings ({} {}):",
            count,
            if count == 1 { "item" } else { "items" }
        ),
    }
}

pub fn doctor_suggested_cmd(cmd: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("      建议执行: {}", cmd),
        Locale::En => format!("      Suggested: {}", cmd),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_text_includes_ps_markdown_in_both_locales() {
        let expected = "appcycle ps [--orphans] [--cpu] [--limit N] [--json] [--markdown]";
        assert!(help_text("0.1.0", Locale::ZhHans).contains(expected));
        assert!(help_text("0.1.0", Locale::En).contains(expected));
    }

    #[test]
    fn help_text_includes_ports_apps_brew_and_sleep_blockers_in_both_locales() {
        for loc in [Locale::ZhHans, Locale::En] {
            let txt = help_text("0.1.0", loc);
            for needle in [
                "--sleep-blockers",
                "--actionable",
                "--exposed",
                "--loopback",
                "--release-dev",
                "appcycle apps inspect",
                "doctor [--strict]",
                "services [--running | --stopped]",
                "info <pkg>",
                "cleanup [--dry-run]",
                "brewfile",
            ] {
                assert!(txt.contains(needle), "missing {needle} for {loc:?}");
            }
        }
    }
}
