//! 应用列表、详情、运行态条带及核心操作文案（Ticket 02）。

use appcycle_core::i18n::{Locale, pick_for};

macro_rules! tr {
    ($name:ident, $zh:literal, $en:literal) => {
        pub fn $name(loc: Locale) -> &'static str {
            pick_for(loc, $zh, $en)
        }
    };
}

macro_rules! tr_owned {
    ($name:ident, $zh:literal, $en:literal) => {
        pub fn $name(loc: Locale) -> String {
            pick_for(loc, $zh, $en).into()
        }
    };
}

macro_rules! tr_bool {
    ($name:ident, $zh_t:literal, $en_t:literal, $zh_f:literal, $en_f:literal) => {
        pub fn $name(loc: Locale, flag: bool) -> &'static str {
            if flag {
                pick_for(loc, $zh_t, $en_t)
            } else {
                pick_for(loc, $zh_f, $en_f)
            }
        }
    };
}

// --- apps_page.rs ---
tr!(filter_all, "全部", "All");
tr!(filter_running, "运行中", "Running");
tr!(filter_updatable, "需更新", "Updates");
tr!(filter_intel_only, "仅 Intel", "Intel Only");
tr!(filter_large, "大体积", "Large");
tr!(filter_unused, "久未打开", "Unused");
tr!(filter_web_apps, "网页应用", "Web Apps");
tr!(sort_size_desc, "排序：体积 ↓", "Sort: Size ↓");
tr!(sort_memory_desc, "排序：运行内存 ↓", "Sort: Memory ↓");
tr!(sort_name_asc, "排序：名称 A-Z", "Sort: Name A-Z");
tr!(sort_last_opened, "排序：久未打开", "Sort: Least Used");
tr!(
    search_placeholder,
    "搜索名称或 Bundle ID",
    "Search name or Bundle ID"
);
tr!(
    loading_title,
    "正在扫描本机应用与残留文件…",
    "Scanning installed apps and residuals…"
);
tr!(
    loading_subtitle,
    "首次扫描会提取应用图标并计算体积，请稍候",
    "Extracting app icons and calculating sizes for the first scan…"
);
tr!(
    empty_filter_title,
    "当前搜索或筛选条件下没有匹配的应用",
    "No apps match your search or filter"
);
tr!(
    empty_filter_subtitle,
    "若刚完成卸载，可清空当前搜索词或筛选条件返回全部列表",
    "Clear the search query or filter to return to all apps"
);
tr!(
    empty_filter_reset_btn,
    "清空搜索与筛选",
    "Clear Search & Filters"
);
tr!(no_selection_title, "未选中应用", "No App Selected");
tr!(
    no_selection_subtitle,
    "请从左侧列表点击一款应用（或按 ↑ / ↓ 键）查看详情与关联文件",
    "Select an app on the left (or use ↑ / ↓) to inspect details and related files"
);
tr!(page_title, "全部应用", "All Apps");
tr_owned!(
    header_loading,
    "正在扫描 /Applications、~/Applications、/System/Applications…",
    "Scanning /Applications, ~/Applications, /System/Applications…"
);
tr_bool!(rescan_btn, "扫描中…", "Scanning…", "↻ 刷新", "↻ Refresh");
tr_bool!(suite_toggle, "▤ 套件分组", "▤ Grouped", "▤ 平铺", "▤ Flat");
tr_bool!(
    deep_pro_toggle,
    "✦ 专业模式：开",
    "✦ Pro Mode: On",
    "✦ 专业模式",
    "✦ Pro Mode"
);
tr_bool!(
    deep_pro_toast,
    "已开启深度专业模式，正在深挖全盘关联…",
    "Deep Pro mode enabled, scanning related files…",
    "已切换回标准扫描模式",
    "Switched back to standard scan mode"
);
tr!(list_empty, "没有匹配的应用", "No matching apps");
tr!(btn_copy_inventory_md, "复制清单", "Copy MD");
tr!(btn_export_inventory_csv, "导出 CSV", "Export CSV");
tr!(
    inventory_loading_toast,
    "应用扫描加载中，请稍候再导出",
    "Apps are still loading; please wait a moment"
);
tr!(
    inventory_empty_toast,
    "当前筛选条件下没有可导出的应用",
    "No matching apps in current view to export"
);

pub fn inventory_copied_md_toast(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已复制 {} 款应用资产清单 (Markdown) 到剪贴板", count),
        Locale::En => format!(
            "Copied Markdown inventory ({} {}) to clipboard",
            count,
            if count == 1 { "app" } else { "apps" }
        ),
    }
}

pub fn inventory_exported_csv_toast(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已导出应用清单 CSV 至 {}", path),
        Locale::En => format!("Exported apps CSV to {}", path),
    }
}

