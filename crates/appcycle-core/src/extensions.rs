use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::fs_utils::{expand_home, home_dir, shorten_home};
use crate::i18n::{Locale, current_locale};
use crate::i18n_core;
use crate::models::AppEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExtensionKind {
    SystemExtension,
    AppPlugin,
    QuickLookOrSpotlight,
    InputMethod,
    BrowserExtension,
}

impl ExtensionKind {
    pub fn label_for(self, locale: Locale) -> &'static str {
        i18n_core::extension_kind_label(self, locale)
    }

    pub fn label(self) -> &'static str {
        self.label_for(current_locale())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtensionStateTone {
    Active,
    Enabled,
    Neutral,
    Disabled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionItem {
    pub id: usize,
    pub kind: ExtensionKind,
    pub name: String,
    pub identifier: String,
    pub version: String,
    pub state: String,
    pub host_app: Option<String>,
    pub host_bundle_id: Option<String>,
    pub path: Option<String>,
    #[serde(default)]
    pub icon_png_path: Option<PathBuf>,
    #[serde(default)]
    pub orphan_residual: bool,
}

impl ExtensionItem {
    /// 仅独立插件目录（QuickLook / Spotlight / Input Methods 白名单直接子项）允许一键移除，
    /// 避免直接破坏宿主 `.app` 内部签名或浏览器内部目录。
    pub fn is_removable(&self) -> bool {
        self.path
            .as_deref()
            .is_some_and(|p| is_removable_standalone_extension_path(&expand_home(p)))
    }

    /// 是否属于 `/Library/...` 系统级插件（移除时需走 5 分钟会话级临时管理员通道）。
    pub fn is_system_scope(&self) -> bool {
        self.path
            .as_deref()
            .is_some_and(|p| p.starts_with("/Library/"))
    }
    /// 将底层英文/符号状态转为用户易读的状态标签与语义色阶。
    pub fn state_display_for(&self, locale: Locale) -> (String, ExtensionStateTone) {
        i18n_core::extension_state_display(self.kind, &self.state, locale)
    }

    pub fn state_display(&self) -> (String, ExtensionStateTone) {
        self.state_display_for(current_locale())
    }

    /// 缺少真实 PNG 图标时的字母兜底徽章与按分类区分的语义底色。
    pub fn icon_fallback(&self) -> (String, u32) {
        let color = match self.kind {
            ExtensionKind::SystemExtension => 0xd97706,
            ExtensionKind::AppPlugin => 0x2563eb,
            ExtensionKind::BrowserExtension => 0x059669,
            ExtensionKind::InputMethod => 0x7c3aed,
            ExtensionKind::QuickLookOrSpotlight => 0x475569,
        };
        let mut chars = self
            .name
            .chars()
            .filter(|c| c.is_alphanumeric() || !c.is_ascii());
        let text = match (chars.next(), chars.next()) {
            (Some(a), Some(b)) if a.is_ascii() && b.is_ascii() => {
                format!("{}{}", a.to_ascii_uppercase(), b.to_ascii_uppercase())
            }
            (Some(a), _) => a.to_uppercase().to_string(),
            _ => "EX".into(),
        };
        (text, color)
    }
}

/// 解析 `/usr/bin/systemextensionsctl list` 输出。
pub fn parse_system_extensions(raw: &str) -> Vec<ExtensionItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with("---")
            || t.starts_with("enabled")
            || t.ends_with("extension(s)")
        {
            continue;
        }
        // 示例行: `*	*	TEAMID1234	com.vendor.app.sysext (1.2.3/123)	MyExt	[activated enabled]`
        let cols: Vec<&str> = line
            .split('\t')
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .collect();
        if cols.len() < 4 {
            continue;
        }
        let mut idx = 0usize;
        while idx < cols.len() && (cols[idx] == "*" || cols[idx] == "-") {
            idx += 1;
        }
        if idx + 1 >= cols.len() {
            continue;
        }
        let team = cols[idx];
        let id_ver = cols[idx + 1];
        let (identifier, version) = if let Some((id_part, rest)) = id_ver.split_once('(') {
            (
                id_part.trim().to_string(),
                rest.trim_end_matches(')').trim().to_string(),
            )
        } else {
            (id_ver.to_string(), String::new())
        };
        let name = cols
            .get(idx + 2)
            .map(|s| s.to_string())
            .filter(|s| !s.starts_with('['))
            .unwrap_or_else(|| identifier.clone());
        let state = cols
            .iter()
            .rev()
            .find(|c| c.starts_with('['))
            .map(|s| s.trim_matches(&['[', ']'][..]).to_string())
            .unwrap_or_else(|| format!("Team {}", team));

        if !identifier.contains('.') {
            continue;
        }
        // 过滤已被新版替代或卸载后待清理的历史重复条目，仅保留每条 (identifier, version, state) 唯一项
        if state.contains("terminated") || state.contains("uninstalling") {
            continue;
        }
        let dedup_key = format!("{}|{}|{}", identifier.to_lowercase(), version, state);
        if !seen.insert(dedup_key) {
            continue;
        }
        out.push(ExtensionItem {
            id: 0,
            kind: ExtensionKind::SystemExtension,
            name,
            identifier,
            version,
            state,
            host_app: None,
            host_bundle_id: None,
            path: None,
            icon_png_path: None,
            orphan_residual: false,
        });
    }
    out
}

