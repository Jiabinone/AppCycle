use crate::app_replace::{PreviousApp, install_staged};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;

use crate::fs_utils::home_dir;
use crate::sparkle::is_newer_version;
use crate::update_verify::{
    create_secure_temp_dir, extract_zip_with_size_limit, is_https_url, read_app_version_info,
    unique_sibling_path, verify_ed25519_file, verify_sha256_hex,
};

pub const APPCYCLE_BUNDLE_ID: &str = "com.appcycle.desktop";
pub const APPCYCLE_REPO_OWNER: &str = "Jiabinone";
pub const APPCYCLE_REPO_NAME: &str = "AppCycle";
pub const APPCYCLE_RELEASES_API: &str =
    "https://api.github.com/repos/Jiabinone/AppCycle/releases/latest";

/// AppCycle 官方 Release 离线 Ed25519 验签公钥（32 字节 Base64）。
pub const APPCYCLE_RELEASE_PUBKEY_B64: &str = "YFxtv+9bEtMNh2cW7fh66cLNuvx9mjqA8EPiKvpBMTc=";

const MAX_RELEASE_META_BYTES: &str = "2097152"; // 2 MiB
const MAX_SIG_FILE_BYTES: u64 = 4096; // 4 KiB
const MAX_ZIP_BYTES: u64 = 104857600; // 100 MiB

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfUpdateRelease {
    pub version: String,
    pub tag_name: String,
    pub notes: String,
    pub html_url: String,
    pub zip_url: String,
    pub zip_name: String,
    pub sha256_url: Option<String>,
    pub sig_url: Option<String>,
}

impl SelfUpdateRelease {
    /// 是否具备完整双密码学校验（SHA-256 + Ed25519 离线签名），支持应用内一键替换。
    pub fn supports_verified_in_place_update(&self) -> bool {
        self.sha256_url.is_some() && self.sig_url.is_some()
    }
}

#[derive(Debug, Deserialize)]
struct GhReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GhLatestRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhReleaseAsset>,
}

/// 校验 GitHub Release 资产 URL 仅使用 HTTPS 且主机属于 GitHub 官方分发域名。
pub fn is_trusted_github_asset_url(url: &str) -> bool {
    if !is_https_url(url) {
        return false;
    }
    let after_scheme = &url["https://".len()..];
    let host = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        host.as_str(),
        "github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
    )
}

/// 校验 GitHub Release 网页链接归属于 AppCycle 官方仓库。
pub fn is_trusted_release_html_url(url: &str) -> bool {
    is_https_url(url) && url.starts_with("https://github.com/Jiabinone/AppCycle/")
}

/// 从 `.sha256` 文件内容提取 64 位十六进制 SHA-256 摘要。
pub fn parse_sha256_file_content(raw: &str) -> Option<String> {
    let token = raw.split_whitespace().next()?.trim();
    if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

/// 纯函数：解析 GitHub Releases latest JSON，严防降级、跳过 draft/prerelease 并校验资产域名。
pub fn parse_latest_release_json(
    raw: &str,
    current_version: &str,
) -> Result<Option<SelfUpdateRelease>, String> {
    let parsed: GhLatestRelease = serde_json::from_str(raw).map_err(|e| {
        crate::i18n_err::err_colon("解析 Release 信息失败", "Failed to parse release info", e)
    })?;
    if parsed.draft || parsed.prerelease {
        return Ok(None);
    }
    let version = parsed
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if version.is_empty() {
        return Err(crate::i18n::pick(
            "远端 Release 版本号为空",
            "Remote release version is empty",
        )
        .into());
    }
    if !is_newer_version(&version, current_version) {
        return Ok(None);
    }
    if !is_trusted_release_html_url(&parsed.html_url) {
        return Err(crate::i18n::pick(
            "远端 Release 页面链接不在受信任的 GitHub 仓库域名下",
            "Remote release URL is not on a trusted GitHub repository host",
        )
        .into());
    }

    let expected_zip_name = format!("AppCycle-{}-arm64-macos.zip", version);
    let zip_asset = parsed
        .assets
        .iter()
        .find(|a| a.name == expected_zip_name)
        .or_else(|| {
            parsed
                .assets
                .iter()
                .find(|a| a.name.starts_with("AppCycle-") && a.name.ends_with("-macos.zip"))
        });
    let Some(zip_asset) = zip_asset else {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("v{} 尚未上传 macOS 安装包资产", version),
            crate::i18n::Locale::En => {
                format!("v{} has no macOS package asset uploaded yet", version)
            }
        });
    };
    if !is_trusted_github_asset_url(&zip_asset.browser_download_url) {
        return Err(crate::i18n::pick(
            "安装包下载链接不在受信任的 HTTPS 域名下",
            "Package download URL is not on a trusted HTTPS host",
        )
        .into());
    }

    let sha_name = format!("{}.sha256", zip_asset.name);
    let sig_name = format!("{}.sig", zip_asset.name);
    let sha256_url = parsed
        .assets
        .iter()
        .find(|a| a.name == sha_name)
        .map(|a| a.browser_download_url.clone())
        .filter(|u| is_trusted_github_asset_url(u));
    let sig_url = parsed
        .assets
        .iter()
        .find(|a| a.name == sig_name)
        .map(|a| a.browser_download_url.clone())
        .filter(|u| is_trusted_github_asset_url(u));

    Ok(Some(SelfUpdateRelease {
        version,
        tag_name: parsed.tag_name,
        notes: parsed.body.unwrap_or_default().trim().to_string(),
        html_url: parsed.html_url,
        zip_url: zip_asset.browser_download_url.clone(),
        zip_name: zip_asset.name.clone(),
        sha256_url,
        sig_url,
    }))
}

