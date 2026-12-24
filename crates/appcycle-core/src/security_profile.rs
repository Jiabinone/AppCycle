use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::models::{AppEntry, StartupItem};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppSecurityProfile {
    pub bundle_id: String,
    pub team_id: String,
    pub authority: String,
    pub notarized_status: String,
    pub notarized_ok: bool,
    pub hardened_runtime: bool,
    pub sandboxed: bool,
    pub has_system_extension: bool,
    pub sensitive_entitlements: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BtmEntry {
    pub name: String,
    pub developer_name: String,
    pub team_id: String,
    pub item_type: String,
    pub disposition: String,
    pub url_path: String,
    pub is_enabled: bool,
    pub is_zombie: bool,
    pub linked_launchd: Option<String>,
    #[serde(default)]
    pub host_app: Option<String>,
    #[serde(default)]
    pub host_bundle_id: Option<String>,
    #[serde(default)]
    pub linked_startup_path: Option<String>,
    #[serde(default)]
    pub linked_startup_enabled: Option<bool>,
    #[serde(default)]
    pub path_exists: bool,
    #[serde(default)]
    pub icon_png_path: Option<PathBuf>,
}

impl BtmEntry {
    /// 将 `sfltool dumpbtm` 底层类型（如 `background tasks (0x2000)` / `app (0x2)`）转为清晰中文说明。
    pub fn item_type_label(&self) -> &'static str {
        let low = self.item_type.to_lowercase();
        if low.contains("background tasks") {
            "系统后台活动总许可"
        } else if low.contains("login item") || low.contains("curated") {
            "登录启动项"
        } else if low.contains("daemon") {
            "系统级后台服务 (LaunchDaemon)"
        } else if low.contains("agent") {
            "用户级后台代理 (LaunchAgent)"
        } else if low.contains("app") {
            "主应用程序"
        } else {
            "后台驻留项"
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TccService {
    All,
    Accessibility,
    ScreenCapture,
    Camera,
    Microphone,
    SystemPolicyAllFiles,
}

impl TccService {
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Accessibility => "Accessibility",
            Self::ScreenCapture => "ScreenCapture",
            Self::Camera => "Camera",
            Self::Microphone => "Microphone",
            Self::SystemPolicyAllFiles => "SystemPolicyAllFiles",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "重置全部隐私权限",
            Self::Accessibility => "重置辅助功能权限",
            Self::ScreenCapture => "重置录屏权限",
            Self::Camera => "重置摄像头权限",
            Self::Microphone => "重置麦克风权限",
            Self::SystemPolicyAllFiles => "重置完全磁盘访问权限",
        }
    }
}

/// 纯只读检测单个应用的签名、Team ID、公证状态（spctl）、Hardened Runtime、Sandbox 与敏感 Entitlements。
pub fn inspect_app_security_profile(app_path: &Path, bundle_id: &str) -> AppSecurityProfile {
    let mut profile = AppSecurityProfile {
        bundle_id: bundle_id.to_string(),
        notarized_status: "未检测".into(),
        ..Default::default()
    };

    if let Ok(out) = Command::new("/usr/bin/codesign")
        .args(["-dvv", "--"])
        .arg(app_path)
        .output()
    {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        parse_codesign_dvv(&text, &mut profile);
    }

    if let Ok(out) = Command::new("/usr/bin/codesign")
        .args(["-d", "--entitlements", ":-", "--"])
        .arg(app_path)
        .output()
    {
        let xml = String::from_utf8_lossy(&out.stdout);
        parse_entitlements_xml(&xml, &mut profile);
    }

    if let Ok(out) = Command::new("/usr/sbin/spctl")
        .args(["-a", "-vvv", "-t", "exec", "--"])
        .arg(app_path)
        .output()
    {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        parse_spctl_output(&text, out.status.success(), &mut profile);
    }

    // 检查是否包含内嵌系统扩展
    let sysext_dir = app_path.join("Contents/Library/SystemExtensions");
    if sysext_dir.is_dir()
        && std::fs::read_dir(&sysext_dir)
            .ok()
            .is_some_and(|mut it| it.next().is_some())
    {
        profile.has_system_extension = true;
    }

    profile
}

pub fn parse_codesign_dvv(text: &str, profile: &mut AppSecurityProfile) {
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("TeamIdentifier=") {
            if rest != "not set" && !rest.is_empty() {
                profile.team_id = rest.to_string();
            }
        } else if let Some(rest) = t.strip_prefix("Authority=") {
            if profile.authority.is_empty() {
                profile.authority = rest.to_string();
            }
        } else if let Some(rest) = t.strip_prefix("CodeDirectory ")
            && rest.contains("flags=")
            && rest.contains("runtime")
        {
            profile.hardened_runtime = true;
        } else if t.contains("Signature=adhoc") && profile.authority.is_empty() {
            profile.authority = "Ad-hoc 临时签名".into();
        }
    }
}

