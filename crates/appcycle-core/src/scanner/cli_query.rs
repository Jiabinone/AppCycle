//! 无头 CLI 应用资产多维查询、目标解析与深度检视聚合。

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::i18n::{Locale, pick_for};
use crate::models::{AppEntry, AppSource, Arch, format_size};
use crate::plist_safe::sanitize_terminal_text;
use crate::security_profile::{AppSecurityProfile, inspect_app_security_profile};

use super::bundle_anatomy::{
    BundleAnatomyReport, format_bundle_anatomy_markdown, inspect_app_bundle_anatomy,
};
use super::capabilities::{
    AppCapabilitiesReport, format_app_capabilities_markdown, inspect_app_capabilities,
};
pub use super::report::{format_apps_inventory_csv, format_apps_inventory_markdown};

/// 应用芯片架构过滤条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppArchFilter {
    #[default]
    Any,
    AppleSilicon,
    Intel,
    Universal,
}

impl AppArchFilter {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "any" | "all" => Some(Self::Any),
            "arm64" | "apple-silicon" | "applesilicon" | "arm" => Some(Self::AppleSilicon),
            "intel" | "x86_64" | "x86-64" | "x86" => Some(Self::Intel),
            "universal" | "fat" => Some(Self::Universal),
            _ => None,
        }
    }
}

/// 应用列表排序方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppListSort {
    #[default]
    SizeDesc,
    NameAsc,
    LastUsedAsc,
}

impl AppListSort {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "size" | "size-desc" => Some(Self::SizeDesc),
            "name" | "name-asc" => Some(Self::NameAsc),
            "last-used" | "last_used" | "unused" => Some(Self::LastUsedAsc),
            _ => None,
        }
    }
}

/// 解析来源筛选字符串（`brew`/`mas`/`direct`/`system` 及常见别名）。
pub fn parse_app_source_filter(s: &str) -> Option<AppSource> {
    match s.trim().to_ascii_lowercase().as_str() {
        "brew" | "homebrew" => Some(AppSource::Homebrew),
        "mas" | "appstore" | "app-store" => Some(AppSource::AppStore),
        "direct" | "manual" | "local" => Some(AppSource::Manual),
        "system" => Some(AppSource::System),
        _ => None,
    }
}

/// 无头 CLI 应用盘点多维查询参数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppListQuery {
    pub search: Option<String>,
    pub arch: AppArchFilter,
    pub source: Option<String>,
    pub running_only: bool,
    pub min_size_mb: Option<u64>,
    pub unused_days: Option<u32>,
    pub sort: AppListSort,
    pub limit: Option<usize>,
}

/// 按多维条件筛选、稳定排序并截断已安装应用列表。
pub fn query_apps<'a>(apps: &'a [AppEntry], q: &AppListQuery) -> Vec<&'a AppEntry> {
    let search_low = q
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let source_filter = q
        .source
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_app_source_filter);
    let min_bytes = q.min_size_mb.map(|mb| mb.saturating_mul(1024 * 1024));

    let mut out: Vec<&'a AppEntry> = apps
        .iter()
        .filter(|app| {
            let arch_ok = match q.arch {
                AppArchFilter::Any => true,
                AppArchFilter::AppleSilicon => !app.is_web_app() && app.arch == Arch::Arm64,
                AppArchFilter::Intel => !app.is_web_app() && app.arch == Arch::Intel,
                AppArchFilter::Universal => !app.is_web_app() && app.arch == Arch::Universal,
            };
            if !arch_ok {
                return false;
            }
            if let Some(expected_opt) = source_filter {
                match expected_opt {
                    Some(expected) if app.source == expected => {}
                    _ => return false,
                }
            }
            if q.running_only && !app.running {
                return false;
            }
            if let Some(min_b) = min_bytes
                && app.total_size_bytes() < min_b
            {
                return false;
            }
            if let Some(days) = q.unused_days
                && app.last_opened_days < days
            {
                return false;
            }
            if let Some(ref s) = search_low
                && !app.name.to_lowercase().contains(s)
                && !app.bundle_id.to_lowercase().contains(s)
            {
                return false;
            }
            true
        })
        .collect();

    match q.sort {
        AppListSort::SizeDesc => out.sort_by(|a, b| {
            b.total_size_bytes()
                .cmp(&a.total_size_bytes())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.bundle_id.cmp(&b.bundle_id))
        }),
        AppListSort::NameAsc => out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.bundle_id.cmp(&b.bundle_id))
        }),
        AppListSort::LastUsedAsc => out.sort_by(|a, b| {
            b.last_opened_days
                .cmp(&a.last_opened_days)
                .then_with(|| b.total_size_bytes().cmp(&a.total_size_bytes()))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
    }

    if let Some(limit) = q.limit {
        out.truncate(limit);
    }
    out
}

