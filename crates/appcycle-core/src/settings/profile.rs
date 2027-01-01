//! 版本化配置档案（Profile JSON）导出、导入与安全校验清洗。

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{
    compact_local_timestamp_now, home_dir, now_timestamp_label, unique_export_path,
    write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::settings::AppSettings;

/// 当前配置档案格式版本号。
pub const SETTINGS_PROFILE_SCHEMA_VERSION: u32 = 1;

/// 导入配置档案文件体积上限（1 MiB）。
pub const MAX_PROFILE_IMPORT_BYTES: u64 = 1024 * 1024;

const MIN_AUTO_CLEAN_THRESHOLD_MB: u64 = 128;
const MAX_AUTO_CLEAN_THRESHOLD_MB: u64 = 102_400;
const MIN_AUTO_CLEAN_INTERVAL_HOURS: u64 = 1;
const MAX_AUTO_CLEAN_INTERVAL_HOURS: u64 = 720;
const MAX_AUTO_CHECK_UPDATES_HOURS: u64 = 168;

const MAX_PATH_CHARS: usize = 512;
const MAX_KEY_CHARS: usize = 256;
const MAX_VERSION_CHARS: usize = 128;
const MAX_PURGE_ROOTS: usize = 256;
const MAX_IGNORED_RULES: usize = 1024;

const RESERVED_SHORTCUTS: &[&str] = &[
    "1", "2", "3", "4", "5", "6", "7", "/", "k", "a", "c", "x", "v", "w", "q",
];

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(not(target_os = "macos"))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

/// 版本化配置档案归档结构。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsProfileArchive {
    pub schema_version: u32,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub exported_at: String,
    pub settings: AppSettings,
}

/// 配置档案导入与清洗后的结果摘要。
/// `schema_version` 为 `0` 表示兼容导入的裸 `AppSettings` JSON。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsProfileImportResult {
    pub settings: AppSettings,
    pub schema_version: u32,
    pub purge_roots_count: usize,
    pub ignored_rules_count: usize,
}

/// 构建当前设置对应的版本化配置档案结构。
pub fn build_settings_profile_archive(settings: &AppSettings) -> SettingsProfileArchive {
    SettingsProfileArchive {
        schema_version: SETTINGS_PROFILE_SCHEMA_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        exported_at: now_timestamp_label(),
        settings: settings.clone(),
    }
}

/// 将配置档案以格式化 JSON 原子写入指定路径（`0o600` 权限，拒绝符号链接与非法路径）。
pub fn export_settings_profile_to_path(
    settings: &AppSettings,
    path: &Path,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    validate_target_export_path(path, loc)?;
    if let Some(parent) = path.parent() {
        ensure_real_directory(parent, loc)?;
    }
    let archive = build_settings_profile_archive(settings);
    let json = serde_json::to_string_pretty(&archive).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化配置档案失败: ",
            "Failed to serialize settings profile: ",
            e,
        )
    })?;
    write_file_atomic_nofollow(path, json.as_bytes(), 0o600)?;
    Ok(path.to_path_buf())
}

/// 将配置档案原子导出至指定目录（使用 `AppCycle-Settings-<YYYYMMDD-HHMMSS>.json` 防同秒覆写）。
pub fn export_settings_profile_to_dir(
    settings: &AppSettings,
    dir: &Path,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    if dir.as_os_str().is_empty() || has_parent_dir_component(dir) {
        return Err(pick_for(loc, "导出目录路径无效", "Invalid export directory path").into());
    }
    ensure_real_directory(dir, loc)?;
    let stamp = compact_local_timestamp_now();
    let path = unique_export_path(dir, &format!("AppCycle-Settings-{stamp}"), "json");
    export_settings_profile_to_path(settings, &path)
}

/// 将配置档案原子导出至 `~/Downloads/AppCycle-Settings-<YYYYMMDD-HHMMSS>.json`（防同秒覆写）。
pub fn export_settings_profile_to_downloads(settings: &AppSettings) -> Result<PathBuf, String> {
    let loc = current_locale();
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_settings_profile_to_dir(settings, &downloads)
}

