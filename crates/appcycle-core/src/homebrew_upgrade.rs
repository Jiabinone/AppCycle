use std::path::Path;
use std::process::Command;

use crate::brew_askpass::{
    apply_brew_sudo_askpass, is_sudo_touch_id_enabled, prepare_brew_askpass,
};
use crate::homebrew::{find_brew, is_valid_brew_package_name, run_brew_upgrade_once};

/// Homebrew 升级执行结果：区分真正完成升级与本机应用已通过应用内自更新到达最新版。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrewUpgradeOutcome {
    Upgraded(String),
    AlreadyUpToDate {
        current_version: String,
        message: String,
    },
}

impl BrewUpgradeOutcome {
    pub fn into_message(self) -> String {
        match self {
            Self::Upgraded(msg) | Self::AlreadyUpToDate { message: msg, .. } => msg,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Upgraded(msg) | Self::AlreadyUpToDate { message: msg, .. } => msg,
        }
    }
}

/// 生成「本地应用已处于最新版本并同步状态」的本地化提示文案。
pub fn format_app_already_up_to_date(name: &str, current_version: &str) -> String {
    crate::i18n_ops::app_already_up_to_date(name, current_version)
}

/// 检查磁盘上的 `.app` 是否已达到或超过预期版本（如应用内静默自更新完成）。
pub fn check_disk_app_already_up_to_date(
    app_path: Option<&Path>,
    expected_version: Option<&str>,
) -> Option<String> {
    let path = app_path?;
    let expected = expected_version?.trim();
    if expected.is_empty() {
        return None;
    }
    let (disk_ver, disk_build) = crate::update_verify::read_app_version_info(path)?;
    if crate::sparkle::is_newer_than_app(expected, &disk_ver, disk_build.as_deref()) {
        return None;
    }
    Some(crate::sparkle::display_installed_version(
        &disk_ver,
        disk_build.as_deref(),
        expected,
    ))
}

fn already_up_to_date_outcome(
    pkg: &str,
    current_version: String,
    on_progress: &mut impl FnMut(f32, &str),
) -> BrewUpgradeOutcome {
    let msg = format_app_already_up_to_date(pkg, &current_version);
    crate::console_log::append_console_log(
        crate::i18n::pick("Brew升级", "Brew Upgrade"),
        &format!("# skipped: {} already at {} on disk", pkg, current_version),
        false,
    );
    on_progress(1.0, crate::i18n::pick("已是最新版本", "Already up to date"));
    BrewUpgradeOutcome::AlreadyUpToDate {
        current_version,
        message: msg,
    }
}

/// 执行单个 Homebrew Formula / Cask 升级，并在执行前与跳过重试前核对磁盘 `.app` 实况版本，
/// 避免已由应用内自更新到最新版（如 Warp / Chrome 等 `auto_updates` Cask）时误报升级失败。
pub fn upgrade_homebrew_package_checked_with_progress<F>(
    name: &str,
    is_cask: bool,
    app_path: Option<&Path>,
    expected_version: Option<&str>,
    mut on_progress: F,
) -> Result<BrewUpgradeOutcome, String>
where
    F: FnMut(f32, &str) + Send,
{
    let pkg = name.replace(" (Formula)", "").trim().to_string();
    if !is_valid_brew_package_name(&pkg) {
        return Err(crate::i18n_err::err_cn_colon(
            "非法的 Homebrew 包名",
            "Invalid Homebrew package name",
            &pkg,
        ));
    }

    if is_cask && let Some(cur_ver) = check_disk_app_already_up_to_date(app_path, expected_version)
    {
        return Ok(already_up_to_date_outcome(&pkg, cur_ver, &mut on_progress));
    }

    let brew = find_brew().ok_or_else(|| {
        crate::i18n::pick("未检测到 Homebrew", "Homebrew not detected").to_string()
    })?;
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
        if is_cask
            && let Some(cur_ver) = check_disk_app_already_up_to_date(app_path, expected_version)
        {
            return Ok(already_up_to_date_outcome(&pkg, cur_ver, &mut on_progress));
        }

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
        Ok(BrewUpgradeOutcome::Upgraded(
            crate::i18n_ops::brew_upgrade_done(&pkg),
        ))
    } else if run.skipped {
        if is_cask
            && let Some(cur_ver) = check_disk_app_already_up_to_date(app_path, expected_version)
        {
            return Ok(already_up_to_date_outcome(&pkg, cur_ver, &mut on_progress));
        }
        Err(crate::i18n_err::err_cn_colon(
            "本地 Homebrew 索引已最新，但未检测到可升级的新版本（可能已由应用内升级或并非当前 Cask 安装）",
            "Local Homebrew index is up to date, but no newer version was detected (may already be updated in-app or not installed via this Cask)",
            &run.last_line,
        ))
    } else {
        Err(run.failure_msg)
    }
}

