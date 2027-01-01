use std::process::Command;

use serde::{Deserialize, Serialize};

use super::CustomSourceEntry;
use crate::i18n::pick;
use crate::plist_safe::sanitize_terminal_text;
use crate::settings::offline_checks;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubReleasePrefill {
    pub name: String,
    pub desc: String,
    pub version: String,
    pub download_url: String,
    pub asset_name: Option<String>,
    pub total_assets: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomSourceHealth {
    Healthy { status: u16 },
    Broken { status: Option<u16>, reason: String },
    CaskOnly,
    InvalidUrl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomSourceHealthResult {
    pub index: usize,
    pub name: String,
    pub url: Option<String>,
    pub health: CustomSourceHealth,
}

#[derive(Debug, Deserialize)]
struct RawGitHubRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct RawGitHubRepo {
    #[serde(default)]
    description: Option<String>,
}

fn is_valid_github_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.starts_with('.')
        && !s.starts_with('-')
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// 解析用户输入的 GitHub 仓库标识（支持 `owner/repo`、`github.com/owner/repo`、
/// `https://github.com/owner/repo` 与 `.../releases/...`），并严格防止路径穿越与注入。
pub fn parse_github_repo_input(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    let (has_github_host, rest) = if let Some(after_scheme) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    {
        let offset = trimmed.len() - after_scheme.len();
        let orig_after = &trimmed[offset..];
        let after_host = if after_scheme.starts_with("github.com/") {
            &orig_after["github.com/".len()..]
        } else if after_scheme.starts_with("www.github.com/") {
            &orig_after["www.github.com/".len()..]
        } else {
            return None;
        };
        (true, after_host)
    } else if trimmed.contains("://") {
        return None;
    } else if lower.starts_with("github.com/") {
        (true, &trimmed["github.com/".len()..])
    } else if lower.starts_with("www.github.com/") {
        (true, &trimmed["www.github.com/".len()..])
    } else {
        (false, trimmed)
    };

    let clean_path = rest
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    let mut parts = clean_path.split('/');
    let owner = parts.next()?;
    let raw_repo = parts.next()?;

    if !has_github_host && parts.next().is_some() {
        return None;
    }

    let repo = raw_repo.strip_suffix(".git").unwrap_or(raw_repo);
    if !is_valid_github_segment(owner) || !is_valid_github_segment(repo) {
        return None;
    }

    Some((owner.to_string(), repo.to_string()))
}

fn is_excluded_asset_name(lower: &str) -> bool {
    const EXCLUDED_SUFFIXES: &str = ".sha256,.sha512,.sha1,.md5,.sig,.asc,.blockmap,.minisig,.sbom,.exe,.msi,.msix,.appx,.appimage,.deb,.rpm,.snap,.flatpak,.apk,.ipa";
    let stem = [".tar.gz", ".tgz", ".zip", ".dmg", ".pkg"]
        .into_iter()
        .find_map(|ext| lower.strip_suffix(ext))
        .unwrap_or(lower);
    if EXCLUDED_SUFFIXES.split(',').any(|suf| stem.ends_with(suf)) {
        return true;
    }
    // win 必须出现在独立平台标记中，否则 Darwin 和 Darwin64 也会被排除。
    if lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|s| {
        matches!(
            s,
            "win" | "winx64" | "winx86" | "winarm64" | "win10" | "win11" | "ios" | "tvos"
        ) || s.starts_with("win32")
            || s.starts_with("win64")
    }) {
        return true;
    }
    const EXCLUDED_KEYWORDS: &str = ".sha256.,.sha512.,.sig.,.asc.,.blockmap.,linux,ubuntu,debian,fedora,freebsd,openbsd,netbsd,windows,android";
    EXCLUDED_KEYWORDS.split(',').any(|kw| lower.contains(kw))
}

fn macos_extension_score(lower: &str) -> Option<u8> {
    if lower.ends_with(".dmg") {
        Some(4)
    } else if lower.ends_with(".pkg") {
        Some(3)
    } else if lower.ends_with(".zip") {
        Some(2)
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Some(1)
    } else {
        None
    }
}

fn has_macos_marker(lower: &str) -> bool {
    lower.contains("darwin")
        || lower.contains("macos")
        || lower.contains("osx")
        || lower.contains("-mac")
        || lower.contains("_mac")
        || lower.contains(".mac")
        || lower.starts_with("mac")
}

/// 从 Release 资产列表优选最适配本机架构的 macOS 安装包。
pub fn select_best_macos_asset(
    assets: &[GitHubReleaseAsset],
    host_is_arm64: bool,
) -> Option<&GitHubReleaseAsset> {
    let mut best = None;
    let mut best_rank = (0, 0, 0);

    for asset in assets {
        if validate_https_probe_url(&asset.browser_download_url).is_err() {
            continue;
        }
        let lower = asset.name.trim().to_ascii_lowercase();
        if lower.is_empty() || is_excluded_asset_name(&lower) {
            continue;
        }
        let Some(ext_score) = macos_extension_score(&lower) else {
            continue;
        };

        let is_arm64 = lower.contains("arm64")
            || lower.contains("aarch64")
            || lower.contains("apple-silicon")
            || lower.contains("apple_silicon");
        let is_x64 = lower.contains("x86_64")
            || lower.contains("x86-64")
            || lower.contains("x64")
            || lower.contains("amd64")
            || lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|s| s == "intel");
        let is_universal = (is_arm64 && is_x64)
            || lower.contains("universal")
            || lower.contains("all-arch")
            || lower.split(['.', '_', '-']).any(|s| s == "fat");
        let is_mac = has_macos_marker(&lower);
        if !host_is_arm64 && is_arm64 && !is_universal {
            continue;
        }
        let native = if host_is_arm64 { is_arm64 } else { is_x64 };
        let arch_score = if is_universal {
            3
        } else if native {
            4
        } else if is_x64 {
            0
        } else if is_mac {
            2
        } else {
            1
        };
        let rank = (arch_score, u8::from(is_mac), ext_score);
        if rank > best_rank {
            best_rank = rank;
            best = Some(asset);
        }
    }
    best
}

