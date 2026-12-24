use std::collections::HashSet;
use std::path::PathBuf;

use crate::fs_utils::{
    age_from_path, allocated_file_bytes, dir_size_bounded, home_dir, shorten_home,
};
use crate::models::{CleanupItem, CleanupKind};

const MIN_KNOWN_CACHE_BYTES: u64 = 5 * 1024 * 1024;
const MIN_DYNAMIC_CACHE_BYTES: u64 = 10 * 1024 * 1024;

/// 全面扫描可安全清理的目录：已知开发/包管理缓存、动态 `~/Library/Caches` 与 `~/.cache` 大目录、日志及 `~/Downloads` 安装包。
pub fn scan_cleanup_items(include_dev_caches: bool, include_installers: bool) -> Vec<CleanupItem> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();
    let mut next_id = 1usize;

    let mut known_caches: Vec<(&str, PathBuf, bool)> = vec![
        (
            "Xcode DerivedData 编译缓存",
            home.join("Library/Developer/Xcode/DerivedData"),
            false,
        ),
        (
            "Xcode CoreSimulator 缓存",
            home.join("Library/Developer/CoreSimulator/Caches"),
            false,
        ),
        (
            "Homebrew 下载缓存",
            home.join("Library/Caches/Homebrew"),
            false,
        ),
        ("系统应用日志 (Logs)", home.join("Library/Logs"), false),
    ];

    if include_dev_caches {
        known_caches.extend([
            (
                "CocoaPods 缓存",
                home.join("Library/Caches/CocoaPods"),
                false,
            ),
            (
                "Go 编译缓存 (go-build)",
                home.join("Library/Caches/go-build"),
                false,
            ),
            ("Go 模块缓存 (go/pkg/mod)", home.join("go/pkg/mod"), false),
            (
                "gopls 语言服务缓存",
                home.join("Library/Caches/gopls"),
                false,
            ),
            (
                "staticcheck 分析缓存",
                home.join("Library/Caches/staticcheck"),
                false,
            ),
            (
                "golangci-lint 缓存",
                home.join("Library/Caches/golangci-lint"),
                false,
            ),
            (
                "Rust Cargo 下载缓存",
                home.join(".cargo/registry/cache"),
                false,
            ),
            (
                "Rust Cargo 源码缓存",
                home.join(".cargo/registry/src"),
                false,
            ),
            (
                "Rust Cargo Git 缓存",
                home.join(".cargo/git/checkouts"),
                false,
            ),
            ("Rustup 下载缓存", home.join(".rustup/downloads"), false),
            ("npm 全局缓存", home.join(".npm/_cacache"), false),
            ("pnpm Store 缓存", home.join("Library/pnpm/store"), false),
            ("pnpm 隐藏缓存", home.join(".pnpm-store"), false),
            ("Yarn 缓存", home.join(".yarn/cache"), false),
            ("Bun 缓存", home.join(".bun/install/cache"), false),
            ("Python uv 缓存", home.join(".cache/uv"), false),
            ("Python pip 缓存", home.join("Library/Caches/pip"), false),
            ("Python pip 缓存 (~/.cache)", home.join(".cache/pip"), false),
            ("Conda 包缓存", home.join(".conda/pkgs"), false),
            ("Gradle 缓存", home.join(".gradle/caches"), false),
            ("Maven 本地仓库缓存", home.join(".m2/repository"), false),
            ("Flutter / Dart Pub 缓存", home.join(".pub-cache"), false),
        ]);
    }

    for (label, path, default_selected) in known_caches {
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() || !seen_paths.insert(path.clone()) {
            continue;
        }
        let size_bytes = dir_size_bounded(&path, 25_000);
        if size_bytes < MIN_KNOWN_CACHE_BYTES {
            continue;
        }
        let (_, age_label) = age_from_path(&path);
        items.push(CleanupItem {
            id: next_id,
            name: label.into(),
            path: shorten_home(&path),
            kind: CleanupKind::Cache,
            size_bytes,
            age_label,
            selected: default_selected,
        });
        next_id += 1;
    }

    // 动态扫描 ~/Library/Caches 与 ~/.cache 中未命中已知规则的大型缓存目录（>= 10 MB）
    let dynamic_roots = [
        (home.join("Library/Caches"), "应用缓存"),
        (home.join(".cache"), "通用缓存"),
    ];
    for (root, suffix) in dynamic_roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_dir() || seen_paths.contains(&path) {
                continue;
            }
            let raw_name = entry.file_name().to_string_lossy().to_string();
            if should_skip_dynamic_cache(&raw_name) {
                continue;
            }
            let size_bytes = dir_size_bounded(&path, 20_000);
            if size_bytes < MIN_DYNAMIC_CACHE_BYTES {
                continue;
            }
            seen_paths.insert(path.clone());
            let (_, age_label) = age_from_path(&path);
            items.push(CleanupItem {
                id: next_id,
                name: format!("{}（{}）", raw_name, suffix),
                path: shorten_home(&path),
                kind: CleanupKind::Cache,
                size_bytes,
                age_label,
                selected: false,
            });
            next_id += 1;
        }
    }

    // 递归扫描 ~/Downloads、~/Desktop 与 ~/Documents 中的 .dmg / .pkg / .iso / .mpkg 安装包
    // 自动跳过 node_modules / target / testdata / .git 等源码构建目录，避免把测试夹具误报为安装包。
    if include_installers {
        let installer_roots = [
            home.join("Downloads"),
            home.join("Desktop"),
            home.join("Documents"),
        ];
        for root in installer_roots {
            if !root.is_dir() {
                continue;
            }
            collect_installers_recursive(&root, 5, &mut seen_paths, &mut items, &mut next_id);
        }
    }

    // 专项扫描 Xcode 归档/模拟器、Docker/OrbStack 与 AI 本地模型（全部默认不勾选）
    let special = crate::cleanup_special::scan_special_cleanup_items(next_id, &mut seen_paths);
    items.extend(special);

    items.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    items
}

