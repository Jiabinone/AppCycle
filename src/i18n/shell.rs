use appcycle_core::i18n::{Locale, pick_for};

// --- macOS 顶部应用菜单与托盘右键菜单 ---

pub fn menu_quit(loc: Locale) -> &'static str {
    pick_for(loc, "退出 AppCycle", "Quit AppCycle")
}

pub fn menu_edit(loc: Locale) -> &'static str {
    pick_for(loc, "编辑", "Edit")
}

pub fn menu_cut(loc: Locale) -> &'static str {
    pick_for(loc, "剪切", "Cut")
}

pub fn menu_copy(loc: Locale) -> &'static str {
    pick_for(loc, "复制", "Copy")
}

pub fn menu_paste(loc: Locale) -> &'static str {
    pick_for(loc, "粘贴", "Paste")
}

pub fn menu_select_all(loc: Locale) -> &'static str {
    pick_for(loc, "全选", "Select All")
}

pub fn tray_open_app(loc: Locale) -> &'static str {
    pick_for(loc, "打开 AppCycle", "Open AppCycle")
}

pub fn tray_quick_panel(loc: Locale) -> &'static str {
    pick_for(loc, "快捷状态面板", "Quick Status Panel")
}

pub fn tray_updates_label(loc: Locale, update_count: usize) -> String {
    if update_count > 0 {
        match loc {
            Locale::ZhHans => format!("查看可用更新 ({})", update_count),
            Locale::En => format!("View Updates ({})", update_count),
        }
    } else {
        pick_for(loc, "检查更新", "Check for Updates").to_string()
    }
}

pub fn tray_settings(loc: Locale) -> &'static str {
    pick_for(loc, "设置…", "Settings…")
}

pub fn tray_tooltip_init(loc: Locale, managed_size: &str, update_count: usize) -> String {
    if update_count > 0 {
        match loc {
            Locale::ZhHans => format!(
                "AppCycle · {} 项可用更新（左键快捷面板 · 右键菜单）",
                update_count
            ),
            Locale::En => {
                let noun = if update_count == 1 {
                    "update"
                } else {
                    "updates"
                };
                format!(
                    "AppCycle · {} {} (Click: Panel · Right-click: Menu)",
                    update_count, noun
                )
            }
        }
    } else if !managed_size.is_empty() {
        match loc {
            Locale::ZhHans => format!(
                "AppCycle · 已管理 {}（左键快捷面板 · 右键菜单）",
                managed_size
            ),
            Locale::En => format!(
                "AppCycle · {} managed (Click: Panel · Right-click: Menu)",
                managed_size
            ),
        }
    } else {
        pick_for(
            loc,
            "AppCycle · 左键快捷面板 · 右键菜单",
            "AppCycle · Click: Panel · Right-click: Menu",
        )
        .to_string()
    }
}

pub fn tray_tooltip_critical(loc: Locale, mem_used: &str, managed_size: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "AppCycle · 内存压力临界（{}）· 已管理 {}",
            mem_used, managed_size
        ),
        Locale::En => format!(
            "AppCycle · Critical memory ({}) · {} managed",
            mem_used, managed_size
        ),
    }
}

pub fn tray_tooltip_updates(
    loc: Locale,
    update_count: usize,
    mem_used: &str,
    managed_size: &str,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "AppCycle · {} 项可用更新 · 内存 {} · 已管理 {}",
            update_count, mem_used, managed_size
        ),
        Locale::En => {
            let noun = if update_count == 1 {
                "update"
            } else {
                "updates"
            };
            format!(
                "AppCycle · {} {} · Mem {} · {} managed",
                update_count, noun, mem_used, managed_size
            )
        }
    }
}

pub fn tray_tooltip_normal(loc: Locale, mem_used: &str, managed_size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("AppCycle · 统一内存 {} · 已管理 {}", mem_used, managed_size),
        Locale::En => format!("AppCycle · Mem {} · {} managed", mem_used, managed_size),
    }
}

