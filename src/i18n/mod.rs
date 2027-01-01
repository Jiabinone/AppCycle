pub mod apfs_snapshots;
pub mod apps;
pub mod apps_actions;
pub mod brew;
pub mod cleanup;
pub mod cli;
pub mod large_files;
pub mod modals;
pub mod runtime;
pub mod security_audit;
pub mod settings;
pub mod shell;
pub mod startup;
pub mod storage_trend;
pub mod updates;

pub use appcycle_core::i18n::{AppLanguage, Locale, current_locale, pick, pick_for};

pub(crate) fn item_progress(loc: Locale, ratio: f32) -> String {
    let pct = (ratio.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("{} {pct}%", pick_for(loc, "本项", "Item"))
}

pub(crate) fn batch_progress(loc: Locale, ratio: f32) -> String {
    let pct = (ratio.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("{} {pct}%", pick_for(loc, "总进度", "Overall"))
}

/// 获取 macOS 首选语言列表（原生 `NSLocale.preferredLanguages`，兼容单应用语言覆盖）。
/// 失败或无 GUI 上下文时回退核心层探测。
pub fn system_preferred_languages() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::CStr;
        use std::os::raw::c_char;

        use objc2::msg_send;
        use objc2::rc::autoreleasepool;
        use objc2::runtime::{AnyClass, AnyObject};

        let detected = autoreleasepool(|_| {
            let Some(cls) = AnyClass::get(c"NSLocale") else {
                return Vec::new();
            };
            unsafe {
                let langs: *mut AnyObject = msg_send![cls, preferredLanguages];
                if langs.is_null() {
                    return Vec::new();
                }
                let count: usize = msg_send![langs, count];
                let mut out = Vec::with_capacity(count);
                for idx in 0..count {
                    let item: *mut AnyObject = msg_send![langs, objectAtIndex: idx];
                    if item.is_null() {
                        continue;
                    }
                    let c_ptr: *const c_char = msg_send![item, UTF8String];
                    if c_ptr.is_null() {
                        continue;
                    }
                    if let Ok(s) = CStr::from_ptr(c_ptr).to_str() {
                        let trimmed = s.trim();
                        if !trimmed.is_empty() {
                            out.push(trimmed.to_string());
                        }
                    }
                }
                out
            }
        });
        if !detected.is_empty() {
            return detected;
        }
    }
    appcycle_core::i18n::detect_fallback_system_languages()
}

/// 依据当前用户设置与系统首选语言列表同步全局活动语言。
pub fn sync_locale(setting: AppLanguage) -> Locale {
    appcycle_core::i18n::sync_active_locale(setting, &system_preferred_languages())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_and_overall_progress_have_distinct_labels() {
        assert_eq!(item_progress(Locale::En, 0.46), "Item 46%");
        assert_eq!(item_progress(Locale::ZhHans, 0.475), "本项 48%");
        assert_eq!(batch_progress(Locale::En, 0.23), "Overall 23%");
        assert_eq!(batch_progress(Locale::ZhHans, 1.0), "总进度 100%");
    }

    #[test]
    fn language_autonyms_stay_readable_in_both_locales() {
        for loc in [Locale::ZhHans, Locale::En] {
            assert_eq!(
                settings::language_option_label(AppLanguage::ZhHans, loc),
                "简体中文"
            );
            assert_eq!(
                settings::language_option_label(AppLanguage::En, loc),
                "English"
            );
        }
        assert_eq!(
            settings::language_option_label(AppLanguage::System, Locale::ZhHans),
            "跟随系统"
        );
        assert_eq!(
            settings::language_option_label(AppLanguage::System, Locale::En),
            "Follow System"
        );
    }

    #[test]
    fn english_plurals_and_formatted_strings_are_natural() {
        assert_eq!(shell::popover_app_count(Locale::En, 1), "1 app");
        assert_eq!(shell::popover_app_count(Locale::En, 12), "12 apps");
        assert_eq!(shell::popover_app_count(Locale::ZhHans, 12), "12 款");

        assert_eq!(shell::popover_updates_title(Locale::En, 1), "Updates (1)");
        assert_eq!(shell::popover_updates_title(Locale::En, 3), "Updates (3)");
        assert_eq!(
            shell::popover_updates_title(Locale::ZhHans, 3),
            "待更新软件 (3 项)"
        );

        assert_eq!(
            shell::notif_updates_title(Locale::En, 1),
            "1 update available"
        );
        assert_eq!(
            shell::notif_updates_title(Locale::En, 4),
            "4 updates available"
        );
        assert_eq!(
            shell::notif_updates_title(Locale::ZhHans, 4),
            "发现 4 项软件更新"
        );

        assert_eq!(
            settings::clear_icon_cache_toast(Locale::En, 1),
            "Cleared 1 cached icon"
        );
        assert_eq!(
            settings::clear_icon_cache_toast(Locale::En, 5),
            "Cleared 5 cached icons"
        );
        assert_eq!(
            settings::clear_icon_cache_toast(Locale::ZhHans, 5),
            "已清理 5 个缓存图标文件"
        );

        assert_eq!(
            shell::smart_delete_banner(Locale::En, "Slack", 1, "12 MB"),
            "SmartDelete: Slack was removed — 1 residual found (12 MB)"
        );
        assert_eq!(
            shell::smart_delete_banner(Locale::En, "Slack", 3, "12 MB"),
            "SmartDelete: Slack was removed — 3 residuals found (12 MB)"
        );
    }

    #[test]
    fn key_shell_and_settings_labels_are_non_empty() {
        for loc in [Locale::ZhHans, Locale::En] {
            assert!(!shell::menu_quit(loc).is_empty());
            assert!(!shell::tray_open_app(loc).is_empty());
            assert!(!shell::tray_updates_label(loc, 0).is_empty());
            assert!(!shell::tray_updates_label(loc, 2).is_empty());
            assert!(!shell::nav_apps(loc).is_empty());
            assert!(!shell::nav_settings(loc).is_empty());
            assert!(!settings::page_title(loc).is_empty());
            assert!(!settings::language_title(loc).is_empty());
            assert!(!settings::disable_trash_title(loc).is_empty());
        }
    }
}
