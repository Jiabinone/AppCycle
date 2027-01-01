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
    CustomSourceEntry, CustomSourceSnapshot, save_custom_source_entries,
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
pub struct BundleSourcePlan {
    original: CustomSourceSnapshot,
    merged: Vec<CustomSourceEntry>,
}

#[derive(Clone, Debug)]
pub struct BundleImportPreview {
    pub bundle: MacMigrationBundle,
    pub brewfile_entries: Vec<BrewfileEntry>,
    pub default_apps_plan: DefaultAppImportPlan,
    /// None 表示未能比对，Some(0) 表示没有新增来源。
    pub new_custom_source_count: Option<usize>,
    pub source_plan: Option<BundleSourcePlan>,
    pub toolchain_ecosystem_count: usize,
    pub toolchain_package_count: usize,
}

/// 聚合当前 Mac 软件栈（Brewfile + 默认应用槽位 + 自定义软件源 + 开发工具链）构建全栈换机档案。
pub fn build_mac_migration_bundle(apps: &[AppEntry]) -> Result<MacMigrationBundle, String> {
    build_with_sources(apps, CustomSourceSnapshot::load())
}

fn build_with_sources(
    apps: &[AppEntry],
    sources: Result<CustomSourceSnapshot, String>,
) -> Result<MacMigrationBundle, String> {
    let custom_sources = sources?.to_vec();
    let generated_at = now_timestamp_label();
    let preview = build_migration_preview(apps);
    let slots = scan_default_app_slots(apps);
    let toolchains = inspect_installed_toolchains()
        .ecosystems
        .into_iter()
        .map(|(ecosystem, package_count)| BundleToolchainEntry {
            ecosystem,
            package_count,
        })
        .collect();
    Ok(MacMigrationBundle {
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
    })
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

/// 只提交预览时验证过的内容。磁盘在预览后变化时必须重新导入。
pub fn merge_bundle_custom_sources(plan: BundleSourcePlan) -> Result<usize, String> {
    let added = plan.merged.len().saturating_sub(plan.original.len());
    if added > 0 {
        save_custom_source_entries(&plan.original, plan.merged)?;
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
    let (_, count) = merge_custom_source_lists(existing_sources, &bundle.custom_sources);
    assemble_preview(bundle, current_slots, installed_apps, Some(count), None)
}

fn assemble_preview(
    bundle: &MacMigrationBundle,
    current_slots: &[DefaultAppSlot],
    installed_apps: &[AppEntry],
    new_custom_source_count: Option<usize>,
    source_plan: Option<BundleSourcePlan>,
) -> BundleImportPreview {
    let mut brewfile_entries = parse_brewfile(&bundle.brewfile_text);
    if !brewfile_entries.is_empty() {
        brewfile_entries = diff_brewfile_against_local_with_apps(brewfile_entries, installed_apps);
    }
    let default_apps_plan = plan_default_apps_import(current_slots, &bundle.default_apps);

    BundleImportPreview {
        bundle: bundle.clone(),
        brewfile_entries,
        default_apps_plan,
        new_custom_source_count,
        source_plan,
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
    if bundle.custom_sources.is_empty() {
        return assemble_preview(bundle, &current_slots, installed_apps, Some(0), None);
    }
    analyze_with_sources(
        bundle,
        &current_slots,
        installed_apps,
        CustomSourceSnapshot::load(),
    )
}

fn analyze_with_sources(
    bundle: &MacMigrationBundle,
    slots: &[DefaultAppSlot],
    installed_apps: &[AppEntry],
    sources: Result<CustomSourceSnapshot, String>,
) -> BundleImportPreview {
    let Ok(original) = sources else {
        let count = bundle.custom_sources.is_empty().then_some(0);
        return assemble_preview(bundle, slots, installed_apps, count, None);
    };
    let (merged, count) = merge_custom_source_lists(&original, &bundle.custom_sources);
    let plan = (count > 0).then_some(BundleSourcePlan { original, merged });
    assemble_preview(bundle, slots, installed_apps, Some(count), plan)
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
#[path = "bundle/tests.rs"]
mod tests;