pub fn tray_err_icon(loc: Locale, err: &dyn std::fmt::Display) -> String {
    match loc {
        Locale::ZhHans => format!("加载菜单栏图标失败: {}", err),
        Locale::En => format!("Failed to load menu bar icon: {}", err),
    }
}

pub fn tray_err_build(loc: Locale, err: &dyn std::fmt::Display) -> String {
    match loc {
        Locale::ZhHans => format!("创建菜单栏图标失败: {}", err),
        Locale::En => format!("Failed to create menu bar icon: {}", err),
    }
}

// --- 侧边栏导航与底部状态 ---

pub fn sidebar_subtitle(loc: Locale) -> &'static str {
    pick_for(loc, "macOS 软件生命周期", "macOS App Lifecycle")
}

pub fn nav_apps(loc: Locale) -> &'static str {
    pick_for(loc, "全部应用", "Apps")
}

pub fn nav_discover(loc: Locale) -> &'static str {
    pick_for(loc, "发现软件", "Discover")
}

pub fn nav_discover_pill(loc: Locale) -> &'static str {
    pick_for(loc, "多源", "Sources")
}

pub fn nav_updates(loc: Locale) -> &'static str {
    pick_for(loc, "软件更新", "Updates")
}

pub fn nav_cleanup(loc: Locale) -> &'static str {
    pick_for(loc, "深度清理", "Cleanup")
}

pub fn nav_cleanup_clean(loc: Locale) -> &'static str {
    pick_for(loc, "干净", "Clean")
}

pub fn nav_startup(loc: Locale) -> &'static str {
    pick_for(loc, "自启动项", "Startup")
}

pub fn nav_runtime(loc: Locale) -> &'static str {
    pick_for(loc, "运行监控", "Runtime")
}

pub fn runtime_critical(loc: Locale) -> &'static str {
    pick_for(loc, "临界", "Crit")
}

pub fn runtime_high(loc: Locale) -> &'static str {
    pick_for(loc, "偏高", "High")
}

pub fn runtime_normal(loc: Locale) -> &'static str {
    pick_for(loc, "正常", "OK")
}

pub fn nav_history(loc: Locale) -> &'static str {
    pick_for(loc, "操作记录", "History")
}

pub fn nav_settings(loc: Locale) -> &'static str {
    pick_for(loc, "设置", "Settings")
}

pub fn sidebar_scanning(loc: Locale) -> &'static str {
    pick_for(loc, "正在扫描", "Scanning")
}

pub fn sidebar_disk_available(loc: Locale) -> &'static str {
    pick_for(loc, "本机可用空间", "Available Disk")
}

pub fn sidebar_disk_managed(loc: Locale) -> &'static str {
    pick_for(loc, "已管理空间", "Managed Space")
}

pub fn sidebar_sub_reclaimed(loc: Locale, reclaimed: &str, apps: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已释放 {} · 应用 {}", reclaimed, apps),
        Locale::En => format!("Freed {} · Apps {}", reclaimed, apps),
    }
}

pub fn sidebar_sub_cleanable(loc: Locale, apps: &str, cleanable: &str) -> String {
    match loc {
        Locale::ZhHans => format!("应用 {} · 可清 {}", apps, cleanable),
        Locale::En => format!("Apps {} · Clean {}", apps, cleanable),
    }
}

pub fn sidebar_sub_apps_only(loc: Locale, apps: &str) -> String {
    match loc {
        Locale::ZhHans => format!("应用占用 {}", apps),
        Locale::En => format!("Apps {}", apps),
    }
}

pub fn sidebar_perm_delete(loc: Locale) -> &'static str {
    pick_for(loc, "⚠ 永久删除模式", "⚠ Permanent Delete")
}

pub fn sidebar_restore(loc: Locale) -> &'static str {
    pick_for(loc, "去恢复", "Restore")
}

pub fn fda_granted_label(loc: Locale) -> &'static str {
    pick_for(loc, "权限已开", "FDA On")
}

