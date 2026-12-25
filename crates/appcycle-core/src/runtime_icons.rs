//! 运行态进程、XPC 服务与系统组件多级图标解析器（带内存 + 磁盘双层缓存，避免返回空白默认通用图标）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use crate::icon::{extract_app_icon, extract_icns_file_to_cache};
use crate::models::AppEntry;
use crate::plist_safe::read_plist_dict_safe;

const MAX_ICON_MEM_CACHE_ENTRIES: usize = 2048;

#[derive(Clone, Default)]
pub(crate) struct BundleIconMeta {
    pub(crate) bundle_id: Option<String>,
    pub(crate) icon_png_path: Option<PathBuf>,
}

static BUNDLE_META_CACHE: LazyLock<Mutex<HashMap<String, BundleIconMeta>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static FALLBACK_ICON_CACHE: LazyLock<Mutex<HashMap<String, Option<PathBuf>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn clear_runtime_icon_memory_cache() {
    let mut g1 = BUNDLE_META_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    g1.clear();
    drop(g1);
    let mut g2 = FALLBACK_ICON_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    g2.clear();
}

/// 判断一个 macOS Bundle（`.app` / `.appex` / `.xpc` / `.service`）是否真正携带自定义图标资源，
/// 防止对无图标系统空壳调用 `NSWorkspace.iconForFile:` 产出千篇一律的空白默认 A 字图标。
fn read_bundle_plist_and_check_custom_icon(
    bundle_path: &Path,
) -> (Option<String>, Option<String>, bool) {
    let plist_candidates = [
        bundle_path.join("Contents/Info.plist"),
        bundle_path.join("WrappedBundle/Info.plist"),
        bundle_path.join("Info.plist"),
    ];
    let dict = plist_candidates
        .iter()
        .find_map(|cand| read_plist_dict_safe(cand));

    let bundle_id = dict
        .as_ref()
        .and_then(|d| d.get("CFBundleIdentifier"))
        .and_then(|v| v.as_string())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let icon_file = dict
        .as_ref()
        .and_then(|d| {
            d.get("CFBundleIconFile")
                .or_else(|| d.get("CFBundleIconName"))
                .and_then(|v| v.as_string())
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let has_cf_bundle_icons = dict
        .as_ref()
        .is_some_and(|d| d.contains_key("CFBundleIcons"));

    let resources = bundle_path.join("Contents/Resources");
    let has_any_icns = std::fs::read_dir(&resources).ok().is_some_and(|entries| {
        entries.flatten().any(|e| {
            e.path()
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("icns"))
        })
    });

    let has_assets_car = std::fs::symlink_metadata(resources.join("Assets.car"))
        .is_ok_and(|m| !m.file_type().is_symlink() && m.is_file());
    let has_assets_car_with_icon_decl =
        has_assets_car && (icon_file.is_some() || has_cf_bundle_icons);

    (
        bundle_id,
        icon_file,
        has_any_icns || has_assets_car_with_icon_decl,
    )
}

/// 提取任意 `.app`（包括 `/System/Library/CoreServices/*.app`、`/Library/Input Methods/*.app`、`~/.Trash/*.app` 等）的 Bundle ID 与真实图标。
pub(crate) fn resolve_bundle_meta_cached(
    bundle_path_str: &str,
    convert_budget: &mut usize,
) -> BundleIconMeta {
    let raw_key = bundle_path_str.trim_end_matches('/');
    {
        let guard = BUNDLE_META_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = guard.get(raw_key) {
            return hit.clone();
        }
    }

    let Ok(bundle_canon) = Path::new(raw_key).canonicalize() else {
        return BundleIconMeta::default();
    };
    let Ok(cmeta) = std::fs::symlink_metadata(&bundle_canon) else {
        return BundleIconMeta::default();
    };
    if cmeta.file_type().is_symlink() || !cmeta.is_dir() {
        return BundleIconMeta::default();
    }
    let canon_key = bundle_canon.to_string_lossy().to_string();
    {
        let guard = BUNDLE_META_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = guard.get(&canon_key) {
            return hit.clone();
        }
    }

    let (bundle_id, icon_file, has_custom_icon) =
        read_bundle_plist_and_check_custom_icon(&bundle_canon);

    if !has_custom_icon {
        let meta = BundleIconMeta {
            bundle_id,
            icon_png_path: None,
        };
        let mut guard = BUNDLE_META_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_ICON_MEM_CACHE_ENTRIES {
            guard.clear();
        }
        guard.insert(canon_key.clone(), meta.clone());
        if raw_key != canon_key {
            guard.insert(raw_key.to_string(), meta.clone());
        }
        return meta;
    }

    if *convert_budget == 0 {
        return BundleIconMeta {
            bundle_id,
            icon_png_path: None,
        };
    }

    // 始终基于 canonicalize 后的真实物理路径与目录修改时间戳派生磁盘缓存标识，
    // 彻底阻断 `/Applications/Link.app -> /tmp/evil.app` 符号链接绕过或同目录伪造 CFBundleIdentifier 污染其他应用图标
    let mtime_sec = cmeta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_identity = format!(
        "{}@{}@{}",
        bundle_id.as_deref().unwrap_or("bundle"),
        canon_key,
        mtime_sec
    );
    let icon_png_path = extract_app_icon(&bundle_canon, &cache_identity, icon_file.as_deref());
    if icon_png_path.is_some() {
        *convert_budget = convert_budget.saturating_sub(1);
    }

    let meta = BundleIconMeta {
        bundle_id,
        icon_png_path,
    };
    let mut guard = BUNDLE_META_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= MAX_ICON_MEM_CACHE_ENTRIES {
        guard.clear();
    }
    guard.insert(canon_key.clone(), meta.clone());
    if raw_key != canon_key {
        guard.insert(raw_key.to_string(), meta.clone());
    }
    meta
}

enum OfficialIconSource {
    AppBundle(&'static str),
    IcnsFile(&'static str, &'static str),
}

/// 将已知的 macOS 系统服务、XPC 组件、框架守护进程映射到本机对应的苹果官方高清图标源。
fn map_known_macos_service_icon(
    name: &str,
    bundle_id: Option<&str>,
    exe_path: &str,
) -> Option<OfficialIconSource> {
    let n = name.to_lowercase();
    let p = exe_path.to_lowercase();
    let bid = bundle_id.unwrap_or("").to_lowercase();

    // 1. WebKit / Safari 渲染与网络引擎进程
    if n.contains("webkit")
        || n.contains("safari")
        || bid.contains("webkit")
        || bid.contains("safari")
        || p.contains("webkit.framework")
        || p.contains("safariplatformsupport")
    {
        return Some(OfficialIconSource::AppBundle("/Applications/Safari.app"));
    }

    // 2. 通知中心
    if n == "notificationcenter"
        || n == "usernotificationcenter"
        || n == "usernoted"
        || bid.contains("notificationcenter")
    {
        return Some(OfficialIconSource::IcnsFile(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/Notifications.icns",
            "com.apple.notificationcenter.icon",
        ));
    }

    // 3. 登录窗口与用户会话（使用全彩浅蓝立体用户图标，深浅主题下均清晰醒目）
    if n == "loginwindow" || n == "talagent" || bid == "com.apple.loginwindow" {
        return Some(OfficialIconSource::IcnsFile(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/UsersFolderIcon.icns",
            "com.apple.loginwindow.users_icon",
        ));
    }

    // 4. QuickLook 快速预览服务
    if n.starts_with("quicklook") || bid.contains("quicklook") || p.contains("quicklook") {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Preview.app",
        ));
    }

    // 5. 窗口管理、台前调度与桌面小组件引擎
    if n == "windowmanager"
        || n == "windowserver"
        || n.starts_with("widgetrenderer")
        || n == "chronod"
        || n == "spacestouchbaragent"
        || n.starts_with("wallpaper")
        || p.contains("chronocore.framework")
    {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Mission Control.app",
        ));
    }

    // 6. Spotlight 聚焦索引族
    if n == "corespotlightd"
        || n == "mds"
        || n == "mds_stores"
        || n.starts_with("mdworker")
        || p.contains("/metadata.framework/")
    {
        return Some(OfficialIconSource::AppBundle(
            "/System/Library/CoreServices/Spotlight.app",
        ));
    }

    // 7. 照片库与视觉媒体分析族
    if n == "photolibraryd"
        || n == "photoanalysisd"
        || n == "mediaanalysisd"
        || n == "cloudphotod"
        || p.contains("photolibraryservices")
    {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Photos.app",
        ));
    }

    // 8. Siri 与系统智能语音/建议族
    if n.starts_with("siri")
        || n == "assistantd"
        || n == "corespeechd"
        || n == "suggestd"
        || n == "duetexpertd"
        || n == "intelligenceplatformd"
        || bid.starts_with("com.apple.siri")
    {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Siri.app",
        ));
    }

    // 9. iPhone 镜像 / 隔空投送 / 互联互通 / 音视频通话
    if n == "replicatord" || p.contains("replicatorcore.framework") {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/iPhone Mirroring.app",
        ));
    }
    if n == "sharingd" || n == "rapportd" {
        return Some(OfficialIconSource::IcnsFile(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/AirDrop.icns",
            "com.apple.airdrop.icon",
        ));
    }
    if n == "avconferenced" || n == "callservicesd" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/FaceTime.app",
        ));
    }

    // 10. iCloud 与文件提供程序同步族（优先使用全彩 iCloud.app 官方图标）
    if n == "bird" || n == "cloudd" || n == "fileproviderd" {
        if Path::new("/System/Library/CoreServices/iCloud.app").is_dir() {
            return Some(OfficialIconSource::AppBundle(
                "/System/Library/CoreServices/iCloud.app",
            ));
        }
        return Some(OfficialIconSource::IcnsFile(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/iDiskGenericIcon.icns",
            "com.apple.icloud.idisk_icon",
        ));
    }

    // 11. 音频、音乐与设备同步
    if n == "coreaudiod" || n == "audiomxd" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Utilities/Audio MIDI Setup.app",
        ));
    }
    if n.starts_with("com.apple.amp.") || n == "mediaremoted" || p.contains("ampdevices.framework")
    {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Music.app",
        ));
    }

    // 12. 钥匙串、Apple 账户、密码与安全认证守护
    if n == "accountsd" || bid == "com.apple.accountsd" {
        return Some(OfficialIconSource::IcnsFile(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/Accounts.icns",
            "com.apple.accounts.icon",
        ));
    }
    if n.starts_with("akauthorization") || n.starts_with("coreautha") {
        if Path::new("/System/Applications/Passwords.app").is_dir() {
            return Some(OfficialIconSource::AppBundle(
                "/System/Applications/Passwords.app",
            ));
        }
        return Some(OfficialIconSource::IcnsFile(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/LockedIcon.icns",
            "com.apple.security.locked",
        ));
    }
    if n == "securityd"
        || n == "trustd"
        || n == "secd"
        || n == "tccd"
        || n == "syspolicyd"
        || n == "amfid"
    {
        if Path::new("/System/Library/CoreServices/Applications/Keychain Access.app").is_dir() {
            return Some(OfficialIconSource::AppBundle(
                "/System/Library/CoreServices/Applications/Keychain Access.app",
            ));
        }
        return Some(OfficialIconSource::IcnsFile(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/LockedIcon.icns",
            "com.apple.security.locked",
        ));
    }

    // 13. 控制中心菜单栏代理 & AppKit 打开保存面板 / 访达助手
    if n == "menubaragent" || n == "controlstrip" || n == "systemuiserver" || n == "osduihelper" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Library/CoreServices/ControlCenter.app",
        ));
    }
    if n.starts_with("com.apple.appkit.xpc.openandsav")
        || n == "iconservicesagent"
        || n == "desktopserviceshelper"
        || n == "coreservicesuiagent"
        || n == "scopedbookmarkagent"
    {
        return Some(OfficialIconSource::AppBundle(
            "/System/Library/CoreServices/Finder.app",
        ));
    }

    // 14. 邮件 / 信息 / 日历 / 提醒 / 词典拼写 / 字体 / 磁盘 / 蓝牙 / App Store / 系统设置 / 终端
    if n == "maild" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Mail.app",
        ));
    }
    if n == "imagent" || n == "identityservicesd" || n.starts_with("imdp") {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Messages.app",
        ));
    }
    if n == "calaccessd" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Calendar.app",
        ));
    }
    if n == "remindd" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Reminders.app",
        ));
    }
    if n == "applespell" || n == "cursoruiviewservice" || p.contains("applespell.service") {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Dictionary.app",
        ));
    }
    if n == "fontd" || n == "fontworker" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Font Book.app",
        ));
    }
    if n.starts_with("diskimages") || n == "diskarbitrationd" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Utilities/Disk Utility.app",
        ));
    }
    if n == "bluetoothd" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Utilities/Bluetooth File Exchange.app",
        ));
    }
    if n == "appstoreagent" || n == "commerce" || n == "installd" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/App Store.app",
        ));
    }
    if n == "cfprefsd" || n.starts_with("universalaccess") || n == "textinputmenuagent" {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/System Settings.app",
        ));
    }
    if matches!(
        n.as_str(),
        "zsh" | "bash" | "fish" | "tmux" | "ssh" | "ssh-agent"
    ) {
        return Some(OfficialIconSource::AppBundle(
            "/System/Applications/Utilities/Terminal.app",
        ));
    }

    None
}