/// 解析 `/usr/bin/pluginkit -mv` 输出（跳过系统 `/System/` 内置插件，只展示第三方扩展）。
pub fn parse_pluginkit_output(raw: &str) -> Vec<ExtensionItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let loc = current_locale();
        let (state_prefix, body) = if let Some(rest) = t.strip_prefix('+') {
            (i18n_core::pluginkit_state_label('+', loc), rest.trim())
        } else if let Some(rest) = t.strip_prefix('-') {
            (i18n_core::pluginkit_state_label('-', loc), rest.trim())
        } else {
            (i18n_core::pluginkit_state_label(' ', loc), t)
        };
        let cols: Vec<&str> = body
            .split('\t')
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .collect();
        if cols.is_empty() {
            continue;
        }
        let id_ver = cols[0];
        let (identifier, version) = if let Some((id_part, rest)) = id_ver.split_once('(') {
            (
                id_part.trim().to_string(),
                rest.trim_end_matches(')').trim().to_string(),
            )
        } else {
            (id_ver.to_string(), String::new())
        };
        if identifier.starts_with("com.apple.") || !identifier.contains('.') {
            continue;
        }
        let path = cols
            .iter()
            .find(|c| c.starts_with('/'))
            .map(|s| s.to_string());
        if path
            .as_deref()
            .is_some_and(|p| p.starts_with("/System/") || p.starts_with("/usr/"))
        {
            continue;
        }
        if !seen.insert(identifier.to_lowercase()) {
            continue;
        }
        let display_name = path
            .as_deref()
            .and_then(|p| Path::new(p).file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or(&identifier)
            .to_string();
        out.push(ExtensionItem {
            id: 0,
            kind: ExtensionKind::AppPlugin,
            name: display_name,
            identifier,
            version,
            state: state_prefix.into(),
            host_app: None,
            host_bundle_id: None,
            path: path.map(|p| shorten_home(Path::new(&p))),
            icon_png_path: None,
            orphan_residual: false,
        });
    }
    out
}

