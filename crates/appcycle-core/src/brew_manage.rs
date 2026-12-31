use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::console_log::{append_console_block, append_console_log};
use crate::fs_utils::{dir_size_bounded, home_dir, shorten_home, write_file_atomic_nofollow};
use crate::homebrew::{find_brew, is_valid_brew_package_name};
use crate::release_date::local_utc_offset_secs;

#[path = "brew_manage/diagnostics.rs"]
pub mod diagnostics;
#[path = "brew_manage/doctor.rs"]
pub mod doctor;
#[path = "brew_manage/pin_info.rs"]
pub mod pin_info;

pub use diagnostics::{
    BrewServiceDiagnostics, DEFAULT_LOG_TAIL_BYTES, DEFAULT_LOG_TAIL_LINES, ParsedServicePlist,
    format_brew_service_console_blocks, format_brew_service_diagnostics_markdown,
    inspect_brew_service_diagnostics, parse_service_plist_bytes, read_log_tail_safe,
};
pub use pin_info::{
    BrewPackageInfo, format_brew_package_info_markdown, inspect_brew_package_info,
    is_formula_pinned, parse_brew_info_v2_json, parse_pinned_formulas, pin_brew_formula,
    unpin_brew_formula,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrewServiceEntry {
    pub name: String,
    pub status: String,
    pub user: String,
    pub plist_path: String,
}

impl BrewServiceEntry {
    pub fn is_running(&self) -> bool {
        let s = self.status.to_lowercase();
        s == "started" || s == "running"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrewServiceAction {
    Start,
    Stop,
    Restart,
}

impl BrewServiceAction {
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Start => crate::i18n::pick("启动", "Start"),
            Self::Stop => crate::i18n::pick("停止", "Stop"),
            Self::Restart => crate::i18n::pick("重启", "Restart"),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BrewInventory {
    pub available: bool,
    pub brew_path: String,
    pub leaves: Vec<String>,
    pub auto_deps: Vec<String>,
    pub casks: Vec<String>,
    pub taps: Vec<String>,
    pub autoremove_candidates: Vec<String>,
    pub cache_dir: String,
    pub cache_bytes: u64,
    pub services: Vec<BrewServiceEntry>,
    #[serde(default)]
    pub pinned_formulas: Vec<String>,
}

fn run_brew_stdout(brew: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(brew)
        .args(args)
        .env("NO_COLOR", "1")
        .env("HOMEBREW_COLOR", "0")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

/// 解析 `brew autoremove --dry-run` 输出，提取可移除的孤儿依赖包名列表。
pub fn parse_autoremove_preview(output: &str) -> Vec<String> {
    let mut pkgs = Vec::new();
    for line in output.lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with("==>")
            || t.starts_with("Would ")
            || t.starts_with("Warning:")
            || t.contains(':')
        {
            continue;
        }
        // `brew autoremove --dry-run` 可能按多列或单行输出包名
        for tok in t.split_whitespace() {
            if is_valid_brew_package_name(tok) && !pkgs.iter().any(|p| p == tok) {
                pkgs.push(tok.to_string());
            }
        }
    }
    pkgs
}

/// 解析 `brew services list` 表格输出。
pub fn parse_brew_services(output: &str) -> Vec<BrewServiceEntry> {
    let mut list = Vec::new();
    for (idx, line) in output.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if idx == 0 && t.to_lowercase().starts_with("name") {
            continue;
        }
        let cols: Vec<&str> = t.split_whitespace().collect();
        if cols.len() < 2 {
            continue;
        }
        let name = cols[0].to_string();
        if !is_valid_brew_package_name(&name) {
            continue;
        }
        let status = cols[1].to_string();
        let (user, plist_path) = if cols.len() >= 4 {
            (cols[2].to_string(), cols[3..].join(" "))
        } else if cols.len() == 3 {
            if cols[2].starts_with('/') || cols[2].starts_with('~') {
                (String::new(), cols[2].to_string())
            } else {
                (cols[2].to_string(), String::new())
            }
        } else {
            (String::new(), String::new())
        };
        list.push(BrewServiceEntry {
            name,
            status,
            user,
            plist_path,
        });
    }
    list
}

/// 并发拉取本机 Homebrew 全景状态（主动安装包、自动依赖、Cask、孤儿依赖预览、缓存体积与服务状态）。
pub fn inspect_brew_inventory() -> BrewInventory {
    let Some(brew) = find_brew() else {
        return BrewInventory::default();
    };
    let (
        leaves_raw,
        all_formula_raw,
        casks_raw,
        taps_raw,
        autoremove_raw,
        services_raw,
        pinned_raw,
    ) = std::thread::scope(|s| {
        let h1 = s.spawn(|| run_brew_stdout(brew, &["leaves"]).unwrap_or_default());
        let h2 = s.spawn(|| run_brew_stdout(brew, &["list", "--formula"]).unwrap_or_default());
        let h3 = s.spawn(|| run_brew_stdout(brew, &["list", "--cask"]).unwrap_or_default());
        let h4 = s.spawn(|| run_brew_stdout(brew, &["tap"]).unwrap_or_default());
        let h5 =
            s.spawn(|| run_brew_stdout(brew, &["autoremove", "--dry-run"]).unwrap_or_default());
        let h6 = s.spawn(|| run_brew_stdout(brew, &["services", "list"]).unwrap_or_default());
        let h7 = s.spawn(|| run_brew_stdout(brew, &["list", "--pinned"]).unwrap_or_default());
        (
            h1.join().unwrap_or_default(),
            h2.join().unwrap_or_default(),
            h3.join().unwrap_or_default(),
            h4.join().unwrap_or_default(),
            h5.join().unwrap_or_default(),
            h6.join().unwrap_or_default(),
            h7.join().unwrap_or_default(),
        )
    });

    let split_sorted = |raw: &str| -> Vec<String> {
        let mut v: Vec<String> = raw
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        v.sort();
        v.dedup();
        v
    };

    let leaves = split_sorted(&leaves_raw);
    let leaf_set: HashSet<String> = leaves
        .iter()
        .map(|l| l.rsplit('/').next().unwrap_or(l).to_lowercase())
        .collect();
    let all_formulae = split_sorted(&all_formula_raw);
    let auto_deps: Vec<String> = all_formulae
        .into_iter()
        .filter(|f| !leaf_set.contains(&f.to_lowercase()))
        .collect();
    let casks = split_sorted(&casks_raw);
    let taps = split_sorted(&taps_raw);
    let autoremove_candidates = parse_autoremove_preview(&autoremove_raw);
    let services = parse_brew_services(&services_raw);
    let pinned_formulas = parse_pinned_formulas(&pinned_raw);

    let (cache_dir, cache_bytes) = if let Some(home) = home_dir() {
        let dir = home.join("Library/Caches/Homebrew");
        if dir.is_dir() {
            (shorten_home(&dir), dir_size_bounded(&dir, 30_000))
        } else {
            ("~/Library/Caches/Homebrew".to_string(), 0)
        }
    } else {
        (String::new(), 0)
    };

    BrewInventory {
        available: true,
        brew_path: brew.to_string(),
        leaves,
        auto_deps,
        casks,
        taps,
        autoremove_candidates,
        cache_dir,
        cache_bytes,
        services,
        pinned_formulas,
    }
}

pub(super) fn run_brew_mutation(tag: &str, args: &[&str], ok_msg: &str) -> Result<String, String> {
    let brew = find_brew().ok_or_else(|| {
        crate::i18n::pick("未检测到 Homebrew", "Homebrew not detected").to_string()
    })?;
    let label = format!("brew {}", args.join(" "));
    append_console_log(tag, &format!("$ {}", label), false);
    let exec_once = |use_askpass: bool| {
        let askpass = use_askpass
            .then(|| crate::brew_askpass::prepare_brew_askpass(&label))
            .flatten();
        let mut cmd = Command::new(brew);
        cmd.args(args)
            .env("NO_COLOR", "1")
            .env("HOMEBREW_COLOR", "0")
            .env("HOMEBREW_NO_AUTO_UPDATE", "1");
        crate::brew_askpass::apply_brew_sudo_askpass(&mut cmd, askpass.as_ref());
        cmd.output()
    };
    let touch_id = crate::brew_askpass::is_sudo_touch_id_enabled();
    let mut out = exec_once(!touch_id).map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("执行 brew 失败", "Failed to run brew"),
            e
        )
    })?;
    if !out.status.success() && touch_id {
        let se = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
        if se.contains("terminal is required") || se.contains("password is required") {
            out = exec_once(true).map_err(|e| {
                format!(
                    "{}: {}",
                    crate::i18n::pick("执行 brew 失败", "Failed to run brew"),
                    e
                )
            })?;
        }
    }
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    append_console_block(tag, &stdout, false);
    if !stderr.trim().is_empty() {
        append_console_block(tag, &stderr, !out.status.success());
    }
    if out.status.success() {
        Ok(ok_msg.to_string())
    } else {
        if let Some(auth_err) = crate::brew_askpass::classify_sudo_auth_failure(&stderr) {
            return Err(auth_err.to_string());
        }
        let err = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_else(|| crate::i18n::pick("执行失败", "Execution failed"))
            .trim()
            .to_string();
        Err(err)
    }
}

