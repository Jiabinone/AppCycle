use appcycle_core::i18n::{AppLanguage, Locale, pick_for};

// --- 设置页头部与子标签 ---

pub fn page_title(loc: Locale) -> &'static str {
    pick_for(loc, "设置", "Settings")
}

pub fn btn_migration(loc: Locale) -> &'static str {
    pick_for(loc, "换机迁移", "Migration")
}

pub fn subtitle_default_apps(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "管理常用文件类型与协议的默认打开方式",
        "Manage default apps for common file types and URL schemes",
    )
}

pub fn subtitle_security_audit(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "全机应用签名、Apple 公证、隐私权限声明与重复安装副本审计",
        "Audit app signatures, Apple notarization, privacy entitlements, and duplicate installs",
    )
}

pub fn subtitle_persisted_to(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("配置自动持久化保存至 {}", path),
        Locale::En => format!("Preferences saved automatically to {}", path),
    }
}

pub fn path_unavailable(loc: Locale) -> &'static str {
    pick_for(loc, "不可用", "Unavailable")
}

pub fn tab_general(loc: Locale) -> &'static str {
    pick_for(loc, "常规与安全设置", "General & Security")
}

pub fn tab_default_apps(loc: Locale) -> &'static str {
    pick_for(loc, "默认打开方式", "Default Apps")
}

pub fn tab_security_audit(loc: Locale) -> &'static str {
    pick_for(loc, "安全与隐私审计", "Security Audit")
}

// --- 界面语言设置（语种自称固定不翻译，防误切迷路） ---

pub fn language_title(loc: Locale) -> &'static str {
    pick_for(loc, "界面语言", "Interface Language")
}

pub fn language_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "切换主窗口、菜单栏托盘与后续系统通知语言，即时生效无需重启。",
        "Switch language for main window, menu bar tray, and notifications immediately without restarting.",
    )
}

pub fn language_option_label(opt: AppLanguage, current_loc: Locale) -> &'static str {
    match opt {
        AppLanguage::System => pick_for(current_loc, "跟随系统", "Follow System"),
        AppLanguage::ZhHans => "简体中文",
        AppLanguage::En => "English",
    }
}

pub fn language_switched_toast(opt: AppLanguage, active_loc: Locale) -> String {
    let label = language_option_label(opt, active_loc);
    match active_loc {
        Locale::ZhHans => format!("界面语言已切换为「{}」", label),
        Locale::En => format!("Language switched to {}", label),
    }
}

// --- 分组标题 ---

pub fn group_general(loc: Locale) -> &'static str {
    pick_for(loc, "常规与外观", "General & Appearance")
}

pub fn group_safety(loc: Locale) -> &'static str {
    pick_for(loc, "安全与卸载保护", "Safety & Uninstall Protection")
}

pub fn group_scan(loc: Locale) -> &'static str {
    pick_for(loc, "扫描范围与过滤", "Scanning & Updates")
}

pub fn group_shortcuts(loc: Locale) -> &'static str {
    pick_for(loc, "键盘快捷键", "Keyboard Shortcuts")
}

// --- 分组 1：常规与外观 ---

pub fn dark_mode_title(loc: Locale) -> &'static str {
    pick_for(loc, "深色外观", "Dark Appearance")
}

pub fn dark_mode_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "切换深色 / 浅色界面主题，并同步切换配套 App 图标。",
        "Switch between dark and light themes along with the matching app icon.",
    )
}

pub fn auto_scan_title(loc: Locale) -> &'static str {
    pick_for(loc, "启动时自动扫描本机应用", "Auto-scan apps on launch")
}

pub fn auto_scan_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "打开 AppCycle 后立即在后台扫描应用、残留与更新状态。",
        "Scan installed apps, residuals, and updates in the background on startup.",
    )
}

pub fn login_item_title(loc: Locale) -> &'static str {
    pick_for(loc, "登录 macOS 时自动启动", "Launch at login")
}

pub fn login_item_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "通过用户 LaunchAgent 在登录后自动启动 AppCycle。",
        "Start AppCycle automatically via a user LaunchAgent after login.",
    )
}

