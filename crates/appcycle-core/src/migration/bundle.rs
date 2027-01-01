use std::collections::HashSet;
use std::fmt::Write as _;
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::default_apps::plan_import::validate_default_app_slots;
use crate::default_apps::{
    DefaultAppImportPlan, DefaultAppSlot, DefaultAppsExport, plan_default_apps_import,
    scan_default_app_slots,
};
use crate::discover::{
    CustomSourceEntry, load_custom_source_entries, save_custom_source_entries,
    validate_custom_source_entry,
};
use crate::fs_utils::{escape_markdown_cell, now_timestamp_label, write_file_atomic_nofollow};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::migration::{
    BrewfileEntry, BrewfileEntryKind, build_migration_preview,
    diff_brewfile_against_local_with_apps, parse_brewfile,
};
use crate::models::AppEntry;
use crate::toolchain_probe::inspect_installed_toolchains;

pub const BUNDLE_SCHEMA_VERSION: u32 = 1;
pub const MAX_BUNDLE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_BUNDLE_CUSTOM_SOURCES: usize = 256;
const MAX_BUNDLE_TOOLCHAINS: usize = 64;
const MAX_BUNDLE_BREWFILE_BYTES: usize = 2 * 1024 * 1024;

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(all(unix, not(target_os = "macos")))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleToolchainEntry {
    pub ecosystem: String,
    pub package_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MacMigrationBundle {
    pub schema_version: u32,
    pub generated_at: String,
    pub brewfile_text: String,
    pub default_apps: DefaultAppsExport,
    #[serde(default)]
    pub custom_sources: Vec<CustomSourceEntry>,
    #[serde(default)]
    pub toolchains: Vec<BundleToolchainEntry>,
}

fn has_parent_dir_component(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

fn too_large_bundle_err(loc: Locale) -> String {
    pick_for(
        loc,
        "换机档案超过 4 MiB 上限",
        "Migration bundle exceeds the 4 MiB limit",
    )
    .to_string()
}

fn checked_package_total(bundle: &MacMigrationBundle) -> Option<usize> {
    bundle
        .toolchains
        .iter()
        .try_fold(0usize, |sum, t| sum.checked_add(t.package_count))
}

fn validate_bundle(bundle: &MacMigrationBundle, loc: Locale) -> Result<(), String> {
    if bundle.schema_version != BUNDLE_SCHEMA_VERSION {
        return Err(match loc {
            Locale::ZhHans => format!(
                "不支持的换机档案版本 v{}（仅支持 v{}）",
                bundle.schema_version, BUNDLE_SCHEMA_VERSION
            ),
            Locale::En => format!(
                "Unsupported migration bundle schema v{} (expected v{})",
                bundle.schema_version, BUNDLE_SCHEMA_VERSION
            ),
        });
    }
    if bundle.generated_at.len() > 128 {
        return Err(pick_for(
            loc,
            "换机档案时间戳字段过长",
            "Migration bundle generated_at field is too long",
        )
        .into());
    }
    if bundle.brewfile_text.len() > MAX_BUNDLE_BREWFILE_BYTES {
        return Err(pick_for(
            loc,
            "换机档案中的 Brewfile 内容超过 2 MiB 上限",
            "Brewfile content inside migration bundle exceeds 2 MiB limit",
        )
        .into());
    }
    validate_default_app_slots(&bundle.default_apps, loc)?;
    if bundle.custom_sources.len() > MAX_BUNDLE_CUSTOM_SOURCES {
        return Err(pick_for(
            loc,
            "换机档案自定义源条目数超过安全上限",
            "Custom sources in migration bundle exceed safety limit",
        )
        .into());
    }
    if bundle.toolchains.len() > MAX_BUNDLE_TOOLCHAINS {
        return Err(pick_for(
            loc,
            "换机档案工具链生态条目数超过安全上限",
            "Toolchain entries in migration bundle exceed safety limit",
        )
        .into());
    }
    if checked_package_total(bundle).is_none() {
        return Err(pick_for(
            loc,
            "换机档案中的工具链包总数超出上限",
            "Toolchain package total exceeds the supported limit",
        )
        .into());
    }
    Ok(())
}

/// 将全栈换机档案以 `0o600` 权限原子写入目标路径（拒绝符号链接）。
pub fn export_mac_migration_bundle_to_path(
    bundle: &MacMigrationBundle,
    path: &Path,
) -> Result<(), String> {
    let loc = current_locale();
    if path.as_os_str().is_empty() || has_parent_dir_component(path) {
        return Err(pick_for(loc, "无效的导出档案路径", "Invalid bundle export path").into());
    }
    validate_bundle(bundle, loc)?;
    let json = serde_json::to_string_pretty(bundle).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化全栈换机档案失败：",
            "Failed to serialize migration bundle: ",
            e,
        )
    })?;
    // 按实际写出的字节数校验，避免覆盖旧档案后才发现新文件无法导入。
    if json.len() as u64 > MAX_BUNDLE_BYTES {
        return Err(too_large_bundle_err(loc));
    }
    write_file_atomic_nofollow(path, json.as_bytes(), 0o600)
}

