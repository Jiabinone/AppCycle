use std::process::Command;

use serde::Deserialize;

use crate::brew_askpass::{
    BrewAskpassGuard, apply_brew_sudo_askpass, is_sudo_touch_id_enabled, prepare_brew_askpass,
};
use crate::models::{AppEntry, UpdateItem, UpdateSource, icon_color_for_name, icon_fallback_text};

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

struct BrewUpgradeRun {
    success: bool,
    skipped: bool,
    needs_askpass_fallback: bool,
    last_line: String,
    failure_msg: String,
}

fn run_brew_upgrade_once<F>(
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
    cmd.arg("upgrade");
    if is_cask {
        // 带 auto_updates 的 Cask（如 github、wechat、utm 等）默认会被 brew 静默跳过并返回 0
        cmd.args(["--cask", "--greedy"]);
    }
    cmd.arg("--")
        .arg(pkg)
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
                        if let Ok(mut st) = state.lock() {
                            if let Some(pct) = parse_brew_percent(&line) {
                                st.0 = (0.20 + 0.52 * pct).clamp(st.0, 0.72);
                                st.1 = format!(
                                    "{} {}%",
                                    crate::i18n::pick("下载中", "Downloading"),
                                    (pct * 100.0).round() as u32
                                );
                            } else if line.contains("with `sudo`")
                                || line.contains("Running installer")
                                || line.contains("Uninstalling packages")
                            {
                                st.0 = st.0.max(0.80);
                                st.1 = crate::i18n::pick(
                                    "等待管理员密码授权或执行系统安装器…",
                                    "Waiting for admin password or running system installer…",
                                )
                                .into();
                            } else if line.contains("Updating Homebrew") {
                                st.0 = st.0.max(0.10);
                                st.1 = crate::i18n::pick(
                                    "正在刷新 Homebrew 索引…",
                                    "Updating Homebrew index…",
                                )
                                .into();
                            } else if line.contains("Downloading") || line.contains("Fetching") {
                                st.0 = st.0.max(0.18);
                                st.1 = line.chars().take(48).collect();
                            } else if line.contains("Installing Cask")
                                || line.contains("Upgrading")
                                || line.contains("Installing")
                            {
                                st.0 = st.0.max(0.76);
                                st.1 = line.chars().take(48).collect();
                            } else if line.contains("Moving App")
                                || line.contains("Backing Up")
                                || line.contains("Linking")
                            {
                                st.0 = st.0.max(0.88);
                                st.1 = line.chars().take(48).collect();
                            } else if line.contains("Purging") || line.contains("Cleaning") {
                                st.0 = st.0.max(0.95);
                                st.1 = crate::i18n::pick(
                                    "正在清理旧版本残留…",
                                    "Cleaning up old version files…",
                                )
                                .into();
                            } else if line.contains("successfully upgraded") {
                                st.0 = 1.0;
                                st.1 = crate::i18n::pick("升级完成", "Upgrade complete").into();
                            }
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

/// 真实执行单个 Homebrew Formula / Cask 升级（优先走 macOS `sudo` Touch ID 指纹，未启用或取消指纹时无缝切入 GPUI 原生授权弹窗）。
pub fn upgrade_homebrew_package_with_progress<F>(
    name: &str,
    is_cask: bool,
    mut on_progress: F,
) -> Result<String, String>
where
    F: FnMut(f32, &str) + Send,
{
    let brew = find_brew().ok_or_else(|| {
        crate::i18n::pick("未检测到 Homebrew", "Homebrew not detected").to_string()
    })?;
    let pkg = name.replace(" (Formula)", "").trim().to_string();
    if !is_valid_brew_package_name(&pkg) {
        return Err(crate::i18n_err::err_cn_colon(
            "非法的 Homebrew 包名",
            "Invalid Homebrew package name",
            &pkg,
        ));
    }
    let touch_id_first = is_sudo_touch_id_enabled();
    let action_label = format!("{} {}", crate::i18n::pick("升级", "Upgrade"), pkg);
    let mut askpass = if touch_id_first {
        None
    } else {
        prepare_brew_askpass(&action_label)
    };
    let prep_msg = crate::i18n_ops::brew_preparing_upgrade(&pkg);
    on_progress(0.05, &prep_msg);
    let log_tag = crate::i18n::pick("Brew升级", "Brew Upgrade");
    crate::console_log::append_console_log(
        log_tag,
        &format!(
            "$ brew upgrade {}-- {}",
            if is_cask { "--cask --greedy " } else { "" },
            pkg
        ),
        false,
    );

    let mut run = run_brew_upgrade_once(
        brew,
        &pkg,
        is_cask,
        false,
        askpass.as_ref(),
        &mut on_progress,
    )?;

    if run.needs_askpass_fallback {
        askpass = prepare_brew_askpass(&action_label);
        on_progress(
            0.78,
            crate::i18n::pick(
                "切换至密码授权继续升级…",
                "Switching to password authorization to continue upgrade…",
            ),
        );
        run = run_brew_upgrade_once(
            brew,
            &pkg,
            is_cask,
            false,
            askpass.as_ref(),
            &mut on_progress,
        )?;
    }

    if run.skipped {
        // `brew update` 不需要任何特权，先释放可能存活的 askpass 套接字以收窄暴露窗口
        askpass = None;
        on_progress(
            0.12,
            crate::i18n::pick(
                "本地索引可能落后，正在刷新 Homebrew 索引并重试…",
                "Local index may be outdated; updating Homebrew index and retrying…",
            ),
        );
        crate::console_log::append_console_log(
            log_tag,
            crate::i18n::pick(
                "$ brew update  # 本地索引未检出新版，自动刷新后重试",
                "$ brew update  # Local index missed new version; refreshing and retrying",
            ),
            false,
        );
        let _ = Command::new(brew)
            .arg("update")
            .env("NO_COLOR", "1")
            .env("HOMEBREW_COLOR", "0")
            .env_remove("HOMEBREW_NO_AUTO_UPDATE")
            .env_remove("SUDO_ASKPASS")
            .output();
        if !touch_id_first {
            askpass = prepare_brew_askpass(&action_label);
        }
        run = run_brew_upgrade_once(
            brew,
            &pkg,
            is_cask,
            true,
            askpass.as_ref(),
            &mut on_progress,
        )?;
        if run.needs_askpass_fallback {
            askpass = prepare_brew_askpass(&action_label);
            run = run_brew_upgrade_once(
                brew,
                &pkg,
                is_cask,
                true,
                askpass.as_ref(),
                &mut on_progress,
            )?;
        }
    }

    if run.success && !run.skipped {
        on_progress(1.0, crate::i18n::pick("升级完成", "Upgrade complete"));
        Ok(crate::i18n_ops::brew_upgrade_done(&pkg))
    } else if run.skipped {
        Err(crate::i18n_err::err_cn_colon(
            "本地 Homebrew 索引已最新，但未检测到可升级的新版本（可能已由应用内升级或并非当前 Cask 安装）",
            "Local Homebrew index is up to date, but no newer version was detected (may already be updated in-app or not installed via this Cask)",
            &run.last_line,
        ))
    } else {
        Err(run.failure_msg)
    }
}

/// 真实执行单个 Homebrew Formula / Cask 升级。
pub fn upgrade_homebrew_package(name: &str, is_cask: bool) -> Result<String, String> {
    upgrade_homebrew_package_with_progress(name, is_cask, |_, _| {})
}

/// 真实执行一键升级全部 Homebrew Formula & Cask。
pub fn upgrade_all_homebrew() -> Result<String, String> {
    let brew = find_brew().ok_or_else(|| {
        crate::i18n::pick("未检测到 Homebrew", "Homebrew not detected").to_string()
    })?;
    let exec_all = |use_askpass: bool| {
        let askpass = use_askpass
            .then(|| {
                prepare_brew_askpass(crate::i18n::pick(
                    "批量升级全部 Homebrew 软件",
                    "Upgrade all Homebrew packages",
                ))
            })
            .flatten();
        let mut cmd = Command::new(brew);
        cmd.args(["upgrade", "--greedy"]);
        apply_brew_sudo_askpass(&mut cmd, askpass.as_ref());
        cmd.output()
    };
    let touch_id = is_sudo_touch_id_enabled();
    let mut out = exec_all(!touch_id).map_err(|e| {
        crate::i18n_err::err_colon("执行 brew upgrade 失败", "Failed to run brew upgrade", e)
    })?;
    if !out.status.success() && touch_id {
        let se = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
        if se.contains("terminal is required") || se.contains("password is required") {
            out = exec_all(true).map_err(|e| {
                crate::i18n_err::err_colon(
                    "执行 brew upgrade 失败",
                    "Failed to run brew upgrade",
                    e,
                )
            })?;
        }
    }
    if out.status.success() {
        Ok(crate::i18n::pick(
            "Homebrew 全部可用更新已执行完毕",
            "All available Homebrew upgrades completed",
        )
        .into())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if let Some(auth_err) = crate::brew_askpass::classify_sudo_auth_failure(&stderr) {
            return Err(auth_err.to_string());
        }
        Err(if stderr.is_empty() {
            crate::i18n::pick(
                "部分更新可能失败，请在终端查看 brew upgrade",
                "Some upgrades may have failed; check brew upgrade in Terminal",
            )
            .into()
        } else {
            stderr
                .lines()
                .last()
                .unwrap_or_else(|| crate::i18n::pick("更新失败", "Update failed"))
                .to_string()
        })
    }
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