pub fn login_item_toast(loc: Locale, enabled: bool) -> &'static str {
    if enabled {
        pick_for(loc, "已开启登录 macOS 自动启动", "Launch at login enabled")
    } else {
        pick_for(loc, "已关闭登录 macOS 自动启动", "Launch at login disabled")
    }
}

pub fn menubar_title(loc: Locale) -> &'static str {
    pick_for(loc, "常驻菜单栏图标", "Keep icon in menu bar")
}

pub fn menubar_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "在顶部菜单栏常驻图标：左键打开快捷状态面板，右键展开精简菜单。",
        "Show a persistent menu bar icon: left-click for quick panel, right-click for menu.",
    )
}

pub fn menubar_enabled_toast(loc: Locale) -> &'static str {
    pick_for(loc, "已开启顶部菜单栏常驻图标", "Menu bar icon enabled")
}

pub fn menubar_disabled_toast(loc: Locale) -> &'static str {
    pick_for(loc, "已关闭菜单栏图标", "Menu bar icon disabled")
}

// --- 分组 2：安全与卸载保护 ---

pub fn use_trash_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "默认移入废纸篓（推荐）",
        "Move to Trash by default (recommended)",
    )
}

pub fn use_trash_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "开启时可随时从废纸篓还原；关闭时需二次确认，删除操作将直接永久删除。",
        "Restore deleted items from Trash anytime. Disabling requires confirmation and deletes permanently.",
    )
}

pub fn tag_protected(loc: Locale) -> &'static str {
    pick_for(loc, "保护中", "Protected")
}

pub fn tag_permanent_delete(loc: Locale) -> &'static str {
    pick_for(loc, "永久删除模式", "Permanent Delete")
}

pub fn use_trash_reenabled_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已重新开启废纸篓保护模式",
        "Trash protection re-enabled",
    )
}

pub fn confirm_uninstall_title(loc: Locale) -> &'static str {
    pick_for(loc, "卸载前弹出二次确认", "Confirm before uninstalling")
}

pub fn confirm_uninstall_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "卸载应用前先展示主程序大小、Bundle ID 与勾选残留清单。",
        "Show app size, bundle ID, and selected residual files before uninstalling.",
    )
}

pub fn watch_trash_title(loc: Locale) -> &'static str {
    pick_for(loc, "监听废纸篓残留提醒", "Watch Trash for residuals")
}

pub fn watch_trash_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当你手动把 App 拖进废纸篓时，自动通知并提示一并清理残留。",
        "Notify and offer to clean leftover files when you drag an app to the Trash.",
    )
}

pub fn watch_trash_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已保存废纸篓监听偏好",
        "Trash watcher preference saved",
    )
}

pub fn sudo_touch_id_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "macOS sudo Touch ID 指纹免密授权",
        "Touch ID for sudo authorization",
    )
}

pub fn sudo_touch_id_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "启用官方 /etc/pam.d/sudo_local (pam_tid.so)；开启后 Homebrew 系统级包升级与终端 sudo 均可直接按指纹通过，未按指纹时自动回退 AppCycle 内置授权框。",
        "Enables /etc/pam.d/sudo_local (pam_tid.so) so Homebrew and terminal sudo use Touch ID, falling back to AppCycle's prompt when skipped.",
    )
}

pub fn sudo_touch_id_tag_on(loc: Locale) -> &'static str {
    pick_for(loc, "指纹已启用", "Enabled")
}

pub fn protect_sys_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "保护系统应用与 com.apple.* 服务",
        "Protect system apps & com.apple.* services",
    )
}

pub fn protect_sys_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "白名单锁定 /System/、Safari 与 Apple 核心守护进程，禁止卸载。",
        "Keep /System/, Safari, and core Apple daemons locked from uninstallation.",
    )
}

pub fn protect_sys_tag(loc: Locale) -> &'static str {
    pick_for(loc, "安全底线", "Safety Lock")
}

pub fn protect_sys_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "系统核心白名单为安全底线，不可关闭",
        "Core system protection cannot be disabled",
    )
}

// --- 分组 3：扫描范围与过滤 ---

pub fn offline_mode_title(loc: Locale) -> &'static str {
    pick_for(loc, "离线模式", "Offline mode")
}

pub fn offline_mode_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "暂停查新，搜索仅用本地缓存",
        "Pause update checks and search local caches only.",
    )
}