/// 安全读取并校验全栈换机档案（`O_NOFOLLOW` + 4 MiB 上限 + 严格字段边界）。
pub fn load_mac_migration_bundle_from_path(path: &Path) -> Result<MacMigrationBundle, String> {
    let loc = current_locale();
    if path.as_os_str().is_empty() || has_parent_dir_component(path) {
        return Err(pick_for(loc, "无效的换机档案路径", "Invalid migration bundle path").into());
    }
    let smeta = std::fs::symlink_metadata(path).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "无法访问换机档案：",
            "Unable to access migration bundle: ",
            e,
        )
    })?;
    if smeta.file_type().is_symlink() || !smeta.is_file() {
        return Err(pick_for(
            loc,
            "拒绝读取符号链接或非普通文件",
            "Refusing to read symbolic link or non-regular file",
        )
        .into());
    }
    if smeta.len() > MAX_BUNDLE_BYTES {
        return Err(too_large_bundle_err(loc));
    }

    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    opts.custom_flags(O_NOFOLLOW_FLAG);
    let file = opts.open(path).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "打开换机档案失败：",
            "Failed to open migration bundle: ",
            e,
        )
    })?;
    let fmeta = file.metadata().map_err(|e| {
        i18n_core::fmt1(
            loc,
            "读取换机档案属性失败：",
            "Failed to inspect migration bundle metadata: ",
            e,
        )
    })?;
    if !fmeta.is_file() || fmeta.len() > MAX_BUNDLE_BYTES {
        return Err(too_large_bundle_err(loc));
    }

    let mut buf = Vec::new();
    file.take(MAX_BUNDLE_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| {
            i18n_core::fmt1(
                loc,
                "读取换机档案失败：",
                "Failed to read migration bundle: ",
                e,
            )
        })?;
    if buf.len() as u64 > MAX_BUNDLE_BYTES {
        return Err(too_large_bundle_err(loc));
    }

    let raw = String::from_utf8(buf).map_err(|_| {
        pick_for(
            loc,
            "换机档案不是有效的 UTF-8 文本",
            "Migration bundle is not valid UTF-8 text",
        )
        .to_string()
    })?;
    let json = raw.trim_start_matches('\u{feff}');
    if json.trim().is_empty() {
        return Err(pick_for(loc, "换机档案内容为空", "Migration bundle JSON is empty").into());
    }

    let bundle: MacMigrationBundle = serde_json::from_str(json).map_err(|e| {
        let (line, column) = (e.line(), e.column());
        match loc {
            Locale::ZhHans => format!("换机档案格式无效（第 {line} 行，第 {column} 列）"),
            Locale::En => format!("Invalid migration bundle at line {line}, column {column}"),
        }
    })?;
    validate_bundle(&bundle, loc)?;
    Ok(bundle)
}

