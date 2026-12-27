use std::process::Command;

use serde::Deserialize;

use crate::models::{AppEntry, AppSource, Arch, UpdateItem, UpdateSource};
use crate::sparkle::{display_installed_version, is_newer_than_app, is_newer_version};
use crate::update_verify::is_https_url;

/// 支持直连厂商官方公开免鉴权 HTTPS 版本端点的软件类型（仅当本机实际安装对应 Bundle ID 时触发单次请求）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VendorAdapter {
    /// 网易 MuMu 模拟器 Pro (`com.netease.mumu.nemux`)
    NeteaseMuMu,
    /// AdsPower Global 指纹浏览器 (`com.adspower.global`)
    AdsPowerGlobal,
    /// v2rayN macOS 客户端 (`2dust.v2rayN`)
    V2rayN,
    /// JetBrains 独立安装工具 (`com.jetbrains.*`)
    JetBrains(&'static str),
}

struct VendorRelease {
    version: String,
    download_url: Option<String>,
    notes: String,
}

fn match_vendor_adapter(bundle_id: &str) -> Option<VendorAdapter> {
    let bid = bundle_id.trim();
    if bid.eq_ignore_ascii_case("com.netease.mumu.nemux") {
        return Some(VendorAdapter::NeteaseMuMu);
    }
    if bid.eq_ignore_ascii_case("com.adspower.global") {
        return Some(VendorAdapter::AdsPowerGlobal);
    }
    if bid.eq_ignore_ascii_case("2dust.v2rayN") {
        return Some(VendorAdapter::V2rayN);
    }
    let lower = bid.to_ascii_lowercase();
    let jb_code = match lower.as_str() {
        "com.jetbrains.toolbox" => Some("TBA"),
        "com.jetbrains.intellij" => Some("IIU"),
        "com.jetbrains.intellij.ce" => Some("IIC"),
        "com.jetbrains.pycharm" => Some("PCP"),
        "com.jetbrains.pycharm.ce" => Some("PCC"),
        "com.jetbrains.webstorm" => Some("WS"),
        "com.jetbrains.goland" => Some("GO"),
        "com.jetbrains.rustrover" => Some("RR"),
        "com.jetbrains.clion" => Some("CL"),
        "com.jetbrains.datagrip" => Some("DG"),
        "com.jetbrains.phpstorm" => Some("PS"),
        "com.jetbrains.rubymine" => Some("RM"),
        _ => None,
    };
    jb_code.map(VendorAdapter::JetBrains)
}

fn url_host_matches(url: &str, allowed_suffixes: &[&str]) -> bool {
    if !is_https_url(url) {
        return false;
    }
    let Some(after_scheme) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    // 严禁 userinfo (@)、反斜杠 (\) 或空白/控制字符，阻断 `https://trusted:x@evil.com` 与 `https://evil.com\.trusted.com` 绕过
    if authority.is_empty()
        || authority.contains('@')
        || authority.contains('\\')
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let host = match authority.split_once(':') {
        Some((h, port)) => {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            h
        }
        None => authority,
    }
    .to_ascii_lowercase();
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return false;
    }
    allowed_suffixes.iter().any(|suf| {
        if let Some(dot_suf) = suf.strip_prefix('.') {
            host != dot_suf && host.ends_with(suf)
        } else {
            host == *suf || host.ends_with(&format!(".{}", suf))
        }
    })
}

/// 解析网易 MuMu 官方 302 响应头中的版本号与直链（例如 `https://a11.gdl.netease.com/MuMuPlayer_2.0.2_default.dmg?...`）。
pub(crate) fn parse_mumu_redirect_headers(headers: &str) -> Option<(String, String)> {
    for line in headers.lines() {
        let trimmed = line.trim();
        let Some((k, v)) = trimmed.split_once(':') else {
            continue;
        };
        if !k.trim().eq_ignore_ascii_case("location") {
            continue;
        }
        let loc = v.trim();
        if !url_host_matches(loc, &[".netease.com", "mumu.163.com"]) {
            continue;
        }
        let path_part = loc.split('?').next().unwrap_or(loc);
        let file_name = path_part.rsplit('/').next().unwrap_or("");
        for prefix in ["MuMuPlayer_", "MuMuMac_"] {
            if let Some(rest) = file_name.strip_prefix(prefix)
                && let Some(ver) = rest.split(['_', '-']).next()
                && ver.contains('.')
                && ver.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            {
                return Some((ver.to_string(), loc.to_string()));
            }
        }
    }
    None
}

