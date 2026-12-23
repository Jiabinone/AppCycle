use std::path::PathBuf;

use crate::fs_utils::home_dir;
use crate::models::SystemSnapshot;

pub fn cache_path() -> Option<PathBuf> {
    let dir = home_dir()?.join("Library/Caches/com.appcycle.desktop");
    Some(dir.join("snapshot_cache.json"))
}

/// 第 0 毫秒加载上次扫描缓存，彻底消除启动空屏等待。
pub fn load_snapshot_cache() -> Option<SystemSnapshot> {
    let path = cache_path()?;
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// 将最新完整扫描快照写入本地缓存，供下次秒开使用。
pub fn save_snapshot_cache(snapshot: &SystemSnapshot) {
    let Some(path) = cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(snapshot) {
        let _ = std::fs::write(path, json);
    }
}