/// 跳过开发构建与测试目录，避免误报 Go/Rust/Node 的测试夹具（如 `testdata/*.pkg`）。
pub fn should_skip_installer_dir(dir_name: &str) -> bool {
    let lower = dir_name.to_lowercase();
    lower.starts_with('.')
        || matches!(
            lower.as_str(),
            "node_modules" | "target" | "dist" | "build" | "vendor" | "testdata" | "__pycache__"
        )
}

fn is_installer_ext(path: &std::path::Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    matches!(ext.as_str(), "dmg" | "pkg" | "iso" | "mpkg")
}

fn collect_installers_recursive(
    dir: &std::path::Path,
    max_depth: usize,
    seen_paths: &mut HashSet<PathBuf>,
    items: &mut Vec<CleanupItem>,
    next_id: &mut usize,
) {
    const MIN_INSTALLER_BYTES: u64 = 50 * 1024;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if max_depth > 0 {
                let name = entry.file_name().to_string_lossy().to_string();
                if !should_skip_installer_dir(&name) {
                    collect_installers_recursive(&path, max_depth - 1, seen_paths, items, next_id);
                }
            }
            continue;
        }
        if !meta.is_file() || !is_installer_ext(&path) {
            continue;
        }
        let size_bytes = allocated_file_bytes(&meta);
        if size_bytes < MIN_INSTALLER_BYTES || !seen_paths.insert(path.clone()) {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("installer")
            .to_string();
        let (_, age_label) = age_from_path(&path);
        items.push(CleanupItem {
            id: *next_id,
            name,
            path: shorten_home(&path),
            kind: CleanupKind::Installer,
            size_bytes,
            age_label,
            selected: false,
        });
        *next_id += 1;
    }
}

