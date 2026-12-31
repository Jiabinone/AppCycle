//! 更新中心与发现页文案（Ticket 03）。

use appcycle_core::UpdateSource;
use appcycle_core::discover::DiscoverSource;
use appcycle_core::i18n::{Locale, pick_for};

macro_rules! tr_u {
    ($name:ident, $zh:literal, $en:literal) => {
        pub fn $name(loc: Locale) -> &'static str {
            pick_for(loc, $zh, $en)
        }
    };
}

macro_rules! tr_fmt {
    ($name:ident($($arg:ident: $ty:ty),*), $zh:literal, $en:literal) => {
        pub fn $name(loc: Locale, $($arg: $ty),*) -> String {
            if loc == Locale::ZhHans { format!($zh) } else { format!($en) }
        }
    };
}

// --- 更新中心头部与按钮 ---

tr_u!(page_title, "软件更新", "Updates");

pub fn btn_check_updates(loc: Locale, checking: bool) -> &'static str {
    if checking {
        pick_for(loc, "↻ 检测更新中…", "↻ Checking…")
    } else {
        pick_for(loc, "↻ 检查更新", "↻ Check for Updates")
    }
}

pub fn btn_update_all_label(
    loc: Locale,
    batch: Option<(usize, usize)>,
    upgrading_all: bool,
    brew_count: usize,
    offline: bool,
    visible_empty: bool,
) -> String {
    if let Some((cur, total)) = batch {
        match loc {
            Locale::ZhHans => format!("批量升级中 ({}/{})…", cur, total),
            Locale::En => format!("Upgrading ({}/{})…", cur, total),
        }
    } else if upgrading_all {
        pick_for(loc, "批量升级中…", "Upgrading…").to_string()
    } else if brew_count > 0 {
        match loc {
            Locale::ZhHans => format!("升级全部 Homebrew ({})", brew_count),
            Locale::En => format!("Upgrade All Homebrew ({})", brew_count),
        }
    } else if offline {
        pick_for(loc, "离线模式", "Offline").to_string()
    } else if visible_empty {
        pick_for(loc, "已是最新", "Up to Date").to_string()
    } else {
        pick_for(loc, "仅支持 Homebrew 批量升级", "Homebrew Batch Only").to_string()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn updates_subtitle(
    loc: Locale,
    offline: bool,
    checking_updates: bool,
    update_check_label: &str,
    scanning: bool,
    scan_progress_label: &str,
    visible_len: usize,
    brew_count: usize,
    appstore_count: usize,
    sparkle_count: usize,
    toolchain_count: usize,
    ignored_total: usize,
) -> String {
    if offline {
        return pick_for(loc, "联网检测已暂停", "Online checks paused").to_string();
    }
    if checking_updates {
        return match loc {
            Locale::ZhHans => format!("正在检测可用更新 · {}", update_check_label),
            Locale::En => format!("Checking for updates · {}", update_check_label),
        };
    }
    if scanning {
        return match loc {
            Locale::ZhHans => format!("正在扫描本机与远端更新 · {}", scan_progress_label),
            Locale::En => format!("Scanning local & remote updates · {}", scan_progress_label),
        };
    }
    if visible_len == 0 {
        if ignored_total > 0 {
            return match loc {
                Locale::ZhHans => format!("无待更新项（已忽略 {} 条更新规则）", ignored_total),
                Locale::En => {
                    let noun = if ignored_total == 1 { "rule" } else { "rules" };
                    format!("No updates ({} ignored {})", ignored_total, noun)
                }
            };
        }
        return pick_for(
            loc,
            "所有已检测的软件均已是最新版本",
            "All checked software is up to date",
        )
        .to_string();
    }
    let mut parts = Vec::new();
    if brew_count > 0 {
        parts.push(format!("Homebrew {}", brew_count));
    }
    if appstore_count > 0 {
        parts.push(format!("App Store {}", appstore_count));
    }
    if sparkle_count > 0 {
        parts.push(format!("Sparkle {}", sparkle_count));
    }
    if toolchain_count > 0 {
        parts.push(match loc {
            Locale::ZhHans => format!("开发工具链 {}", toolchain_count),
            Locale::En => format!("Toolchains {}", toolchain_count),
        });
    }
    if ignored_total > 0 {
        parts.push(match loc {
            Locale::ZhHans => format!("已忽略 {}", ignored_total),
            Locale::En => format!("Ignored {}", ignored_total),
        });
    }
    match loc {
        Locale::ZhHans => format!("共检测到 {} 项可更新（{}）", visible_len, parts.join(" · ")),
        Locale::En => {
            let noun = if visible_len == 1 {
                "update"
            } else {
                "updates"
            };
            format!("{} {} available ({})", visible_len, noun, parts.join(" · "))
        }
    }
}

pub fn tab_ignored(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已忽略 ({})", count),
        Locale::En => format!("Ignored ({})", count),
    }
}

pub fn updates_empty_state(
    loc: Locale,
    offline: bool,
    checking_now: bool,
    filter: UpdateSource,
    mas_installed: bool,
    check_toolchain: bool,
    toolchain_pkgs: usize,
) -> &'static str {
    if offline {
        return pick_for(loc, "暂无缓存更新", "No cached updates");
    }
    if checking_now {
        return pick_for(
            loc,
            "正在并发检测 Homebrew、Sparkle、App Store、官方源与多语言开发工具链，请稍候…",
            "Checking Homebrew, Sparkle, App Store, official feeds, and dev toolchains…",
        );
    }
    match filter {
        UpdateSource::All => pick_for(
            loc,
            "当前所有检测源均无待更新软件",
            "No updates available from any source",
        ),
        UpdateSource::Homebrew => pick_for(
            loc,
            "没有待更新的 Homebrew 软件",
            "No Homebrew updates available",
        ),
        UpdateSource::AppStore => {
            if mas_installed {
                pick_for(
                    loc,
                    "本机所有 App Store 软件均已是最新版本（已启用 mas 原生引擎）",
                    "All App Store apps are up to date (mas enabled)",
                )
            } else {
                pick_for(
                    loc,
                    "当前未检测到独立 Mac App Store 软件更新",
                    "No standalone Mac App Store updates found",
                )
            }
        }
        UpdateSource::Sparkle => pick_for(
            loc,
            "没有待更新的 Sparkle / 直链应用",
            "No Sparkle or direct-download updates available",
        ),
        UpdateSource::Toolchain => {
            if !check_toolchain {
                pick_for(
                    loc,
                    "请点击上方「一键开启并立即检测」启用多语言开发工具链检测",
                    "Click \"Enable & Check Now\" above to scan dev toolchains",
                )
            } else if toolchain_pkgs > 0 {
                pick_for(
                    loc,
                    "本机已纳管的全部全局开发工具链均已是最新版本",
                    "All managed global dev toolchains are up to date",
                )
            } else {
                pick_for(
                    loc,
                    "未在本机检测到已安装的全局开发工具",
                    "No installed global dev tools detected",
                )
            }
        }
    }
}

