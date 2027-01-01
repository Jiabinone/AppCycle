//! 启动项、BTM、扩展、默认应用、历史记录与确认弹窗文案（Ticket 04）。

pub mod audit;

use appcycle_core::format_size;

use crate::i18n::{Locale, cleanup, large_files, pick_for};
use crate::views::roadmap_state::PendingRoadmapConfirm;

fn plural_en(count: usize, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

// ── Shared Buttons & Badges ──

pub fn btn_cancel(loc: Locale) -> &'static str {
    pick_for(loc, "取消", "Cancel")
}

pub fn btn_app(loc: Locale) -> &'static str {
    pick_for(loc, "应用", "App")
}

pub fn btn_remove(loc: Locale) -> &'static str {
    pick_for(loc, "移除", "Remove")
}

pub fn btn_system_settings(loc: Locale) -> &'static str {
    pick_for(loc, "系统设置", "System Settings")
}

pub fn btn_locate_host_app(loc: Locale) -> &'static str {
    pick_for(loc, "定位宿主应用", "Host App")
}

pub fn group_toggle_label(loc: Locale, grouped: bool) -> &'static str {
    if grouped {
        pick_for(loc, "按宿主分组", "By Host")
    } else {
        pick_for(loc, "平铺列表", "Flat List")
    }
}

pub fn item_count_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 项"),
        Locale::En => format!("{count} {}", plural_en(count, "item", "items")),
    }
}

pub fn admin_btn_lock(loc: Locale) -> &'static str {
    pick_for(loc, "立即锁定", "Lock Now")
}

pub fn admin_toast_locked(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已立即锁定并销毁临时管理员会话",
        "Locked and cleared temporary admin session",
    )
}

// ── Startup Page ──

pub fn page_title(loc: Locale) -> &'static str {
    pick_for(loc, "自启动与后台驻留项", "Startup & Background Items")
}

pub fn page_subtitle_alt(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "统一管理 launchd 自启动、macOS BTM 后台许可、Homebrew 服务与系统/浏览器扩展",
        "Manage launchd items, macOS BTM background permissions, Homebrew services, and extensions",
    )
}

pub fn page_subtitle_launchd(
    loc: Locale,
    total: usize,
    enabled: usize,
    running: usize,
    missing: usize,
) -> String {
    match loc {
        Locale::ZhHans if missing > 0 => {
            format!(
                "共 {total} 项配置 · {enabled} 项启用 · {running} 项运行中 · {missing} 项目标已失效"
            )
        }
        Locale::ZhHans => format!("共 {total} 项配置 · {enabled} 项启用 · {running} 项运行中"),
        Locale::En if missing > 0 => {
            format!("{total} total · {enabled} enabled · {running} running · {missing} broken")
        }
        Locale::En => format!("{total} total · {enabled} enabled · {running} running"),
    }
}

pub fn toast_refreshed_startup(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已刷新 {count} 项自启动配置"),
        Locale::En => format!(
            "Refreshed {count} startup {}",
            plural_en(count, "item", "items")
        ),
    }
}

pub fn startup_filter_label(loc: Locale, idx: usize, count: usize) -> String {
    match (loc, idx) {
        (Locale::ZhHans, 0) => format!("全部 {count}"),
        (Locale::ZhHans, 1) => format!("已启用 {count}"),
        (Locale::ZhHans, 2) => format!("已禁用 {count}"),
        (Locale::ZhHans, 3) => format!("运行中 {count}"),
        (Locale::ZhHans, 4) => format!("用户 Agent {count}"),
        (Locale::ZhHans, 5) => format!("系统 Daemon {count}"),
        (Locale::ZhHans, _) => format!("异常失效 {count}"),
        (Locale::En, 0) => format!("All {count}"),
        (Locale::En, 1) => format!("Enabled {count}"),
        (Locale::En, 2) => format!("Disabled {count}"),
        (Locale::En, 3) => format!("Running {count}"),
        (Locale::En, 4) => format!("User Agent {count}"),
        (Locale::En, 5) => format!("System Daemon {count}"),
        (Locale::En, _) => format!("Broken {count}"),
    }
}

pub fn startup_empty(loc: Locale, total_empty: bool) -> &'static str {
    if total_empty {
        pick_for(
            loc,
            "未发现第三方 LaunchAgents 或 LaunchDaemons 配置",
            "No third-party LaunchAgents or LaunchDaemons found",
        )
    } else {
        pick_for(
            loc,
            "当前筛选条件下没有匹配的自启动项",
            "No startup items match the current filter",
        )
    }
}