/// 跳过自身、临时提权运行时目录与 macOS 受保护系统缓存，避免误清。
pub fn should_skip_dynamic_cache(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.is_empty()
        || lower.starts_with('.')
        || lower.starts_with("com.apple.")
        || lower == "com.appcycle.desktop"
        || lower == "ac_r"
        || lower == "cloudkit"
        || lower == "familycircle"
        || lower == "geoservices"
        || lower == "knowledge"
        || lower == "metadata"
}

/// 将清理项归入清晰的分类折叠组（供 UI 分组与组级全选使用）。
pub fn cleanup_group_label(item: &CleanupItem) -> &'static str {
    match item.kind {
        CleanupKind::Orphan => "孤儿残留",
        CleanupKind::Installer => "安装包",
        CleanupKind::AiModel => "AI 本地模型（高危 · 手动勾选）",
        CleanupKind::Xcode => "Xcode / 模拟器（谨慎）",
        CleanupKind::Container => "Docker / 容器数据（谨慎）",
        CleanupKind::Cache => {
            let p = item.path.to_lowercase();
            let n = item.name.to_lowercase();
            if p.contains("go-build")
                || p.contains("go/pkg")
                || n.contains("gopls")
                || n.contains("staticcheck")
                || n.contains("golangci")
            {
                "Go 工具链缓存"
            } else if p.contains(".cargo") || p.contains(".rustup") {
                "Rust 工具链缓存"
            } else if p.contains(".npm")
                || p.contains("pnpm")
                || p.contains(".yarn")
                || p.contains(".bun")
            {
                "Node 前端缓存"
            } else if p.contains("/uv") || p.contains("pip") || p.contains("conda") {
                "Python / 数据科学"
            } else if p.contains(".gradle")
                || p.contains(".m2")
                || p.contains(".pub-cache")
                || p.contains("cocoapods")
            {
                "Java / 移动端缓存"
            } else if p.contains("xcode")
                || p.contains("coresimulator")
                || p.contains("homebrew")
                || p.contains("library/logs")
            {
                "Xcode / 系统 / Homebrew"
            } else {
                "浏览器与应用缓存"
            }
        }
    }
}

/// 识别即时通讯软件缓存（清理前应提示先退出应用，且自动清理必须排除）。
pub fn is_messaging_cache(path: &str, name: &str) -> bool {
    let hay = format!("{} {}", path, name).to_lowercase();
    if hay.ends_with(".dmg")
        || hay.ends_with(".pkg")
        || hay.ends_with(".iso")
        || hay.ends_with(".mpkg")
    {
        return false;
    }
    [
        "wechat",
        "xinwechat",
        "wechatwork",
        "com.tencent.qq",
        "tencent",
        "telegram",
        "dingtalk",
        "lark",
        "feishu",
        "slack",
        "discord",
        "whatsapp",
        "signal",
    ]
    .iter()
    .any(|kw| hay.contains(kw))
}