/// 真实执行单个 Homebrew Formula / Cask 升级（附带磁盘版本预检，适用于 CLI 等无进度回调场景）。
pub fn upgrade_homebrew_package_checked(
    name: &str,
    is_cask: bool,
    app_path: Option<&Path>,
    expected_version: Option<&str>,
) -> Result<BrewUpgradeOutcome, String> {
    upgrade_homebrew_package_checked_with_progress(
        name,
        is_cask,
        app_path,
        expected_version,
        |_, _| {},
    )
}

/// 真实执行单个 Homebrew Formula / Cask 升级（优先走 macOS `sudo` Touch ID 指纹，未启用或取消指纹时无缝切入 GPUI 原生授权弹窗）。
pub fn upgrade_homebrew_package_with_progress<F>(
    name: &str,
    is_cask: bool,
    on_progress: F,
) -> Result<String, String>
where
    F: FnMut(f32, &str) + Send,
{
    upgrade_homebrew_package_checked_with_progress(name, is_cask, None, None, on_progress)
        .map(BrewUpgradeOutcome::into_message)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppEntry, AppSource, Arch};

    fn make_temp_app(dir_name: &str, short_ver: &str, build_ver: &str) -> std::path::PathBuf {
        let unique = format!(
            "appcycle-test-{}-{}-{}",
            dir_name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        let app_dir = root.join(format!("{}.app", dir_name));
        let contents = app_dir.join("Contents");
        std::fs::create_dir_all(&contents).unwrap();
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>dev.warp.Warp-Stable</string>
    <key>CFBundleShortVersionString</key><string>{short_ver}</string>
    <key>CFBundleVersion</key><string>{build_ver}</string>
</dict>
</plist>"#
        );
        std::fs::write(contents.join("Info.plist"), plist).unwrap();
        app_dir
    }

    #[test]
    fn warp_in_app_auto_update_is_detected_as_already_up_to_date() {
        let app_dir = make_temp_app("Warp", "0.2026.12.30.08.15.01", "0.2026.12.30.08.15.01");
        let cur =
            check_disk_app_already_up_to_date(Some(&app_dir), Some("0.2026.12.30.08.15.stable_01"));
        assert_eq!(cur.as_deref(), Some("0.2026.12.30.08.15.01"));

        let mut progress_seen = Vec::new();
        let outcome = upgrade_homebrew_package_checked_with_progress(
            "warp",
            true,
            Some(&app_dir),
            Some("0.2026.12.30.08.15.stable_01"),
            |ratio, msg| progress_seen.push((ratio, msg.to_string())),
        )
        .expect("already updated app should reconcile cleanly instead of failing");

        match outcome {
            BrewUpgradeOutcome::AlreadyUpToDate {
                current_version,
                message,
            } => {
                assert_eq!(current_version, "0.2026.12.30.08.15.01");
                assert!(message.contains("0.2026.12.30.08.15.01"));
            }
            BrewUpgradeOutcome::Upgraded(_) => panic!("expected AlreadyUpToDate"),
        }
        assert!(progress_seen.iter().any(|(r, _)| *r >= 0.99));

        let _ = std::fs::remove_dir_all(app_dir.parent().unwrap());
    }

    #[test]
    fn older_warp_app_on_disk_is_not_treated_as_up_to_date() {
        let app_dir = make_temp_app("WarpOld", "0.2026.12.16.08.18.00", "0.2026.12.16.08.18.00");
        assert_eq!(
            check_disk_app_already_up_to_date(Some(&app_dir), Some("0.2026.12.30.08.15.stable_01")),
            None
        );
        let _ = std::fs::remove_dir_all(app_dir.parent().unwrap());
    }

    #[test]
    fn refresh_app_versions_from_disk_updates_stale_cached_entry() {
        let app_dir = make_temp_app(
            "WarpRefresh",
            "0.2026.12.30.08.15.01",
            "0.2026.12.30.08.15.01",
        );
        let mut apps = vec![AppEntry {
            id: 35,
            name: "Warp".into(),
            icon_text: "WA".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: "dev.warp.Warp-Stable".into(),
            version: "0.2026.12.16.08.18.00".into(),
            build_version: Some("0.2026.12.16.08.18.00".into()),
            new_version: Some("0.2026.12.30.08.15.stable_01".into()),
            sparkle_feed: None,
            source: AppSource::Homebrew,
            arch: Arch::Arm64,
            signed_by: "Homebrew Cask".into(),
            path: app_dir.to_string_lossy().into_owned(),
            binary_size_bytes: 0,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: true,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }];

        let patches = crate::refresh_app_versions_from_disk(&mut apps);
        assert_eq!(patches.len(), 1);
        assert_eq!(patches[0].0, 35);
        assert_eq!(patches[0].1, "0.2026.12.30.08.15.01");
        assert_eq!(apps[0].version, "0.2026.12.30.08.15.01");
        assert_eq!(
            apps[0].build_version.as_deref(),
            Some("0.2026.12.30.08.15.01")
        );

        let _ = std::fs::remove_dir_all(app_dir.parent().unwrap());
    }
}