/// 一键移除不再被任何主包依赖的 Homebrew 孤儿依赖（`brew autoremove`）。
pub fn run_brew_autoremove() -> Result<String, String> {
    run_brew_mutation(
        "Brew",
        &["autoremove"],
        crate::i18n::pick(
            "已完成 Homebrew 孤儿依赖清理 (brew autoremove)",
            "Cleaned up Homebrew unused dependencies (brew autoremove)",
        ),
    )
}

/// 一键清理 Homebrew 旧版缓存与下载归档（`brew cleanup --prune=all`）。
pub fn run_brew_cleanup() -> Result<String, String> {
    run_brew_mutation(
        "Brew",
        &["cleanup", "--prune=all"],
        crate::i18n::pick(
            "已完成 Homebrew 下载缓存与旧版本清理",
            "Cleaned up Homebrew download cache and old versions",
        ),
    )
}

/// 启停或重启单个 Homebrew 后台服务（`brew services start|stop|restart <name>`）。
pub fn control_brew_service(name: &str, action: BrewServiceAction) -> Result<String, String> {
    if !is_valid_brew_package_name(name) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("非法的服务名：{}", name),
            crate::i18n::Locale::En => format!("Invalid service name: {}", name),
        });
    }
    let ok = match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!("已{} Homebrew 服务 {}", action.label(), name),
        crate::i18n::Locale::En => match action {
            BrewServiceAction::Start => format!("Started Homebrew service {}", name),
            BrewServiceAction::Stop => format!("Stopped Homebrew service {}", name),
            BrewServiceAction::Restart => format!("Restarted Homebrew service {}", name),
        },
    };
    run_brew_mutation("BrewService", &["services", action.as_arg(), name], &ok)
}

