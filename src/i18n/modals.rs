//! 核心操作弹窗文案（Ticket 02）。

use appcycle_core::i18n::{Locale, pick_for};

// --- uninstall_modal.rs ---

pub fn uninstall_invalid_path_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("卸载 {} 失败：目标应用路径异常或受保护", name),
        Locale::En => format!("Failed to uninstall {}: invalid or protected path", name),
    }
}

pub fn uninstall_failed_toast(loc: Locale, name: &str, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("卸载 {} 失败：{}", name, err),
        Locale::En => format!("Failed to uninstall {}: {}", name, err),
    }
}

pub fn name_list_sep(loc: Locale) -> &'static str {
    pick_for(loc, "、", ", ")
}

pub fn uninstall_history_title(loc: Locale, names: &str) -> String {
    match loc {
        Locale::ZhHans => format!("卸载 {}", names),
        Locale::En => format!("Uninstalled {}", names),
    }
}

pub fn uninstall_history_detail(loc: Locale, use_trash: bool, residual_count: usize) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("已移入废纸篓 · 含 {} 项残留文件", residual_count),
        (Locale::ZhHans, false) => format!("已永久删除 · 含 {} 项残留文件", residual_count),
        (Locale::En, true) => {
            let noun = if residual_count == 1 {
                "residual"
            } else {
                "residuals"
            };
            format!("Moved to Trash · {} {}", residual_count, noun)
        }
        (Locale::En, false) => {
            let noun = if residual_count == 1 {
                "residual"
            } else {
                "residuals"
            };
            format!("Permanently deleted · {} {}", residual_count, noun)
        }
    }
}

pub fn uninstall_done_toast(loc: Locale, use_trash: bool, names: &str, freed: &str) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("已将 {} 及 {} 移入废纸篓", names, freed),
        (Locale::ZhHans, false) => format!("已永久卸载 {}（释放 {}）", names, freed),
        (Locale::En, true) => format!("Moved {} ({}) to Trash", names, freed),
        (Locale::En, false) => format!("Permanently uninstalled {} (freed {})", names, freed),
    }
}

pub fn uninstall_modal_title(loc: Locale, use_trash: bool, name: &str) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("确认将 {} 移入废纸篓？", name),
        (Locale::ZhHans, false) => format!("确认永久卸载 {}？", name),
        (Locale::En, true) => format!("Move {} to Trash?", name),
        (Locale::En, false) => format!("Permanently uninstall {}?", name),
    }
}

pub fn uninstall_modal_desc(
    loc: Locale,
    use_trash: bool,
    bin_size: &str,
    res_count: usize,
    res_size: &str,
    total_size: &str,
) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!(
            "将通过 macOS 废纸篓安全移除主程序（{}）及勾选的 {} 项关联残留（{}），总计 {}（可随时从废纸篓还原）。",
            bin_size, res_count, res_size, total_size
        ),
        (Locale::ZhHans, false) => format!(
            "将直接永久删除主程序（{}）及勾选的 {} 项关联残留（{}），总计 {}（无法还原）。",
            bin_size, res_count, res_size, total_size
        ),
        (Locale::En, true) => {
            let noun = if res_count == 1 {
                "residual"
            } else {
                "residuals"
            };
            format!(
                "Safely move the app ({}) and {} selected {} ({}) to Trash — {} total (restorable anytime).",
                bin_size, res_count, noun, res_size, total_size
            )
        }
        (Locale::En, false) => {
            let noun = if res_count == 1 {
                "residual"
            } else {
                "residuals"
            };
            format!(
                "Permanently delete the app ({}) and {} selected {} ({}) — {} total (cannot be undone).",
                bin_size, res_count, noun, res_size, total_size
            )
        }
    }
}

pub fn uninstall_modal_bundle_info(loc: Locale, bundle_id: &str, ext_cnt: usize) -> String {
    if ext_cnt > 0 {
        match loc {
            Locale::ZhHans => format!(
                "Bundle ID：{} · 含 {} 项关联系统/应用扩展（可在自启动项→扩展与插件查看）",
                bundle_id, ext_cnt
            ),
            Locale::En => {
                let noun = if ext_cnt == 1 {
                    "extension"
                } else {
                    "extensions"
                };
                format!(
                    "Bundle ID: {} · {} linked system/app {} (view in Startup → Extensions)",
                    bundle_id, ext_cnt, noun
                )
            }
        }
    } else {
        match loc {
            Locale::ZhHans => format!("Bundle ID：{}", bundle_id),
            Locale::En => format!("Bundle ID: {}", bundle_id),
        }
    }
}

