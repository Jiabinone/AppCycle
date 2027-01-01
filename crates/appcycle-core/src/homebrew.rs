use std::process::Command;

use serde::Deserialize;

use crate::brew_askpass::{BrewAskpassGuard, apply_brew_sudo_askpass};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::{AppEntry, UpdateItem, UpdateSource, icon_color_for_name, icon_fallback_text};

pub use crate::homebrew_upgrade::{
    BrewUpgradeOutcome, check_disk_app_already_up_to_date, format_app_already_up_to_date,
    upgrade_all_homebrew, upgrade_homebrew_package, upgrade_homebrew_package_checked,
    upgrade_homebrew_package_checked_with_progress, upgrade_homebrew_package_with_progress,
};

#[derive(Debug, Deserialize)]
struct BrewOutdatedJson {
    #[serde(default)]
    formulae: Vec<BrewFormula>,
    #[serde(default)]
    casks: Vec<BrewCask>,
}

#[derive(Debug, Deserialize)]
struct BrewFormula {
    name: String,
    #[serde(default)]
    installed_versions: Vec<String>,
    current_version: String,
}

#[derive(Debug, Deserialize)]
struct BrewCask {
    name: String,
    #[serde(default)]
    installed_versions: Vec<String>,
    current_version: String,
}

pub fn find_brew() -> Option<&'static str> {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .into_iter()
        .find(|&bin| {
            Command::new(bin)
                .arg("--version")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
}

/// 真实检测 Homebrew 可更新的 Formula 与 Cask（启用 `--greedy-auto-updates` 覆盖带 `auto_updates true` 的桌面软件，
/// 并用本机磁盘真实 `.app` 的 `Info.plist` `(ShortVersion, Build)` 二次去伪，消除已在应用内自更到最新版的假阳性误报）。
pub fn check_homebrew_updates(apps: &mut [AppEntry]) -> Vec<UpdateItem> {
    if crate::settings::offline_checks() {
        return Vec::new();
    }
    let Some(brew) = find_brew() else {
        return Vec::new();
    };
    let Ok(out) = Command::new(brew)
        .args(["outdated", "--greedy-auto-updates", "--json=v2"])
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let Ok(parsed) = serde_json::from_slice::<BrewOutdatedJson>(&out.stdout) else {
        return Vec::new();
    };

    let token_bundles = crate::brew_api::cached_token_bundle_map();
    let compact_alnum = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect()
    };

    let mut items = Vec::new();
    let mut next_id = 1usize;

    for cask in parsed.casks {
        let token_lower = cask.name.to_ascii_lowercase();
        let token_base = token_lower.split('@').next().unwrap_or(&token_lower);
        let token_compact = compact_alnum(token_base);
        let mapped_bids = token_bundles.get(&token_lower);

        // 优先严格按 Cask 关联的主 Bundle ID 降序权重逐个查找本机应用，其次按紧凑字母数字名或 Bundle ID 包含关系匹配
        let matched_idx = mapped_bids
            .and_then(|bids| {
                bids.iter().find_map(|bid| {
                    apps.iter()
                        .position(|app| app.bundle_id.eq_ignore_ascii_case(bid))
                })
            })
            .or_else(|| {
                apps.iter().position(|app| {
                    let app_compact = compact_alnum(&app.name);
                    (!token_compact.is_empty() && app_compact == token_compact)
                        || app.name.to_lowercase().replace(' ', "-") == token_lower
                        || (token_base.len() >= 4
                            && app.bundle_id.to_lowercase().contains(token_base))
                })
            });

        let clean_to = crate::brew_api::normalize_cask_version(&cask.current_version);
        if clean_to.is_empty() || clean_to.eq_ignore_ascii_case("latest") {
            continue;
        }

        if let Some(idx) = matched_idx {
            let app = &mut apps[idx];
            // 关键二次去伪：与磁盘真实 .app 版本核对（若应用已在内部自更新至最新版则直接跳过）
            if !crate::sparkle::is_newer_than_app(
                &cask.current_version,
                &app.version,
                app.build_version.as_deref(),
            ) {
                continue;
            }
            let from_disp = crate::sparkle::display_installed_version(
                &app.version,
                app.build_version.as_deref(),
                &clean_to,
            );
            app.new_version = Some(clean_to.clone());
            items.push(UpdateItem {
                id: next_id,
                app_id: Some(app.id),
                name: app.name.clone(),
                package_name: Some(cask.name.clone()),
                icon_text: app.icon_text.clone(),
                icon_color: app.icon_color,
                from_version: from_disp,
                to_version: clean_to,
                source: UpdateSource::Homebrew,
                is_cask: true,
                download_url: None,
                expected_sha512: None,
                expected_sha256: None,
                expected_ed_signature: None,
                require_integrity_check: false,
                published_at: None,
                manual_download_only: false,
                notes: crate::i18n_ops::brew_cask_update_notes(&cask.name),
            });
            next_id += 1;
        } else {
            let from_raw = cask
                .installed_versions
                .first()
                .map(|v| crate::brew_api::normalize_cask_version(v))
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| crate::i18n::pick("已安装", "Installed").into());
            items.push(UpdateItem {
                id: next_id,
                app_id: None,
                name: cask.name.clone(),
                package_name: Some(cask.name.clone()),
                icon_text: icon_fallback_text(&cask.name),
                icon_color: icon_color_for_name(&cask.name),
                from_version: from_raw,
                to_version: clean_to,
                source: UpdateSource::Homebrew,
                is_cask: true,
                download_url: None,
                expected_sha512: None,
                expected_sha256: None,
                expected_ed_signature: None,
                require_integrity_check: false,
                published_at: None,
                manual_download_only: false,
                notes: crate::i18n::pick(
                    "Homebrew Cask 可用更新",
                    "Homebrew Cask update available",
                )
                .into(),
            });
            next_id += 1;
        }
    }

    for f in parsed.formulae {
        let from = f
            .installed_versions
            .first()
            .cloned()
            .unwrap_or_else(|| crate::i18n::pick("已安装", "Installed").into());
        items.push(UpdateItem {
            id: next_id,
            app_id: None,
            name: format!("{} (Formula)", f.name),
            package_name: Some(f.name.clone()),
            icon_text: icon_fallback_text(&f.name),
            icon_color: icon_color_for_name(&f.name),
            from_version: from,
            to_version: f.current_version,
            source: UpdateSource::Homebrew,
            is_cask: false,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: crate::i18n::pick(
                "Homebrew CLI Formula 可用更新",
                "Homebrew CLI Formula update available",
            )
            .into(),
        });
        next_id += 1;
    }

    items
}