/// 联网检查 GitHub Releases 最新版本（仅 HTTPS + 限量读）。
pub fn check_self_update(current_version: &str) -> Result<Option<SelfUpdateRelease>, String> {
    if crate::settings::offline_checks() {
        return Err(crate::i18n::pick("离线模式已开启", "Offline mode is enabled").into());
    }
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            MAX_RELEASE_META_BYTES,
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: AppCycle-Updater",
            APPCYCLE_RELEASES_API,
        ])
        .output()
        .map_err(|e| {
            crate::i18n_err::err_colon(
                "无法执行 curl 检查更新",
                "Failed to run curl to check updates",
                e,
            )
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            crate::i18n::pick(
                "检查 GitHub 更新失败，请稍后重试",
                "Failed to check GitHub updates; please try again later",
            )
            .into()
        } else {
            crate::i18n_err::err_colon("检查更新失败", "Update check failed", stderr)
        });
    }
    let body = String::from_utf8_lossy(&out.stdout);
    parse_latest_release_json(&body, current_version)
}

/// 判定给定可执行路径是否对应允许原地更新的 `/Applications/AppCycle.app` 或 `~/Applications/AppCycle.app`。
pub fn resolve_updatable_bundle_from_exe(exe_path: &Path) -> Option<PathBuf> {
    let macos_dir = exe_path.parent()?;
    if macos_dir.file_name()?.to_str()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()?.to_str()? != "Contents" {
        return None;
    }
    let app_bundle = contents_dir.parent()?;
    if app_bundle.file_name()?.to_str()? != "AppCycle.app" {
        return None;
    }
    let parent = app_bundle.parent()?;
    let in_system_apps = parent == Path::new("/Applications");
    let in_user_apps = home_dir().is_some_and(|h| parent == h.join("Applications"));
    if !in_system_apps && !in_user_apps {
        return None;
    }
    let meta = fs::symlink_metadata(app_bundle).ok()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return None;
    }
    Some(app_bundle.to_path_buf())
}

/// 检测当前运行的 AppCycle 是否位于允许原地一键更新的 `.app` 路径。
pub fn current_updatable_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    resolve_updatable_bundle_from_exe(&exe)
}

