use crate::homebrew::is_valid_brew_package_name;
use crate::i18n::{Locale, pick_for};
use crate::models::{UpdateItem, UpdateSource};
use crate::release_date::format_published_label;
use crate::update_verify::is_https_url;

const MAX_PREVIEW_BULLETS: usize = 6;
const MAX_SUMMARY_CHARS: usize = 240;

/// 面向软件更新抽屉展示的结构化变更预览。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateNotesPreview {
    pub clean_summary: String,
    pub bullets: Vec<String>,
    pub release_page_url: Option<String>,
    pub has_security_hint: bool,
    pub has_breaking_hint: bool,
}

fn is_block_break_tag(tag_inner: &str) -> bool {
    let trimmed = tag_inner.trim();
    let lower = trimmed.to_ascii_lowercase();
    let name = lower
        .trim_start_matches('/')
        .split_whitespace()
        .next()
        .unwrap_or("");
    let is_closing = lower.starts_with('/');
    match name {
        "br" | "hr" | "li" => true,
        "p" | "div" | "tr" | "ul" | "ol" | "blockquote" | "pre" | "h1" | "h2" | "h3" | "h4"
        | "h5" | "h6" => is_closing,
        _ => false,
    }
}

fn strip_simple_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let after_lt = &rest[lt + 1..];
        let starts_like_tag = after_lt
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_alphabetic() || matches!(b, b'/' | b'!'));
        if !starts_like_tag {
            out.push('<');
            rest = after_lt;
            continue;
        }
        if let Some(gt) = after_lt.find('>') {
            let inside = &after_lt[..gt];
            if inside.contains('<') {
                out.push('<');
                rest = after_lt;
                continue;
            }
            if is_block_break_tag(inside) && !out.ends_with('\n') {
                out.push('\n');
            }
            rest = &after_lt[gt + 1..];
        } else {
            out.push('<');
            rest = after_lt;
        }
    }
    out.push_str(rest);
    out
}

fn decode_common_entities(raw: &str) -> String {
    const ENTITIES: &[(&str, &str)] = &[
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&nbsp;", " "),
    ];
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp..];
        let matched = ENTITIES.iter().find_map(|(entity, replacement)| {
            after_amp
                .strip_prefix(entity)
                .map(|tail| (*replacement, tail))
        });
        if let Some((ch, tail)) = matched {
            out.push_str(ch);
            rest = tail;
        } else {
            out.push('&');
            rest = &after_amp[1..];
        }
    }
    out.push_str(rest);
    out
}

fn collapse_inline_whitespace(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_bullet_prefix(line: &str) -> (&str, bool) {
    let trimmed = line.trim();
    for prefix in ["- ", "* ", "• ", "· "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return (rest.trim(), true);
        }
    }
    (trimmed, false)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut iter = text.chars();
    let collected: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{}…", collected.trim_end())
    } else {
        collected
    }
}

fn contains_cve_token(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find("cve") {
        let idx = offset + pos;
        let before_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let after_idx = idx + 3;
        let after_ok = after_idx >= bytes.len() || !bytes[after_idx].is_ascii_alphabetic();
        if before_ok && after_ok {
            return true;
        }
        offset = idx + 3;
    }
    false
}

fn detect_security_hint(clean_text: &str) -> bool {
    let lower = clean_text.to_ascii_lowercase();
    lower.contains("security")
        || contains_cve_token(&lower)
        || clean_text.contains("安全")
        || clean_text.contains("漏洞")
}

fn detect_breaking_hint(clean_text: &str) -> bool {
    let lower = clean_text.to_ascii_lowercase();
    lower.contains("breaking")
        || lower.contains("deprecated")
        || clean_text.contains("不兼容")
        || clean_text.contains("移除")
}

fn is_valid_github_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg.len() <= 100
        && !seg.contains("..")
        && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn derive_github_releases_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if !is_https_url(trimmed) || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let without_scheme = trimmed.strip_prefix("https://")?;
    let no_frag = without_scheme.split('#').next().unwrap_or(without_scheme);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    let mut parts = no_query.split('/');
    let host = parts.next()?;
    if !host.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let owner = parts.next()?;
    let repo = parts.next()?;
    let kind = parts.next()?;
    if !is_valid_github_segment(owner) || !is_valid_github_segment(repo) {
        return None;
    }
    if !matches!(kind.to_ascii_lowercase().as_str(), "releases" | "archive") {
        return None;
    }
    let candidate = format!("https://github.com/{owner}/{repo}/releases");
    is_https_url(&candidate).then_some(candidate)
}

