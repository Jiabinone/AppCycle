use serde::Deserialize;

use crate::models::Arch;
use crate::release_date::parse_release_timestamp;
use crate::vendor_feeds::url_host_matches;

pub(crate) struct ParsedVendorRelease {
    pub version: String,
    pub download_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub published_at: Option<i64>,
    pub chosen_asset_name: Option<String>,
    pub checksum_asset_url: Option<String>,
}

fn is_valid_hex_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 解析豆包 / 豆包工作版官方 `/service/settings/v3/` 公开 JSON 中的 `saman_update_address`。
pub(crate) fn parse_doubao_settings_json(raw: &str, arch: Arch) -> Option<ParsedVendorRelease> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let addr = val
        .get("data")?
        .get("settings")?
        .get("saman_update_address")?;
    let ver = addr
        .get("version")?
        .as_str()?
        .trim()
        .trim_start_matches('v')
        .to_string();
    if ver.is_empty() || !ver.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let keys: &[&str] = match arch {
        Arch::Intel => &["mac_x64_url", "mac_universal_url", "mac_url"],
        Arch::Arm64 | Arch::Universal | Arch::Unknown => &[
            "mac_arm64_url",
            "mac_universal_url",
            "mac_arm_url",
            "mac_url",
        ],
    };
    let dl = keys
        .iter()
        .filter_map(|k| addr.get(*k).and_then(|v| v.as_str()))
        .map(str::trim)
        .find(|u| url_host_matches(u, &[".doubao.com"]))
        .map(str::to_string);
    Some(ParsedVendorRelease {
        version: ver,
        download_url: dl,
        expected_sha256: None,
        published_at: None,
        chosen_asset_name: None,
        checksum_asset_url: None,
    })
}

/// 解析 Loomy 官方 `/api/workspace/desktop/release?platform=mac` 公开 JSON。
pub(crate) fn parse_loomy_release_json(raw: &str) -> Option<ParsedVendorRelease> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    if !val
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return None;
    }
    let data = val.get("data")?;
    let ver = data
        .get("version")?
        .as_str()?
        .trim()
        .trim_start_matches('v')
        .to_string();
    if ver.is_empty() || !ver.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let dl = data
        .get("installerUrl")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|u| url_host_matches(u, &[".xfinfr.com", "loomy.xunfei.cn"]))
        .map(str::to_string);
    let published_at = data
        .get("releaseDate")
        .and_then(|v| v.as_str())
        .and_then(parse_release_timestamp);
    Some(ParsedVendorRelease {
        version: ver,
        download_url: dl,
        expected_sha256: None,
        published_at,
        chosen_asset_name: None,
        checksum_asset_url: None,
    })
}

/// 解析 Cometixy 官方 `latest.json`（含 `version`、`url`、`sha256`、`published`）。
pub(crate) fn parse_cometixy_latest_json(raw: &str) -> Option<ParsedVendorRelease> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let ver = val
        .get("version")?
        .as_str()?
        .trim()
        .trim_start_matches('v')
        .to_string();
    if ver.is_empty() || !ver.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let dl = val
        .get("url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|u| url_host_matches(u, &["dl.cometix.dev", ".cometix.dev"]))
        .map(str::to_string);
    let sha256 = val
        .get("sha256")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| is_valid_hex_sha256(s))
        .map(str::to_string);
    let published_at = val
        .get("published")
        .and_then(|v| v.as_str())
        .and_then(parse_release_timestamp);
    Some(ParsedVendorRelease {
        version: ver,
        download_url: dl,
        expected_sha256: sha256,
        published_at,
        chosen_asset_name: None,
        checksum_asset_url: None,
    })
}

#[derive(Deserialize)]
struct GithubLatestRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

#[derive(Deserialize)]
struct GithubReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn is_non_macos_asset(low: &str) -> bool {
    [
        "windows", "win32", "win64", "-win-", "_win_", "linux", "ubuntu", "debian", "fedora",
        "appimage", ".exe", ".msi", ".apk", ".deb", ".rpm",
    ]
    .iter()
    .any(|k| low.contains(k))
}

