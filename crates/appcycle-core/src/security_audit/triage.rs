//! 安全审计应用行内取证解读、取证摘要格式化与重复副本安全去重治理。

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Component, Path};

use crate::fs_utils::expand_home;
use crate::i18n::{Locale, pick, pick_for};
use crate::models::{AppEntry, AppSource};
use crate::trash::{is_protected_path, remove_item};

use super::{
    CapabilityBucket, DuplicateAppCopy, DuplicateAppGroup, SecurityAuditItem, SecurityAuditReport,
    detect_duplicate_apps, normalize_app_path,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicatePruneResult {
    pub removed_name: String,
    pub removed_path: String,
    pub reclaimed_bytes: u64,
    pub used_trash: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum VersionToken {
    Num(u64),
    Text(String),
}

fn tokenize_version_part(part: &str) -> Vec<VersionToken> {
    let mut tokens = Vec::new();
    let mut buf = String::new();
    let mut is_digits: Option<bool> = None;
    let flush = |out: &mut Vec<VersionToken>, b: &mut String, digits: &mut Option<bool>| {
        if !b.is_empty() {
            if digits.unwrap_or(false)
                && let Ok(n) = b.parse::<u64>()
            {
                out.push(VersionToken::Num(n));
            } else {
                out.push(VersionToken::Text(b.to_ascii_lowercase()));
            }
            b.clear();
            *digits = None;
        }
    };
    for ch in part.chars() {
        if matches!(ch, '.' | '_' | '+') {
            flush(&mut tokens, &mut buf, &mut is_digits);
            continue;
        }
        let d = ch.is_ascii_digit();
        if is_digits != Some(d) {
            flush(&mut tokens, &mut buf, &mut is_digits);
            is_digits = Some(d);
        }
        buf.push(ch);
    }
    flush(&mut tokens, &mut buf, &mut is_digits);
    tokens
}

fn compare_token_slices(a: &[VersionToken], b: &[VersionToken]) -> Ordering {
    if a.is_empty() || b.is_empty() {
        return a.is_empty().cmp(&b.is_empty()).reverse();
    }
    for idx in 0..a.len().max(b.len()) {
        let ord = match (a.get(idx), b.get(idx)) {
            (Some(VersionToken::Num(x)), Some(VersionToken::Num(y))) => x.cmp(y),
            (Some(VersionToken::Text(x)), Some(VersionToken::Text(y))) => x.cmp(y),
            (Some(VersionToken::Num(_)), Some(VersionToken::Text(_))) => Ordering::Greater,
            (Some(VersionToken::Text(_)), Some(VersionToken::Num(_))) => Ordering::Less,
            (Some(VersionToken::Num(x)), None) => x.cmp(&0),
            (None, Some(VersionToken::Num(y))) => 0u64.cmp(y),
            (Some(VersionToken::Text(_)), None) => Ordering::Greater,
            (None, Some(VersionToken::Text(_))) => Ordering::Less,
            (None, None) => Ordering::Equal,
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    Ordering::Equal
}

/// 纯 Rust 分段数字/词法版本号比较（支持 `v` 前缀、`1.10.0 > 1.9.2`、`1.2.0 == 1.2`、`1.2.0 > 1.2.0-beta`）。
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let strip = |raw: &str| -> (String, Option<String>) {
        let s = raw.trim();
        let s = s
            .strip_prefix('v')
            .or_else(|| s.strip_prefix('V'))
            .unwrap_or(s);
        let s = s.split('+').next().unwrap_or(s).trim();
        match s.split_once('-') {
            Some((main, pre)) if !pre.trim().is_empty() => {
                (main.trim().to_string(), Some(pre.trim().to_string()))
            }
            _ => (s.to_string(), None),
        }
    };

    let (a_main, a_pre) = strip(a);
    let (b_main, b_pre) = strip(b);
    let a_tokens = tokenize_version_part(&a_main);
    let b_tokens = tokenize_version_part(&b_main);
    let main_ord = compare_token_slices(&a_tokens, &b_tokens);
    if main_ord != Ordering::Equal {
        return main_ord;
    }

    match (a_pre, b_pre) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(pa), Some(pb)) => {
            compare_token_slices(&tokenize_version_part(&pa), &tokenize_version_part(&pb))
        }
    }
}

fn path_location_rank(path: &str) -> u8 {
    let norm = path.trim().trim_end_matches('/').to_ascii_lowercase();
    if norm.starts_with("/applications/") {
        return 2;
    }
    if norm.starts_with("~/applications/") {
        return 1;
    }
    if let Some(rest) = norm.strip_prefix("/users/")
        && let Some((user, tail)) = rest.split_once('/')
        && !user.is_empty()
        && tail.starts_with("applications/")
    {
        return 1;
    }
    0
}

/// 确定性推荐重复副本分组中应保留的主副本 ID：
/// 1. 版本号更高者优先；
/// 2. 位于 `/Applications/` 优先于 `~/Applications/` 及其他临时目录；
/// 3. 同等条件下按较小 `app_id` 稳定打破平局。
pub fn pick_recommended_keep_app_id(group: &DuplicateAppGroup) -> Option<usize> {
    group
        .copies
        .iter()
        .max_by(|a, b| {
            compare_versions(&a.version, &b.version)
                .then_with(|| path_location_rank(&a.path).cmp(&path_location_rank(&b.path)))
                .then_with(|| b.app_id.cmp(&a.app_id))
        })
        .map(|c| c.app_id)
}

fn is_system_or_usr_prefix(path: &Path) -> bool {
    let low = path.to_string_lossy().to_ascii_lowercase();
    let trimmed = low.trim_end_matches('/');
    trimmed == "/system"
        || trimmed.starts_with("/system/")
        || trimmed == "/usr"
        || trimmed.starts_with("/usr/")
}

/// 安全移除重复的 `.app` 副本本体（绝不触碰共享的 `~/Library` 用户数据）：
/// 强制校验路径以 `.app` 结尾、实际存在（非悬空）、非 `/System/` 与 `/usr/`、且未命中 `is_protected_path`。
pub fn prune_duplicate_app_copy(
    copy: &DuplicateAppCopy,
    use_trash: bool,
) -> Result<DuplicatePruneResult, String> {
    let raw = copy.path.trim();
    if raw.is_empty() || raw.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err(pick(
            "无效的应用路径，已拒绝移除",
            "Invalid application path; removal denied",
        )
        .into());
    }

    let cleaned = raw.trim_end_matches('/');
    let expanded = expand_home(cleaned);
    if !expanded.is_absolute()
        || expanded
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(pick(
            "仅支持无上级穿越的绝对路径，已拒绝移除",
            "Only clean absolute paths without '..' are allowed",
        )
        .into());
    }

    let is_app_bundle = expanded
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("app"));
    if !is_app_bundle {
        return Err(pick(
            "仅允许移除 .app 应用包本体，已拒绝操作",
            "Only .app bundle paths can be removed",
        )
        .into());
    }

    if is_system_or_usr_prefix(&expanded) || is_protected_path(&expanded) {
        return Err(format!(
            "{}{}",
            pick(
                "受系统保护的路径，禁止移除：",
                "System-protected path; removal denied: "
            ),
            expanded.display()
        ));
    }

    // 校验目标在磁盘存在且非悬空符号链接
    if std::fs::symlink_metadata(&expanded).is_err() || !expanded.exists() {
        return Err(format!(
            "{}{}",
            pick(
                "目标副本不存在或为悬空链接：",
                "Duplicate copy does not exist or is a dangling link: "
            ),
            expanded.display()
        ));
    }

    if let Ok(canon) = expanded.canonicalize()
        && (is_system_or_usr_prefix(&canon) || is_protected_path(&canon))
    {
        return Err(format!(
            "{}{}",
            pick(
                "路径指向受系统保护目录，禁止移除：",
                "Target resolves to a protected directory; removal denied: "
            ),
            canon.display()
        ));
    }

    let target_str = expanded.to_string_lossy().to_string();
    remove_item(&target_str, use_trash)?;

    Ok(DuplicatePruneResult {
        removed_name: copy.name.clone(),
        removed_path: copy.path.clone(),
        reclaimed_bytes: copy.total_bytes,
        used_trash: use_trash,
    })
}

