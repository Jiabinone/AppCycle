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

/// 安全读取本地 JSON 数组缓存文件（`O_NOFOLLOW` 拒绝符号链接与 >128 MiB 超大文件）。
pub(crate) fn read_cached_json_safe(path: &std::path::Path) -> Option<String> {
    use std::io::Read as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    #[cfg(target_os = "macos")]
    const O_NOFOLLOW_FLAG: i32 = 0x0100;
    #[cfg(not(target_os = "macos"))]
    const O_NOFOLLOW_FLAG: i32 = 0x20000;

    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > 134_217_728 {
        return None;
    }
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .open(path)
        .ok()?;
    let mut raw = String::new();
    f.take(134_217_729).read_to_string(&mut raw).ok()?;
    (raw.len() <= 134_217_728 && is_complete_json_array(&raw)).then_some(raw)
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
    let existing = read_cached_json_safe(&path);

    if crate::settings::offline_checks() {
        return existing;
    }
    if !force_refresh
        && let Some(raw) = &existing
        && let Ok(meta) = std::fs::symlink_metadata(&path)
        && !meta.file_type().is_symlink()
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
        if std::fs::symlink_metadata(parent).is_ok_and(|m| m.file_type().is_symlink()) {
            return existing;
        }
    }
    let tmp_dir = crate::update_verify::create_secure_temp_dir("appcycle-brewcache").ok()?;
    let tmp_path = tmp_dir.join("payload.json");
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
        .arg("--")
        .arg(url)
        .output();

    if let Ok(out) = out
        && out.status.success()
        && let Some(raw) = read_cached_json_safe(&tmp_path)
        && std::fs::symlink_metadata(&path)
            .ok()
            .is_none_or(|m| !m.file_type().is_symlink())
    {
        let _ = crate::fs_utils::write_file_atomic_nofollow(&path, raw.as_bytes(), 0o644);
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Some(raw);
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
    existing
}

pub(crate) fn load_or_fetch_cached_json_array(url: &str, filename: &str) -> Option<String> {
    load_or_fetch_cached_json_array_with_refresh(url, filename, false)
}