#[derive(Clone, Debug)]
pub struct BundleImportPreview {
    pub bundle: MacMigrationBundle,
    pub brewfile_entries: Vec<BrewfileEntry>,
    pub default_apps_plan: DefaultAppImportPlan,
    pub new_custom_source_count: usize,
    pub toolchain_ecosystem_count: usize,
    pub toolchain_package_count: usize,
}

/// 聚合当前 Mac 软件栈（Brewfile + 默认应用槽位 + 自定义软件源 + 开发工具链）构建全栈换机档案。
pub fn build_mac_migration_bundle(apps: &[AppEntry]) -> MacMigrationBundle {
    let generated_at = now_timestamp_label();
    let preview = build_migration_preview(apps);
    let slots = scan_default_app_slots(apps);
    let custom_sources = load_custom_source_entries();
    let toolchains = inspect_installed_toolchains()
        .ecosystems
        .into_iter()
        .map(|(ecosystem, package_count)| BundleToolchainEntry {
            ecosystem,
            package_count,
        })
        .collect();
    MacMigrationBundle {
        schema_version: BUNDLE_SCHEMA_VERSION,
        generated_at: generated_at.clone(),
        brewfile_text: preview.brewfile_text,
        default_apps: DefaultAppsExport {
            exported_at: generated_at,
            slot_count: slots.len(),
            slots,
        },
        custom_sources,
        toolchains,
    }
}

fn norm_source_name(name: &str) -> String {
    name.trim().to_lowercase()
}

fn norm_source_url(url: &str) -> String {
    url.trim().trim_end_matches('/').to_lowercase()
}

/// 纯函数合并自定义源：调用 `validate_custom_source_entry` 校验并按名称或 URL 幂等去重，返回 `(合并结果, 新增条数)`。
pub fn merge_custom_source_lists(
    existing: &[CustomSourceEntry],
    incoming: &[CustomSourceEntry],
) -> (Vec<CustomSourceEntry>, usize) {
    let mut seen_names: HashSet<String> = existing
        .iter()
        .map(|e| norm_source_name(&e.name))
        .filter(|s| !s.is_empty())
        .collect();
    let mut seen_urls: HashSet<String> = existing
        .iter()
        .filter_map(|e| e.url.as_deref())
        .map(norm_source_url)
        .filter(|s| !s.is_empty())
        .collect();

    let mut merged = existing.to_vec();
    let mut added = 0usize;
    for item in incoming {
        let Ok(clean) = validate_custom_source_entry(item) else {
            continue;
        };
        let n_key = norm_source_name(&clean.name);
        let u_key = clean.url.as_deref().map(norm_source_url);
        let dup_name = seen_names.contains(&n_key);
        let dup_url = u_key.as_ref().is_some_and(|u| seen_urls.contains(u));
        if dup_name || dup_url {
            continue;
        }
        seen_names.insert(n_key);
        if let Some(u) = u_key {
            seen_urls.insert(u);
        }
        merged.push(clean);
        added += 1;
    }
    (merged, added)
}

/// 校验并按 URL/名称幂等合并自定义软件源至本机配置，返回实际新增条数。
pub fn merge_bundle_custom_sources(bundle_sources: &[CustomSourceEntry]) -> Result<usize, String> {
    let existing = load_custom_source_entries();
    let (merged, added) = merge_custom_source_lists(&existing, bundle_sources);
    if added > 0 {
        save_custom_source_entries(&merged)?;
    }
    Ok(added)
}

/// 只有存在 Brewfile 条目时才查询本机软件包。
pub fn analyze_bundle_import_with_context(
    bundle: &MacMigrationBundle,
    current_slots: &[DefaultAppSlot],
    existing_sources: &[CustomSourceEntry],
    installed_apps: &[AppEntry],
) -> BundleImportPreview {
    let mut brewfile_entries = parse_brewfile(&bundle.brewfile_text);
    if !brewfile_entries.is_empty() {
        brewfile_entries = diff_brewfile_against_local_with_apps(brewfile_entries, installed_apps);
    }
    let default_apps_plan = plan_default_apps_import(current_slots, &bundle.default_apps);
    let (_, new_custom_source_count) =
        merge_custom_source_lists(existing_sources, &bundle.custom_sources);

    BundleImportPreview {
        bundle: bundle.clone(),
        brewfile_entries,
        default_apps_plan,
        new_custom_source_count,
        toolchain_ecosystem_count: bundle.toolchains.len(),
        toolchain_package_count: checked_package_total(bundle).unwrap_or(usize::MAX),
    }
}