/// 在剔除重复副本后，同步刷新安全审计报告中的列表项、汇总计数、权限分桶与重复分组。
pub fn sync_report_after_prune(
    report: &mut SecurityAuditReport,
    remaining_apps: &[AppEntry],
    removed_app_id: usize,
    removed_path: &str,
) {
    let norm_removed = normalize_app_path(removed_path);
    report.items.retain(|item| {
        item.app_id != removed_app_id && normalize_app_path(&item.path) != norm_removed
    });

    let mut notarized_count = 0usize;
    let mut unsigned_or_adhoc_count = 0usize;
    let mut not_notarized_count = 0usize;
    let mut system_extension_count = 0usize;
    let mut non_sandboxed_count = 0usize;
    let mut sensitive_apps_count = 0usize;
    let mut cap_map: BTreeMap<String, Vec<usize>> = BTreeMap::new();

    for item in &report.items {
        let is_third_party = item.source != AppSource::System;
        notarized_count += usize::from(item.notarized_ok);
        unsigned_or_adhoc_count += usize::from(item.unsigned_or_adhoc);
        not_notarized_count += usize::from(!item.notarized_ok && is_third_party);
        system_extension_count += usize::from(item.has_system_extension);
        non_sandboxed_count += usize::from(!item.sandboxed && is_third_party);
        sensitive_apps_count += usize::from(!item.sensitive_entitlements.is_empty());

        for cap in &item.sensitive_entitlements {
            cap_map.entry(cap.clone()).or_default().push(item.app_id);
        }
    }

    let mut capability_buckets: Vec<CapabilityBucket> = cap_map
        .into_iter()
        .map(|(capability, mut app_ids)| {
            app_ids.sort_unstable();
            app_ids.dedup();
            CapabilityBucket {
                capability,
                app_count: app_ids.len(),
                app_ids,
            }
        })
        .collect();
    capability_buckets.sort_by(|a, b| {
        b.app_count
            .cmp(&a.app_count)
            .then_with(|| {
                a.capability
                    .to_lowercase()
                    .cmp(&b.capability.to_lowercase())
            })
            .then_with(|| a.capability.cmp(&b.capability))
    });

    report.audited_apps = report.items.len();
    report.notarized_count = notarized_count;
    report.unsigned_or_adhoc_count = unsigned_or_adhoc_count;
    report.not_notarized_count = not_notarized_count;
    report.system_extension_count = system_extension_count;
    report.non_sandboxed_count = non_sandboxed_count;
    report.sensitive_apps_count = sensitive_apps_count;
    report.capability_buckets = capability_buckets;
    report.duplicates = detect_duplicate_apps(remaining_apps);
}