/// 卸载单个 Homebrew Formula 或 Cask。
pub fn uninstall_brew_package(name: &str, is_cask: bool) -> Result<String, String> {
    if !is_valid_brew_package_name(name) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("非法的 Homebrew 包名：{}", name),
            crate::i18n::Locale::En => format!("Invalid Homebrew package name: {}", name),
        });
    }
    let ok = match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!("已卸载 Homebrew {}", name),
        crate::i18n::Locale::En => format!("Uninstalled Homebrew package {}", name),
    };
    if is_cask {
        run_brew_mutation("Brew", &["uninstall", "--cask", "--", name], &ok)
    } else {
        run_brew_mutation("Brew", &["uninstall", "--formula", "--", name], &ok)
    }
}

/// 判断是否为 Homebrew 官方核心 Tap（禁止在界面中误移出）。
pub fn is_protected_core_tap(tap: &str) -> bool {
    matches!(
        tap.trim().to_ascii_lowercase().as_str(),
        "homebrew/core"
            | "homebrew/cask"
            | "homebrew/services"
            | "homebrew/bundle"
            | "homebrew/command-not-found"
    )
}

/// 严格校验 Tap 仓库名格式（必须为 `owner/repo` 双段合法包名）。
pub fn is_valid_tap_name(tap: &str) -> bool {
    let mut parts = tap.split('/');
    let (Some(owner), Some(repo), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !owner.is_empty()
        && !repo.is_empty()
        && is_valid_brew_package_name(owner)
        && is_valid_brew_package_name(repo)
}

/// 安全移出指定 Homebrew 第三方 Tap（`brew untap -- <tap>`，不加 `--force` 避免连带误删仍在使用的已装软件）。
pub fn untap_brew_repo(tap: &str) -> Result<String, String> {
    if !is_valid_tap_name(tap) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("非法的 Homebrew Tap 名称：{}", tap),
            crate::i18n::Locale::En => format!("Invalid Homebrew tap name: {}", tap),
        });
    }
    if is_protected_core_tap(tap) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("{} 为 Homebrew 核心仓库，已保护禁止移出", tap),
            crate::i18n::Locale::En => {
                format!("{} is a core Homebrew tap and cannot be untapped", tap)
            }
        });
    }
    let ok = match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!("已移出 Homebrew Tap {}", tap),
        crate::i18n::Locale::En => format!("Untapped Homebrew repo {}", tap),
    };
    run_brew_mutation("Brew", &["untap", "--", tap], &ok)
}