fn validate_settings_fields(
    fields: &serde_json::Map<String, serde_json::Value>,
    loc: Locale,
) -> Result<(), String> {
    // AppSettings 会为缺失字段补默认值，先确认导入内容至少包含一项已知设置。
    let known = serde_json::to_value(AppSettings::default()).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "无法读取支持的配置字段：",
            "Failed to read supported settings fields: ",
            e,
        )
    })?;
    if fields.keys().any(|key| known.get(key.as_str()).is_some()) {
        return Ok(());
    }
    Err(pick_for(
        loc,
        "文件中没有可识别的 AppCycle 设置",
        "No recognized AppCycle settings found in this file",
    )
    .into())
}

/// 解析配置档案 JSON（兼容版本化归档与裸 `AppSettings`）并执行安全清洗。
pub fn parse_and_sanitize_settings_profile(
    raw: &str,
) -> Result<SettingsProfileImportResult, String> {
    let loc = current_locale();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(pick_for(loc, "配置档案内容为空", "Settings profile JSON is empty").into());
    }
    let value: serde_json::Value = serde_json::from_str(trimmed).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "解析配置档案 JSON 失败: ",
            "Failed to parse settings profile JSON: ",
            e,
        )
    })?;
    let Some(obj) = value.as_object() else {
        return Err(pick_for(
            loc,
            "配置档案格式无效：顶层必须为 JSON 对象",
            "Invalid settings profile format: top-level JSON value must be an object",
        )
        .into());
    };

    let (schema_version, settings) = if let Some(ver_val) = obj.get("schema_version") {
        let ver_u64 = ver_val.as_u64().ok_or_else(|| {
            pick_for(
                loc,
                "配置档案的 schema_version 字段格式无效",
                "Invalid schema_version field in settings profile",
            )
            .to_string()
        })?;
        let ver = u32::try_from(ver_u64).unwrap_or(u32::MAX);
        if ver == 0 {
            return Err(pick_for(
                loc,
                "配置档案版本 v0 无效，无法导入",
                "Settings profile schema v0 is invalid and cannot be imported",
            )
            .into());
        }
        if ver > SETTINGS_PROFILE_SCHEMA_VERSION {
            return Err(match loc {
                Locale::ZhHans => format!(
                    "配置档案版本 v{} 高于当前支持版本 v{}，请升级 AppCycle 后再导入",
                    ver, SETTINGS_PROFILE_SCHEMA_VERSION
                ),
                Locale::En => format!(
                    "Settings profile schema v{} is newer than supported v{}; please upgrade AppCycle before importing",
                    ver, SETTINGS_PROFILE_SCHEMA_VERSION
                ),
            });
        }
        let Some(fields) = obj.get("settings").and_then(|s| s.as_object()) else {
            return Err(pick_for(
                loc,
                "配置档案缺少有效的 settings 对象",
                "Settings profile is missing a valid settings object",
            )
            .into());
        };
        validate_settings_fields(fields, loc)?;
        let archive: SettingsProfileArchive = serde_json::from_value(value).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "解析版本化配置档案失败: ",
                "Failed to decode versioned settings profile: ",
                e,
            )
        })?;
        (archive.schema_version, archive.settings)
    } else {
        validate_settings_fields(obj, loc)?;
        let bare: AppSettings = serde_json::from_value(value).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "解析裸配置 JSON 失败: ",
                "Failed to decode raw settings JSON: ",
                e,
            )
        })?;
        (0, bare)
    };

    let sanitized = sanitize_settings(settings);
    let purge_roots_count = sanitized.purge_roots.len();
    let ignored_rules_count = sanitized.ignored_count();

    Ok(SettingsProfileImportResult {
        settings: sanitized,
        schema_version,
        purge_roots_count,
        ignored_rules_count,
    })
}

