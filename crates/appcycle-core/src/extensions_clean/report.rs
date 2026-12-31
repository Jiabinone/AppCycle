use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::extensions::{ExtensionItem, ExtensionKind, ExtensionStateTone};
use crate::fs_utils::{
    compact_local_timestamp_now, home_dir, now_timestamp_label, unique_export_path,
    write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;

/// 系统扩展与孤儿插件审计统计摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ExtensionsAuditSummary {
    pub total_count: usize,
    pub system_extension_count: usize,
    pub app_plugin_count: usize,
    pub browser_extension_count: usize,
    pub input_method_count: usize,
    pub quicklook_spotlight_count: usize,
    pub active_or_enabled_count: usize,
    pub disabled_count: usize,
    pub orphan_count: usize,
    pub removable_count: usize,
}

#[derive(Serialize)]
struct ExtensionsAuditExport<'a> {
    generated_at: String,
    summary: ExtensionsAuditSummary,
    extensions: &'a [ExtensionItem],
}

/// 统计扩展清单各分类、状态、未匹配宿主（孤儿扩展）及可移除数量。
pub fn summarize_extensions(items: &[ExtensionItem]) -> ExtensionsAuditSummary {
    let mut summary = ExtensionsAuditSummary {
        total_count: items.len(),
        ..ExtensionsAuditSummary::default()
    };
    for item in items {
        match item.kind {
            ExtensionKind::SystemExtension => summary.system_extension_count += 1,
            ExtensionKind::AppPlugin => summary.app_plugin_count += 1,
            ExtensionKind::BrowserExtension => summary.browser_extension_count += 1,
            ExtensionKind::InputMethod => summary.input_method_count += 1,
            ExtensionKind::QuickLookOrSpotlight => summary.quicklook_spotlight_count += 1,
        }
        match item.state_display_for(Locale::En).1 {
            ExtensionStateTone::Active | ExtensionStateTone::Enabled => {
                summary.active_or_enabled_count += 1;
            }
            ExtensionStateTone::Disabled => summary.disabled_count += 1,
            ExtensionStateTone::Neutral => {}
        }
        if item.orphan_residual {
            summary.orphan_count += 1;
        }
        if item.is_removable() {
            summary.removable_count += 1;
        }
    }
    summary
}

fn build_search_haystack(item: &ExtensionItem) -> String {
    let (state_zh, _) = item.state_display_for(Locale::ZhHans);
    let (state_en, _) = item.state_display_for(Locale::En);
    format!(
        "{} {} {} {} {} {} {} {} {} {}",
        item.name,
        item.identifier,
        item.host_app.as_deref().unwrap_or(""),
        item.host_bundle_id.as_deref().unwrap_or(""),
        item.path.as_deref().unwrap_or(""),
        item.kind.label_for(Locale::ZhHans),
        item.kind.label_for(Locale::En),
        item.state,
        state_zh,
        state_en,
    )
    .to_lowercase()
}

fn strip_semantic_prefix<'a>(tok: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| tok.strip_prefix(p))
}

/// 判断扩展条目是否匹配查询串（兼容普通模糊子串，并支持 `orphan:`/`孤儿:`、`system:`、`removable:` 语义前缀）。
pub fn matches_extension_query(item: &ExtensionItem, query: &str) -> bool {
    let tokens: Vec<String> = query
        .trim()
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if tokens.is_empty() {
        return true;
    }

    let haystack = build_search_haystack(item);
    for tok in &tokens {
        if let Some(rest) = strip_semantic_prefix(tok, &["orphan:", "孤儿:", "孤儿："]) {
            if !item.orphan_residual {
                return false;
            }
            if !rest.is_empty() && !haystack.contains(rest) {
                return false;
            }
        } else if let Some(rest) = strip_semantic_prefix(tok, &["system:"]) {
            if item.kind != ExtensionKind::SystemExtension {
                return false;
            }
            if !rest.is_empty() && !haystack.contains(rest) {
                return false;
            }
        } else if let Some(rest) = strip_semantic_prefix(tok, &["removable:"]) {
            if !item.is_removable() {
                return false;
            }
            if !rest.is_empty() && !haystack.contains(rest) {
                return false;
            }
        } else if !haystack.contains(tok.as_str()) {
            return false;
        }
    }
    true
}