pub fn parse_entitlements_xml(xml: &str, profile: &mut AppSecurityProfile) {
    let xml_body = xml
        .find("<?xml")
        .or_else(|| xml.find("<plist"))
        .map(|i| &xml[i..])
        .unwrap_or(xml);
    let Ok(val) = plist::Value::from_reader_xml(std::io::Cursor::new(xml_body.as_bytes())) else {
        return;
    };
    let Some(dict) = val.as_dictionary() else {
        return;
    };

    let is_enabled = |key: &str| -> bool {
        match dict.get(key) {
            Some(plist::Value::Boolean(b)) => *b,
            Some(plist::Value::Array(arr)) => !arr.is_empty(),
            Some(plist::Value::String(s)) => !s.trim().is_empty(),
            Some(plist::Value::Dictionary(d)) => !d.is_empty(),
            _ => false,
        }
    };

    if is_enabled("com.apple.security.app-sandbox") {
        profile.sandboxed = true;
    }
    let markers = [
        (
            "com.apple.developer.networking.networkextension",
            "网络扩展",
        ),
        ("com.apple.developer.endpoint-security.client", "端点安全"),
        (
            "com.apple.developer.system-extension.install",
            "系统扩展安装",
        ),
        ("com.apple.security.device.camera", "摄像头"),
        ("com.apple.security.device.audio-input", "麦克风"),
        ("com.apple.security.automation.apple-events", "自动化控制"),
        (
            "com.apple.security.files.user-selected.read-write",
            "用户文件读写",
        ),
        (
            "com.apple.security.cs.disable-library-validation",
            "关闭库校验",
        ),
        (
            "com.apple.security.cs.allow-dyld-environment-variables",
            "允许 DYLD 注入",
        ),
    ];
    for (key, label) in markers {
        if is_enabled(key) {
            if key.contains("system-extension") || key.contains("networkextension") {
                profile.has_system_extension = true;
            }
            if !profile.sensitive_entitlements.iter().any(|s| s == label) {
                profile.sensitive_entitlements.push(label.to_string());
            }
        }
    }
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    let hex_val = |b: u8| -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    };
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn parse_spctl_output(text: &str, ok: bool, profile: &mut AppSecurityProfile) {
    let low = text.to_lowercase();
    if ok {
        profile.notarized_ok = true;
        if low.contains("notarized developer id") {
            profile.notarized_status = "Apple 已公证 (Notarized)".into();
        } else if low.contains("mac app store") {
            profile.notarized_status = "Mac App Store 官方签名".into();
        } else if low.contains("apple system") {
            profile.notarized_status = "Apple 系统内置签名".into();
        } else {
            profile.notarized_status = "Gatekeeper 已放行".into();
        }
    } else {
        profile.notarized_ok = false;
        if low.contains("rejected") {
            profile.notarized_status = "未公证 / 未通过 Gatekeeper".into();
        } else if low.contains("no usable signature") {
            profile.notarized_status = "无有效代码签名".into();
        } else {
            profile.notarized_status = "未公证或本地自签".into();
        }
    }
}

/// 将 `sfltool dumpbtm` 输出的 `/Users/<uid>/...` 匿名路径还原为当前用户真实主目录路径。
fn resolve_btm_uid_path(raw_path: &str) -> String {
    if let Some(rest) = raw_path.strip_prefix("/Users/")
        && let Some((uid_seg, tail)) = rest.split_once('/')
        && !uid_seg.is_empty()
        && uid_seg.bytes().all(|b| b.is_ascii_digit())
        && let Some(home) = crate::fs_utils::home_dir()
    {
        return home.join(tail).to_string_lossy().to_string();
    }
    raw_path.to_string()
}