/// 从指定路径安全读取并解析配置档案（拒绝符号链接与 > 1 MiB 异常大文件）。
pub fn import_settings_profile_from_path(
    path: &Path,
) -> Result<SettingsProfileImportResult, String> {
    let loc = current_locale();
    if path.as_os_str().is_empty() || has_parent_dir_component(path) {
        return Err(pick_for(loc, "无效的配置档案路径", "Invalid settings profile path").into());
    }
    let smeta = std::fs::symlink_metadata(path).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "无法访问配置档案文件: ",
            "Unable to access settings profile file: ",
            e,
        )
    })?;
    if smeta.file_type().is_symlink() || !smeta.is_file() {
        return Err(pick_for(
            loc,
            "拒绝导入符号链接或非普通文件",
            "Refusing to import symbolic link or non-regular file",
        )
        .into());
    }
    let too_large = || {
        pick_for(
            loc,
            "配置档案文件超过 1 MiB 安全上限，已拒绝导入",
            "Settings profile exceeds 1 MiB safety limit; import rejected",
        )
        .to_string()
    };
    if smeta.len() > MAX_PROFILE_IMPORT_BYTES {
        return Err(too_large());
    }

    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .open(path)
        .map_err(|e| {
            i18n_core::fmt1(
                loc,
                "打开配置档案失败: ",
                "Failed to open settings profile: ",
                e,
            )
        })?;
    let fmeta = file.metadata().map_err(|e| {
        i18n_core::fmt1(
            loc,
            "校验配置档案文件属性失败: ",
            "Failed to inspect settings profile file: ",
            e,
        )
    })?;
    if !fmeta.is_file() || fmeta.len() > MAX_PROFILE_IMPORT_BYTES {
        return Err(too_large());
    }

    let mut buf = Vec::new();
    file.take(MAX_PROFILE_IMPORT_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| {
            i18n_core::fmt1(
                loc,
                "读取配置档案失败: ",
                "Failed to read settings profile: ",
                e,
            )
        })?;
    if (buf.len() as u64) > MAX_PROFILE_IMPORT_BYTES {
        return Err(too_large());
    }
    let raw = String::from_utf8(buf).map_err(|_| {
        pick_for(
            loc,
            "配置档案不是有效的 UTF-8 文本",
            "Settings profile is not valid UTF-8 text",
        )
        .to_string()
    })?;
    parse_and_sanitize_settings_profile(&raw)
}

fn has_parent_dir_component(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

fn validate_target_export_path(path: &Path, loc: Locale) -> Result<(), String> {
    if path.as_os_str().is_empty()
        || path.file_name().is_none()
        || path.parent().is_none_or(|p| p.as_os_str().is_empty())
        || has_parent_dir_component(path)
    {
        return Err(pick_for(loc, "无效的导出文件路径", "Invalid export file path").into());
    }
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(pick_for(
                loc,
                "拒绝覆盖符号链接文件",
                "Refusing to overwrite symbolic link",
            )
            .into());
        }
        if meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目标路径是目录而非文件",
                "Export target path is a directory, not a file",
            )
            .into());
        }
    }
    Ok(())
}

fn ensure_real_directory(dir: &Path, loc: Locale) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "目标目录无效或为符号链接",
                "Target directory is invalid or a symbolic link",
            )
            .into());
        }
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "创建目标目录失败: ",
            "Failed to create target directory: ",
            e,
        )
    })?;
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "校验目标目录失败: ",
            "Failed to inspect target directory: ",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            loc,
            "目标目录无效或为符号链接",
            "Target directory is invalid or a symbolic link",
        )
        .into());
    }
    Ok(())
}

fn sanitize_text_token(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    cleaned.trim().chars().take(max_chars).collect()
}

fn sanitize_purge_roots(roots: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in roots {
        let cleaned = sanitize_text_token(raw, MAX_PATH_CHARS);
        if cleaned.is_empty() || has_parent_dir_component(Path::new(&cleaned)) {
            continue;
        }
        if seen.insert(cleaned.clone()) {
            out.push(cleaned);
            if out.len() >= MAX_PURGE_ROOTS {
                break;
            }
        }
    }
    out
}

