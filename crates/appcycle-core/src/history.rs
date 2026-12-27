use std::path::PathBuf;

use crate::fs_utils::home_dir;
use crate::i18n::current_locale;
use crate::i18n_core;
use crate::models::HistoryEntry;

const MAX_HISTORY_ENTRIES: usize = 200;

pub fn history_path() -> Option<PathBuf> {
    let dir = home_dir()?.join("Library/Application Support/com.appcycle.desktop");
    Some(dir.join("history.json"))
}

pub fn load_history() -> Vec<HistoryEntry> {
    let Some(path) = history_path() else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_history(entries: &[HistoryEntry]) -> Result<(), String> {
    let loc = current_locale();
    let path = history_path().ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            i18n_core::fmt1(loc, "创建目录失败: ", "Failed to create directory: ", e)
        })?;
    }
    let slice = if entries.len() > MAX_HISTORY_ENTRIES {
        &entries[..MAX_HISTORY_ENTRIES]
    } else {
        entries
    };
    let json = serde_json::to_string_pretty(slice).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化历史记录失败: ",
            "Failed to serialize history: ",
            e,
        )
    })?;
    std::fs::write(&path, json)
        .map_err(|e| i18n_core::fmt1(loc, "写入历史记录失败: ", "Failed to write history: ", e))?;
    Ok(())
}

pub fn clear_history() -> Result<(), String> {
    save_history(&[])
}