fn sorted_valid_entries<F>(items: &[String], accept: F) -> Vec<String>
where
    F: Fn(&str) -> bool,
{
    let mut out: Vec<String> = items
        .iter()
        .map(|s| s.trim())
        .filter(|s| accept(s))
        .map(str::to_string)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// 基于本机 `BrewInventory` 生成可直接用于 `brew bundle --file=...` 的确定性 `Brewfile` 文本。
/// 会自动过滤官方核心 Tap、非法包名或含引号的脏数据，并对各分段按字典序去重排序。
pub fn format_brewfile_from_inventory(inv: &BrewInventory) -> String {
    let taps = sorted_valid_entries(&inv.taps, |t| {
        is_valid_tap_name(t) && !is_protected_core_tap(t)
    });
    let leaves = sorted_valid_entries(&inv.leaves, is_valid_brew_package_name);
    let casks = sorted_valid_entries(&inv.casks, is_valid_brew_package_name);

    let summary = match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!(
            "# 统计：{} 个第三方 Tap · {} 个主动 Formula · {} 个 Cask",
            taps.len(),
            leaves.len(),
            casks.len()
        ),
        crate::i18n::Locale::En => format!(
            "# Summary: {} third-party tap(s), {} leaf formula(e), {} cask(s)",
            taps.len(),
            leaves.len(),
            casks.len()
        ),
    };

    let mut lines = vec![
        crate::i18n::pick(
            "# Generated by AppCycle — Homebrew 控制台软件清单 (Brewfile)",
            "# Generated by AppCycle — Homebrew Hub Manifest (Brewfile)",
        )
        .to_string(),
        crate::i18n::pick(
            "# 用法：brew bundle --file=Brewfile",
            "# Usage: brew bundle --file=Brewfile",
        )
        .to_string(),
        summary,
        String::new(),
    ];

    for (hdr, kw, items) in [
        ("# Taps", "tap", &taps),
        (
            crate::i18n::pick(
                "# 主动安装 Formula (brew leaves)",
                "# Formulae (brew leaves)",
            ),
            "brew",
            &leaves,
        ),
        ("# Casks", "cask", &casks),
    ] {
        if !items.is_empty() {
            lines.push(hdr.to_string());
            lines.extend(items.iter().map(|it| format!("{kw} \"{it}\"")));
            lines.push(String::new());
        }
    }

    lines.join("\n")
}