/// 并发强制刷新 Homebrew Cask 与 Formula 本地缓存，返回 `(cask_count, formula_count)`。
pub fn refresh_brew_catalog_caches() -> Result<(usize, usize), String> {
    if crate::settings::offline_checks() {
        return Err(crate::i18n::pick("离线模式已开启", "Offline mode is enabled").into());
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
    let cask_count = cask_handle.join().map_err(|_| {
        crate::i18n::pick("刷新 Cask 缓存线程异常", "Cask cache refresh thread failed").to_string()
    })?;
    match (cask_count, formula_count) {
        (Some(c), Some(f)) => Ok((c, f)),
        _ => Err(crate::i18n::pick(
            "刷新 Homebrew 目录缓存失败，请检查网络连接",
            "Failed to refresh Homebrew catalog cache; check your network connection",
        )
        .into()),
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

/// 清洗沙盒/脚本目录中的 TeamIdentifier 前缀（如 `$(TeamIdentifierPrefix)com.foo.bar` 或 `5A4RE8SF68.com.foo.bar`）。
fn strip_team_id_prefix(raw: &str) -> &str {
    const TEAM_PREFIX_MACRO: &str = "$(teamidentifierprefix)";
    let trimmed = raw.trim();
    let s = if let Some(head) = trimmed.get(..TEAM_PREFIX_MACRO.len())
        && head.eq_ignore_ascii_case(TEAM_PREFIX_MACRO)
    {
        &trimmed[TEAM_PREFIX_MACRO.len()..]
    } else {
        trimmed
    };
    if let Some((first, rest)) = s.split_once('.')
        && first.len() == 10
        && first
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && rest.bytes().filter(|&b| b == b'.').count() >= 2
    {
        return rest;
    }
    s
}

/// 计算 Cask Token 与候选 Bundle ID 的归属亲和度（区分正主包与 `uninstall.quit` 共享伴生进程）。
fn bundle_affinity_score(token: &str, bundle_id_lower: &str, base_weight: u8) -> u8 {
    let mut score = base_weight;
    let tok_base = token.split('@').next().unwrap_or(token);
    let tok_compact: String = tok_base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let is_generic = matches!(
        tok_compact.as_str(),
        "app"
            | "mac"
            | "macos"
            | "osx"
            | "pro"
            | "box"
            | "cli"
            | "gui"
            | "desktop"
            | "helper"
            | "agent"
            | "client"
            | "updater"
    );
    if is_generic {
        return score;
    }
    let bid_compact: String = bundle_id_lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let exact_seg_match = tok_compact.len() >= 3
        && bundle_id_lower.split('.').skip(1).any(|seg| {
            seg.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .eq(tok_compact.chars())
        });
    if exact_seg_match
        || (base_weight >= 20 && tok_compact.len() >= 5 && bid_compact.contains(&tok_compact))
    {
        score = score.saturating_add(60);
    } else if base_weight >= 20
        && let Some(last_seg) = tok_base.rsplit('-').next()
        && last_seg.len() >= 4
        && bundle_id_lower
            .rsplit('.')
            .next()
            .is_some_and(|tail| tail.contains(&last_seg.to_ascii_lowercase()))
    {
        score = score.saturating_add(30);
    }
    score
}

/// 从 Cask `artifacts` 中提取带归属优先级的 `(bundle_id_lower, score)` 列表。
pub(crate) fn extract_cask_bundle_ids_ranked(
    token: &str,
    artifacts: &[serde_json::Value],
) -> Vec<(String, u8)> {
    let mut ranked: Vec<(String, u8)> = Vec::new();
    let mut push_id = |raw: &str, base_weight: u8| {
        let cleaned = strip_team_id_prefix(raw);
        let lower = cleaned.trim().to_lowercase();
        if !lower.contains('.')
            || lower.starts_with('.')
            || lower.ends_with('.')
            || lower.contains('*')
            || lower.contains('/')
            || lower.contains('$')
            || lower.contains(' ')
        {
            return;
        }
        let sc = bundle_affinity_score(token, &lower, base_weight);
        if let Some((_, existing)) = ranked.iter_mut().find(|(id, _)| *id == lower) {
            if sc > *existing {
                *existing = sc;
            }
        } else {
            ranked.push((lower, sc));
        }
    };

    for art in artifacts {
        if let Some(arr) = art.get("uninstall").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(q) = item.get("quit") {
                    // `uninstall.quit` 常包含共享更新器（如 com.microsoft.autoupdate2），给予较低基础分 10
                    if let Some(s) = q.as_str() {
                        push_id(s, 10);
                    } else if let Some(list) = q.as_array() {
                        for elem in list {
                            if let Some(s) = elem.as_str() {
                                push_id(s, 10);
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
                        let s_lower = s.to_ascii_lowercase();
                        if s_lower.starts_with("~/library/preferences/")
                            && s_lower.ends_with(".plist")
                        {
                            let inner =
                                &s["~/library/preferences/".len()..s.len() - ".plist".len()];
                            push_id(inner, 25);
                        } else if s_lower.starts_with("~/library/saved application state/")
                            && s_lower.ends_with(".savedstate")
                        {
                            let inner = &s["~/library/saved application state/".len()
                                ..s.len() - ".savedstate".len()];
                            push_id(inner, 25);
                        } else {
                            for prefix_low in [
                                "~/library/application support/",
                                "~/library/application scripts/",
                                "~/library/caches/",
                                "~/library/httpstorages/",
                                "~/library/containers/",
                                "~/library/group containers/",
                                "~/library/webkit/",
                            ] {
                                if s_lower.starts_with(prefix_low) {
                                    let rest = &s[prefix_low.len()..];
                                    let cleaned = strip_team_id_prefix(rest).trim();
                                    let lower = cleaned.to_lowercase();
                                    let dot_cnt = lower.bytes().filter(|&b| b == b'.').count();
                                    if dot_cnt >= 2
                                        && !lower.ends_with(".binarycookies")
                                        && !lower.ends_with(".plist")
                                        && !lower.ends_with(".savedstate")
                                    {
                                        push_id(cleaned, 22);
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
    ranked
}

/// 从 Cask `artifacts`（uninstall.quit / zap.trash）中提取关联的真实 Bundle ID（小写）。
pub fn extract_cask_bundle_ids(artifacts: &[serde_json::Value]) -> Vec<String> {
    extract_cask_bundle_ids_ranked("", artifacts)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

/// 仅从本地已有 `brew_casks.json` 缓存构建 `token -> 首选主 Bundle ID 列表` 映射（零网络阻塞），供 `brew outdated` 关联本地应用。
pub(crate) fn cached_token_bundle_map() -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    let Some(path) = home_dir().map(|h| {
        h.join("Library/Caches/com.appcycle.desktop")
            .join("brew_casks.json")
    }) else {
        return map;
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return map;
    };
    if !is_complete_json_array(&raw) {
        return map;
    }
    let Ok(records) = serde_json::from_str::<Vec<CaskRecord>>(&raw) else {
        return map;
    };
    for rec in records {
        let mut ranked = extract_cask_bundle_ids_ranked(&rec.token, &rec.artifacts);
        // 剔除无亲和度加成的纯 `uninstall.quit` 共享伴生进程（10 分），防止如 `microsoft-excel` 误将 `com.microsoft.autoupdate2` 纳入主包映射
        ranked.retain(|(_, score)| *score >= 20);
        ranked.sort_by_key(|a| std::cmp::Reverse(a.1));
        let ids: Vec<String> = ranked.into_iter().map(|(id, _)| id).collect();
        if !ids.is_empty() {
            map.insert(rec.token.to_ascii_lowercase(), ids);
        }
    }
    map
}

struct CaskMeta {
    token: String,
    raw_version: String,
    version: String,
    url: Option<String>,
    sha256: Option<String>,
}

/// 枚举本机 Homebrew Caskroom 下真实已安装的 Cask token 集合（小写，纯本地毫秒级目录读取）。
pub fn installed_caskroom_tokens() -> HashSet<String> {
    let mut tokens = HashSet::new();
    for dir in ["/opt/homebrew/Caskroom", "/usr/local/Caskroom"] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().trim().to_ascii_lowercase();
                if !name.is_empty() && !name.starts_with('.') {
                    tokens.insert(name);
                }
            }
        }
    }
    tokens
}

/// 判断指定 Cask token 是否真实存在于本机 Homebrew Caskroom 中。
pub fn is_cask_installed_on_disk(token: &str) -> bool {
    let clean = token.trim().to_ascii_lowercase();
    !clean.is_empty() && installed_caskroom_tokens().contains(&clean)
}

/// 修正历史快照缓存中误标为 `Homebrew Cask` 但实际未在本机 Caskroom 安装的更新项：
/// 若具备 HTTPS 直链下载地址则原地纠正为 `UpdateSource::Sparkle`，否则移除失效条目。
pub fn reconcile_cached_cask_update_sources(updates: &mut Vec<UpdateItem>) {
    let installed = installed_caskroom_tokens();
    updates.retain_mut(|u| {
        if u.source == UpdateSource::Homebrew && u.is_cask {
            let tok_installed = u
                .package_name
                .as_deref()
                .is_some_and(|t| installed.contains(&t.trim().to_ascii_lowercase()));
            if !tok_installed {
                if u.download_url
                    .as_deref()
                    .is_some_and(crate::update_verify::is_https_url)
                {
                    u.source = UpdateSource::Sparkle;
                    u.is_cask = false;
                    return true;
                }
                return false;
            }
        }
        true
    });
}

/// 纯函数：基于 `cask.json` 与本机真实已安装 `installed_casks` 集合匹配在线 Cask 更新。
/// 仅当匹配到的 `meta.token` 真实存在于 `installed_casks` 时才标记为 `UpdateSource::Homebrew`，
/// 防止如安装 `microsoft-excel` 时附带的伴生 `Microsoft AutoUpdate`（未安装 `microsoft-auto-update` Cask）
/// 被误送入 `brew upgrade --cask` 触发 `Cask '...' is not installed`。
pub(crate) fn match_online_cask_updates_from_json(
    raw: &str,
    apps: &mut [AppEntry],
    installed_casks: &HashSet<String>,
    start_id: usize,
) -> Vec<UpdateItem> {
    let Ok(records) = serde_json::from_str::<Vec<CaskRecord>>(raw) else {
        return Vec::new();
    };

    let mut by_bundle_id: HashMap<String, (usize, u8)> = HashMap::new();
    let mut metas: Vec<CaskMeta> = Vec::new();

    for rec in records {
        if rec.deprecated || rec.disabled || rec.token.contains('@') {
            continue;
        }
        let ver = normalize_cask_version(&rec.version);
        if ver.is_empty() || ver.eq_ignore_ascii_case("latest") {
            continue;
        }
        let ranked_ids = extract_cask_bundle_ids_ranked(&rec.token, &rec.artifacts);
        let idx = metas.len();
        for (bid, score) in ranked_ids {
            if score < 20 {
                continue;
            }
            match by_bundle_id.get(&bid).copied() {
                Some((_, prev_score)) if prev_score >= score => {}
                _ => {
                    by_bundle_id.insert(bid, (idx, score));
                }
            }
        }
        metas.push(CaskMeta {
            token: rec.token,
            raw_version: rec.version,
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
            .and_then(|(i, _)| metas.get(i));

        let Some(meta) = meta_opt else {
            continue;
        };
        if crate::sparkle::is_newer_than_app(
            &meta.raw_version,
            &app.version,
            app.build_version.as_deref(),
        ) {
            let is_brew_installed = installed_casks.contains(&meta.token.to_ascii_lowercase());
            if !is_brew_installed
                && !meta
                    .url
                    .as_deref()
                    .is_some_and(crate::update_verify::is_https_url)
            {
                continue;
            }
            let from_disp = crate::sparkle::display_installed_version(
                &app.version,
                app.build_version.as_deref(),
                &meta.version,
            );
            app.new_version = Some(meta.version.clone());
            updates.push(UpdateItem {
                id: next_id,
                app_id: Some(app.id),
                name: app.name.clone(),
                package_name: Some(meta.token.clone()),
                icon_text: app.icon_text.clone(),
                icon_color: app.icon_color,
                from_version: from_disp,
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
                published_at: None,
                manual_download_only: false,
                notes: crate::i18n_ops::brew_cask_api_notes(&meta.token),
            });
            next_id += 1;
        }
    }

    updates
}

/// 利用 Homebrew 官方公开 Cask JSON API（`formulae.brew.sh/api/cask.json`）检测更新。
/// 按归属亲和度加权绑定 `CFBundleIdentifier`，并严格核验目标 Cask token 是否真正在本机 Caskroom 安装。
pub fn check_online_cask_updates(apps: &mut [AppEntry], start_id: usize) -> Vec<UpdateItem> {
    let Some(raw) = load_or_fetch_casks_json() else {
        return Vec::new();
    };
    let installed = installed_caskroom_tokens();
    match_online_cask_updates_from_json(&raw, apps, &installed, start_id)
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
        return Err(crate::i18n_err::err_cn_colon(
            "非法的 Cask 标识符",
            "Invalid Cask token",
            token,
        ));
    }
    if let Some(brew) = crate::homebrew::find_brew() {
        let prompt = format!("{} {}", crate::i18n::pick("安装", "Install"), token);
        let run_install = |use_askpass: bool| {
            let askpass = use_askpass
                .then(|| crate::brew_askpass::prepare_brew_askpass(&prompt))
                .flatten();
            let mut cmd = Command::new(brew);
            cmd.args(["install", "--cask", "--", token])
                .env("HOMEBREW_NO_AUTO_UPDATE", "1");
            crate::brew_askpass::apply_brew_sudo_askpass(&mut cmd, askpass.as_ref());
            cmd.output()
        };
        let touch_id = crate::brew_askpass::is_sudo_touch_id_enabled();
        let mut out = run_install(!touch_id).map_err(|e| {
            crate::i18n_err::err_colon("无法调用 brew install", "Unable to invoke brew install", e)
        })?;
        if !out.status.success() && touch_id {
            let se = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
            if se.contains("terminal is required") || se.contains("password is required") {
                out = run_install(true).map_err(|e| {
                    crate::i18n_err::err_colon(
                        "无法调用 brew install",
                        "Unable to invoke brew install",
                        e,
                    )
                })?;
            }
        }
        if out.status.success() {
            return Ok(crate::i18n_ops::brew_installed_via_homebrew(token));
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if let Some(auth_err) = crate::brew_askpass::classify_sudo_auth_failure(&stderr) {
            return Err(auth_err.to_string());
        }
        return Err(if stderr.is_empty() {
            crate::i18n_err::brew_install_cask_failed(token)
        } else {
            stderr
        });
    }

    if let Some(url) = download_url {
        crate::update_verify::open_https_url(url)?;
        return Ok(crate::i18n_ops::brew_opened_download_url(token));
    }

    Err(crate::i18n::pick(
        "未检测到 Homebrew，且该条目没有可用直链地址",
        "Homebrew not detected and no direct download URL is available",
    )
    .into())
}