pub fn badge_running_pid(loc: Locale, pid: u32) -> String {
    match loc {
        Locale::ZhHans => format!("运行中 · PID {pid}"),
        Locale::En => format!("Running · PID {pid}"),
    }
}

pub fn startup_toggle_history_title(loc: Locale, enable: bool, label: &str) -> String {
    match (loc, enable) {
        (Locale::ZhHans, true) => format!("启用自启动项 {label}"),
        (Locale::ZhHans, false) => format!("禁用自启动项 {label}"),
        (Locale::En, true) => format!("Enabled startup item {label}"),
        (Locale::En, false) => format!("Disabled startup item {label}"),
    }
}

pub fn startup_toggle_history_detail(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已更新 {path}"),
        Locale::En => format!("Updated {path}"),
    }
}

pub fn startup_toggle_toast(loc: Locale, enable: bool, label: &str) -> String {
    match (loc, enable) {
        (Locale::ZhHans, true) => format!("已启用 {label}"),
        (Locale::ZhHans, false) => format!("已禁用 {label}"),
        (Locale::En, true) => format!("Enabled {label}"),
        (Locale::En, false) => format!("Disabled {label}"),
    }
}

pub fn startup_delete_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("移除自启动项「{name}」？"),
        Locale::En => format!("Remove startup item \"{name}\"?"),
    }
}

pub fn startup_delete_desc(loc: Locale, is_system: bool, use_trash: bool) -> &'static str {
    if is_system {
        pick_for(
            loc,
            "将请求管理员授权，先执行 launchctl unload，再删除系统级 plist 配置文件。",
            "Requires administrator approval to unload via launchctl and remove the system plist file.",
        )
    } else if use_trash {
        pick_for(
            loc,
            "将先执行 launchctl unload 停止服务，再将该 plist 移入废纸篓，需要时可从废纸篓还原。",
            "Will stop the service via launchctl unload and move the plist to Trash so you can restore it later.",
        )
    } else {
        pick_for(
            loc,
            "当前已关闭「默认移入废纸篓」：将先停止服务，再永久删除该 plist，无法从废纸篓恢复。",
            "Move to Trash is disabled: will stop the service and permanently delete this plist file. This cannot be undone.",
        )
    }
}

pub fn startup_delete_btn(loc: Locale, is_system: bool, use_trash: bool) -> &'static str {
    if is_system {
        pick_for(loc, "授权并移除", "Authorize & Remove")
    } else if use_trash {
        pick_for(loc, "移入废纸篓", "Move to Trash")
    } else {
        pick_for(loc, "永久删除", "Delete Permanently")
    }
}

pub fn startup_delete_history_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("移除自启动项 {name}"),
        Locale::En => format!("Removed startup item {name}"),
    }
}

pub fn startup_delete_history_detail(loc: Locale, permanent: bool, path: &str) -> String {
    match (loc, permanent) {
        (Locale::ZhHans, true) => format!("已永久删除 · {path}"),
        (Locale::ZhHans, false) => format!("已移入废纸篓 · {path}"),
        (Locale::En, true) => format!("Permanently deleted · {path}"),
        (Locale::En, false) => format!("Moved to Trash · {path}"),
    }
}

pub fn startup_delete_toast(loc: Locale, permanent: bool, name: &str) -> String {
    match (loc, permanent) {
        (Locale::ZhHans, true) => format!("已永久删除 {name}"),
        (Locale::ZhHans, false) => format!("已移入废纸篓 {name}"),
        (Locale::En, true) => format!("Permanently deleted {name}"),
        (Locale::En, false) => format!("Moved {name} to Trash"),
    }
}

// ── BTM View & Actions ──

pub fn btm_status_badge(loc: Locale, is_zombie: bool, is_enabled: bool) -> &'static str {
    if is_zombie {
        pick_for(loc, "BTM 僵尸项（文件已失）", "Zombie (Missing File)")
    } else if is_enabled {
        pick_for(loc, "已允许后台", "Allowed")
    } else {
        pick_for(loc, "未启用", "Disabled")
    }
}

pub fn btm_search_status_tokens(is_enabled: bool) -> &'static str {
    if is_enabled {
        "已允许后台 allowed enabled"
    } else {
        "未启用 disabled"
    }
}