pub fn fda_missing_label(loc: Locale) -> &'static str {
    pick_for(loc, "开启权限", "Grant FDA")
}

pub fn fda_open_settings_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已打开完全磁盘访问设置：若刚升级版本，请先删旧 AppCycle 条目再重新添加并重启生效",
        "Opened Full Disk Access settings. After upgrading, remove the old AppCycle entry, re-add it, and relaunch.",
    )
}

pub fn fda_already_granted_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已检测到完全磁盘访问权限",
        "Full Disk Access permission is enabled",
    )
}

pub fn theme_to_light(loc: Locale) -> &'static str {
    pick_for(loc, "浅色", "Light")
}

pub fn theme_to_dark(loc: Locale) -> &'static str {
    pick_for(loc, "深色", "Dark")
}

pub fn console_btn_label(loc: Locale, count: usize) -> String {
    if count > 99 {
        pick_for(loc, "日志 99+", "Logs 99+").to_string()
    } else if count > 0 {
        match loc {
            Locale::ZhHans => format!("日志 {}", count),
            Locale::En => format!("Logs {}", count),
        }
    } else {
        pick_for(loc, "日志", "Logs").to_string()
    }
}

pub fn self_update_pill_text(loc: Locale, version: &str) -> String {
    match loc {
        Locale::ZhHans => format!("↑ 发现新版 v{}", version),
        Locale::En => format!("↑ v{} available", version),
    }
}

pub fn self_update_pill_view(loc: Locale) -> &'static str {
    pick_for(loc, "查看", "View")
}

// --- 主窗口通用壳层提示与横幅 ---

pub fn toast_save_settings_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("保存设置失败：{}", err),
        Locale::En => format!("Failed to save settings: {}", err),
    }
}

pub fn drop_not_app_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "请拖入 .app 应用包以定位并管理其残留",
        "Drop an .app bundle to inspect and manage its residuals",
    )
}

pub fn drop_found_app_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已定位 {}，可直接清理缓存、重置或卸载", name),
        Locale::En => format!("Located {} — ready to clean, reset, or uninstall", name),
    }
}

pub fn drop_missing_app_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("未在扫描列表中找到 {}，请先点击重新扫描", name),
        Locale::En => format!("{} was not found in scan results. Rescan first.", name),
    }
}

pub fn drop_fallback_app_name(loc: Locale) -> &'static str {
    pick_for(loc, "应用", "app")
}

pub fn smart_delete_banner(loc: Locale, app_name: &str, count: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "SmartDelete：检测到已移除 {}，发现 {} 项残留（{}）",
            app_name, count, size
        ),
        Locale::En => {
            let noun = if count == 1 { "residual" } else { "residuals" };
            format!(
                "SmartDelete: {} was removed — {} {} found ({})",
                app_name, count, noun, size
            )
        }
    }
}

pub fn smart_delete_clean_trash(loc: Locale) -> &'static str {
    pick_for(loc, "一键清理", "Clean Now")
}

pub fn smart_delete_clean_perm(loc: Locale) -> &'static str {
    pick_for(loc, "永久清理", "Delete Now")
}

pub fn smart_delete_ignore(loc: Locale) -> &'static str {
    pick_for(loc, "忽略", "Dismiss")
}

// --- 菜单栏快捷状态面板 ---

pub fn popover_app_count(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{} 款", count),
        Locale::En => {
            let noun = if count == 1 { "app" } else { "apps" };
            format!("{} {}", count, noun)
        }
    }
}

pub fn popover_unknown(loc: Locale) -> &'static str {
    pick_for(loc, "未知", "Unknown")
}

pub fn popover_hide(loc: Locale) -> &'static str {
    pick_for(loc, "收起", "Hide")
}

pub fn popover_remaining(loc: Locale, avail: &str) -> String {
    match loc {
        Locale::ZhHans => format!("剩余 {}", avail),
        Locale::En => format!("{} free", avail),
    }
}