pub fn uninstall_related_apps_hint(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "检测到同系列关联应用（可选一并卸载）：",
        "Suite companion apps detected (optional to uninstall together):",
    )
}

pub fn btn_cancel(loc: Locale) -> &'static str {
    pick_for(loc, "取消", "Cancel")
}

pub fn btn_cancel_esc(loc: Locale) -> &'static str {
    pick_for(loc, "取消 (Esc)", "Cancel (Esc)")
}

pub fn uninstall_confirm_btn(loc: Locale, use_trash: bool) -> &'static str {
    if use_trash {
        pick_for(loc, "移入废纸篓", "Move to Trash")
    } else {
        pick_for(loc, "确认永久删除", "Delete Permanently")
    }
}

// --- reset_modal.rs ---

pub fn webapp_opened_toast(loc: Locale, url: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已在浏览器打开：{}", url),
        Locale::En => format!("Opened in browser: {}", url),
    }
}

pub fn webapp_bound_url(loc: Locale, url: &str) -> String {
    match loc {
        Locale::ZhHans => format!("绑定网址：{}", url),
        Locale::En => format!("URL: {}", url),
    }
}

pub fn webapp_open_btn(loc: Locale) -> &'static str {
    pick_for(loc, "打开 ↗", "Open ↗")
}

pub fn sign_audit_running_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在体检 {} 的签名与公证…", name),
        Locale::En => format!("Verifying signature and notarization for {}…", name),
    }
}

pub fn sign_audit_result_toast(loc: Locale, name: &str, report: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{}：{}", name, report),
        Locale::En => format!("{}: {}", name, report),
    }
}

pub fn finish_active_modal_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "请先完成当前弹出的确认或授权窗口",
        "Finish the active confirmation or authorization dialog first",
    )
}

pub fn slim_confirm_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("确认瘦身「{}」？", name),
        Locale::En => format!("Slim \"{}\"?", name),
    }
}

pub fn slim_confirm_badge(loc: Locale) -> &'static str {
    pick_for(loc, "架构瘦身风险", "Slimming Risk")
}

pub fn slim_confirm_detail(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "瘦身「{}」将剥离 Universal 包中的 Intel (x86_64) 分片，并使用本地 Ad-hoc 签名重签。\n\n注意：重签会丢失原厂 Developer ID 签名、Apple 公证与部分专有 Entitlements，可能导致少数强校验应用无法启动或 iCloud/钥匙串权限失效（重签失败会自动原子回滚）。",
            name
        ),
        Locale::En => format!(
            "Slimming \"{}\" strips the Intel (x86_64) slice from this Universal binary and re-signs it locally with an Ad-hoc signature.\n\nWarning: Re-signing removes the original Developer ID signature, Apple notarization, and some entitlements. Certain strict apps may fail to launch or lose iCloud/Keychain access (failed re-signs roll back automatically).",
            name
        ),
    }
}

pub fn slim_confirm_btn(loc: Locale) -> String {
    pick_for(loc, "仍要瘦身", "Slim Anyway").into()
}

pub fn slim_running_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在瘦身 {}（剥离 x86_64 分片）…", name),
        Locale::En => format!("Slimming {} (stripping x86_64 slice)…", name),
    }
}

pub fn slim_history_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("瘦身 {}", name),
        Locale::En => format!("Slimmed {}", name),
    }
}

pub fn slim_history_detail(loc: Locale) -> String {
    pick_for(
        loc,
        "剥离 Universal 中的 x86_64 分片（已重签 Ad-hoc）",
        "Stripped x86_64 slice from Universal binary (Ad-hoc re-signed)",
    )
    .into()
}

pub fn slim_done_toast(loc: Locale, name: &str, freed: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{} 瘦身完成，释放 {}（已重签 Ad-hoc）", name, freed),
        Locale::En => format!("Slimmed {}, freed {} (Ad-hoc re-signed)", name, freed),
    }
}

pub fn slim_failed_toast(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("瘦身失败：{}", err),
        Locale::En => format!("Slimming failed: {}", err),
    }
}

pub fn reset_history_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("重置应用 {}", name),
        Locale::En => format!("Reset {}", name),
    }
}

