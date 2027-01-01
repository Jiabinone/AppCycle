//! 运行时监控、托盘运行时卡片、快捷键与命令面板文案（Ticket 05）。

use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::proc_ffi::MemoryPressure;
use appcycle_core::runtime::OrphanProcessKind;

use crate::runtime_actions::{PortCategoryFilter, RuntimeSubTab};

fn en_plural(n: usize, singular: &'static str, plural: &'static str) -> &'static str {
    if n == 1 { singular } else { plural }
}

// --- 运行监控与家族行 ---

pub(crate) fn tab_description(tab: RuntimeSubTab, loc: Locale) -> &'static str {
    match tab {
        RuntimeSubTab::Families => pick_for(
            loc,
            "按应用查看进程、内存和 CPU 用量",
            "See processes, memory and CPU usage by app.",
        ),
        RuntimeSubTab::Orphans => pick_for(
            loc,
            "排查常驻后台的服务和卸载残留进程",
            "Find background services and processes left after uninstalling.",
        ),
        RuntimeSubTab::Ports => pick_for(
            loc,
            "查看监听端口和占用它们的进程",
            "See which processes are listening on each port.",
        ),
        RuntimeSubTab::SleepBlockers => pick_for(
            loc,
            "查看哪些进程阻止系统休眠或显示器息屏",
            "See which processes keep your Mac or display awake.",
        ),
    }
}

pub fn unresponsive_banner(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "{} 未响应优雅退出请求，可能已无响应或存在未保存对话框，是否强制终止整个进程家族？",
            name
        ),
        Locale::En => format!(
            "{} did not respond to graceful quit. It may be unresponsive or have an unsaved dialog. Force quit the entire process family?",
            name
        ),
    }
}

pub fn memory_pressure_label(loc: Locale, pressure: MemoryPressure) -> &'static str {
    match pressure {
        MemoryPressure::Normal => pick_for(loc, "正常", "Normal"),
        MemoryPressure::Warning => pick_for(loc, "偏高", "Warning"),
        MemoryPressure::Critical => pick_for(loc, "临界", "Critical"),
    }
}

pub fn card_mem_breakdown(loc: Locale, app: &str, wired: &str, compressed: &str) -> [String; 3] {
    match loc {
        Locale::ZhHans => [
            format!("应用 {app}"),
            format!("联动 {wired}"),
            format!("压缩 {compressed}"),
        ],
        Locale::En => [
            format!("App {app}"),
            format!("Wired {wired}"),
            format!("Compressed {compressed}"),
        ],
    }
}

pub fn card_swap_detail(loc: Locale, cached: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已缓存文件 {cached}"),
        Locale::En => format!("Cached files {cached}"),
    }
}

pub fn card_topo_counts(loc: Locale, families: usize, procs: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{} 款家族 · {} 进程", families, procs),
        Locale::En => format!(
            "{} {} · {} {}",
            families,
            en_plural(families, "family", "families"),
            procs,
            en_plural(procs, "proc", "procs"),
        ),
    }
}

pub fn card_topo_sub(
    loc: Locale,
    orphans: usize,
    ports_scanned: bool,
    port_count: usize,
) -> String {
    match loc {
        Locale::ZhHans => {
            if ports_scanned {
                format!("孤儿/暗桩 {} 项 · 监听端口 {} 个", orphans, port_count)
            } else {
                format!("孤儿/暗桩 {} 项 · 端口按需扫描", orphans)
            }
        }
        Locale::En => {
            let orphan_noun = en_plural(orphans, "orphan", "orphans");
            if ports_scanned {
                format!(
                    "{} {} · {} listening {}",
                    orphans,
                    orphan_noun,
                    port_count,
                    en_plural(port_count, "port", "ports")
                )
            } else {
                format!("{} {} · Ports on demand", orphans, orphan_noun)
            }
        }
    }
}

pub fn btn_thaw_all(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("恢复全部冻结 ({})", count),
        Locale::En => format!("Resume All ({})", count),
    }
}

pub fn tab_families(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("应用家族 ({})", count),
        Locale::En => format!("App Families ({})", count),
    }
}

pub fn tab_orphans(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("孤儿与后台暗桩 ({})", count),
        Locale::En => format!("Orphans & Daemons ({})", count),
    }
}