// --- 更新行操作与提示 ---

tr_u!(btn_skip_version, "跳过此版", "Skip");
tr_fmt!(
    history_skip_title(name: &str, ver: &str),
    "跳过 {name} 版本 {ver}",
    "Skipped {name} v{ver}"
);
tr_u!(
    history_skip_detail,
    "后续发布更高版本时将重新提醒",
    "Will remind again when a newer version is released"
);
tr_fmt!(
    toast_skipped_version(name: &str, ver: &str),
    "已跳过 {name} v{ver}",
    "Skipped {name} v{ver}"
);
tr_u!(btn_ignore, "忽略", "Ignore");
tr_fmt!(
    history_ignore_title(name: &str),
    "忽略 {name} 更新",
    "Ignored updates for {name}"
);
tr_u!(
    history_ignore_detail,
    "可在「软件更新 → 已忽略」随时恢复",
    "Restore anytime under Updates → Ignored"
);
tr_fmt!(
    toast_ignored_app(name: &str),
    "已永久忽略 {name} 更新",
    "Permanently ignored updates for {name}"
);
tr_u!(btn_browser_download, "浏览器下载", "Download");
tr_fmt!(
    toast_opened_browser(name: &str),
    "已在浏览器打开 {name} 下载链接",
    "Opened download link for {name} in browser"
);
tr_u!(btn_open_store, "打开商店", "Open Store");
tr_fmt!(
    toast_opened_store(name: &str),
    "已打开 App Store 更新 {name}",
    "Opened App Store to update {name}"
);