const ENTITLEMENT_RISK_RULES: &[(&[&str], &str, &str)] = &[
    (
        &["get-task-allow"],
        "允许调试器附加并读取进程内存，正式发布版应用不应开启此调试权限。",
        "Allows debuggers to attach and inspect process memory; release builds should not ship with this.",
    ),
    (
        &[
            "disable-library-validation",
            "关闭库校验",
            "disable library validation",
        ],
        "关闭动态库签名校验，允许加载未签名或第三方插件库，存在代码注入风险。",
        "Disables code-signing checks for loaded dynamic libraries, increasing third-party injection risk.",
    ),
    (
        &["allow-unsigned-executable-memory"],
        "允许在内存中分配可写且可执行的区域，绕过 macOS 代码签名执行保护。",
        "Allows allocating writable and executable memory pages without code-signing verification.",
    ),
    (
        &[
            "allow-dyld-environment-variables",
            "允许 dyld 注入",
            "dyld env",
        ],
        "允许通过 DYLD_* 环境变量注入动态库，可能被用于劫持应用执行流程。",
        "Permits DYLD_* environment variables that can inject dynamic libraries at launch.",
    ),
    (
        &["allow-jit"],
        "允许动态生成可执行机器码（JIT），常见于浏览器或脚本运行时引擎。",
        "Permits just-in-time (JIT) executable code generation in memory.",
    ),
    (
        &["endpoint-security", "端点安全"],
        "具备系统级端点安全监控能力，可审计全机进程启动与文件访问事件。",
        "Grants Endpoint Security access to monitor system-wide process and file activity.",
    ),
    (
        &["networkextension", "网络扩展", "network extension"],
        "可拦截、过滤或代理系统网络流量（常用于 VPN、防火墙与抓包工具）。",
        "Can intercept, filter, or tunnel system network traffic (typical for VPNs or firewalls).",
    ),
    (
        &["system-extension", "系统扩展"],
        "可向系统注册特权系统扩展（Driver / Network / Endpoint），运行于独立高权限进程。",
        "Can install privileged macOS System Extensions running outside the app container.",
    ),
    (
        &["camera", "摄像头"],
        "声明请求摄像头硬件访问权限，可在授权后捕获实时视频画面。",
        "Requests camera hardware access to capture live video when authorized.",
    ),
    (
        &["audio-input", "microphone", "麦克风"],
        "声明请求麦克风音频输入权限，可在授权后录制环境或通话声音。",
        "Requests microphone access to record audio input when authorized.",
    ),
    (
        &["apple-events", "automation", "自动化"],
        "允许通过 AppleEvents 跨应用发送自动化指令并操控其他软件。",
        "Allows sending AppleEvents to automate and control other applications.",
    ),
    (
        &["files.user-selected", "用户文件读写", "user-selected file"],
        "允许在沙盒外读写用户通过文件选择器显式指定的目录与文件。",
        "Allows reading and writing user-selected files outside the sandbox container.",
    ),
    (
        &[
            "systempolicyallfiles",
            "files.all",
            "full disk",
            "全盘",
            "完全磁盘",
        ],
        "涉及全盘受保护目录访问（如邮件、信息、Safari 与系统偏好数据）。",
        "Broad access to protected disk locations such as Mail, Messages, and Safari data.",
    ),
    (
        &["location", "定位"],
        "声明访问设备位置信息，可用于获取当前地理坐标。",
        "Requests access to device location services.",
    ),
    (
        &["addressbook", "contacts", "通讯录"],
        "声明读取系统通讯录联系人与群组信息。",
        "Requests access to read system Contacts and address book entries.",
    ),
    (
        &["accessibility", "辅助功能"],
        "可读取跨应用界面元素并模拟键盘鼠标操作，属于高敏感控制权限。",
        "Can inspect UI elements and simulate keyboard/mouse input across other apps.",
    ),
    (
        &["screen", "录屏", "屏幕录制"],
        "可采集屏幕显示内容与其他应用窗口画面。",
        "Can capture screen contents and other application windows.",
    ),
];

