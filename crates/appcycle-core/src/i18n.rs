use serde::{Deserialize, Deserializer, Serialize};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[cfg(not(test))]
use crate::settings::AppSettings;

/// 用户配置的界面语言偏好。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppLanguage {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-Hans")]
    ZhHans,
    #[serde(rename = "en")]
    En,
}

/// 运行期有效语言（首期支持简体中文与英文）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Locale {
    ZhHans = 0,
    En = 1,
}

impl Locale {
    const fn as_u8(self) -> u8 {
        self as u8
    }

    const fn from_u8(raw: u8) -> Self {
        match raw {
            0 => Self::ZhHans,
            _ => Self::En,
        }
    }
}

/// 宽容反序列化：缺失、空值或未知语言标签统一回退 `AppLanguage::System`，
/// 防止旧版或异常配置导致整份 `AppSettings::load()` 失败并回退离线模式。
pub(crate) fn deserialize_app_language<'de, D>(deserializer: D) -> Result<AppLanguage, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    let Some(value) = raw else {
        return Ok(AppLanguage::System);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("system") {
        return Ok(AppLanguage::System);
    }
    Ok(match parse_locale_tag(trimmed) {
        Some(Locale::ZhHans) => AppLanguage::ZhHans,
        Some(Locale::En) => AppLanguage::En,
        None => AppLanguage::System,
    })
}

/// 将 BCP-47 或 POSIX 语言标签归一化为首期受支持的 `Locale`。
/// - 剥离 `@modifier` 与 `.UTF-8` 等编码后缀
/// - 统一转小写并将 `_` 替换为 `-`
/// - 主语言子标签 `zh` 归并 `ZhHans`（首期繁中暂回退简中），`en` 归并 `En`
pub fn parse_locale_tag(tag: &str) -> Option<Locale> {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_ext = trimmed.split(['@', '.']).next().unwrap_or(trimmed).trim();
    if without_ext.is_empty() {
        return None;
    }
    let normalized = without_ext.to_ascii_lowercase().replace('_', "-");
    let primary = normalized.split('-').next().unwrap_or(normalized.as_str());
    match primary {
        "zh" => Some(Locale::ZhHans),
        "en" => Some(Locale::En),
        _ => None,
    }
}

/// 解析有效语言：
/// `APPCYCLE_LANG` 环境变量覆盖 > 用户显式设置 > 系统首选语言列表按序匹配 > 回退 `Locale::En`。
pub fn resolve_locale(
    setting: AppLanguage,
    env_override: Option<&str>,
    system_languages: &[String],
) -> Locale {
    if let Some(raw) = env_override
        && let Some(loc) = parse_locale_tag(raw)
    {
        return loc;
    }
    match setting {
        AppLanguage::ZhHans => Locale::ZhHans,
        AppLanguage::En => Locale::En,
        AppLanguage::System => {
            for tag in system_languages {
                if let Some(loc) = parse_locale_tag(tag) {
                    return loc;
                }
            }
            Locale::En
        }
    }
}

/// 读取 `APPCYCLE_LANG` 单次运行语言覆盖环境变量。
pub fn read_env_lang_override() -> Option<String> {
    std::env::var("APPCYCLE_LANG")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 无 GUI 上下文时的系统语言回退探测：读取 macOS 全局 `AppleLanguages` 偏好与 POSIX 环境变量。
pub fn detect_fallback_system_languages() -> Vec<String> {
    let mut langs = Vec::new();
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = crate::fs_utils::home_dir() {
            let plist_path = home.join("Library/Preferences/.GlobalPreferences.plist");
            if let Ok(plist::Value::Dictionary(dict)) = plist::Value::from_file(plist_path)
                && let Some(plist::Value::Array(items)) = dict.get("AppleLanguages")
            {
                for item in items {
                    if let plist::Value::String(tag) = item {
                        let trimmed = tag.trim();
                        if !trimmed.is_empty() {
                            langs.push(trimmed.to_string());
                        }
                    }
                }
            }
        }
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("C") && trimmed != "POSIX" {
                langs.push(trimmed.to_string());
            }
        }
    }
    langs
}

static ACTIVE_LOCALE: LazyLock<AtomicU8> = LazyLock::new(|| {
    #[cfg(test)]
    let loc = Locale::ZhHans;
    #[cfg(not(test))]
    let loc = resolve_locale(
        AppSettings::load().language,
        read_env_lang_override().as_deref(),
        &detect_fallback_system_languages(),
    );
    AtomicU8::new(loc.as_u8())
});

pub fn current_locale() -> Locale {
    Locale::from_u8(ACTIVE_LOCALE.load(Ordering::Acquire))
}

pub fn set_active_locale(locale: Locale) {
    ACTIVE_LOCALE.store(locale.as_u8(), Ordering::Release);
}

pub fn sync_active_locale(setting: AppLanguage, system_languages: &[String]) -> Locale {
    let loc = resolve_locale(
        setting,
        read_env_lang_override().as_deref(),
        system_languages,
    );
    set_active_locale(loc);
    loc
}

pub const fn pick_for(locale: Locale, zh: &'static str, en: &'static str) -> &'static str {
    match locale {
        Locale::ZhHans => zh,
        Locale::En => en,
    }
}

pub fn pick(zh: &'static str, en: &'static str) -> &'static str {
    pick_for(current_locale(), zh, en)
}