fn fetch_small_https_text(url: &str, label: &str) -> Result<String, String> {
    if !is_trusted_github_asset_url(url) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("{} 链接不受信任", label),
            crate::i18n::Locale::En => format!("Untrusted URL for {}", label),
        });
    }
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            &MAX_SIG_FILE_BYTES.to_string(),
            "--max-time",
            "20",
            "-H",
            "User-Agent: AppCycle-Updater",
            url,
        ])
        .output()
        .map_err(|e| match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("下载 {} 失败: {}", label, e),
            crate::i18n::Locale::En => format!("Failed to download {}: {}", label, e),
        })?;
    if !out.status.success() {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("下载 {} 失败（HTTP 状态异常）", label),
            crate::i18n::Locale::En => {
                format!("Failed to download {} (unexpected HTTP status)", label)
            }
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn download_https_zip_with_progress<F>(
    url: &str,
    dest: &Path,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32, &str) + Send,
{
    if !is_trusted_github_asset_url(url) {
        return Err(
            crate::i18n::pick("安装包下载链接不受信任", "Untrusted package download URL").into(),
        );
    }
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-fSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            &MAX_ZIP_BYTES.to_string(),
            "--max-time",
            "180",
            "-#",
            "-H",
            "User-Agent: AppCycle-Updater",
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            crate::i18n_err::err_colon("启动 curl 下载失败", "Failed to start curl download", e)
        })?;

    let prog = Arc::new(Mutex::new((
        0.12f32,
        crate::i18n::pick(
            "正在连接 GitHub 下载更新包…",
            "Connecting to GitHub to download update…",
        )
        .to_string(),
    )));
    let stderr = child.stderr.take();
    let p_reader = prog.clone();
    let t = std::thread::spawn(move || {
        let Some(mut r) = stderr else {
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
                if ch == '\r' || ch == '\n' {
                    let line = cur.trim().to_string();
                    cur.clear();
                    if let Some(pct) = crate::homebrew::parse_brew_percent(&line)
                        && let Ok(mut g) = p_reader.lock()
                    {
                        g.0 = (0.14 + 0.56 * pct).clamp(g.0, 0.70);
                        g.1 = format!(
                            "{} {}%",
                            crate::i18n::pick("正在下载更新包", "Downloading update"),
                            (pct * 100.0).round() as u32
                        );
                    }
                } else {
                    cur.push(ch);
                }
            }
        }
    });

    let status = loop {
        if let Ok(g) = prog.lock() {
            on_progress(g.0, &g.1);
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(Duration::from_millis(120)),
            Err(e) => {
                return Err(crate::i18n_err::err_colon(
                    "等待下载结束失败",
                    "Failed waiting for download",
                    e,
                ));
            }
        }
    };
    let _ = t.join();

    if !status.success() {
        return Err(crate::i18n::pick(
            "下载更新包失败，请检查网络连接",
            "Failed to download update package; check your network connection",
        )
        .into());
    }
    Ok(())
}

fn verify_bundle_id_and_signature(app_path: &Path, expected_version: &str) -> Result<(), String> {
    let meta = fs::symlink_metadata(app_path).map_err(|e| {
        crate::i18n_err::err_colon("读取新版应用失败", "Failed to inspect new app bundle", e)
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(crate::i18n::pick(
            "更新包内 AppCycle.app 非法（疑似软链接）",
            "Invalid AppCycle.app in update package (suspected symlink)",
        )
        .into());
    }
    let plist_val = crate::plist_safe::read_plist_value_safe(&app_path.join("Contents/Info.plist"))
        .map_err(|e| {
            crate::i18n_err::err_colon(
                "读取新版 Info.plist 失败",
                "Failed to read new Info.plist",
                e,
            )
        })?;
    let dict = plist_val.as_dictionary().ok_or_else(|| {
        crate::i18n::pick("新版 Info.plist 格式无效", "Invalid new Info.plist format").to_string()
    })?;
    let bid = dict
        .get("CFBundleIdentifier")
        .and_then(plist::Value::as_string)
        .unwrap_or("");
    if bid != APPCYCLE_BUNDLE_ID {
        return Err(crate::i18n_err::err_cn_colon(
            "新版 Bundle ID 不匹配",
            "New Bundle ID mismatch",
            bid,
        ));
    }
    let Some((ver, _)) = read_app_version_info(app_path) else {
        return Err(
            crate::i18n::pick("无法读取新版版本号", "Unable to read new app version").into(),
        );
    };
    if ver != expected_version {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => {
                format!(
                    "新版包内版本 ({}) 与 Release 版本 ({}) 不一致",
                    ver, expected_version
                )
            }
            crate::i18n::Locale::En => format!(
                "Bundled version ({}) does not match release version ({})",
                ver, expected_version
            ),
        });
    }
    // 版本必须精确匹配。客户端在下载前单独检查 Release 版本高于当前版本。
    let cs = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "--"])
        .arg(app_path)
        .output()
        .map_err(|e| {
            crate::i18n_err::err_colon(
                "执行 codesign 校验失败",
                "Failed to run codesign verification",
                e,
            )
        })?;
    if !cs.status.success() {
        let stderr = String::from_utf8_lossy(&cs.stderr).trim().to_string();
        return Err(crate::i18n_err::err_colon(
            "新版代码签名完整性校验失败",
            "New code signature integrity check failed",
            stderr,
        ));
    }
    Ok(())
}

