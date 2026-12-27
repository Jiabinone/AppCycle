use std::collections::HashSet;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::console_log::{append_console_block, append_console_log};
use crate::fs_utils::{dir_size_bounded, home_dir, shorten_home};
use crate::homebrew::{find_brew, is_valid_brew_package_name};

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
    let (leaves_raw, all_formula_raw, casks_raw, taps_raw, autoremove_raw, services_raw) =
        std::thread::scope(|s| {
            let h1 = s.spawn(|| run_brew_stdout(brew, &["leaves"]).unwrap_or_default());
            let h2 = s.spawn(|| run_brew_stdout(brew, &["list", "--formula"]).unwrap_or_default());
            let h3 = s.spawn(|| run_brew_stdout(brew, &["list", "--cask"]).unwrap_or_default());
            let h4 = s.spawn(|| run_brew_stdout(brew, &["tap"]).unwrap_or_default());
            let h5 =
                s.spawn(|| run_brew_stdout(brew, &["autoremove", "--dry-run"]).unwrap_or_default());
            let h6 = s.spawn(|| run_brew_stdout(brew, &["services", "list"]).unwrap_or_default());
            (
                h1.join().unwrap_or_default(),
                h2.join().unwrap_or_default(),
                h3.join().unwrap_or_default(),
                h4.join().unwrap_or_default(),
                h5.join().unwrap_or_default(),
                h6.join().unwrap_or_default(),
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
    }
}

fn run_brew_mutation(tag: &str, args: &[&str], ok_msg: &str) -> Result<String, String> {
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