pub fn reset_history_detail(loc: Locale, use_trash: bool, removed: usize) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => {
            format!("保留本体 · 已移入废纸篓 {} 项关联配置与缓存", removed)
        }
        (Locale::ZhHans, false) => {
            format!("保留本体 · 已永久删除 {} 项关联配置与缓存", removed)
        }
        (Locale::En, true) => {
            let noun = if removed == 1 { "item" } else { "items" };
            format!(
                "App kept · Moved {} config/cache {} to Trash",
                removed, noun
            )
        }
        (Locale::En, false) => {
            let noun = if removed == 1 { "item" } else { "items" };
            format!(
                "App kept · Permanently deleted {} config/cache {}",
                removed, noun
            )
        }
    }
}

pub fn reset_done_toast(
    loc: Locale,
    use_trash: bool,
    name: &str,
    removed: usize,
    freed: &str,
) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!(
            "已重置 {}（保留本体），已移入废纸篓 {} 项（{}）",
            name, removed, freed
        ),
        (Locale::ZhHans, false) => format!(
            "已重置 {}（保留本体），已永久删除 {} 项（{}）",
            name, removed, freed
        ),
        (Locale::En, true) => {
            let noun = if removed == 1 { "item" } else { "items" };
            format!(
                "Reset {} (app kept), moved {} {} to Trash ({})",
                name, removed, noun, freed
            )
        }
        (Locale::En, false) => {
            let noun = if removed == 1 { "item" } else { "items" };
            format!(
                "Reset {} (app kept), permanently deleted {} {} ({})",
                name, removed, noun, freed
            )
        }
    }
}

pub fn reset_modal_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("重置「{}」为初始状态？", name),
        Locale::En => format!("Reset \"{}\" to initial state?", name),
    }
}

pub fn reset_modal_desc(
    loc: Locale,
    use_trash: bool,
    name: &str,
    count: usize,
    bytes: &str,
) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!(
            "将保留 {} 本体，移入废纸篓 {} 项非共享配置与缓存（预计释放 {}）。共享数据目录会自动跳过以防影响其他应用。",
            name, count, bytes
        ),
        (Locale::ZhHans, false) => format!(
            "将保留 {} 本体，永久删除 {} 项非共享配置与缓存（预计释放 {}）。共享数据目录会自动跳过以防影响其他应用。",
            name, count, bytes
        ),
        (Locale::En, true) => {
            let noun = if count == 1 { "item" } else { "items" };
            format!(
                "{} will be kept while {} non-shared config & cache {} ({}) are moved to Trash. Shared folders are skipped automatically.",
                name, count, noun, bytes
            )
        }
        (Locale::En, false) => {
            let noun = if count == 1 { "item" } else { "items" };
            format!(
                "{} will be kept while {} non-shared config & cache {} ({}) are permanently deleted. Shared folders are skipped automatically.",
                name, count, noun, bytes
            )
        }
    }
}

pub fn reset_modal_notice(loc: Locale, use_trash: bool) -> &'static str {
    if use_trash {
        pick_for(
            loc,
            "所有配置与缓存将移入废纸篓，需要时可随时还原。",
            "All configs and caches will be moved to Trash and can be restored anytime.",
        )
    } else {
        pick_for(
            loc,
            "当前已关闭废纸篓保护：重置将直接永久删除配置与缓存，无法还原！",
            "Trash protection is off: resetting will permanently delete configs and caches and cannot be undone!",
        )
    }
}

pub fn reset_confirm_btn(loc: Locale, use_trash: bool) -> &'static str {
    if use_trash {
        pick_for(loc, "确认重置", "Reset App")
    } else {
        pick_for(loc, "确认永久重置", "Reset Permanently")
    }
}

// --- sudo_modal.rs ---

pub fn sudo_touch_id_history_title(loc: Locale, enabled: bool) -> String {
    if enabled {
        pick_for(
            loc,
            "开启 macOS sudo Touch ID 指纹授权",
            "Enabled macOS sudo Touch ID",
        )
        .into()
    } else {
        pick_for(
            loc,
            "关闭 macOS sudo Touch ID 指纹授权",
            "Disabled macOS sudo Touch ID",
        )
        .into()
    }
}

pub fn sudo_modal_title(loc: Locale) -> &'static str {
    pick_for(loc, "管理员权限授权", "Administrator Authorization")
}