/// 解析 Homebrew 输出行中的下载百分比（如 `### 42.5%` 或 `42.5%`）。
pub(crate) fn parse_brew_percent(line: &str) -> Option<f32> {
    for tok in line.split_whitespace() {
        if let Some(num) = tok.strip_suffix('%')
            && let Ok(val) = num.parse::<f32>()
            && (0.0..=100.0).contains(&val)
        {
            return Some(val / 100.0);
        }
    }
    None
}

/// 两条输出流可能乱序到达。进度和说明只一起前进，迟到的原始行仍进控制台。
fn next_brew_progress(current: f32, line: &str, loc: Locale) -> Option<(f32, String)> {
    let (ratio, label) = if line.contains("successfully upgraded") {
        // 日志早于命令退出，只有调用方核对退出状态和跳过标记后才能报完成。
        (
            0.98,
            pick_for(loc, "正在确认升级结果…", "Finalizing upgrade…"),
        )
    } else if line.contains("Purging") || line.contains("Cleaning") {
        (
            0.95,
            pick_for(loc, "正在清理旧版本…", "Cleaning up old versions…"),
        )
    } else if line.contains("Moving App") || line.contains("Backing Up") || line.contains("Linking")
    {
        (0.88, pick_for(loc, "正在更新文件…", "Updating files…"))
    } else if line.contains("with `sudo`")
        || line.contains("Running installer")
        || line.contains("Uninstalling packages")
    {
        (
            0.80,
            pick_for(
                loc,
                "等待管理员授权或系统安装器…",
                "Waiting for approval or the system installer…",
            ),
        )
    } else if line.contains("Installing")
        || (line.contains("Upgrading") && !line.contains("outdated"))
    {
        (0.76, pick_for(loc, "正在安装…", "Installing…"))
    } else if let Some(pct) = parse_brew_percent(line) {
        let ratio = (0.20 + 0.52 * pct).min(0.72);
        return (ratio > current).then(|| {
            let label = pick_for(loc, "下载中", "Downloading");
            (ratio, format!("{label} {}%", (pct * 100.0).round() as u32))
        });
    } else if line.contains("Downloading") || line.contains("Fetching") {
        (0.18, pick_for(loc, "准备下载…", "Preparing download…"))
    } else if line.contains("Updating Homebrew") {
        (
            0.10,
            pick_for(loc, "正在刷新 Homebrew 索引…", "Updating Homebrew index…"),
        )
    } else {
        return None;
    };
    (ratio > current).then(|| (ratio, label.to_string()))
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                let _ = chars.next();
                for nc in chars.by_ref() {
                    if nc.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// 校验 Homebrew 包名合法性，拦截前导 `-`、路径穿越 `..` 及非预期字符。
pub fn is_valid_brew_package_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 128
        && !pkg.starts_with('-')
        && !pkg.contains("..")
        && pkg.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'@' | b'_' | b'.' | b'/' | b'+' | b'-')
        })
}

