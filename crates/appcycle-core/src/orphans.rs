use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::fs_utils::{age_from_path, dir_size_bounded, home_dir, shorten_home};
use crate::models::{AppEntry, CleanupItem, CleanupKind};

/// 孤儿残留最小体积门槛（512 KB），忽略极小配置碎片。
const MIN_ORPHAN_SIZE_BYTES: u64 = 512 * 1024;
/// 近期活跃保护阈值（天）：最近 3 天内仍有写入的目录大概率仍被后台服务/插件/CLI 使用，宁可漏报绝不误报。
const MIN_ORPHAN_AGE_DAYS: u32 = 3;

/// 常见系统、驱动、开发环境或共用运行时目录关键词（全小写，宁可漏报绝不误报）。
const SAFE_VENDOR_PREFIXES: &[&str] = &[
    "com.apple.",
    "apple",
    "group.com.apple.",
    "group.apple.",
    "com.google.keystone",
    "com.google.softwareupdate",
    "com.microsoft.autoupdate",
    "com.microsoft.oneauth",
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
    "mobilesync",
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

/// 第三方共享 SDK / 崩溃上报 / 更新框架容器目录：绝不将根目录判为孤儿，而是向下穿透一层按子目录校验归属。
const SHARED_SDK_CONTAINERS: &[&str] = &[
    "com.bugsnag.bugsnag",
    "com.plausiblelabs.crashreporter.data",
    "io.sentry.",
    "com.sentry.",
    "com.amplitude.",
    "com.mixpanel.",
    "org.sparkle-project.",
    "com.paddle.",
    "com.devmate.",
    "com.crashlytics.",
    "com.hockeyapp.",
    "com.microsoft.appcenter",
    "com.datadoghq.",
    "com.firebase.",
    "com.electron.",
    "com.github.electron.",
    "org.chromium.",
];

/// 公共代码托管平台或超大生态厂商的二段域名：不用于“按二段厂商名一刀切豁免”，避免装了一个同前缀软件就漏报其他已卸载软件。
const GENERIC_VENDOR_SEGMENTS: &[&str] = &[
    "github",
    "gitlab",
    "google",
    "microsoft",
    "apple",
    "tencent",
    "bytedance",
    "alibaba",
    "baidu",
    "mozilla",
    "adobe",
    "jetbrains",
    "electron",
    "chromium",
    "apache",
    "eclipse",
    "freedesktop",
    "sourceforge",
    "vercel",
    "cloudflare",
    "amazon",
    "meta",
    "facebook",
    "oracle",
    "ibm",
    "intel",
    "nvidia",
    "open-source",
    "opensource",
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

fn is_shared_sdk_container(lower_name: &str) -> bool {
    SHARED_SDK_CONTAINERS
        .iter()
        .any(|p| lower_name == *p || lower_name.starts_with(p))
}

/// 活跃/已安装资产索引：聚合主应用、内嵌伴生组件、系统扩展/输入法及活跃 LaunchAgents/Daemons。
#[derive(Default)]
struct ActiveBundleIndex {
    tokens: HashSet<String>,
    vendors: HashSet<String>,
}

impl ActiveBundleIndex {
    fn insert_bundle_id(&mut self, bid: &str) {
        let lower = bid.trim().to_lowercase();
        if lower.is_empty() {
            return;
        }
        self.tokens.insert(lower.clone());
        let parts: Vec<&str> = lower.split('.').collect();
        if parts.len() >= 2 && parts[1].len() >= 3 && !GENERIC_VENDOR_SEGMENTS.contains(&parts[1]) {
            self.vendors.insert(parts[1].to_string());
        }
    }

    fn insert_name(&mut self, name: &str) {
        let lower = name.trim().to_lowercase();
        if lower.len() >= 3 {
            self.tokens.insert(lower.clone());
            let compact = lower.replace(' ', "");
            if compact.len() >= 3 {
                self.tokens.insert(compact);
            }
        }
    }

    fn matches(&self, lower_candidate: &str) -> bool {
        let belongs = self.tokens.iter().any(|tok| {
            lower_candidate == *tok
                || lower_candidate.starts_with(&format!("{}.", tok))
                || tok.starts_with(&format!("{}.", lower_candidate))
                || (tok.len() >= 5 && lower_candidate.contains(tok))
        });
        if belongs {
            return true;
        }
        let parts: Vec<&str> = lower_candidate.split('.').collect();
        parts.len() >= 2 && self.vendors.contains(parts[1])
    }
}

fn read_bundle_id_from_dir(bundle_dir: &Path) -> Option<String> {
    let plist_path = bundle_dir.join("Contents/Info.plist");
    let val = plist::Value::from_file(&plist_path).ok()?;
    let bid = val
        .as_dictionary()?
        .get("CFBundleIdentifier")?
        .as_string()?
        .trim();
    if bid.is_empty() {
        None
    } else {
        Some(bid.to_string())
    }
}

fn collect_bundles_in_dir(dir: &Path, index: &mut ActiveBundleIndex) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(bid) = read_bundle_id_from_dir(&path) {
            index.insert_bundle_id(&bid);
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            index.insert_name(stem);
        }
    }
}