/// 校验清理路径是否严格位于允许的根目录之下，且不包含 `..` 越界段。
pub fn is_safe_cleanup_path(short_or_abs_path: &str) -> bool {
    if short_or_abs_path.trim().is_empty() || short_or_abs_path.contains("..") {
        return false;
    }
    let normalized = short_or_abs_path.to_lowercase();
    if let Some(home) = home_dir() {
        let home_lower = home.to_string_lossy().to_lowercase();
        let rel = if let Some(r) = normalized.strip_prefix("~/") {
            r
        } else if let Some(r) = normalized.strip_prefix(&format!("{}/", home_lower)) {
            r
        } else {
            return false;
        };
        let child_only_prefixes = [
            "library/caches",
            "library/application support",
            "library/containers",
            "library/group containers",
            "library/preferences",
            "library/saved application state",
            "library/httpstorages",
            "library/webkit",
            ".cache",
            ".cargo/registry",
            "downloads",
        ];
        let exact_or_child_prefixes = [
            "library/logs",
            "library/developer/xcode/deriveddata",
            "library/developer/xcode/archives",
            "library/developer/xcode/ios devicesupport",
            "library/developer/coresimulator/caches",
            "library/developer/coresimulator/devices",
            "library/pnpm/store",
            ".cargo/git/checkouts",
            ".rustup/downloads",
            ".npm/_cacache",
            ".pnpm-store",
            ".yarn/cache",
            ".bun/install/cache",
            ".conda/pkgs",
            ".gradle/caches",
            ".m2/repository",
            ".pub-cache",
            "go/pkg/mod",
            ".ollama/models/blobs",
            ".lmstudio/models",
            ".orbstack/data",
            ".docker/buildx",
        ];
        let rel_trimmed = rel.trim_end_matches('/');
        if (rel_trimmed.starts_with("documents/") || rel_trimmed.starts_with("desktop/"))
            && (rel_trimmed.ends_with(".dmg")
                || rel_trimmed.ends_with(".pkg")
                || rel_trimmed.ends_with(".iso")
                || rel_trimmed.ends_with(".mpkg"))
        {
            return true;
        }
        let is_child_match = child_only_prefixes.iter().any(|p| {
            rel_trimmed
                .strip_prefix(p)
                .is_some_and(|rest| rest.starts_with('/') && rest.len() > 1)
        });
        let is_exact_or_child_match = exact_or_child_prefixes.iter().any(|p| {
            rel_trimmed == *p
                || rel_trimmed
                    .strip_prefix(p)
                    .is_some_and(|rest| rest.starts_with('/'))
        });
        return (is_child_match || is_exact_or_child_match)
            && !rel_trimmed.contains("com.appcycle.desktop")
            && !rel_trimmed.contains("com.apple.");
    }
    false
}

/// 拦截不含 `com.apple.` 的 macOS 核心系统配置与日志路径（防止误删网络/身份/音频配置）。
fn is_blocked_system_subpath(lower_trimmed: &str) -> bool {
    const BLOCKED_SUBPATHS: &[&str] = &[
        "/library/preferences/systemconfiguration",
        "/library/preferences/opendirectory",
        "/library/preferences/directoryservice",
        "/library/preferences/audio",
        "/library/preferences/logging",
        "/library/preferences/com.apple.",
        "/library/application support/apple",
        "/library/application support/crashreporter",
        "/library/logs/diagnosticreports",
        "/.globalpreferences",
    ];
    lower_trimmed.contains("com.apple.")
        || lower_trimmed.contains("com.appcycle.desktop")
        || BLOCKED_SUBPATHS.iter().any(|b| lower_trimmed.contains(b))
}

fn canonicalize_fail_closed(path: &std::path::Path) -> Option<PathBuf> {
    if std::fs::symlink_metadata(path).is_ok() {
        return path.canonicalize().ok();
    }
    let mut missing = Vec::new();
    let mut cur = path;
    while std::fs::symlink_metadata(cur).is_err() {
        let name = cur.file_name()?;
        missing.push(name.to_os_string());
        cur = cur.parent()?;
    }
    let mut resolved = cur.canonicalize().ok()?;
    for part in missing.into_iter().rev() {
        resolved.push(part);
    }
    Some(resolved)
}

/// 运行期清理目标校验（手动与自动清理共用）：
/// 除白名单前缀校验外，严格拒绝符号链接、系统关键偏好路径，且规范化失败时 Fail-Closed 拒绝。
pub fn is_safe_cleanup_target(short_or_abs_path: &str) -> bool {
    if !is_safe_cleanup_path(short_or_abs_path) {
        return false;
    }
    let full = crate::fs_utils::expand_home(short_or_abs_path);
    let full_low = full
        .to_string_lossy()
        .to_lowercase()
        .trim_end_matches('/')
        .to_string();
    if is_blocked_system_subpath(&full_low) || crate::trash::is_protected_path(&full) {
        return false;
    }
    if let Ok(meta) = std::fs::symlink_metadata(&full)
        && meta.file_type().is_symlink()
    {
        return false;
    }
    let Some(canon) = canonicalize_fail_closed(&full) else {
        return false;
    };
    let canon_str = canon.to_string_lossy();
    let canon_low = canon_str.to_lowercase();
    is_safe_cleanup_path(&canon_str)
        && !is_blocked_system_subpath(canon_low.trim_end_matches('/'))
        && !crate::trash::is_protected_path(&canon)
}