fn strip_ansi_sequences(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                    continue;
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.peek() == Some(&'\\')) {
                            if c == '\x1b' {
                                chars.next();
                            }
                            break;
                        }
                    }
                    continue;
                }
                _ => continue,
            }
        }
        out.push(ch);
    }
    out
}

fn sanitize_md_cell(raw: &str) -> String {
    let no_ansi = strip_ansi_sequences(raw);
    let mut out = String::with_capacity(no_ansi.len());
    let mut prev_ws = false;
    for ch in no_ansi.chars() {
        match ch {
            '|' => {
                out.push_str("\\|");
                prev_ws = false;
            }
            '\r' | '\n' | '\t' | ' ' => {
                if !prev_ws {
                    out.push(' ');
                    prev_ws = true;
                }
            }
            _ if ch.is_control() => {}
            _ => {
                out.push(ch);
                prev_ws = false;
            }
        }
    }
    out.trim().to_string()
}

fn sanitize_md_code(raw: &str) -> String {
    sanitize_md_cell(raw).replace('`', "'")
}

/// 生成中英双语 Markdown 系统扩展与孤儿插件安全审计报告。
pub fn format_extensions_markdown(items: &[ExtensionItem], locale: Locale) -> String {
    let summary = summarize_extensions(items);
    let mut out = String::new();

    let _ = writeln!(
        out,
        "# {}\n",
        pick_for(
            locale,
            "AppCycle · 系统扩展与孤儿插件安全审计报告",
            "AppCycle · System Extensions & Orphan Audit Report",
        )
    );
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(locale, "生成时间", "Generated"),
        now_timestamp_label()
    );
    let summary_line = match locale {
        Locale::ZhHans => format!(
            "- **总览统计**: 共 {} 项 · 系统扩展 {} · App 插件 {} · 浏览器扩展 {} · 输入法 {} · QuickLook/Spotlight {} · 活跃/启用 {} · 已禁用 {} · 未匹配宿主(孤儿) {} · 可移除 {}",
            summary.total_count,
            summary.system_extension_count,
            summary.app_plugin_count,
            summary.browser_extension_count,
            summary.input_method_count,
            summary.quicklook_spotlight_count,
            summary.active_or_enabled_count,
            summary.disabled_count,
            summary.orphan_count,
            summary.removable_count,
        ),
        Locale::En => format!(
            "- **Summary**: {} total · System Extensions {} · App Plugins {} · Browser Extensions {} · Input Methods {} · QuickLook/Spotlight {} · Active/Enabled {} · Disabled {} · Unmatched Host (Orphan) {} · Removable {}",
            summary.total_count,
            summary.system_extension_count,
            summary.app_plugin_count,
            summary.browser_extension_count,
            summary.input_method_count,
            summary.quicklook_spotlight_count,
            summary.active_or_enabled_count,
            summary.disabled_count,
            summary.orphan_count,
            summary.removable_count,
        ),
    };
    let _ = writeln!(out, "{summary_line}\n");

    if items.is_empty() {
        let _ = writeln!(
            out,
            "> {}",
            pick_for(
                locale,
                "当前视图下无系统扩展或插件记录。",
                "No system extensions or plugins in the current view.",
            )
        );
        return out;
    }

    let orphans: Vec<&ExtensionItem> = items.iter().filter(|i| i.orphan_residual).collect();
    if orphans.is_empty() {
        let _ = writeln!(
            out,
            "> {}\n",
            pick_for(
                locale,
                "未检测到未匹配宿主（孤儿）扩展。",
                "No unmatched-host (orphan) extensions detected.",
            )
        );
    } else {
        let _ = writeln!(
            out,
            "## {}\n",
            match locale {
                Locale::ZhHans => format!("未匹配宿主（孤儿扩展）警示 ({})", orphans.len()),
                Locale::En => format!(
                    "Unmatched Host (Orphan Extensions) Alert ({})",
                    orphans.len()
                ),
            }
        );
        for item in orphans {
            let (state_label, _) = item.state_display_for(locale);
            let path_part = item
                .path
                .as_deref()
                .map(|p| format!(" · `{}`", sanitize_md_code(p)))
                .unwrap_or_default();
            let rem_tag = if item.is_removable() {
                pick_for(locale, " · [可移除]", " · [Removable]")
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "- **{}** ({}) — `{}` · {}{}{}",
                sanitize_md_cell(&item.name),
                sanitize_md_cell(item.kind.label_for(locale)),
                sanitize_md_code(&item.identifier),
                sanitize_md_cell(&state_label),
                path_part,
                rem_tag,
            );
        }
        out.push('\n');
    }

    let _ = writeln!(
        out,
        "## {}\n",
        pick_for(locale, "完整扩展清单", "Full Extensions Inventory")
    );
    let _ = writeln!(
        out,
        "{}\n| --- | --- | --- | --- | --- |",
        pick_for(
            locale,
            "| 名称 | 类型 | 状态 | 宿主 | Identifier |",
            "| Name | Kind | Status | Host | Identifier |",
        )
    );
    for item in items {
        let (state_label, _) = item.state_display_for(locale);
        let host_col = if let Some(host) = item.host_app.as_deref().filter(|s| !s.trim().is_empty())
        {
            sanitize_md_cell(host)
        } else if item.orphan_residual {
            pick_for(locale, "未匹配宿主 (孤儿)", "Unmatched Host (Orphan)").to_string()
        } else {
            "-".to_string()
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | `{}` |",
            sanitize_md_cell(&item.name),
            sanitize_md_cell(item.kind.label_for(locale)),
            sanitize_md_cell(&state_label),
            host_col,
            sanitize_md_code(&item.identifier),
        );
    }
    out
}