/// 解析 AdsPower 官网下载页中的最高正式版与架构匹配 `.dmg` 直链。
pub(crate) fn parse_adspower_download_html(html: &str, arch: Arch) -> Option<(String, String)> {
    let subdir = match arch {
        Arch::Intel => "https://version-v2.adspower.net/software/darwin-global/",
        Arch::Arm64 | Arch::Universal => {
            "https://version-v2.adspower.net/software/darwin-arm64-global/"
        }
        Arch::Unknown => {
            if cfg!(target_arch = "x86_64") {
                "https://version-v2.adspower.net/software/darwin-global/"
            } else {
                "https://version-v2.adspower.net/software/darwin-arm64-global/"
            }
        }
    };
    let mut best: Option<(String, String)> = None;
    let mut rest = html;
    while let Some(pos) = rest.find(subdir) {
        let start = &rest[pos..];
        let end_idx = start
            .find(['"', '\'', '<', '>', ' ', '\n', '\r'])
            .unwrap_or(start.len());
        let candidate_url = &start[..end_idx];
        rest = &start[end_idx..];

        if !candidate_url.ends_with(".dmg")
            || !url_host_matches(candidate_url, &["version-v2.adspower.net", "adspower.net"])
        {
            continue;
        }
        let after_dir = &candidate_url[subdir.len()..];
        let Some(ver) = after_dir.split('/').next() else {
            continue;
        };
        if !ver.contains('.') || !ver.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            continue;
        }
        let replace = match &best {
            None => true,
            Some((cur_v, _)) => is_newer_version(ver, cur_v),
        };
        if replace {
            best = Some((ver.to_string(), candidate_url.to_string()));
        }
    }
    best
}

#[derive(Deserialize)]
struct GithubLatestRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

#[derive(Deserialize)]
struct GithubReleaseAsset {
    name: String,
    browser_download_url: String,
}

pub(crate) fn parse_v2rayn_github_release(
    json: &str,
    arch: Arch,
) -> Option<(String, Option<String>)> {
    let rel: GithubLatestRelease = serde_json::from_str(json).ok()?;
    if rel.prerelease {
        return None;
    }
    let ver = rel.tag_name.trim().trim_start_matches('v').to_string();
    if ver.is_empty() || !ver.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let prefer_arm = !matches!(arch, Arch::Intel);
    let mut chosen: Option<String> = None;
    for asset in &rel.assets {
        let low = asset.name.to_ascii_lowercase();
        if !(low.contains("macos") || low.contains("osx") || low.contains("darwin")) {
            continue;
        }
        if !(low.ends_with(".dmg") || low.ends_with(".zip")) {
            continue;
        }
        if !url_host_matches(&asset.browser_download_url, &["github.com"]) {
            continue;
        }
        let is_arm_asset = low.contains("arm64") || low.contains("aarch64");
        if prefer_arm == is_arm_asset {
            chosen = Some(asset.browser_download_url.clone());
            if low.ends_with(".dmg") {
                break;
            }
        }
    }
    Some((ver, chosen))
}