/// 对比导入的全栈换机档案与当前本机状态，生成差异摘要。
pub fn analyze_bundle_import(
    bundle: &MacMigrationBundle,
    installed_apps: &[AppEntry],
) -> BundleImportPreview {
    let current_slots = scan_default_app_slots(installed_apps);
    let existing_sources = load_custom_source_entries();
    analyze_bundle_import_with_context(bundle, &current_slots, &existing_sources, installed_apps)
}

/// 生成带统计表、Brewfile 概览、默认应用绑定表、自定义源与工具链快照表的 Markdown 换机手册。
pub fn format_bundle_runbook_markdown(bundle: &MacMigrationBundle, loc: Locale) -> String {
    let brew_entries = parse_brewfile(&bundle.brewfile_text);
    let taps = brew_entries
        .iter()
        .filter(|e| e.kind == BrewfileEntryKind::Tap)
        .count();
    let formulae = brew_entries
        .iter()
        .filter(|e| e.kind == BrewfileEntryKind::Formula)
        .count();
    let casks = brew_entries
        .iter()
        .filter(|e| e.kind == BrewfileEntryKind::Cask)
        .count();
    let mas = brew_entries
        .iter()
        .filter(|e| e.kind == BrewfileEntryKind::Mas)
        .count();

    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 全栈 Mac 换机手册\n\n",
        "# AppCycle Full-Stack Mac Migration Runbook\n\n",
    ));
    let _ = writeln!(
        out,
        "> {}: `{}` · Schema `v{}`\n",
        pick_for(loc, "导出时间", "Generated"),
        escape_markdown_cell(&bundle.generated_at),
        bundle.schema_version
    );

    out.push_str(pick_for(loc, "## 概览统计\n\n", "## Overview\n\n"));
    out.push_str(pick_for(
        loc,
        "| 模块 | 统计 |\n| --- | --- |\n",
        "| Section | Summary |\n| --- | --- |\n",
    ));
    let _ = writeln!(
        out,
        "| Homebrew | Tap {taps} · Formula {formulae} · Cask {casks} · MAS {mas} |"
    );
    let _ = writeln!(
        out,
        "| {} | {} |",
        pick_for(loc, "默认应用槽位", "Default App Slots"),
        bundle.default_apps.slots.len()
    );
    let _ = writeln!(
        out,
        "| {} | {} |",
        pick_for(loc, "自定义软件源", "Custom Sources"),
        bundle.custom_sources.len()
    );
    let _ = writeln!(
        out,
        "| {} | {} ({} {}) |\n",
        pick_for(loc, "开发工具链", "Dev Toolchains"),
        bundle.toolchains.len(),
        checked_package_total(bundle).unwrap_or(usize::MAX),
        pick_for(loc, "项", "items")
    );

    out.push_str(pick_for(
        loc,
        "## Brewfile 概览\n\n",
        "## Brewfile Overview\n\n",
    ));
    let safe_brew = bundle.brewfile_text.trim().replace("```", "` ` `");
    if safe_brew.is_empty() {
        out.push_str(pick_for(
            loc,
            "_无 Brewfile 条目_\n\n",
            "_No Brewfile entries_\n\n",
        ));
    } else {
        let _ = writeln!(out, "```ruby\n{safe_brew}\n```\n");
    }

    out.push_str(pick_for(
        loc,
        "## 默认应用绑定\n\n",
        "## Default App Bindings\n\n",
    ));
    if bundle.default_apps.slots.is_empty() {
        out.push_str(pick_for(
            loc,
            "_无默认应用绑定记录_\n\n",
            "_No default app bindings recorded_\n\n",
        ));
    } else {
        out.push_str(pick_for(
            loc,
            "| 分类 | 槽位 | 默认应用 | Bundle ID |\n| --- | --- | --- | --- |\n",
            "| Category | Slot | Default App | Bundle ID |\n| --- | --- | --- | --- |\n",
        ));
        for s in &bundle.default_apps.slots {
            let bid = s.current_bundle_id.as_deref().unwrap_or("-");
            let _ = writeln!(
                out,
                "| {} | {} | {} | `{}` |",
                escape_markdown_cell(&s.category),
                escape_markdown_cell(&s.label),
                escape_markdown_cell(&s.current_app_name),
                escape_markdown_cell(bid)
            );
        }
        out.push('\n');
    }

    if !bundle.custom_sources.is_empty() {
        out.push_str(pick_for(
            loc,
            "## 自定义软件源\n\n",
            "## Custom Sources\n\n",
        ));
        out.push_str(pick_for(
            loc,
            "| 名称 | Cask | URL |\n| --- | --- | --- |\n",
            "| Name | Cask | URL |\n| --- | --- | --- |\n",
        ));
        for s in &bundle.custom_sources {
            let _ = writeln!(
                out,
                "| {} | `{}` | {} |",
                escape_markdown_cell(&s.name),
                escape_markdown_cell(s.cask.as_deref().unwrap_or("-")),
                escape_markdown_cell(s.url.as_deref().unwrap_or("-"))
            );
        }
        out.push('\n');
    }

    out.push_str(pick_for(
        loc,
        "## 开发工具链快照\n\n",
        "## Dev Toolchain Snapshot\n\n",
    ));
    if bundle.toolchains.is_empty() {
        out.push_str(pick_for(
            loc,
            "_未检测到已纳管开发工具链_\n",
            "_No managed dev toolchains detected_\n",
        ));
    } else {
        out.push_str(pick_for(
            loc,
            "| 生态 | 已纳管包数 |\n| --- | --- |\n",
            "| Ecosystem | Managed Packages |\n| --- | --- |\n",
        ));
        for tc in &bundle.toolchains {
            let _ = writeln!(
                out,
                "| {} | {} |",
                escape_markdown_cell(&tc.ecosystem),
                tc.package_count
            );
        }
    }
    out
}

