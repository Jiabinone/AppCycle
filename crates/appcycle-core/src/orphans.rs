use std::collections::HashSet;
use std::path::PathBuf;

use crate::fs_utils::{age_from_path, dir_size_bounded, home_dir, shorten_home};
use crate::models::{AppEntry, CleanupItem, CleanupKind};

/// 常见系统、驱动、开发环境或共用运行时目录关键词（宁可漏报，绝不误报！）
const SAFE_VENDOR_PREFIXES: &[&str] = &[
    "com.apple.",
    "apple",
    "group.com.apple.",
    "group.apple.",
    "com.google.keystone",
    "com.microsoft.autoupdate",
    "homebrew",
    "cocoapods",
    "pip",
    "npm",
    "yarn",
    "pnpm",
    "cargo",
    "rust",
    "node",
    "python",
    "go",
    "jetbrains",
    "knowledge",
    "mobileSync",
    "callhistory",
    "cloudkit",
    "clouddocs",
    "syncservices",
    "addressbook",
    "calendars",
    "contacts",
    "dock",
    "finder",
    "icloud",
    "itunes",
    "mail",
    "messages",
    "safari",
    "siri",
    "spotlight",
    "systempreferences",
    "com.appcycle.",
    "appcycle",
    "geoservices",
    "metadata",
    "configurationprofiles",
    "crashreporter",
    "diagnosticreports",
    "familycircle",
    "fileprovider",
    "homeenergyd",
    "passkit",
    "proactive",
    "screentime",
    "sharing",
    "transparency",
    "trustedpeers",
    "wallpaper",
    "animoji",
    "assistants",
    "corefollowup",
    "differentialprivacy",
    "donotdisturb",
    "faces",
    "identityservices",
    "networkextension",
    "photolibrary",
    "privatecloud",
    "quicklook",
    "reminders",
    "shortcuts",
    "suggestions",
    "trial",
];

fn is_safe_known_entry(lower_name: &str) -> bool {
    if lower_name.starts_with('.') || lower_name.len() < 4 {
        return true;
    }
    if SAFE_VENDOR_PREFIXES
        .iter()
        .any(|p| lower_name == *p || lower_name.starts_with(p))
    {
        return true;
    }
    // 跳过明显的系统/Apple 共享容器 UUID 或纯小写短单词
    if lower_name.starts_with("org.mozilla.")
        || lower_name.starts_with("com.adobe.")
        || lower_name.starts_with("io.branch.")
        || lower_name.contains("shared")
        || lower_name.contains("helper")
        || lower_name.contains("updater")
    {
        return true;
    }
    false
}

/// 扫描 `~/Library/` 下疑似已卸载应用遗留的孤儿残留目录/文件。
/// 策略：**保守精准**，仅匹配反向域名格式（如 `com.foo.bar`）且与当前任何已装应用的 Bundle ID / 名称都不匹配的项。
pub fn scan_orphan_residuals(installed_apps: &[AppEntry], base_id: usize) -> Vec<CleanupItem> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let lib = home.join("Library");
    let scan_dirs = [
        ("Caches", lib.join("Caches")),
        ("Application Support", lib.join("Application Support")),
        (
            "Saved Application State",
            lib.join("Saved Application State"),
        ),
    ];

    let mut installed_tokens: HashSet<String> = HashSet::new();
    let mut installed_vendors: HashSet<String> = HashSet::new();
    for app in installed_apps {
        let bid = app.bundle_id.to_lowercase();
        if !bid.is_empty() {
            installed_tokens.insert(bid.clone());
            // 记录反向域名第二段（厂商名），降低误报率
            let parts: Vec<&str> = bid.split('.').collect();
            if parts.len() >= 2 && parts[1].len() >= 3 {
                installed_vendors.insert(parts[1].to_string());
            }
        }
        let name = app.name.to_lowercase();
        if name.len() >= 3 {
            installed_tokens.insert(name.clone());
            installed_tokens.insert(name.replace(' ', ""));
        }
    }

    let mut orphans = Vec::new();
    let mut seen = HashSet::new();
    let mut next_id = base_id;

    for (category, dir) in scan_dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            let lower = fname
                .to_lowercase()
                .trim_end_matches(".savedstate")
                .to_string();

            if is_safe_known_entry(&lower) {
                continue;
            }
            // 仅将形如反向域名 (至少 2 个点，例如 com.company.app) 的条目视为可靠孤儿候选
            let dot_count = lower.matches('.').count();
            if dot_count < 2 {
                continue;
            }
            // 若匹配到任意已装应用 Bundle ID、名称或同一已知活跃厂商的前缀则跳过
            let belongs_to_installed = installed_tokens.iter().any(|tok| {
                lower == *tok
                    || lower.starts_with(&format!("{}.", tok))
                    || tok.starts_with(&format!("{}.", lower))
                    || (tok.len() >= 5 && lower.contains(tok))
            });
            if belongs_to_installed {
                continue;
            }
            let parts: Vec<&str> = lower.split('.').collect();
            if parts.len() >= 2 && installed_vendors.contains(parts[1]) {
                continue;
            }

            let path: PathBuf = entry.path();
            let short = shorten_home(&path);
            if !seen.insert(short.clone()) {
                continue;
            }
            let size_bytes = dir_size_bounded(&path, 5_000);
            if size_bytes < 512 * 1024 {
                continue;
            }
            let (_, age_label) = age_from_path(&path);
            orphans.push(CleanupItem {
                id: next_id,
                name: match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => format!("疑似残留：{} ({})", fname, category),
                    crate::i18n::Locale::En => {
                        format!("Suspected leftover: {} ({})", fname, category)
                    }
                },
                path: short,
                kind: CleanupKind::Orphan,
                size_bytes,
                age_label,
                // 保守策略：孤儿残留默认不自动勾选，由用户确认后清理
                selected: false,
            });
            next_id += 1;
        }
    }

    orphans.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    orphans.truncate(40);
    orphans
}