fn derive_homebrew_formulae_url(item: &UpdateItem) -> Option<String> {
    if item.source != UpdateSource::Homebrew {
        return None;
    }
    let raw_pkg = item.package_name.as_deref()?.trim();
    if !is_valid_brew_package_name(raw_pkg) || raw_pkg.chars().any(char::is_whitespace) {
        return None;
    }
    let token = if let Some(t) = raw_pkg.strip_prefix("homebrew/cask/") {
        t
    } else if let Some(t) = raw_pkg.strip_prefix("homebrew/core/") {
        t
    } else if raw_pkg.contains('/') {
        // 第三方 tap 并不托管于 formulae.brew.sh
        return None;
    } else {
        raw_pkg
    };
    if !is_valid_brew_package_name(token) || token.contains('/') {
        return None;
    }
    let kind = if item.is_cask { "cask" } else { "formula" };
    let candidate = format!("https://formulae.brew.sh/{kind}/{token}");
    is_https_url(&candidate).then_some(candidate)
}

fn is_meta_manifest_url(url: &str) -> bool {
    let trimmed = url.trim();
    let no_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    let lower = no_query.to_ascii_lowercase();
    [
        ".xml", ".json", ".rss", ".atom", ".plist", ".yml", ".yaml", ".appcast",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn derive_release_page_url(item: &UpdateItem) -> Option<String> {
    if let Some(dl) = item.download_url.as_deref().map(str::trim)
        && let Some(gh) = derive_github_releases_url(dl)
    {
        return Some(gh);
    }
    if let Some(brew_url) = derive_homebrew_formulae_url(item) {
        return Some(brew_url);
    }
    if let Some(dl) = item.download_url.as_deref().map(str::trim)
        && is_https_url(dl)
        && !dl.chars().any(char::is_whitespace)
        && !is_meta_manifest_url(dl)
    {
        return Some(dl.to_string());
    }
    None
}

/// 清洗并解析单条更新的变更说明与官方发布页链接。
pub fn build_update_notes_preview(item: &UpdateItem, loc: Locale) -> UpdateNotesPreview {
    let stripped = strip_simple_html_tags(&item.notes);
    let decoded = decode_common_entities(&stripped);
    let normalized = decoded.replace("\r\n", "\n").replace('\r', "\n");

    let mut raw_lines: Vec<(String, bool)> = Vec::new();
    for line in normalized.lines() {
        let collapsed = collapse_inline_whitespace(line);
        if collapsed.is_empty() {
            continue;
        }
        let (clean_line, had_marker) = strip_bullet_prefix(&collapsed);
        if !clean_line.is_empty() {
            raw_lines.push((clean_line.to_string(), had_marker));
        }
    }

    let release_page_url = derive_release_page_url(item);

    if raw_lines.is_empty() {
        return UpdateNotesPreview {
            clean_summary: pick_for(
                loc,
                "暂无详细变更说明",
                "No detailed release notes provided",
            )
            .to_string(),
            bullets: Vec::new(),
            release_page_url,
            has_security_hint: false,
            has_breaking_hint: false,
        };
    }

    let full_text = raw_lines
        .iter()
        .map(|(line, _)| line.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let has_security_hint = detect_security_hint(&full_text);
    let has_breaking_hint = detect_breaking_hint(&full_text);

    let bullets: Vec<String> = if raw_lines.len() > 1 || raw_lines[0].1 {
        raw_lines
            .iter()
            .take(MAX_PREVIEW_BULLETS)
            .map(|(line, _)| line.clone())
            .collect()
    } else {
        Vec::new()
    };

    let joined_summary = raw_lines
        .iter()
        .map(|(line, _)| line.as_str())
        .collect::<Vec<_>>()
        .join(" · ");
    let clean_summary = truncate_chars(&joined_summary, MAX_SUMMARY_CHARS);

    UpdateNotesPreview {
        clean_summary,
        bullets,
        release_page_url,
        has_security_hint,
        has_breaking_hint,
    }
}

/// 生成单条更新的 Markdown 简要说明，便于快速复制到团队沟通工具。
pub fn format_update_item_brief_markdown(item: &UpdateItem, loc: Locale) -> String {
    let preview = build_update_notes_preview(item, loc);
    let mut out = format!(
        "### {} (`{} → {}`)\n",
        item.name.trim(),
        item.from_version.trim(),
        item.to_version.trim()
    );
    match loc {
        Locale::ZhHans => {
            out.push_str(&format!("- 来源：{}\n", item.source.label_for(loc)));
            if let Some(ts) = item.published_at {
                out.push_str(&format!(
                    "- 发布时间：{}\n",
                    format_published_label(ts, loc)
                ));
            }
            if let Some(url) = &preview.release_page_url {
                out.push_str(&format!("- 发布页：{}\n", url));
            }
            out.push_str("\n变更说明：\n");
        }
        Locale::En => {
            out.push_str(&format!("- Source: {}\n", item.source.label_for(loc)));
            if let Some(ts) = item.published_at {
                out.push_str(&format!(
                    "- Published: {}\n",
                    format_published_label(ts, loc)
                ));
            }
            if let Some(url) = &preview.release_page_url {
                out.push_str(&format!("- Release Page: {}\n", url));
            }
            out.push_str("\nRelease Notes:\n");
        }
    }

    if preview.bullets.is_empty() {
        out.push_str(&format!("- {}\n", preview.clean_summary));
    } else {
        for b in &preview.bullets {
            out.push_str(&format!("- {}\n", b));
        }
    }
    out
}

/// 清洗单行内联摘要文本（剥离 HTML 标签与实体），供卡片常规预览行使用。
pub fn clean_inline_notes_text(raw: &str) -> String {
    let stripped = strip_simple_html_tags(raw);
    let decoded = decode_common_entities(&stripped);
    collapse_inline_whitespace(&decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item(
        name: &str,
        pkg: Option<&str>,
        source: UpdateSource,
        is_cask: bool,
        download_url: Option<&str>,
        notes: &str,
    ) -> UpdateItem {
        UpdateItem {
            id: 1,
            app_id: None,
            name: name.to_string(),
            package_name: pkg.map(str::to_string),
            icon_text: "A".into(),
            icon_color: 0x3b82f6,
            from_version: "1.0.0".into(),
            to_version: "1.1.0".into(),
            source,
            is_cask,
            download_url: download_url.map(str::to_string),
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: notes.to_string(),
        }
    }

    #[test]
    fn empty_notes_produces_localized_fallback() {
        let item = make_item("App", None, UpdateSource::Sparkle, false, None, "   \n\t ");
        let zh = build_update_notes_preview(&item, Locale::ZhHans);
        assert!(zh.bullets.is_empty());
        assert!(zh.clean_summary.contains("暂无"));
        assert!(!zh.has_security_hint);
        assert!(!zh.has_breaking_hint);

        let en = build_update_notes_preview(&item, Locale::En);
        assert!(en.bullets.is_empty());
        assert!(en.clean_summary.contains("No detailed"));
    }

    #[test]
    fn strips_html_tags_and_decodes_entities_safely() {
        let item = make_item(
            "App",
            None,
            UpdateSource::Sparkle,
            false,
            None,
            "<p>Fix <strong>crash</strong> &amp; &lt;render&gt; bug</p><ul><li>Use &quot;new&quot; engine&#39;s cache&nbsp;</li><li>Check 1 < 2 and 3 > 1</li><li>&amp;lt;literal&amp;gt;</li></ul>",
        );
        let p = build_update_notes_preview(&item, Locale::En);
        assert_eq!(p.bullets.len(), 4);
        assert_eq!(p.bullets[0], "Fix crash & <render> bug");
        assert_eq!(p.bullets[1], "Use \"new\" engine's cache");
        assert_eq!(p.bullets[2], "Check 1 < 2 and 3 > 1");
        assert_eq!(p.bullets[3], "&lt;literal&gt;");
    }

    #[test]
    fn caps_bullets_at_six_and_strips_markers() {
        let notes = "- One\n* Two\n• Three\n· Four\n- Five\n- Six\n- Seven\n- Eight";
        let item = make_item("App", None, UpdateSource::Sparkle, false, None, notes);
        let p = build_update_notes_preview(&item, Locale::En);
        assert_eq!(
            p.bullets,
            vec!["One", "Two", "Three", "Four", "Five", "Six"]
        );
    }

    #[test]
    fn detects_security_and_breaking_hints() {
        let sec_item = make_item(
            "App",
            None,
            UpdateSource::Sparkle,
            false,
            None,
            "Addresses CVE-2026-1001 security issue",
        );
        let p1 = build_update_notes_preview(&sec_item, Locale::En);
        assert!(p1.has_security_hint);
        assert!(!p1.has_breaking_hint);

        let zh_item = make_item(
            "App",
            None,
            UpdateSource::Sparkle,
            false,
            None,
            "修复严重漏洞；注意：移除旧版配置（不兼容）",
        );
        let p2 = build_update_notes_preview(&zh_item, Locale::ZhHans);
        assert!(p2.has_security_hint);
        assert!(p2.has_breaking_hint);

        let neutral = make_item(
            "App",
            None,
            UpdateSource::Sparkle,
            false,
            None,
            "Improved archive performance",
        );
        let p3 = build_update_notes_preview(&neutral, Locale::En);
        assert!(!p3.has_security_hint);
        assert!(!p3.has_breaking_hint);
    }

    #[test]
    fn derives_release_page_urls_and_rejects_unsafe_or_manifest_urls() {
        let gh = make_item(
            "Ghostty",
            Some("ghostty"),
            UpdateSource::Homebrew,
            true,
            Some("https://github.com/ghostty-org/ghostty/releases/download/v1.1.0/Ghostty.dmg"),
            "notes",
        );
        assert_eq!(
            build_update_notes_preview(&gh, Locale::En).release_page_url,
            Some("https://github.com/ghostty-org/ghostty/releases".to_string())
        );

        let brew_cask = make_item(
            "Raycast",
            Some("raycast"),
            UpdateSource::Homebrew,
            true,
            None,
            "notes",
        );
        assert_eq!(
            build_update_notes_preview(&brew_cask, Locale::En).release_page_url,
            Some("https://formulae.brew.sh/cask/raycast".to_string())
        );

        let brew_formula = make_item(
            "ripgrep",
            Some("ripgrep"),
            UpdateSource::Homebrew,
            false,
            None,
            "notes",
        );
        assert_eq!(
            build_update_notes_preview(&brew_formula, Locale::En).release_page_url,
            Some("https://formulae.brew.sh/formula/ripgrep".to_string())
        );

        let fallback = make_item(
            "App",
            None,
            UpdateSource::Sparkle,
            false,
            Some("https://example.com/releases/1.1.0"),
            "notes",
        );
        assert_eq!(
            build_update_notes_preview(&fallback, Locale::En).release_page_url,
            Some("https://example.com/releases/1.1.0".to_string())
        );

        let manifest = make_item(
            "App",
            None,
            UpdateSource::Sparkle,
            false,
            Some("https://example.com/appcast.xml?v=2"),
            "notes",
        );
        assert_eq!(
            build_update_notes_preview(&manifest, Locale::En).release_page_url,
            None
        );

        let http_evil = make_item(
            "App",
            None,
            UpdateSource::Sparkle,
            false,
            Some("http://github.com/a/b/releases/download/v1/app.dmg"),
            "notes",
        );
        assert_eq!(
            build_update_notes_preview(&http_evil, Locale::En).release_page_url,
            None
        );

        let bad_brew = make_item(
            "Bad",
            Some("../etc/passwd"),
            UpdateSource::Homebrew,
            false,
            None,
            "notes",
        );
        assert_eq!(
            build_update_notes_preview(&bad_brew, Locale::En).release_page_url,
            None
        );
    }

    #[test]
    fn format_update_item_brief_markdown_outputs_bilingual_details() {
        let mut item = make_item(
            "Ghostty",
            Some("ghostty"),
            UpdateSource::Homebrew,
            true,
            Some("https://github.com/ghostty-org/ghostty/releases/download/v1.1.0/Ghostty.dmg"),
            "- Fast rendering\n- Bug fixes",
        );
        item.published_at = Some(1_735_689_600);

        let zh = format_update_item_brief_markdown(&item, Locale::ZhHans);
        assert!(zh.contains("### Ghostty (`1.0.0 → 1.1.0`)"));
        assert!(zh.contains("- 来源：Homebrew"));
        assert!(zh.contains("- 发布时间："));
        assert!(zh.contains("- 发布页：https://github.com/ghostty-org/ghostty/releases"));
        assert!(zh.contains("- Fast rendering"));

        let en = format_update_item_brief_markdown(&item, Locale::En);
        assert!(en.contains("- Source: Homebrew"));
        assert!(en.contains("- Published:"));
        assert!(en.contains("- Release Page: https://github.com/ghostty-org/ghostty/releases"));
        assert!(en.contains("Release Notes:"));
    }
}
