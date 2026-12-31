use crate::app_replace::{PreviousApp, install_staged};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::process::quit_app;
use crate::trash::is_protected_path;
use crate::update_verify::{
    MAX_UPDATE_DOWNLOAD_BYTES, UnnotarizedPolicy, UpdateVerifySpec, create_secure_temp_dir,
    extract_zip_with_size_limit, is_https_url, open_https_url, read_app_version_info,
    unique_sibling_path, verify_app_for_replacement, verify_staged_after_policy,
    verify_update_package_integrity,
};

pub use crate::sparkle_check::{
    check_sparkle_updates, check_sparkle_updates_with_progress, display_installed_version,
    is_newer_than_app, is_newer_version, parse_appcast_latest, parse_appcast_latest_with_sig,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// 已自动下载、校验并替换安装完成，携带新版本号。
    Updated { new_version: String },
    /// 格式为 .pkg 或网页，已自动打开安装器/浏览器交给用户继续。
    OpenedExternally { message: String },
}

/// 从下载 URL 中识别安装包后缀（忽略 query 参数）。
pub fn detect_package_ext(url: &str) -> Option<&'static str> {
    let clean = url.split('?').next().unwrap_or(url).to_lowercase();
    if clean.ends_with(".zip") {
        Some("zip")
    } else if clean.ends_with(".dmg") {
        Some("dmg")
    } else if clean.ends_with(".pkg") {
        Some("pkg")
    } else {
        None
    }
}

struct DmgGuard {
    mount_point: PathBuf,
    mounted: bool,
}

/// 可靠卸载 DMG 挂载点：常规 `detach` 被 `syspolicyd` / `Spotlight` 短暂占用失败时退避重试并回退 `-force`，杜绝僵尸卷残留。
fn detach_dmg_reliable(mount_point: &Path) {
    for attempt in 0..3 {
        let ok = Command::new("/usr/bin/hdiutil")
            .args(["detach", "-quiet", "--"])
            .arg(mount_point)
            .status()
            .is_ok_and(|s| s.success());
        if ok || !mount_point.exists() {
            return;
        }
        if attempt < 2 {
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }
    let _ = Command::new("/usr/bin/hdiutil")
        .args(["detach", "-force", "-quiet", "--"])
        .arg(mount_point)
        .status();
}

impl Drop for DmgGuard {
    fn drop(&mut self) {
        if self.mounted {
            detach_dmg_reliable(&self.mount_point);
        }
    }
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 启动后台自愈：清扫 `$TMPDIR` 下因历史进程异常退出或强退遗留的本人属主孤儿 `appcycle-sparkle-*` / `appcycle-selfupdate-*` 目录与挂载点。
pub fn cleanup_stale_update_temp_dirs() -> usize {
    use std::os::unix::fs::MetadataExt;
    use std::time::{Duration, SystemTime};

    let base = std::env::temp_dir();
    let Ok(entries) = std::fs::read_dir(&base) else {
        return 0;
    };
    let my_uid = crate::proc_ffi::current_uid();
    let my_pid = std::process::id();
    let alive_pids: std::collections::HashSet<u32> = crate::proc_ffi::sample_all_processes()
        .into_iter()
        .map(|p| p.pid)
        .collect();
    let mut cleaned = 0usize;

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let rest = if let Some(r) = name.strip_prefix("appcycle-sparkle-") {
            r
        } else if let Some(r) = name.strip_prefix("appcycle-self-update-") {
            r
        } else if let Some(r) = name.strip_prefix("appcycle-release-check-") {
            r
        } else if let Some(r) = name.strip_prefix("appcycle-askpass-") {
            r
        } else if let Some(r) = name.strip_prefix("appcycle-selfupdate-") {
            r
        } else {
            continue;
        };
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() || meta.uid() != my_uid {
            continue;
        }

        // 新命名格式 `<prefix>-<pid>-<nanos>-<seq>`：检测 `<pid>` 是否已不存在；旧格式 `<prefix>-<ts>`：仅清理超过 2 小时的陈旧目录
        let segments: Vec<&str> = rest.split('-').collect();
        let is_stale = if segments.len() >= 3
            && let Ok(owner_pid) = segments[0].parse::<u32>()
        {
            owner_pid != my_pid
                && owner_pid > 1
                && !alive_pids.is_empty()
                && !alive_pids.contains(&owner_pid)
        } else {
            meta.modified()
                .ok()
                .and_then(|m| SystemTime::now().duration_since(m).ok())
                .is_some_and(|age| age > Duration::from_secs(2 * 3600))
        };

        if !is_stale {
            continue;
        }
        let mnt = path.join("mnt");
        if std::fs::symlink_metadata(&mnt).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
        {
            detach_dmg_reliable(&mnt);
        }
        if std::fs::remove_dir_all(&path).is_ok() {
            cleaned += 1;
        }
    }

    // 同步清理 ~/Library/Caches/ac_r/ 下因历史崩溃遗留的孤儿 `ap_<pid>_*` 与 `p<hex_pid>_*` 套接字目录
    if let Some(ac_r) = crate::fs_utils::home_dir().map(|h| h.join("Library/Caches/ac_r"))
        && std::fs::symlink_metadata(&ac_r)
            .is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir() && m.uid() == my_uid)
        && let Ok(rt_entries) = std::fs::read_dir(&ac_r)
    {
        for entry in rt_entries.flatten() {
            let p = entry.path();
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let owner_pid = if let Some(rest) = name.strip_prefix("ap_") {
                rest.split('_').next().and_then(|s| s.parse::<u32>().ok())
            } else if let Some(rest) = name.strip_prefix('p') {
                rest.split('_')
                    .next()
                    .and_then(|s| u32::from_str_radix(s, 16).ok())
            } else {
                None
            };
            let Some(pid) = owner_pid else {
                continue;
            };
            if pid != my_pid
                && pid > 1
                && !alive_pids.is_empty()
                && !alive_pids.contains(&pid)
                && std::fs::symlink_metadata(&p)
                    .is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir() && m.uid() == my_uid)
                && std::fs::remove_dir_all(&p).is_ok()
            {
                cleaned += 1;
            }
        }
    }

    cleaned
}