pub fn tab_ports(loc: Locale, show_count: bool, count: usize) -> String {
    if !show_count {
        return pick_for(loc, "本地端口雷达", "Port Inspector").into();
    }
    match loc {
        Locale::ZhHans => format!("本地端口雷达 ({})", count),
        Locale::En => format!("Port Inspector ({})", count),
    }
}

pub fn badge_proc_count(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{} 进程", count),
        Locale::En => format!("{} {}", count, en_plural(count, "proc", "procs")),
    }
}

pub fn lead_pid_line(loc: Locale, pid: u32, detail: Option<&str>) -> String {
    match loc {
        Locale::ZhHans => format!("主 PID {} · {}", pid, detail.unwrap_or("独立命令行进程")),
        Locale::En => format!(
            "Main PID {} · {}",
            pid,
            detail.unwrap_or("Standalone CLI process")
        ),
    }
}

pub fn extra_sub_procs(loc: Locale, extra: usize) -> String {
    match loc {
        Locale::ZhHans => format!("… 另有 {} 个低占用辅助子进程已折叠归并", extra),
        Locale::En => format!(
            "… {} more low-footprint helper {} collapsed",
            extra,
            en_plural(extra, "process", "processes")
        ),
    }
}

// --- 孤儿进程与本地端口雷达 ---

pub fn orphans_banner(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "交叉比对运行进程 × 已安装应用 × launchd 自启动项：识别主软件未打开仍常驻后台或卸载后遗留的暗桩进程，支持一键终止并跳转禁用自启",
        "Cross-references running processes, installed apps, and launchd items to spot background daemons or uninstalled residuals—end them and disable auto-launch in one click.",
    )
}

pub fn orphans_empty_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前未检测到孤儿残余进程或异常后台暗桩",
        "No orphan residuals or stray background daemons detected",
    )
}

pub fn orphans_empty_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "所有活跃后台组件均与当前正在运行的主应用正常对应",
        "All active background components belong to currently running apps",
    )
}

pub fn orphan_kind_label(loc: Locale, kind: OrphanProcessKind) -> &'static str {
    match kind {
        OrphanProcessKind::UninstalledResidual => {
            pick_for(loc, "疑似卸载残留", "Uninstalled Residual")
        }
        OrphanProcessKind::BackgroundAgent => pick_for(loc, "后台常驻暗桩", "Background Daemon"),
    }
}

pub fn badge_startup(loc: Locale, label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("自启动：{}", label),
        Locale::En => format!("Startup: {}", label),
    }
}

pub fn btn_reveal(loc: Locale) -> &'static str {
    pick_for(loc, "定位", "Reveal")
}

pub fn btn_kill_and_startup(loc: Locale) -> &'static str {
    pick_for(loc, "终止并管自启 →", "End & Startup →")
}

pub fn btn_check_orphan_residuals(loc: Locale) -> &'static str {
    pick_for(loc, "查孤儿残留 →", "Residuals →")
}

pub fn btn_end_proc(loc: Locale) -> &'static str {
    pick_for(loc, "结束", "End")
}

pub fn btn_force_kill_short(loc: Locale, armed: bool) -> &'static str {
    if armed {
        pick_for(loc, "确认?", "Confirm?")
    } else {
        pick_for(loc, "强杀", "Kill")
    }
}

pub fn port_chip_label(loc: Locale, cat: PortCategoryFilter) -> &'static str {
    match cat {
        PortCategoryFilter::All => pick_for(loc, "全部端口", "All Ports"),
        PortCategoryFilter::WebFrontend => {
            pick_for(loc, "Web 前端 (3000/5173/8080)", "Web (3000/5173/8080)")
        }
        PortCategoryFilter::BackendApi => {
            pick_for(loc, "后端服务 (4000-9090)", "Backend (4000-9090)")
        }
        PortCategoryFilter::DatabaseCache => pick_for(loc, "数据库与缓存", "DB & Cache"),
    }
}

pub fn ports_hint(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "支持按 ⌘K 输入 :3000 全局秒查杀",
        "Press ⌘K and type :3000 to inspect or release",
    )
}

pub fn ports_empty(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前筛选条件下没有检测到监听中的本地端口",
        "No listening local ports match the current filter",
    )
}