pub fn popover_space_lens_link(loc: Locale) -> &'static str {
    pick_for(loc, "空间透视 →", "Space Lens →")
}

pub fn popover_updates_title(loc: Locale, count: usize) -> String {
    if count > 0 {
        match loc {
            Locale::ZhHans => format!("待更新软件 ({} 项)", count),
            Locale::En => format!("Updates ({})", count),
        }
    } else {
        pick_for(loc, "软件更新状态", "Update Status").to_string()
    }
}

pub fn popover_view_all(loc: Locale) -> &'static str {
    pick_for(loc, "查看全部 →", "View All →")
}

pub fn popover_updates_scanning(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在后台检测可用更新…",
        "Checking for updates in the background…",
    )
}

pub fn popover_updates_empty(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前所有检测源均已是最新版本",
        "All sources are up to date",
    )
}

pub fn popover_clean_sub_bytes(loc: Locale, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("可释放 {}", size),
        Locale::En => format!("{} reclaimable", size),
    }
}

pub fn popover_clean_sub_empty(loc: Locale) -> &'static str {
    pick_for(loc, "当前缓存很干净", "Caches look clean")
}

pub fn popover_startup_sub(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{} 项已启用 · 含 BTM/扩展", count),
        Locale::En => format!("{} enabled · incl. BTM/ext", count),
    }
}

pub fn popover_tile_cleanup(loc: Locale) -> &'static str {
    pick_for(loc, "深度清理", "Cleanup")
}

pub fn popover_tile_purge(loc: Locale) -> &'static str {
    pick_for(loc, "项目产物清理", "Project Purge")
}

pub fn popover_tile_brew(loc: Locale) -> &'static str {
    pick_for(loc, "Homebrew 控制台", "Homebrew Hub")
}

pub fn popover_tile_brew_sub(loc: Locale) -> &'static str {
    pick_for(loc, "服务 · 依赖 · Tap 管理", "Services · Deps · Taps")
}

pub fn popover_tile_startup(loc: Locale) -> &'static str {
    pick_for(loc, "自启动与后台", "Startup & BTM")
}

pub fn popover_open_main(loc: Locale) -> &'static str {
    pick_for(loc, "打开 AppCycle 主窗口", "Open AppCycle")
}

pub fn popover_quit(loc: Locale) -> &'static str {
    pick_for(loc, "退出", "Quit")
}

// --- macOS 原生系统通知 ---

pub fn notif_updates_title(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("发现 {} 项软件更新", count),
        Locale::En => {
            let noun = if count == 1 { "update" } else { "updates" };
            format!("{} {} available", count, noun)
        }
    }
}

pub fn notif_updates_sep(loc: Locale) -> &'static str {
    pick_for(loc, "、", ", ")
}

pub fn notif_mem_critical_title(loc: Locale, swap_size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("内存压力临界 · Swap {}", swap_size),
        Locale::En => format!("Critical Memory Pressure · Swap {}", swap_size),
    }
}

pub fn notif_mem_critical_top(loc: Locale, app_name: &str, footprint: &str) -> String {
    match loc {
        Locale::ZhHans => format!("最高占用：{}（{}）", app_name, footprint),
        Locale::En => format!("Top consumer: {} ({})", app_name, footprint),
    }
}

pub fn notif_mem_critical_fallback(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "建议打开快捷面板释放闲置应用",
        "Open the quick panel to quit idle apps",
    )
}

pub fn notif_residual_title(loc: Locale) -> &'static str {
    pick_for(loc, "AppCycle 残留提醒", "AppCycle Residual Alert")
}

pub fn notif_residual_body(loc: Locale, app_name: &str, count: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "检测到已移除 {}，发现 {} 项残留（{}）",
            app_name, count, size
        ),
        Locale::En => {
            let noun = if count == 1 { "residual" } else { "residuals" };
            format!(
                "{} was removed — {} {} found ({})",
                app_name, count, noun, size
            )
        }
    }
}