/// 判断 Homebrew upgrade 输出是否属于“未执行实际升级而被跳过”的提示。
pub(crate) fn is_brew_upgrade_skipped(last_line: &str) -> bool {
    last_line.contains("Not upgrading")
        || last_line.contains("already installed")
        || last_line.contains("no newer app version")
}

/// 从 Homebrew 输出流中提炼真实失败原因，避免被末尾回滚清理日志（如 `==> Purging files...`）覆盖。
pub(crate) fn select_brew_failure_message(
    pkg: &str,
    last_line: &str,
    error_line: Option<&str>,
    sudo_line: Option<&str>,
) -> String {
    if let Some(sl) = sudo_line {
        let low = sl.to_ascii_lowercase();
        if low.contains("incorrect password") {
            return crate::i18n::pick(
                "管理员密码验证未通过，请重试",
                "Administrator password verification failed; please try again",
            )
            .into();
        }
        if low.contains("password is required")
            || low.contains("no password was provided")
            || low.contains("terminal is required")
        {
            return crate::i18n::pick(
                "管理员密码授权已取消或未完成（系统级安装包需管理员权限）",
                "Administrator authorization was canceled or incomplete (system package requires admin privileges)",
            )
            .into();
        }
        return sl.to_string();
    }
    if let Some(err) = error_line.filter(|s| !s.trim().is_empty()) {
        return err.to_string();
    }
    if !last_line.is_empty() && !last_line.starts_with("==> Purging") {
        return last_line.to_string();
    }
    crate::i18n_err::brew_upgrade_failed_log(pkg)
}

pub(crate) struct BrewUpgradeRun {
    pub(crate) success: bool,
    pub(crate) skipped: bool,
    pub(crate) needs_askpass_fallback: bool,
    pub(crate) last_line: String,
    pub(crate) failure_msg: String,
}

/// 同名 Formula 和 Cask 可同时安装。每次升级和重试都显式限定包类型。
pub(crate) fn brew_upgrade_args(pkg: &str, is_cask: bool) -> Vec<&str> {
    if is_cask {
        vec!["upgrade", "--cask", "--greedy", "--", pkg]
    } else {
        vec!["upgrade", "--formula", "--", pkg]
    }
}