pub fn badge_host(loc: Locale, host: &str) -> String {
    match loc {
        Locale::ZhHans => format!("宿主：{}", host),
        Locale::En => format!("Host: {}", host),
    }
}

pub fn port_cwd_line(loc: Locale, cwd: &str) -> String {
    match loc {
        Locale::ZhHans => format!("工作目录：{}", cwd),
        Locale::En => format!("CWD: {}", cwd),
    }
}

pub fn toast_copied_endpoint(loc: Locale, endpoint: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已复制 {}", endpoint),
        Locale::En => format!("Copied {}", endpoint),
    }
}

pub fn btn_copy_addr(loc: Locale) -> &'static str {
    pick_for(loc, "复制地址", "Copy")
}

pub fn btn_open_dir(loc: Locale) -> &'static str {
    pick_for(loc, "目录", "Folder")
}

pub fn btn_release_port(loc: Locale) -> &'static str {
    pick_for(loc, "释放端口", "Release")
}

// --- 托盘运行时卡片 ---

pub fn tray_pressure_badge(loc: Locale, pressure: MemoryPressure) -> String {
    let lbl = memory_pressure_label(loc, pressure);
    match loc {
        Locale::ZhHans => format!("压力{}", lbl),
        Locale::En => format!("Pressure: {}", lbl),
    }
}

pub fn tray_swap_summary(loc: Locale, compressed: &str, swap: &str) -> String {
    match loc {
        Locale::ZhHans => format!("压缩 {} · Swap {}", compressed, swap),
        Locale::En => format!("Compressed {} · Swap {}", compressed, swap),
    }
}

pub fn tray_app_summary(loc: Locale, app: &str, compressed: &str) -> String {
    match loc {
        Locale::ZhHans => format!("App {} · 压缩 {}", app, compressed),
        Locale::En => format!("App {} · Compressed {}", app, compressed),
    }
}

// --- 运行态操作反馈与历史记录 ---

pub fn hist_relaunch_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("重启释放 {}", name),
        Locale::En => format!("Relaunched {}", name),
    }
}

pub fn hist_relaunch_detail(loc: Locale, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("重启前物理内存足迹 {}", size),
        Locale::En => format!("Memory footprint before relaunch: {}", size),
    }
}

pub fn toast_relaunched(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已重启 {} 以回收膨胀内存", name),
        Locale::En => format!("Relaunched {} to reclaim memory", name),
    }
}

pub fn toast_quit_requested(loc: Locale, name: &str, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已请求退出 {}（预计释放 {}）", name, size),
        Locale::En => format!("Requested {} to quit (~{} to reclaim)", name, size),
    }
}

pub fn toast_action_err(loc: Locale, name: &str, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{}：{}", name, err),
        Locale::En => format!("{}: {}", name, err),
    }
}

pub fn hist_force_kill_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("强制终止 {}", name),
        Locale::En => format!("Force quit {}", name),
    }
}

pub fn hist_force_kill_detail(loc: Locale, cnt: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("终止 {cnt} 个进程，进程家族原占用内存 {size}"),
        Locale::En => format!(
            "Terminated {} {} · Process family used {size} of memory",
            cnt,
            en_plural(cnt, "process", "processes")
        ),
    }
}

pub fn toast_force_killed(loc: Locale, name: &str, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已强制终止 {}（{} 个进程）", name, cnt),
        Locale::En => format!(
            "Force quit {} ({} {})",
            name,
            cnt,
            en_plural(cnt, "process", "processes")
        ),
    }
}

pub fn toast_thawed(loc: Locale, name: &str, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已恢复 {} 运行（{} 个进程）", name, cnt),
        Locale::En => format!(
            "Resumed {} ({} {})",
            name,
            cnt,
            en_plural(cnt, "process", "processes")
        ),
    }
}

pub fn toast_frozen(loc: Locale, name: &str, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "已冻结 {}（{} 个进程，退出 AppCycle 时会自动恢复）",
            name, cnt
        ),
        Locale::En => format!(
            "Frozen {} ({} {}; auto-resumes when AppCycle quits)",
            name,
            cnt,
            en_plural(cnt, "process", "processes")
        ),
    }
}

pub fn toast_thawed_all(loc: Locale, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已恢复全部 {} 个冻结进程", cnt),
        Locale::En => format!(
            "Resumed all {} frozen {}",
            cnt,
            en_plural(cnt, "process", "processes")
        ),
    }
}