pub fn sudo_zero_retention_badge(loc: Locale) -> &'static str {
    pick_for(loc, "零留存直传", "Zero-Retention")
}

pub fn sudo_subtitle_brew(loc: Locale, action_label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("Homebrew 请求系统权限以执行「{}」", action_label),
        Locale::En => format!(
            "Homebrew requires admin privileges for \"{}\"",
            action_label
        ),
    }
}

pub fn sudo_subtitle_app(loc: Locale, action_label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("AppCycle 请求系统权限以「{}」", action_label),
        Locale::En => format!("AppCycle requires admin privileges to \"{}\"", action_label),
    }
}

pub fn sudo_password_placeholder(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "输入 macOS 登录密码，按 Enter 确认…",
        "Enter macOS login password, press Enter…",
    )
}

pub fn sudo_reveal_btn(loc: Locale, reveal: bool) -> &'static str {
    if reveal {
        pick_for(loc, "隐藏", "Hide")
    } else {
        pick_for(loc, "显示", "Show")
    }
}

pub fn sudo_retry_warning(loc: Locale, attempt: u8) -> String {
    match loc {
        Locale::ZhHans => format!("验证未通过，请重新输入登录密码（第 {}/3 次尝试）", attempt),
        Locale::En => format!(
            "Authentication failed. Re-enter login password (attempt {}/3)",
            attempt
        ),
    }
}

pub fn sudo_security_note(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "密码通过本地 0700 私有套接字（校验本进程树与单会话 3 次上限）直传系统 sudo，用完即刻全容量抹零，绝不落盘。",
        "Passed directly to system sudo over a private 0700 Unix socket (process-tree verified, max 3 attempts per session), zeroed in memory immediately, never written to disk.",
    )
}

pub fn sudo_touch_id_link(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "支持指纹免密：前往「设置」开启 macOS sudo Touch ID →",
        "Use Touch ID instead: enable macOS sudo Touch ID in Settings →",
    )
}

pub fn sudo_submit_btn(loc: Locale) -> &'static str {
    pick_for(loc, "授权执行 (Enter)", "Authorize (Enter)")
}

// --- snapshot_prompt.rs ---

pub fn snapshot_failed_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{} 更新前快照未完成", name),
        Locale::En => format!("Pre-update snapshot failed for {}", name),
    }
}

pub fn snapshot_failed_detail(loc: Locale, reason: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "原因：{}\n\n若继续更新，本次升级将无法通过 APFS 历史快照一键回滚。",
            reason
        ),
        Locale::En => format!(
            "Reason: {}\n\nIf you continue, this update cannot be rolled back via an APFS snapshot.",
            reason
        ),
    }
}

pub fn snapshot_continue_btn(loc: Locale) -> String {
    pick_for(loc, "继续无快照更新", "Update Without Snapshot").into()
}

pub fn snapshot_badge(loc: Locale) -> &'static str {
    pick_for(loc, "回滚快照提示", "Snapshot Notice")
}

pub fn slim_cancelled_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已取消瘦身 {}", name),
        Locale::En => format!("Cancelled slimming {}", name),
    }
}

pub fn snapshot_osascript_prompt(loc: Locale) -> &'static str {
    const PROMPT_ZH: &str = r#"on run argv
        set appName to item 1 of argv
        set errReason to item 2 of argv
        set msg to appName & " 的快照创建失败。" & return & "原因：" & errReason & return & return & "继续后无法通过本次快照回滚。"
        set choice to display dialog msg with title "AppCycle" buttons {"取消", "继续更新"} default button "取消" cancel button "取消" with icon note giving up after 120
        if not (gave up of choice) and (button returned of choice) is "继续更新" then return "confirmed"
    end run"#;
    const PROMPT_EN: &str = r#"on run argv
        set appName to item 1 of argv
        set errReason to item 2 of argv
        set msg to "Failed to create pre-update snapshot for " & appName & "." & return & "Reason: " & errReason & return & return & "If you continue, this update cannot be rolled back via snapshot."
        set choice to display dialog msg with title "AppCycle" buttons {"Cancel", "Continue"} default button "Cancel" cancel button "Cancel" with icon note giving up after 120
        if not (gave up of choice) and (button returned of choice) is "Continue" then return "confirmed"
    end run"#;
    match loc {
        Locale::ZhHans => PROMPT_ZH,
        Locale::En => PROMPT_EN,
    }
}