fn summarize_release_body(body: Option<&str>) -> String {
    let Some(raw) = body else {
        return String::new();
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("---")
            || trimmed.starts_with("<!--")
            || trimmed.starts_with("![")
        {
            continue;
        }
        let cleaned = sanitize_terminal_text(
            trimmed
                .trim_start_matches(['-', '*', '>', ' '])
                .replace(['`', '*'], "")
                .trim(),
        );
        if cleaned.is_empty() {
            continue;
        }
        return truncate_chars(&cleaned, 120);
    }
    String::new()
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{}…", prefix.trim_end())
}

fn normalize_release_version(tag_name: &str, release_name: Option<&str>) -> String {
    let raw = if !tag_name.trim().is_empty() {
        tag_name.trim()
    } else {
        release_name.unwrap_or("").trim()
    };
    let stripped = raw.trim_start_matches(['v', 'V']).trim();
    let clean = sanitize_terminal_text(stripped);
    if clean.is_empty() {
        "latest".to_string()
    } else {
        clean
    }
}

/// 离线纯函数解析 GitHub Release JSON 并构造表单预填数据。
pub fn parse_github_release_json(
    raw: &str,
    owner: &str,
    repo: &str,
    repo_description: Option<&str>,
    host_is_arm64: bool,
) -> Result<GitHubReleasePrefill, String> {
    let rel: RawGitHubRelease = serde_json::from_str(raw).map_err(|_| {
        pick(
            "解析 GitHub Release 返回数据失败",
            "Failed to parse GitHub Release JSON",
        )
        .to_string()
    })?;

    let version = normalize_release_version(&rel.tag_name, rel.name.as_deref());
    let total_assets = rel.assets.len();
    let chosen = select_best_macos_asset(&rel.assets, host_is_arm64);

    let fallback_url = rel
        .html_url
        .as_deref()
        .and_then(|u| validate_https_probe_url(u).ok())
        .unwrap_or_else(|| format!("https://github.com/{}/{}/releases", owner, repo));

    let (download_url, asset_name) = match chosen {
        Some(asset) => (
            asset.browser_download_url.trim().to_owned(),
            Some(sanitize_terminal_text(&asset.name)),
        ),
        None => (fallback_url, None),
    };

    let desc_from_repo = repo_description
        .map(sanitize_terminal_text)
        .map(|s| truncate_chars(s.trim(), 120))
        .filter(|s| !s.is_empty());
    let desc = desc_from_repo.unwrap_or_else(|| summarize_release_body(rel.body.as_deref()));

    Ok(GitHubReleasePrefill {
        name: sanitize_terminal_text(repo),
        desc,
        version,
        download_url,
        asset_name,
        total_assets,
    })
}