struct TempDirGuard(PathBuf);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn check_release_file(path: &Path, limit: u64) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!("读取 {} 失败：{e}", path.display()),
        crate::i18n::Locale::En => format!("Failed to read {}: {e}", path.display()),
    })?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > limit {
        return Err(crate::i18n_err::err_cn_colon(
            "发布文件类型或大小异常",
            "Invalid release file type or size",
            path.display(),
        ));
    }
    Ok(())
}

/// 用客户端的公钥和安装校验逻辑核验最终制品，不需要签名私钥。
pub fn verify_release_artifacts(zip: &Path, version: &str) -> Result<String, String> {
    let sha = zip.with_extension("zip.sha256");
    let sig = zip.with_extension("zip.sig");
    check_release_file(zip, MAX_ZIP_BYTES)?;
    check_release_file(&sha, MAX_SIG_FILE_BYTES)?;
    check_release_file(&sig, MAX_SIG_FILE_BYTES)?;
    let manifest = fs::read_to_string(sha).map_err(|e| {
        crate::i18n_err::err_cn_colon("读取摘要失败", "Failed to read checksum file", e)
    })?;
    let digest = parse_sha256_file_content(&manifest).ok_or_else(|| {
        crate::i18n::pick("发布包摘要格式错误", "Invalid release checksum format")
    })?;
    let name = zip
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(|| crate::i18n::pick("发布包文件名无效", "Invalid release archive filename"))?;
    if manifest.trim_end() != format!("{digest}  {name}") {
        return Err(crate::i18n::pick(
            "摘要文件与发布包文件名不一致",
            "Checksum manifest filename does not match archive name",
        )
        .into());
    }
    let signature = fs::read_to_string(sig).map_err(|e| {
        crate::i18n_err::err_cn_colon("读取签名失败", "Failed to read signature file", e)
    })?;
    verify_sha256_hex(zip, &digest)?;
    verify_ed25519_file(zip, APPCYCLE_RELEASE_PUBKEY_B64, signature.trim())?;
    let tmp = TempDirGuard(create_secure_temp_dir("appcycle-release-check")?);
    extract_zip_with_size_limit(zip, &tmp.0)?;
    verify_bundle_id_and_signature(&tmp.0.join("AppCycle.app"), version)?;
    Ok(digest)
}