fn collect_embedded_bundles(app_path: &Path, index: &mut ActiveBundleIndex) {
    for sub in [
        "Contents/Library/LoginItems",
        "Contents/PlugIns",
        "Contents/Helpers",
        "Contents/XPCServices",
    ] {
        let dir = app_path.join(sub);
        if dir.is_dir() {
            collect_bundles_in_dir(&dir, index);
        }
    }
}

fn collect_launch_plists(dir: &Path, index: &mut ActiveBundleIndex) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("plist") {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            index.insert_bundle_id(stem);
        }
        if let Ok(val) = plist::Value::from_file(&path)
            && let Some(label) = val
                .as_dictionary()
                .and_then(|d| d.get("Label"))
                .and_then(|v| v.as_string())
        {
            index.insert_bundle_id(label);
        }
    }
}

fn build_active_bundle_index(installed_apps: &[AppEntry], home: &Path) -> ActiveBundleIndex {
    let mut index = ActiveBundleIndex::default();
    for app in installed_apps {
        index.insert_bundle_id(&app.bundle_id);
        index.insert_name(&app.name);
        let app_path = Path::new(&app.path);
        if app_path.is_dir() {
            collect_embedded_bundles(app_path, &mut index);
        }
    }

    // 扫描非 /Applications 的系统与用户级组件（输入法、偏好设置面板、QuickLook、音频插件等）
    let lib = home.join("Library");
    let extra_bundle_dirs = [
        PathBuf::from("/Library/Input Methods"),
        lib.join("Input Methods"),
        PathBuf::from("/Library/PreferencePanes"),
        lib.join("PreferencePanes"),
        PathBuf::from("/Library/QuickLook"),
        lib.join("QuickLook"),
        PathBuf::from("/Library/Screen Savers"),
        lib.join("Screen Savers"),
        PathBuf::from("/Library/Spotlight"),
        lib.join("Spotlight"),
        PathBuf::from("/Library/Internet Plug-Ins"),
        lib.join("Internet Plug-Ins"),
        PathBuf::from("/Library/Audio/Plug-Ins/HAL"),
        PathBuf::from("/Library/Audio/Plug-Ins/Components"),
        PathBuf::from("/Library/Audio/Plug-Ins/VST3"),
        PathBuf::from("/Applications/Utilities"),
        PathBuf::from("/System/Applications"),
    ];
    for dir in &extra_bundle_dirs {
        collect_bundles_in_dir(dir, &mut index);
    }

    // 活跃 LaunchAgents / LaunchDaemons 的 Label 也视为活跃资产
    for dir in [
        lib.join("LaunchAgents"),
        PathBuf::from("/Library/LaunchAgents"),
        PathBuf::from("/Library/LaunchDaemons"),
    ] {
        collect_launch_plists(&dir, &mut index);
    }

    index
}

fn is_orphan_candidate_name(lower: &str, index: &ActiveBundleIndex) -> bool {
    if is_safe_known_entry(lower) {
        return false;
    }
    // 仅将形如反向域名（至少 2 个点，例如 com.company.app）的条目视为可靠孤儿候选
    if lower.matches('.').count() < 2 {
        return false;
    }
    !index.matches(lower)
}

fn push_if_orphan_path(
    path: &Path,
    display_name: &str,
    category: &str,
    seen: &mut HashSet<String>,
    next_id: &mut usize,
    orphans: &mut Vec<CleanupItem>,
) {
    let short = shorten_home(path);
    if !seen.insert(short.clone()) {
        return;
    }
    let (age_days, age_label) = age_from_path(path);
    if age_days < MIN_ORPHAN_AGE_DAYS {
        return;
    }
    let size_bytes = dir_size_bounded(path, 5_000);
    if size_bytes < MIN_ORPHAN_SIZE_BYTES {
        return;
    }
    orphans.push(CleanupItem {
        id: *next_id,
        name: match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("疑似残留：{} ({})", display_name, category),
            crate::i18n::Locale::En => {
                format!("Suspected leftover: {} ({})", display_name, category)
            }
        },
        path: short,
        kind: CleanupKind::Orphan,
        size_bytes,
        age_label,
        // 保守策略：孤儿残留默认不自动勾选，由用户确认后清理
        selected: false,
    });
    *next_id += 1;
}