fn find_matching_app(
    root: &Path,
    expected_bundle_id: &str,
    depth: usize,
) -> Option<(PathBuf, String)> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        // 严禁跟随符号链接（例如 DMG 根目录常见的 `Applications -> /Applications` 软链！）
        let Ok(sym_meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if sym_meta.file_type().is_symlink() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) == Some("app") && sym_meta.is_dir() {
            let info_path = path.join("Contents/Info.plist");
            if let Some(dict) = crate::plist_safe::read_plist_dict_safe(&info_path) {
                let bid = dict
                    .get("CFBundleIdentifier")
                    .and_then(plist::Value::as_string)
                    .unwrap_or("");
                if bid == expected_bundle_id {
                    let ver = dict
                        .get("CFBundleShortVersionString")
                        .or_else(|| dict.get("CFBundleVersion"))
                        .and_then(plist::Value::as_string)
                        .unwrap_or_else(|| crate::i18n::pick("新版本", "New Version"))
                        .to_string();
                    return Some((path, ver));
                }
            }
        } else if sym_meta.is_dir()
            && depth > 1
            && let Some(found) = find_matching_app(&path, expected_bundle_id, depth - 1)
        {
            return Some(found);
        }
    }
    None
}

pub fn find_installer_pkg(root: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(sym_meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if sym_meta.file_type().is_symlink() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase());
        if matches!(ext.as_deref(), Some("pkg" | "mpkg")) {
            return Some(path);
        }
        if sym_meta.is_dir()
            && depth > 1
            && let Some(found) = find_installer_pkg(&path, depth - 1)
        {
            return Some(found);
        }
    }
    None
}