pub(crate) fn run_brew_upgrade_once<F>(
    brew: &str,
    pkg: &str,
    is_cask: bool,
    allow_auto_update: bool,
    askpass: Option<&BrewAskpassGuard>,
    on_progress: &mut F,
) -> Result<BrewUpgradeRun, String>
where
    F: FnMut(f32, &str) + Send,
{
    use std::io::Read;
    use std::process::Stdio;
    use std::sync::{Arc, Mutex};

    let mut cmd = Command::new(brew);
    cmd.args(brew_upgrade_args(pkg, is_cask))
        .env("NO_COLOR", "1")
        .env("HOMEBREW_COLOR", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_brew_sudo_askpass(&mut cmd, askpass);
    if !allow_auto_update {
        cmd.env("HOMEBREW_NO_AUTO_UPDATE", "1");
    } else {
        cmd.env_remove("HOMEBREW_NO_AUTO_UPDATE");
    }

    let mut child = cmd.spawn().map_err(|e| {
        crate::i18n_err::err_colon("执行 brew upgrade 失败", "Failed to run brew upgrade", e)
    })?;

    let last_line = Arc::new(Mutex::new(String::new()));
    let error_line = Arc::new(Mutex::new(None::<String>));
    let sudo_line = Arc::new(Mutex::new(None::<String>));
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let prog_state = Arc::new(Mutex::new((0.08f32, crate::i18n_ops::brew_connecting(pkg))));

    let spawn_reader = |stream: Option<Box<dyn Read + Send>>,
                        is_stderr: bool,
                        state: Arc<Mutex<(f32, String)>>,
                        last: Arc<Mutex<String>>,
                        err_slot: Arc<Mutex<Option<String>>>,
                        sudo_slot: Arc<Mutex<Option<String>>>| {
        std::thread::spawn(move || {
            let Some(mut r) = stream else {
                return;
            };
            let mut buf = [0u8; 256];
            let mut cur = String::new();
            while let Ok(n) = r.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let text = String::from_utf8_lossy(&buf[..n]);
                for ch in text.chars() {
                    if ch == '\n' || ch == '\r' {
                        let raw_line = cur.trim().to_string();
                        cur.clear();
                        if raw_line.is_empty() {
                            continue;
                        }
                        let line = strip_ansi(&raw_line);
                        if let Ok(mut l) = last.lock() {
                            *l = line.clone();
                        }
                        if line.starts_with("sudo:") {
                            if let Ok(mut s) = sudo_slot.lock() {
                                *s = Some(line.clone());
                            }
                        } else if line.starts_with("Error:")
                            || line.starts_with("installer:")
                            || line.starts_with("curl:")
                        {
                            if let Ok(mut e) = err_slot.lock()
                                && (e.is_none() || line.starts_with("Error:"))
                            {
                                *e = Some(line.clone());
                            }
                        } else if is_stderr
                            && !line.starts_with("==>")
                            && !line.starts_with("Warning:")
                            && !line.starts_with('#')
                            && parse_brew_percent(&line).is_none()
                            && let Ok(mut e) = err_slot.lock()
                            && e.is_none()
                        {
                            *e = Some(line.clone());
                        }
                        crate::console_log::append_console_log(
                            crate::i18n::pick("Brew升级", "Brew Upgrade"),
                            &line,
                            is_stderr,
                        );
                        if let Ok(mut st) = state.lock()
                            && let Some(next) = next_brew_progress(st.0, &line, current_locale())
                        {
                            *st = next;
                        }
                    } else {
                        cur.push(ch);
                    }
                }
            }
        })
    };

    let t1 = spawn_reader(
        stdout.map(|s| Box::new(s) as Box<dyn Read + Send>),
        false,
        prog_state.clone(),
        last_line.clone(),
        error_line.clone(),
        sudo_line.clone(),
    );
    let t2 = spawn_reader(
        stderr.map(|s| Box::new(s) as Box<dyn Read + Send>),
        true,
        prog_state.clone(),
        last_line.clone(),
        error_line.clone(),
        sudo_line.clone(),
    );

    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if let Ok(st) = prog_state.lock() {
                    on_progress(st.0, &st.1);
                }
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
            Err(e) => {
                return Err(crate::i18n_err::err_colon(
                    "等待 brew upgrade 失败",
                    "Failed waiting for brew upgrade",
                    e,
                ));
            }
        }
    };

    let _ = t1.join();
    let _ = t2.join();

    let last = last_line.lock().ok().map(|l| l.clone()).unwrap_or_default();
    let err_captured = error_line.lock().ok().and_then(|g| g.clone());
    let sudo_captured = sudo_line.lock().ok().and_then(|g| g.clone());
    let skipped = is_brew_upgrade_skipped(&last);
    let needs_askpass_fallback = !status.success()
        && askpass.is_none()
        && sudo_captured.as_deref().is_some_and(|s| {
            let low = s.to_ascii_lowercase();
            low.contains("terminal is required") || low.contains("password is required")
        });
    let failure_msg = select_brew_failure_message(
        pkg,
        &last,
        err_captured.as_deref(),
        sudo_captured.as_deref(),
    );
    Ok(BrewUpgradeRun {
        success: status.success(),
        skipped,
        needs_askpass_fallback,
        last_line: last,
        failure_msg,
    })
}

