use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, TryLockError};
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use crate::fs_utils::{bounded, home_dir};
use crate::i18n::pick;

const ANALYTICS_30D_URL: &str = "https://formulae.brew.sh/api/analytics/cask-install/30d.json";
const ANALYTICS_TTL_SECS: u64 = 6 * 3600;
const MAX_ANALYTICS_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TRENDING_ITEMS: usize = 20;
const MAX_HISTORY_ITEMS: usize = 12;
const MAX_HISTORY_BYTES: u64 = 16 * 1024;

const FALLBACK_HOT: &[&str] = &["codex", "ghostty", "raycast", "ripgrep", "lazygit", "fzf"];

static HOT_TRENDING_CACHE: Mutex<Option<Vec<String>>> = Mutex::new(None);
static TRENDING_REFRESH: Mutex<()> = Mutex::new(());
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
    let home = home_dir().filter(|dir| dir.is_absolute())?;
    Some(home.join("Library/Caches/com.appcycle.desktop/brew_analytics_30d.json"))
}

fn search_history_path() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/com.appcycle.desktop/discover_history.json"))
}

pub fn parse_trending_casks_json(raw: &str, limit: usize) -> Vec<String> {
    if limit == 0 || raw.len() as u64 > MAX_ANALYTICS_BYTES {
        return Vec::new();
    }
    let Ok(resp) = serde_json::from_str::<AnalyticsResp>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in resp.items {
        let token = item.cask.trim().to_ascii_lowercase();
        if !crate::brew_api::is_valid_cask_token(&token)
            || token.contains('@')
            || token.contains("..")
            || token == "."
        {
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

fn trending_words(bytes: Option<&[u8]>) -> Vec<String> {
    bytes
        .and_then(|data| std::str::from_utf8(data).ok())
        .map(|raw| parse_trending_casks_json(raw, MAX_TRENDING_ITEMS))
        .unwrap_or_default()
}

fn read_response(input: impl Read, limit: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    input
        .take(limit.saturating_add(1))
        .read_to_end(&mut data)
        .ok()?;
    (!data.is_empty() && data.len() as u64 <= limit).then_some(data)
}

fn download_trending() -> Option<Vec<u8>> {
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
        ])
        .arg(MAX_ANALYTICS_BYTES.to_string())
        .args(["--compressed", "--max-time", "12", "--", ANALYTICS_30D_URL])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // 对解压后的实际内容再限量。读到上限或失败时先关闭管道，再回收进程。
    let data = child
        .stdout
        .take()
        .and_then(|out| read_response(out, MAX_ANALYTICS_BYTES));
    if child.wait().ok()?.success() {
        data
    } else {
        None
    }
}

fn recent_analytics(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|stamp| SystemTime::now().duration_since(stamp).ok())
        .is_some_and(|age| age < Duration::from_secs(ANALYTICS_TTL_SECS))
}

fn refresh_at(
    path: &Path,
    force: bool,
    offline: impl Fn() -> bool,
    download: impl FnOnce() -> Option<Vec<u8>>,
) -> Vec<String> {
    let Ok(before) = bounded::read(path, MAX_ANALYTICS_BYTES) else {
        return Vec::new();
    };
    let old = trending_words(before.as_deref());
    if offline() || (!force && !old.is_empty() && recent_analytics(path)) {
        return old;
    }
    let Some(data) = download() else {
        return old;
    };
    let words = trending_words(Some(&data));
    if words.is_empty() || offline() {
        return old;
    }
    if bounded::write_if_unchanged(path, before.as_deref(), &data, MAX_ANALYTICS_BYTES).is_ok() {
        return words;
    }
    // 刷新等待期间其他窗口可能已完成写入，优先显示新的有效榜单。
    let latest = bounded::read(path, MAX_ANALYTICS_BYTES).ok().flatten();
    let updated = trending_words(latest.as_deref());
    if updated.is_empty() { old } else { updated }
}

fn cached_trending(cache: &mut Option<Vec<String>>, path: Option<&Path>) -> Vec<String> {
    cache
        .get_or_insert_with(|| {
            let data = path.and_then(|p| bounded::read(p, MAX_ANALYTICS_BYTES).ok().flatten());
            trending_words(data.as_deref())
        })
        .clone()
}

fn current_trending() -> Vec<String> {
    let mut cache = HOT_TRENDING_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cached_trending(&mut cache, analytics_cache_path().as_deref())
}

/// 后台搜索与手动刷新共用一次请求，渲染期间不等待网络。
pub fn fetch_trending_casks(force_refresh: bool) -> Vec<String> {
    let _refresh = match TRENDING_REFRESH.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::WouldBlock) => return current_trending(),
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
    };
    let Some(path) = analytics_cache_path() else {
        return Vec::new();
    };
    let words = refresh_at(
        &path,
        force_refresh,
        crate::settings::offline_checks,
        download_trending,
    );
    let mut cache = HOT_TRENDING_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *cache = Some(words.clone());
    words
}