fn sanitize_ignored_rules(
    apps: &[String],
    skipped: &HashMap<String, String>,
) -> (Vec<String>, HashMap<String, String>) {
    let mut seen_apps = HashSet::new();
    let mut clean_apps = Vec::new();
    for raw in apps {
        let key = sanitize_text_token(raw, MAX_KEY_CHARS).to_lowercase();
        if key.is_empty() {
            continue;
        }
        if seen_apps.insert(key.clone()) {
            clean_apps.push(key);
            if clean_apps.len() >= MAX_IGNORED_RULES {
                break;
            }
        }
    }

    let mut clean_skipped = HashMap::new();
    for (raw_key, raw_ver) in skipped {
        let key = sanitize_text_token(raw_key, MAX_KEY_CHARS).to_lowercase();
        let ver = sanitize_text_token(raw_ver, MAX_VERSION_CHARS);
        if key.is_empty() || ver.is_empty() || seen_apps.contains(&key) {
            continue;
        }
        clean_skipped.insert(key, ver);
        if clean_skipped.len() >= MAX_IGNORED_RULES {
            break;
        }
    }

    (clean_apps, clean_skipped)
}

fn valid_shortcut_key(raw: &str) -> Option<String> {
    let key = sanitize_text_token(raw, 4).to_lowercase();
    if key.chars().count() != 1 {
        return None;
    }
    let ch = key.chars().next()?;
    if ch.is_whitespace() || ch.is_control() || RESERVED_SHORTCUTS.contains(&key.as_str()) {
        return None;
    }
    Some(key)
}

fn pick_shortcut_slot(raw: &str, preferred_default: &str, used: &mut Vec<String>) -> String {
    const FALLBACK_KEYS: &[&str] = &["f", "r", ",", "u", "s", "d", "p", "h"];
    let chosen = valid_shortcut_key(raw)
        .filter(|k| !used.contains(k))
        .or_else(|| {
            (!used.iter().any(|u| u == preferred_default)).then(|| preferred_default.to_string())
        })
        .or_else(|| {
            FALLBACK_KEYS
                .iter()
                .find(|cand| !used.iter().any(|u| u == *cand))
                .map(|cand| (*cand).to_string())
        })
        .unwrap_or_else(|| preferred_default.to_string());
    used.push(chosen.clone());
    chosen
}