pub fn hist_release_port_title(loc: Locale, port: u16) -> String {
    match loc {
        Locale::ZhHans => format!("释放本地端口 :{}", port),
        Locale::En => format!("Released local port :{}", port),
    }
}

pub fn hist_term_proc_detail(loc: Locale, proc_name: &str, pid: u32) -> String {
    match loc {
        Locale::ZhHans => format!("终止进程 {} (PID {})", proc_name, pid),
        Locale::En => format!("Terminated {} (PID {})", proc_name, pid),
    }
}

pub fn toast_released_port(loc: Locale, port: u16, proc_name: &str, pid: u32) -> String {
    match loc {
        Locale::ZhHans => format!("已释放端口 :{}（终止 {} · PID {}）", port, proc_name, pid),
        Locale::En => format!(
            "Released port :{} (ended {} · PID {})",
            port, proc_name, pid
        ),
    }
}

pub fn toast_killed_goto_startup(loc: Locale, proc_name: &str, label: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "已终止 {}，请在自启动列表中禁用「{}」防止自动复活",
            proc_name, label
        ),
        Locale::En => format!(
            "Terminated {}. Disable \"{}\" in Startup to prevent relaunch.",
            proc_name, label
        ),
    }
}

pub fn toast_terminated_proc(loc: Locale, proc_name: &str, pid: u32) -> String {
    match loc {
        Locale::ZhHans => format!("已终止进程 {} (PID {})", proc_name, pid),
        Locale::En => format!("Terminated {} (PID {})", proc_name, pid),
    }
}

pub fn toast_quit_sent(loc: Locale, app_name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已发送退出指令：{}", app_name),
        Locale::En => format!("Sent quit command to {}", app_name),
    }
}

// --- 快捷键速查与命令面板 ---

pub fn shortcut_row_labels(loc: Locale) -> [&'static str; 17] {
    [
        pick_for(loc, "聚焦并全选搜索框", "Focus & select search"),
        pick_for(loc, "重新扫描本机应用", "Rescan installed apps"),
        pick_for(loc, "打开设置页面", "Open Settings"),
        pick_for(
            loc,
            "关闭窗口（保留托盘）",
            "Close window (keep in menu bar)",
        ),
        pick_for(loc, "完全退出 AppCycle", "Quit AppCycle"),
        pick_for(loc, "打开命令面板", "Open Command Palette"),
        pick_for(loc, "呼出 / 关闭快捷键速查", "Toggle Keyboard Shortcuts"),
        pick_for(loc, "切换 全部应用", "Go to Apps"),
        pick_for(loc, "切换 发现软件", "Go to Discover"),
        pick_for(loc, "切换 软件更新", "Go to Updates"),
        pick_for(loc, "切换 深度清理", "Go to Cleanup"),
        pick_for(loc, "切换 自启动项", "Go to Startup"),
        pick_for(loc, "切换 运行监控", "Go to Runtime"),
        pick_for(loc, "切换 操作记录", "Go to History"),
        pick_for(loc, "应用列表上下切换", "Navigate app list"),
        pick_for(loc, "关闭弹窗 / 清空搜索", "Close modal / Clear search"),
        pick_for(
            loc,
            "搜索框全选 / 复制 / 剪切 / 粘贴",
            "Select all / Copy / Cut / Paste",
        ),
    ]
}

pub fn palette_release_port_title(loc: Locale, port: u16, proc_name: &str, pid: u32) -> String {
    match loc {
        Locale::ZhHans => format!("释放端口 :{} · {} (PID {})", port, proc_name, pid),
        Locale::En => format!("Release port :{} · {} (PID {})", port, proc_name, pid),
    }
}

pub fn palette_inspect_port_title(loc: Locale, port: u16, proc_name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("在端口雷达中查看 :{} ({})", port, proc_name),
        Locale::En => format!("Inspect :{} ({}) in Port Inspector", port, proc_name),
    }
}

pub fn palette_inspect_port_sub(loc: Locale, port: u16) -> String {
    match loc {
        Locale::ZhHans => format!("打开运行监控 -> 本地端口雷达并筛选 :{}", port),
        Locale::En => format!("Open Runtime -> Port Inspector filtered to :{}", port),
    }
}