pub fn btn_row_update(
    loc: Locale,
    updating: bool,
    is_appstore: bool,
    can_mas: bool,
    is_sparkle: bool,
) -> &'static str {
    if updating {
        pick_for(loc, "更新中…", "Updating…")
    } else if is_appstore {
        if can_mas {
            pick_for(loc, "一键升级", "Upgrade")
        } else {
            pick_for(loc, "前往商店", "Open Store")
        }
    } else if is_sparkle {
        pick_for(loc, "一键更新", "Update")
    } else {
        pick_for(loc, "立即升级", "Upgrade")
    }
}

// --- 更新执行与 mas / Sparkle / Homebrew 操作 ---

tr_u!(
    toast_offline_mas,
    "当前处于离线模式，请关闭离线模式后再安装 mas",
    "Offline mode is enabled; disable it before installing mas"
);
tr_u!(
    toast_installing_mas,
    "正在通过 Homebrew 安装 mas CLI…",
    "Installing mas CLI via Homebrew…"
);
tr_u!(
    history_install_mas_title,
    "安装 mas (Mac App Store CLI)",
    "Installed mas (Mac App Store CLI)"
);
tr_u!(
    history_install_mas_detail,
    "来源：Homebrew Formula · 已启用原生 App Store 更新检测",
    "Source: Homebrew Formula · Native App Store update detection enabled"
);
tr_u!(
    toast_mas_cmd_copied,
    "已复制 `brew install mas`，在终端执行完成后点击「重新检测」即可启用",
    "Copied `brew install mas`. Run it in Terminal, then click Recheck"
);
tr_u!(
    toast_mas_cmd_copy_failed,
    "复制失败，请在终端手动运行：brew install mas",
    "Copy failed. Run manually in Terminal: brew install mas"
);
tr_u!(
    toast_mas_detected,
    "已检测到 mas CLI，正在刷新 App Store 更新…",
    "mas CLI detected, refreshing App Store updates…"
);
tr_u!(
    toast_mas_not_found,
    "尚未检测到 mas（期望位于 /opt/homebrew/bin/mas 或 /usr/local/bin/mas）",
    "mas not found (expected at /opt/homebrew/bin/mas or /usr/local/bin/mas)"
);
tr_u!(
    progress_mas_upgrading,
    "正在调用 mas 升级 App Store 应用…",
    "Upgrading App Store app via mas…"
);
tr_fmt!(
    history_upgrade_ver(name: &str, ver: &str),
    "升级 {name} → {ver}",
    "Upgraded {name} → {ver}"
);
tr_u!(
    history_source_mas,
    "来源：Mac App Store (mas)",
    "Source: Mac App Store (mas)"
);
tr_fmt!(
    toast_mas_upgraded(name: &str, ver: &str),
    "{name} 已通过 mas 升级至 {ver}！",
    "{name} upgraded to {ver} via mas"
);

pub fn toast_mas_fallback_store(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!(
            "系统要求在 App Store 确认授权，已打开 {} 更新页，完成后列表将自动刷新",
            name
        ),
        Locale::En => format!(
            "macOS requires confirmation in App Store. Opened {} update page; list will refresh automatically",
            name
        ),
    }
}

pub fn toast_store_opened_watch(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已打开 Mac App Store 更新 {}，完成后列表将自动刷新", name),
        Locale::En => format!(
            "Opened Mac App Store for {}; list will refresh automatically",
            name
        ),
    }
}

pub fn toast_no_direct_installer(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "该应用未提供直链安装包，请直接在应用内检查更新",
        "No direct installer available; please update inside the app",
    )
}

