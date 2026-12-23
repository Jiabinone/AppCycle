use std::path::PathBuf;

use crate::fs_utils::home_dir;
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
    let path = history_path().ok_or_else(|| "无法定位用户主目录".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {}", e))?;
    }
    let slice = if entries.len() > MAX_HISTORY_ENTRIES {
        &entries[..MAX_HISTORY_ENTRIES]
    } else {
        entries
    };
    let json =
        serde_json::to_string_pretty(slice).map_err(|e| format!("序列化历史记录失败: {}", e))?;
    std::fs::write(&path, json).map_err(|e| format!("写入历史记录失败: {}", e))?;
    Ok(())
}

pub fn clear_history() -> Result<(), String> {
    save_history(&[])
}