/// 校验应用关联残留删除路径（用于清理缓存、重置与卸载，防 `snapshot_cache.json` 篡改误删）。
pub fn is_safe_residual_target(short_or_abs_path: &str) -> bool {
    if short_or_abs_path.trim().is_empty()
        || short_or_abs_path.contains("..")
        || short_or_abs_path
            .chars()
            .any(|c| matches!(c, '\0' | '\r' | '\n'))
    {
        return false;
    }
    let full = crate::fs_utils::expand_home(short_or_abs_path);
    let full_low = full
        .to_string_lossy()
        .to_lowercase()
        .trim_end_matches('/')
        .to_string();
    if is_blocked_system_subpath(&full_low) || crate::trash::is_protected_path(&full) {
        return false;
    }
    if let Ok(meta) = std::fs::symlink_metadata(&full)
        && meta.file_type().is_symlink()
    {
        return false;
    }
    let check_boundary = |p: &std::path::Path| -> bool {
        let low = p.to_string_lossy().to_lowercase();
        let trimmed = low.trim_end_matches('/');
        if is_blocked_system_subpath(trimmed) {
            return false;
        }
        let sys_roots = [
            "/library/application support/",
            "/library/caches/",
            "/library/preferences/",
            "/library/logs/",
        ];
        if sys_roots
            .iter()
            .any(|r| trimmed.strip_prefix(r).is_some_and(|rest| !rest.is_empty()))
        {
            return true;
        }
        if let Some(home) = home_dir() {
            let h_low = home
                .to_string_lossy()
                .to_lowercase()
                .trim_end_matches('/')
                .to_string();
            let user_extra_roots = [
                format!("{}/library/launchagents/", h_low),
                format!("{}/library/application scripts/", h_low),
                format!("{}/library/cookies/", h_low),
            ];
            if user_extra_roots.iter().any(|r| {
                trimmed
                    .strip_prefix(r.as_str())
                    .is_some_and(|rest| !rest.is_empty())
            }) {
                return true;
            }
        }
        false
    };
    if is_safe_cleanup_target(short_or_abs_path) {
        return true;
    }
    if !check_boundary(&full) {
        return false;
    }
    let Some(canon) = canonicalize_fail_closed(&full) else {
        return false;
    };
    !crate::trash::is_protected_path(&canon) && check_boundary(&canon)
}

/// 检查清理项是否对应某款正在运行的应用（仅对缓存目录生效，安装包与孤儿残留不误判）。
pub fn matches_running_app(item: &CleanupItem, running_apps: &[(String, String)]) -> bool {
    if item.kind != CleanupKind::Cache {
        return false;
    }
    let p_low = item.path.to_lowercase();
    let n_low = item.name.to_lowercase();
    for (app_name, bundle_id) in running_apps {
        let bid_low = bundle_id.to_lowercase();
        let an_low = app_name.to_lowercase();
        if bid_low.len() >= 6 && p_low.contains(&bid_low) {
            return true;
        }
        if an_low.len() >= 5 && (p_low.contains(&an_low) || n_low.starts_with(&an_low)) {
            return true;
        }
    }
    false
}

/// 判断清理项是否满足「无人值守自动安全清理」条件：
/// 仅允许合法缓存路径，严格排除孤儿残留、下载安装包、通讯软件缓存、运行中应用与符号链接。
pub fn is_safe_for_auto_clean(item: &CleanupItem, running_apps: &[(String, String)]) -> bool {
    if item.kind != CleanupKind::Cache {
        return false;
    }
    if !is_safe_cleanup_target(&item.path) || is_messaging_cache(&item.path, &item.name) {
        return false;
    }
    if matches_running_app(item, running_apps) {
        return false;
    }
    true
}