/// 安全的 Sparkle 一键自动更新（带实时下载/解压/校验/安装进度回调）。
pub fn auto_update_sparkle_app_with_progress<F>(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
    on_progress: F,
) -> Result<UpdateOutcome, String>
where
    F: FnMut(f32, &str) + Send,
{
    auto_update_sparkle_app_verified_with_progress(
        app_path_str,
        expected_bundle_id,
        app_name,
        download_url,
        &UpdateVerifySpec::default(),
        on_progress,
    )
}

pub fn auto_update_sparkle_app_verified_with_progress<F>(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
    spec: &UpdateVerifySpec,
    on_progress: F,
) -> Result<UpdateOutcome, String>
where
    F: FnMut(f32, &str) + Send,
{
    update_with_snapshot_policy(
        app_path_str,
        expected_bundle_id,
        app_name,
        download_url,
        spec,
        if crate::settings::AppSettings::load().auto_backup_before_update {
            SnapshotPolicy::Required
        } else {
            SnapshotPolicy::Disabled
        },
        on_progress,
    )
}

pub enum SnapshotPolicy<'a> {
    Disabled,
    Required,
    ConfirmOnce(&'a dyn Fn(&str) -> bool),
}

impl SnapshotPolicy<'_> {
    pub(crate) fn prepare(
        self,
        name: &str,
        create: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        if matches!(self, Self::Disabled) {
            return Ok(());
        }
        if let Err(err) = create() {
            let tag = crate::i18n::pick("回滚快照", "Rollback Snapshot");
            let msg = crate::i18n_err::sparkle_snapshot_failed(name, &err);
            crate::console_log::append_console_log(tag, &msg, true);
            if !matches!(self, Self::ConfirmOnce(confirm) if confirm(&err)) {
                return Err(crate::i18n_err::sparkle_snapshot_stopped(&msg));
            }
            crate::console_log::append_console_log(
                tag,
                &crate::i18n_ops::sparkle_confirmed_no_snapshot(name),
                false,
            );
        }
        Ok(())
    }
}