fn ensure_real_export_dir(dir: &Path, loc: Locale) -> Result<(), String> {
    if std::fs::symlink_metadata(dir).is_err() {
        std::fs::create_dir_all(dir).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "校验导出目录失败：",
            "Failed to inspect export directory: ",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            loc,
            "导出目录无效或为符号链接",
            "Export directory is invalid or a symbolic link",
        )
        .into());
    }
    Ok(())
}

fn export_extensions_json_to_dir_at(
    items: &[ExtensionItem],
    dir: &Path,
    stamp: &str,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    ensure_real_export_dir(dir, loc)?;
    let payload = ExtensionsAuditExport {
        generated_at: now_timestamp_label(),
        summary: summarize_extensions(items),
        extensions: items,
    };
    let json = serde_json::to_string_pretty(&payload).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化扩展审计报告失败：",
            "Failed to serialize extensions audit report: ",
            e,
        )
    })?;
    let path = unique_export_path(dir, &format!("AppCycle-Extensions-{stamp}"), "json");
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将扩展审计清单原子写入指定目录（`AppCycle-Extensions-<YYYYMMDD-HHMMSS>.json`，权限 `0o600`，拒绝符号链接）。
pub fn export_extensions_json_to_dir(
    items: &[ExtensionItem],
    dir: &Path,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp_now();
    export_extensions_json_to_dir_at(items, dir, &stamp)
}