pub fn auto_check_title(loc: Locale) -> &'static str {
    pick_for(loc, "后台定时检测更新", "Scheduled update checks")
}

pub fn auto_check_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "仅静默检测 Homebrew / App Store / Sparkle 等更新源，不重扫全盘大目录。",
        "Silently checks Homebrew, App Store, Sparkle, and other feeds without rescanning large folders.",
    )
}

pub fn auto_check_option(loc: Locale, hrs: u64) -> &'static str {
    match hrs {
        0 => pick_for(loc, "关闭", "Off"),
        2 => pick_for(loc, "2 小时", "2h"),
        6 => pick_for(loc, "6 小时", "6h"),
        _ => pick_for(loc, "每天", "Daily"),
    }
}

pub fn auto_check_toast(loc: Locale, hrs: u64) -> String {
    if hrs == 0 {
        pick_for(
            loc,
            "已关闭后台定时检测更新",
            "Scheduled update checks disabled",
        )
        .to_string()
    } else {
        match loc {
            Locale::ZhHans => format!("已设为每 {} 小时后台静默检测更新", hrs),
            Locale::En => format!("Scheduled silent update checks every {}h", hrs),
        }
    }
}

pub fn notify_updates_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "发现新更新时发送系统通知",
        "Notify when new updates are found",
    )
}

pub fn notify_updates_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "仅对尚未通知过的未忽略新版本提醒一次，绝不重复刷屏。",
        "Sends one notification per new unignored version with no repeat spam.",
    )
}

pub fn tag_native_notif(loc: Locale) -> &'static str {
    pick_for(loc, "原生通知", "Native")
}

pub fn deep_pro_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "深度专业模式（深层全盘关联扫描）",
        "Deep Pro Mode (extended residual scan)",
    )
}

pub fn deep_pro_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "额外索引 Group Containers、Application Scripts、HTTPStorages、WebKit、Cookies、ByHost 及 /Library 系统级目录（系统级与共享容器默认不自动勾选）。",
        "Also indexes Group Containers, Application Scripts, HTTPStorages, WebKit, Cookies, ByHost, and /Library (unchecked by default).",
    )
}

pub fn deep_pro_toast(loc: Locale, enabled: bool) -> &'static str {
    if enabled {
        pick_for(
            loc,
            "已开启深度专业模式，点击右上角「立即重新扫描」生效",
            "Deep Pro Mode enabled — rescan to apply",
        )
    } else {
        pick_for(loc, "已关闭深度专业模式", "Deep Pro Mode disabled")
    }
}

pub fn scan_sys_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "扫描 /System/Applications 系统应用",
        "Scan /System/Applications system apps",
    )
}

pub fn scan_sys_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "关闭后列表更清爽，只展示你安装的第三方软件。",
        "Turn off to show only third-party apps you installed.",
    )
}

pub fn tag_rescan(loc: Locale) -> &'static str {
    pick_for(loc, "需重扫", "Rescan")
}

pub fn saved_rescan_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已保存，点击右上角「立即重新扫描」生效",
        "Saved — click Rescan to apply",
    )
}

pub fn scan_brew_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "检测 Homebrew 更新（brew outdated）",
        "Check Homebrew updates (brew outdated)",
    )
}

pub fn scan_brew_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "关闭可显著加快扫描速度，适合离线或未使用 Homebrew 的环境。",
        "Disable to speed up scans when offline or not using Homebrew.",
    )
}

pub fn scan_brew_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已保存 Homebrew 检测开关",
        "Homebrew check preference saved",
    )
}

pub fn scan_dmg_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "扫描 Downloads 安装包（.dmg / .pkg / .iso）",
        "Scan Downloads installers (.dmg / .pkg / .iso)",
    )
}

pub fn scan_dmg_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "在「深度清理」中识别下载目录里安装完遗留的大体积安装包。",
        "Detect leftover installers inside ~/Downloads under Cleanup.",
    )
}

pub fn scan_dmg_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已保存安装包扫描开关",
        "Installer scan preference saved",
    )
}

pub fn scan_dev_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "扫描开发者缓存（Cargo / npm / CocoaPods）",
        "Scan developer caches (Cargo / npm / CocoaPods)",
    )
}

