use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;
use std::io::{Cursor, Read};
use std::path::Path;

use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, pick, pick_for};

const MAX_INFO_PLIST_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UrlSchemeEntry {
    pub scheme: String,
    pub name: Option<String>,
    pub role: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentTypeSummary {
    pub extensions: Vec<String>,
    pub content_types: Vec<String>,
    pub editor_count: usize,
    pub viewer_count: usize,
    pub total_declarations: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppCapabilitiesReport {
    pub app_name: String,
    pub bundle_id: String,
    pub min_macos_version: Option<String>,
    pub category_raw: Option<String>,
    pub is_agent_ui_element: bool,
    pub is_background_only: bool,
    pub high_resolution_capable: Option<bool>,
    pub auto_graphics_switching: Option<bool>,
    pub url_schemes: Vec<UrlSchemeEntry>,
    pub documents: DocumentTypeSummary,
}

fn parse_plist_bool(val: &Value) -> Option<bool> {
    match val {
        Value::Boolean(b) => Some(*b),
        Value::Integer(i) => i
            .as_signed()
            .map(|n| n != 0)
            .or_else(|| i.as_unsigned().map(|n| n != 0)),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "yes" | "true" => Some(true),
            "0" | "no" | "false" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn clean_plist_string(val: &Value) -> Option<String> {
    let raw = val.as_string()?;
    if raw
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return None;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn normalize_url_scheme(raw: &str) -> Option<String> {
    if raw.chars().any(|c| c.is_control()) {
        return None;
    }
    let trimmed = raw.trim().trim_end_matches("://").trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

fn normalize_extension(raw: &str) -> Option<String> {
    if raw.chars().any(|c| c.is_control()) {
        return None;
    }
    let trimmed = raw.trim().trim_start_matches('.').trim();
    if trimmed.is_empty()
        || trimmed == "*"
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

pub fn pretty_app_category(raw: &str, loc: Locale) -> String {
    let trimmed = raw.trim();
    let key = trimmed.to_ascii_lowercase();
    let mapped = match key.as_str() {
        "public.app-category.business" => Some(("商务", "Business")),
        "public.app-category.developer-tools" => Some(("开发工具", "Developer Tools")),
        "public.app-category.education" => Some(("教育", "Education")),
        "public.app-category.entertainment" => Some(("娱乐", "Entertainment")),
        "public.app-category.finance" => Some(("财务", "Finance")),
        "public.app-category.games" => Some(("游戏", "Games")),
        "public.app-category.graphics-design" => Some(("图形与设计", "Graphics & Design")),
        "public.app-category.healthcare-fitness" => Some(("健康健美", "Healthcare & Fitness")),
        "public.app-category.lifestyle" => Some(("生活", "Lifestyle")),
        "public.app-category.medical" => Some(("医疗", "Medical")),
        "public.app-category.music" => Some(("音乐", "Music")),
        "public.app-category.news" => Some(("新闻", "News")),
        "public.app-category.photography" => Some(("摄影", "Photography")),
        "public.app-category.productivity" => Some(("效率", "Productivity")),
        "public.app-category.reference" => Some(("参考", "Reference")),
        "public.app-category.social-networking" => Some(("社交", "Social Networking")),
        "public.app-category.sports" => Some(("体育", "Sports")),
        "public.app-category.travel" => Some(("旅游", "Travel")),
        "public.app-category.utilities" => Some(("工具", "Utilities")),
        "public.app-category.video" => Some(("视频", "Video")),
        "public.app-category.weather" => Some(("天气", "Weather")),
        _ if key.starts_with("public.app-category.") && key.ends_with("-games") => {
            Some(("游戏", "Games"))
        }
        _ => None,
    };
    if let Some((zh, en)) = mapped {
        return pick_for(loc, zh, en).to_string();
    }
    if let Some(suffix) = trimmed
        .strip_prefix("public.app-category.")
        .or_else(|| key.strip_prefix("public.app-category."))
    {
        let words: Vec<String> = suffix
            .split(['-', '_'])
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut chars = w.chars();
                match chars.next() {
                    Some(first) => {
                        let mut s = first.to_uppercase().to_string();
                        s.push_str(&chars.as_str().to_ascii_lowercase());
                        s
                    }
                    None => String::new(),
                }
            })
            .collect();
        if !words.is_empty() {
            return words.join(" ");
        }
    }
    trimmed.to_string()
}

fn collect_url_schemes(dict: &Dictionary) -> Vec<UrlSchemeEntry> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let Some(items) = dict.get("CFBundleURLTypes").and_then(Value::as_array) else {
        return out;
    };
    for item in items {
        let Some(entry) = item.as_dictionary() else {
            continue;
        };
        let name = entry.get("CFBundleURLName").and_then(clean_plist_string);
        let role = entry.get("CFBundleTypeRole").and_then(clean_plist_string);

        let mut push_raw = |raw: &str| {
            if let Some(scheme) = normalize_url_scheme(raw)
                && seen.insert(scheme.clone())
            {
                out.push(UrlSchemeEntry {
                    scheme,
                    name: name.clone(),
                    role: role.clone(),
                });
            }
        };

        match entry.get("CFBundleURLSchemes") {
            Some(Value::Array(schemes)) => {
                for s in schemes {
                    if let Some(raw) = s.as_string() {
                        push_raw(raw);
                    }
                }
            }
            Some(Value::String(single)) => push_raw(single),
            _ => {}
        }
    }
    out
}

fn collect_document_types(dict: &Dictionary) -> DocumentTypeSummary {
    let mut extensions = BTreeSet::new();
    let mut content_types = BTreeSet::new();
    let mut editor_count = 0usize;
    let mut viewer_count = 0usize;
    let mut total_declarations = 0usize;

    let Some(items) = dict.get("CFBundleDocumentTypes").and_then(Value::as_array) else {
        return DocumentTypeSummary::default();
    };

    for item in items {
        let Some(doc) = item.as_dictionary() else {
            continue;
        };
        total_declarations += 1;
        if let Some(role) = doc.get("CFBundleTypeRole").and_then(clean_plist_string) {
            match role.to_ascii_lowercase().as_str() {
                "editor" => editor_count += 1,
                "viewer" => viewer_count += 1,
                _ => {}
            }
        }
        if let Some(exts) = doc.get("CFBundleTypeExtensions").and_then(Value::as_array) {
            for ext in exts {
                if let Some(raw) = ext.as_string()
                    && let Some(clean) = normalize_extension(raw)
                {
                    extensions.insert(clean);
                }
            }
        }
        if let Some(utis) = doc.get("LSItemContentTypes").and_then(Value::as_array) {
            for uti in utis {
                if let Some(clean) = clean_plist_string(uti) {
                    content_types.insert(clean);
                }
            }
        }
    }

    DocumentTypeSummary {
        extensions: extensions.into_iter().collect(),
        content_types: content_types.into_iter().collect(),
        editor_count,
        viewer_count,
        total_declarations,
    }
}

pub fn parse_info_plist_capabilities(
    dict: &Dictionary,
    app_name: &str,
    bundle_id: &str,
) -> AppCapabilitiesReport {
    let min_macos_version = dict
        .get("LSMinimumSystemVersion")
        .and_then(clean_plist_string);
    let category_raw = dict
        .get("LSApplicationCategoryType")
        .and_then(clean_plist_string);
    let is_agent_ui_element = dict
        .get("LSUIElement")
        .and_then(parse_plist_bool)
        .unwrap_or(false);
    let is_background_only = dict
        .get("LSBackgroundOnly")
        .and_then(parse_plist_bool)
        .unwrap_or(false);
    let high_resolution_capable = dict
        .get("NSHighResolutionCapable")
        .and_then(parse_plist_bool);
    let auto_graphics_switching = dict
        .get("NSSupportsAutomaticGraphicsSwitching")
        .and_then(parse_plist_bool);

    AppCapabilitiesReport {
        app_name: app_name.to_string(),
        bundle_id: bundle_id.to_string(),
        min_macos_version,
        category_raw,
        is_agent_ui_element,
        is_background_only,
        high_resolution_capable,
        auto_graphics_switching,
        url_schemes: collect_url_schemes(dict),
        documents: collect_document_types(dict),
    }
}

pub fn inspect_app_capabilities(
    app_path: &Path,
    app_name: &str,
    bundle_id: &str,
) -> Result<AppCapabilitiesReport, String> {
    let plist_path = app_path.join("Contents").join("Info.plist");
    let file = std::fs::File::open(&plist_path).map_err(|e| {
        format!(
            "{}: {}",
            pick("无法读取 Info.plist", "Cannot read Info.plist"),
            e
        )
    })?;
    if let Ok(meta) = file.metadata()
        && meta.len() > MAX_INFO_PLIST_BYTES as u64
    {
        return Err(pick(
            "Info.plist 超过 8 MiB 安全解析上限",
            "Info.plist exceeds 8 MiB safety limit",
        )
        .to_string());
    }

    let mut buf = Vec::new();
    file.take(MAX_INFO_PLIST_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|e| {
            format!(
                "{}: {}",
                pick("读取 Info.plist 失败", "Failed to read Info.plist"),
                e
            )
        })?;
    if buf.len() > MAX_INFO_PLIST_BYTES {
        return Err(pick(
            "Info.plist 超过 8 MiB 安全解析上限",
            "Info.plist exceeds 8 MiB safety limit",
        )
        .to_string());
    }

    let value = Value::from_reader(Cursor::new(&buf)).map_err(|e| {
        format!(
            "{}: {}",
            pick("解析 Info.plist 失败", "Failed to parse Info.plist"),
            e
        )
    })?;
    let Some(dict) = value.as_dictionary() else {
        return Err(pick(
            "Info.plist 根节点不是字典对象",
            "Info.plist root value is not a dictionary",
        )
        .to_string());
    };

    Ok(parse_info_plist_capabilities(dict, app_name, bundle_id))
}

fn escape_md_cell(raw: &str) -> String {
    raw.replace('\r', "")
        .replace('\n', " ")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

pub fn format_app_capabilities_markdown(report: &AppCapabilitiesReport, loc: Locale) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}{}\n",
        pick_for(loc, "# 应用能力报告：", "# App Capabilities Report: "),
        escape_md_cell(&report.app_name)
    );
    let _ = writeln!(
        out,
        "- **Bundle ID**: `{}`",
        escape_md_cell(&report.bundle_id)
    );
    if let Some(min_ver) = &report.min_macos_version {
        let _ = writeln!(
            out,
            "- **{}**: macOS {}",
            pick_for(loc, "最低系统要求", "Minimum macOS"),
            escape_md_cell(min_ver)
        );
    }
    if let Some(cat) = &report.category_raw {
        let _ = writeln!(
            out,
            "- **{}**: {} (`{}`)",
            pick_for(loc, "应用类别", "Category"),
            escape_md_cell(&pretty_app_category(cat, loc)),
            escape_md_cell(cat)
        );
    }
    let mut flags = Vec::new();
    if report.is_agent_ui_element {
        flags.push("LSUIElement");
    }
    if report.is_background_only {
        flags.push("LSBackgroundOnly");
    }
    if report.high_resolution_capable == Some(true) {
        flags.push("NSHighResolutionCapable");
    }
    if report.auto_graphics_switching == Some(true) {
        flags.push("NSSupportsAutomaticGraphicsSwitching");
    }
    if !flags.is_empty() {
        let _ = writeln!(
            out,
            "- **{}**: {}",
            pick_for(loc, "运行环境标记", "Runtime Flags"),
            flags.join(", ")
        );
    }

    out.push_str(pick_for(
        loc,
        "\n## URL 协议 (URL Schemes)\n\n",
        "\n## URL Schemes\n\n",
    ));
    if report.url_schemes.is_empty() {
        out.push_str(pick_for(
            loc,
            "_未声明自定义 URL 协议_\n",
            "_No custom URL schemes declared_\n",
        ));
    } else {
        out.push_str(pick_for(
            loc,
            "| 协议 | 名称 | 角色 |\n| --- | --- | --- |\n",
            "| Scheme | Name | Role |\n| --- | --- | --- |\n",
        ));
        for entry in &report.url_schemes {
            let name = entry
                .name
                .as_deref()
                .map(escape_md_cell)
                .unwrap_or_else(|| "-".to_string());
            let role = entry
                .role
                .as_deref()
                .map(escape_md_cell)
                .unwrap_or_else(|| "-".to_string());
            let _ = writeln!(
                out,
                "| `{}://` | {} | {} |",
                escape_md_cell(&entry.scheme),
                name,
                role
            );
        }
    }

    out.push_str(pick_for(
        loc,
        "\n## 支持文档类型 (Document Types)\n\n",
        "\n## Supported Document Types\n\n",
    ));
    let docs = &report.documents;
    if docs.extensions.is_empty() && docs.content_types.is_empty() && docs.total_declarations == 0 {
        out.push_str(pick_for(
            loc,
            "_未声明支持的文档类型_\n",
            "_No supported document types declared_\n",
        ));
    } else {
        let _ = writeln!(
            out,
            "{}",
            match loc {
                Locale::ZhHans => format!(
                    "- **声明条数**: {}（Editor: {} / Viewer: {}）",
                    docs.total_declarations, docs.editor_count, docs.viewer_count
                ),
                Locale::En => format!(
                    "- **Declarations**: {} (Editor: {} / Viewer: {})",
                    docs.total_declarations, docs.editor_count, docs.viewer_count
                ),
            }
        );
        if !docs.extensions.is_empty() {
            let exts: Vec<String> = docs.extensions.iter().map(|e| format!("`.{e}`")).collect();
            let _ = writeln!(
                out,
                "- **{} ({})**: {}",
                pick_for(loc, "扩展名", "Extensions"),
                exts.len(),
                exts.join(", ")
            );
        }
        if !docs.content_types.is_empty() {
            let utis: Vec<String> = docs
                .content_types
                .iter()
                .map(|u| format!("`{}`", escape_md_cell(u)))
                .collect();
            let _ = writeln!(
                out,
                "- **{} ({})**: {}",
                pick_for(loc, "UTI 类型", "UTI Types"),
                utis.len(),
                utis.join(", ")
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    fn make_temp_app(prefix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "appcycle_caps_{prefix}_{}_{}.app",
            std::process::id(),
            TEST_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Contents")).expect("create Contents");
        dir
    }

    fn dict_from_xml(body: &str) -> Dictionary {
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>{body}</dict></plist>"
        );
        let val = Value::from_reader(Cursor::new(xml.as_bytes())).expect("plist");
        val.into_dictionary().expect("dict")
    }

    #[test]
    fn parses_lsui_element_and_background_bool_string_integer_variants() {
        let d_bool = dict_from_xml(
            "<key>LSUIElement</key><true/><key>LSBackgroundOnly</key><false/>\
             <key>NSHighResolutionCapable</key><true/>\
             <key>NSSupportsAutomaticGraphicsSwitching</key><true/>",
        );
        let r_bool = parse_info_plist_capabilities(&d_bool, "MenuApp", "com.test.menu");
        assert!(r_bool.is_agent_ui_element);
        assert!(!r_bool.is_background_only);
        assert_eq!(r_bool.high_resolution_capable, Some(true));
        assert_eq!(r_bool.auto_graphics_switching, Some(true));

        let d_str = dict_from_xml(
            "<key>LSUIElement</key><string>YES</string>\
             <key>LSBackgroundOnly</key><string>1</string>",
        );
        let r_str = parse_info_plist_capabilities(&d_str, "BgApp", "com.test.bg");
        assert!(r_str.is_agent_ui_element);
        assert!(r_str.is_background_only);

        let d_int = dict_from_xml(
            "<key>LSUIElement</key><integer>1</integer>\
             <key>LSBackgroundOnly</key><integer>0</integer>",
        );
        let r_int = parse_info_plist_capabilities(&d_int, "IntApp", "com.test.int");
        assert!(r_int.is_agent_ui_element);
        assert!(!r_int.is_background_only);

        let d_false_str = dict_from_xml(
            "<key>LSUIElement</key><string>false</string>\
             <key>LSBackgroundOnly</key><string>NO</string>",
        );
        let r_false = parse_info_plist_capabilities(&d_false_str, "NormalApp", "com.test.normal");
        assert!(!r_false.is_agent_ui_element);
        assert!(!r_false.is_background_only);
    }

    #[test]
    fn parses_and_deduplicates_url_schemes_preserving_order() {
        let d = dict_from_xml(
            "<key>LSMinimumSystemVersion</key><string>13.0</string>\
             <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>\
             <key>CFBundleURLTypes</key><array>\
               <dict>\
                 <key>CFBundleURLName</key><string>VS Code URL</string>\
                 <key>CFBundleTypeRole</key><string>Editor</string>\
                 <key>CFBundleURLSchemes</key><array>\
                   <string> vscode </string>\
                   <string>VSCODE</string>\
                   <string></string>\
                   <string>has space</string>\
                   <string>bad&#x07;ctrl</string>\
                 </array>\
               </dict>\
               <dict>\
                 <key>CFBundleURLName</key><string>Secondary</string>\
                 <key>CFBundleTypeRole</key><string>Viewer</string>\
                 <key>CFBundleURLSchemes</key><array>\
                   <string>vscode</string>\
                   <string>Cursor</string>\
                 </array>\
               </dict>\
             </array>",
        );
        let report = parse_info_plist_capabilities(&d, "VS Code", "com.microsoft.VSCode");
        assert_eq!(report.min_macos_version.as_deref(), Some("13.0"));
        assert_eq!(
            report.category_raw.as_deref(),
            Some("public.app-category.developer-tools")
        );
        let schemes: Vec<&str> = report
            .url_schemes
            .iter()
            .map(|s| s.scheme.as_str())
            .collect();
        assert_eq!(schemes, vec!["vscode", "cursor"]);
        assert_eq!(report.url_schemes[0].name.as_deref(), Some("VS Code URL"));
        assert_eq!(report.url_schemes[0].role.as_deref(), Some("Editor"));
        assert_eq!(report.url_schemes[1].name.as_deref(), Some("Secondary"));
    }

    #[test]
    fn parses_document_types_normalizes_extensions_filters_wildcard_and_dedups_utis() {
        let d = dict_from_xml(
            "<key>CFBundleDocumentTypes</key><array>\
               <dict>\
                 <key>CFBundleTypeRole</key><string>Editor</string>\
                 <key>CFBundleTypeExtensions</key><array>\
                   <string>.RS</string>\
                   <string>rs</string>\
                   <string>*</string>\
                   <string>  .Toml </string>\
                   <string></string>\
                 </array>\
                 <key>LSItemContentTypes</key><array>\
                   <string>public.source-code</string>\
                   <string>public.plain-text</string>\
                 </array>\
               </dict>\
               <dict>\
                 <key>CFBundleTypeRole</key><string>Viewer</string>\
                 <key>CFBundleTypeExtensions</key><array>\
                   <string>md</string>\
                 </array>\
                 <key>LSItemContentTypes</key><array>\
                   <string>public.plain-text</string>\
                   <string>net.daringfireball.markdown</string>\
                 </array>\
               </dict>\
             </array>",
        );
        let report = parse_info_plist_capabilities(&d, "Editor", "com.example.editor");
        assert_eq!(report.documents.extensions, vec!["md", "rs", "toml"]);
        assert_eq!(
            report.documents.content_types,
            vec![
                "net.daringfireball.markdown",
                "public.plain-text",
                "public.source-code"
            ]
        );
        assert_eq!(report.documents.editor_count, 1);
        assert_eq!(report.documents.viewer_count, 1);
        assert_eq!(report.documents.total_declarations, 2);
    }

    #[test]
    fn pretty_app_category_maps_known_and_unknown_values_in_both_locales() {
        assert_eq!(
            pretty_app_category("public.app-category.developer-tools", Locale::ZhHans),
            "开发工具"
        );
        assert_eq!(
            pretty_app_category("public.app-category.developer-tools", Locale::En),
            "Developer Tools"
        );
        assert_eq!(
            pretty_app_category("public.app-category.custom-studio", Locale::En),
            "Custom Studio"
        );
    }

    #[test]
    fn inspect_app_capabilities_reads_plist_and_rejects_missing_or_oversized() {
        let missing = std::env::temp_dir().join("appcycle_caps_nonexistent_999.app");
        assert!(inspect_app_capabilities(&missing, "Missing", "com.missing").is_err());

        let app = make_temp_app("valid");
        let plist_path = app.join("Contents/Info.plist");
        std::fs::write(
            &plist_path,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <plist version=\"1.0\"><dict>\
             <key>LSMinimumSystemVersion</key><string>14.0</string>\
             <key>CFBundleURLTypes</key><array><dict>\
             <key>CFBundleURLSchemes</key><array><string>demo</string></array>\
             </dict></array>\
             </dict></plist>",
        )
        .expect("write plist");
        let report =
            inspect_app_capabilities(&app, "DemoApp", "com.example.demo").expect("inspect");
        assert_eq!(report.min_macos_version.as_deref(), Some("14.0"));
        assert_eq!(report.url_schemes.len(), 1);
        assert_eq!(report.url_schemes[0].scheme, "demo");
        let _ = std::fs::remove_dir_all(&app);

        let oversized_app = make_temp_app("oversized");
        let big_plist = oversized_app.join("Contents/Info.plist");
        let big_data = vec![b' '; 8 * 1024 * 1024 + 16];
        std::fs::write(&big_plist, big_data).expect("write oversized");
        let err = inspect_app_capabilities(&oversized_app, "Big", "com.example.big")
            .expect_err("should reject >8MiB plist");
        assert!(!err.is_empty());
        let _ = std::fs::remove_dir_all(&oversized_app);
    }

    #[test]
    fn format_app_capabilities_markdown_contains_bilingual_sections_and_escapes_pipes() {
        let report = AppCapabilitiesReport {
            app_name: "Demo|App".into(),
            bundle_id: "com.example.demo".into(),
            min_macos_version: Some("14.0".into()),
            category_raw: Some("public.app-category.utilities".into()),
            is_agent_ui_element: true,
            is_background_only: false,
            high_resolution_capable: Some(true),
            auto_graphics_switching: None,
            url_schemes: vec![UrlSchemeEntry {
                scheme: "demo".into(),
                name: Some("Demo|Scheme".into()),
                role: Some("Editor".into()),
            }],
            documents: DocumentTypeSummary {
                extensions: vec!["json".into(), "md".into()],
                content_types: vec!["public.json".into()],
                editor_count: 1,
                viewer_count: 0,
                total_declarations: 1,
            },
        };

        let zh = format_app_capabilities_markdown(&report, Locale::ZhHans);
        assert!(zh.contains("Demo\\|App"));
        assert!(zh.contains("`demo://`"));
        assert!(zh.contains("Demo\\|Scheme"));
        assert!(zh.contains(".json"));
        assert!(zh.contains("LSUIElement"));

        let en = format_app_capabilities_markdown(&report, Locale::En);
        assert!(en.contains("# App Capabilities Report: Demo\\|App"));
        assert!(en.contains("Utilities"));
        assert!(en.contains("`demo://`"));
        assert!(en.contains("public.json"));
    }
}