fn format_ambiguity_error(needle: &str, hits: &[&AppEntry], loc: Locale) -> String {
    const MAX_CANDIDATES: usize = 8;
    let listed: Vec<String> = hits
        .iter()
        .take(MAX_CANDIDATES)
        .map(|a| {
            format!(
                "{} ({})",
                sanitize_terminal_text(&a.name),
                sanitize_terminal_text(&a.bundle_id)
            )
        })
        .collect();
    let suffix = if hits.len() > MAX_CANDIDATES {
        match loc {
            Locale::ZhHans => format!(" 等共 {} 项", hits.len()),
            Locale::En => format!(" and {} more", hits.len() - MAX_CANDIDATES),
        }
    } else {
        String::new()
    };
    let safe = sanitize_terminal_text(needle);
    match loc {
        Locale::ZhHans => format!(
            "目标 \"{}\" 匹配到多个候选应用，请使用精确名称或 Bundle ID：{}{}。",
            safe,
            listed.join("、"),
            suffix
        ),
        Locale::En => format!(
            "Target \"{}\" matched multiple applications; specify an exact name or Bundle ID: {}{}.",
            safe,
            listed.join(", "),
            suffix
        ),
    }
}

/// 按「精确 bundle_id > 精确 name > 唯一包含匹配」解析单个目标应用；
/// 零命中或存在多个歧义候选时返回带候选名列表的双语报错。
pub fn resolve_app_target<'a>(
    apps: &'a [AppEntry],
    needle: &str,
    loc: Locale,
) -> Result<&'a AppEntry, String> {
    let trimmed = needle.trim();
    if trimmed.is_empty() {
        return Err(pick_for(
            loc,
            "请指定要检视的应用名称或 Bundle ID",
            "Please specify an application name or Bundle ID to inspect",
        )
        .to_string());
    }
    let q = trimmed.to_lowercase();
    for matcher in [
        (|a: &AppEntry, needle: &str| a.bundle_id.to_lowercase() == needle)
            as fn(&AppEntry, &str) -> bool,
        (|a: &AppEntry, needle: &str| a.name.to_lowercase() == needle)
            as fn(&AppEntry, &str) -> bool,
    ] {
        let hits: Vec<&AppEntry> = apps.iter().filter(|a| matcher(a, &q)).collect();
        if hits.len() == 1 {
            return Ok(hits[0]);
        }
        if hits.len() > 1 {
            return Err(format_ambiguity_error(trimmed, &hits, loc));
        }
    }

    let partial: Vec<&AppEntry> = apps
        .iter()
        .filter(|a| a.name.to_lowercase().contains(&q) || a.bundle_id.to_lowercase().contains(&q))
        .collect();
    match partial.len() {
        0 => Err(match loc {
            Locale::ZhHans => format!(
                "未找到匹配 \"{}\" 的已安装应用",
                sanitize_terminal_text(trimmed)
            ),
            Locale::En => format!(
                "No installed application matched \"{}\"",
                sanitize_terminal_text(trimmed)
            ),
        }),
        1 => Ok(partial[0]),
        _ => Err(format_ambiguity_error(trimmed, &partial, loc)),
    }
}

/// 单应用深度检视聚合载荷。
#[derive(Clone, Debug, Serialize)]
pub struct AppDeepInspectPayload {
    pub name: String,
    pub bundle_id: String,
    pub version: String,
    pub path: String,
    pub arch: Arch,
    pub source: AppSource,
    pub app_size_bytes: u64,
    pub residual_size_bytes: u64,
    pub total_size_bytes: u64,
    pub running: bool,
    pub last_opened_days: u32,
    pub last_opened_label: String,
    pub anatomy: Option<BundleAnatomyReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anatomy_error: Option<String>,
    pub capabilities: Option<AppCapabilitiesReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities_error: Option<String>,
    pub security: Option<AppSecurityProfile>,
}