/// 解析 `sfltool dumpbtm` 文本输出，提取 BTM 后台许可条目，并结合本地磁盘与 `launchd` 标记僵尸残留项。
pub fn parse_btm_dump(
    raw: &str,
    apps: &[AppEntry],
    startup_items: &[StartupItem],
) -> Vec<BtmEntry> {
    let mut entries = Vec::new();
    let mut cur_name = String::new();
    let mut cur_dev = String::new();
    let mut cur_team = String::new();
    let mut cur_type = String::new();
    let mut cur_disp = String::new();
    let mut cur_url = String::new();
    let mut cur_exec = String::new();
    let mut in_item = false;

    let flush = |entries: &mut Vec<BtmEntry>,
                 name: &mut String,
                 dev: &mut String,
                 team: &mut String,
                 itype: &mut String,
                 disp: &mut String,
                 url: &mut String,
                 exec_path: &mut String| {
        if name.is_empty() && url.is_empty() {
            return;
        }
        let raw_trimmed = url.trim();
        let raw_clean = if raw_trimmed.eq_ignore_ascii_case("(null)") {
            ""
        } else {
            raw_trimmed
                .trim_start_matches("file://")
                .trim_end_matches('/')
        };
        let clean_path = resolve_btm_uid_path(&percent_decode_utf8(raw_clean));
        let exec_trimmed = exec_path.trim();
        let clean_exec = if exec_trimmed.is_empty() || exec_trimmed.eq_ignore_ascii_case("(null)") {
            String::new()
        } else {
            resolve_btm_uid_path(&percent_decode_utf8(
                exec_trimmed
                    .trim_start_matches("file://")
                    .trim_end_matches('/'),
            ))
        };
        let is_enabled = disp.to_lowercase().contains("enabled");
        let clean_path_ref = Path::new(&clean_path);
        let path_exists = !clean_path.is_empty() && clean_path_ref.exists();
        let in_apps = !clean_path.is_empty()
            && apps
                .iter()
                .any(|a| clean_path_ref.starts_with(Path::new(&a.path)));
        let type_low = itype.to_lowercase();
        // 严格匹配 launchd 配置：有绝对路径时仅允许完整路径精确相等（绝不跨作用域同名误绑）；
        // 仅当无路径时才允许唯一同名且作用域不冲突的匹配。
        let linked_startup = if !clean_path.is_empty() && clean_path.starts_with('/') {
            if clean_path.to_lowercase().ends_with(".plist") {
                startup_items.iter().find(|s| {
                    !s.protected && crate::fs_utils::expand_home(&s.path) == clean_path_ref
                })
            } else {
                None
            }
        } else if !name.is_empty() {
            let candidates: Vec<&StartupItem> = startup_items
                .iter()
                .filter(|s| {
                    if s.protected || !s.name.eq_ignore_ascii_case(name) {
                        return false;
                    }
                    if type_low.contains("daemon") {
                        s.scope == crate::models::StartupScope::SystemDaemon
                    } else if type_low.contains("agent") {
                        s.scope == crate::models::StartupScope::UserAgent
                    } else {
                        true
                    }
                })
                .collect();
            if candidates.len() == 1 {
                Some(candidates[0])
            } else {
                None
            }
        } else {
            None
        };
        let linked_launchd = linked_startup.map(|s| s.name.clone());
        let linked_startup_path = linked_startup.map(|s| s.path.clone());
        let linked_startup_enabled = linked_startup.map(|s| s.enabled);

        // 若记录了本地路径但磁盘文件已不存在，且不匹配已装应用，则判为 BTM 僵尸项
        let is_zombie =
            !clean_path.is_empty() && clean_path.starts_with('/') && !path_exists && !in_apps;

        let display_name = if !name.is_empty() {
            name.clone()
        } else {
            Path::new(&clean_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("未知后台项")
                .to_string()
        };

        let dev_clean = if dev.eq_ignore_ascii_case("(null)") {
            String::new()
        } else {
            dev.clone()
        };

        // 归属宿主应用匹配：
        // 1) 绝对路径（URL 或 Executable Path）位于宿主 .app 内；
        // 2) 相对路径（如 Contents/Library/LoginItems/...）存在于宿主 .app 内；
        // 3) Bundle ID 前缀匹配（如 com.nssurge.surge-mac.helper -> com.nssurge.surge-mac）；
        // 4) 名称精确/前缀匹配（去掉 " - background tasks" 后缀）；
        // 5) 非共享厂商两段前缀唯一匹配（如 com.nektony.* -> 唯一 App Cleaner 10）；
        // 6) 开发者名/签名者唯一归属兜底。
        let exec_path_ref = Path::new(&clean_exec);
        let stem_low = clean_path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let name_low = display_name.to_lowercase();
        let matched_app = apps
            .iter()
            .find(|a| {
                let ap = Path::new(&a.path);
                (!clean_path.is_empty() && clean_path_ref.starts_with(ap))
                    || (!clean_exec.is_empty() && exec_path_ref.starts_with(ap))
            })
            .or_else(|| {
                if !clean_path.is_empty() && !clean_path.starts_with('/') {
                    apps.iter()
                        .find(|a| Path::new(&a.path).join(&clean_path).exists())
                } else {
                    None
                }
            })
            .or_else(|| {
                apps.iter().find(|a| {
                    let bid = a.bundle_id.to_lowercase();
                    if bid.is_empty() {
                        return false;
                    }
                    let matches_id = |cand: &str| {
                        cand == bid
                            || cand.starts_with(&format!("{}.", bid))
                            || cand.starts_with(&format!("{}-", bid))
                    };
                    matches_id(&name_low) || (!stem_low.is_empty() && matches_id(&stem_low))
                })
            })
            .or_else(|| {
                let norm = display_name
                    .split(" - ")
                    .next()
                    .unwrap_or(&display_name)
                    .trim();
                let norm_low = norm.to_lowercase();
                apps.iter().find(|a| {
                    let an = a.name.trim().to_lowercase();
                    !an.is_empty()
                        && (norm_low == an
                            || (an.len() >= 3 && norm_low.starts_with(&format!("{} ", an))))
                })
            })
            .or_else(|| {
                const SHARED: &[&str] = &[
                    "com.apple.",
                    "com.google.",
                    "com.microsoft.",
                    "com.adobe.",
                    "com.github.",
                    "io.github.",
                    "org.jetbrains.",
                    "org.mozilla.",
                ];
                let vendor_of = |s: &str| -> Option<String> {
                    let mut it = s.split('.');
                    let p0 = it.next()?;
                    let p1 = it.next()?;
                    if p1.len() < 3 {
                        return None;
                    }
                    let vp = format!("{}.{}.", p0.to_lowercase(), p1.to_lowercase());
                    if SHARED.contains(&vp.as_str()) {
                        None
                    } else {
                        Some(vp)
                    }
                };
                let vp = vendor_of(&name_low).or_else(|| vendor_of(&stem_low))?;
                let hits: Vec<&AppEntry> = apps
                    .iter()
                    .filter(|a| a.bundle_id.to_lowercase().starts_with(&vp))
                    .collect();
                if hits.len() == 1 { Some(hits[0]) } else { None }
            })
            .or_else(|| {
                let dev_low = dev_clean.trim().to_lowercase();
                if dev_low.len() < 4 {
                    return None;
                }
                let hits: Vec<&AppEntry> = apps
                    .iter()
                    .filter(|a| {
                        let sb = a.signed_by.to_lowercase();
                        !sb.is_empty() && sb.contains(&dev_low)
                    })
                    .collect();
                if hits.len() == 1 { Some(hits[0]) } else { None }
            });
        let (mut host_app, mut host_bundle_id, mut icon_png_path) = matched_app
            .map(|a| {
                (
                    Some(a.name.clone()),
                    Some(a.bundle_id.clone()),
                    a.icon_png_path.clone(),
                )
            })
            .unwrap_or((None, None, None));

        // 兜底：若 URL 或 Executable Path 位于非 /Applications 路径的独立 .app 内（如 Skydive / GoogleUpdater / HayakuDaemon），
        // 直接从该 .app 提取真实图标（含 NSWorkspace 兜底）并自动补齐宿主名
        if icon_png_path.is_none() || host_app.is_none() {
            let bundle_opt = [clean_path_ref, exec_path_ref]
                .into_iter()
                .filter(|p| !p.as_os_str().is_empty())
                .find_map(|p| {
                    p.ancestors()
                        .filter(|a| a.extension().and_then(|e| e.to_str()) == Some("app"))
                        .last()
                        .filter(|a| a.is_dir())
                });
            if let Some(app_bundle) = bundle_opt {
                let dict = plist::Value::from_file(app_bundle.join("Contents/Info.plist"))
                    .ok()
                    .and_then(|v| v.into_dictionary());
                let bid = dict
                    .as_ref()
                    .and_then(|d| d.get("CFBundleIdentifier").and_then(|v| v.as_string()))
                    .map(str::to_string);
                if host_app.is_none() {
                    let bname = dict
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
                    host_app = bname;
                }
                if host_bundle_id.is_none() {
                    host_bundle_id = bid.clone();
                }
                if icon_png_path.is_none() {
                    let icon_file = dict.as_ref().and_then(|d| {
                        d.get("CFBundleIconFile")
                            .or_else(|| d.get("CFBundleIconName"))
                            .and_then(|v| v.as_string())
                    });
                    let key = bid
                        .as_deref()
                        .or(host_app.as_deref())
                        .unwrap_or(&display_name);
                    icon_png_path = crate::icon::extract_app_icon(app_bundle, key, icon_file);
                }
            }
        }

        // 跳过纯容器记录（developer/app 自身非后台项且无路径）
        if !type_low.contains("developer") {
            entries.push(BtmEntry {
                name: display_name,
                developer_name: dev_clean,
                team_id: team.clone(),
                item_type: if itype.is_empty() {
                    "后台项".into()
                } else {
                    itype.clone()
                },
                disposition: disp.clone(),
                url_path: clean_path,
                is_enabled,
                is_zombie,
                linked_launchd,
                host_app,
                host_bundle_id,
                linked_startup_path,
                linked_startup_enabled,
                path_exists,
                icon_png_path,
            });
        }
        name.clear();
        dev.clear();
        team.clear();
        itype.clear();
        disp.clear();
        url.clear();
        exec_path.clear();
    };

    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with('#')
            && t.contains(':')
            && t.chars().nth(1).is_some_and(|c| c.is_ascii_digit())
        {
            if in_item {
                flush(
                    &mut entries,
                    &mut cur_name,
                    &mut cur_dev,
                    &mut cur_team,
                    &mut cur_type,
                    &mut cur_disp,
                    &mut cur_url,
                    &mut cur_exec,
                );
            }
            in_item = true;
            continue;
        }
        if !in_item {
            continue;
        }
        if let Some(v) = t.strip_prefix("Name:") {
            cur_name = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("Developer Name:") {
            cur_dev = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("Team Identifier:") {
            cur_team = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("Type:") {
            cur_type = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("Disposition:") {
            cur_disp = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("URL:") {
            cur_url = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("Executable Path:") {
            cur_exec = v.trim().to_string();
        }
    }
    if in_item {
        flush(
            &mut entries,
            &mut cur_name,
            &mut cur_dev,
            &mut cur_team,
            &mut cur_type,
            &mut cur_disp,
            &mut cur_url,
            &mut cur_exec,
        );
    }

    // 僵尸项排最前面，其次按名称排序并去重
    entries.sort_by(|a, b| {
        b.is_zombie
            .cmp(&a.is_zombie)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries.dedup_by(|a, b| a.name == b.name && a.url_path == b.url_path);
    entries
}

/// 通过 5 分钟会话级临时管理员通道读取 macOS BTM（Background Task Management）数据库，
/// 避免普通用户态每次调用 `sfltool dumpbtm` 反复弹出密码/指纹授权框。
pub fn scan_btm_entries_via_session(
    apps: &[AppEntry],
    startup_items: &[StartupItem],
) -> Result<Vec<BtmEntry>, String> {
    let raw = crate::admin_session::session_dump_btm()?;
    Ok(parse_btm_dump(&raw, apps, startup_items))
}

/// 免提权读取 macOS BTM（Background Task Management）数据库（供 CLI / 兜底场景使用）。
pub fn scan_btm_entries(apps: &[AppEntry], startup_items: &[StartupItem]) -> Vec<BtmEntry> {
    let Ok(out) = Command::new("/usr/bin/sfltool").arg("dumpbtm").output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    parse_btm_dump(&raw, apps, startup_items)
}

pub fn is_valid_bundle_id(bundle_id: &str) -> bool {
    !bundle_id.is_empty()
        && bundle_id.len() <= 200
        && !bundle_id.starts_with('-')
        && bundle_id.contains('.')
        && bundle_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// 经白名单校验后调用 macOS 原生 `/usr/bin/tccutil reset` 重置指定应用的隐私授权记录。
pub fn reset_tcc_permission(service: TccService, bundle_id: &str) -> Result<String, String> {
    if !is_valid_bundle_id(bundle_id) {
        return Err(format!("无效的 Bundle ID：{}", bundle_id));
    }
    let out = Command::new("/usr/bin/tccutil")
        .args(["reset", service.as_arg(), bundle_id])
        .output()
        .map_err(|e| format!("执行 tccutil 失败：{}", e))?;
    if out.status.success() {
        Ok(format!("已{}（{}）", service.label(), bundle_id))
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "重置隐私权限失败".into()
        } else {
            err
        })
    }
}

/// 打开 macOS「系统设置 → 隐私与安全性」对应面板（白名单 URL，安全无注入）。
pub fn open_privacy_settings_pane(pane: &str) -> Result<(), String> {
    let url = match pane {
        "fda" => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
        "accessibility" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        "screen" => "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
        "login_items" => "x-apple.systempreferences:com.apple.LoginItems-Settings.extension",
        _ => "x-apple.systempreferences:com.apple.preference.security?Privacy",
    };
    Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(|e| format!("打开系统设置失败：{}", e))?;
    Ok(())
}
