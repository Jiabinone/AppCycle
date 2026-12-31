use serde::{Deserialize, Serialize};

use super::DefaultAppCandidate;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::models::AppEntry;
use crate::security_profile::is_valid_bundle_id;

const MAX_PROBE_INPUT_LEN: usize = 128;

const DEV_EXTENSION_UTI_FALLBACKS: &[(&str, &str)] = &[
    ("rs", "public.rust-source"),
    ("toml", "public.toml"),
    ("ts", "public.typescript-source"),
    ("tsx", "com.microsoft.typescript"),
    ("py", "public.python-script"),
    ("go", "public.go-source"),
    ("log", "com.apple.log"),
    ("webp", "org.webmproject.webp"),
    ("heic", "public.heic"),
    ("mkv", "org.matroska.mkv"),
    ("md", "net.daringfireball.markdown"),
    ("markdown", "net.daringfireball.markdown"),
    ("json", "public.json"),
    ("yaml", "public.yaml"),
    ("yml", "public.yaml"),
    ("xml", "public.xml"),
    ("sh", "public.shell-script"),
    ("html", "public.html"),
    ("pdf", "com.adobe.pdf"),
    ("png", "public.png"),
    ("svg", "public.svg-image"),
    ("mp4", "public.mpeg-4"),
    ("zip", "public.zip-archive"),
    ("txt", "public.plain-text"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeTargetKind {
    FileExtension,
    Uti,
    UrlScheme,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedProbeTarget {
    pub kind: ProbeTargetKind,
    pub display_label: String,
    pub query_spec: String,
    pub is_url_scheme: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomHandlerProbeResult {
    pub raw_input: String,
    pub kind: ProbeTargetKind,
    pub resolved_spec: String,
    pub is_url_scheme: bool,
    pub current_bundle_id: Option<String>,
    pub current_app_name: String,
    pub candidates: Vec<DefaultAppCandidate>,
}

pub fn fallback_uti_for_extension(ext: &str) -> Option<&'static str> {
    let low = ext.trim_start_matches('.').to_ascii_lowercase();
    DEV_EXTENSION_UTI_FALLBACKS
        .iter()
        .find(|&&(k, _)| k == low)
        .map(|&(_, v)| v)
}

#[cfg(target_os = "macos")]
fn macos_preferred_uti_for_extension(ext: &str) -> Option<String> {
    use super::macos_ls::{CFRelease, CFStringRef, cf_string_to_rust, make_cf_string};

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn UTTypeCreatePreferredIdentifierForTag(
            in_tag_class: CFStringRef,
            in_tag: CFStringRef,
            in_conforming_to_uti: CFStringRef,
        ) -> CFStringRef;
    }

    let cf_tag_class = make_cf_string("public.filename-extension");
    let cf_ext = make_cf_string(ext);
    if cf_tag_class.is_null() || cf_ext.is_null() {
        unsafe {
            if !cf_tag_class.is_null() {
                CFRelease(cf_tag_class);
            }
            if !cf_ext.is_null() {
                CFRelease(cf_ext);
            }
        }
        return None;
    }
    // SAFETY: cf_tag_class 与 cf_ext 均有效，返回值由调用方负责释放。
    unsafe {
        let cf_uti = UTTypeCreatePreferredIdentifierForTag(cf_tag_class, cf_ext, std::ptr::null());
        CFRelease(cf_tag_class);
        CFRelease(cf_ext);
        let out = cf_string_to_rust(cf_uti);
        if !cf_uti.is_null() {
            CFRelease(cf_uti);
        }
        out
    }
}

fn resolve_extension_to_uti(ext_lower: &str) -> String {
    #[cfg(target_os = "macos")]
    if let Some(uti) = macos_preferred_uti_for_extension(ext_lower) {
        return uti;
    }
    fallback_uti_for_extension(ext_lower)
        .map(str::to_string)
        .unwrap_or_else(|| format!("public.{ext_lower}"))
}

fn is_valid_url_scheme(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn is_valid_uti(s: &str) -> bool {
    !s.is_empty()
        && s.contains('.')
        && !s.starts_with('.')
        && !s.ends_with('.')
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn is_valid_extension(ext: &str) -> bool {
    !ext.is_empty()
        && !ext.contains('.')
        && ext.bytes().any(|b| b.is_ascii_alphanumeric())
        && ext
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+'))
}

pub fn normalize_probe_input(raw: &str) -> Result<NormalizedProbeTarget, String> {
    let loc = current_locale();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(pick_for(
            loc,
            "请输入扩展名（如 .rs）、UTI（如 public.json）或 URL 协议（如 ssh://）",
            "Enter an extension (e.g. .rs), UTI (e.g. public.json), or URL scheme (e.g. ssh://)",
        )
        .into());
    }
    if trimmed.chars().count() > MAX_PROBE_INPUT_LEN {
        return Err(pick_for(
            loc,
            "探测目标过长（最多 128 个字符）",
            "Probe target is too long (max 128 characters)",
        )
        .into());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(pick_for(
            loc,
            "探测目标包含空白或非法控制字符",
            "Probe target contains whitespace or invalid control characters",
        )
        .into());
    }

    if let Some((scheme_raw, _rest)) = trimmed.split_once(':') {
        if !is_valid_url_scheme(scheme_raw) {
            return Err(pick_for(
                loc,
                "URL 协议格式无效，应符合 RFC 3986（如 ssh://、vscode://）",
                "Invalid URL scheme format (expected RFC 3986 scheme, e.g. ssh:// or vscode://)",
            )
            .into());
        }
        let scheme = scheme_raw.to_ascii_lowercase();
        return Ok(NormalizedProbeTarget {
            kind: ProbeTargetKind::UrlScheme,
            display_label: format!("{scheme}://"),
            query_spec: scheme,
            is_url_scheme: true,
        });
    }

    if !trimmed.starts_with('.') && trimmed.contains('.') {
        if !is_valid_uti(trimmed) {
            return Err(pick_for(
                loc,
                "UTI 格式无效（示例：public.json、com.adobe.pdf）",
                "Invalid UTI format (e.g. public.json, com.adobe.pdf)",
            )
            .into());
        }
        return Ok(NormalizedProbeTarget {
            kind: ProbeTargetKind::Uti,
            display_label: trimmed.to_string(),
            query_spec: trimmed.to_string(),
            is_url_scheme: false,
        });
    }

    let ext = trimmed.strip_prefix('.').unwrap_or(trimmed);
    if !is_valid_extension(ext) {
        return Err(pick_for(
            loc,
            "文件扩展名格式无效（示例：.rs、toml、tsx）",
            "Invalid file extension format (e.g. .rs, toml, tsx)",
        )
        .into());
    }
    let ext_lower = ext.to_ascii_lowercase();
    let resolved_uti = resolve_extension_to_uti(&ext_lower);
    Ok(NormalizedProbeTarget {
        kind: ProbeTargetKind::FileExtension,
        display_label: format!(".{ext_lower}"),
        query_spec: resolved_uti,
        is_url_scheme: false,
    })
}

pub(crate) fn build_probe_result(
    target: NormalizedProbeTarget,
    current_bundle_id: Option<String>,
    raw_handlers: Vec<String>,
    apps: &[AppEntry],
    loc: Locale,
) -> CustomHandlerProbeResult {
    let (current_app_name, candidates) =
        super::resolve_handlers_for_display(current_bundle_id.as_deref(), raw_handlers, apps, loc);
    CustomHandlerProbeResult {
        raw_input: target.display_label,
        kind: target.kind,
        resolved_spec: target.query_spec,
        is_url_scheme: target.is_url_scheme,
        current_bundle_id,
        current_app_name,
        candidates,
    }
}

/// 实时探测任意文件扩展名、UTI 或 URL Scheme 当前默认接管应用及全部已注册候选应用。
pub fn probe_custom_handler(
    raw_input: &str,
    apps: &[AppEntry],
) -> Result<CustomHandlerProbeResult, String> {
    let loc = current_locale();
    let target = normalize_probe_input(raw_input)?;
    #[cfg(target_os = "macos")]
    let (current_bundle_id, raw_handlers) = (
        super::macos_ls::get_default_handler(&target.query_spec, target.is_url_scheme),
        super::macos_ls::list_all_handlers(&target.query_spec, target.is_url_scheme),
    );
    #[cfg(not(target_os = "macos"))]
    let (current_bundle_id, raw_handlers): (Option<String>, Vec<String>) = (None, Vec::new());

    Ok(build_probe_result(
        target,
        current_bundle_id,
        raw_handlers,
        apps,
        loc,
    ))
}

/// 将任意已解析的 UTI 或 URL Scheme 改绑为指定 Bundle ID（不写入未注册处理器）。
pub fn set_custom_handler(
    resolved_spec: &str,
    is_url_scheme: bool,
    bundle_id: &str,
) -> Result<(), String> {
    let loc = current_locale();
    if !is_valid_bundle_id(bundle_id) {
        return Err(i18n_core::err_invalid_bundle_id(bundle_id, loc));
    }
    let spec = resolved_spec.trim();
    let spec_ok = !spec.is_empty()
        && spec.chars().count() <= MAX_PROBE_INPUT_LEN
        && !spec.chars().any(|c| c.is_control() || c.is_whitespace())
        && if is_url_scheme {
            is_valid_url_scheme(spec)
        } else {
            is_valid_uti(spec)
        };
    if !spec_ok {
        return Err(i18n_core::fmt1(
            loc,
            "无效的探测标识符或协议：",
            "Invalid UTI or URL scheme: ",
            resolved_spec,
        ));
    }

    #[cfg(target_os = "macos")]
    {
        let candidates = super::macos_ls::list_all_handlers(spec, is_url_scheme);
        if !candidates
            .iter()
            .any(|cand| cand.eq_ignore_ascii_case(bundle_id))
        {
            return Err(i18n_core::err_handler_not_registered(bundle_id, spec, loc));
        }
        if is_url_scheme && spec.eq_ignore_ascii_case("https") {
            super::macos_ls::set_default_handler("http", true, bundle_id)?;
        }
        super::macos_ls::set_default_handler(spec, is_url_scheme, bundle_id)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (spec, is_url_scheme, bundle_id);
        Err(pick_for(loc, "仅支持 macOS", "Supported on macOS only").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSource, Arch};

    fn sample_app(name: &str, bundle_id: &str) -> AppEntry {
        AppEntry {
            id: 1,
            name: name.to_string(),
            icon_text: name.chars().take(2).collect(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: bundle_id.to_string(),
            version: "1.0".to_string(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: String::new(),
            path: format!("/Applications/{name}.app"),
            binary_size_bytes: 0,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    #[test]
    fn normalize_rejects_empty_too_long_and_invalid_chars() {
        assert!(normalize_probe_input("").is_err());
        assert!(normalize_probe_input("   \t\n ").is_err());
        assert!(normalize_probe_input(&"a".repeat(129)).is_err());
        assert!(normalize_probe_input("bad space").is_err());
        assert!(normalize_probe_input("foo\x00bar").is_err());
        assert!(normalize_probe_input("..rs").is_err());
        assert!(normalize_probe_input(".rs.").is_err());
        assert!(normalize_probe_input("public..json").is_err());
        assert!(normalize_probe_input("123://").is_err());
        assert!(normalize_probe_input(":foo").is_err());
        assert!(normalize_probe_input(".").is_err());
        assert!(normalize_probe_input("public.").is_err());
        assert!(normalize_probe_input("+++").is_err());
    }

    #[test]
    fn normalize_recognizes_url_schemes() {
        let ssh = normalize_probe_input("  SSH://  ").unwrap();
        assert_eq!(ssh.kind, ProbeTargetKind::UrlScheme);
        assert_eq!(ssh.display_label, "ssh://");
        assert_eq!(ssh.query_spec, "ssh");
        assert!(ssh.is_url_scheme);

        let mailto = normalize_probe_input("mailto:").unwrap();
        assert_eq!(mailto.kind, ProbeTargetKind::UrlScheme);
        assert_eq!(mailto.display_label, "mailto://");
        assert_eq!(mailto.query_spec, "mailto");
        assert!(mailto.is_url_scheme);

        let vscode = normalize_probe_input("vscode+insiders://file/tmp").unwrap();
        assert_eq!(vscode.kind, ProbeTargetKind::UrlScheme);
        assert_eq!(vscode.query_spec, "vscode+insiders");
        assert!(vscode.is_url_scheme);
    }

    #[test]
    fn normalize_recognizes_utis() {
        let uti = normalize_probe_input(" public.json ").unwrap();
        assert_eq!(uti.kind, ProbeTargetKind::Uti);
        assert_eq!(uti.display_label, "public.json");
        assert_eq!(uti.query_spec, "public.json");
        assert!(!uti.is_url_scheme);

        let pdf = normalize_probe_input("com.adobe.pdf").unwrap();
        assert_eq!(pdf.kind, ProbeTargetKind::Uti);
        assert_eq!(pdf.query_spec, "com.adobe.pdf");
        assert!(!pdf.is_url_scheme);
    }

    #[test]
    fn normalize_recognizes_file_extensions_and_fallbacks() {
        for ext in [
            "rs", "toml", "ts", "tsx", "py", "go", "log", "webp", "heic", "mkv",
        ] {
            assert!(fallback_uti_for_extension(ext).is_some(), "missing {ext}");
        }

        let toml = normalize_probe_input(".TOML").unwrap();
        assert_eq!(toml.kind, ProbeTargetKind::FileExtension);
        assert_eq!(toml.display_label, ".toml");
        assert!(!toml.is_url_scheme);
        assert!(!toml.query_spec.is_empty());

        let py = normalize_probe_input("py").unwrap();
        assert_eq!(py.kind, ProbeTargetKind::FileExtension);
        assert_eq!(py.display_label, ".py");
        assert!(!py.is_url_scheme);
        assert!(!py.query_spec.is_empty());
    }

    #[test]
    fn build_probe_result_maps_names_and_sorts_current_first() {
        let target = NormalizedProbeTarget {
            kind: ProbeTargetKind::FileExtension,
            display_label: ".rs".to_string(),
            query_spec: "public.rust-source".to_string(),
            is_url_scheme: false,
        };
        let apps = vec![
            sample_app("Zed", "dev.zed.Zed"),
            sample_app("VS Code", "com.microsoft.VSCode"),
        ];
        let res = build_probe_result(
            target.clone(),
            Some("dev.zed.Zed".to_string()),
            vec![
                "com.microsoft.VSCode".to_string(),
                "dev.zed.Zed".to_string(),
                "com.apple.TextEdit".to_string(),
            ],
            &apps,
            Locale::En,
        );
        assert_eq!(res.raw_input, ".rs");
        assert_eq!(res.resolved_spec, "public.rust-source");
        assert_eq!(res.current_app_name, "Zed");
        assert_eq!(res.candidates.len(), 3);
        assert_eq!(res.candidates[0].bundle_id, "dev.zed.Zed");
        assert_eq!(res.candidates[1].display_name, "TextEdit");
        assert_eq!(res.candidates[2].display_name, "VS Code");

        let empty_res = build_probe_result(target, None, Vec::new(), &apps, Locale::ZhHans);
        assert_eq!(empty_res.current_app_name, "系统默认");
        assert!(empty_res.candidates.is_empty());
    }

    #[test]
    fn probe_and_set_custom_handler_validate_inputs_without_mutating_system() {
        assert!(probe_custom_handler("", &[]).is_err());
        assert!(probe_custom_handler("invalid space", &[]).is_err());

        let json_probe = probe_custom_handler("public.json", &[]).unwrap();
        assert_eq!(json_probe.kind, ProbeTargetKind::Uti);
        assert_eq!(json_probe.resolved_spec, "public.json");
        assert!(!json_probe.is_url_scheme);

        assert!(set_custom_handler("public.json", false, "bad bundle id").is_err());
        assert!(set_custom_handler("", false, "com.apple.TextEdit").is_err());
        assert!(set_custom_handler("invalid_uti_no_dot", false, "com.apple.TextEdit").is_err());
        assert!(set_custom_handler("123bad", true, "com.apple.Safari").is_err());
        assert!(
            set_custom_handler(
                "public.json",
                false,
                "com.appcycle.nonexistent.handler.test"
            )
            .is_err()
        );
    }
}
