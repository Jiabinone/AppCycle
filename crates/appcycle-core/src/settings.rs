pub mod profile;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::fs_utils::{home_dir, write_file_atomic_nofollow};
use crate::i18n::current_locale;
use crate::i18n_core;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

// 每个进程首次检查时读取设置，切换后尚未发起的后台请求也遵守新设置。
static OFFLINE_CHECKS: LazyLock<AtomicBool> =
    LazyLock::new(|| AtomicBool::new(AppSettings::load().offline_mode));

pub(crate) fn offline_checks() -> bool {
    OFFLINE_CHECKS.load(Ordering::Acquire)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // 常规与外观
    #[serde(default, deserialize_with = "crate::i18n::deserialize_app_language")]
    pub language: crate::i18n::AppLanguage,
    pub dark_mode: bool,
    pub auto_scan_on_launch: bool,
    pub launch_at_login: bool,
    pub menu_bar_resident: bool,

    // 安全与卸载保护
    pub use_trash: bool,
    pub confirm_before_uninstall: bool,
    pub watch_trash_for_residuals: bool,
    pub protect_system_apps: bool,

    // 扫描范围
    pub scan_system_apps: bool,
    pub check_homebrew_updates: bool,
    pub scan_download_installers: bool,
    pub scan_dev_caches: bool,
    pub deep_pro_mode: bool,

    // 自动安全清理策略
    pub auto_clean_enabled: bool,
    pub auto_clean_threshold_mb: u64,
    pub auto_clean_interval_hours: u64,

    // 定时更新检测与通知
    pub offline_mode: bool,
    pub auto_check_updates_hours: u64,
    pub notify_on_new_updates: bool,
    pub auto_backup_before_update: bool,
    pub check_toolchain_updates: bool,
    pub notify_memory_pressure: bool,

    // 项目构建产物清理根目录
    pub purge_roots: Vec<String>,

    // 键盘快捷键配置
    pub shortcuts_enabled: bool,
    pub shortcut_search: String,
    pub shortcut_rescan: String,
    pub shortcut_settings: String,

    // 更新忽略规则
    pub ignored_update_apps: Vec<String>,
    pub skipped_versions: HashMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: crate::i18n::AppLanguage::System,
            dark_mode: true,
            auto_scan_on_launch: true,
            launch_at_login: false,
            menu_bar_resident: true,
            use_trash: true,
            confirm_before_uninstall: true,
            watch_trash_for_residuals: true,
            protect_system_apps: true,
            scan_system_apps: true,
            check_homebrew_updates: true,
            scan_download_installers: true,
            scan_dev_caches: true,
            deep_pro_mode: false,
            auto_clean_enabled: false,
            auto_clean_threshold_mb: 2048,
            auto_clean_interval_hours: 168,
            offline_mode: false,
            auto_check_updates_hours: 6,
            notify_on_new_updates: true,
            auto_backup_before_update: true,
            check_toolchain_updates: false,
            notify_memory_pressure: true,
            purge_roots: Vec::new(),
            shortcuts_enabled: true,
            shortcut_search: "f".to_string(),
            shortcut_rescan: "r".to_string(),
            shortcut_settings: ",".to_string(),
            ignored_update_apps: Vec::new(),
            skipped_versions: HashMap::new(),
        }
    }
}

impl AppSettings {
    pub fn is_app_ignored(&self, key: &str) -> bool {
        let k = key.trim().to_lowercase();
        self.ignored_update_apps.iter().any(|i| i == &k)
    }

    pub fn is_update_ignored(&self, key: &str, to_version: &str) -> bool {
        let k = key.trim().to_lowercase();
        if self.ignored_update_apps.iter().any(|i| i == &k) {
            return true;
        }
        self.skipped_versions
            .get(&k)
            .is_some_and(|v| v.trim() == to_version.trim())
    }

    pub fn ignore_app(&mut self, key: &str) {
        let k = key.trim().to_lowercase();
        if !k.is_empty() && !self.ignored_update_apps.iter().any(|i| i == &k) {
            self.ignored_update_apps.push(k.clone());
        }
        self.skipped_versions.remove(&k);
    }

    pub fn skip_version(&mut self, key: &str, version: &str) {
        let k = key.trim().to_lowercase();
        if !k.is_empty() && !version.trim().is_empty() {
            self.skipped_versions.insert(k, version.trim().to_string());
        }
    }

    pub fn unignore_key(&mut self, key: &str) {
        let k = key.trim().to_lowercase();
        self.ignored_update_apps.retain(|i| i != &k);
        self.skipped_versions.remove(&k);
    }

    pub fn ignored_count(&self) -> usize {
        self.ignored_update_apps.len() + self.skipped_versions.len()
    }

    /// 清空所有永久忽略与跳过版本规则，返回恢复的规则总数。
    pub fn clear_all_ignored(&mut self) -> usize {
        let total = self.ignored_count();
        self.ignored_update_apps.clear();
        self.skipped_versions.clear();
        total
    }
    pub fn settings_path() -> Option<PathBuf> {
        let dir = home_dir()?.join("Library/Application Support/com.appcycle.desktop");
        Some(dir.join("settings.json"))
    }

    pub fn load() -> Self {
        // 仅首次使用走默认值。已有偏好不可读时，避免静默恢复自动联网。
        let offline = || Self {
            offline_mode: true,
            ..Self::default()
        };
        let Some(path) = Self::settings_path() else {
            return offline();
        };
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(|_| offline()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(_) => offline(),
        }
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let loc = current_locale();
        let path = Self::settings_path().ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                i18n_core::fmt1(
                    loc,
                    "创建配置目录失败: ",
                    "Failed to create config directory: ",
                    e,
                )
            })?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| {
            i18n_core::fmt1(loc, "序列化设置失败: ", "Failed to serialize settings: ", e)
        })?;
        write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
        OFFLINE_CHECKS.store(self.offline_mode, Ordering::Release);
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_all_ignored_clears_forever_and_skipped_rules_and_returns_count() {
        let mut settings = AppSettings::default();
        assert_eq!(settings.clear_all_ignored(), 0);

        settings.ignore_app("com.example.alpha");
        settings.ignore_app("com.example.beta");
        settings.skip_version("com.example.gamma", "2.0.0");
        assert_eq!(settings.ignored_count(), 3);

        let restored = settings.clear_all_ignored();
        assert_eq!(restored, 3);
        assert_eq!(settings.ignored_count(), 0);
        assert!(settings.ignored_update_apps.is_empty());
        assert!(settings.skipped_versions.is_empty());
        assert!(!settings.is_app_ignored("com.example.alpha"));
        assert!(!settings.is_update_ignored("com.example.gamma", "2.0.0"));
    }
}