pub fn btm_guide_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "BTM 数据库由 macOS 系统保护。通过 AppCycle 的 5 分钟会话级临时管理员授权读取后，5 分钟内反复刷新 BTM、管理 launchd 自启动项、清理残留插件均免重复输密码。",
        "The BTM database is protected by macOS. Unlock a 5-minute temporary admin session to read BTM, manage launchd items, and clean residual plugins without repeated password prompts.",
    )
}

pub fn btm_guide_btn_scan(loc: Locale, unlocked: bool) -> &'static str {
    if unlocked {
        pick_for(loc, "读取 BTM 数据库（免密码）", "Read BTM Database")
    } else {
        pick_for(
            loc,
            "解锁 5 分钟会话并读取 BTM",
            "Unlock 5-Min Session & Read BTM",
        )
    }
}

pub fn btm_filter_label(loc: Locale, idx: usize, count: usize) -> String {
    match (loc, idx) {
        (Locale::ZhHans, 0) => format!("全部 ({count})"),
        (Locale::ZhHans, 1) => format!("已允许后台 ({count})"),
        (Locale::ZhHans, 2) => format!("未启用 ({count})"),
        (Locale::ZhHans, _) => format!("僵尸残留 ({count})"),
        (Locale::En, 0) => format!("All ({count})"),
        (Locale::En, 1) => format!("Allowed ({count})"),
        (Locale::En, 2) => format!("Disabled ({count})"),
        (Locale::En, _) => format!("Zombies ({count})"),
    }
}

pub fn btm_empty(loc: Locale, loading: bool, has_query: bool) -> &'static str {
    if loading {
        pick_for(
            loc,
            "正在通过 5 分钟会话通道解析 sfltool dumpbtm…",
            "Parsing sfltool dumpbtm via 5-minute admin session…",
        )
    } else if has_query {
        pick_for(
            loc,
            "未找到匹配当前搜索关键词的 BTM 后台项。",
            "No BTM background items match your search.",
        )
    } else {
        pick_for(
            loc,
            "当前筛选条件下无 BTM 后台许可记录。",
            "No BTM background permission records match the current filter.",
        )
    }
}

pub fn btm_group_allowed_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 项已允许"),
        Locale::En => format!("{count} allowed"),
    }
}

pub fn btm_group_zombie_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 项僵尸"),
        Locale::En => format!("{count} {}", plural_en(count, "zombie", "zombies")),
    }
}

pub fn btm_toast_toggled(loc: Locale, enable: bool, label: &str, synced: bool) -> String {
    match (loc, enable, synced) {
        (Locale::ZhHans, true, true) => format!("已启用 {label}"),
        (Locale::ZhHans, false, true) => format!("已禁用 {label}"),
        (Locale::ZhHans, true, false) => {
            format!("已启用 {label}（点「刷新 BTM」可同步最新系统库）")
        }
        (Locale::ZhHans, false, false) => {
            format!("已禁用 {label}（点「刷新 BTM」可同步最新系统库）")
        }
        (Locale::En, true, true) => format!("Enabled {label}"),
        (Locale::En, false, true) => format!("Disabled {label}"),
        (Locale::En, true, false) => format!("Enabled {label} (click Refresh BTM to sync)"),
        (Locale::En, false, false) => format!("Disabled {label} (click Refresh BTM to sync)"),
    }
}

pub fn btm_history_toggle_title(loc: Locale, enable: bool, label: &str) -> String {
    match (loc, enable) {
        (Locale::ZhHans, true) => format!("BTM 联动启用 {label}"),
        (Locale::ZhHans, false) => format!("BTM 联动禁用 {label}"),
        (Locale::En, true) => format!("BTM: Enabled {label}"),
        (Locale::En, false) => format!("BTM: Disabled {label}"),
    }
}

pub fn btm_history_toggle_detail(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已同步更新 launchd 配置 {path}"),
        Locale::En => format!("Updated launchd config {path}"),
    }
}

pub fn btm_toast_removed(loc: Locale, name: &str, synced: bool) -> String {
    match (loc, synced) {
        (Locale::ZhHans, true) => format!("已移除 {name} 的后台配置"),
        (Locale::ZhHans, false) => {
            format!("已移除 {name} 的后台配置（点「刷新 BTM」可同步最新系统库）")
        }
        (Locale::En, true) => format!("Removed background config for {name}"),
        (Locale::En, false) => {
            format!("Removed background config for {name} (click Refresh BTM to sync)")
        }
    }
}