pub fn inventory_action_err_toast(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("导出应用清单失败：{}", err),
        Locale::En => format!("Failed to export inventory: {}", err),
    }
}

pub fn filter_adoptable(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("可接管 ({})", count),
        Locale::En => format!("Adoptable ({})", count),
    }
}

pub fn header_scanning(
    loc: Locale,
    app_count: usize,
    total_size: &str,
    pct: u32,
    progress_label: &str,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "共 {} 款应用 · {} · 后台刷新中 {}%（{}）",
            app_count, total_size, pct, progress_label
        ),
        Locale::En => {
            let noun = if app_count == 1 { "app" } else { "apps" };
            format!(
                "{} {} · {} · Refreshing {}% ({})",
                app_count, noun, total_size, pct, progress_label
            )
        }
    }
}

pub fn header_summary(
    loc: Locale,
    app_count: usize,
    total_size: &str,
    intel_count: usize,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "共 {} 款应用 · 总占用 {} · {} 款仅 Intel",
            app_count, total_size, intel_count
        ),
        Locale::En => {
            let noun = if app_count == 1 { "app" } else { "apps" };
            format!(
                "{} {} · {} total · {} Intel-only",
                app_count, noun, total_size, intel_count
            )
        }
    }
}

// --- apps_list.rs ---
tr!(updatable_badge, "可更新", "Update");
tr!(dedup_size_label, "去重占用", "Deduped");
tr!(not_running_label, "未运行", "Idle");

pub fn suite_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("套件 · {} 款", count),
        Locale::En => format!(
            "Suite · {} {}",
            count,
            if count == 1 { "app" } else { "apps" }
        ),
    }
}

pub fn adopt_progress_badge(loc: Locale, ratio: f32) -> String {
    if ratio > 0.0 {
        let pct = (ratio * 100.0).round() as u32;
        match loc {
            Locale::ZhHans => format!("接管 {}%", pct),
            Locale::En => format!("Adopting {}%", pct),
        }
    } else {
        pick_for(loc, "排队接管", "Queued").into()
    }
}

pub fn disk_size_sub(loc: Locale, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("磁盘 {}", size),
        Locale::En => format!("Disk {}", size),
    }
}

pub fn mem_size_sub(loc: Locale, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("内存 {}", size),
        Locale::En => format!("Mem {}", size),
    }
}

// --- app_detail.rs ---
tr!(
    ignored_update_badge,
    "已忽略更新 · 点此恢复",
    "Update Ignored · Click to Restore"
);
tr!(system_protected_badge, "系统保护", "System Protected");
tr!(meta_install_source, "安装来源", "Source");
tr!(meta_arch, "芯片架构", "Architecture");
tr!(
    meta_arch_universal_hint,
    "Universal（含双架构，可评估瘦身）",
    "Universal (Dual-arch, slimmable)"
);
tr!(meta_update_channel, "更新通道", "Update Channel");
tr!(
    meta_channel_webapp,
    "随网站实时更新",
    "Updated live with website"
);
tr!(
    meta_channel_sparkle,
    "Sparkle 自动更新源已检测",
    "Sparkle appcast detected"
);
tr!(meta_install_path, "安装位置", "Location");
tr!(space_breakdown_title, "空间构成", "Storage Breakdown");
tr!(
    residuals_empty,
    "未检测到关联残留文件",
    "No related residual files detected"
);
tr!(btn_reveal_finder, "在 Finder 显示", "Reveal in Finder");
tr!(btn_verify_sign, "签名体检", "Verify Signature");
tr!(btn_slim_universal, "瘦身 (会重签)", "Slim (Re-signs)");
tr!(btn_reset_app, "重置配置", "Reset App");
tr!(btn_quit_app, "退出应用", "Quit App");
tr!(
    protected_no_uninstall,
    "受系统保护，不可卸载",
    "System Protected"
);

pub fn unignore_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已恢复 {} 的更新提醒", name),
        Locale::En => format!("Restored update alerts for {}", name),
    }
}

pub fn version_line(loc: Locale, version: &str, new_version: Option<&str>) -> String {
    match loc {
        Locale::ZhHans => format!(
            "版本 {}{}",
            version,
            new_version
                .map(|v| format!("  →  有新版本 {}", v))
                .unwrap_or_default()
        ),
        Locale::En => format!(
            "Version {}{}",
            version,
            new_version
                .map(|v| format!("  →  {} available", v))
                .unwrap_or_default()
        ),
    }
}

pub fn copied_bundle_id_toast(loc: Locale, bid: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已复制 Bundle ID：{}", bid),
        Locale::En => format!("Copied Bundle ID: {}", bid),
    }
}

pub fn last_active_label(loc: Locale, label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("最近活动：{}", label),
        Locale::En => format!("Last active: {}", label),
    }
}