/// 聚合单应用基础资产、包体解剖、Info.plist 能力与按需安全画像。
pub fn build_app_deep_inspect(app: &AppEntry, include_security: bool) -> AppDeepInspectPayload {
    let app_path = Path::new(&app.path);
    let (anatomy, anatomy_error) = match inspect_app_bundle_anatomy(app_path) {
        Ok(report) => (Some(report), None),
        Err(err) => (None, Some(err)),
    };
    let (capabilities, capabilities_error) =
        match inspect_app_capabilities(app_path, &app.name, &app.bundle_id) {
            Ok(report) => (Some(report), None),
            Err(err) => (None, Some(err)),
        };
    let security = if include_security {
        Some(inspect_app_security_profile(app_path, &app.bundle_id))
    } else {
        None
    };

    AppDeepInspectPayload {
        name: app.name.clone(),
        bundle_id: app.bundle_id.clone(),
        version: app.version.clone(),
        path: app.path.clone(),
        arch: app.arch,
        source: app.source,
        app_size_bytes: app.binary_size_bytes,
        residual_size_bytes: app.data_size_bytes(),
        total_size_bytes: app.total_size_bytes(),
        running: app.running,
        last_opened_days: app.last_opened_days,
        last_opened_label: app.last_opened_label.clone(),
        anatomy,
        anatomy_error,
        capabilities,
        capabilities_error,
        security,
    }
}