pub fn btm_history_remove_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("BTM 联动移除 {name}"),
        Locale::En => format!("BTM: Removed {name}"),
    }
}

pub fn btm_history_remove_detail(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已移除关联 launchd 配置 {path}"),
        Locale::En => format!("Removed linked launchd config {path}"),
    }
}

pub fn btm_toast_reset_rescan_err(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("BTM 已重置，但重扫失败（{err}），请稍后点「刷新 BTM」"),
        Locale::En => {
            format!("BTM reset succeeded, but rescan failed ({err}). Click Refresh BTM later.")
        }
    }
}

// ── Extensions ──

pub fn ext_badge_host(loc: Locale, host: &str) -> String {
    match loc {
        Locale::ZhHans => format!("宿主：{host}"),
        Locale::En => format!("Host: {host}"),
    }
}

pub fn ext_filter_label(loc: Locale, idx: usize, count: usize) -> String {
    match (loc, idx) {
        (Locale::ZhHans, 0) => format!("全部 ({count})"),
        (Locale::ZhHans, 1) => format!("系统扩展 ({count})"),
        (Locale::ZhHans, 2) => format!("App 插件 ({count})"),
        (Locale::ZhHans, 3) => format!("浏览器扩展 ({count})"),
        (Locale::ZhHans, 4) => format!("输入法 ({count})"),
        (Locale::ZhHans, _) => format!("QuickLook / 聚焦 ({count})"),
        (Locale::En, 0) => format!("All ({count})"),
        (Locale::En, 1) => format!("System Ext ({count})"),
        (Locale::En, 2) => format!("App Plugins ({count})"),
        (Locale::En, 3) => format!("Browser ({count})"),
        (Locale::En, 4) => format!("Input Methods ({count})"),
        (Locale::En, _) => format!("QuickLook / Spotlight ({count})"),
    }
}

pub fn ext_empty(loc: Locale, loading: bool, has_query: bool) -> &'static str {
    if loading {
        pick_for(
            loc,
            "正在扫描系统扩展、pluginkit 插件与浏览器扩展…",
            "Scanning system extensions, pluginkit plugins, and browser extensions…",
        )
    } else if has_query {
        pick_for(
            loc,
            "未找到匹配当前搜索关键词的扩展或插件。",
            "No extensions or plugins match your search.",
        )
    } else {
        pick_for(
            loc,
            "当前分类下未检测到第三方扩展。",
            "No third-party extensions detected in this category.",
        )
    }
}

pub fn ext_admin_banner(loc: Locale, mins: u64, rem_s: u64) -> String {
    match loc {
        Locale::ZhHans => format!(
            "会话级管理员授权已解锁（剩余 {mins}:{rem_s:02}）· 期间移除系统级残留插件与自启动项均免重复输密码"
        ),
        Locale::En => format!(
            "Admin session unlocked ({mins}:{rem_s:02} left) · Remove system plugins & startup items without re-entering password"
        ),
    }
}

// ── Roadmap Batch Bar & Confirm Modal ──

pub fn startup_admin_banner(loc: Locale, mins: u64, rem_s: u64) -> String {
    match loc {
        Locale::ZhHans => format!(
            "会话级管理员授权已解锁（剩余 {mins}:{rem_s:02}）· 期间单个或批量操作 LaunchDaemon 均免重复输密码，退出自动销毁"
        ),
        Locale::En => format!(
            "Admin session unlocked ({mins}:{rem_s:02} left) · Manage LaunchDaemons without re-entering password; auto-locks on quit"
        ),
    }
}