fn compact_local_timestamp() -> String {
    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local = unix_secs.saturating_add(local_utc_offset_secs());
    let (days, sec_of_day) = (local.div_euclid(86_400), local.rem_euclid(86_400) as u32);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let year = yoe as i64 + era * 400 + i64::from(month <= 2);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        year,
        month,
        day,
        sec_of_day / 3600,
        (sec_of_day % 3600) / 60,
        sec_of_day % 60
    )
}

/// 将 `BrewInventory` 生成的确定性 `Brewfile` 以 `0o600` 权限原子导出至指定目录。
pub fn export_brewfile_to_dir(inv: &BrewInventory, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("创建导出目录失败", "Failed to create export directory"),
            e
        )
    })?;
    let content = format_brewfile_from_inventory(inv);
    let stamp = compact_local_timestamp();
    let path = dir.join(format!("Brewfile-AppCycle-{stamp}"));
    write_file_atomic_nofollow(&path, content.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将 `BrewInventory` 生成的 `Brewfile` 导出至用户 `~/Downloads` 目录。
pub fn export_brewfile_to_downloads(inv: &BrewInventory) -> Result<PathBuf, String> {
    let downloads = home_dir().map(|h| h.join("Downloads")).ok_or_else(|| {
        crate::i18n::pick("无法定位用户主目录", "Unable to locate home directory").to_string()
    })?;
    export_brewfile_to_dir(inv, &downloads)
}

/// 解析 `brew uses --installed` 输出，过滤警告/标题/非法行并返回排序去重后的反向依赖包名列表。
pub fn parse_brew_uses_output(output: &str) -> Vec<String> {
    let mut pkgs = Vec::new();
    for line in output.lines().map(str::trim) {
        let low = line.to_ascii_lowercase();
        if line.is_empty()
            || line.starts_with("==>")
            || line.starts_with('#')
            || low.starts_with("warning:")
            || low.starts_with("error:")
            || line.contains(':')
        {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if !tokens.is_empty() && tokens.iter().all(|tok| is_valid_brew_package_name(tok)) {
            pkgs.extend(tokens.into_iter().map(str::to_string));
        }
    }
    pkgs.sort();
    pkgs.dedup();
    pkgs
}

/// 查询当前已安装软件包中依赖指定 Formula 的反向依赖列表（`brew uses --installed -- <formula>`）。
pub fn inspect_brew_reverse_deps(formula: &str) -> Result<Vec<String>, String> {
    if !is_valid_brew_package_name(formula) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("非法的 Homebrew Formula 名称：{}", formula),
            crate::i18n::Locale::En => format!("Invalid Homebrew formula name: {}", formula),
        });
    }
    let brew = find_brew().ok_or_else(|| {
        crate::i18n::pick("未检测到 Homebrew", "Homebrew not detected").to_string()
    })?;
    append_console_log(
        "Brew",
        &format!("$ brew uses --installed -- {}", formula),
        false,
    );
    let out = Command::new(brew)
        .args(["uses", "--installed", "--", formula])
        .env("NO_COLOR", "1")
        .env("HOMEBREW_COLOR", "0")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("执行 brew 失败", "Failed to run brew"),
                e
            )
        })?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !stdout.trim().is_empty() {
        append_console_block("Brew", &stdout, false);
    }
    if !stderr.trim().is_empty() {
        append_console_block("Brew", &stderr, !out.status.success());
    }
    if !out.status.success() {
        let err = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_else(|| {
                crate::i18n::pick("查询反向依赖失败", "Failed to query reverse dependencies")
            })
            .trim()
            .to_string();
        return Err(err);
    }
    let deps = parse_brew_uses_output(&stdout);
    let summary = if deps.is_empty() {
        format!("brew uses --installed {}: (none)", formula)
    } else {
        format!(
            "brew uses --installed {} ({}): {}",
            formula,
            deps.len(),
            deps.join(", ")
        )
    };
    append_console_log("Brew", &summary, false);
    Ok(deps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(raw: &str) -> Vec<String> {
        raw.split('|').map(str::to_string).collect()
    }

    #[test]
    fn format_brewfile_filters_core_taps_sorts_dedups_and_rejects_invalid_names() {
        let inv = BrewInventory {
            available: true,
            taps: list(
                "homebrew/core|Homebrew/Cask|homebrew/services|oven-sh/bun|jiabinone/tap|oven-sh/bun|bad\"tap/evil|not_a_tap|../evil/tap",
            ),
            leaves: list("ripgrep|fd|ripgrep|bad\"pkg|--flag|pkg;rm -rf /|oven-sh/bun/bun"),
            casks: list("zed|arc|zed|bad\ncask|foo\"bar"),
            ..Default::default()
        };
        let out = format_brewfile_from_inventory(&inv);
        assert!(out.starts_with('#') && out.contains("brew bundle --file="));
        for bad in [
            "homebrew/core",
            "Homebrew/Cask",
            "homebrew/services",
            "bad\"",
            "--flag",
            "pkg;rm",
            "not_a_tap",
            "../evil/tap",
        ] {
            assert!(!out.contains(bad), "unexpected {bad:?}");
        }
        let by_pfx = |pfx: &str| {
            out.lines()
                .filter(|l| l.starts_with(pfx))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            by_pfx("tap "),
            vec!["tap \"jiabinone/tap\"", "tap \"oven-sh/bun\""]
        );
        assert_eq!(
            by_pfx("brew "),
            vec![
                "brew \"fd\"",
                "brew \"oven-sh/bun/bun\"",
                "brew \"ripgrep\""
            ]
        );
        assert_eq!(by_pfx("cask "), vec!["cask \"arc\"", "cask \"zed\""]);
        assert_eq!(out, format_brewfile_from_inventory(&inv));
    }

    #[test]
    fn export_brewfile_to_dir_writes_0600_file_and_roundtrips() {
        use std::os::unix::fs::PermissionsExt;
        let inv = BrewInventory {
            available: true,
            taps: list("homebrew/core|oven-sh/bun"),
            leaves: list("git|ripgrep"),
            casks: list("ghostty"),
            ..Default::default()
        };
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp =
            std::env::temp_dir().join(format!("appcycle-bf-{}-{}", std::process::id(), nanos));
        let path = export_brewfile_to_dir(&inv, &tmp).expect("export should succeed");
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("utf-8 filename");
        assert!(path.starts_with(&tmp) && fname.starts_with("Brewfile-AppCycle-"));
        assert_eq!(fname.len(), "Brewfile-AppCycle-YYYYMMDD-HHMMSS".len());
        assert_eq!(
            std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            format_brewfile_from_inventory(&inv)
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn parse_brew_uses_output_filters_warnings_dedups_and_sorts() {
        let sample = "\n==> Formulae\nWarning: Deprecated\nError: hint\nzstd\n  ripgrep  \n\nffmpeg\nzstd\n--evil-flag\nfoo;rm\noven-sh/bun/bun\n";
        assert_eq!(
            parse_brew_uses_output(sample),
            vec!["ffmpeg", "oven-sh/bun/bun", "ripgrep", "zstd"]
        );
        assert!(parse_brew_uses_output("   \nWarning: nothing\n").is_empty());
    }

    #[test]
    fn inspect_brew_reverse_deps_rejects_invalid_formula_names() {
        for bad in ["", "--evil", "-f", "foo;rm", "../passwd", "a b", "foo\"bar"] {
            assert!(
                inspect_brew_reverse_deps(bad).is_err(),
                "expected {bad:?} rejected"
            );
        }
    }
}
