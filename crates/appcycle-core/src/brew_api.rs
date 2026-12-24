use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use crate::fs_utils::home_dir;
use crate::models::{AppEntry, AppSource, UpdateItem, UpdateSource};

const CASK_API_URL: &str = "https://formulae.brew.sh/api/cask.json";
const CACHE_TTL_SECS: u64 = 6 * 3600;

/// 用于「发现软件」页面展示与搜索的轻量 Homebrew Cask 条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaskCatalogItem {
    pub token: String,
    pub name: String,
    pub desc: String,
    pub version: String,
    pub homepage: Option<String>,
    pub url: Option<String>,
    pub sha256: Option<String>,
    pub installed: bool,
    pub deprecated: bool,
}

#[derive(Debug, Deserialize)]
struct CaskRecord {
    token: String,
    #[serde(default)]
    name: Vec<String>,
    #[serde(default)]
    desc: Option<String>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    version: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    artifacts: Vec<serde_json::Value>,
}

/// 判断 JSON 数组文本是否至少首尾完整，防止截断的残缺缓存被误判为有效数据。
pub fn is_complete_json_array(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.len() > 1000 && trimmed.starts_with('[') && trimmed.ends_with(']')
}

/// 带 6 小时 TTL、`--compressed` 加速、临时文件原子写入及完整性校验的 JSON 数组缓存加载器。
pub(crate) fn load_or_fetch_cached_json_array_with_refresh(
    url: &str,
    filename: &str,
    force_refresh: bool,
) -> Option<String> {
    let path = home_dir()?
        .join("Library/Caches/com.appcycle.desktop")
        .join(filename);
    let existing = std::fs::read_to_string(&path)
        .ok()
        .filter(|raw| is_complete_json_array(raw));

    if crate::settings::offline_checks() {
        return existing;
    }
    if !force_refresh
        && let Some(raw) = &existing
        && let Ok(meta) = path.metadata()
        && let Ok(modified) = meta.modified()
        && SystemTime::now()
            .duration_since(modified)
            .unwrap_or(Duration::MAX)
            < Duration::from_secs(CACHE_TTL_SECS)
    {
        return Some(raw.clone());
    }

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp_path = path.with_extension("json.tmp");
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            "134217728",
            "--compressed",
            "--max-time",
            "45",
            "-o",
        ])
        .arg(&tmp_path)
        .arg(url)
        .output();

    if let Ok(out) = out
        && out.status.success()
        && let Ok(raw) = std::fs::read_to_string(&tmp_path)
        && is_complete_json_array(&raw)
    {
        let _ = std::fs::rename(&tmp_path, &path);
        return Some(raw);
    }
    let _ = std::fs::remove_file(&tmp_path);
    existing
}

pub(crate) fn load_or_fetch_cached_json_array(url: &str, filename: &str) -> Option<String> {
    load_or_fetch_cached_json_array_with_refresh(url, filename, false)
}

/// 并发强制刷新 Homebrew Cask 与 Formula 本地缓存，返回 `(cask_count, formula_count)`。
pub fn refresh_brew_catalog_caches() -> Result<(usize, usize), String> {
    if crate::settings::offline_checks() {
        return Err("离线模式已开启".into());
    }
    let cask_handle = std::thread::spawn(|| {
        load_or_fetch_cached_json_array_with_refresh(CASK_API_URL, "brew_casks.json", true)
            .and_then(|raw| serde_json::from_str::<Vec<serde_json::Value>>(&raw).ok())
            .map(|v| v.len())
    });
    let formula_raw = load_or_fetch_cached_json_array_with_refresh(
        "https://formulae.brew.sh/api/formula.json",
        "brew_formulae.json",
        true,
    );
    let formula_count = formula_raw
        .and_then(|raw| serde_json::from_str::<Vec<serde_json::Value>>(&raw).ok())
        .map(|v| v.len());
    let cask_count = cask_handle
        .join()
        .map_err(|_| "刷新 Cask 缓存线程异常".to_string())?;
    match (cask_count, formula_count) {
        (Some(c), Some(f)) => Ok((c, f)),
        _ => Err("刷新 Homebrew 目录缓存失败，请检查网络连接".into()),
    }
}

fn load_or_fetch_casks_json() -> Option<String> {
    load_or_fetch_cached_json_array(CASK_API_URL, "brew_casks.json")
}

/// 标准化 Cask 版本号（例如 `4.7.9,489` -> `4.7.9`，`4.0.1-53be01da` -> `4.0.1`）。
pub fn normalize_cask_version(ver: &str) -> String {
    let base = ver.split(',').next().unwrap_or(ver).trim();
    if let Some((left, right)) = base.split_once('-') {
        // 若 `-` 右侧包含字母（如 git commit hash `53be01da`），丢弃尾缀避免误判版本号
        if right.chars().any(|c| c.is_ascii_alphabetic()) {
            return left.trim().to_string();
        }
    }
    base.to_string()
}