pub fn batch_bar_summary(
    loc: Locale,
    sel_count: usize,
    sys_count: usize,
    missing_count: usize,
    admin_unlocked: bool,
) -> String {
    match loc {
        Locale::ZhHans if sel_count > 0 && sys_count > 0 && admin_unlocked => format!(
            "已选 {sel_count} 项（含 {sys_count} 项系统 Daemon · 已在 5 分钟授权会话内，免密直接执行）"
        ),
        Locale::ZhHans if sel_count > 0 && sys_count > 0 => format!(
            "已选 {sel_count} 项（含 {sys_count} 项系统 Daemon · 批量移除仅需输入 1 次管理员密码）"
        ),
        Locale::ZhHans if sel_count > 0 => {
            format!("已选 {sel_count} 项用户级 Agent（免密码直接移除）")
        }
        Locale::ZhHans => format!("可移除 {missing_count} 项失效配置"),
        Locale::En if sel_count > 0 && sys_count > 0 && admin_unlocked => format!(
            "{sel_count} selected ({sys_count} system {} · active 5-min session, no password needed)",
            plural_en(sys_count, "daemon", "daemons")
        ),
        Locale::En if sel_count > 0 && sys_count > 0 => format!(
            "{sel_count} selected ({sys_count} system {} · single admin password prompt)",
            plural_en(sys_count, "daemon", "daemons")
        ),
        Locale::En if sel_count > 0 => format!(
            "{sel_count} user {} selected (no password required)",
            plural_en(sel_count, "agent", "agents")
        ),
        Locale::En => format!(
            "{missing_count} broken startup {} can be removed",
            plural_en(missing_count, "item", "items")
        ),
    }
}

pub fn batch_btn_select_missing(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("勾选失效 ({count})"),
        Locale::En => format!("Select Broken ({count})"),
    }
}

pub fn batch_btn_remove(loc: Locale, busy: bool, count: usize) -> String {
    if busy {
        return pick_for(loc, "批量移除中…", "Removing…").to_string();
    }
    match loc {
        Locale::ZhHans => format!("批量移除 ({count} 项)"),
        Locale::En => format!("Remove ({count})"),
    }
}

pub fn startup_selection_changed(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "启动项或设置已变，请刷新后重新选择",
        "Startup items or settings changed. Refresh and select again.",
    )
}

pub fn rollback_plan_changed(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "快照清单已变，请重新确认",
        "Snapshots changed. Review the list again.",
    )
}

