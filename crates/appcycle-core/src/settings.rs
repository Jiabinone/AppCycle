pub mod profile;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::fs_utils::{bounded, home_dir};
use crate::i18n::pick;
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

/// 旧版只保存 `Homebrew:<包名>`。读取时保留其匹配范围，写入和解除仍按原键操作。
fn matches_update_rule(key: &str, matches: impl Fn(&str) -> bool) -> bool {
    let normalized = key.trim().to_lowercase();
    if matches(&normalized) {
        return true;
    }
    normalized
        .strip_prefix("homebrew:cask:")
        .or_else(|| normalized.strip_prefix("homebrew:formula:"))
        .is_some_and(|package| matches(&format!("homebrew:{package}")))
}

impl AppSettings {
    pub fn is_app_ignored(&self, key: &str) -> bool {
        matches_update_rule(key, |k| self.ignored_update_apps.iter().any(|i| i == k))
    }

    pub fn is_update_ignored(&self, key: &str, to_version: &str) -> bool {
        matches_update_rule(key, |k| {
            self.ignored_update_apps.iter().any(|i| i == k)
                || self
                    .skipped_versions
                    .get(k)
                    .is_some_and(|v| v.trim() == to_version.trim())
        })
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
        let home = home_dir().filter(|dir| dir.is_absolute())?;
        let dir = home.join("Library/Application Support/com.appcycle.desktop");
        Some(dir.join("settings.json"))
    }

    pub fn load() -> Self {
        Self::load_for_editing().0
    }

    pub fn load_for_editing() -> (Self, SettingsFile) {
        SettingsFile::open_at(Self::settings_path())
    }

    /// 将本次会话的联网策略同步给后台任务，不写入用户偏好。
    pub fn sync_offline_checks(&self) {
        OFFLINE_CHECKS.store(self.offline_mode, Ordering::Release);
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        Self::load_for_editing().1.save(self)
    }
}

const MAX_SETTINGS_BYTES: u64 = 4 * 1024 * 1024;

/// 窗口只可更新自己读过的版本。原件不可读时，必须显式重新加载。
pub struct SettingsFile {
    path: Option<PathBuf>,
    original: Option<Vec<u8>>,
}

fn decode_settings(raw: &[u8]) -> Option<AppSettings> {
    // 语言和离线策略初始化时也会读取偏好，此处不能再访问全局语言或联网状态。
    let fields: serde_json::Value = serde_json::from_slice(raw).ok()?;
    let fields = fields.as_object()?;
    let known = serde_json::to_value(AppSettings::default()).ok()?;
    if fields.contains_key("settings")
        || fields.contains_key("schema_version")
        || !fields.keys().any(|key| known.get(key.as_str()).is_some())
    {
        return None;
    }
    // 直接反序列化原文，避免 Value 折叠重复的已知字段。
    serde_json::from_slice(raw).ok()
}

fn encode_settings(settings: &AppSettings, original: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut next = serde_json::to_value(settings).ok()?;
    if let Some(raw) = original {
        let old: serde_json::Value = serde_json::from_slice(raw).ok()?;
        let fields = next.as_object_mut()?;
        for (key, value) in old.as_object()? {
            if !fields.contains_key(key) {
                fields.insert(key.clone(), value.clone());
            }
        }
    }
    serde_json::to_vec_pretty(&next).ok()
}

fn preferences_unavailable() -> String {
    pick(
        "请检查 settings.json 后重新读取",
        "Check settings.json and reload.",
    )
    .into()
}

impl SettingsFile {
    fn open_at(path: Option<PathBuf>) -> (AppSettings, Self) {
        let unavailable = || {
            (
                AppSettings {
                    offline_mode: true,
                    ..AppSettings::default()
                },
                Self {
                    path: None,
                    original: None,
                },
            )
        };
        let Some(path) = path else {
            return unavailable();
        };
        let Ok(original) = bounded::read(&path, MAX_SETTINGS_BYTES) else {
            return unavailable();
        };
        let settings = match &original {
            None => AppSettings::default(),
            Some(raw) => match decode_settings(raw) {
                Some(settings) => settings,
                None => return unavailable(),
            },
        };
        (
            settings,
            Self {
                path: Some(path),
                original,
            },
        )
    }

    pub fn can_save(&self) -> bool {
        self.path.is_some()
    }

    fn persist(&mut self, settings: &AppSettings) -> Result<PathBuf, String> {
        let path = self.path.clone().ok_or_else(preferences_unavailable)?;
        let before = self.original.as_deref();
        let bytes = encode_settings(settings, before).ok_or_else(preferences_unavailable)?;
        if let Err(err) = bounded::write_if_unchanged(&path, before, &bytes, MAX_SETTINGS_BYTES) {
            self.path = None;
            return Err(err);
        }
        self.original = Some(bytes);
        Ok(path)
    }

    pub fn save(&mut self, settings: &AppSettings) -> Result<PathBuf, String> {
        self.save_for_session(settings, settings)
    }