fn scan_bundle_dir(
    dir: &Path,
    kind: ExtensionKind,
    state_label: &str,
    allowed_exts: &[&str],
    out: &mut Vec<ExtensionItem>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if !allowed_exts.iter().any(|a| *a == ext) {
            continue;
        }
        let plist_path = p.join("Contents/Info.plist");
        let Ok(val) = crate::plist_safe::read_plist_value_safe(&plist_path) else {
            continue;
        };
        let Some(dict) = val.as_dictionary() else {
            continue;
        };
        let name = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| i18n_core::fallback_plugin_name(current_locale()))
            .to_string();
        let identifier = dict
            .get("CFBundleIdentifier")
            .and_then(|v| v.as_string())
            .unwrap_or(&name)
            .to_string();
        let version = dict
            .get("CFBundleShortVersionString")
            .and_then(|v| v.as_string())
            .unwrap_or("")
            .to_string();
        let icon_file = dict
            .get("CFBundleIconFile")
            .and_then(|v| v.as_string())
            .or_else(|| dict.get("CFBundleIconName").and_then(|v| v.as_string()));
        if identifier.starts_with("com.apple.") {
            continue;
        }
        let icon_png_path = crate::icon::extract_app_icon(&p, &identifier, icon_file);
        out.push(ExtensionItem {
            id: 0,
            kind,
            name,
            identifier,
            version,
            state: state_label.into(),
            host_app: None,
            host_bundle_id: None,
            path: Some(shorten_home(&p)),
            icon_png_path,
            orphan_residual: false,
        });
    }
}

fn scan_browser_extensions(home: &Path, out: &mut Vec<ExtensionItem>) {
    let browsers = [
        (
            "Chrome",
            "Library/Application Support/Google/Chrome/Default/Extensions",
        ),
        (
            "Edge",
            "Library/Application Support/Microsoft Edge/Default/Extensions",
        ),
        (
            "Brave",
            "Library/Application Support/BraveSoftware/Brave-Browser/Default/Extensions",
        ),
        (
            "Arc",
            "Library/Application Support/Arc/User Data/Default/Extensions",
        ),
    ];
    let mut seen = HashSet::new();
    for (browser, rel) in browsers {
        let root = home.join(rel);
        let Ok(ext_dirs) = std::fs::read_dir(&root) else {
            continue;
        };
        for ext_dir in ext_dirs.flatten() {
            let ext_id = ext_dir.file_name().to_string_lossy().to_string();
            let ext_path = ext_dir.path();
            if ext_id.starts_with('.')
                || !std::fs::symlink_metadata(&ext_path)
                    .is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
            {
                continue;
            }
            let Ok(versions) = std::fs::read_dir(&ext_path) else {
                continue;
            };
            let mut ver_dirs: Vec<PathBuf> = versions
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    std::fs::symlink_metadata(p)
                        .is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
                })
                .collect();
            ver_dirs.sort();
            let Some(ver_dir) = ver_dirs.pop() else {
                continue;
            };
            let manifest_path = ver_dir.join("manifest.json");
            let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
                continue;
            };
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
                continue;
            };
            let raw_name = json
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(&ext_id)
                .to_string();
            let display_name = resolve_chrome_i18n_name(&ver_dir, &raw_name);
            let version = json
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let dedup_key = format!("{}:{}", browser, ext_id);
            if !seen.insert(dedup_key) {
                continue;
            }
            let icon_png_path = resolve_browser_extension_icon(&ver_dir, &json);
            out.push(ExtensionItem {
                id: 0,
                kind: ExtensionKind::BrowserExtension,
                name: display_name,
                identifier: ext_id,
                version,
                state: browser.into(),
                host_app: Some(browser.into()),
                host_bundle_id: None,
                path: Some(shorten_home(&ext_dir.path())),
                icon_png_path,
                orphan_residual: false,
            });
        }
    }
}

