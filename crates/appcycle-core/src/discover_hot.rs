use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use crate::fs_utils::home_dir;

const ANALYTICS_30D_URL: &str = "https://formulae.brew.sh/api/analytics/cask-install/30d.json";
const ANALYTICS_TTL_SECS: u64 = 6 * 3600;
const MAX_HISTORY_ITEMS: usize = 12;

const FALLBACK_HOT: &[&str] = &["codex", "ghostty", "raycast", "ripgrep", "lazygit", "fzf"];

static HOT_TRENDING_CACHE: Mutex<Option<Vec<String>>> = Mutex::new(None);
static HOT_HISTORY_CACHE: Mutex<Option<Vec<String>>> = Mutex::new(None);

#[derive(Debug, Deserialize)]
struct AnalyticsResp {
    #[serde(default)]
    items: Vec<AnalyticsItem>,
}

#[derive(Debug, Deserialize)]
struct AnalyticsItem {
    #[serde(default)]
    cask: String,
}

fn analytics_cache_path() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Caches/com.appcycle.desktop/brew_analytics_30d.json"))
}

fn search_history_path() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/com.appcycle.desktop/discover_history.json"))
}

pub fn parse_trending_casks_json(raw: &str, limit: usize) -> Vec<String> {
    let Ok(resp) = serde_json::from_str::<AnalyticsResp>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in resp.items {
        let token = item.cask.trim().to_lowercase();
        // 跳过带 tap 斜杠或 @version 后缀的变体，避免重复占榜
        if token.is_empty() || token.contains('/') || token.contains('@') {
            continue;
        }
        if !out.contains(&token) {
            out.push(token);
        }
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// 混排本地搜索历史（最多取前 3 个）与 Homebrew 近 30 天实时安装榜，去重补齐至 `limit`。
pub fn build_hot_keywords(history: &[String], trending: &[String], limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    for kw in history.iter().take(3) {
        let clean = kw.trim().to_lowercase();
        if !clean.is_empty() && !out.contains(&clean) {
            out.push(clean);
        }
    }
    for kw in trending {
        if out.len() >= limit {
            break;
        }
        let clean = kw.trim().to_lowercase();
        if !clean.is_empty() && !out.contains(&clean) {
            out.push(clean);
        }
    }
    for &fb in FALLBACK_HOT {
        if out.len() >= limit {
            break;
        }
        if !out.iter().any(|x| x == fb) {
            out.push(fb.to_string());
        }
    }
    out.truncate(limit);
    out
}

pub fn load_search_history() -> Vec<String> {
    if let Ok(g) = HOT_HISTORY_CACHE.lock()
        && let Some(cached) = &*g
    {
        return cached.clone();
    }
    let loaded = search_history_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default();
    if let Ok(mut g) = HOT_HISTORY_CACHE.lock() {
        *g = Some(loaded.clone());
    }
    loaded
}

pub fn record_search_keyword(kw: &str) {
    let clean = kw.trim().to_lowercase();
    if clean.chars().count() < 2 || clean.chars().count() > 32 {
        return;
    }
    let mut history = load_search_history();
    history.retain(|x| x != &clean);
    history.insert(0, clean);
    history.truncate(MAX_HISTORY_ITEMS);
    if let Ok(mut g) = HOT_HISTORY_CACHE.lock() {
        *g = Some(history.clone());
    }
    if let Some(path) = search_history_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(&history) {
            let _ = std::fs::write(path, json);
        }
    }
}

/// 同步拉取/读取 Homebrew 近 30 天 Cask 安装榜（应在后台线程调用，压缩后仅 ~242 KB）。
pub fn fetch_trending_casks(force_refresh: bool) -> Vec<String> {
    let Some(path) = analytics_cache_path() else {
        return Vec::new();
    };
    let existing = std::fs::read_to_string(&path).ok().filter(|raw| {
        let t = raw.trim();
        t.len() > 200 && t.starts_with('{') && t.ends_with('}')
    });
    if crate::settings::offline_checks() {
        return existing
            .as_deref()
            .map(|raw| parse_trending_casks_json(raw, 20))
            .unwrap_or_default();
    }
    if !force_refresh
        && let Some(raw) = &existing
        && let Ok(meta) = path.metadata()
        && let Ok(modified) = meta.modified()
        && SystemTime::now()
            .duration_since(modified)
            .unwrap_or(Duration::MAX)
            < Duration::from_secs(ANALYTICS_TTL_SECS)
    {
        let parsed = parse_trending_casks_json(raw, 20);
        if !parsed.is_empty() {
            if let Ok(mut g) = HOT_TRENDING_CACHE.lock() {
                *g = Some(parsed.clone());
            }
            return parsed;
        }
    }

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    let ok = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            "16777216",
            "--compressed",
            "--max-time",
            "12",
            "-o",
        ])
        .arg(&tmp)
        .arg(ANALYTICS_30D_URL)
        .output()
        .is_ok_and(|o| o.status.success());

    if ok
        && let Ok(raw) = std::fs::read_to_string(&tmp)
        && raw.trim().starts_with('{')
        && raw.trim().ends_with('}')
    {
        let parsed = parse_trending_casks_json(&raw, 20);
        if !parsed.is_empty() {
            let _ = std::fs::rename(&tmp, &path);
            if let Ok(mut g) = HOT_TRENDING_CACHE.lock() {
                *g = Some(parsed.clone());
            }
            return parsed;
        }
    }
    let _ = std::fs::remove_file(&tmp);
    let fallback = existing
        .as_deref()
        .map(|r| parse_trending_casks_json(r, 20))
        .unwrap_or_default();
    if !fallback.is_empty()
        && let Ok(mut g) = HOT_TRENDING_CACHE.lock()
    {
        *g = Some(fallback.clone());
    }
    fallback
}

/// 供 UI 渲染瞬间读取（零网络阻塞）：返回 `(关键词, 是否来自本地搜索历史)`。
pub fn get_hot_keyword_chips(limit: usize) -> Vec<(String, bool)> {
    let history = load_search_history();
    let trending = HOT_TRENDING_CACHE
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| {
            analytics_cache_path()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|r| parse_trending_casks_json(&r, 20))
                .unwrap_or_default()
        });
    let hist_top: Vec<String> = history
        .iter()
        .take(3)
        .map(|s| s.trim().to_lowercase())
        .collect();
    build_hot_keywords(&history, &trending, limit)
        .into_iter()
        .map(|kw| {
            let is_hist = hist_top.contains(&kw);
            (kw, is_hist)
        })
        .collect()
}