    /// 落盘成功后只同步窗口的联网策略，避免临时离线期间短暂启用网络。
    pub fn save_for_session(
        &mut self,
        stored: &AppSettings,
        active: &AppSettings,
    ) -> Result<PathBuf, String> {
        let path = self.persist(stored)?;
        active.sync_offline_checks();
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn first_save_and_partial_preferences_preserve_unknown_fields() {
        let dir = crate::update_verify::create_secure_temp_dir("prefs").expect("dir");
        let path = dir.join("nested/settings.json");
        let load = || SettingsFile::open_at(Some(path.clone()));
        let (settings, mut file) = load();
        assert!(file.can_save());
        assert_eq!(settings, AppSettings::default());
        file.persist(&settings).expect("first save");
        let mode = fs::metadata(&path).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);

        fs::write(&path, r#"{"dark_mode":false,"future_key":42}"#).expect("partial");
        assert!(file.persist(&settings).is_err());
        assert!(!file.can_save());
        let (mut current, mut fresh) = load();
        assert!(!current.dark_mode);
        assert!(current.use_trash);
        current.offline_mode = true;
        fresh.persist(&current).expect("save");
        fresh.persist(&current).expect("same window");
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).expect("read")).expect("json");
        assert_eq!(value["future_key"], 42);
        assert_eq!(value["offline_mode"], true);
        assert_eq!(load().0, current);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn broken_preferences_stay_offline_until_explicit_reload() {
        let dir = crate::update_verify::create_secure_temp_dir("prefs-fail").expect("dir");
        let path = dir.join("settings.json");
        let load = || SettingsFile::open_at(Some(path.clone()));
        for text in [
            "",
            "{",
            "[]",
            "{}",
            r#"{"unknown":true}"#,
            r#"{"offline_mode":"false"}"#,
            r#"{"offline_mode":true,"offline_mode":false}"#,
            r#"{"schema_version":1,"settings":{"offline_mode":true}}"#,
        ] {
            fs::write(&path, text).expect("invalid");
            let (fallback, mut blocked) = load();
            assert!(fallback.offline_mode && !blocked.can_save());
            assert!(blocked.persist(&AppSettings::default()).is_err());
            assert_eq!(fs::read_to_string(&path).expect("preserved"), text);
            fs::write(&path, r#"{"offline_mode":false}"#).expect("repair");
            assert!(blocked.persist(&fallback).is_err());
            let (fixed, mut fresh) = load();
            assert!(!fixed.offline_mode);
            fresh.persist(&fixed).expect("reloaded");
        }
        assert!(SettingsFile::open_at(None).0.offline_mode);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unsafe_or_concurrently_created_preferences_cannot_be_replaced() {
        let dir = crate::update_verify::create_secure_temp_dir("prefs-safety").expect("dir");
        let path = dir.join("settings.json");
        let load = || SettingsFile::open_at(Some(path.clone()));
        let (settings, mut new) = load();
        let original = r#"{"offline_mode":true}"#;
        fs::write(&path, original).expect("other window");
        assert!(new.persist(&settings).is_err());
        assert_eq!(fs::read_to_string(&path).expect("intact"), original);
        let link = dir.join("linked.json");
        symlink(&path, &link).expect("link");
        let (blocked, mut linked) = SettingsFile::open_at(Some(link));
        assert!(blocked.offline_mode && linked.persist(&settings).is_err());
        fs::File::create(&path)
            .expect("create")
            .set_len(MAX_SETTINGS_BYTES + 1)
            .expect("oversize");
        let (fallback, mut large) = load();
        assert!(fallback.offline_mode && large.persist(&settings).is_err());
        let size = fs::metadata(&path).expect("intact").len();
        assert_eq!(size, MAX_SETTINGS_BYTES + 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn typed_brew_rules_are_independent_and_old_rules_keep_their_scope() {
        let mut settings = AppSettings::default();
        let (cask, formula) = ("Homebrew:cask:demo", "Homebrew:formula:demo");
        settings.skip_version("Homebrew:Demo", "2");
        for key in [cask, formula] {
            assert!(settings.is_update_ignored(key, "2"));
            assert!(!settings.is_update_ignored(key, "3"));
        }
        assert!(!settings.is_update_ignored("Sparkle:demo", "2"));
        settings.ignore_app("homebrew:demo");
        assert!(settings.is_app_ignored(cask));
        assert!(settings.is_update_ignored(formula, "3"));
        assert_eq!(settings.ignored_count(), 1);
        settings.unignore_key("homebrew:demo");
        assert!(!settings.is_update_ignored(cask, "2"));
        assert!(!settings.is_update_ignored(formula, "2"));

        settings.ignore_app(cask);
        assert!(!settings.is_app_ignored(formula));
        settings.skip_version(formula, "3");
        assert!(settings.is_update_ignored(formula, "3"));
        assert!(!settings.is_update_ignored(formula, "4"));
        assert!(settings.is_update_ignored(cask, "4"));
    }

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