pub fn space_binary(loc: Locale, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("本体 {}", size),
        Locale::En => format!("App {}", size),
    }
}

pub fn space_data(loc: Locale, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("关联数据 {}", size),
        Locale::En => format!("Related Data {}", size),
    }
}

pub fn sibling_apps_title(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("同系列应用（{} 款关联）", count),
        Locale::En => format!(
            "Suite Companions ({} {})",
            count,
            if count == 1 {
                "related app"
            } else {
                "related apps"
            }
        ),
    }
}

pub fn residuals_title(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("关联文件与缓存 ({})", count),
        Locale::En => format!("Related Files & Caches ({})", count),
    }
}

pub fn residuals_selected(loc: Locale, count: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已勾选 {} 项 · {}", count, size),
        Locale::En => format!(
            "{} {} selected · {}",
            count,
            if count == 1 { "item" } else { "items" },
            size
        ),
    }
}

pub fn residual_shared_hint(loc: Locale, names: &[String]) -> String {
    match loc {
        Locale::ZhHans => format!("同时被 {} 使用 · 默认不勾选以防误删", names.join("、")),
        Locale::En => format!(
            "Shared with {} · Unchecked by default to prevent accidental removal",
            names.join(", ")
        ),
    }
}

pub fn reveal_finder_toast(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已在 Finder 中打开：{}", path),
        Locale::En => format!("Revealed in Finder: {}", path),
    }
}

pub fn btn_clean_cache(loc: Locale, use_trash: bool, size: &str) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("仅清缓存 ({})", size),
        (Locale::ZhHans, false) => format!("永久清缓存 ({})", size),
        (Locale::En, true) => format!("Clean Cache ({})", size),
        (Locale::En, false) => format!("Delete Cache ({})", size),
    }
}

pub fn btn_uninstall(loc: Locale, use_trash: bool, confirm: bool) -> &'static str {
    if use_trash {
        pick_for(loc, "移入废纸篓卸载", "Move to Trash")
    } else if confirm {
        pick_for(loc, "永久删除卸载", "Delete Permanently")
    } else {
        pick_for(loc, "直接永久卸载", "Delete Now")
    }
}

// --- app_detail_extra.rs ---
tr!(
    security_card_title,
    "安全画像与隐私排障",
    "Security Profile & Privacy"
);
tr!(btn_copy_diagnostics, "复制诊断", "Copy Diagnostics");

pub fn diagnostics_copied_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已复制 {} 的排障诊断卡片到剪贴板", name),
        Locale::En => format!("Copied diagnostics for {} to clipboard", name),
    }
}

pub fn diagnostics_copy_err_toast(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("复制诊断信息失败：{}", err),
        Locale::En => format!("Failed to copy diagnostics: {}", err),
    }
}
tr!(
    no_hardened_runtime,
    "无 Hardened Runtime",
    "No Hardened Runtime"
);
tr!(not_sandboxed, "非沙盒", "Unsandboxed");
tr!(
    has_system_extension,
    "含系统/网络扩展",
    "System/Network Extension"
);
tr!(
    open_privacy_settings,
    "打开隐私设置 ↗",
    "Privacy Settings ↗"
);
tr!(
    tcc_reset_accessibility,
    "重置辅助功能",
    "Reset Accessibility"
);
tr!(tcc_reset_screen, "重置录屏", "Reset Screen Recording");
tr!(tcc_reset_all, "重置全部 TCC", "Reset All TCC");
tr_owned!(
    apfs_card_subtitle,
    "采用 APFS Copy-on-Write 克隆，同卷备份几乎不占额外空间（每应用保留最近 3 份）",
    "Uses APFS Copy-on-Write clones with near-zero extra space (keeps last 3 per app)"
);
tr_bool!(
    apfs_refresh_btn,
    "刷新快照",
    "Refresh",
    "加载历史快照",
    "Load Snapshots"
);
tr!(apfs_create_btn, "立即快照备份", "Snapshot Now");
tr!(apfs_restore_btn, "一键回滚", "Rollback");
tr!(apfs_delete_btn, "删除", "Delete");

pub fn snap_creating_busy(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在为 {} 创建 APFS 快照…", name),
        Locale::En => format!("Creating APFS snapshot for {}…", name),
    }
}

pub fn snap_create_history_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("创建 APFS 快照 · {}", name),
        Locale::En => format!("APFS Snapshot · {}", name),
    }
}

pub fn snap_create_history_detail(loc: Locale, version: &str) -> String {
    match loc {
        Locale::ZhHans => format!("版本 {}（CoW 零额外占用）", version),
        Locale::En => format!("Version {} (zero extra CoW space)", version),
    }
}