fn fetch_vendor_release(adapter: VendorAdapter, arch: Arch) -> Option<VendorRelease> {
    match adapter {
        VendorAdapter::NeteaseMuMu => {
            let out = Command::new("/usr/bin/curl")
                .args([
                    "-fsSI",
                    "--proto",
                    "=https",
                    "--max-time",
                    "4",
                    "--retry",
                    "0",
                    "--",
                    "https://mumu.nie.netease.com/api/dl/mac?channel=gwmac",
                ])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let headers = String::from_utf8_lossy(&out.stdout);
            let (ver, dl) = parse_mumu_redirect_headers(&headers)?;
            Some(VendorRelease {
                version: ver,
                download_url: Some(dl),
                notes: crate::i18n::pick(
                    "来源：网易 MuMu 官方更新源 (mumu.nie.netease.com)",
                    "Source: NetEase MuMu official feed (mumu.nie.netease.com)",
                )
                .into(),
            })
        }
        VendorAdapter::AdsPowerGlobal => {
            let out = Command::new("/usr/bin/curl")
                .args([
                    "-fsSL",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--compressed",
                    "--max-filesize",
                    "2097152",
                    "--max-time",
                    "5",
                    "--retry",
                    "0",
                    "-A",
                    "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)",
                    "--",
                    "https://www.adspower.com/download",
                ])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let html = String::from_utf8_lossy(&out.stdout);
            let (ver, dl) = parse_adspower_download_html(&html, arch)?;
            Some(VendorRelease {
                version: ver,
                download_url: Some(dl),
                notes: crate::i18n::pick(
                    "来源：AdsPower 官方下载源 (version-v2.adspower.net)",
                    "Source: AdsPower official download feed (version-v2.adspower.net)",
                )
                .into(),
            })
        }
        VendorAdapter::V2rayN => {
            let out = Command::new("/usr/bin/curl")
                .args([
                    "-fsSL",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--max-filesize",
                    "1048576",
                    "--max-time",
                    "4",
                    "--retry",
                    "0",
                    "-H",
                    "Accept: application/vnd.github+json",
                    "-A",
                    "AppCycle-Updater",
                    "--",
                    "https://api.github.com/repos/2dust/v2rayN/releases/latest",
                ])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let json = String::from_utf8_lossy(&out.stdout);
            let (ver, dl) = parse_v2rayn_github_release(&json, arch)?;
            Some(VendorRelease {
                version: ver,
                download_url: dl,
                notes: crate::i18n::pick(
                    "来源：GitHub 官方 Release (2dust/v2rayN)",
                    "Source: Official GitHub Release (2dust/v2rayN)",
                )
                .into(),
            })
        }
        VendorAdapter::JetBrains(code) => {
            let url = format!(
                "https://data.services.jetbrains.com/products/releases?code={}&latest=true&type=release",
                code
            );
            let out = Command::new("/usr/bin/curl")
                .args([
                    "-fsSL",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--max-filesize",
                    "1048576",
                    "--max-time",
                    "4",
                    "--retry",
                    "0",
                    "--",
                    &url,
                ])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
            let entry = val.get(code)?.as_array()?.first()?;
            let ver = entry.get("version")?.as_str()?.trim().to_string();
            let dl_key = if matches!(arch, Arch::Intel) {
                "mac"
            } else {
                "macM1"
            };
            let dl = entry
                .get("downloads")
                .and_then(|d| d.get(dl_key).or_else(|| d.get("mac")))
                .and_then(|m| m.get("link"))
                .and_then(|l| l.as_str())
                .filter(|u| url_host_matches(u, &["download.jetbrains.com", "jetbrains.com"]))
                .map(str::to_string);
            Some(VendorRelease {
                version: ver,
                download_url: dl,
                notes: match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => format!("来源：JetBrains 官方发布源 ({})", code),
                    crate::i18n::Locale::En => {
                        format!("Source: JetBrains official release feed ({})", code)
                    }
                },
            })
        }
    }
}