fn curl_github_json(url: &str, max_time_secs: &str) -> Result<String, String> {
    let args = [
        "-fsSL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-filesize",
        "8388608",
        "--max-time",
        max_time_secs,
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: AppCycle",
        "--",
        url,
    ];
    let out = Command::new("/usr/bin/curl")
        .args(args)
        .output()
        .map_err(|e| {
            format!(
                "{}: {}",
                pick("执行网络请求失败", "Network request failed"),
                e
            )
        })?;

    if !out.status.success() {
        let stderr = sanitize_terminal_text(String::from_utf8_lossy(&out.stderr).trim());
        let msg = if stderr.is_empty() {
            pick(
                "未找到该仓库的公开发布版本（或网络/API 受限）",
                "No public GitHub release found (or network/API limit reached)",
            )
            .to_string()
        } else {
            truncate_chars(&stderr, 120)
        };
        return Err(msg);
    }

    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 通过系统原生 `/usr/bin/curl` 获取指定 GitHub 仓库最新 Release 并优选 macOS 安装包。
pub fn fetch_github_release_prefill(repo_input: &str) -> Result<GitHubReleasePrefill, String> {
    if offline_checks() {
        return Err(pick(
            "当前处于离线模式，已禁用 GitHub 在线识别",
            "Offline mode is enabled; GitHub auto-fill is disabled",
        )
        .to_string());
    }

    let (owner, repo) = parse_github_repo_input(repo_input).ok_or_else(|| {
        pick(
            "请输入有效的 GitHub 仓库（如 owner/repo 或 https://github.com/owner/repo）",
            "Enter a valid GitHub repo (e.g. owner/repo or https://github.com/owner/repo)",
        )
        .to_string()
    })?;

    let release_url = format!(
        "https://api.github.com/repos/{}/{}/releases/latest",
        owner, repo
    );
    let release_raw = curl_github_json(&release_url, "8")?;

    let repo_url = format!("https://api.github.com/repos/{}/{}", owner, repo);
    let repo_desc = curl_github_json(&repo_url, "4")
        .ok()
        .and_then(|raw| serde_json::from_str::<RawGitHubRepo>(&raw).ok())
        .and_then(|r| r.description);

    let host_is_arm64 = cfg!(target_arch = "aarch64");
    parse_github_release_json(
        &release_raw,
        &owner,
        &repo,
        repo_desc.as_deref(),
        host_is_arm64,
    )
}

/// 严格校验待探活链接必须为安全 HTTPS URL，防止命令参数注入与非加密协议。
pub fn validate_https_probe_url(url: &str) -> Result<String, CustomSourceHealth> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(CustomSourceHealth::InvalidUrl);
    }
    let Some(after) = trimmed.strip_prefix("https://") else {
        return Err(CustomSourceHealth::InvalidUrl);
    };
    let host = after.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err(CustomSourceHealth::InvalidUrl);
    }
    Ok(trimmed.to_string())
}

