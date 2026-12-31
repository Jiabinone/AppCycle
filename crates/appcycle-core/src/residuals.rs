pub mod backup_vault;
pub mod reset;
pub mod uninstall_plan;

use std::collections::HashSet;
use std::path::PathBuf;

use crate::fs_utils::{dir_size_bounded, home_dir, shorten_home};
use crate::models::ResidualFile;

/// `~/Library`（以及深度专业模式下的 `/Library` 等）一级条目内存索引。
/// 一次 `read_dir` 建好，供所有应用并发内存匹配，消除重复 I/O。
pub struct LibraryIndex {
    entries: Vec<(&'static str, bool, bool, String, PathBuf)>,
    deep_pro: bool,
}

impl LibraryIndex {
    pub fn build() -> Self {
        Self::build_with_mode(false)
    }

    pub fn build_with_mode(deep_pro: bool) -> Self {
        let mut entries = Vec::new();

        if let Some(home) = home_dir() {
            let lib = home.join("Library");
            let mut user_dirs: Vec<(&'static str, PathBuf, bool)> = vec![
                ("Caches", lib.join("Caches"), true),
                (
                    "Application Support",
                    lib.join("Application Support"),
                    false,
                ),
                ("Preferences", lib.join("Preferences"), false),
                ("Logs", lib.join("Logs"), true),
                (
                    "Saved Application State",
                    lib.join("Saved Application State"),
                    true,
                ),
                ("Containers", lib.join("Containers"), false),
                ("LaunchAgents", lib.join("LaunchAgents"), false),
            ];

            if deep_pro {
                user_dirs.extend([
                    ("Group Containers", lib.join("Group Containers"), false),
                    (
                        "Application Scripts",
                        lib.join("Application Scripts"),
                        false,
                    ),
                    ("HTTPStorages", lib.join("HTTPStorages"), true),
                    ("WebKit", lib.join("WebKit"), true),
                    ("Cookies", lib.join("Cookies"), true),
                    ("Preferences/ByHost", lib.join("Preferences/ByHost"), false),
                    (
                        "CrashReporter",
                        lib.join("Application Support/CrashReporter"),
                        true,
                    ),
                    (
                        "DiagnosticReports",
                        lib.join("Logs/DiagnosticReports"),
                        true,
                    ),
                ]);
            }

            for (category, dir, is_cache) in user_dirs {
                let Ok(rd) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for e in rd.flatten() {
                    let flower = e.file_name().to_string_lossy().to_lowercase();
                    entries.push((category, is_cache, false, flower, e.path()));
                }
            }
        }

        if deep_pro {
            let sys_dirs: [(&'static str, PathBuf, bool); 4] = [
                (
                    "System Support",
                    PathBuf::from("/Library/Application Support"),
                    false,
                ),
                ("System Caches", PathBuf::from("/Library/Caches"), true),
                (
                    "System Preferences",
                    PathBuf::from("/Library/Preferences"),
                    false,
                ),
                ("System Logs", PathBuf::from("/Library/Logs"), true),
            ];
            for (category, dir, is_cache) in sys_dirs {
                let Ok(rd) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for e in rd.flatten() {
                    let flower = e.file_name().to_string_lossy().to_lowercase();
                    // 系统级目录绝不自动匹配 Apple 核心组件
                    if flower.starts_with("com.apple.") || flower == "apple" {
                        continue;
                    }
                    entries.push((category, is_cache, true, flower, e.path()));
                }
            }
        }

        Self { entries, deep_pro }
    }

    pub fn match_app(&self, app_name: &str, bundle_id: &str, base_id: usize) -> Vec<ResidualFile> {
        let bundle_lower = bundle_id.to_lowercase();
        let name_lower = app_name.to_lowercase();
        let name_compact = name_lower.replace([' ', '-', '_'], "");
        let bid_tail = if self.deep_pro {
            bundle_lower
                .rsplit('.')
                .next()
                .filter(|t| {
                    t.len() >= 5
                        && !matches!(
                            *t,
                            "app"
                                | "mac"
                                | "macos"
                                | "desktop"
                                | "client"
                                | "helper"
                                | "player"
                                | "studio"
                                | "global"
                                | "viewer"
                                | "browser"
                                | "launcher"
                                | "updater"
                                | "cloud"
                        )
                })
                .map(str::to_string)
        } else {
            None
        };

        let mut results = Vec::new();
        let mut seen_paths = HashSet::new();
        let mut next_id = base_id;

        for (category, is_cache, is_system, flower, path) in &self.entries {
            let mut matched = (!bundle_lower.is_empty() && flower.contains(&bundle_lower))
                || (name_lower.len() >= 4
                    && (flower == &name_lower
                        || flower.starts_with(&format!("{}.", name_lower))
                        || flower.starts_with(&format!("{} ", name_lower))));

            if !matched && self.deep_pro {
                let flower_compact = flower.replace([' ', '-', '_'], "");
                if name_compact.len() >= 5 && flower_compact.contains(&name_compact) {
                    matched = true;
                } else if let Some(ref tail) = bid_tail
                    && (flower == tail
                        || flower.starts_with(&format!("{}.", tail))
                        || flower.ends_with(&format!(".{}", tail)))
                {
                    matched = true;
                }
            }

            if !matched {
                continue;
            }
            let short = shorten_home(path);
            if !seen_paths.insert(short.clone()) {
                continue;
            }
            let size_bytes = dir_size_bounded(path, 8_000);
            if size_bytes == 0 {
                continue;
            }

            // 系统级目录与 Group Containers 默认不自动勾选，确保深度模式依然安全可控
            let auto_select = !*is_system
                && *category != "Group Containers"
                && (*is_cache || *category == "Preferences" || *category == "LaunchAgents");

            results.push(ResidualFile {
                id: next_id,
                category: (*category).to_string(),
                path: short,
                size_bytes,
                is_cache: *is_cache,
                selected: auto_select,
                shared_with: Vec::new(),
            });
            next_id += 1;
        }

        // 专项嵌套厂商残留发现（对标 WonderBox v1.2.5：JetBrains 各 IDE、Navicat Premium 精准定位，不误删父级厂商目录）
        for (category, is_cache, full_path) in discover_nested_vendor_paths(app_name, bundle_id) {
            let short = shorten_home(&full_path);
            if !seen_paths.insert(short.clone()) {
                continue;
            }
            let size_bytes = dir_size_bounded(&full_path, 8_000);
            if size_bytes == 0 {
                continue;
            }
            results.push(ResidualFile {
                id: next_id,
                category: category.to_string(),
                path: short,
                size_bytes,
                is_cache,
                selected: false, // 嵌套厂商目录默认需用户确认
                shared_with: Vec::new(),
            });
            next_id += 1;
        }

        results.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
        results
    }
}

/// 专项嵌套厂商残留路径识别：
/// - JetBrains 系列（DataGrip / IntelliJ / RustRover / PyCharm / WebStorm / GoLand / CLion / Rider）
///   匹配 `~/Library/{Application Support,Caches,Logs}/JetBrains/<Product><version>`，绝不选中父级 `JetBrains/`
/// - Navicat Premium 系列：`~/Library/Application Support/PremiumSoft CyberTech/Navicat CC/Navicat Premium`
pub fn discover_nested_vendor_paths(
    app_name: &str,
    bundle_id: &str,
) -> Vec<(&'static str, bool, PathBuf)> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let lower_name = app_name.to_lowercase();
    let lower_bid = bundle_id.to_lowercase();

    // 1. JetBrains 各产品版本目录
    if lower_bid.contains("jetbrains")
        || [
            "datagrip",
            "intellij",
            "rustrover",
            "pycharm",
            "webstorm",
            "goland",
            "clion",
            "rider",
            "phpstorm",
        ]
        .iter()
        .any(|p| lower_name.contains(p))
    {
        let product_prefixes = [
            ("datagrip", "datagrip"),
            ("intellij", "intellijidea"),
            ("rustrover", "rustrover"),
            ("pycharm", "pycharm"),
            ("webstorm", "webstorm"),
            ("goland", "goland"),
            ("clion", "clion"),
            ("rider", "rider"),
            ("phpstorm", "phpstorm"),
        ];
        let matched_prefix = product_prefixes
            .iter()
            .find(|(kw, _)| lower_name.contains(kw) || lower_bid.contains(kw))
            .map(|(_, dir_prefix)| *dir_prefix);
        if let Some(prefix) = matched_prefix {
            let roots = [
                (
                    "Application Support",
                    false,
                    "Library/Application Support/JetBrains",
                ),
                ("Caches", true, "Library/Caches/JetBrains"),
                ("Logs", true, "Library/Logs/JetBrains"),
            ];
            for (cat, is_cache, rel) in roots {
                let jb_dir = home.join(rel);
                if let Ok(entries) = std::fs::read_dir(&jb_dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if !p.is_dir() {
                            continue;
                        }
                        let fname = entry.file_name().to_string_lossy().to_lowercase();
                        if fname.starts_with(prefix) {
                            out.push((cat, is_cache, p));
                        }
                    }
                }
            }
        }
    }

    // 2. Navicat Premium 精准子目录
    if lower_name.contains("navicat premium") || lower_bid.contains("navicatpremium") {
        let navicat_dir = home
            .join("Library/Application Support/PremiumSoft CyberTech/Navicat CC/Navicat Premium");
        if navicat_dir.is_dir() {
            out.push(("Application Support", false, navicat_dir));
        }
    }

    out
}

/// 兼容单应用扫描入口（如 SmartDelete 触发）。
pub fn scan_residuals(app_name: &str, bundle_id: &str, base_id: usize) -> Vec<ResidualFile> {
    LibraryIndex::build().match_app(app_name, bundle_id, base_id)
}