pub fn progress_prepare_download(loc: Locale) -> &'static str {
    pick_for(loc, "准备下载更新…", "Preparing download…")
}

pub fn history_auto_update_title(loc: Locale, name: &str, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("自动更新 {} → {}", name, ver),
        Locale::En => format!("Updated {} → {}", name, ver),
    }
}

pub fn history_source_direct(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "来源：直链更新（已校验开发者签名与公证）",
        "Source: Direct download (signature & notarization verified)",
    )
}

pub fn toast_auto_updated(loc: Locale, name: &str, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{} 已自动更新至 {}！", name, ver),
        Locale::En => format!("{} updated to {}", name, ver),
    }
}

pub fn toast_auto_update_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("自动更新失败：{}", err),
        Locale::En => format!("Update failed: {}", err),
    }
}

pub fn progress_prepare_brew_upgrade(loc: Locale) -> &'static str {
    pick_for(loc, "准备执行 brew upgrade…", "Preparing brew upgrade…")
}

pub fn history_upgrade_pkg(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("升级 {}", name),
        Locale::En => format!("Upgraded {}", name),
    }
}

pub fn history_source_homebrew(loc: Locale) -> &'static str {
    pick_for(loc, "来源：Homebrew", "Source: Homebrew")
}

pub fn toast_upgrade_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("升级失败：{}", err),
        Locale::En => format!("Upgrade failed: {}", err),
    }
}

// --- 更新中心横幅（mas / 工具链） ---

pub fn btn_mas_action(loc: Locale, installing: bool, has_brew: bool) -> &'static str {
    if installing {
        pick_for(loc, "正在安装 mas…", "Installing mas…")
    } else if has_brew {
        pick_for(loc, "一键安装 mas", "Install mas")
    } else {
        pick_for(loc, "复制 brew install mas", "Copy brew install mas")
    }
}

pub fn toolchain_overview_title(loc: Locale, eco_count: usize, pkg_total: usize) -> String {
    if pkg_total > 0 {
        match loc {
            Locale::ZhHans => format!(
                "本机已纳管 {} 类开发生态 · 共 {} 款全局 CLI 工具",
                eco_count, pkg_total
            ),
            Locale::En => {
                let eco_n = if eco_count == 1 {
                    "ecosystem"
                } else {
                    "ecosystems"
                };
                let tool_n = if pkg_total == 1 { "tool" } else { "tools" };
                format!(
                    "{} dev {} · {} global CLI {} managed",
                    eco_count, eco_n, pkg_total, tool_n
                )
            }
        }
    } else {
        pick_for(
            loc,
            "开发工具链更新检测已启用",
            "Dev Toolchain Update Checks Enabled",
        )
        .to_string()
    }
}

// --- 已忽略更新列表 ---

pub fn rule_skipped_ver(loc: Locale, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已跳过版本 {}", ver),
        Locale::En => format!("Skipped v{}", ver),
    }
}

pub fn toast_restored_ignore(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已恢复 {} 的更新提醒", name),
        Locale::En => format!("Restored update alerts for {}", name),
    }
}

// --- 发现页 ---

pub fn discover_brew_hub_title(loc: Locale) -> &'static str {
    pick_for(loc, "发现与 Homebrew 管理", "Discover & Homebrew")
}

pub fn discover_brew_hub_subtitle(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "多源发现新软件 · 深度管理 Homebrew 主动包、孤儿依赖、下载缓存与后台服务",
        "Discover software from multiple sources · Manage Homebrew leaves, orphans, cache & services",
    )
}

pub fn discover_search_placeholder(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "搜索 Cask 应用、CLI 工具、GitHub 开源项目或自定义源…",
        "Search Casks, CLI formulas, GitHub projects, or custom sources…",
    )
}

pub fn toast_offline_enabled(loc: Locale) -> &'static str {
    pick_for(loc, "离线模式已开启", "Offline mode is enabled")
}

pub fn toast_refreshing_catalog(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在强制刷新 Homebrew 目录缓存…",
        "Refreshing Homebrew catalog cache…",
    )
}