pub fn palette_port_idle_title(loc: Locale, p_digits: &str) -> String {
    match loc {
        Locale::ZhHans => format!("端口 :{} 当前无监听进程", p_digits),
        Locale::En => format!("No process listening on :{}", p_digits),
    }
}

/// 命令面板内置命令的中英双语文案与跨语言检索关键词定义。
pub struct GlobalCmdText {
    pub zh_title: &'static str,
    pub en_title: &'static str,
    pub zh_sub: &'static str,
    pub en_sub: &'static str,
    pub zh_tag: &'static str,
    pub en_tag: &'static str,
    pub keywords: &'static str,
}

pub const fn cmd(
    zh_title: &'static str,
    en_title: &'static str,
    zh_sub: &'static str,
    en_sub: &'static str,
    zh_tag: &'static str,
    en_tag: &'static str,
    keywords: &'static str,
) -> GlobalCmdText {
    GlobalCmdText {
        zh_title,
        en_title,
        zh_sub,
        en_sub,
        zh_tag,
        en_tag,
        keywords,
    }
}

impl GlobalCmdText {
    pub fn title(&self, loc: Locale) -> &'static str {
        pick_for(loc, self.zh_title, self.en_title)
    }

    pub fn subtitle(&self, loc: Locale) -> &'static str {
        pick_for(loc, self.zh_sub, self.en_sub)
    }

    pub fn tag(&self, loc: Locale) -> &'static str {
        pick_for(loc, self.zh_tag, self.en_tag)
    }

    pub fn matches_query(&self, q_lower: &str) -> bool {
        if q_lower.is_empty() {
            return true;
        }
        self.zh_title.to_lowercase().contains(q_lower)
            || self.en_title.to_lowercase().contains(q_lower)
            || self.zh_sub.to_lowercase().contains(q_lower)
            || self.en_sub.to_lowercase().contains(q_lower)
            || self.keywords.contains(q_lower)
    }
}