/// 扫描 `~/Library/` 下疑似已卸载应用遗留的孤儿残留目录/文件。
/// 策略：**保守精准（宁可漏报，绝不误报）**：
/// - 交叉核验已安装应用、应用内嵌伴生组件、系统/用户输入法与扩展、活跃 LaunchAgents/Daemons；
/// - 共享 SDK 容器（如 Bugsnag/Sentry/CrashReporter）绝不误报根目录，而是向下穿透一层按子目录校验；
/// - 过滤最近 3 天内仍有写入的活跃目录与小于 512 KB 的碎片。
pub fn scan_orphan_residuals(installed_apps: &[AppEntry], base_id: usize) -> Vec<CleanupItem> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let index = build_active_bundle_index(installed_apps, &home);
    let lib = home.join("Library");
    let scan_dirs = [
        ("Caches", lib.join("Caches")),
        ("Application Support", lib.join("Application Support")),
        (
            "Saved Application State",
            lib.join("Saved Application State"),
        ),
        ("HTTPStorages", lib.join("HTTPStorages")),
        ("WebKit", lib.join("WebKit")),
    ];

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
            let path: PathBuf = entry.path();

            // 共享 SDK 容器：绝不报根目录，向下穿透一层校验各宿主子目录
            if is_shared_sdk_container(&lower) {
                if path.is_dir()
                    && let Ok(children) = std::fs::read_dir(&path)
                {
                    for child in children.flatten() {
                        let c_name = child.file_name().to_string_lossy().to_string();
                        let c_lower = c_name.to_lowercase();
                        if is_orphan_candidate_name(&c_lower, &index) {
                            let label = format!("{} / {}", fname, c_name);
                            push_if_orphan_path(
                                &child.path(),
                                &label,
                                category,
                                &mut seen,
                                &mut next_id,
                                &mut orphans,
                            );
                        }
                    }
                }
                continue;
            }

            if !is_orphan_candidate_name(&lower, &index) {
                continue;
            }

            push_if_orphan_path(
                &path,
                &fname,
                category,
                &mut seen,
                &mut next_id,
                &mut orphans,
            );
        }
    }

    orphans.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    orphans.truncate(40);
    orphans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_index_protects_input_methods_and_independent_vendors_without_over_exempting_github() {
        let mut index = ActiveBundleIndex::default();
        index.insert_bundle_id("com.bytedance.inputmethod.doubaoime");
        index.insert_bundle_id("com.nssurge.surge-mac");
        index.insert_bundle_id("io.github.activeapp");

        // 已安装的输入法与独立厂商伴生目录绝不误判为孤儿
        assert!(!is_orphan_candidate_name(
            "com.bytedance.inputmethod.doubaoime",
            &index
        ));
        assert!(!is_orphan_candidate_name(
            "com.nssurge.surge-dashboard",
            &index
        ));

        // 公共托管域 io.github.* 不因装了一个开源软件就豁免其他已卸载软件
        assert!(!is_orphan_candidate_name("io.github.activeapp", &index));
        assert!(is_orphan_candidate_name("io.github.removedapp", &index));
    }

    #[test]
    fn shared_sdk_containers_and_lowercase_mobilesync_are_recognized() {
        assert!(is_shared_sdk_container("com.bugsnag.bugsnag"));
        assert!(is_shared_sdk_container("io.sentry.crash"));
        assert!(is_shared_sdk_container("org.sparkle-project.sparkle"));
        assert!(!is_shared_sdk_container("com.example.oldapp"));

        assert!(is_safe_known_entry("mobilesync"));
        assert!(is_safe_known_entry("com.google.softwareupdate"));
    }

    #[test]
    fn recent_directories_are_protected_from_orphan_flagging() {
        let tmp = std::env::temp_dir().join(format!(
            "appcycle-orphan-recent-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create temp dir");
        std::fs::write(tmp.join("blob.bin"), vec![0u8; 600 * 1024]).expect("write blob");

        let mut seen = HashSet::new();
        let mut next_id = 1;
        let mut orphans = Vec::new();
        push_if_orphan_path(
            &tmp,
            "com.example.freshapp",
            "Caches",
            &mut seen,
            &mut next_id,
            &mut orphans,
        );
        let _ = std::fs::remove_dir_all(&tmp);

        // 刚创建的目录（age_days == 0 < 3）必须被保护
        assert!(orphans.is_empty());
    }
}