fn strip_helper_bundle_suffix(bid_low: &str) -> &str {
    for suf in [
        ".helper", "-helper", "_helper", "helper", ".agent", "-agent", "_agent", "agent",
        ".daemon", "-daemon", "_daemon", "daemon", ".updater", "-updater", "updater",
    ] {
        if let Some(base) = bid_low.strip_suffix(suf)
            && base.contains('.')
        {
            return base;
        }
    }
    bid_low
}

fn extract_any_app_ancestor(exe_path: &str) -> Option<&str> {
    let idx = exe_path.find(".app/")?;
    Some(&exe_path[..idx + 4])
}

fn extract_xpc_or_appex_bundle(exe_path: &str) -> Option<&str> {
    for marker in [".appex/Contents/", ".xpc/Contents/", ".service/Contents/"] {
        if let Some(idx) = exe_path.find(marker) {
            let ext_len = marker.find("/Contents/").unwrap_or(0);
            return Some(&exe_path[..idx + ext_len]);
        }
    }
    None
}

/// 综合解析任意运行中进程或家族的真实 PNG 图标路径与补充 Bundle ID。
pub(crate) fn resolve_runtime_icon_and_bundle(
    display_name: &str,
    known_bundle_id: Option<&str>,
    app_path: Option<&str>,
    exe_path: &str,
    apps: &[AppEntry],
    convert_budget: &mut usize,
) -> (Option<String>, Option<PathBuf>) {
    let mut resolved_bid = known_bundle_id.map(str::to_string);

    // 1. 若存在 `.app` 路径（包含外层宿主 `.app`、`/Library/Input Methods/*.app`、`~/.Trash/*.app` 等）
    let candidate_app = app_path.or_else(|| extract_any_app_ancestor(exe_path));
    if let Some(ap) = candidate_app {
        let meta = resolve_bundle_meta_cached(ap, convert_budget);
        if resolved_bid.is_none() {
            resolved_bid = meta.bundle_id.clone();
        }
        // 优先看看已扫描 AppEntry 中是否有同 Bundle ID 的现成图标（例如 Cryptex 下的 Safari.app -> /Applications/Safari.app）
        if let Some(ref bid) = resolved_bid
            && let Some(found) = apps
                .iter()
                .find(|a| !a.bundle_id.is_empty() && a.bundle_id.eq_ignore_ascii_case(bid))
            && found.icon_png_path.is_some()
        {
            return (resolved_bid, found.icon_png_path.clone());
        }
        if meta.icon_png_path.is_some() {
            return (resolved_bid, meta.icon_png_path);
        }
    }

    // 2. 若进程属于 `.xpc` / `.appex` / `.service`，读取其 Info.plist 拿真实 Bundle ID 与可能的自身图标
    if let Some(sub_bundle) = extract_xpc_or_appex_bundle(exe_path) {
        let meta = resolve_bundle_meta_cached(sub_bundle, convert_budget);
        if resolved_bid.is_none() {
            resolved_bid = meta.bundle_id;
        }
        if meta.icon_png_path.is_some() {
            return (resolved_bid, meta.icon_png_path);
        }
    }

    // 3. 按缓存键检索已知系统组件图标或已安装第三方套件关联图标
    let fallback_key = format!(
        "{}|{}|{}",
        display_name,
        resolved_bid.as_deref().unwrap_or(""),
        exe_path
    );
    {
        let guard = FALLBACK_ICON_CACHE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(cached) = guard.get(&fallback_key) {
            return (resolved_bid, cached.clone());
        }
    }

    let mut found_icon = None;

    // 3a. 映射到 macOS 系统官方 `.app` 或 `CoreTypes.bundle` 高清 `.icns`
    if let Some(src) = map_known_macos_service_icon(display_name, resolved_bid.as_deref(), exe_path)
    {
        found_icon = match src {
            OfficialIconSource::AppBundle(sys_app) => {
                // 先看 apps 里是否已有（如 /Applications/Safari.app）
                apps.iter()
                    .find(|a| a.path.eq_ignore_ascii_case(sys_app))
                    .and_then(|a| a.icon_png_path.clone())
                    .or_else(|| resolve_bundle_meta_cached(sys_app, convert_budget).icon_png_path)
            }
            OfficialIconSource::IcnsFile(icns, key) => {
                if *convert_budget > 0 {
                    let res = extract_icns_file_to_cache(Path::new(icns), key);
                    if res.is_some() {
                        *convert_budget = convert_budget.saturating_sub(1);
                    }
                    res
                } else {
                    None
                }
            }
        };
    }

    // 3b. 对第三方辅助守护进程（如 Application Support 下的后台组件或无点拼接的 *Helper），按 Bundle ID 前缀/主干或厂商名匹配已安装应用图标
    if found_icon.is_none() {
        if let Some(ref bid) = resolved_bid {
            let bid_low = bid.to_lowercase();
            let bid_base = strip_helper_bundle_suffix(&bid_low);
            found_icon = apps
                .iter()
                .find(|a| {
                    let ab = a.bundle_id.to_lowercase();
                    !ab.is_empty()
                        && (bid_low == ab
                            || bid_base == ab
                            || bid_low.starts_with(&format!("{}.", ab))
                            || ab.starts_with(&format!("{}.", bid_low)))
                })
                .and_then(|a| a.icon_png_path.clone());
        }
        if found_icon.is_none() && exe_path.contains("/Library/") {
            let exe_low = exe_path.to_lowercase();
            found_icon = apps
                .iter()
                .find(|a| {
                    a.icon_png_path.is_some()
                        && a.name.len() >= 4
                        && exe_low.contains(&format!("/{}/", a.name.to_lowercase()))
                })
                .and_then(|a| a.icon_png_path.clone());
        }
    }

    // 仅当真正找到了图标，或者本次转换预算充足（确认不是因预算耗尽而漏提）时写入缓存
    if found_icon.is_some() || *convert_budget > 0 {
        let mut guard = FALLBACK_ICON_CACHE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_ICON_MEM_CACHE_ENTRIES {
            guard.clear();
        }
        guard.insert(fallback_key, found_icon.clone());
    }

    (resolved_bid, found_icon)
}