pub fn scan_dev_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "若担心误删本地构建依赖，可关闭此项以仅扫描系统与 Xcode 缓存。",
        "Disable to scan only system and Xcode caches.",
    )
}

pub fn scan_dev_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已保存开发缓存扫描开关",
        "Developer cache preference saved",
    )
}

pub fn auto_backup_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "更新前自动创建 APFS CoW 快照备份",
        "Auto-create APFS CoW backup before update",
    )
}

pub fn auto_backup_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "备份失败时暂停更新",
        "Pause update if snapshot creation fails.",
    )
}

pub fn toolchain_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "检测多语言全局工具链更新（Rustup / Cargo / Node / NVM / pnpm / Bun / uv / pipx / Go / gh）",
        "Check global toolchain updates (Rustup / Cargo / Node / NVM / pnpm / Bun / uv / pipx / Go / gh)",
    )
}

pub fn toolchain_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "直读本机全局工具元数据并向官方公开 Registry / GitHub Releases 查询版本（自动跳过私有源与本地 link 包）。",
        "Reads local tool metadata and queries official public registries or GitHub Releases (skips private registries and linked packages).",
    )
}

pub fn tag_optional(loc: Locale) -> &'static str {
    pick_for(loc, "可选", "Optional")
}

pub fn toolchain_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已保存开发工具链检测开关，重扫后生效",
        "Toolchain check preference saved — rescan to apply",
    )
}

pub fn mem_alert_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "统一内存压力临界提醒",
        "Critical memory pressure alerts",
    )
}

pub fn mem_alert_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "待机零轮询进程表，仅低频探测内核内存水位；进入红色临界压力时发送防刷屏提醒。",
        "Low-overhead kernel memory check while idle; sends throttled alerts on critical memory pressure.",
    )
}

pub fn tag_low_power(loc: Locale) -> &'static str {
    pick_for(loc, "低功耗", "Low Power")
}

// --- CLI 伴侣行 ---

pub fn cli_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "无头命令行伴侣 (appcycle CLI)",
        "Headless CLI companion (appcycle CLI)",
    )
}

pub fn cli_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "支持 appcycle scan / updates / adopt / purge / export brewfile / space --json，零弹窗无头执行。",
        "Run appcycle scan / updates / adopt / purge / export brewfile / space --json with zero prompts.",
    )
}

pub fn cli_copy_btn(loc: Locale) -> &'static str {
    pick_for(loc, "复制 CLI 链接命令", "Copy CLI Link Command")
}

pub fn cli_copied_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已复制 CLI 链接命令到剪贴板，粘贴至终端即可全局使用 appcycle",
        "Copied CLI symlink command. Paste it in Terminal to enable appcycle globally.",
    )
}

// --- 维护与关于卡片 ---

pub fn icon_cache_path_label(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "图标缓存目录：~/Library/Caches/com.appcycle.desktop/icons",
        "Icon cache: ~/Library/Caches/com.appcycle.desktop/icons",
    )
}

pub fn self_update_checking(loc: Locale) -> &'static str {
    pick_for(loc, "检查中…", "Checking…")
}

pub fn self_update_found(loc: Locale, version: &str) -> String {
    match loc {
        Locale::ZhHans => format!("发现 v{}", version),
        Locale::En => format!("v{} available", version),
    }
}

pub fn self_update_check_btn(loc: Locale) -> &'static str {
    pick_for(loc, "检查更新", "Check Updates")
}

pub fn clear_icon_cache_btn(loc: Locale) -> &'static str {
    pick_for(loc, "清空图标缓存", "Clear Icon Cache")
}

pub fn clear_icon_cache_toast(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已清理 {} 个缓存图标文件", count),
        Locale::En => {
            let noun = if count == 1 { "icon" } else { "icons" };
            format!("Cleared {} cached {}", count, noun)
        }
    }
}

pub fn reset_all_btn(loc: Locale) -> &'static str {
    pick_for(loc, "恢复默认", "Reset Defaults")
}

pub fn reset_all_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已恢复全部默认设置",
        "All settings restored to defaults",
    )
}

// --- 快捷键设置区 ---