pub const GLOBAL_CMD_TEXTS: [GlobalCmdText; 20] = [
    cmd(
        "重新扫描本机应用",
        "Rescan Installed Apps",
        "刷新应用列表、更新与清理建议",
        "Refresh apps, updates, and cleanup recommendations",
        "动作",
        "Action",
        "rescan refresh scan reload 扫描 刷新 重扫",
    ),
    cmd(
        "前往 发现软件",
        "Go to Discover",
        "多源搜索并安装 Cask / CLI / GitHub / 自定义软件",
        "Search and install from Cask, CLI, GitHub, and custom sources",
        "导航",
        "Nav",
        "discover install search cask formula github 发现 安装 商店",
    ),
    cmd(
        "前往 软件更新",
        "Go to Updates",
        "查看 Homebrew / App Store / Sparkle 更新",
        "Check Homebrew, App Store, and Sparkle updates",
        "导航",
        "Nav",
        "update updates upgrade brew mas sparkle 更新 升级",
    ),
    cmd(
        "前往 深度清理",
        "Go to Cleanup",
        "扫描缓存、孤儿残留与安装包",
        "Scan caches, orphan residuals, and installers",
        "导航",
        "Nav",
        "cleanup clean junk cache orphan trash 清理 深度清理 缓存 垃圾",
    ),
    cmd(
        "前往 自启动项",
        "Go to Startup",
        "管理 LaunchAgents 与系统 Daemon",
        "Manage LaunchAgents and system daemons",
        "导航",
        "Nav",
        "startup launchd login daemon agent 自启 自启动 开机",
    ),
    cmd(
        "前往 运行监控",
        "Go to Runtime",
        "实时查看统一内存压力、应用家族进程总账与冻结治理",
        "Monitor memory pressure, app process families, and freeze controls",
        "导航",
        "Nav",
        "runtime monitor memory ram cpu process freeze 运行 监控 内存 进程",
    ),
    cmd(
        "本地端口雷达 (Port Inspector)",
        "Port Inspector",
        "零 lsof 秒查并释放 :3000 / :5173 / :8080 等占用端口",
        "Inspect and release local listening ports like :3000, :5173, :8080",
        "端口",
        "Port",
        "port ports inspector socket listen lsof kill 端口 雷达 占用",
    ),
    cmd(
        "孤儿与后台暗桩进程排查",
        "Orphan & Background Daemons",
        "揪出已卸载残余进程与主软件未打开的常驻后台守护",
        "Spot uninstalled residual processes and stray background helpers",
        "监控",
        "Monitor",
        "orphan daemon background helper residual 孤儿 暗桩 后台 残留",
    ),
    cmd(
        "打开 菜单栏快捷状态面板 (Popover)",
        "Open Menu Bar Quick Panel",
        "在菜单栏下方弹出统一内存、空间与待更新快捷浮窗",
        "Show the menu bar popover for memory, storage, and updates",
        "托盘",
        "Tray",
        "tray popover menubar status panel 托盘 菜单栏 浮窗",
    ),
    cmd(
        "前往 操作记录",
        "Go to History",
        "查看清理、卸载与配置变更历史",
        "View cleanup, uninstall, and configuration history",
        "导航",
        "Nav",
        "history audit log record 历史 操作记录",
    ),
    cmd(
        "前往 设置",
        "Go to Settings",
        "调整常驻托盘、安全策略与快捷键",
        "Configure menu bar, safety policies, language, and shortcuts",
        "导航",
        "Nav",
        "settings preferences config language options 设置 偏好 配置 语言",
    ),
    cmd(
        "切换 深色 / 浅色主题",
        "Toggle Dark / Light Theme",
        "立即切换界面外观模式",
        "Switch between Dark and Light appearance immediately",
        "外观",
        "Theme",
        "theme dark light appearance mode 主题 深色 浅色 外观",
    ),
    cmd(
        "换机迁移 · Brewfile 导入与导出",
        "Mac Migration · Brewfile Export & Import",
        "导出当前软件栈 Brewfile 或导入差异安装",
        "Export your current stack to a Brewfile or import missing apps",
        "迁移",
        "Migrate",
        "migration migrate brewfile export import backup 迁移 换机 导出 导入",
    ),
    cmd(
        "打开 Homebrew 深度控制台",
        "Open Homebrew Hub",
        "查看 leaves 主动包、孤儿依赖 autoremove 与服务启停",
        "Manage Homebrew leaves, orphan autoremove, and services",
        "Brew",
        "Brew",
        "brew homebrew hub leaves autoremove services 控制台",
    ),
    cmd(
        "项目构建产物清理 (Project Purge)",
        "Project Purge",
        "扫描 node_modules / target / .venv / Pods 释放数十 GB",
        "Scan node_modules, target, .venv, and Pods to reclaim gigabytes",
        "清理",
        "Clean",
        "purge project build node_modules target venv pods cleanup 清理 构建",
    ),
    cmd(
        "空间透视 (Space Lens)",
        "Space Lens",
        "图形化 Treemap 钻取目录真实物理磁盘占用",
        "Visual treemap to drill down into real disk usage",
        "空间",
        "Space",
        "space lens disk storage treemap usage 空间 磁盘 透视",
    ),
    cmd(
        "系统扩展与浏览器插件管理",
        "System Extensions & Browser Add-ons",
        "查看 systemextensions / pluginkit / 浏览器扩展",
        "Inspect systemextensions, pluginkit, and browser extensions",
        "扩展",
        "Ext",
        "extensions plugins browser pluginkit systemextensions 扩展 插件",
    ),
    cmd(
        "默认打开方式管理",
        "Default Apps",
        "一键切换浏览器、Markdown、JSON 与 PDF 默认应用",
        "Switch default apps for browser, Markdown, JSON, and PDF",
        "系统",
        "System",
        "default apps handler browser markdown pdf 默认 打开方式",
    ),
    cmd(
        "展开 / 收起实时控制台日志 (Console)",
        "Toggle Live Console",
        "查看 brew 升级、迁移与工具链原始终端输出",
        "View raw terminal output for brew upgrades, migrations, and tools",
        "日志",
        "Log",
        "console log terminal output 控制台 日志 终端",
    ),
    cmd(
        "打开 快捷键速查",
        "Open Keyboard Shortcuts",
        "查看所有应用内效率快捷键",
        "View all in-app keyboard shortcuts",
        "帮助",
        "Help",
        "shortcuts hotkeys keybindings help 快捷键 帮助",
    ),
];