pub(crate) fn resolve_chrome_i18n_name_for(
    ver_dir: &Path,
    raw_name: &str,
    locale: Locale,
) -> String {
    let Some(msg_key) = raw_name
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix("__"))
    else {
        return raw_name.to_string();
    };
    let locales = match locale {
        Locale::En => ["en", "en_US", "zh_CN"],
        Locale::ZhHans => ["zh_CN", "en", "en_US"],
    };
    for loc in locales {
        let path = ver_dir.join("_locales").join(loc).join("messages.json");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        if let Some(obj) = json.as_object() {
            for (k, v) in obj {
                if k.eq_ignore_ascii_case(msg_key)
                    && let Some(msg) = v.get("message").and_then(|m| m.as_str())
                    && !msg.trim().is_empty()
                {
                    return msg.trim().to_string();
                }
            }
        }
    }
    raw_name.to_string()
}

fn resolve_chrome_i18n_name(ver_dir: &Path, raw_name: &str) -> String {
    resolve_chrome_i18n_name_for(ver_dir, raw_name, current_locale())
}

/// 从 Chromium 扩展 `manifest.json` 安全解析最大尺寸的本地光栅图标（严格禁止软链与目录穿越）。
pub fn resolve_browser_extension_icon(ver_dir: &Path, json: &serde_json::Value) -> Option<PathBuf> {
    let mut candidates: Vec<(u32, String)> = Vec::new();
    let collect_icon_val = |val: &serde_json::Value, out: &mut Vec<(u32, String)>| {
        if let Some(obj) = val.as_object() {
            for (k, v) in obj {
                if let Some(p) = v.as_str() {
                    let size = k.parse::<u32>().unwrap_or(0);
                    out.push((size, p.to_string()));
                }
            }
        } else if let Some(p) = val.as_str() {
            out.push((64, p.to_string()));
        }
    };
    if let Some(icons) = json.get("icons") {
        collect_icon_val(icons, &mut candidates);
    }
    if let Some(di) = json.get("action").and_then(|a| a.get("default_icon")) {
        collect_icon_val(di, &mut candidates);
    }
    if let Some(di) = json
        .get("browser_action")
        .and_then(|a| a.get("default_icon"))
    {
        collect_icon_val(di, &mut candidates);
    }
    // 优先选择清晰度高（128/96/64/48）的常规光栅图像（PNG/JPG/WebP）
    candidates.sort_by_key(|a| std::cmp::Reverse(a.0));
    let canon_root = std::fs::canonicalize(ver_dir).ok()?;

    for (_, raw_rel) in candidates {
        let rel = raw_rel.trim().trim_start_matches('/');
        if rel.is_empty() || rel.contains('\0') || rel.contains("..") {
            continue;
        }
        let lower = rel.to_lowercase();
        if !(lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".webp"))
        {
            continue;
        }
        let full = ver_dir.join(rel);
        let Ok(meta) = std::fs::symlink_metadata(&full) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        let Ok(canon_full) = std::fs::canonicalize(&full) else {
            continue;
        };
        if canon_full.starts_with(&canon_root) {
            return Some(canon_full);
        }
    }
    None
}

fn known_browser_bundle_id(browser_name: &str) -> Option<&'static str> {
    match browser_name {
        "Chrome" => Some("com.google.Chrome"),
        "Edge" => Some("com.microsoft.edgemac"),
        "Brave" => Some("com.brave.Browser"),
        "Arc" => Some("company.thebrowser.Browser"),
        _ => None,
    }
}