fn escape_md_cell(raw: &str) -> String {
    sanitize_terminal_text(raw)
        .replace('\r', "")
        .replace('\n', " ")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

fn push_md_kv(out: &mut String, loc: Locale, zh: &'static str, en: &'static str, val: &str) {
    let _ = writeln!(out, "- **{}**: {}", pick_for(loc, zh, en), val);
}

fn append_demoted_md_body(out: &mut String, sub_md: &str) {
    for line in sub_md.lines().skip(3) {
        if let Some(rest) = line.strip_prefix("## ") {
            let _ = writeln!(out, "### {}", rest);
        } else {
            let _ = writeln!(out, "{}", line);
        }
    }
}

fn append_anatomy_section(out: &mut String, payload: &AppDeepInspectPayload, loc: Locale) {
    out.push_str(pick_for(
        loc,
        "\n## 包体构成\n\n",
        "\n## Bundle Anatomy\n\n",
    ));
    match payload.anatomy {
        Some(ref anatomy) => {
            let sub =
                format_bundle_anatomy_markdown(&payload.name, &payload.bundle_id, anatomy, loc);
            append_demoted_md_body(out, &sub);
        }
        None => {
            let msg = payload
                .anatomy_error
                .as_deref()
                .map(escape_md_cell)
                .unwrap_or_else(|| pick_for(loc, "不可用", "Unavailable").to_string());
            let _ = writeln!(out, "_{}_", msg);
        }
    }
}

fn append_capabilities_section(out: &mut String, payload: &AppDeepInspectPayload, loc: Locale) {
    out.push_str(pick_for(
        loc,
        "\n## 协议与文档能力\n\n",
        "\n## Capabilities & Document Types\n\n",
    ));
    match payload.capabilities {
        Some(ref caps) => {
            let sub = format_app_capabilities_markdown(caps, loc);
            append_demoted_md_body(out, &sub);
        }
        None => {
            let msg = payload
                .capabilities_error
                .as_deref()
                .map(escape_md_cell)
                .unwrap_or_else(|| pick_for(loc, "不可用", "Unavailable").to_string());
            let _ = writeln!(out, "_{}_", msg);
        }
    }
}

fn append_security_section(out: &mut String, sec: &AppSecurityProfile, loc: Locale) {
    out.push_str(pick_for(
        loc,
        "\n## 签名与安全画像\n\n",
        "\n## Security Profile\n\n",
    ));
    let auth = if sec.authority.trim().is_empty() {
        "-".into()
    } else {
        escape_md_cell(&sec.authority)
    };
    let team = if sec.team_id.trim().is_empty() {
        "-".into()
    } else {
        format!("`{}`", escape_md_cell(&sec.team_id))
    };
    let yes_no = |b: bool| {
        pick_for(
            loc,
            if b { "已启用" } else { "未启用" },
            if b { "Enabled" } else { "Disabled" },
        )
    };
    let ents = if sec.sensitive_entitlements.is_empty() {
        pick_for(loc, "无", "None").to_string()
    } else {
        sec.sensitive_entitlements
            .iter()
            .map(|e| format!("`{}`", escape_md_cell(e)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    push_md_kv(out, loc, "签名主体", "Authority", &auth);
    push_md_kv(out, loc, "Team ID", "Team ID", &team);
    push_md_kv(
        out,
        loc,
        "公证状态",
        "Notarization",
        &escape_md_cell(&sec.notarized_status),
    );
    push_md_kv(
        out,
        loc,
        "Hardened Runtime",
        "Hardened Runtime",
        yes_no(sec.hardened_runtime),
    );
    push_md_kv(
        out,
        loc,
        "App Sandbox",
        "App Sandbox",
        yes_no(sec.sandboxed),
    );
    let sys_ext = pick_for(
        loc,
        if sec.has_system_extension {
            "包含"
        } else {
            "无"
        },
        if sec.has_system_extension {
            "Yes"
        } else {
            "No"
        },
    );
    push_md_kv(out, loc, "系统扩展", "System Extension", sys_ext);
    push_md_kv(out, loc, "敏感权限", "Sensitive Entitlements", &ents);
}

/// 将单应用深度检视载荷格式化为双语 Markdown 诊断报告。
pub fn format_app_deep_inspect_markdown(payload: &AppDeepInspectPayload, loc: Locale) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# {} — {}\n",
        escape_md_cell(&payload.name),
        pick_for(loc, "应用深度检视报告", "App Deep Inspection")
    );
    out.push_str(pick_for(loc, "## 基础资产\n\n", "## Overview\n\n"));
    let size_text = format!(
        "{} ({} {} + {} {})",
        format_size(payload.total_size_bytes),
        pick_for(loc, "本体", "App"),
        format_size(payload.app_size_bytes),
        pick_for(loc, "关联数据", "Data"),
        format_size(payload.residual_size_bytes)
    );
    let status = pick_for(
        loc,
        if payload.running {
            "运行中"
        } else {
            "未运行"
        },
        if payload.running { "Running" } else { "Idle" },
    );
    push_md_kv(
        &mut out,
        loc,
        "Bundle ID",
        "Bundle ID",
        &format!("`{}`", escape_md_cell(&payload.bundle_id)),
    );
    push_md_kv(
        &mut out,
        loc,
        "版本",
        "Version",
        &escape_md_cell(&payload.version),
    );
    push_md_kv(
        &mut out,
        loc,
        "架构",
        "Architecture",
        payload.arch.label_for(loc),
    );
    push_md_kv(
        &mut out,
        loc,
        "安装来源",
        "Source",
        payload.source.label_for(loc),
    );
    push_md_kv(&mut out, loc, "运行状态", "Status", status);
    push_md_kv(&mut out, loc, "总占用", "Total Size", &size_text);
    push_md_kv(
        &mut out,
        loc,
        "路径",
        "Path",
        &format!("`{}`", escape_md_cell(&payload.path)),
    );
    append_anatomy_section(&mut out, payload, loc);
    append_capabilities_section(&mut out, payload, loc);
    if let Some(ref sec) = payload.security {
        append_security_section(&mut out, sec, loc);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ResidualFile;

    fn mk_app(id: usize, name: &str, arch: Arch, source: AppSource, mb: u64) -> AppEntry {
        let slug = name.to_lowercase().replace(' ', "");
        AppEntry {
            id,
            name: name.into(),
            icon_text: "AP".into(),
            icon_color: 0x2563eb,
            icon_png_path: None,
            bundle_id: format!("com.example.{slug}"),
            version: "2.1.0".into(),
            build_version: Some("210".into()),
            new_version: None,
            sparkle_feed: None,
            source,
            arch,
            signed_by: "Developer ID".into(),
            path: format!("/Applications/{name}.app"),
            binary_size_bytes: mb * 1024 * 1024,
            last_opened_days: 1,
            last_opened_label: "1d".into(),
            running: false,
            protected: source == AppSource::System,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    #[test]
    fn parses_arch_sort_and_source_filters() {
        for (raw, expected) in [
            ("arm64", Some(AppArchFilter::AppleSilicon)),
            ("Apple-Silicon", Some(AppArchFilter::AppleSilicon)),
            ("intel", Some(AppArchFilter::Intel)),
            ("x86_64", Some(AppArchFilter::Intel)),
            ("universal", Some(AppArchFilter::Universal)),
            ("unknown", None),
        ] {
            assert_eq!(AppArchFilter::parse(raw), expected);
        }
        for (raw, expected) in [
            ("size", Some(AppListSort::SizeDesc)),
            ("name", Some(AppListSort::NameAsc)),
            ("last-used", Some(AppListSort::LastUsedAsc)),
            ("bogus", None),
        ] {
            assert_eq!(AppListSort::parse(raw), expected);
        }
        for (raw, expected) in [
            ("brew", Some(AppSource::Homebrew)),
            ("MAS", Some(AppSource::AppStore)),
            ("direct", Some(AppSource::Manual)),
            ("system", Some(AppSource::System)),
            ("nope", None),
        ] {
            assert_eq!(parse_app_source_filter(raw), expected);
        }
    }

    #[test]
    fn query_apps_filters_sorts_and_truncates() {
        let mut a1 = mk_app(1, "Beta", Arch::Intel, AppSource::Homebrew, 50);
        a1.last_opened_days = 120;
        a1.residuals.push(ResidualFile {
            id: 10,
            category: "Caches".into(),
            path: "~/Library/Caches/Beta".into(),
            size_bytes: 30 * 1024 * 1024,
            is_cache: true,
            selected: true,
            shared_with: vec![],
        });
        let mut a2 = mk_app(2, "Alpha", Arch::Universal, AppSource::Manual, 200);
        a2.last_opened_days = 5;
        a2.running = true;
        let mut a3 = mk_app(3, "Gamma", Arch::Arm64, AppSource::AppStore, 10);
        a3.last_opened_days = 95;
        let mut a4 = mk_app(4, "Delta", Arch::Intel, AppSource::Homebrew, 120);
        a4.last_opened_days = 10;
        let mut web = mk_app(5, "WebMail", Arch::Arm64, AppSource::Manual, 5);
        web.bundle_id = "com.apple.Safari.WebApp.abc".into();
        web.web_app_url = Some("https://mail.example.com".into());
        let apps = vec![a1, a2, a3, a4, web];

        let q = AppListQuery {
            arch: AppArchFilter::Intel,
            source: Some("brew".into()),
            min_size_mb: Some(70),
            sort: AppListSort::SizeDesc,
            ..Default::default()
        };
        let res: Vec<&str> = query_apps(&apps, &q)
            .into_iter()
            .map(|a| a.name.as_str())
            .collect();
        assert_eq!(res, vec!["Delta", "Beta"]);

        let unused = query_apps(
            &apps,
            &AppListQuery {
                unused_days: Some(90),
                sort: AppListSort::LastUsedAsc,
                limit: Some(1),
                ..Default::default()
            },
        );
        assert_eq!(unused.len(), 1);
        assert_eq!(unused[0].name, "Beta");

        let running = query_apps(
            &apps,
            &AppListQuery {
                running_only: true,
                search: Some("ALPHA".into()),
                sort: AppListSort::NameAsc,
                ..Default::default()
            },
        );
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].bundle_id, "com.example.alpha");

        let arm_only = query_apps(
            &apps,
            &AppListQuery {
                arch: AppArchFilter::AppleSilicon,
                ..Default::default()
            },
        );
        assert_eq!(arm_only.len(), 1);
        assert_eq!(arm_only[0].name, "Gamma");
    }

    #[test]
    fn resolve_app_target_enforces_precedence_and_reports_ambiguity() {
        let mut a1 = mk_app(1, "Docker", Arch::Arm64, AppSource::Homebrew, 100);
        a1.bundle_id = "com.docker.docker".into();
        let mut a2 = mk_app(2, "Docker Helper", Arch::Arm64, AppSource::Manual, 50);
        a2.bundle_id = "com.docker.helper".into();
        let mut a3 = mk_app(3, "Slack", Arch::Universal, AppSource::AppStore, 80);
        a3.bundle_id = "com.tinyspeck.slackmacgap".into();
        let apps = vec![a1, a2, a3];

        assert_eq!(
            resolve_app_target(&apps, "docker", Locale::En)
                .unwrap()
                .bundle_id,
            "com.docker.docker"
        );
        assert_eq!(
            resolve_app_target(&apps, "com.tinyspeck.slackmacgap", Locale::ZhHans)
                .unwrap()
                .name,
            "Slack"
        );
        assert_eq!(
            resolve_app_target(&apps, "slackmac", Locale::En)
                .unwrap()
                .name,
            "Slack"
        );

        let ambig = resolve_app_target(&apps, "com.docker", Locale::ZhHans).unwrap_err();
        assert!(ambig.contains("Docker") && ambig.contains("Docker Helper"));
        assert!(
            resolve_app_target(&apps, "NonExistentApp", Locale::En)
                .unwrap_err()
                .contains("NonExistentApp")
        );
        assert!(
            resolve_app_target(&apps, "   ", Locale::ZhHans)
                .unwrap_err()
                .contains("Bundle ID")
        );
    }

    #[test]
    fn build_app_deep_inspect_aggregates_anatomy_and_capabilities_and_formats_markdown() {
        let tmp =
            std::env::temp_dir().join(format!("appcycle_cli_query_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let app_dir = tmp.join("InspectTest.app");
        let contents = app_dir.join("Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        std::fs::write(contents.join("MacOS/InspectTest"), vec![0u8; 4096]).unwrap();
        let plist_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>InspectTest</string>
  <key>CFBundleIdentifier</key><string>com.example.inspecttest</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>CFBundleURLTypes</key><array><dict>
    <key>CFBundleURLName</key><string>Inspect URL</string>
    <key>CFBundleURLSchemes</key><array><string>inspecttest</string></array>
  </dict></array>
  <key>CFBundleDocumentTypes</key><array><dict>
    <key>CFBundleTypeRole</key><string>Editor</string>
    <key>CFBundleTypeExtensions</key><array><string>md</string><string>json</string></array>
  </dict></array>
</dict></plist>"#;
        std::fs::write(contents.join("Info.plist"), plist_xml).unwrap();

        let mut app = mk_app(9, "InspectTest", Arch::Arm64, AppSource::Homebrew, 1);
        app.path = app_dir.to_string_lossy().to_string();

        let mut payload = build_app_deep_inspect(&app, false);
        assert!(payload.security.is_none());
        assert!(
            payload
                .anatomy
                .as_ref()
                .expect("anatomy present")
                .total_files
                >= 2
        );
        let caps = payload.capabilities.as_ref().expect("capabilities present");
        assert_eq!(caps.url_schemes.len(), 1);
        assert_eq!(caps.url_schemes[0].scheme, "inspecttest");
        assert_eq!(caps.documents.extensions, vec!["json", "md"]);

        payload.security = Some(AppSecurityProfile {
            bundle_id: "com.example.inspecttest".into(),
            team_id: "TEAM123456".into(),
            authority: "Developer ID Application: Example Corp".into(),
            notarized_status: "Notarized".into(),
            notarized_ok: true,
            hardened_runtime: true,
            sandboxed: false,
            has_system_extension: false,
            sensitive_entitlements: vec!["com.apple.security.cs.allow-jit".into()],
        });

        let md_zh = format_app_deep_inspect_markdown(&payload, Locale::ZhHans);
        assert!(md_zh.contains("InspectTest") && md_zh.contains("inspecttest://"));
        assert!(md_zh.contains(".json") && md_zh.contains(".md"));
        assert!(md_zh.contains("TEAM123456") && md_zh.contains("com.apple.security.cs.allow-jit"));

        let md_en = format_app_deep_inspect_markdown(&payload, Locale::En);
        assert!(
            md_en.contains("App Deep Inspection")
                && md_en.contains("Developer Tools")
                && md_en.contains("Security Profile")
        );

        let csv_app = mk_app(
            10,
            "=HYPERLINK(\"http://evil\")",
            Arch::Intel,
            AppSource::Manual,
            1,
        );
        assert!(format_apps_inventory_csv(&[&csv_app], Locale::En).contains("'=HYPERLINK"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