pub fn confirm_modal_copy(
    loc: Locale,
    confirm: &PendingRoadmapConfirm,
    use_trash: bool,
    unlocked: bool,
) -> (String, String, &'static str, bool) {
    match confirm {
        PendingRoadmapConfirm::PurgeClean { plan } => {
            let size = format_size(plan.total_bytes);
            cleanup::confirm_purge_clean(loc, plan.targets.len(), &size, plan.use_trash)
        }
        PendingRoadmapConfirm::SpaceDelete { path, size_bytes } => {
            cleanup::confirm_space_delete(loc, path, &format_size(*size_bytes), use_trash)
        }
        PendingRoadmapConfirm::LargeFilesRemove(plan) => {
            let total = plan.files.values().copied().fold(0u64, u64::saturating_add);
            let size = format_size(total);
            large_files::confirm_remove(loc, plan.files.len(), &size, plan.use_trash)
        }
        PendingRoadmapConfirm::ApfsThin { gb } => {
            crate::i18n::apfs_snapshots::confirm_thin(loc, *gb)
        }
        PendingRoadmapConfirm::ApfsDelete { display_time, .. } => {
            crate::i18n::apfs_snapshots::confirm_delete(loc, display_time)
        }
        PendingRoadmapConfirm::ClearStorageBaselines(rows) => {
            let count = rows.len();
            let title = match loc {
                Locale::ZhHans => format!("确认清空全部 {count} 条历史存储基线？"),
                Locale::En if count == 1 => "Clear the saved storage baseline?".into(),
                Locale::En => format!("Clear all {count} saved storage baselines?"),
            };
            let desc = pick_for(
                loc,
                "清空后将无法与以往的磁盘基线做趋势对比，此操作不可撤销。",
                "You will no longer be able to compare storage growth against previous baselines. This cannot be undone.",
            )
            .into();
            (title, desc, pick_for(loc, "确认清空", "Clear Baselines"), true)
        }
        PendingRoadmapConfirm::PruneRollbacks(plan) => {
            crate::views::roadmap_confirm::confirm_prune_rollbacks_copy(loc, plan)
        }
        PendingRoadmapConfirm::RestoreRollbackVault(snap) => {
            crate::views::roadmap_confirm::confirm_restore_rollback_copy(loc, snap)
        }
        PendingRoadmapConfirm::BrewUninstall { name, is_cask } => {
            let kind = if *is_cask { "Cask" } else { "Formula" };
            let flag = if *is_cask { "--cask" } else { "--formula" };
            let title = match loc {
                Locale::ZhHans => format!("确认卸载 Homebrew {kind} {name}？"),
                Locale::En => format!("Uninstall Homebrew {kind} {name}?"),
            };
            let desc = match loc {
                Locale::ZhHans => {
                    format!("将执行 `brew uninstall {flag} -- {name}`，过程输出会记录到实时控制台日志。")
                }
                Locale::En => format!(
                    "Will run `brew uninstall {flag} -- {name}`. Output will be logged in the live console."
                ),
            };
            (title, desc, pick_for(loc, "确认卸载", "Uninstall"), true)
        }
        PendingRoadmapConfirm::ResetAllTcc {
            app_name,
            bundle_id,
        } => {
            let title = match loc {
                Locale::ZhHans => format!("确认重置 {app_name} 的全部系统隐私权限？"),
                Locale::En => format!("Reset all privacy permissions for {app_name}?"),
            };
            let desc = match loc {
                Locale::ZhHans => format!(
                    "将执行 `tccutil reset All {bundle_id}`，重置后该应用下次访问磁盘、辅助功能、录屏、摄像头等均需重新授权。"
                ),
                Locale::En => format!(
                    "Will run `tccutil reset All {bundle_id}`. The app will prompt again for disk, accessibility, screen recording, and camera access."
                ),
            };
            (
                title,
                desc,
                pick_for(loc, "确认重置权限", "Reset Permissions"),
                true,
            )
        }
        PendingRoadmapConfirm::StartupBatchRemove(plan) => {
            let total = plan.targets.len();
            let sys_count = plan.system_count();
            let title = match loc {
                Locale::ZhHans => format!("移除选中的 {total} 项启动配置？"),
                Locale::En => format!(
                    "Remove {total} selected startup {}?",
                    plural_en(total, "item", "items")
                ),
            };
            let mut lines = Vec::new();
            if sys_count > 0 {
                lines.push(match loc {
                    Locale::ZhHans => {
                        format!("{sys_count} 项系统服务将停止并永久移除，需要管理员权限。")
                    }
                    Locale::En => format!(
                        "System services ({sys_count}) will be stopped and permanently removed with administrator privileges."
                    ),
                });
            }
            if total > sys_count {
                let user_hint = if plan.use_trash {
                    pick_for(
                        loc,
                        "用户服务将停止，配置移入废纸篓。",
                        "User agents will stop and their files will move to Trash.",
                    )
                } else {
                    pick_for(
                        loc,
                        "用户服务将停止，配置永久删除。",
                        "User agents will stop and their files will be permanently deleted.",
                    )
                };
                lines.push(user_hint.to_string());
            }
            let action = if sys_count > 0 && !unlocked {
                pick_for(loc, "授权移除", "Authorize & Remove")
            } else {
                pick_for(loc, "确认移除", "Remove Selected")
            };
            (title, lines.join("\n"), action, true)
        }
        PendingRoadmapConfirm::RemoveExtension {
            name,
            path,
            is_system,
            is_orphan,
        } => {
            let hint = match (*is_system, unlocked, use_trash) {
                (true, true, _) => pick_for(
                    loc,
                    "该插件位于系统目录，将复用当前 5 分钟会话级管理员授权直接移除（免重复输密码，不可放入废纸篓）。",
                    "Located in a system directory. Will be removed directly using your active 5-minute admin session (bypasses Trash).",
                ),
                (true, false, _) => pick_for(
                    loc,
                    "该插件位于系统目录，将请求一次管理员密码授权并直接移除（授权后 5 分钟内免重复输密码，不可放入废纸篓）。",
                    "Located in a system directory. Requires admin authorization to remove directly (bypasses Trash; unlocked for 5 minutes).",
                ),
                (false, _, true) => pick_for(
                    loc,
                    "该插件位于用户目录，将免密码移入废纸篓，可随时还原。",
                    "Located in your user directory. Will be moved to Trash without a password and can be restored anytime.",
                ),
                (false, _, false) => pick_for(
                    loc,
                    "该插件位于用户目录，当前处于永久删除模式，操作不可撤销。",
                    "Located in your user directory. Permanent deletion is enabled — this cannot be undone.",
                ),
            };
            let ime_note = if path.contains("/Library/Input Methods/") {
                pick_for(
                    loc,
                    "\n提示：若当前正在使用该输入法，请先切换为其他输入法后再移除。",
                    "\nNote: Switch to another input source before removing an active input method.",
                )
            } else {
                ""
            };
            let orphan_note = if *is_orphan {
                pick_for(
                    loc,
                    "\n未在已安装应用或输入法中找到关联宿主（可能是已卸载软件的残留，也可能是独立安装的第三方插件），请核对路径后再确认。",
                    "\nNo matching host app found (may be a residual from an uninstalled app or a standalone plugin). Verify the path before proceeding.",
                )
            } else {
                ""
            };
            let title = match (loc, *is_orphan) {
                (Locale::ZhHans, true) => format!("确认移除未匹配宿主的插件 {name}？"),
                (Locale::ZhHans, false) => format!("确认移除独立插件 {name}？"),
                (Locale::En, true) => format!("Remove unmatched plugin {name}?"),
                (Locale::En, false) => format!("Remove standalone plugin {name}?"),
            };
            let desc = match loc {
                Locale::ZhHans => format!("目标路径：{path}。\n{hint}{orphan_note}{ime_note}"),
                Locale::En => format!("Path: {path}.\n{hint}{orphan_note}{ime_note}"),
            };
            let action = if *is_system && !unlocked {
                pick_for(loc, "授权并移除", "Authorize & Remove")
            } else {
                pick_for(loc, "确认移除", "Remove")
            };
            (title, desc, action, true)
        }
        PendingRoadmapConfirm::RemoveBtmLaunchd {
            name,
            path,
            is_system,
            ..
        } => {
            let hint = match (*is_system, unlocked) {
                (true, true) => pick_for(
                    loc,
                    "将复用当前 5 分钟管理员会话执行 bootout 并移除该系统级 LaunchDaemon 配置（免重复输密码）。",
                    "Will use your active 5-minute admin session to bootout and remove this system LaunchDaemon.",
                ),
                (true, false) => pick_for(
                    loc,
                    "将请求一次管理员授权并移除该系统级 LaunchDaemon 配置（授权后 5 分钟内免重复输密码）。",
                    "Requires admin authorization to bootout and remove this system LaunchDaemon (unlocked for 5 minutes).",
                ),
                (false, _) => pick_for(
                    loc,
                    "该项为用户级 LaunchAgent，将免密码卸载并移除配置。",
                    "User LaunchAgent — will be unloaded and removed without a password.",
                ),
            };
            let title = match loc {
                Locale::ZhHans => format!("确认移除 {name} 关联的后台配置？"),
                Locale::En => format!("Remove background config for {name}?"),
            };
            let desc = match loc {
                Locale::ZhHans => format!("目标配置：{path}。\n{hint}"),
                Locale::En => format!("Config path: {path}.\n{hint}"),
            };
            let action = if *is_system && !unlocked {
                pick_for(loc, "授权并移除", "Authorize & Remove")
            } else {
                pick_for(loc, "确认移除", "Remove")
            };
            (title, desc, action, true)
        }
        PendingRoadmapConfirm::ResetBtmDatabase => (
            pick_for(
                loc,
                "高危操作：确认重置系统 BTM 后台许可数据库？",
                "High Risk: Reset macOS BTM Background Database?",
            )
            .to_string(),
            pick_for(
                loc,
                "将执行 `sfltool resetbtm` 清空所有应用的登录项与后台活动许可记录。\n重置后，系统设置中的幽灵残留项将被彻底清除，但现有常用应用（如代理、输入法、密码管理器）的后台许可需重新允许，且建议重启 Mac 使系统完整重建。\n安全限制：此高危操作不复用 5 分钟会话，每次均需独立 Touch ID 指纹或管理员密码确认。",
                "Will run `sfltool resetbtm` to clear all login item and background activity permissions.\nGhost entries in System Settings will be purged, but existing apps (proxies, input methods, password managers) will need to be re-approved. Restarting your Mac afterward is recommended.\nSecurity: This action never reuses the 5-minute session and always requires Touch ID or your admin password.",
            )
            .to_string(),
            pick_for(loc, "指纹/密码确认并重置 BTM", "Authenticate & Reset BTM"),
            true,
        ),
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;

    #[test]
    fn missing_summary_counts_removable_items_only() {
        let summary = |loc| batch_bar_summary(loc, 0, 0, 1, false);
        assert_eq!(summary(Locale::ZhHans), "可移除 1 项失效配置");
        assert!(summary(Locale::En).contains("item can be removed"));
    }
}