/// 通用解析 GitHub Latest Release（支持多平台显式 `macos`/`darwin` 资产及纯 macOS 仓库单包资产），提取版本、下载直链与 `published_at`。
pub(crate) fn parse_github_release_for_mac(json: &str, arch: Arch) -> Option<ParsedVendorRelease> {
    let rel: GithubLatestRelease = serde_json::from_str(json).ok()?;
    if rel.prerelease {
        return None;
    }
    let ver = rel.tag_name.trim().trim_start_matches('v').to_string();
    if ver.is_empty() || !ver.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let published_at = rel
        .published_at
        .as_deref()
        .and_then(parse_release_timestamp);
    let prefer_arm = !matches!(arch, Arch::Intel);

    let mut chosen: Option<(String, String)> = None;
    // 1. 优先匹配显式包含 macos / osx / darwin 标识的资产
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
        let is_intel_asset = low.contains("x64") || low.contains("x86_64") || low.contains("intel");
        let arch_ok = if !is_arm_asset && !is_intel_asset {
            true // universal
        } else if prefer_arm {
            is_arm_asset
        } else {
            is_intel_asset || !is_arm_asset
        };
        if arch_ok {
            chosen = Some((asset.name.clone(), asset.browser_download_url.clone()));
            if low.ends_with(".dmg") {
                break;
            }
        }
    }

    // 2. 若仓库是纯 macOS 应用（资产未带 macos/darwin 字样，如 WonderBox-1.2.6.zip），回退筛选排除其他平台的 .dmg/.zip
    if chosen.is_none() {
        for asset in &rel.assets {
            let low = asset.name.to_ascii_lowercase();
            if !(low.ends_with(".dmg") || low.ends_with(".zip")) || is_non_macos_asset(&low) {
                continue;
            }
            if !url_host_matches(&asset.browser_download_url, &["github.com"]) {
                continue;
            }
            chosen = Some((asset.name.clone(), asset.browser_download_url.clone()));
            if low.ends_with(".dmg") {
                break;
            }
        }
    }

    let (chosen_name, chosen_url) = match chosen {
        Some((n, u)) => (Some(n), Some(u)),
        None => (None, None),
    };
    let checksum_asset_url = chosen_name.as_deref().and_then(|cname| {
        let sidecar = format!("{}.sha256", cname).to_ascii_lowercase();
        rel.assets.iter().find_map(|a| {
            let low = a.name.to_ascii_lowercase();
            let is_sum = matches!(
                low.as_str(),
                "sha256sums" | "sha256sums.txt" | "checksums.txt" | "sha256.txt"
            ) || low == sidecar;
            (is_sum && url_host_matches(&a.browser_download_url, &["github.com"]))
                .then(|| a.browser_download_url.clone())
        })
    });

    Some(ParsedVendorRelease {
        version: ver,
        download_url: chosen_url,
        expected_sha256: None,
        published_at,
        chosen_asset_name: chosen_name,
        checksum_asset_url,
    })
}