/// 下载、双密码学硬校验（SHA-256 + Ed25519 离线公钥）、安全解压并原子替换当前 `AppCycle.app`。
/// 返回替换完成后的目标 `.app` 路径，调用方随后可拉起重启并退出当前进程。
pub fn perform_self_update_with_progress<F>(
    release: &SelfUpdateRelease,
    current_version: &str,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(f32, &str) + Send,
{
    let target_app = current_updatable_app_bundle().ok_or_else(|| {
        crate::i18n::pick(
            "当前未从 /Applications/AppCycle.app 运行，无法原地替换，请前往 GitHub 下载更新",
            "AppCycle is not running from /Applications/AppCycle.app; cannot replace in place. Download the update from GitHub",
        )
        .to_string()
    })?;
    let sha_url = release.sha256_url.as_deref().ok_or_else(|| {
        crate::i18n::pick(
            "该 Release 缺少 .sha256 校验文件，已中止自动更新",
            "Release is missing .sha256 checksum file; auto-update aborted",
        )
        .to_string()
    })?;
    let sig_url = release.sig_url.as_deref().ok_or_else(|| {
        crate::i18n::pick(
            "该 Release 缺少 Ed25519 .sig 离线签名文件，已中止自动更新",
            "Release is missing Ed25519 .sig signature file; auto-update aborted",
        )
        .to_string()
    })?;

    if !is_newer_version(&release.version, current_version) {
        return Err(crate::i18n::pick(
            "远端版本不高于当前运行版本，拒绝更新",
            "Remote version is not newer than current version; update rejected",
        )
        .into());
    }

    let tmp_dir = create_secure_temp_dir("appcycle-self-update")?;
    let _guard = TempDirGuard(tmp_dir.clone());

    on_progress(
        0.05,
        crate::i18n::pick(
            "正在获取 SHA-256 与 Ed25519 签名文件…",
            "Fetching SHA-256 checksum and Ed25519 signature…",
        ),
    );
    let sha_raw = fetch_small_https_text(
        sha_url,
        crate::i18n::pick("SHA-256 校验文件", "SHA-256 checksum file"),
    )?;
    let expected_sha256 = parse_sha256_file_content(&sha_raw).ok_or_else(|| {
        crate::i18n::pick(
            "SHA-256 校验文件格式无效",
            "Invalid SHA-256 checksum file format",
        )
        .to_string()
    })?;
    let sig_b64 = fetch_small_https_text(
        sig_url,
        crate::i18n::pick("Ed25519 签名文件", "Ed25519 signature file"),
    )?;
    if sig_b64.is_empty() {
        return Err(crate::i18n::pick(
            "Ed25519 签名文件内容为空",
            "Ed25519 signature file is empty",
        )
        .into());
    }

    let zip_path = tmp_dir.join("update.zip");
    download_https_zip_with_progress(&release.zip_url, &zip_path, &mut on_progress)?;

    on_progress(
        0.74,
        crate::i18n::pick(
            "正在校验 SHA-256 与 Ed25519 离线公钥签名…",
            "Verifying SHA-256 checksum and Ed25519 signature…",
        ),
    );
    verify_sha256_hex(&zip_path, &expected_sha256)?;
    verify_ed25519_file(&zip_path, APPCYCLE_RELEASE_PUBKEY_B64, &sig_b64)?;

    on_progress(
        0.82,
        crate::i18n::pick(
            "签名验证通过，正在安全解压更新包…",
            "Signature verified; extracting update archive…",
        ),
    );
    let extract_dir = tmp_dir.join("extracted");
    fs::create_dir_all(&extract_dir).map_err(|e| {
        crate::i18n_err::err_colon(
            "创建解压目录失败",
            "Failed to create extraction directory",
            e,
        )
    })?;
    extract_zip_with_size_limit(&zip_path, &extract_dir)?;

    let new_app = extract_dir.join("AppCycle.app");
    on_progress(
        0.88,
        crate::i18n::pick(
            "正在核验新版 Bundle ID、版本号与代码签名…",
            "Verifying new Bundle ID, version, and code signature…",
        ),
    );
    verify_bundle_id_and_signature(&new_app, &release.version)?;

    on_progress(
        0.93,
        crate::i18n::pick("正在原子替换应用…", "Atomically replacing app bundle…"),
    );
    let staged = unique_sibling_path(&target_app, "self_upd_staged")?;

    let copy_status = Command::new("/usr/bin/ditto")
        .arg(&new_app)
        .arg(&staged)
        .status()
        .map_err(|e| {
            crate::i18n_err::err_colon("复制新版应用失败", "Failed to copy new app bundle", e)
        })?;
    if !copy_status.success() {
        let _ = fs::remove_dir_all(&staged);
        return Err(crate::i18n::pick(
            "复制到 /Applications 失败（可能缺少写入权限）",
            "Failed to copy to /Applications (write permission may be missing)",
        )
        .into());
    }

    if let Err(err) = verify_bundle_id_and_signature(&staged, &release.version) {
        let _ = fs::remove_dir_all(&staged);
        return Err(err);
    }

    install_staged(&staged, &target_app, PreviousApp::Remove)?;

    on_progress(
        1.0,
        crate::i18n::pick(
            "更新完成，准备重启 AppCycle…",
            "Update complete; restarting AppCycle…",
        ),
    );
    Ok(target_app)
}

/// 异步拉起独立轻量重启命令，待当前旧进程退出后自动打开更新后的 `AppCycle.app`。
pub fn spawn_relaunch_helper(app_path: &Path) -> Result<(), String> {
    Command::new("/bin/sh")
        .args(["-c", "sleep 0.6; /usr/bin/open -n -- \"$1\"", "--"])
        .arg(app_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            crate::i18n_err::err_colon(
                "启动重启辅助进程失败",
                "Failed to launch relaunch helper",
                e,
            )
        })?;
    Ok(())
}