/// 并发检测无标准 Sparkle / 无最新 Homebrew Cask 的常见软件厂商官方公开版本接口（零隐私上传，仅命中本机 Bundle ID 时请求）。
pub fn check_vendor_feed_updates_with_progress<F>(
    apps: &mut [AppEntry],
    start_id: usize,
    on_progress: F,
) -> Vec<UpdateItem>
where
    F: FnMut(usize, usize, &str) + Send,
{
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    if crate::settings::offline_checks() {
        return Vec::new();
    }

    struct VendorCandidate {
        app_idx: usize,
        adapter: VendorAdapter,
        arch: Arch,
        name: String,
        local_ver: String,
        local_build: Option<String>,
        icon_text: String,
        icon_color: u32,
    }

    let candidates: Vec<VendorCandidate> = apps
        .iter()
        .enumerate()
        .filter_map(|(idx, a)| {
            if a.new_version.is_some()
                || a.protected
                || a.source == AppSource::AppStore
                || a.source == AppSource::Homebrew
            {
                return None;
            }
            let adapter = match_vendor_adapter(&a.bundle_id)?;
            Some(VendorCandidate {
                app_idx: idx,
                adapter,
                arch: a.arch,
                name: a.name.clone(),
                local_ver: a.version.clone(),
                local_build: a.build_version.clone(),
                icon_text: a.icon_text.clone(),
                icon_color: a.icon_color,
            })
        })
        .collect();

    let total = candidates.len();
    if total == 0 {
        return Vec::new();
    }

    let next_idx = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let progress_cb = Mutex::new(on_progress);
    let found = Mutex::new(Vec::<(usize, String, String, String, u32, VendorRelease)>::new());
    let workers = total.min(4);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    if i >= total {
                        break;
                    }
                    let cand = &candidates[i];
                    let cur_done = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut cb) = progress_cb.lock() {
                        cb(cur_done, total, &cand.name);
                    }
                    if crate::settings::offline_checks() {
                        break;
                    }
                    let Some(rel) = fetch_vendor_release(cand.adapter, cand.arch) else {
                        continue;
                    };
                    if is_newer_than_app(&rel.version, &cand.local_ver, cand.local_build.as_deref())
                        && let Ok(mut guard) = found.lock()
                    {
                        let from_disp = display_installed_version(
                            &cand.local_ver,
                            cand.local_build.as_deref(),
                            &rel.version,
                        );
                        guard.push((
                            cand.app_idx,
                            cand.name.clone(),
                            from_disp,
                            cand.icon_text.clone(),
                            cand.icon_color,
                            rel,
                        ));
                    }
                }
            });
        }
    });

    let mut updates = Vec::new();
    for (next_id, (app_idx, name, from_ver, icon_text, icon_color, rel)) in
        (start_id..).zip(found.into_inner().unwrap_or_default())
    {
        apps[app_idx].new_version = Some(rel.version.clone());
        updates.push(UpdateItem {
            id: next_id,
            app_id: Some(apps[app_idx].id),
            name,
            package_name: None,
            icon_text,
            icon_color,
            from_version: from_ver,
            to_version: rel.version,
            source: UpdateSource::Sparkle,
            is_cask: false,
            download_url: rel.download_url,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            notes: rel.notes,
        });
    }

    updates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mumu_redirect_location_and_rejects_foreign_host() {
        let hdr = "HTTP/2 302 \r\nlocation: https://a11.gdl.netease.com/MuMuPlayer_2.0.2_default.dmg?n=abc\r\n";
        let (v, u) = parse_mumu_redirect_headers(hdr).expect("mumu parse");
        assert_eq!(v, "2.0.2");
        assert!(u.starts_with("https://a11.gdl.netease.com/MuMuPlayer_2.0.2_default.dmg"));

        let evil =
            "HTTP/2 302 \r\nlocation: https://evil-netease.com/MuMuPlayer_9.9.9_default.dmg\r\n";
        assert!(parse_mumu_redirect_headers(evil).is_none());

        let userinfo_bypass = "HTTP/2 302 \r\nlocation: https://mumu.163.com:foo@evil.com/MuMuPlayer_9.9.9_default.dmg\r\n";
        assert!(parse_mumu_redirect_headers(userinfo_bypass).is_none());

        let backslash_bypass = "HTTP/2 302 \r\nlocation: https://evil.com\\.netease.com/MuMuPlayer_9.9.9_default.dmg\r\n";
        assert!(parse_mumu_redirect_headers(backslash_bypass).is_none());
        assert!(!url_host_matches(
            "https://version-v2.adspower.net:x@evil.com/a.dmg",
            &["version-v2.adspower.net"]
        ));
        assert!(!url_host_matches(
            "https://github.com:x@evil.com/a.dmg",
            &["github.com"]
        ));
        assert!(!url_host_matches(
            "https://download.jetbrains.com:x@evil.com/a.dmg",
            &["download.jetbrains.com"]
        ));
    }

    #[test]
    fn parses_adspower_highest_version_by_arch() {
        let html = r#"
            <a href="https://version-v2.adspower.net/software/darwin-arm64-global/8.11.17/AdsPower-Global-8.11.17-arm64.dmg">old</a>
            <a href="https://version-v2.adspower.net/software/darwin-arm64-global/8.12.17/AdsPower-Global-8.12.17-arm64.dmg">new</a>
            <a href="https://version-v2.adspower.net/software/darwin-global/8.12.17/AdsPower-Global-8.12.17.dmg">intel</a>
        "#;
        let (v_arm, u_arm) = parse_adspower_download_html(html, Arch::Arm64).expect("arm");
        assert_eq!(v_arm, "8.12.17");
        assert!(u_arm.ends_with("AdsPower-Global-8.12.17-arm64.dmg"));

        let (v_x86, u_x86) = parse_adspower_download_html(html, Arch::Intel).expect("intel");
        assert_eq!(v_x86, "8.12.17");
        assert!(u_x86.ends_with("AdsPower-Global-8.12.17.dmg"));
    }
}
