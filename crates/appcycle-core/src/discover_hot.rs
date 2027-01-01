use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use crate::fs_utils::{bounded, home_dir};
use crate::i18n::pick;

const ANALYTICS_30D_URL: &str = "https://formulae.brew.sh/api/analytics/cask-install/30d.json";
const ANALYTICS_TTL_SECS: u64 = 6 * 3600;
const MAX_HISTORY_ITEMS: usize = 12;
const MAX_HISTORY_BYTES: u64 = 16 * 1024;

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

fn history_word(raw: &str) -> Option<String> {
    if raw.chars().any(char::is_control) {
        return None;
    }
    let clean = raw.trim().to_lowercase();
    (2..=32).contains(&clean.chars().count()).then_some(clean)
}

fn history_unavailable() -> String {
    pick(
        "无法更新最近搜索，请检查历史文件",
        "Could not update recent searches. Check the history file.",
    )
    .into()
}

fn decode_history(raw: Option<&[u8]>) -> Result<Vec<String>, String> {
    let Some(bytes) = raw else {
        return Ok(Vec::new());
    };
    let words: Vec<String> = serde_json::from_slice(bytes).map_err(|_| history_unavailable())?;
    if words.len() > MAX_HISTORY_ITEMS {
        return Err(history_unavailable());
    }
    let mut history = Vec::new();
    for raw in words {
        let word = history_word(&raw).ok_or_else(history_unavailable)?;
        if !history.contains(&word) {
            history.push(word);
        }
    }
    Ok(history)
}

fn read_history_at(path: &Path) -> Result<Vec<String>, String> {
    let data = bounded::read(path, MAX_HISTORY_BYTES).map_err(|_| history_unavailable())?;
    decode_history(data.as_deref())
}

pub fn load_search_history() -> Vec<String> {
    let mut cache = HOT_HISTORY_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .get_or_insert_with(|| {
            search_history_path()
                .and_then(|path| read_history_at(&path).ok())
                .unwrap_or_default()
        })
        .clone()
}

#[derive(Clone, Copy)]
enum HistoryChange {
    Remember,
    Remove,
}

fn change_at(
    path: &Path,
    kw: &str,
    action: HistoryChange,
) -> Result<(Vec<String>, bool), String> {
    let word = history_word(kw).ok_or_else(history_unavailable)?;
    let before = bounded::read(path, MAX_HISTORY_BYTES).map_err(|_| history_unavailable())?;
    let mut history = decode_history(before.as_deref())?;
    let original_len = history.len();
    history.retain(|entry| entry != &word);
    match action {
        HistoryChange::Remember => {
            history.insert(0, word);
            history.truncate(MAX_HISTORY_ITEMS);
        }
        HistoryChange::Remove if original_len == history.len() => return Ok((history, false)),
        HistoryChange::Remove => {}
    }
    let data = serde_json::to_vec(&history).map_err(|_| history_unavailable())?;
    bounded::write_if_unchanged(path, before.as_deref(), &data, MAX_HISTORY_BYTES)
        .map_err(|_| history_unavailable())?;
    Ok((history, true))
}

fn update_history(kw: &str, action: HistoryChange) -> Result<bool, String> {
    let path = search_history_path().ok_or_else(history_unavailable)?;
    // 重新读取当前文件，防止拿窗口缓存覆盖其他会话写入的词条。
    let mut cache = HOT_HISTORY_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *cache = None;
    let (updated, changed) = change_at(&path, kw, action)?;
    *cache = Some(updated);
    Ok(changed)
}

pub fn record_search_keyword(kw: &str) -> Result<(), String> {
    if history_word(kw).is_none() {
        return Ok(());
    }
    update_history(kw, HistoryChange::Remember).map(|_| ())
}

pub fn remove_search_keyword(kw: &str) -> Result<bool, String> {
    update_history(kw, HistoryChange::Remove)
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
    keyword_chips(&history, &trending, limit)
}

fn keyword_chips(history: &[String], trending: &[String], limit: usize) -> Vec<(String, bool)> {
    let hist_top: Vec<String> = history
        .iter()
        .take(3)
        .map(|s| s.trim().to_lowercase())
        .collect();
    build_hot_keywords(history, trending, limit)
        .into_iter()
        .map(|kw| {
            let is_hist = hist_top.contains(&kw);
            (kw, is_hist)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn recent_history_is_private_normalized_and_scoped_to_one_keyword() {
        let dir = crate::update_verify::create_secure_temp_dir("recent").expect("dir");
        let path = dir.join("history.json");
        let remove = |word| change_at(&path, word, HistoryChange::Remove);
        let add = |word| change_at(&path, word, HistoryChange::Remember);
        assert!(!remove("zed").expect("missing").1);
        assert!(!path.exists());
        for term in ["  Zed  ", "终端", "Ghostty", "zED"] {
            add(term).expect("add");
        }
        let all = read_history_at(&path).expect("reload");
        assert_eq!(all, ["zed", "ghostty", "终端"]);
        let (after, changed) = remove("GhOsTtY").expect("remove");
        assert!(changed);
        assert_eq!(after, ["zed", "终端"]);
        assert_eq!(read_history_at(&path).expect("reload"), after);
        assert!(!remove("ghostty").expect("absent").1);
        let chips = keyword_chips(&after, &["ghostty".into()], 3);
        assert_eq!(chips[2], ("ghostty".to_string(), false));
        assert!(chips[0].1 && chips[1].1);
        let mode = fs::metadata(&path).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        for i in 0..15 {
            change_at(&path, &format!("test-{i}"), HistoryChange::Remember).expect("more");
        }
        let recent = read_history_at(&path).expect("capped");
        assert_eq!(recent.len(), MAX_HISTORY_ITEMS);
        assert_eq!(recent.first().map(String::as_str), Some("test-14"));
        assert_eq!(recent.last().map(String::as_str), Some("test-3"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn recent_changes_use_disk_and_do_not_clobber_unsafe_input() {
        let dir = crate::update_verify::create_secure_temp_dir("recent-safe").expect("dir");
        let path = dir.join("history.json");
        let update = |target: &Path| change_at(target, "demo", HistoryChange::Remove);
        fs::write(&path, r#"["Demo","extern","demo"]"#).expect("external");
        assert_eq!(update(&path).expect("dedup").0, ["extern"]);
        for raw in ["", "[\"private-word\"", r#"["malformed\nword"]"#] {
            fs::write(&path, raw).expect("damaged");
            let err = update(&path).expect_err("invalid");
            assert!(!err.contains("private-word"));
            assert!(change_at(&path, "demo", HistoryChange::Remember).is_err());
            assert_eq!(fs::read_to_string(&path).expect("preserved"), raw);
        }
        fs::write(&path, r#"["demo"]"#).expect("valid");
        let linked = dir.join("link");
        symlink(&path, &linked).expect("link");
        assert!(update(&linked).is_err());
        assert_eq!(fs::read_to_string(&path).expect("preserved"), r#"["demo"]"#);
        assert!(update(&path).expect("remove last").0.is_empty());
        assert!(read_history_at(&path).expect("empty").is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn keyword_length_uses_characters_and_rejects_controls() {
        assert_eq!(history_word("  DESIGN  ").as_deref(), Some("design"));
        assert!(history_word("x").is_none());
        assert!(history_word(&"图".repeat(32)).is_some());
        assert!(history_word(&"图".repeat(33)).is_none());
        assert!(history_word("tool\nname").is_none());
        assert!(history_word("x\u{1b}y").is_none());
    }
}