pub fn update_with_snapshot_policy<F: FnMut(f32, &str) + Send>(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
    spec: &UpdateVerifySpec,
    snapshot: SnapshotPolicy<'_>,
    on_progress: F,
) -> Result<UpdateOutcome, String> {
    update_with_policies(
        app_path_str,
        expected_bundle_id,
        app_name,
        download_url,
        spec,
        snapshot,
        UnnotarizedPolicy::Deny,
        on_progress,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn update_with_policies<F: FnMut(f32, &str) + Send>(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
    spec: &UpdateVerifySpec,
    snapshot: SnapshotPolicy<'_>,
    unnotarized: UnnotarizedPolicy<'_>,
    mut on_progress: F,
) -> Result<UpdateOutcome, String> {
    let app_path = Path::new(app_path_str);
    if is_protected_path(app_path) {
        return Err(crate::i18n::pick(
            "受系统保护的应用，拒绝自动替换",
            "System-protected app; automatic replacement denied",
        )
        .into());
    }
    if !is_https_url(download_url) {
        return Err(crate::i18n::pick(
            "出于安全考虑，仅允许 HTTPS 更新下载地址",
            "For security, only HTTPS update download URLs are allowed",
        )
        .into());
    }

    let Some(ext) = detect_package_ext(download_url) else {
        if crate::electron::is_metadata_feed_url(download_url) {
            return Err(crate::i18n::pick(
                "该更新链接指向清单文件而非安装包，请直接在应用内检查更新",
                "This update URL points to a manifest file rather than an installer; check for updates inside the app",
            )
            .into());
        }
        open_https_url(download_url)?;
        return Ok(UpdateOutcome::OpenedExternally {
            message: crate::i18n_ops::sparkle_opened_update_page(app_name),
        });
    };

    let temp_dir = create_secure_temp_dir("appcycle-sparkle")?;
    let _temp_guard = TempDirGuard(temp_dir.clone());

    let pkg_file = temp_dir.join(format!("update.{}", ext));

    // 先通过 HEAD 探测总大小（用于实时百分比），带上常规 User-Agent 降低 CDN 403 误拦
    let browser_ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    on_progress(
        0.03,
        crate::i18n::pick("连接更新服务器…", "Connecting to update server…"),
    );
    let total_bytes: u64 = Command::new("/usr/bin/curl")
        .args([
            "-fsSIL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-A",
            browser_ua,
            "--max-time",
            "4",
            "--",
            download_url,
        ])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .rev()
                .find_map(|line| {
                    let lower = line.to_lowercase();
                    lower
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<u64>().ok())
                })
        })
        .unwrap_or(0);

    if total_bytes > MAX_UPDATE_DOWNLOAD_BYTES {
        return Err(crate::i18n_err::sparkle_pkg_too_large(
            &crate::models::format_size(total_bytes),
        ));
    }

    // 异步启动 curl 下载（加 -sS 屏蔽表头噪音与 --max-filesize 硬上限），每 150ms 上报真实已下载字节进度
    let max_size_arg = MAX_UPDATE_DOWNLOAD_BYTES.to_string();
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            &max_size_arg,
            "-A",
            browser_ua,
            "--max-time",
            "300",
            "-o",
        ])
        .arg(&pkg_file)
        .arg("--")
        .arg(download_url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            crate::i18n_err::err_colon("调用 curl 下载失败", "Failed to run curl download", e)
        })?;

    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                let cur = pkg_file.metadata().map(|m| m.len()).unwrap_or(0);
                if total_bytes > 0 {
                    let dl_ratio = (cur as f32 / total_bytes as f32).clamp(0.0, 1.0);
                    let overall = 0.05 + 0.67 * dl_ratio;
                    let msg = crate::i18n_ops::sparkle_downloading_pct(
                        (dl_ratio * 100.0).round() as u32,
                        &crate::models::format_size(cur),
                        &crate::models::format_size(total_bytes),
                    );
                    on_progress(overall, &msg);
                } else {
                    let msg = crate::i18n_ops::sparkle_downloading_bytes(
                        &crate::models::format_size(cur),
                    );
                    on_progress(0.35, &msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            Err(e) => {
                return Err(crate::i18n_err::err_colon(
                    "等待下载进程失败",
                    "Failed waiting for download process",
                    e,
                ));
            }
        }
    };

    if !status.success() {
        let mut stderr_buf = String::new();
        if let Some(mut se) = child.stderr.take() {
            use std::io::Read;
            let _ = se.read_to_string(&mut stderr_buf);
        }
        let last_line = stderr_buf
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        let friendly = if last_line.contains("error: 403") {
            crate::i18n_err::v_msg(
                "服务器拒绝直链下载 (HTTP 403)，请点击「浏览器下载」",
                "Server denied direct download (HTTP 403); use Browser Download",
            )
        } else if last_line.contains("error: 404") {
            crate::i18n_err::v_msg(
                "更新包链接已失效 (HTTP 404)",
                "Update package URL not found (HTTP 404)",
            )
        } else if last_line.is_empty() {
            crate::i18n_err::v_msg("下载更新包失败", "Failed to download update package")
        } else {
            crate::i18n_err::err_cn_colon("下载失败", "Download failed", last_line)
        };
        return Err(friendly);
    }

    let pinned_pkg_sha256 = crate::update_verify::compute_file_sha256_hex(&pkg_file)?;
    verify_update_package_integrity(&pkg_file, app_path, spec, &mut on_progress)?;
    if crate::update_verify::compute_file_sha256_hex(&pkg_file)? != pinned_pkg_sha256 {
        return Err(crate::i18n_err::v_msg(
            "更新包在完整性校验期间发生并发变更，已安全中止安装",
            "Update package changed concurrently during integrity check; installation aborted safely",
        ));
    }

    if ext == "pkg" {
        on_progress(
            0.87,
            crate::i18n::pick(
                "校验 .pkg 安装包签名与开发者身份…",
                "Verifying .pkg installer signature and developer identity…",
            ),
        );
        crate::update_verify::verify_pkg_signature_for_app(&pkg_file, app_path)?;
        if app_path.exists() {
            snapshot.prepare(app_name, || {
                on_progress(
                    0.89,
                    crate::i18n::pick(
                        "正在创建更新前 APFS 快照备份…",
                        "Creating pre-update APFS snapshot backup…",
                    ),
                );
                let old_ver = read_app_version_info(app_path)
                    .map(|(v, _)| v)
                    .unwrap_or_else(|| "unknown".into());
                crate::rollback::create_apfs_snapshot(
                    app_path,
                    expected_bundle_id,
                    app_name,
                    &old_ver,
                )
                .map(|_| ())
            })?;
        }
        let raw_name = download_url
            .split('?')
            .next()
            .unwrap_or(download_url)
            .rsplit('/')
            .next()
            .filter(|s| s.to_lowercase().ends_with(".pkg"))
            .map(str::to_string)
            .unwrap_or_else(|| format!("{}-update.pkg", app_name));
        return crate::sparkle_pkg::verify_and_install_pkg_silently_or_open(
            &pkg_file,
            app_path,
            app_name,
            &raw_name,
            Some(&pinned_pkg_sha256),
            &mut on_progress,
        );
    }

    let mut dmg_guard = DmgGuard {
        mount_point: temp_dir.join("mnt"),
        mounted: false,
    };
    let search_root = if ext == "zip" {
        on_progress(0.76, crate::i18n_verify::spk_step("zip"));
        let extract_dir = temp_dir.join("extract");
        std::fs::create_dir_all(&extract_dir).map_err(|e| {
            crate::i18n_err::err_colon(
                "创建解压目录失败",
                "Failed to create extraction directory",
                e,
            )
        })?;
        extract_zip_with_size_limit(&pkg_file, &extract_dir)?;
        extract_dir
    } else {
        on_progress(0.76, crate::i18n_verify::spk_step("dmg"));
        std::fs::create_dir_all(&dmg_guard.mount_point).map_err(|e| {
            crate::i18n_err::err_colon(
                "创建挂载目录失败",
                "Failed to create mount point directory",
                e,
            )
        })?;
        let attach = Command::new("/usr/bin/hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-quiet", "-mountpoint"])
            .arg(&dmg_guard.mount_point)
            .arg(&pkg_file)
            .output()
            .map_err(|e| crate::i18n_err::err_colon("挂载 DMG 失败", "Failed to mount DMG", e))?;
        if !attach.status.success() {
            return Err(crate::i18n_verify::spk_err("mount"));
        }
        dmg_guard.mounted = true;
        if crate::update_verify::compute_file_sha256_hex(&pkg_file)? != pinned_pkg_sha256 {
            return Err(crate::i18n_verify::spk_err("changed"));
        }
        dmg_guard.mount_point.clone()
    };

    on_progress(0.84, crate::i18n_verify::spk_step("sig"));
    let Some((new_app_path, new_version)) = find_matching_app(&search_root, expected_bundle_id, 2)
    else {
        // 部分应用（如 AdGuard）的 Sparkle DMG 内置的是 .pkg/.mpkg 安装器而非直接的 .app；
        // 复制到 ~/Downloads（避免随临时挂载点被卸载）后交由 macOS 安装器引导更新。
        if let Some(nested_pkg) = find_installer_pkg(&search_root, 2) {
            on_progress(0.87, crate::i18n_verify::spk_step("pkg_sig"));
            crate::update_verify::verify_pkg_signature_for_app(&nested_pkg, app_path)?;
            let pinned_nested_sha = crate::update_verify::compute_file_sha256_hex(&nested_pkg).ok();
            if app_path.exists() {
                snapshot.prepare(app_name, || {
                    on_progress(0.89, crate::i18n_verify::spk_step("snap"));
                    let old_ver = read_app_version_info(app_path)
                        .map(|(v, _)| v)
                        .unwrap_or_else(|| "unknown".into());
                    crate::rollback::create_apfs_snapshot(
                        app_path,
                        expected_bundle_id,
                        app_name,
                        &old_ver,
                    )
                    .map(|_| ())
                })?;
            }
            let pkg_name = nested_pkg
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("installer.pkg")
                .to_string();
            return crate::sparkle_pkg::verify_and_install_pkg_silently_or_open(
                &nested_pkg,
                app_path,
                app_name,
                &pkg_name,
                pinned_nested_sha.as_deref(),
                &mut on_progress,
            );
        }
        return Err(crate::i18n_err::v_msg(
            "更新包内未找到匹配的 Bundle ID 应用或 .pkg 安装器，已中止替换",
            "No matching Bundle ID app or .pkg installer found in update archive; replacement aborted",
        ));
    };

    if let (Ok(new_canon), Ok(app_canon)) = (new_app_path.canonicalize(), app_path.canonicalize())
        && new_canon == app_canon
    {
        return Err(crate::i18n_err::v_msg(
            "更新包解析到了本地旧版自身，已安全中止替换",
            "Update package resolved to the existing local app; replacement aborted safely",
        ));
    }

    if let Some((old_short, old_build)) = read_app_version_info(app_path)
        && !is_newer_than_app(&new_version, &old_short, old_build.as_deref())
    {
        return Err(crate::i18n_err::sparkle_downgrade_blocked(
            &new_version,
            &old_short,
        ));
    }

    let allow_unnotarized = verify_app_for_replacement(
        app_path,
        &new_app_path,
        spec,
        app_name,
        &new_version,
        unnotarized,
    )?;

    snapshot.prepare(app_name, || {
        on_progress(
            0.88,
            crate::i18n::pick(
                "正在创建更新前 APFS 快照备份…",
                "Creating pre-update APFS snapshot backup…",
            ),
        );
        let old_ver = read_app_version_info(app_path)
            .map(|(v, _)| v)
            .unwrap_or_else(|| "unknown".into());
        crate::rollback::create_apfs_snapshot(app_path, expected_bundle_id, app_name, &old_ver)
            .map(|_| ())
    })?;

    on_progress(
        0.91,
        crate::i18n::pick(
            "正在暂存新版并退出旧版…",
            "Staging new version and quitting old app…",
        ),
    );
    let staged_path = unique_sibling_path(app_path, "appcycle_staged")?;
    let stage = Command::new("/usr/bin/ditto")
        .arg(&new_app_path)
        .arg(&staged_path)
        .output();
    match stage {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let _ = std::fs::remove_dir_all(&staged_path);
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(crate::i18n_err::err_cn_colon(
                "暂存新版失败（旧版未改动）",
                "Failed to stage new version (existing app unchanged)",
                stderr,
            ));
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staged_path);
            return Err(crate::i18n_err::err_cn_colon(
                "暂存新版异常（旧版未改动）",
                "Error staging new version (existing app unchanged)",
                e,
            ));
        }
    }

    if let Err(err) = verify_staged_after_policy(app_path, &staged_path, allow_unnotarized) {
        let _ = std::fs::remove_dir_all(&staged_path);
        return Err(err);
    }
    let _ = quit_app(expected_bundle_id, app_name);
    std::thread::sleep(std::time::Duration::from_millis(450));

    on_progress(
        0.96,
        crate::i18n::pick(
            "正在原子切换新版应用…",
            "Atomically swapping to new app bundle…",
        ),
    );
    install_staged(&staged_path, app_path, PreviousApp::Trash)?;

    on_progress(1.0, crate::i18n::pick("更新完成", "Update complete"));
    Ok(UpdateOutcome::Updated { new_version })
}

pub fn auto_update_sparkle_app(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
) -> Result<UpdateOutcome, String> {
    auto_update_sparkle_app_with_progress(
        app_path_str,
        expected_bundle_id,
        app_name,
        download_url,
        |_, _| {},
    )
}