/// 解析官方 `SHA256SUMS` / `checksums.txt` 文本，提取目标资产对应的 64 位小写 hex SHA-256。
pub(crate) fn parse_sha256sums_for_asset(sums_txt: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim();
    if target.is_empty() {
        return None;
    }
    for line in sums_txt.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        if !is_valid_hex_sha256(hash) {
            continue;
        }
        let rest = parts.collect::<Vec<_>>().join(" ");
        let fname_raw = rest.trim().trim_start_matches('*').trim_start_matches("./");
        let base = fname_raw.rsplit('/').next().unwrap_or(fname_raw);
        if base == target || base.eq_ignore_ascii_case(target) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// 对既无 Apple 开发者 Team ID、又无官方强摘要（SHA-256/SHA-512）的 Sparkle/直链更新项，
/// 标记为仅浏览器手动下载，避免 UI 展示必败的“一键更新”按钮。
pub(crate) fn mark_manual_download_only_updates(
    apps: &[crate::models::AppEntry],
    updates: &mut [crate::models::UpdateItem],
) {
    for item in updates.iter_mut() {
        if item.source != crate::models::UpdateSource::Sparkle
            || item.expected_sha256.is_some()
            || item.expected_sha512.is_some()
        {
            continue;
        }
        let Some(aid) = item.app_id else {
            continue;
        };
        let Some(app) = apps.iter().find(|a| a.id == aid) else {
            continue;
        };
        if crate::update_verify::extract_team_id(std::path::Path::new(&app.path)).is_none() {
            item.manual_download_only = true;
        }
    }
}

/// 未公证开源应用替换策略：默认拒绝；仅在旧版/新版均无 Team ID 且安装包已通过官方强摘要校验时允许二次确认。
pub enum UnnotarizedPolicy<'a> {
    Deny,
    ConfirmOnce(&'a dyn Fn(&str, &str) -> bool),
}

pub fn verify_app_for_replacement(
    old_app: &std::path::Path,
    new_app: &std::path::Path,
    spec: &crate::update_verify::UpdateVerifySpec,
    app_name: &str,
    new_version: &str,
    policy: UnnotarizedPolicy<'_>,
) -> Result<bool, String> {
    use crate::update_verify::{
        extract_team_id, read_sparkle_public_ed_key, verify_app_signature_and_notarization,
        verify_codesign_integrity_only, verify_team_id_match,
    };
    verify_codesign_integrity_only(new_app)?;
    match verify_app_signature_and_notarization(new_app)
        .and_then(|()| verify_team_id_match(old_app, new_app))
    {
        Ok(()) => Ok(false),
        Err(strict_err) => {
            let has_strong_digest =
                spec.expected_sha256.is_some() || spec.expected_sha512.is_some();
            if let UnnotarizedPolicy::ConfirmOnce(confirm) = policy
                && has_strong_digest
                && extract_team_id(old_app).is_none()
                && extract_team_id(new_app).is_none()
                && read_sparkle_public_ed_key(old_app).is_none()
            {
                if confirm(app_name, new_version) {
                    return Ok(true);
                }
                return Err(crate::i18n_err::v_msg(
                    "已取消替换未公证开源应用",
                    "Cancelled replacing unnotarized open-source app",
                ));
            }
            Err(strict_err)
        }
    }
}

pub fn verify_staged_after_policy(
    old_app: &std::path::Path,
    staged_app: &std::path::Path,
    allow_unnotarized: bool,
) -> Result<(), String> {
    use crate::update_verify::{
        extract_team_id, verify_app_signature_and_notarization, verify_codesign_integrity_only,
        verify_team_id_match,
    };
    if allow_unnotarized {
        verify_codesign_integrity_only(staged_app)?;
        if extract_team_id(staged_app).is_some() {
            return Err(crate::i18n_err::verify_old_team_missing("unexpected"));
        }
        Ok(())
    } else {
        verify_app_signature_and_notarization(staged_app)
            .and_then(|()| verify_team_id_match(old_app, staged_app))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_doubao_loomy_cometixy_and_github_releases() {
        let doubao = r#"{
            "data": {
                "settings": {
                    "saman_update_address": {
                        "version": "2.43.7",
                        "mac_arm64_url": "https://lf-flow-web-cdn.doubao.com/obj/flow-doubao/doubao_pc/2.43.7/DoubaoWork_Arm64_2.43.7.dmg",
                        "mac_x64_url": "https://lf-flow-web-cdn.doubao.com/obj/flow-doubao/doubao_pc/2.43.7/DoubaoWork_X64_2.43.7.dmg"
                    }
                }
            }
        }"#;
        let d_arm = parse_doubao_settings_json(doubao, Arch::Arm64).expect("doubao arm");
        assert_eq!(d_arm.version, "2.43.7");
        assert!(
            d_arm
                .download_url
                .as_deref()
                .expect("url")
                .ends_with("DoubaoWork_Arm64_2.43.7.dmg")
        );

        let loomy = r#"{
            "success": true,
            "data": {
                "version": "2.0.3",
                "releaseDate": "2026-12-30",
                "installerUrl": "https://static-res.xfinfr.com/loomy/mac/Loomy-2.0.3-arm64.dmg"
            }
        }"#;
        let l = parse_loomy_release_json(loomy).expect("loomy");
        assert_eq!(l.version, "2.0.3");
        assert!(l.download_url.is_some());
        assert!(l.published_at.is_some());

        let comet = r#"{
            "version": "1.2.0",
            "url": "https://dl.cometix.dev/cometixy/Cometixy-1.2.0.zip",
            "sha256": "24361aed5838ad92f6ab040aa8338babdc5d2be50d3b4402d510a8dbba9a4b29",
            "published": "2026-12-25"
        }"#;
        let c = parse_cometixy_latest_json(comet).expect("cometixy");
        assert_eq!(c.version, "1.2.0");
        assert!(c.expected_sha256.is_some());
        assert!(c.published_at.is_some());

        let lindo = r#"{
            "tag_name": "v1.2.6",
            "prerelease": false,
            "published_at": "2026-12-31T04:31:09Z",
            "assets": [
                {"name": "Lindo-1.2.6-macos-arm64.dmg", "browser_download_url": "https://github.com/lucaslus/LinDo/releases/download/v1.2.6/Lindo-1.2.6-macos-arm64.dmg"},
                {"name": "Lindo-1.2.6-macos-x64.dmg", "browser_download_url": "https://github.com/lucaslus/LinDo/releases/download/v1.2.6/Lindo-1.2.6-macos-x64.dmg"}
            ]
        }"#;
        let gl = parse_github_release_for_mac(lindo, Arch::Arm64).expect("lindo");
        assert_eq!(gl.version, "1.2.6");
        assert!(
            gl.download_url
                .as_deref()
                .expect("lindo url")
                .contains("arm64.dmg")
        );
        assert!(gl.published_at.is_some());

        let wonderbox = r#"{
            "tag_name": "v1.2.6",
            "prerelease": false,
            "published_at": "2026-12-24T07:15:06Z",
            "assets": [
                {"name": "SHA256SUMS", "browser_download_url": "https://github.com/jasonwong1991/WonderBox/releases/download/v1.2.6/SHA256SUMS"},
                {"name": "WonderBox-1.2.6.zip", "browser_download_url": "https://github.com/jasonwong1991/WonderBox/releases/download/v1.2.6/WonderBox-1.2.6.zip"}
            ]
        }"#;
        let wb = parse_github_release_for_mac(wonderbox, Arch::Arm64).expect("wonderbox");
        assert_eq!(wb.version, "1.2.6");
        assert!(
            wb.download_url
                .as_deref()
                .expect("wb url")
                .ends_with("WonderBox-1.2.6.zip")
        );
        assert!(wb.published_at.is_some());
        assert_eq!(
            wb.checksum_asset_url.as_deref(),
            Some("https://github.com/jasonwong1991/WonderBox/releases/download/v1.2.6/SHA256SUMS")
        );

        let sums = "\
a991ba0155414ab97714d58c4a387dcf0f990a94eb3b25a3d7dc4988c26e7966  Lindo-1.2.6-macos-arm64.dmg
6b764d1505fc15b9294fe89ed935016bb5804e80a43153a5e405cca0a581af99  *./WonderBox-1.2.6.zip
";
        assert_eq!(
            parse_sha256sums_for_asset(sums, "Lindo-1.2.6-macos-arm64.dmg").as_deref(),
            Some("a991ba0155414ab97714d58c4a387dcf0f990a94eb3b25a3d7dc4988c26e7966")
        );
        assert_eq!(
            parse_sha256sums_for_asset(sums, "WonderBox-1.2.6.zip").as_deref(),
            Some("6b764d1505fc15b9294fe89ed935016bb5804e80a43153a5e405cca0a581af99")
        );
        assert!(parse_sha256sums_for_asset(sums, "other.dmg").is_none());
    }
}