/// 为常见敏感 Entitlement（原始 Key 或本地化权限标签）提供面向用户的简明中英文安全风险说明。
pub fn describe_entitlement_risk(entitlement: &str, loc: Locale) -> &'static str {
    let low = entitlement.trim().to_lowercase();
    for (patterns, zh, en) in ENTITLEMENT_RISK_RULES {
        if patterns.iter().any(|p| low.contains(p)) {
            return pick_for(loc, zh, en);
        }
    }
    pick_for(
        loc,
        "声明了受系统受限保护的敏感能力，建议确认其与产品核心功能是否匹配。",
        "Declares a restricted entitlement; verify that it aligns with the app's expected functionality.",
    )
}

/// 格式化单应用安全取证摘要（纯文本/Markdown），供用户一键复制用于排障或安全审计记录。
pub fn format_single_app_audit_summary(item: &SecurityAuditItem, loc: Locale) -> String {
    let yes = pick_for(loc, "是", "Yes");
    let no = pick_for(loc, "否", "No");
    let authority = if item.authority.trim().is_empty() {
        pick_for(loc, "未知签名者 / 未签名", "Unknown / Unsigned")
    } else {
        item.authority.as_str()
    };
    let team_id = if item.team_id.trim().is_empty() {
        pick_for(loc, "未设置", "Not Set")
    } else {
        item.team_id.as_str()
    };

    let yn = |flag: bool| if flag { yes } else { no };
    let notarized_val = format!("{} ({})", yn(item.notarized_ok), item.notarized_status);
    let rows: [(&str, &str, String); 10] = [
        ("Bundle ID", "Bundle ID", format!("`{}`", item.bundle_id)),
        (
            "风险等级",
            "Risk Level",
            item.risk_level.label_for(loc).into(),
        ),
        ("安装路径", "Install Path", format!("`{}`", item.path)),
        ("安装来源", "Source", item.source.label_for(loc).into()),
        ("签名主体", "Signing Authority", authority.into()),
        ("Team ID", "Team ID", format!("`{team_id}`")),
        ("Apple 公证", "Notarization", notarized_val),
        (
            "Hardened Runtime",
            "Hardened Runtime",
            yn(item.hardened_runtime).into(),
        ),
        ("App 沙盒", "App Sandbox", yn(item.sandboxed).into()),
        (
            "系统扩展",
            "System Extension",
            yn(item.has_system_extension).into(),
        ),
    ];
    let mut lines = vec![format!("### {} (v{})", item.name, item.version)];
    lines.extend(
        rows.into_iter()
            .map(|(zh, en, val)| format!("- {}: {}", pick_for(loc, zh, en), val)),
    );

    if !item.risk_reasons.is_empty() {
        lines.push(format!(
            "- {}: {}",
            pick_for(loc, "风险标签", "Risk Flags"),
            item.risk_reasons.join(" · ")
        ));
    }

    if item.sensitive_entitlements.is_empty() {
        lines.push(format!(
            "- {}: {}",
            pick_for(loc, "敏感权限", "Sensitive Entitlements"),
            pick_for(loc, "未检出敏感 Entitlements", "None detected")
        ));
    } else {
        lines.push(format!(
            "- {}:",
            pick_for(loc, "敏感权限明细", "Sensitive Entitlements")
        ));
        for ent in &item.sensitive_entitlements {
            lines.push(format!(
                "  - `{}`: {}",
                ent,
                describe_entitlement_risk(ent, loc)
            ));
        }
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::super::AuditRiskLevel;
    use super::*;
    use crate::models::Arch;

    fn mk_copy(id: usize, path: &str, version: &str, bytes: u64) -> DuplicateAppCopy {
        DuplicateAppCopy {
            app_id: id,
            name: "Demo".into(),
            path: path.into(),
            version: version.into(),
            source: AppSource::Manual,
            total_bytes: bytes,
        }
    }

    fn mk_app(id: usize, bid: &str, path: &str, version: &str, bytes: u64) -> AppEntry {
        AppEntry {
            id,
            name: "Demo".into(),
            icon_text: "D".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: bid.into(),
            version: version.into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: String::new(),
            path: path.into(),
            binary_size_bytes: bytes,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    #[test]
    fn compare_versions_handles_numeric_segments_prefixes_and_prerelease() {
        assert_eq!(compare_versions("1.10.0", "1.9.2"), Ordering::Greater);
        assert_eq!(compare_versions("v2.1.0", "2.0.9"), Ordering::Greater);
        assert_eq!(compare_versions("1.2.0", "1.2"), Ordering::Equal);
        assert_eq!(compare_versions("1.2.1", "1.2"), Ordering::Greater);
        assert_eq!(compare_versions("2.0.0", "2.0.0-beta.1"), Ordering::Greater);
        assert_eq!(
            compare_versions("2.0.0-beta.2", "2.0.0-beta.10"),
            Ordering::Less
        );
        assert_eq!(compare_versions("1.0.0", ""), Ordering::Greater);
    }

    #[test]
    fn pick_recommended_keep_app_id_prefers_higher_version_then_applications_dir_then_id() {
        let empty = DuplicateAppGroup {
            bundle_id: "com.ex.Empty".into(),
            display_name: "Empty".into(),
            copies: vec![],
            reclaimable_bytes: 0,
        };
        assert_eq!(pick_recommended_keep_app_id(&empty), None);

        // 版本更高者胜出，即便位于 ~/Applications
        let g_ver = DuplicateAppGroup {
            bundle_id: "com.ex.Demo".into(),
            display_name: "Demo".into(),
            copies: vec![
                mk_copy(1, "/Applications/Demo.app", "1.9.5", 100),
                mk_copy(2, "/Users/alice/Applications/Demo.app", "1.10.0", 120),
            ],
            reclaimable_bytes: 100,
        };
        assert_eq!(pick_recommended_keep_app_id(&g_ver), Some(2));

        // 同版本时，/Applications/ 优先于 ~/Applications/ 和临时目录
        let g_dir = DuplicateAppGroup {
            bundle_id: "com.ex.Demo".into(),
            display_name: "Demo".into(),
            copies: vec![
                mk_copy(10, "/Users/alice/Downloads/Demo.app", "2.0", 100),
                mk_copy(11, "~/Applications/Demo.app", "2.0.0", 100),
                mk_copy(12, "/Applications/Demo.app", "2.0.0", 100),
            ],
            reclaimable_bytes: 200,
        };
        assert_eq!(pick_recommended_keep_app_id(&g_dir), Some(12));

        // 版本与目录优先级一致时，稳定选择较小 app_id
        let g_tie = DuplicateAppGroup {
            bundle_id: "com.ex.Demo".into(),
            display_name: "Demo".into(),
            copies: vec![
                mk_copy(9, "/Applications/Beta/Demo.app", "3.0.0", 100),
                mk_copy(4, "/Applications/Alpha/Demo.app", "3.0.0", 100),
            ],
            reclaimable_bytes: 100,
        };
        assert_eq!(pick_recommended_keep_app_id(&g_tie), Some(4));
    }

    #[test]
    fn prune_duplicate_app_copy_blocks_protected_system_and_invalid_paths() {
        let protected_cases = [
            "/Applications/Safari.app",
            "/System/Applications/Notes.app",
            "/usr/bin/Demo.app",
            "/Applications/NotAnApp",
            "/Applications/../tmp/Escape.app",
            "relative/Demo.app",
            "",
        ];
        for path in protected_cases {
            let copy = mk_copy(1, path, "1.0.0", 1024);
            let err = prune_duplicate_app_copy(&copy, true).expect_err("must block unsafe path");
            assert!(!err.is_empty());
        }

        // 不存在的 .app 路径也应拒绝
        let missing = mk_copy(2, "/tmp/nonexistent-appcycle-test-9999.app", "1.0.0", 512);
        assert!(prune_duplicate_app_copy(&missing, false).is_err());
    }

    #[test]
    fn prune_duplicate_app_copy_removes_temp_app_only_and_keeps_sibling_data() {
        let sandbox = crate::update_verify::create_secure_temp_dir("appcycle-dup-prune")
            .expect("create temp dir");
        let app_dir = sandbox.join("Redundant.app");
        let macos_dir = app_dir.join("Contents/MacOS");
        std::fs::create_dir_all(&macos_dir).expect("mkdir .app");
        std::fs::write(macos_dir.join("Redundant"), b"bin").expect("write binary");

        let shared_user_data = sandbox.join("SharedLibraryData");
        std::fs::create_dir_all(&shared_user_data).expect("mkdir shared");
        std::fs::write(shared_user_data.join("prefs.plist"), b"keep").expect("write prefs");

        let copy = DuplicateAppCopy {
            app_id: 77,
            name: "Redundant".into(),
            path: app_dir.to_string_lossy().to_string(),
            version: "1.0.0".into(),
            source: AppSource::Manual,
            total_bytes: 4096,
        };
        let res = prune_duplicate_app_copy(&copy, false).expect("prune temp .app");
        assert_eq!(res.removed_name, "Redundant");
        assert_eq!(res.reclaimed_bytes, 4096);
        assert!(!res.used_trash);
        assert!(!app_dir.exists(), "冗余 .app 本体应已被移除");
        assert!(
            shared_user_data.join("prefs.plist").exists(),
            "共享用户数据目录绝不可被连带删除"
        );

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn describe_entitlement_risk_and_format_summary_cover_bilingual_cases() {
        let zh_dbg = describe_entitlement_risk("com.apple.security.get-task-allow", Locale::ZhHans);
        let en_dbg = describe_entitlement_risk("com.apple.security.get-task-allow", Locale::En);
        assert!(zh_dbg.contains("调试器"));
        assert!(en_dbg.to_lowercase().contains("debugger"));

        assert!(describe_entitlement_risk("关闭库校验", Locale::ZhHans).contains("签名校验"));
        assert!(
            describe_entitlement_risk("com.apple.security.device.camera", Locale::En)
                .to_lowercase()
                .contains("camera")
        );
        assert!(
            describe_entitlement_risk("allow-unsigned-executable-memory", Locale::ZhHans)
                .contains("可执行")
        );
        assert!(!describe_entitlement_risk("custom.unknown.entitlement", Locale::En).is_empty());

        let item = SecurityAuditItem {
            app_id: 5,
            name: "Inspector".into(),
            bundle_id: "com.ex.Inspector".into(),
            path: "/Applications/Inspector.app".into(),
            version: "2.4.1".into(),
            source: AppSource::Manual,
            team_id: "TEAM99".into(),
            authority: "Developer ID Application: Ex (TEAM99)".into(),
            notarized_ok: false,
            notarized_status: "未公证".into(),
            hardened_runtime: true,
            sandboxed: false,
            has_system_extension: false,
            unsigned_or_adhoc: false,
            sensitive_entitlements: vec!["摄像头".into(), "关闭库校验".into()],
            risk_level: AuditRiskLevel::High,
            risk_reasons: vec!["未通过公证".into(), "非沙盒".into()],
        };

        let zh_summary = format_single_app_audit_summary(&item, Locale::ZhHans);
        assert!(zh_summary.contains("Inspector (v2.4.1)"));
        assert!(zh_summary.contains("com.ex.Inspector"));
        assert!(zh_summary.contains("TEAM99"));
        assert!(zh_summary.contains("摄像头"));
        assert!(zh_summary.contains("关闭库校验"));

        let en_summary = format_single_app_audit_summary(&item, Locale::En);
        assert!(en_summary.contains("Risk Level: High Risk"));
        assert!(en_summary.contains("Hardened Runtime: Yes"));
        assert!(en_summary.contains("App Sandbox: No"));
    }

    fn mk_item(id: usize, path: &str, notarized: bool, ents: &[&str]) -> SecurityAuditItem {
        SecurityAuditItem {
            app_id: id,
            name: "Dup".into(),
            bundle_id: "com.ex.Dup".into(),
            path: path.into(),
            version: "1.0.0".into(),
            source: AppSource::Manual,
            team_id: if notarized {
                "T1".into()
            } else {
                String::new()
            },
            authority: if notarized {
                "Dev".into()
            } else {
                String::new()
            },
            notarized_ok: notarized,
            notarized_status: if notarized { "OK".into() } else { "No".into() },
            hardened_runtime: notarized,
            sandboxed: false,
            has_system_extension: false,
            unsigned_or_adhoc: !notarized,
            sensitive_entitlements: ents.iter().map(|s| (*s).into()).collect(),
            risk_level: if notarized {
                AuditRiskLevel::Attention
            } else {
                AuditRiskLevel::High
            },
            risk_reasons: vec![],
        }
    }

    #[test]
    fn sync_report_after_prune_recomputes_counts_buckets_and_duplicates() {
        let a1 = mk_app(1, "com.ex.Dup", "/Applications/Dup.app", "2.0.0", 500);
        let a2 = mk_app(2, "com.ex.Dup", "/Users/u/Downloads/Dup.app", "1.0.0", 300);
        let mut report = SecurityAuditReport {
            audited_apps: 2,
            notarized_count: 1,
            unsigned_or_adhoc_count: 1,
            not_notarized_count: 1,
            system_extension_count: 0,
            non_sandboxed_count: 2,
            sensitive_apps_count: 2,
            items: vec![
                mk_item(1, &a1.path, true, &["Camera"]),
                mk_item(2, &a2.path, false, &["Camera", "Microphone"]),
            ],
            capability_buckets: vec![],
            duplicates: detect_duplicate_apps(&[a1.clone(), a2.clone()]),
        };
        assert_eq!(report.duplicates.len(), 1);

        let remaining = vec![a1];
        sync_report_after_prune(&mut report, &remaining, 2, &a2.path);
        assert_eq!(report.audited_apps, 1);
        assert_eq!(report.notarized_count, 1);
        assert_eq!(report.unsigned_or_adhoc_count, 0);
        assert_eq!(report.not_notarized_count, 0);
        assert_eq!(report.non_sandboxed_count, 1);
        assert_eq!(report.sensitive_apps_count, 1);
        assert!(report.duplicates.is_empty());
        assert_eq!(report.capability_buckets.len(), 1);
        assert_eq!(report.capability_buckets[0].capability, "Camera");
        assert_eq!(report.capability_buckets[0].app_ids, vec![1]);
    }
}