/// 将 HTTP 状态码映射为清晰的健康状态枚举。
pub fn classify_http_status(status: u16) -> CustomSourceHealth {
    if (200..=299).contains(&status) {
        CustomSourceHealth::Healthy { status }
    } else if status == 0 {
        CustomSourceHealth::Broken {
            status: None,
            reason: pick("连接失败或超时", "Connection failed or timed out").to_string(),
        }
    } else {
        CustomSourceHealth::Broken {
            status: Some(status),
            reason: format!("HTTP {}", status),
        }
    }
}

fn run_curl_probe(url: &str, head_only: bool) -> Result<(u16, String), String> {
    let mut args = vec![
        "-sS",
        "-o",
        "/dev/null",
        "-w",
        "%{http_code}",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        "6",
        "-L",
    ];
    if head_only {
        args.push("-I");
    } else {
        args.extend(["-H", "Range: bytes=0-0"]);
    }
    args.extend(["--", url]);

    let out = Command::new("/usr/bin/curl")
        .args(&args)
        .output()
        .map_err(|e| format!("{}: {}", pick("探测进程启动失败", "Failed to run probe"), e))?;

    let code_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let status = code_str.parse::<u16>().unwrap_or(0);
    let stderr = sanitize_terminal_text(String::from_utf8_lossy(&out.stderr).trim());
    Ok((status, stderr))
}

/// 对单条自定义源下载/主页链接执行轻量存活探测（HEAD 优先，403/405 回退 Range GET）。
pub fn probe_custom_source_url(url: &str) -> CustomSourceHealth {
    let valid_url = match validate_https_probe_url(url) {
        Ok(u) => u,
        Err(err) => return err,
    };

    if offline_checks() {
        return CustomSourceHealth::Broken {
            status: None,
            reason: pick("离线模式已跳过", "Skipped in offline mode").to_string(),
        };
    }

    let (mut status, mut stderr) = match run_curl_probe(&valid_url, true) {
        Ok(res) => res,
        Err(reason) => {
            return CustomSourceHealth::Broken {
                status: None,
                reason,
            };
        }
    };

    if matches!(status, 403 | 405)
        && let Ok((fallback_status, fallback_err)) = run_curl_probe(&valid_url, false)
    {
        status = fallback_status;
        if !fallback_err.is_empty() {
            stderr = fallback_err;
        }
    }

    if status == 0 && !stderr.is_empty() {
        return CustomSourceHealth::Broken {
            status: None,
            reason: truncate_chars(&stderr, 80),
        };
    }

    classify_http_status(status)
}

fn audit_single_entry(index: usize, entry: &CustomSourceEntry) -> CustomSourceHealthResult {
    let url = entry
        .url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let has_cask = entry.cask.as_deref().is_some_and(|c| !c.trim().is_empty());

    let health = match url.as_deref() {
        Some(u) => probe_custom_source_url(u),
        None if has_cask => CustomSourceHealth::CaskOnly,
        None => CustomSourceHealth::InvalidUrl,
    };

    CustomSourceHealthResult {
        index,
        name: entry.name.clone(),
        url,
        health,
    }
}