pub fn toast_catalog_updated(loc: Locale, casks: usize, formulas: usize) -> String {
    match loc {
        Locale::ZhHans => format!("目录已更新：{} 款 Cask · {} 款 CLI 工具", casks, formulas),
        Locale::En => format!("Catalog updated: {} Casks · {} Formulas", casks, formulas),
    }
}

pub fn btn_refresh_catalog(loc: Locale) -> &'static str {
    pick_for(loc, "刷新目录", "Refresh")
}

pub fn btn_manage_custom_sources(loc: Locale) -> &'static str {
    pick_for(loc, "管理自定义源", "Custom Sources")
}

pub fn label_hot_keywords(loc: Locale) -> &'static str {
    pick_for(loc, "热搜:", "Trending:")
}

pub fn btn_search(loc: Locale, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "搜索中…", "Searching…")
    } else {
        pick_for(loc, "搜索", "Search")
    }
}

pub fn discover_title(loc: Locale) -> &'static str {
    pick_for(loc, "发现软件", "Discover")
}

pub fn discover_subtitle(loc: Locale, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "多源聚合：Homebrew Cask / CLI Formula / GitHub Releases / 自定义源 · 当前 {} 项",
            total
        ),
        Locale::En => {
            let noun = if total == 1 { "item" } else { "items" };
            format!(
                "Homebrew Cask · CLI Formula · GitHub Releases · Custom · {} {}",
                total, noun
            )
        }
    }
}

pub fn discover_loading(loc: Locale) -> &'static str {
    pick_for(loc, "正在加载软件目录…", "Loading software catalog…")
}

pub fn discover_empty(loc: Locale, source: DiscoverSource, query_empty: bool) -> &'static str {
    match source {
        DiscoverSource::Custom => pick_for(
            loc,
            "暂无匹配自定义源，点击右上角「管理自定义源」编辑、导入或导出",
            "No matching custom sources. Click \"Custom Sources\" above to add or import.",
        ),
        _ if query_empty => pick_for(
            loc,
            "点击下方按钮加载精选软件目录",
            "Click below to load the featured catalog",
        ),
        _ => pick_for(
            loc,
            "未找到匹配软件，试试其他关键词或切换来源",
            "No matching software found. Try another keyword or source.",
        ),
    }
}

pub fn btn_load_featured(loc: Locale) -> &'static str {
    pick_for(loc, "加载精选目录", "Load Featured")
}

pub fn discover_action_label(
    loc: Locale,
    installing: bool,
    needs_brew: bool,
    source: DiscoverSource,
) -> &'static str {
    if installing {
        pick_for(loc, "处理中…", "Working…")
    } else if needs_brew {
        pick_for(loc, "需 Homebrew", "Needs Brew")
    } else {
        match source {
            DiscoverSource::GitHub => pick_for(loc, "下载", "Download"),
            DiscoverSource::Custom => pick_for(loc, "获取", "Get"),
            _ => pick_for(loc, "安装", "Install"),
        }
    }
}

pub fn badge_installed(loc: Locale) -> &'static str {
    pick_for(loc, "已安装", "Installed")
}

pub fn btn_homepage(loc: Locale) -> &'static str {
    pick_for(loc, "主页 ↗", "Home ↗")
}

pub fn toast_fetching(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在获取 {}…", name),
        Locale::En => format!("Fetching {}…", name),
    }
}

pub fn history_fetch_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("获取 {}", name),
        Locale::En => format!("Fetched {}", name),
    }
}

pub fn toast_action_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("操作失败：{}", err),
        Locale::En => format!("Action failed: {}", err),
    }
}

// --- 更新清单导出与工具链批量升级 ---