fn sanitize_settings(mut s: AppSettings) -> AppSettings {
    s.auto_clean_threshold_mb = s
        .auto_clean_threshold_mb
        .clamp(MIN_AUTO_CLEAN_THRESHOLD_MB, MAX_AUTO_CLEAN_THRESHOLD_MB);
    s.auto_clean_interval_hours = s
        .auto_clean_interval_hours
        .clamp(MIN_AUTO_CLEAN_INTERVAL_HOURS, MAX_AUTO_CLEAN_INTERVAL_HOURS);
    s.auto_check_updates_hours = s
        .auto_check_updates_hours
        .clamp(0, MAX_AUTO_CHECK_UPDATES_HOURS);

    s.purge_roots = sanitize_purge_roots(&s.purge_roots);
    let (clean_apps, clean_skipped) =
        sanitize_ignored_rules(&s.ignored_update_apps, &s.skipped_versions);
    s.ignored_update_apps = clean_apps;
    s.skipped_versions = clean_skipped;

    let mut used = Vec::with_capacity(3);
    s.shortcut_search = pick_shortcut_slot(&s.shortcut_search, "f", &mut used);
    s.shortcut_rescan = pick_shortcut_slot(&s.shortcut_rescan, "r", &mut used);
    s.shortcut_settings = pick_shortcut_slot(&s.shortcut_settings, ",", &mut used);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn roundtrip_archive_export_and_import_preserves_settings_and_0600_mode() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-profile-rt")
            .expect("create temp dir");
        let path = dir.join("profile.json");

        let mut settings = AppSettings {
            dark_mode: false,
            auto_clean_enabled: true,
            auto_clean_threshold_mb: 4096,
            auto_clean_interval_hours: 72,
            auto_check_updates_hours: 24,
            purge_roots: vec!["~/Projects".into(), "/Volumes/Work/src".into()],
            shortcut_search: "g".into(),
            ..Default::default()
        };
        settings.ignore_app("com.example.Alpha");
        settings.skip_version("com.example.Beta", "3.1.0");

        let archive = build_settings_profile_archive(&settings);
        assert_eq!(archive.schema_version, SETTINGS_PROFILE_SCHEMA_VERSION);
        assert_eq!(archive.app_version, env!("CARGO_PKG_VERSION"));
        assert!(!archive.exported_at.is_empty());

        let exported = export_settings_profile_to_path(&settings, &path).expect("export profile");
        assert_eq!(exported, path);

        let mode = std::fs::metadata(&path)
            .expect("stat exported")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        let imported = import_settings_profile_from_path(&path).expect("import profile");
        assert_eq!(imported.schema_version, SETTINGS_PROFILE_SCHEMA_VERSION);
        assert_eq!(imported.purge_roots_count, 2);
        assert_eq!(imported.ignored_rules_count, 2);
        assert_eq!(imported.settings, settings);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_to_dir_avoids_overwriting_same_second_exports() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-profile-dir")
            .expect("create temp dir");
        let settings = AppSettings::default();

        let first = export_settings_profile_to_dir(&settings, &dir).expect("first export");
        let second = export_settings_profile_to_dir(&settings, &dir).expect("second export");
        assert_ne!(first, second);
        assert!(first.exists());
        assert!(second.exists());
        let first_name = first.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert!(first_name.starts_with("AppCycle-Settings-"));
        assert!(first_name.ends_with(".json"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bare_app_settings_json_is_compatible_for_import() {
        let mut bare = AppSettings {
            offline_mode: true,
            deep_pro_mode: true,
            purge_roots: vec!["~/Code".into()],
            ..Default::default()
        };
        bare.ignore_app("com.example.Bare");
        let raw = serde_json::to_string_pretty(&bare).expect("serialize bare settings");

        let parsed = parse_and_sanitize_settings_profile(&raw).expect("import bare settings");
        assert_eq!(parsed.schema_version, 0);
        assert_eq!(parsed.purge_roots_count, 1);
        assert_eq!(parsed.ignored_rules_count, 1);
        assert!(parsed.settings.offline_mode);
        assert!(parsed.settings.deep_pro_mode);
        assert_eq!(parsed.settings.purge_roots, vec!["~/Code"]);
        assert_eq!(
            parsed.settings.ignored_update_apps,
            vec!["com.example.bare"]
        );
    }

    #[test]
    fn rejects_unknown_higher_schema_version_and_invalid_json() {
        let future = serde_json::json!({
            "schema_version": 99,
            "settings": {}
        })
        .to_string();
        let err = parse_and_sanitize_settings_profile(&future).unwrap_err();
        assert!(err.contains("99"));

        let zero_ver = serde_json::json!({
            "schema_version": 0,
            "settings": {}
        })
        .to_string();
        assert!(parse_and_sanitize_settings_profile(&zero_ver).is_err());

        let missing_settings = serde_json::json!({
            "schema_version": 1
        })
        .to_string();
        assert!(parse_and_sanitize_settings_profile(&missing_settings).is_err());

        assert!(parse_and_sanitize_settings_profile("").is_err());
        assert!(parse_and_sanitize_settings_profile("{broken json").is_err());
        assert!(parse_and_sanitize_settings_profile("[1, 2, 3]").is_err());
    }

    #[test]
    fn rejects_unrelated_json_but_accepts_partial_settings() {
        for raw in [
            "{}",
            r#"{"slots":[]}"#,
            r#"{"settings":{"dark_mode":false}}"#,
            r#"{"schema_version":1,"settings":{}}"#,
            r#"{"schema_version":1,"settings":{"unknown":true}}"#,
        ] {
            assert!(parse_and_sanitize_settings_profile(raw).is_err(), "{raw}");
        }
        let raw = r#"{"dark_mode":false,"unknown":true}"#;
        let parsed = parse_and_sanitize_settings_profile(raw).expect("partial settings");
        assert!(!parsed.settings.dark_mode);
    }

    #[test]
    fn rejects_oversized_file_and_symlinks_on_import_and_export() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-profile-sec")
            .expect("create temp dir");

        let target = dir.join("real.json");
        std::fs::write(&target, "{}").expect("write target");
        let link = dir.join("link.json");
        symlink(&target, &link).expect("create symlink");

        assert!(import_settings_profile_from_path(&link).is_err());
        assert!(export_settings_profile_to_path(&AppSettings::default(), &link).is_err());
        assert!(import_settings_profile_from_path(&dir.join("../escape.json")).is_err());
        assert!(
            export_settings_profile_to_path(&AppSettings::default(), &dir.join("../escape.json"))
                .is_err()
        );

        let oversized = dir.join("huge.json");
        let payload = " ".repeat((MAX_PROFILE_IMPORT_BYTES + 16) as usize);
        std::fs::write(&oversized, payload).expect("write oversized");
        assert!(import_settings_profile_from_path(&oversized).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitizes_purge_roots_ignored_rules_thresholds_and_shortcuts() {
        let long_app = format!("com.example.{}", "a".repeat(400));
        let long_root = format!("~/Projects/{}", "x".repeat(600));
        let raw = serde_json::json!({
            "schema_version": 1,
            "app_version": "0.1.18",
            "exported_at": "2026-12-31 20:00:00",
            "settings": {
                "auto_clean_threshold_mb": 10,
                "auto_clean_interval_hours": 99_999,
                "auto_check_updates_hours": 999,
                "purge_roots": [
                    "",
                    "   \n ",
                    "../etc",
                    "~/Projects/../Secrets",
                    "~/Code",
                    "~/Code",
                    long_root
                ],
                "ignored_update_apps": [
                    "  ",
                    "COM.Example.One",
                    "com.example.one",
                    long_app
                ],
                "skipped_versions": {
                    "com.example.one": "1.2.3",
                    "COM.Example.Two": " 2.0.0\n",
                    "": "1.0.0",
                    "com.example.emptyver": "  "
                },
                "shortcut_search": "q",
                "shortcut_rescan": "g",
                "shortcut_settings": "g"
            }
        })
        .to_string();

        let res = parse_and_sanitize_settings_profile(&raw).expect("sanitize profile");
        let s = res.settings;

        assert_eq!(s.auto_clean_threshold_mb, MIN_AUTO_CLEAN_THRESHOLD_MB);
        assert_eq!(s.auto_clean_interval_hours, MAX_AUTO_CLEAN_INTERVAL_HOURS);
        assert_eq!(s.auto_check_updates_hours, MAX_AUTO_CHECK_UPDATES_HOURS);

        assert_eq!(s.purge_roots.len(), 2);
        assert_eq!(s.purge_roots[0], "~/Code");
        assert_eq!(s.purge_roots[1].chars().count(), MAX_PATH_CHARS);
        assert_eq!(res.purge_roots_count, 2);

        assert_eq!(s.ignored_update_apps.len(), 2);
        assert_eq!(s.ignored_update_apps[0], "com.example.one");
        assert_eq!(s.ignored_update_apps[1].chars().count(), MAX_KEY_CHARS);
        assert_eq!(s.skipped_versions.len(), 1);
        assert_eq!(
            s.skipped_versions
                .get("com.example.two")
                .map(String::as_str),
            Some("2.0.0")
        );
        assert_eq!(res.ignored_rules_count, 3);

        // "q" is reserved -> falls back to "f"; "g" taken by rescan -> settings falls back to ","
        assert_eq!(s.shortcut_search, "f");
        assert_eq!(s.shortcut_rescan, "g");
        assert_eq!(s.shortcut_settings, ",");
    }
}