/// 从 Cask `artifacts`（uninstall.quit / zap.trash）中提取关联的真实 Bundle ID（小写）。
pub fn extract_cask_bundle_ids(artifacts: &[serde_json::Value]) -> Vec<String> {
    let mut ids = Vec::new();
    let mut push_id = |raw: &str| {
        let lower = raw.trim().to_lowercase();
        if lower.contains('.')
            && !lower.contains('*')
            && !lower.contains('/')
            && !ids.contains(&lower)
        {
            ids.push(lower);
        }
    };

    for art in artifacts {
        if let Some(arr) = art.get("uninstall").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(q) = item.get("quit") {
                    if let Some(s) = q.as_str() {
                        push_id(s);
                    } else if let Some(list) = q.as_array() {
                        for elem in list {
                            if let Some(s) = elem.as_str() {
                                push_id(s);
                            }
                        }
                    }
                }
            }
        }
        if let Some(arr) = art.get("zap").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(trash) = item.get("trash").and_then(|v| v.as_array()) {
                    for p in trash {
                        let Some(s) = p.as_str() else {
                            continue;
                        };
                        if let Some(rest) = s.strip_prefix("~/Library/Preferences/")
                            && let Some(bid) = rest.strip_suffix(".plist")
                        {
                            push_id(bid);
                        } else if let Some(rest) =
                            s.strip_prefix("~/Library/Saved Application State/")
                            && let Some(bid) = rest.strip_suffix(".savedState")
                        {
                            push_id(bid);
                        } else {
                            for prefix in [
                                "~/Library/Application Support/",
                                "~/Library/Caches/",
                                "~/Library/HTTPStorages/",
                                "~/Library/Containers/",
                                "~/Library/WebKit/",
                            ] {
                                if let Some(rest) = s.strip_prefix(prefix) {
                                    let lower = rest.trim().to_lowercase();
                                    let dot_cnt = lower.bytes().filter(|&b| b == b'.').count();
                                    if dot_cnt >= 2
                                        && !lower.starts_with('.')
                                        && !lower.ends_with('.')
                                        && !lower.contains('/')
                                        && !lower.contains('*')
                                        && !lower.contains(' ')
                                        && !lower.ends_with(".binarycookies")
                                        && !lower.ends_with(".plist")
                                        && !lower.ends_with(".savedstate")
                                    {
                                        push_id(rest);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    ids
}

struct CaskMeta {
    token: String,
    version: String,
    url: Option<String>,
    sha256: Option<String>,
}

/// 利用 Homebrew 官方公开 Cask JSON API（`formulae.brew.sh/api/cask.json`）检测更新。
/// 优先按 `CFBundleIdentifier` 精准匹配，消除如 `Telegram.app` 同名异主（Desktop vs Swift 原生版）误报。
pub fn check_online_cask_updates(apps: &mut [AppEntry], start_id: usize) -> Vec<UpdateItem> {
    let Some(raw) = load_or_fetch_casks_json() else {
        return Vec::new();
    };
    let Ok(records) = serde_json::from_str::<Vec<CaskRecord>>(&raw) else {
        return Vec::new();
    };

    let mut by_bundle_id: HashMap<String, usize> = HashMap::new();
    let mut metas: Vec<CaskMeta> = Vec::new();

    for rec in records {
        let ver = normalize_cask_version(&rec.version);
        if ver.is_empty() || ver.eq_ignore_ascii_case("latest") {
            continue;
        }
        let bundle_ids = extract_cask_bundle_ids(&rec.artifacts);
        let idx = metas.len();
        for bid in &bundle_ids {
            by_bundle_id.entry(bid.clone()).or_insert(idx);
        }
        metas.push(CaskMeta {
            token: rec.token,
            version: ver,
            url: rec.url,
            sha256: rec
                .sha256
                .filter(|s| s != "no_check" && !s.trim().is_empty()),
        });
    }

    let mut updates = Vec::new();
    let mut next_id = start_id;

    for app in apps.iter_mut() {
        if app.new_version.is_some() || app.protected || app.source == AppSource::AppStore {
            continue;
        }
        let app_bid_lower = app.bundle_id.to_lowercase();
        let meta_opt = by_bundle_id
            .get(&app_bid_lower)
            .copied()
            .and_then(|i| metas.get(i));

        let Some(meta) = meta_opt else {
            continue;
        };
        // 排除“大套装附带子组件”的误配（例如 intune-company-portal 附带 Microsoft AutoUpdate.app）
        if app
            .bundle_id
            .eq_ignore_ascii_case("com.microsoft.autoupdate2")
            && meta.token != "microsoft-auto-update"
        {
            continue;
        }
        if crate::sparkle::is_newer_than_app(
            &meta.version,
            &app.version,
            app.build_version.as_deref(),
        ) {
            let is_brew_installed = app.source == AppSource::Homebrew;
            app.new_version = Some(meta.version.clone());
            updates.push(UpdateItem {
                id: next_id,
                app_id: Some(app.id),
                name: app.name.clone(),
                package_name: Some(meta.token.clone()),
                icon_text: app.icon_text.clone(),
                icon_color: app.icon_color,
                from_version: app.version.clone(),
                to_version: meta.version.clone(),
                source: if is_brew_installed {
                    UpdateSource::Homebrew
                } else {
                    UpdateSource::Sparkle
                },
                is_cask: is_brew_installed,
                download_url: meta.url.clone(),
                expected_sha512: None,
                expected_sha256: meta.sha256.clone(),
                expected_ed_signature: None,
                require_integrity_check: false,
                notes: format!("来源：Homebrew Cask API ({})", meta.token),
            });
            next_id += 1;
        }
    }

    updates
}

/// 校验 Cask token 仅含安全字符，防止向 `brew install --cask` 传入异常选项或注入字符。
pub fn is_valid_cask_token(token: &str) -> bool {
    !token.is_empty()
        && !token.starts_with('-')
        && token.len() <= 128
        && token.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.' | b'@')
        })
}

/// 纯函数：从 `cask.json` 原始字符串解析并按关键词打分搜索。
/// 空查询时优先返回精选常见 Mac 应用。
pub fn parse_and_search_casks(
    raw: &str,
    query: &str,
    installed_bundle_ids: &HashSet<String>,
    installed_app_names: &HashSet<String>,
    limit: usize,
) -> Vec<CaskCatalogItem> {
    const FEATURED: &[&str] = &[
        "visual-studio-code",
        "raycast",
        "iterm2",
        "ghostty",
        "zed",
        "orbstack",
        "obsidian",
        "notion",
        "iina",
        "keka",
        "rectangle",
        "stats",
        "maccy",
        "telegram",
        "alt-tab",
        "shottr",
        "betterdisplay",
        "pearcleaner",
    ];

    let Ok(records) = serde_json::from_str::<Vec<CaskRecord>>(raw) else {
        return Vec::new();
    };
    let q = query.trim().to_lowercase();
    let mut scored: Vec<(u8, CaskCatalogItem)> = Vec::new();

    for rec in records {
        if rec.disabled {
            continue;
        }
        let display_name = rec
            .name
            .first()
            .cloned()
            .unwrap_or_else(|| rec.token.clone());
        let desc = rec.desc.unwrap_or_default();
        let token_lower = rec.token.to_lowercase();
        let name_lower = display_name.to_lowercase();
        let desc_lower = desc.to_lowercase();

        let score = if q.is_empty() {
            if let Some(pos) = FEATURED.iter().position(|&f| f == token_lower) {
                (100 - pos as u8).max(1)
            } else {
                continue;
            }
        } else if token_lower == q || name_lower == q {
            100
        } else if token_lower.starts_with(&q) || name_lower.starts_with(&q) {
            80
        } else if token_lower.contains(&q) || name_lower.contains(&q) {
            50
        } else if desc_lower.contains(&q) {
            20
        } else {
            continue;
        };

        let bundle_ids = extract_cask_bundle_ids(&rec.artifacts);
        let installed = bundle_ids.iter().any(|b| installed_bundle_ids.contains(b))
            || installed_app_names.contains(&name_lower)
            || installed_app_names.contains(&token_lower);
        let ver = normalize_cask_version(&rec.version);

        scored.push((
            score,
            CaskCatalogItem {
                token: rec.token,
                name: display_name,
                desc,
                version: if ver.is_empty() { "latest".into() } else { ver },
                homepage: rec.homepage,
                url: rec.url,
                sha256: rec.sha256.filter(|s| s != "no_check" && !s.is_empty()),
                installed,
                deprecated: rec.deprecated,
            },
        ));
    }

    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|(_, item)| item)
        .collect()
}

/// 复用本地 6h 缓存的 `brew_casks.json` 搜索新软件（零额外依赖）。
pub fn search_casks(
    query: &str,
    installed_bundle_ids: &HashSet<String>,
    installed_app_names: &HashSet<String>,
    limit: usize,
) -> Vec<CaskCatalogItem> {
    let Some(raw) = load_or_fetch_casks_json() else {
        return Vec::new();
    };
    parse_and_search_casks(
        &raw,
        query,
        installed_bundle_ids,
        installed_app_names,
        limit,
    )
}

/// 安装 Homebrew Cask 应用：优先调用本地 `brew install --cask`；
/// 若未安装 Homebrew 且存在直链 URL，则在默认浏览器中打开下载链接。
pub fn install_cask_app(token: &str, download_url: Option<&str>) -> Result<String, String> {
    if !is_valid_cask_token(token) {
        return Err(format!("非法的 Cask 标识符：{}", token));
    }
    if let Some(brew) = crate::homebrew::find_brew() {
        let out = Command::new(brew)
            .args(["install", "--cask", "--", token])
            .env("HOMEBREW_NO_AUTO_UPDATE", "1")
            .output()
            .map_err(|e| format!("无法调用 brew install: {}", e))?;
        if out.status.success() {
            return Ok(format!("已通过 Homebrew 安装 {}", token));
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("brew install --cask {} 失败", token)
        } else {
            stderr
        });
    }

    if let Some(url) = download_url {
        crate::update_verify::open_https_url(url)?;
        return Ok(format!(
            "未检测到 Homebrew，已在浏览器打开 {} 下载地址",
            token
        ));
    }

    Err("未检测到 Homebrew，且该条目没有可用直链地址".into())
}