/// 批量巡检自定义源列表存活状态，保持条目顺序并限流并发执行。
pub fn audit_custom_sources_health(entries: &[CustomSourceEntry]) -> Vec<CustomSourceHealthResult> {
    if entries.len() <= 1 {
        return entries
            .iter()
            .enumerate()
            .map(|(i, e)| audit_single_entry(i, e))
            .collect();
    }

    let mut results = Vec::with_capacity(entries.len());
    for chunk in entries.chunks(4) {
        let base = results.len();
        let batch: Vec<CustomSourceHealthResult> = std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .enumerate()
                .map(|(offset, entry)| s.spawn(move || audit_single_entry(base + offset, entry)))
                .collect();
            handles
                .into_iter()
                .enumerate()
                .map(|(offset, h)| match h.join() {
                    Ok(res) => res,
                    Err(_) => CustomSourceHealthResult {
                        index: base + offset,
                        name: chunk[offset].name.clone(),
                        url: chunk[offset].url.clone(),
                        health: CustomSourceHealth::Broken {
                            status: None,
                            reason: pick("巡检线程异常", "Probe worker failed").to_string(),
                        },
                    },
                })
                .collect()
        });
        results.extend(batch);
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_asset(name: &str) -> GitHubReleaseAsset {
        GitHubReleaseAsset {
            name: name.to_string(),
            browser_download_url: format!("https://github.com/o/r/releases/download/v1/{name}"),
        }
    }

    #[test]
    fn parse_github_repo_input_valid_and_malicious_cases() {
        for (raw, owner, repo) in [
            ("Jiabinone/AppCycle", "Jiabinone", "AppCycle"),
            ("github.com/ghostty-org/ghostty/", "ghostty-org", "ghostty"),
            (
                "https://github.com/zed-industries/zed.git",
                "zed-industries",
                "zed",
            ),
            (
                "https://github.com/owner/my.repo_1/releases/tag/v1.2.3?foo=bar#top",
                "owner",
                "my.repo_1",
            ),
        ] {
            assert_eq!(
                parse_github_repo_input(raw),
                Some((owner.into(), repo.into()))
            );
        }
        let bad_inputs = ",   ,only-owner,a/b/c,../etc/passwd,owner/repo..,owner/.git,-owner/repo,owner/-repo,https://gitlab.com/owner/repo,file:///owner/repo,https://github.com/owner/repo;whoami,https://github.com/owner/repo name";
        for bad in bad_inputs.split(',') {
            assert_eq!(
                parse_github_repo_input(bad),
                None,
                "expected None for {bad:?}"
            );
        }
    }

    #[test]
    fn select_best_macos_asset_prefers_host_arch_and_installer_format() {
        let names = "App-1.0.0-linux-x86_64.AppImage,App-1.0.0-win64.exe,App-1.0.0-darwin-arm64.dmg.sha256,App-1.0.0-darwin-arm64.zip,App-1.0.0-darwin-arm64.dmg,App-1.0.0-darwin-x86_64.dmg,App-1.0.0-darwin-universal.pkg";
        let assets: Vec<_> = names.split(',').map(mk_asset).collect();
        assert_eq!(
            select_best_macos_asset(&assets, true).map(|a| a.name.as_str()),
            Some("App-1.0.0-darwin-arm64.dmg")
        );
        assert_eq!(
            select_best_macos_asset(&assets, false).map(|a| a.name.as_str()),
            Some("App-1.0.0-darwin-x86_64.dmg")
        );
    }

    #[test]
    fn select_best_macos_asset_falls_back_to_universal_and_extension_order() {
        let names =
            "Tool-universal.tar.gz,Tool-universal.zip,Tool-universal.pkg,Tool-universal.dmg";
        let assets: Vec<_> = names.split(',').map(mk_asset).collect();
        assert_eq!(
            select_best_macos_asset(&assets, true).map(|a| a.name.as_str()),
            Some("Tool-universal.dmg")
        );
        assert_eq!(
            select_best_macos_asset(&assets[..3], true).map(|a| a.name.as_str()),
            Some("Tool-universal.pkg")
        );
        assert_eq!(
            select_best_macos_asset(&assets[..2], true).map(|a| a.name.as_str()),
            Some("Tool-universal.zip")
        );
    }

    #[test]
    fn select_best_macos_asset_does_not_exclude_darwin_containing_win() {
        let assets = vec![mk_asset("App-darwin.zip"), mk_asset("App-windows.zip")];
        assert_eq!(
            select_best_macos_asset(&assets, true).map(|a| a.name.as_str()),
            Some("App-darwin.zip")
        );
    }

    #[test]
    fn parse_github_release_json_handles_asset_match_and_fallback() {
        let json_with_asset = r###"{
            "tag_name": "V2.4.0",
            "name": "v2.4.0",
            "body": "## Changes\n- Faster startup and cleaner UI",
            "html_url": "https://github.com/acme/tool/releases/tag/V2.4.0",
            "assets": [
                {"name": "tool-darwin-arm64.dmg", "browser_download_url": "https://github.com/acme/tool/releases/download/V2.4.0/tool-darwin-arm64.dmg"},
                {"name": "tool-linux-amd64.tar.gz", "browser_download_url": "https://github.com/acme/tool/releases/download/V2.4.0/tool-linux-amd64.tar.gz"}
            ]
        }"###;
        let prefill = parse_github_release_json(
            json_with_asset,
            "acme",
            "tool",
            Some("Fast macOS utility"),
            true,
        )
        .expect("parse release");
        assert_eq!(prefill.name, "tool");
        assert_eq!(prefill.version, "2.4.0");
        assert_eq!(prefill.desc, "Fast macOS utility");
        assert_eq!(
            prefill.download_url,
            "https://github.com/acme/tool/releases/download/V2.4.0/tool-darwin-arm64.dmg"
        );
        assert_eq!(prefill.asset_name.as_deref(), Some("tool-darwin-arm64.dmg"));
        assert_eq!(prefill.total_assets, 2);

        let json_no_mac_asset = r###"{
            "tag_name": "v1.0.0",
            "body": "## Release\nInitial release notes",
            "html_url": "https://github.com/acme/tool/releases/tag/v1.0.0",
            "assets": [
                {"name": "tool-linux.deb", "browser_download_url": "https://github.com/acme/tool/releases/download/v1.0.0/tool-linux.deb"}
            ]
        }"###;
        let fallback = parse_github_release_json(json_no_mac_asset, "acme", "tool", None, true)
            .expect("parse fallback");
        assert_eq!(fallback.version, "1.0.0");
        assert_eq!(fallback.desc, "Initial release notes");
        assert_eq!(
            fallback.download_url,
            "https://github.com/acme/tool/releases/tag/v1.0.0"
        );
        assert_eq!(fallback.asset_name, None);
    }

    #[test]
    fn validate_https_probe_url_and_classify_http_status_cases() {
        assert_eq!(
            validate_https_probe_url("  https://example.com/app.dmg "),
            Ok("https://example.com/app.dmg".into())
        );
        let bad_urls = ",http://example.com/app.dmg,-L,https://,https:///path,https://example.com/a b,file:///etc/passwd";
        for bad in bad_urls.split(',') {
            assert_eq!(
                validate_https_probe_url(bad),
                Err(CustomSourceHealth::InvalidUrl),
                "{bad:?}"
            );
        }
        assert_eq!(
            classify_http_status(200),
            CustomSourceHealth::Healthy { status: 200 }
        );
        assert_eq!(
            classify_http_status(206),
            CustomSourceHealth::Healthy { status: 206 }
        );
        assert!(matches!(
            classify_http_status(404),
            CustomSourceHealth::Broken {
                status: Some(404),
                ..
            }
        ));
        assert!(matches!(
            classify_http_status(0),
            CustomSourceHealth::Broken { status: None, .. }
        ));
    }

    #[test]
    fn audit_custom_sources_health_handles_cask_only_and_invalid_urls_offline() {
        let mk = |name: &str, url: Option<&str>, cask: Option<&str>| CustomSourceEntry {
            name: name.into(),
            desc: String::new(),
            version: "1.0".into(),
            url: url.map(str::to_string),
            cask: cask.map(str::to_string),
        };
        let entries = vec![
            mk("Ghostty", None, Some("ghostty")),
            mk(
                "Insecure",
                Some("http://insecure.example.com/app.dmg"),
                None,
            ),
            mk("Empty", None, None),
        ];
        let results = audit_custom_sources_health(&entries);
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].health, CustomSourceHealth::CaskOnly);
        assert_eq!(results[1].health, CustomSourceHealth::InvalidUrl);
        assert_eq!(results[2].health, CustomSourceHealth::InvalidUrl);
    }
}