#[cfg(test)]
#[path = "bundle/tests_totals.rs"]
mod tests_totals;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::default_apps::{DefaultAppCandidate, DefaultAppSlot};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;

    fn temp_bundle_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "appcycle-bundle-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_bundle() -> MacMigrationBundle {
        MacMigrationBundle {
            schema_version: BUNDLE_SCHEMA_VERSION,
            generated_at: "2026-12-31 23:00:00".to_string(),
            brewfile_text: "tap \"oven-sh/bun\"\nbrew \"ripgrep\"\ncask \"ghostty\"".to_string(),
            default_apps: DefaultAppsExport {
                exported_at: "2026-12-31 23:00:00".to_string(),
                slot_count: 1,
                slots: vec![DefaultAppSlot {
                    id: "markdown".to_string(),
                    category: "Code & Docs".to_string(),
                    label: "Markdown".to_string(),
                    spec: "net.daringfireball.markdown".to_string(),
                    is_url_scheme: false,
                    current_bundle_id: Some("com.microsoft.VSCode".to_string()),
                    current_app_name: "Visual Studio Code".to_string(),
                    candidates: vec![DefaultAppCandidate {
                        bundle_id: "com.microsoft.VSCode".to_string(),
                        display_name: "Visual Studio Code".to_string(),
                    }],
                }],
            },
            custom_sources: vec![CustomSourceEntry {
                name: "Ghostty".to_string(),
                desc: "Terminal".to_string(),
                version: "latest".to_string(),
                url: Some("https://ghostty.org".to_string()),
                cask: Some("ghostty".to_string()),
            }],
            toolchains: vec![BundleToolchainEntry {
                ecosystem: "Cargo".to_string(),
                package_count: 3,
            }],
        }
    }

    #[test]
    fn bundle_export_load_roundtrip_and_security_guards() {
        let dir = temp_bundle_dir("roundtrip");
        let file = dir.join("bundle.json");
        let bundle = sample_bundle();

        export_mac_migration_bundle_to_path(&bundle, &file).expect("export should succeed");
        let mode = std::fs::metadata(&file)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        let loaded = load_mac_migration_bundle_from_path(&file).expect("load should succeed");
        assert_eq!(loaded.schema_version, 1);
        assert_eq!(loaded.brewfile_text, bundle.brewfile_text);
        assert_eq!(loaded.default_apps, bundle.default_apps);
        assert_eq!(loaded.custom_sources.len(), 1);
        assert_eq!(loaded.toolchains, bundle.toolchains);

        // Reject symlink
        let link = dir.join("link.json");
        symlink(&file, &link).expect("symlink");
        assert!(load_mac_migration_bundle_from_path(&link).is_err());

        // Reject invalid schema_version
        let bad_ver_path = dir.join("bad_ver.json");
        let mut bad_ver = bundle.clone();
        bad_ver.schema_version = 99;
        std::fs::write(
            &bad_ver_path,
            serde_json::to_string(&bad_ver).expect("serialize"),
        )
        .expect("write");
        assert!(load_mac_migration_bundle_from_path(&bad_ver_path).is_err());

        // Reject > 4 MiB file
        let big_path = dir.join("big.json");
        let mut big = bundle;
        big.brewfile_text = "a".repeat((MAX_BUNDLE_BYTES as usize) + 1024);
        std::fs::write(&big_path, serde_json::to_string(&big).expect("serialize")).expect("write");
        assert!(load_mac_migration_bundle_from_path(&big_path).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_size_limit_includes_json_escaping_and_preserves_existing_file() {
        let dir = temp_bundle_dir("escaped-size");
        let file = dir.join("bundle.json");
        let mut bundle = sample_bundle();
        export_mac_migration_bundle_to_path(&bundle, &file).expect("initial export");
        let original = std::fs::read(&file).expect("read");
        // 原文正好符合 Brewfile 上限，换行转义后仅该字段就占满整个档案预算。
        bundle.brewfile_text = "\n".repeat(MAX_BUNDLE_BREWFILE_BYTES);
        assert!(export_mac_migration_bundle_to_path(&bundle, &file).is_err());
        assert_eq!(std::fs::read(&file).expect("unchanged"), original);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn embedded_defaults_must_be_consistent_but_can_be_empty() {
        let dir = temp_bundle_dir("defaults");
        let file = dir.join("bundle.json");
        let mut bundle = sample_bundle();
        bundle.default_apps.slot_count = 2;
        assert!(export_mac_migration_bundle_to_path(&bundle, &file).is_err());
        assert!(!file.exists());
        let duplicate = bundle.default_apps.slots[0].clone();
        bundle.default_apps.slots.push(duplicate);
        let bytes = serde_json::to_vec(&bundle).expect("fixture");
        std::fs::write(&file, bytes).expect("write");
        assert!(load_mac_migration_bundle_from_path(&file).is_err());

        bundle.default_apps.slots[1].id = "unknown_type".into();
        export_mac_migration_bundle_to_path(&bundle, &file).expect("unknown type");
        assert!(load_mac_migration_bundle_from_path(&file).is_ok());
        bundle.default_apps.slots.clear();
        bundle.default_apps.slot_count = 0;
        export_mac_migration_bundle_to_path(&bundle, &file).expect("empty defaults");
        let loaded = load_mac_migration_bundle_from_path(&file).expect("reload");
        assert_eq!(loaded.default_apps, bundle.default_apps);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn merge_custom_source_lists_deduplicates_by_name_or_url_and_validates() {
        let existing = vec![CustomSourceEntry {
            name: "Ghostty".to_string(),
            desc: "Existing".to_string(),
            version: "1.0".to_string(),
            url: Some("https://ghostty.org/".to_string()),
            cask: Some("ghostty".to_string()),
        }];
        let incoming = vec![
            // Duplicate by name (case-insensitive)
            CustomSourceEntry {
                name: "ghostty".to_string(),
                desc: "Dup name".to_string(),
                version: "1.1".to_string(),
                url: Some("https://other.example.com".to_string()),
                cask: None,
            },
            // Duplicate by URL (trailing slash normalized)
            CustomSourceEntry {
                name: "Ghostty Mirror".to_string(),
                desc: "Dup url".to_string(),
                version: "1.1".to_string(),
                url: Some("HTTPS://GHOSTTY.ORG".to_string()),
                cask: None,
            },
            // Invalid non-HTTPS URL -> skipped
            CustomSourceEntry {
                name: "Insecure".to_string(),
                desc: "Bad".to_string(),
                version: "1.0".to_string(),
                url: Some("http://insecure.example.com".to_string()),
                cask: None,
            },
            // Valid new entry
            CustomSourceEntry {
                name: "Zed".to_string(),
                desc: "Editor".to_string(),
                version: "latest".to_string(),
                url: Some("https://zed.dev".to_string()),
                cask: Some("zed".to_string()),
            },
            // Duplicate within incoming itself
            CustomSourceEntry {
                name: "Zed".to_string(),
                desc: "Dup in incoming".to_string(),
                version: "latest".to_string(),
                url: Some("https://zed.dev".to_string()),
                cask: None,
            },
        ];

        let (merged, added) = merge_custom_source_lists(&existing, &incoming);
        assert_eq!(added, 1);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[1].name, "Zed");

        // Idempotent on second run
        let (merged2, added2) = merge_custom_source_lists(&merged, &incoming);
        assert_eq!(added2, 0);
        assert_eq!(merged2.len(), 2);
    }

    #[test]
    fn analyze_bundle_import_and_runbook_markdown_cover_all_sections_and_escaping() {
        let mut bundle = sample_bundle();
        bundle.default_apps.slots[0].label = "Markdown | Notes\nLine2".to_string();
        bundle.toolchains.push(BundleToolchainEntry {
            ecosystem: "Node | pnpm".to_string(),
            package_count: 5,
        });

        let cur_slots = vec![DefaultAppSlot {
            id: "markdown".to_string(),
            category: "Code & Docs".to_string(),
            label: "Markdown".to_string(),
            spec: "net.daringfireball.markdown".to_string(),
            is_url_scheme: false,
            current_bundle_id: Some("com.apple.TextEdit".to_string()),
            current_app_name: "TextEdit".to_string(),
            candidates: vec![DefaultAppCandidate {
                bundle_id: "com.microsoft.VSCode".to_string(),
                display_name: "Visual Studio Code".to_string(),
            }],
        }];
        let existing_sources = vec![];
        let preview =
            analyze_bundle_import_with_context(&bundle, &cur_slots, &existing_sources, &[]);
        assert_eq!(preview.brewfile_entries.len(), 3);
        assert_eq!(preview.default_apps_plan.will_change_count, 1);
        assert_eq!(preview.new_custom_source_count, 1);
        assert_eq!(preview.toolchain_ecosystem_count, 2);
        assert_eq!(preview.toolchain_package_count, 8);

        let zh = format_bundle_runbook_markdown(&bundle, Locale::ZhHans);
        assert!(zh.contains("# AppCycle 全栈 Mac 换机手册"));
        assert!(zh.contains("Markdown \\| Notes Line2"));
        assert!(zh.contains("Node \\| pnpm"));
        assert!(zh.contains("ghostty"));

        let en = format_bundle_runbook_markdown(&bundle, Locale::En);
        assert!(en.contains("# AppCycle Full-Stack Mac Migration Runbook"));
        assert!(en.contains("Visual Studio Code"));
    }
}