pub fn snap_create_toast(loc: Locale, name: &str, version: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已为 {} ({}) 创建 APFS 毫秒快照", name, version),
        Locale::En => format!("Created APFS snapshot for {} ({})", name, version),
    }
}

pub fn snap_restoring_busy(loc: Locale, name: &str, version: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在回滚 {} 到 {}…", name, version),
        Locale::En => format!("Rolling back {} to {}…", name, version),
    }
}

pub fn snap_restore_history_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("应用版本回滚 · {}", name),
        Locale::En => format!("Version Rollback · {}", name),
    }
}

pub fn snap_restore_err(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("回滚失败：{}", err),
        Locale::En => format!("Rollback failed: {}", err),
    }
}

pub fn snap_deleting_busy(loc: Locale, name: &str, version: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在删除 {} ({}) 快照…", name, version),
        Locale::En => format!("Deleting {} ({}) snapshot…", name, version),
    }
}

pub fn snap_deleted_toast(loc: Locale, name: &str, version: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已删除 {} ({}) 快照", name, version),
        Locale::En => format!("Deleted {} ({}) snapshot", name, version),
    }
}

pub fn linked_extensions_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("关联扩展 {}", count),
        Locale::En => format!(
            "{} {}",
            count,
            if count == 1 {
                "Extension"
            } else {
                "Extensions"
            }
        ),
    }
}

pub fn security_inspect_btn(loc: Locale, loading: bool, loaded: bool) -> &'static str {
    if loading {
        pick_for(loc, "深度验签中…", "Verifying…")
    } else if loaded {
        pick_for(loc, "重新深度核验", "Re-verify")
    } else {
        pick_for(loc, "深度核验公证与权限", "Inspect Notarization")
    }
}

pub fn entitlements_line(loc: Locale, items: &[String]) -> String {
    match loc {
        Locale::ZhHans => format!("声明能力：{}", items.join(" · ")),
        Locale::En => format!("Entitlements: {}", items.join(" · ")),
    }
}

pub fn apfs_card_title(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("APFS 版本快照与回滚 ({})", count),
        Locale::En => format!("APFS Snapshots & Rollback ({})", count),
    }
}

// --- app_runtime_strip.rs ---
tr_bool!(
    runtime_frozen_badge,
    "部分冻结",
    "Partially Frozen",
    "已冻结",
    "Frozen"
);
tr!(runtime_rosetta_badge, "Rosetta 转译", "Rosetta");
tr!(
    runtime_strip_subtitle,
    "已自动合并主程序与全部 Helper / Renderer 子进程物理足迹",
    "Aggregated physical footprint of main app and all Helper / Renderer processes"
);
tr_bool!(
    runtime_freeze_btn,
    "恢复运行",
    "Resume",
    "临时冻结",
    "Freeze"
);
tr!(runtime_tree_btn, "进程树 →", "Process Tree →");

pub fn runtime_mem_title(loc: Locale, footprint: &str) -> String {
    match loc {
        Locale::ZhHans => format!("实时运行内存 {}", footprint),
        Locale::En => format!("Live Memory {}", footprint),
    }
}

pub fn runtime_proc_count(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{} 个进程", count),
        Locale::En => format!(
            "{} {}",
            count,
            if count == 1 { "process" } else { "processes" }
        ),
    }
}

// --- app_actions.rs ---
tr_owned!(scan_preparing, "准备扫描本机应用…", "Preparing app scan…");
tr_owned!(
    scan_checking_updates,
    "检测 Homebrew / Sparkle 更新…",
    "Checking Homebrew / Sparkle updates…"
);
tr_owned!(scan_local_done, "本地扫描完成", "Local scan complete");
tr_owned!(
    scan_checking_brew_outdated,
    "检测 Homebrew outdated…",
    "Checking Homebrew outdated…"
);
tr_owned!(scan_done, "扫描完成", "Scan complete");
tr!(
    offline_update_toast,
    "当前已开启离线模式，联网更新检测已暂停",
    "Offline mode is active; online update checks are paused"
);
tr_owned!(
    checking_updates_concurrent,
    "正在并发检测 Homebrew / Sparkle / 官方源…",
    "Checking Homebrew / Sparkle / official feeds…"
);
tr_owned!(
    pkg_update_history_detail,
    "来源：Sparkle（.pkg 安装器已完成）",
    "Source: Sparkle (.pkg installer finished)"
);
tr!(
    batch_brew_only_toast,
    "批量升级仅支持 Homebrew，Sparkle / App Store 请逐项更新",
    "Batch upgrade supports Homebrew only; update Sparkle / App Store apps individually"
);
tr_owned!(
    batch_brew_preparing,
    "准备执行 brew upgrade…",
    "Preparing brew upgrade…"
);

pub use super::apps_actions::*;