tr_u!(btn_copy_md, "复制清单", "Copy MD");
tr_u!(btn_export_json, "导出 JSON", "Export JSON");
tr_u!(btn_copy_toolchain_cmds, "复制工具链命令", "Copy Commands");
tr_u!(
    toast_no_tc_cmds,
    "暂无可执行的开发工具链升级命令",
    "No toolchain upgrade commands available"
);
tr_u!(
    toast_tc_offline,
    "离线模式已开启，无法批量升级工具链",
    "Offline mode enabled; cannot upgrade toolchains"
);
tr_fmt!(
    toast_copied_md(count: usize),
    "已复制 {count} 项待更新清单（Markdown）到剪贴板",
    "Copied {count} pending updates (Markdown) to clipboard"
);
tr_fmt!(
    toast_exported_json(path: &str),
    "已导出待更新 JSON：{path}",
    "Exported updates JSON: {path}"
);
tr_fmt!(
    toast_copied_tc_cmds(count: usize),
    "已复制 {count} 条工具链升级命令到剪贴板",
    "Copied {count} toolchain upgrade commands to clipboard"
);
tr_fmt!(
    toast_tc_batch_start(total: usize),
    "开始批量升级 {total} 项开发工具链…",
    "Starting batch upgrade for {total} toolchains…"
);
tr_fmt!(
    tc_batch_queued(idx_1: usize, total: usize),
    "排队中（{idx_1}/{total}）…",
    "Queued ({idx_1}/{total})…"
);
tr_fmt!(
    tc_batch_progress(name: &str, idx_1: usize, total: usize),
    "正在升级 {name} ({idx_1}/{total})…",
    "Upgrading {name} ({idx_1}/{total})…"
);
tr_fmt!(
    tc_batch_history_title(ok: usize, total: usize),
    "批量升级开发工具链 ({ok}/{total})",
    "Batch Upgrade Toolchains ({ok}/{total})"
);

pub fn btn_upgrade_toolchain_all(
    loc: Locale,
    count: usize,
    offline: bool,
    upgrading: bool,
) -> String {
    if upgrading {
        return pick_for(loc, "批量升级中…", "Upgrading…").into();
    }
    if offline {
        return pick_for(loc, "离线模式", "Offline").into();
    }
    if loc == Locale::ZhHans {
        format!("升级工具链 ({count})")
    } else {
        format!("Upgrade Toolchain ({count})")
    }
}

pub fn toolchain_batch_summary(loc: Locale, count: usize) -> String {
    if loc == Locale::ZhHans {
        format!("检测到 {count} 项开发工具链可批量升级或导出命令")
    } else {
        format!(
            "{count} dev toolchain {} ready to upgrade or copy",
            if count == 1 { "update" } else { "updates" }
        )
    }
}

pub fn tc_batch_history_detail(
    loc: Locale,
    ok_list: &[String],
    fail_list: &[(String, String)],
) -> String {
    let sep = pick_for(loc, "、", ", ");
    if fail_list.is_empty() {
        return if loc == Locale::ZhHans {
            format!("已升级：{}", ok_list.join(sep))
        } else {
            format!("Upgraded: {}", ok_list.join(sep))
        };
    }
    let fails: Vec<&str> = fail_list.iter().map(|(n, _)| n.as_str()).collect();
    if loc == Locale::ZhHans {
        format!(
            "成功 {} 项（{}）· 失败 {} 项（{}）",
            ok_list.len(),
            ok_list.join(sep),
            fail_list.len(),
            fails.join(sep)
        )
    } else {
        format!(
            "{} succeeded ({}) · {} failed ({})",
            ok_list.len(),
            ok_list.join(sep),
            fail_list.len(),
            fails.join(sep)
        )
    }
}

pub fn toast_tc_batch_done(loc: Locale, ok_cnt: usize, fail_list: &[(String, String)]) -> String {
    if fail_list.is_empty() {
        return if loc == Locale::ZhHans {
            format!("工具链批量升级完成：全部 {ok_cnt} 项已更新")
        } else {
            format!("Toolchain batch upgrade complete: {ok_cnt} updated")
        };
    }
    let (n, e) = &fail_list[0];
    if loc == Locale::ZhHans {
        format!(
            "工具链批量升级完成：成功 {ok_cnt} 项，失败 {} 项（{n}：{e}）",
            fail_list.len()
        )
    } else {
        format!(
            "Toolchain batch finished: {ok_cnt} ok, {} failed ({n}: {e})",
            fail_list.len()
        )
    }
}