// --- self_update_modal.rs ---

pub fn self_update_checking_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在检查 AppCycle 新版本…",
        "Checking for AppCycle updates…",
    )
}

pub fn self_update_found_toast(loc: Locale, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("发现 AppCycle 新版本 v{}", ver),
        Locale::En => format!("AppCycle v{} is available", ver),
    }
}

pub fn self_update_latest_toast(loc: Locale, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("AppCycle v{} 已是最新版本", ver),
        Locale::En => format!("AppCycle v{} is up to date", ver),
    }
}

pub fn self_update_preparing(loc: Locale) -> String {
    pick_for(loc, "正在准备自更新…", "Preparing update…").into()
}

pub fn self_update_relaunching(loc: Locale) -> String {
    pick_for(
        loc,
        "更新完成，正在重启 AppCycle…",
        "Update complete, relaunching AppCycle…",
    )
    .into()
}

pub fn self_update_history_title(loc: Locale, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("升级 AppCycle → v{}", ver),
        Locale::En => format!("Updated AppCycle → v{}", ver),
    }
}

pub fn self_update_history_detail(loc: Locale) -> String {
    pick_for(
        loc,
        "已通过 SHA-256 + Ed25519 离线公钥验签",
        "Verified via SHA-256 + offline Ed25519 signature",
    )
    .into()
}

pub fn self_update_relaunch_err_toast(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已更新完毕，请手动重启 AppCycle：{}", err),
        Locale::En => format!(
            "Update finished; please relaunch AppCycle manually: {}",
            err
        ),
    }
}

pub fn self_update_failed_toast(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("自更新失败：{}", err),
        Locale::En => format!("Self-update failed: {}", err),
    }
}

pub fn self_update_default_notes(loc: Locale) -> String {
    pick_for(
        loc,
        "请查看 GitHub Release 页面了解完整更新内容。",
        "View the GitHub Release page for full release notes.",
    )
    .into()
}

pub fn self_update_modal_title(loc: Locale, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("AppCycle 新版本 v{}", ver),
        Locale::En => format!("AppCycle v{} Available", ver),
    }
}

pub fn self_update_sig_badge(loc: Locale, verified: bool) -> &'static str {
    if verified {
        pick_for(
            loc,
            "SHA-256 + Ed25519 公钥验签",
            "SHA-256 + Ed25519 Verified",
        )
    } else {
        pick_for(
            loc,
            "未附带 .sig 签名（仅支持网页下载）",
            "No .sig signature (web download only)",
        )
    }
}

pub fn self_update_atomic_badge(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "原子替换 · 失败自动回滚",
        "Atomic Swap · Auto-Rollback",
    )
}

pub fn self_update_footer_note(loc: Locale, can_in_place: bool) -> &'static str {
    if can_in_place {
        pick_for(
            loc,
            "提示：公开 Release 使用 10 年期固定证书签名（同证书升级可直接继承完全磁盘访问权限）；若从 v0.1.6 及更早版本升级，首次切换后在系统设置重新确认一次权限即可。",
            "Tip: Public releases are signed with a fixed 10-year certificate so Full Disk Access carries over. Upgrading from v0.1.6 or earlier may require re-enabling permissions once in System Settings.",
        )
    } else {
        pick_for(
            loc,
            "当前运行路径不支持原地替换（或该版本未附带离线签名），可点击下方前往 GitHub 手动下载或通过 Homebrew Tap 升级。",
            "In-place update is unavailable for this install path (or missing offline signature). Download from GitHub below or upgrade via Homebrew Tap.",
        )
    }
}

pub fn self_update_skipped_toast(loc: Locale, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已跳过 AppCycle v{}", ver),
        Locale::En => format!("Skipped AppCycle v{}", ver),
    }
}

pub fn self_update_skip_btn(loc: Locale) -> &'static str {
    pick_for(loc, "跳过此版", "Skip Version")
}

pub fn self_update_github_btn(loc: Locale) -> &'static str {
    pick_for(loc, "前往 GitHub ↗", "GitHub ↗")
}

pub fn self_update_install_btn(loc: Locale, updating: bool) -> &'static str {
    if updating {
        pick_for(loc, "更新中…", "Updating…")
    } else {
        pick_for(loc, "一键更新并重启", "Update & Relaunch")
    }
}