pub fn shortcuts_enable_title(loc: Locale) -> &'static str {
    pick_for(loc, "启用应用内快捷键", "Enable in-app shortcuts")
}

pub fn shortcuts_enable_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "关闭后将忽略 ⌘F / ⌘R / ⌘1~7 / ↑↓ 等快捷键（保留搜索框基础编辑）。",
        "Disables ⌘F / ⌘R / ⌘1~7 / ↑↓ shortcuts (keeps basic text editing).",
    )
}

pub fn shortcuts_enable_tag(loc: Locale) -> &'static str {
    pick_for(loc, "支持 ⌘/ 速查", "⌘/ cheat sheet")
}

pub fn shortcut_search_title(loc: Locale) -> &'static str {
    pick_for(loc, "聚焦并全选搜索框", "Focus & select search box")
}

pub fn shortcut_search_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "点击右侧键帽可录制新快捷键。",
        "Click the keycap to record a new shortcut.",
    )
}

pub fn shortcut_rescan_title(loc: Locale) -> &'static str {
    pick_for(loc, "重新扫描本机应用", "Rescan installed apps")
}

pub fn shortcut_rescan_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "触发全量扫描与更新检测。",
        "Run a full scan and update check.",
    )
}

pub fn shortcut_settings_title(loc: Locale) -> &'static str {
    pick_for(loc, "打开设置页面", "Open Settings")
}

pub fn shortcut_settings_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "从任意页面快速进入设置。",
        "Jump to Settings from any view.",
    )
}

pub fn shortcut_press_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "请按下新的 ⌘ + 键位（按 Esc 取消录制）",
        "Press a new ⌘ + key combination (Esc to cancel)",
    )
}

pub fn shortcut_recording(loc: Locale) -> &'static str {
    pick_for(loc, "按下 ⌘ + 键…", "Press ⌘ + key…")
}

pub fn keycap_switch_pages(loc: Locale) -> &'static str {
    pick_for(loc, "⌘ 1~7 切页", "⌘ 1~7 Switch")
}

pub fn keycap_cheat_sheet(loc: Locale) -> &'static str {
    pick_for(loc, "⌘ / 速查", "⌘ / Help")
}

pub fn keycap_select_app(loc: Locale) -> &'static str {
    pick_for(loc, "↑ / ↓ 选应用", "↑ / ↓ Select")
}

pub fn keycap_esc(loc: Locale) -> &'static str {
    pick_for(loc, "Esc 取消/清空", "Esc Cancel/Clear")
}

pub fn btn_open_cheat_sheet(loc: Locale) -> &'static str {
    pick_for(loc, "打开速查", "Cheat Sheet")
}

pub fn btn_restore_shortcuts(loc: Locale) -> &'static str {
    pick_for(loc, "恢复默认", "Reset")
}

pub fn shortcuts_reset_toast(loc: Locale) -> &'static str {
    pick_for(loc, "已恢复默认快捷键", "Default shortcuts restored")
}

// --- 永久删除确认弹窗 ---

pub fn disable_trash_title(loc: Locale) -> &'static str {
    pick_for(loc, "确认关闭废纸篓保护？", "Disable Trash protection?")
}

pub fn disable_trash_body(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "关闭后，卸载应用、清理缓存与安装包将直接永久删除文件，无法从废纸篓还原。系统核心白名单仍会保持锁定。",
        "Uninstalling apps and cleaning caches or installers will permanently delete files with no Trash recovery. Core system apps remain protected.",
    )
}

pub fn disable_trash_warn(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "提示：若无特殊释放空间需求，建议保持开启废纸篓保护，随时可在设置中重新打开。",
        "Tip: Keep Trash protection enabled unless you need immediate disk space. You can re-enable it anytime in Settings.",
    )
}

pub fn disable_trash_keep(loc: Locale) -> &'static str {
    pick_for(loc, "保持开启（推荐）", "Keep Enabled (Recommended)")
}

pub fn disable_trash_confirm(loc: Locale) -> &'static str {
    pick_for(loc, "确认永久删除模式", "Enable Permanent Delete")
}

pub fn disable_trash_toast(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已切换为永久删除模式，删除操作将无法还原",
        "Switched to permanent delete mode — deletions cannot be undone",
    )
}
