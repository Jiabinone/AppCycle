//! 核心领域操作进度与提示文案（Ticket 06B）。

use crate::i18n::{Locale, current_locale};

pub(crate) fn rollback_created_log(app_name: &str, version: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已为 {} ({}) 创建 APFS CoW 更新前快照", app_name, version),
        Locale::En => format!(
            "Created APFS CoW pre-update snapshot for {} ({})",
            app_name, version
        ),
    }
}

pub(crate) fn rollback_restored_log(app_name: &str, version: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已成功回滚 {} 到版本 {}", app_name, version),
        Locale::En => format!(
            "Successfully rolled back {} to version {}",
            app_name, version
        ),
    }
}

pub(crate) fn rollback_restored_ok(app_name: &str, version: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已将 {} 回滚到版本 {}", app_name, version),
        Locale::En => format!("Rolled back {} to version {}", app_name, version),
    }
}

pub(crate) fn askpass_applescript_dialog(prompt_label: &str, icon_clause: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!(
            "display dialog \"AppCycle 请求系统管理员权限以「{}」，请输入登录密码：\" default answer \"\" with title \"AppCycle · 管理员权限授权\" {} with hidden answer buttons {{\"取消\", \"授权\"}} default button \"授权\"",
            prompt_label, icon_clause
        ),
        Locale::En => format!(
            "display dialog \"AppCycle requests administrator privileges to {}. Enter your login password:\" default answer \"\" with title \"AppCycle · Administrator Authorization\" {} with hidden answer buttons {{\"Cancel\", \"Authorize\"}} default button \"Authorize\"",
            prompt_label, icon_clause
        ),
    }
}

pub(crate) fn brew_cask_api_notes(token: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("来源：Homebrew Cask API ({})", token),
        Locale::En => format!("Source: Homebrew Cask API ({})", token),
    }
}

pub(crate) fn brew_installed_via_homebrew(token: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已通过 Homebrew 安装 {}", token),
        Locale::En => format!("Installed {} via Homebrew", token),
    }
}

pub(crate) fn brew_opened_download_url(token: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("未检测到 Homebrew，已在浏览器打开 {} 下载地址", token),
        Locale::En => format!(
            "Homebrew not detected; opened download URL for {} in browser",
            token
        ),
    }
}

pub(crate) fn toolchain_npm_notes(ecosystem: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("来源：{} 全局包 (npmjs.org)", ecosystem),
        Locale::En => format!("Source: {} global package (npmjs.org)", ecosystem),
    }
}

pub(crate) fn toolchain_pypi_notes(ecosystem: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("来源：Python {} 隔离环境 CLI (pypi.org)", ecosystem),
        Locale::En => format!("Source: Python {} isolated CLI (pypi.org)", ecosystem),
    }
}

pub(crate) fn toolchain_go_notes(key: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("来源：Go 全局二进制 ({})", key),
        Locale::En => format!("Source: Go global binary ({})", key),
    }
}

pub(crate) fn toolchain_gh_notes(key: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("来源：GitHub CLI 扩展 ({})", key),
        Locale::En => format!("Source: GitHub CLI extension ({})", key),
    }
}

pub(crate) fn toolchain_upgraded(label: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已升级 {}", label),
        Locale::En => format!("Upgraded {}", label),
    }
}

pub(crate) fn discover_installed_cli(id: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已通过 Homebrew 安装 CLI 工具 {}", id),
        Locale::En => format!("Installed CLI tool {} via Homebrew", id),
    }
}

pub(crate) fn discover_opened_gh_asset(id: &str, tag: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已在浏览器打开 {} 最新安装包（{}）", id, tag),
        Locale::En => format!("Opened latest installer for {} ({}) in browser", id, tag),
    }
}

pub(crate) fn discover_opened_gh_releases(id: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已打开 {} 的 Releases 页面", id),
        Locale::En => format!("Opened Releases page for {}", id),
    }
}

pub(crate) fn discover_opened_in_browser(name: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已在浏览器打开 {}", name),
        Locale::En => format!("Opened {} in browser", name),
    }
}

pub(crate) fn brew_cask_update_notes(name: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("Homebrew Cask 可用更新 ({})", name),
        Locale::En => format!("Homebrew Cask update available ({})", name),
    }
}

pub(crate) fn brew_connecting(pkg: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("正在连接 Homebrew ({})…", pkg),
        Locale::En => format!("Connecting to Homebrew ({})…", pkg),
    }
}

pub(crate) fn brew_preparing_upgrade(pkg: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("准备升级 {}…", pkg),
        Locale::En => format!("Preparing to upgrade {}…", pkg),
    }
}

pub(crate) fn brew_upgrade_done(pkg: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("{} 升级完成", pkg),
        Locale::En => format!("{} upgraded successfully", pkg),
    }
}

pub(crate) fn app_already_up_to_date(name: &str, ver: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("{} 已是最新版本（{}），已自动同步更新状态", name, ver),
        Locale::En => format!("{} is already up to date ({}); status synced", name, ver),
    }
}

pub(crate) fn sparkle_confirmed_no_snapshot(name: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("{name} 已确认本次无快照更新"),
        Locale::En => format!("Confirmed updating {name} without snapshot"),
    }
}

pub(crate) fn sparkle_opened_update_page(app_name: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("已在浏览器打开 {} 更新页面", app_name),
        Locale::En => format!("Opened update page for {} in browser", app_name),
    }
}

pub(crate) fn sparkle_downloading_pct(pct: u32, cur: &str, total: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("下载中 {}%（{} / {}）", pct, cur, total),
        Locale::En => format!("Downloading {}% ({} / {})", pct, cur, total),
    }
}

pub(crate) fn sparkle_downloading_bytes(cur: &str) -> String {
    match current_locale() {
        Locale::ZhHans => format!("下载中 {}…", cur),
        Locale::En => format!("Downloading {}…", cur),
    }
}