/// 将扩展审计清单原子写入 `~/Downloads/AppCycle-Extensions-<YYYYMMDD-HHMMSS>.json`（`0o600` 权限）。
pub fn export_extensions_json_to_downloads(items: &[ExtensionItem]) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    export_extensions_json_to_dir(items, &downloads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn mk_item(
        kind: ExtensionKind,
        name: &str,
        identifier: &str,
        state: &str,
        host_app: Option<&str>,
        path: Option<&str>,
        orphan: bool,
    ) -> ExtensionItem {
        ExtensionItem {
            id: 1,
            kind,
            name: name.to_string(),
            identifier: identifier.to_string(),
            version: "1.0".to_string(),
            state: state.to_string(),
            host_app: host_app.map(str::to_string),
            host_bundle_id: None,
            path: path.map(str::to_string),
            icon_png_path: None,
            orphan_residual: orphan,
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "appcycle-ext-report-{tag}-{}-{seq}",
            std::process::id()
        ))
    }

    #[test]
    fn summarize_extensions_counts_kinds_states_orphans_and_removable() {
        let items = vec![
            mk_item(
                ExtensionKind::SystemExtension,
                "NetFilter",
                "com.example.netfilter",
                "activated enabled",
                Some("ExampleVPN"),
                None,
                false,
            ),
            mk_item(
                ExtensionKind::AppPlugin,
                "ShareExt",
                "com.example.share",
                "已禁用",
                Some("ExampleApp"),
                Some("/Applications/Example.app/Contents/PlugIns/Share.appex"),
                false,
            ),
            mk_item(
                ExtensionKind::BrowserExtension,
                "uBlock",
                "cjpalhdlnbpafiamejdnhcphjbkeiagm",
                "Chrome",
                Some("Google Chrome"),
                None,
                false,
            ),
            mk_item(
                ExtensionKind::InputMethod,
                "MyIME",
                "com.example.ime",
                "默认",
                None,
                Some("/Library/Input Methods/MyIME.app"),
                false,
            ),
            mk_item(
                ExtensionKind::QuickLookOrSpotlight,
                "OrphanQL",
                "com.dead.ql",
                "已启用",
                None,
                Some("/Library/QuickLook/OrphanQL.qlgenerator"),
                true,
            ),
        ];

        let s = summarize_extensions(&items);
        assert_eq!(s.total_count, 5);
        assert_eq!(s.system_extension_count, 1);
        assert_eq!(s.app_plugin_count, 1);
        assert_eq!(s.browser_extension_count, 1);
        assert_eq!(s.input_method_count, 1);
        assert_eq!(s.quicklook_spotlight_count, 1);
        assert_eq!(s.active_or_enabled_count, 3);
        assert_eq!(s.disabled_count, 1);
        assert_eq!(s.orphan_count, 1);
        assert_eq!(s.removable_count, 2);
        assert_eq!(summarize_extensions(&[]), ExtensionsAuditSummary::default());
    }

    #[test]
    fn matches_extension_query_supports_substrings_and_semantic_prefixes() {
        let sysext = mk_item(
            ExtensionKind::SystemExtension,
            "WireGuard Tunnel",
            "com.wireguard.macos.network-extension",
            "activated enabled",
            Some("WireGuard"),
            None,
            false,
        );
        let orphan_ql = mk_item(
            ExtensionKind::QuickLookOrSpotlight,
            "SyntaxHighlightQL",
            "org.dead.qlgenerator",
            "系统级 QuickLook",
            None,
            Some("/Library/QuickLook/SyntaxHighlight.qlgenerator"),
            true,
        );
        let normal_plugin = mk_item(
            ExtensionKind::AppPlugin,
            "FinderSync",
            "com.dropbox.finder",
            "已启用",
            Some("Dropbox"),
            Some("/Applications/Dropbox.app/Contents/PlugIns/FinderSync.appex"),
            false,
        );

        assert!(matches_extension_query(&sysext, ""));
        assert!(matches_extension_query(&sysext, "wireguard tunnel"));
        assert!(matches_extension_query(&orphan_ql, "/library/quicklook"));
        assert!(!matches_extension_query(&sysext, "dropbox"));

        assert!(matches_extension_query(&orphan_ql, "orphan:"));
        assert!(matches_extension_query(&orphan_ql, "孤儿:"));
        assert!(matches_extension_query(&orphan_ql, "ORPHAN:ql"));
        assert!(!matches_extension_query(&orphan_ql, "orphan:dropbox"));
        assert!(!matches_extension_query(&sysext, "orphan:"));
        assert!(!matches_extension_query(&normal_plugin, "孤儿:"));

        assert!(matches_extension_query(&sysext, "system:"));
        assert!(matches_extension_query(&sysext, "system:wireguard"));
        assert!(!matches_extension_query(&orphan_ql, "system:"));

        assert!(matches_extension_query(&orphan_ql, "removable:"));
        assert!(matches_extension_query(&orphan_ql, "removable:syntax"));
        assert!(!matches_extension_query(&normal_plugin, "removable:"));
    }

    #[test]
    fn format_extensions_markdown_bilingual_and_sanitized() {
        let empty_zh = format_extensions_markdown(&[], Locale::ZhHans);
        assert!(empty_zh.contains("共 0 项"));
        assert!(empty_zh.contains("无系统扩展或插件记录"));

        let items = vec![
            mk_item(
                ExtensionKind::QuickLookOrSpotlight,
                "Bad|Name\n\x1b[31mEvil\x1b[0m\x07",
                "com.evil.`pipe|id",
                "已启用",
                None,
                Some("/Library/QuickLook/Bad.qlgenerator"),
                true,
            ),
            mk_item(
                ExtensionKind::BrowserExtension,
                "Dark Reader",
                "eimadpbcbfnmbkopoojfekhnkhdbieeh",
                "Chrome",
                Some("Google Chrome"),
                None,
                false,
            ),
        ];

        let md_zh = format_extensions_markdown(&items, Locale::ZhHans);
        assert!(md_zh.contains("系统扩展与孤儿插件安全审计报告"));
        assert!(md_zh.contains("未匹配宿主（孤儿扩展）警示 (1)"));
        assert!(md_zh.contains(r"Bad\|Name Evil"));
        assert!(md_zh.contains(r"`com.evil.'pipe\|id`"));
        assert!(!md_zh.contains('\x1b'));
        assert!(!md_zh.contains('\x07'));

        let md_en = format_extensions_markdown(&items, Locale::En);
        assert!(md_en.contains("System Extensions & Orphan Audit Report"));
        assert!(md_en.contains("Unmatched Host (Orphan Extensions) Alert (1)"));
        assert!(md_en.contains("| Name | Kind | Status | Host | Identifier |"));
        assert!(md_en.contains("Unmatched Host (Orphan)"));
    }

    #[test]
    fn export_extensions_json_to_dir_writes_0600_and_rejects_symlinks() {
        let dir = temp_dir("json");
        let items = vec![mk_item(
            ExtensionKind::QuickLookOrSpotlight,
            "OrphanQL",
            "com.dead.ql",
            "已启用",
            None,
            Some("/Library/QuickLook/OrphanQL.qlgenerator"),
            true,
        )];

        let path = export_extensions_json_to_dir(&items, &dir).expect("export json");
        let fname = path.file_name().and_then(|s| s.to_str()).expect("filename");
        assert!(fname.starts_with("AppCycle-Extensions-"));
        assert!(fname.ends_with(".json"));

        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        let raw = std::fs::read_to_string(&path).expect("read json");
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        assert_eq!(parsed["summary"]["total_count"], 1);
        assert_eq!(parsed["summary"]["orphan_count"], 1);
        assert_eq!(parsed["extensions"][0]["identifier"], "com.dead.ql");

        let first =
            export_extensions_json_to_dir_at(&items, &dir, "20261231-210000").expect("first");
        let second =
            export_extensions_json_to_dir_at(&[], &dir, "20261231-210000").expect("second");
        assert_eq!(
            first.file_name().and_then(|s| s.to_str()),
            Some("AppCycle-Extensions-20261231-210000.json")
        );
        assert_eq!(
            second.file_name().and_then(|s| s.to_str()),
            Some("AppCycle-Extensions-20261231-210000-2.json")
        );
        let parsed_first: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&first).expect("read first"))
                .expect("json first");
        let parsed_second: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&second).expect("read second"))
                .expect("json second");
        assert_eq!(parsed_first["summary"]["total_count"], 1);
        assert_eq!(parsed_second["summary"]["total_count"], 0);

        let real_target = temp_dir("sym_target");
        std::fs::create_dir_all(&real_target).expect("mkdir");
        let sym_dir = temp_dir("sym_link");
        std::os::unix::fs::symlink(&real_target, &sym_dir).expect("symlink");
        assert!(export_extensions_json_to_dir(&items, &sym_dir).is_err());

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(&sym_dir);
        let _ = std::fs::remove_dir_all(&real_target);
    }
}