/// 导出完整换机应用清单 JSON 字符串。
pub fn export_apps_json(apps: &[AppEntry]) -> Result<String, String> {
    serde_json::to_string_pretty(apps).map_err(|e| {
        crate::i18n_err::err_colon("序列化应用清单失败", "Failed to serialize app manifest", e)
    })
}

/// 生成标准 Brewfile 文本，方便换机备份。
pub fn export_brewfile_preview(apps: &[AppEntry]) -> String {
    let mut lines = vec!["# Generated by AppCycle".to_string()];
    for app in apps {
        if app.source == crate::models::AppSource::Homebrew {
            let slug = app.name.to_lowercase().replace(' ', "-");
            if is_valid_brew_package_name(&slug) {
                lines.push(format!("cask \"{}\"", slug));
            }
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_logs_cannot_overwrite_a_later_upgrade_stage() {
        for (loc, checking) in [
            (Locale::En, "Finalizing upgrade…"),
            (Locale::ZhHans, "正在确认升级结果…"),
        ] {
            let mut ratio = 0.08;
            for line in [
                "Updating Homebrew",
                "Fetching demo",
                "### 42.5%",
                "100%",
                "Installing Cask demo",
                "Running installer",
                "Moving App",
                "Cleaning old versions",
                "demo successfully upgraded",
            ] {
                let (next, label) = next_brew_progress(ratio, line, loc).expect("new stage");
                assert!(next > ratio && next < 1.0);
                assert!(!label.is_empty());
                if line.contains("42.5%") {
                    assert!(label.contains("43%"));
                    assert!(next_brew_progress(next, "12%", loc).is_none());
                }
                if next > 0.72 {
                    for late in ["1%", "100%", "Updating Homebrew", "Downloading demo"] {
                        assert!(next_brew_progress(next, late, loc).is_none());
                    }
                }
                if line.contains("successfully upgraded") {
                    assert_eq!(label, checking);
                }
                ratio = next;
            }
            assert_eq!(ratio, 0.98);
            assert!(next_brew_progress(ratio, "Purging old files", loc).is_none());
            assert!(next_brew_progress(1.0, "demo successfully upgraded", loc).is_none());
        }
    }

    #[test]
    fn invalid_percentages_and_repeated_progress_do_not_change_the_display() {
        let next = |current, line| next_brew_progress(current, line, Locale::En);
        for line in ["", "NaN%", "-1%", "101%", "inf%", "no percentage"] {
            assert!(next(0.08, line).is_none());
        }
        assert!(next(0.08, "Upgrading 1 outdated package").is_none());
        let (half, label) = next(0.08, "### 50%").expect("halfway");
        assert_eq!(label, "Downloading 50%");
        assert!(next(half, "50%").is_none());
        assert!(next(0.76, "Installing demo 20%").is_none());
    }

    #[test]
    fn single_upgrade_disambiguates_formula_and_cask() {
        assert_eq!(
            brew_upgrade_args("demo", true),
            ["upgrade", "--cask", "--greedy", "--", "demo"]
        );
        assert_eq!(
            brew_upgrade_args("demo", false),
            ["upgrade", "--formula", "--", "demo"]
        );
    }

    #[test]
    fn failure_message_prefers_sudo_and_real_error_over_trailing_purging_line() {
        assert_eq!(
            select_brew_failure_message(
                "adguard",
                "==> Purging files for version 2.20.6.2655 of Cask adguard",
                Some("Error: adguard: Broken pipe"),
                Some("sudo: a password is required"),
            ),
            "管理员密码授权已取消或未完成（系统级安装包需管理员权限）"
        );
        assert_eq!(
            select_brew_failure_message(
                "adguard",
                "==> Purging files for version 2.20.6.2655 of Cask adguard",
                Some("Error: Download failed on Cask 'adguard'"),
                None,
            ),
            "Error: Download failed on Cask 'adguard'"
        );
        assert_eq!(
            select_brew_failure_message(
                "adguard",
                "==> Purging files for version 2.20.6.2655 of Cask adguard",
                None,
                Some("sudo: 3 incorrect password attempts"),
            ),
            "管理员密码验证未通过，请重试"
        );
    }
}