fn link_host_apps(items: &mut [ExtensionItem], apps: &[AppEntry]) {
    for item in items.iter_mut() {
        // 浏览器扩展：关联对应浏览器宿主 Bundle ID，并在无自带扩展图标时回退浏览器图标
        if item.kind == ExtensionKind::BrowserExtension {
            if let Some(ref bname) = item.host_app
                && let Some(target_bid) = known_browser_bundle_id(bname)
                && let Some(app) = apps
                    .iter()
                    .find(|a| a.bundle_id.eq_ignore_ascii_case(target_bid))
            {
                item.host_bundle_id = Some(app.bundle_id.clone());
                if item.icon_png_path.is_none() {
                    item.icon_png_path = app.icon_png_path.clone();
                }
            }
            continue;
        }
        if item.host_app.is_some() {
            continue;
        }
        // 1. 还原 ~ 为绝对路径后按路径组件边界匹配宿主 `.app`
        if let Some(ref p) = item.path {
            let abs_path = expand_home(p);
            if let Some(app) = apps
                .iter()
                .find(|a| abs_path.starts_with(Path::new(&a.path)))
            {
                item.host_app = Some(app.name.clone());
                item.host_bundle_id = Some(app.bundle_id.clone());
                if item.icon_png_path.is_none() {
                    item.icon_png_path = app.icon_png_path.clone();
                }
                continue;
            }
        }
        // 2. Bundle ID 前缀匹配宿主应用（同时支持 `.` 与 `-` 分隔的子扩展命名，如 `<bundle_id>-NetworkMonitor`）
        let id_low = item.identifier.to_lowercase();
        if let Some(app) = apps.iter().find(|a| {
            let bid = a.bundle_id.to_lowercase();
            !bid.is_empty()
                && (id_low == bid
                    || id_low.starts_with(&format!("{}.", bid))
                    || id_low.starts_with(&format!("{}-", bid)))
        }) {
            item.host_app = Some(app.name.clone());
            item.host_bundle_id = Some(app.bundle_id.clone());
            if item.icon_png_path.is_none() {
                item.icon_png_path = app.icon_png_path.clone();
            }
            if item.path.is_none() && item.kind == ExtensionKind::SystemExtension {
                let sysext = Path::new(&app.path)
                    .join("Contents/Library/SystemExtensions")
                    .join(format!("{}.systemextension", item.identifier));
                if sysext.exists() {
                    item.path = Some(shorten_home(&sysext));
                }
            }
        }
        // 3. 若仍缺宿主或图标且路径位于某个 .app bundle 内（含 Apple Silicon iOS WrappedBundle App），
        //    从最外层 .app 自动读取宿主信息并提取图标（走 .icns 或 NSWorkspace Assets.car 兜底）
        if let Some(ref p) = item.path {
            let abs = expand_home(p);
            let outer_app = abs
                .ancestors()
                .filter(|a| a.extension().and_then(|e| e.to_str()) == Some("app"))
                .last();
            if let Some(app_bundle) = outer_app {
                let plist_candidates = [
                    app_bundle.join("Contents/Info.plist"),
                    app_bundle.join("WrappedBundle/Info.plist"),
                    app_bundle.join("Info.plist"),
                ];
                let plist_dict = plist_candidates
                    .iter()
                    .find_map(|cand| crate::plist_safe::read_plist_dict_safe(cand));
                if item.host_app.is_none() {
                    let host_name = plist_dict
                        .as_ref()
                        .and_then(|d| {
                            d.get("CFBundleDisplayName")
                                .or_else(|| d.get("CFBundleName"))
                                .and_then(|v| v.as_string())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                        })
                        .or_else(|| {
                            app_bundle
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .map(str::to_string)
                        });
                    if let Some(hn) = host_name {
                        item.host_app = Some(hn);
                    }
                    if item.host_bundle_id.is_none()
                        && let Some(bid) = plist_dict
                            .as_ref()
                            .and_then(|d| d.get("CFBundleIdentifier"))
                            .and_then(|v| v.as_string())
                    {
                        item.host_bundle_id = Some(bid.to_string());
                    }
                }
                if item.icon_png_path.is_none() {
                    let icon_file = plist_dict.as_ref().and_then(|d| {
                        d.get("CFBundleIconFile")
                            .or_else(|| d.get("CFBundleIconName"))
                            .and_then(|s| s.as_string())
                    });
                    let key = item.host_bundle_id.as_deref().unwrap_or(&item.identifier);
                    item.icon_png_path = crate::icon::extract_app_icon(app_bundle, key, icon_file);
                }
            }
        }
    }
}