/// 供 UI 渲染瞬间读取（零网络阻塞）：返回 `(关键词, 是否来自本地搜索历史)`。
pub fn get_hot_keyword_chips(limit: usize) -> Vec<(String, bool)> {
    let history = load_search_history();
    keyword_chips(&history, &current_trending(), limit)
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

    const OLD: &[u8] = br#"{"items":[{"cask":"Paper"}]}"#;
    const NEW: &[u8] = br#"{"items":[{"cask":"Studio"}]}"#;

    #[test]
    fn trending_limits_tokens_and_decompressed_bytes() {
        let sample = r#"{"items":[
            {"cask":"Studio"},{"cask":"studio"},{"cask":"--options"},{"cask":"x\nlog"},
            {"cask":"tap/tool"},{"cask":"beta@next"},{"cask":".."},{"cask":"paper"}
        ]}"#;
        assert!(parse_trending_casks_json(sample, 0).is_empty());
        assert_eq!(parse_trending_casks_json(sample, 1), ["studio"]);
        assert_eq!(parse_trending_casks_json(sample, 20), ["studio", "paper"]);
        assert_eq!(read_response(&b"abc"[..], 3).as_deref(), Some(&b"abc"[..]));
        assert!(read_response(&b"abcd"[..], 3).is_none());
        assert!(read_response(&b""[..], 3).is_none());
    }

    #[test]
    fn offline_and_fresh_cache_skip_download_and_failures_keep_old_data() {
        let dir = crate::update_verify::create_secure_temp_dir("hot-old").expect("dir");
        let path = dir.join("analytics.json");
        let calls = std::cell::Cell::new(0);
        let skip = || {
            calls.set(calls.get() + 1);
            None
        };
        assert!(refresh_at(&path, true, || true, skip).is_empty());
        assert!(!path.exists());
        fs::write(&path, OLD).expect("cache");
        assert_eq!(refresh_at(&path, false, || false, skip), ["paper"]);
        fs::File::open(&path)
            .expect("cache")
            .set_modified(std::time::UNIX_EPOCH)
            .expect("expire");
        assert_eq!(refresh_at(&path, true, || true, skip), ["paper"]);
        assert_eq!(calls.get(), 0);
        for response in [None, Some(b"{".to_vec()), Some(br#"{"items":[]}"#.to_vec())] {
            assert_eq!(refresh_at(&path, false, || false, || response), ["paper"]);
            assert_eq!(fs::read(&path).expect("old"), OLD);
        }
        let offline = std::cell::Cell::new(false);
        let words = refresh_at(
            &path,
            true,
            || offline.get(),
            || {
                offline.set(true);
                Some(NEW.to_vec())
            },
        );
        assert_eq!(words, ["paper"]);
        assert_eq!(fs::read(&path).expect("old"), OLD);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn refreshing_does_not_replace_links_or_a_newer_cache() {
        let dir = crate::update_verify::create_secure_temp_dir("hot-save").expect("dir");
        let path = dir.join("analytics.json");
        let refresh = |p: &Path| refresh_at(p, true, || false, || Some(NEW.to_vec()));
        assert_eq!(refresh(&path), ["studio"]);
        let mode = fs::metadata(&path).expect("new").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let link = dir.join("linked.json");
        symlink(&path, &link).expect("link");
        assert!(refresh(&link).is_empty());
        assert!(link.is_symlink());
        let words = refresh_at(
            &path,
            true,
            || false,
            || {
                fs::write(&path, OLD).expect("other window");
                Some(NEW.to_vec())
            },
        );
        assert_eq!(words, ["paper"]);
        assert_eq!(fs::read(&path).expect("preserved"), OLD);
        fs::File::create(&path)
            .expect("create")
            .set_len(MAX_ANALYTICS_BYTES + 1)
            .expect("too large");
        assert!(refresh(&path).is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_or_invalid_cache_is_read_only_once_during_rendering() {
        let dir = crate::update_verify::create_secure_temp_dir("hot-empty").expect("dir");
        let path = dir.join("analytics.json");
        let mut cache = None;
        assert!(cached_trending(&mut cache, Some(&path)).is_empty());
        fs::write(&path, OLD).expect("cache");
        assert!(cached_trending(&mut cache, Some(&path)).is_empty());
        cache = Some(refresh_at(&path, false, || true, || None));
        assert_eq!(cached_trending(&mut cache, Some(&path)), ["paper"]);
        let _ = fs::remove_dir_all(dir);
    }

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