/// 扫描全部 macOS 第三方系统扩展、App 插件、QuickLook/Spotlight、输入法与主流浏览器扩展。
pub fn scan_all_extensions(apps: &[AppEntry]) -> Vec<ExtensionItem> {
    let mut items = Vec::new();

    if let Ok(out) = Command::new("/usr/bin/systemextensionsctl")
        .arg("list")
        .output()
        && out.status.success()
    {
        items.extend(parse_system_extensions(&String::from_utf8_lossy(
            &out.stdout,
        )));
    }

    if let Ok(out) = Command::new("/usr/bin/pluginkit").arg("-mv").output()
        && out.status.success()
    {
        items.extend(parse_pluginkit_output(&String::from_utf8_lossy(
            &out.stdout,
        )));
    }

    let loc = current_locale();
    let sys_dirs: Vec<(PathBuf, ExtensionKind, &str, &[&str])> = vec![
        (
            PathBuf::from("/Library/Spotlight"),
            ExtensionKind::QuickLookOrSpotlight,
            i18n_core::bundle_scope_state("sys_spotlight", loc),
            &["mdimporter"],
        ),
        (
            PathBuf::from("/Library/QuickLook"),
            ExtensionKind::QuickLookOrSpotlight,
            i18n_core::bundle_scope_state("sys_quicklook", loc),
            &["qlgenerator"],
        ),
        (
            PathBuf::from("/Library/Input Methods"),
            ExtensionKind::InputMethod,
            i18n_core::bundle_scope_state("sys_im", loc),
            &["app", "bundle"],
        ),
    ];
    for (dir, kind, label, exts) in sys_dirs {
        if dir.is_dir() {
            scan_bundle_dir(&dir, kind, label, exts, &mut items);
        }
    }

    if let Some(home) = home_dir() {
        let user_dirs: [(PathBuf, ExtensionKind, &str, &[&str]); 3] = [
            (
                home.join("Library/Spotlight"),
                ExtensionKind::QuickLookOrSpotlight,
                i18n_core::bundle_scope_state("user_spotlight", loc),
                &["mdimporter"],
            ),
            (
                home.join("Library/QuickLook"),
                ExtensionKind::QuickLookOrSpotlight,
                i18n_core::bundle_scope_state("user_quicklook", loc),
                &["qlgenerator"],
            ),
            (
                home.join("Library/Input Methods"),
                ExtensionKind::InputMethod,
                i18n_core::bundle_scope_state("user_im", loc),
                &["app", "bundle"],
            ),
        ];
        for (dir, kind, label, exts) in user_dirs {
            if dir.is_dir() {
                scan_bundle_dir(&dir, kind, label, exts, &mut items);
            }
        }
        scan_browser_extensions(&home, &mut items);
    }

    link_host_apps(&mut items, apps);
    mark_orphan_extensions(&mut items, apps);
    items.sort_by(|a, b| {
        (a.kind as u8)
            .cmp(&(b.kind as u8))
            .then_with(|| b.orphan_residual.cmp(&a.orphan_residual))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    for (idx, item) in items.iter_mut().enumerate() {
        item.id = idx + 1;
    }
    items
}

pub use crate::extensions_clean::{
    is_removable_standalone_extension_path, mark_orphan_extensions, remove_standalone_extension,
};

/// 统计指定应用关联的系统扩展与插件数量（供应用详情与卸载提示使用）。
pub fn count_extensions_for_app(extensions: &[ExtensionItem], bundle_id: &str) -> usize {
    let bid = bundle_id.to_lowercase();
    if bid.is_empty() {
        return 0;
    }
    extensions
        .iter()
        .filter(|e| {
            let id_low = e.identifier.to_lowercase();
            e.host_bundle_id
                .as_deref()
                .is_some_and(|h| h.eq_ignore_ascii_case(&bid))
                || id_low.starts_with(&format!("{}.", bid))
                || id_low.starts_with(&format!("{}-", bid))
        })
        .count()
}
