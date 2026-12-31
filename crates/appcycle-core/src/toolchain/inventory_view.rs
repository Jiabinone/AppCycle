//! 本机开发工具链全景盘点视图模型、筛选、Markdown 诊断报告与 0o600 JSON 导出。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, home_dir, now_timestamp_label,
    unique_export_path, write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::models::{UpdateItem, UpdateSource};
use crate::plist_safe::sanitize_terminal_text;

/// 本机已安装开发工具包的统一盘点条目（含待更新状态关联）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainPackageEntry {
    pub ecosystem: String,
    pub name: String,
    pub current_version: String,
    pub upgrade_spec: String,
    #[serde(default)]
    pub target_version: Option<String>,
}

#[derive(Serialize)]
struct ToolchainInventoryExportPayload<'a> {
    generated_at: String,
    total_count: usize,
    updatable_count: usize,
    entries: &'a [ToolchainPackageEntry],
}

fn eco_matches_lower(entry_eco_lower: &str, candidate_eco_lower: &str) -> bool {
    if entry_eco_lower == candidate_eco_lower {
        return true;
    }
    match candidate_eco_lower {
        "npm" | "node" | "node / npm" => {
            entry_eco_lower == "npm" || entry_eco_lower == "node / npm"
        }
        "nvm" => entry_eco_lower == "nvm" || entry_eco_lower.starts_with("nvm "),
        _ => false,
    }
}

fn update_matches_eco_name(item: &UpdateItem, eco_lower: &str, name_lower: &str) -> bool {
    if let Some(spec) = item.package_name.as_deref()
        && let Some((manager, pkg)) = spec.split_once(':')
    {
        let mgr_lower = manager.trim().to_ascii_lowercase();
        let pkg_lower = pkg.trim().to_ascii_lowercase();
        if eco_matches_lower(eco_lower, &mgr_lower) && pkg_lower == name_lower {
            return true;
        }
    }

    let trimmed_name = item.name.trim();
    if let Some(stripped) = trimmed_name.strip_suffix(')')
        && let Some((pkg_part, eco_part)) = stripped.rsplit_once(" (")
    {
        let pkg_lower = pkg_part.trim().to_ascii_lowercase();
        let u_eco_lower = eco_part.trim().to_ascii_lowercase();
        if pkg_lower == name_lower && eco_matches_lower(eco_lower, &u_eco_lower) {
            return true;
        }
    }

    if let Some(spec) = item.package_name.as_deref()
        && let Some((manager, _)) = spec.split_once(':')
    {
        let mgr_lower = manager.trim().to_ascii_lowercase();
        if eco_matches_lower(eco_lower, &mgr_lower)
            && trimmed_name.to_ascii_lowercase() == name_lower
        {
            return true;
        }
    }

    false
}

fn find_target_version(
    ecosystem: &str,
    name: &str,
    upgrade_spec: &str,
    tc_updates: &[&UpdateItem],
) -> Option<String> {
    if let Some(hit) = tc_updates
        .iter()
        .find(|u| u.package_name.as_deref() == Some(upgrade_spec))
    {
        return Some(hit.to_version.clone());
    }
    let eco_lower = ecosystem.trim().to_ascii_lowercase();
    let name_lower = name.trim().to_ascii_lowercase();
    tc_updates
        .iter()
        .find(|u| update_matches_eco_name(u, &eco_lower, &name_lower))
        .map(|u| u.to_version.clone())
}

/// 将 `(ecosystem, name, current_version, upgrade_spec)` 与 `UpdateSource::Toolchain` 更新清单精准关联并稳定排序。
pub fn build_toolchain_package_entries(
    raw: Vec<(String, String, String, String)>,
    updates: &[UpdateItem],
) -> Vec<ToolchainPackageEntry> {
    let tc_updates: Vec<&UpdateItem> = updates
        .iter()
        .filter(|u| u.source == UpdateSource::Toolchain)
        .collect();

    let mut entries: Vec<ToolchainPackageEntry> = raw
        .into_iter()
        .map(|(ecosystem, name, current_version, upgrade_spec)| {
            let target_version = find_target_version(&ecosystem, &name, &upgrade_spec, &tc_updates);
            ToolchainPackageEntry {
                ecosystem,
                name,
                current_version,
                upgrade_spec,
                target_version,
            }
        })
        .collect();

    entries.sort_by(|a, b| {
        a.target_version
            .is_none()
            .cmp(&b.target_version.is_none())
            .then_with(|| {
                a.ecosystem
                    .to_ascii_lowercase()
                    .cmp(&b.ecosystem.to_ascii_lowercase())
            })
            .then_with(|| a.ecosystem.cmp(&b.ecosystem))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
            .then_with(|| a.name.cmp(&b.name))
    });

    entries
}

/// 扫描本机全部已安装公共开发工具并与当前待更新列表关联。
pub fn inspect_toolchain_packages(updates: &[UpdateItem]) -> Vec<ToolchainPackageEntry> {
    let raw = crate::toolchain_probe::collect_all_installed_tools()
        .into_iter()
        .map(|t| {
            (
                t.ecosystem_label,
                t.display_name,
                t.current_version,
                t.upgrade_spec,
            )
        })
        .collect();
    build_toolchain_package_entries(raw, updates)
}

fn ecosystem_matches_filter(entry_eco: &str, filter: &str) -> bool {
    let e = entry_eco.trim();
    let f = filter.trim();
    if e.eq_ignore_ascii_case(f) {
        return true;
    }
    eco_matches_lower(&e.to_ascii_lowercase(), &f.to_ascii_lowercase())
}

/// 按生态名称（大小写不敏感）与「仅看待更新」条件纯筛选工具包条目。
pub fn filter_toolchain_package_entries<'a>(
    entries: &'a [ToolchainPackageEntry],
    eco_filter: Option<&str>,
    only_updatable: bool,
) -> Vec<&'a ToolchainPackageEntry> {
    let eco = eco_filter.map(str::trim).filter(|s| !s.is_empty());
    entries
        .iter()
        .filter(|entry| {
            if only_updatable && entry.target_version.is_none() {
                return false;
            }
            if let Some(f) = eco {
                return ecosystem_matches_filter(&entry.ecosystem, f);
            }
            true
        })
        .collect()
}

fn md_cell(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    escape_markdown_cell(&sanitize_terminal_text(&normalized))
}

/// 生成带统计摘要与 Markdown 表格的双语工具链环境诊断报告。
pub fn format_toolchain_packages_markdown(
    entries: &[ToolchainPackageEntry],
    eco_filter: Option<&str>,
    loc: Locale,
) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 开发工具链全景盘点报告\n\n",
        "# AppCycle Toolchain Inventory Report\n\n",
    ));

    if let Some(eco) = eco_filter.map(str::trim).filter(|s| !s.is_empty()) {
        let safe_eco = md_cell(eco).replace('`', "'");
        match loc {
            Locale::ZhHans => out.push_str(&format!("- 生态筛选：`{safe_eco}`\n")),
            Locale::En => out.push_str(&format!("- Ecosystem filter: `{safe_eco}`\n")),
        }
    }

    let total = entries.len();
    let updatable = entries
        .iter()
        .filter(|e| e.target_version.is_some())
        .count();
    let eco_count = entries
        .iter()
        .map(|e| e.ecosystem.trim().to_ascii_lowercase())
        .collect::<BTreeSet<_>>()
        .len();

    match loc {
        Locale::ZhHans => out.push_str(&format!(
            "- 已盘点工具包：{total} 项 · 覆盖生态：{eco_count} 类 · 可用更新：{updatable} 项\n\n"
        )),
        Locale::En => out.push_str(&format!(
            "- Packages: {total} · Ecosystems: {eco_count} · Updatable: {updatable}\n\n"
        )),
    }

    if entries.is_empty() {
        out.push_str(pick_for(
            loc,
            "当前筛选条件下暂无已安装的开发工具包。\n",
            "No installed toolchain packages matched the current filter.\n",
        ));
        return out;
    }

    out.push_str(pick_for(
        loc,
        "| 生态 | 工具包 | 当前版本 | 可用更新 | 升级标识 |\n| --- | --- | --- | --- | --- |\n",
        "| Ecosystem | Package | Current | Available Update | Spec |\n| --- | --- | --- | --- | --- |\n",
    ));

    for entry in entries {
        let target = entry
            .target_version
            .as_deref()
            .map(md_cell)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "-".to_string());
        let spec = md_cell(&entry.upgrade_spec).replace('`', "'");
        out.push_str(&format!(
            "| {} | {} | {} | {} | `{}` |\n",
            md_cell(&entry.ecosystem),
            md_cell(&entry.name),
            md_cell(&entry.current_version),
            target,
            spec,
        ));
    }

    out
}

/// 将工具链全景盘点清单以 `0o600` 权限原子导出到指定目录（防符号链接与同秒覆盖）。
pub fn export_toolchain_inventory_json_to_dir(
    entries: &[ToolchainPackageEntry],
    dir: &Path,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }

    let updatable_count = entries
        .iter()
        .filter(|e| e.target_version.is_some())
        .count();
    let payload = ToolchainInventoryExportPayload {
        generated_at: now_timestamp_label(),
        total_count: entries.len(),
        updatable_count,
        entries,
    };
    let json = serde_json::to_string_pretty(&payload).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化工具链盘点 JSON 失败：",
            "Failed to serialize toolchain inventory JSON: ",
            e,
        )
    })?;
    let stamp = compact_local_timestamp_now();
    let path = unique_export_path(
        dir,
        &format!("AppCycle-Toolchain-Inventory-{stamp}"),
        "json",
    );
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将工具链全景盘点清单导出至 `~/Downloads/AppCycle-Toolchain-Inventory-<ts>.json`。
pub fn export_toolchain_inventory_json_to_downloads(
    entries: &[ToolchainPackageEntry],
) -> Result<PathBuf, String> {
    let loc = current_locale();
    let home = home_dir().ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_toolchain_inventory_json_to_dir(entries, &home.join("Downloads"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{icon_color_for_name, icon_fallback_text};

    fn make_update(
        id: usize,
        name: &str,
        package_name: Option<&str>,
        source: UpdateSource,
        from: &str,
        to: &str,
    ) -> UpdateItem {
        UpdateItem {
            id,
            app_id: None,
            name: name.to_string(),
            package_name: package_name.map(str::to_string),
            icon_text: icon_fallback_text(name),
            icon_color: icon_color_for_name(name),
            from_version: from.to_string(),
            to_version: to.to_string(),
            source,
            is_cask: false,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: String::new(),
        }
    }

    #[test]
    fn build_entries_matches_spec_then_eco_name_and_sorts_updatable_first() {
        let raw = vec![
            ("uv".into(), "ruff".into(), "0.8.0".into(), "uv:ruff".into()),
            (
                "Cargo".into(),
                "ripgrep".into(),
                "14.1.0".into(),
                "cargo:ripgrep".into(),
            ),
            (
                "Node / npm".into(),
                "typescript".into(),
                "5.6.0".into(),
                "npm:typescript".into(),
            ),
            (
                "Cargo".into(),
                "bat".into(),
                "0.24.0".into(),
                "cargo:bat".into(),
            ),
        ];
        let updates = vec![
            // 非 Toolchain 源绝不误匹配
            make_update(
                1,
                "ruff",
                Some("uv:ruff"),
                UpdateSource::Homebrew,
                "0.8.0",
                "9.9.9",
            ),
            // 仅按小写 (ecosystem, name) 回退匹配
            make_update(
                2,
                "ripgrep (Cargo)",
                None,
                UpdateSource::Toolchain,
                "14.1.0",
                "14.1.1",
            ),
            // 回退条目排在前面，但精确 package_name 应优先命中
            make_update(
                3,
                "typescript (Node / npm)",
                None,
                UpdateSource::Toolchain,
                "5.6.0",
                "5.6.2",
            ),
            make_update(
                4,
                "typescript (Node / npm)",
                Some("npm:typescript"),
                UpdateSource::Toolchain,
                "5.6.0",
                "5.7.0",
            ),
        ];

        let entries = build_toolchain_package_entries(raw, &updates);
        assert_eq!(entries.len(), 4);

        // 有可用更新的优先，再按生态字典序（Cargo < Node / npm）
        assert_eq!(entries[0].name, "ripgrep");
        assert_eq!(entries[0].target_version.as_deref(), Some("14.1.1"));

        assert_eq!(entries[1].name, "typescript");
        assert_eq!(entries[1].target_version.as_deref(), Some("5.7.0"));

        // 无更新的按生态、包名字典序（Cargo < uv）
        assert_eq!(entries[2].name, "bat");
        assert_eq!(entries[2].target_version, None);

        assert_eq!(entries[3].name, "ruff");
        assert_eq!(entries[3].target_version, None);
    }

    #[test]
    fn build_entries_handles_empty_inputs() {
        assert!(build_toolchain_package_entries(Vec::new(), &[]).is_empty());

        let raw = vec![
            ("uv".into(), "ruff".into(), "0.8.0".into(), "uv:ruff".into()),
            (
                "Cargo".into(),
                "fd".into(),
                "10.0.0".into(),
                "cargo:fd".into(),
            ),
        ];
        let entries = build_toolchain_package_entries(raw, &[]);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "fd");
        assert_eq!(entries[1].name, "ruff");
        assert!(entries.iter().all(|e| e.target_version.is_none()));
    }

    #[test]
    fn filter_entries_supports_case_insensitive_eco_and_only_updatable() {
        let entries = vec![
            ToolchainPackageEntry {
                ecosystem: "Cargo".into(),
                name: "ripgrep".into(),
                current_version: "14.1.0".into(),
                upgrade_spec: "cargo:ripgrep".into(),
                target_version: Some("14.1.1".into()),
            },
            ToolchainPackageEntry {
                ecosystem: "Cargo".into(),
                name: "bat".into(),
                current_version: "0.24.0".into(),
                upgrade_spec: "cargo:bat".into(),
                target_version: None,
            },
            ToolchainPackageEntry {
                ecosystem: "Node / npm".into(),
                name: "typescript".into(),
                current_version: "5.6.0".into(),
                upgrade_spec: "npm:typescript".into(),
                target_version: Some("5.7.0".into()),
            },
            ToolchainPackageEntry {
                ecosystem: "NVM v22.12.0".into(),
                name: "eslint".into(),
                current_version: "9.0.0".into(),
                upgrade_spec: "nvm:v22.12.0:eslint".into(),
                target_version: None,
            },
        ];

        assert_eq!(
            filter_toolchain_package_entries(&entries, None, false).len(),
            4
        );
        assert_eq!(
            filter_toolchain_package_entries(&entries, Some("  "), false).len(),
            4
        );
        assert_eq!(
            filter_toolchain_package_entries(&entries, Some("CARGO"), false).len(),
            2
        );
        let cargo_updatable = filter_toolchain_package_entries(&entries, Some("cargo"), true);
        assert_eq!(cargo_updatable.len(), 1);
        assert_eq!(cargo_updatable[0].name, "ripgrep");

        let npm_filtered = filter_toolchain_package_entries(&entries, Some("npm"), false);
        assert_eq!(npm_filtered.len(), 1);
        assert_eq!(npm_filtered[0].name, "typescript");

        let nvm_filtered = filter_toolchain_package_entries(&entries, Some("NVM"), false);
        assert_eq!(nvm_filtered.len(), 1);
        assert_eq!(nvm_filtered[0].name, "eslint");

        let all_updatable = filter_toolchain_package_entries(&entries, None, true);
        assert_eq!(all_updatable.len(), 2);
    }

    #[test]
    fn format_markdown_escapes_cells_and_supports_bilingual_empty_and_populated() {
        let empty_zh = format_toolchain_packages_markdown(&[], Some("Cargo"), Locale::ZhHans);
        assert!(empty_zh.contains("生态筛选：`Cargo`"));
        assert!(empty_zh.contains("暂无"));

        let empty_en = format_toolchain_packages_markdown(&[], None, Locale::En);
        assert!(empty_en.contains("No installed toolchain packages"));

        let entries = vec![
            ToolchainPackageEntry {
                ecosystem: "Node / npm".into(),
                name: "pkg|name\nline2".into(),
                current_version: "1.0.0\r\n".into(),
                upgrade_spec: "npm:pkg`test".into(),
                target_version: Some("1.2.0|beta".into()),
            },
            ToolchainPackageEntry {
                ecosystem: "Cargo".into(),
                name: "ripgrep".into(),
                current_version: "14.1.0".into(),
                upgrade_spec: "cargo:ripgrep".into(),
                target_version: None,
            },
        ];

        let md_zh = format_toolchain_packages_markdown(&entries, Some("all|bad"), Locale::ZhHans);
        assert!(md_zh.contains("all\\|bad"));
        assert!(md_zh.contains("pkg\\|name line2"));
        assert!(md_zh.contains("1.2.0\\|beta"));
        assert!(md_zh.contains("`npm:pkg'test`"));
        assert!(md_zh.contains("| Cargo | ripgrep | 14.1.0 | - | `cargo:ripgrep` |"));

        let md_en = format_toolchain_packages_markdown(&entries, None, Locale::En);
        assert!(md_en.contains("Packages: 2"));
        assert!(md_en.contains("Updatable: 1"));
    }

    #[test]
    fn export_json_to_dir_creates_0600_unique_files_and_rejects_symlink_dir() {
        let base = std::env::temp_dir().join(format!(
            "appcycle_tc_inv_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let export_dir = base.join("exports");
        let entries = vec![ToolchainPackageEntry {
            ecosystem: "Cargo".into(),
            name: "ripgrep".into(),
            current_version: "14.1.0".into(),
            upgrade_spec: "cargo:ripgrep".into(),
            target_version: Some("14.1.1".into()),
        }];

        let p1 = export_toolchain_inventory_json_to_dir(&entries, &export_dir)
            .expect("first export succeeds");
        let p2 = export_toolchain_inventory_json_to_dir(&entries, &export_dir)
            .expect("second export creates unique path");
        assert_ne!(p1, p2);
        assert!(p1.is_file() && p2.is_file());

        let raw = std::fs::read_to_string(&p1).expect("read exported json");
        let val: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        assert_eq!(val["total_count"], 1);
        assert_eq!(val["updatable_count"], 1);
        assert_eq!(val["entries"][0]["name"], "ripgrep");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&p1)
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);

            let sym_dir = base.join("sym_exports");
            std::os::unix::fs::symlink(&export_dir, &sym_dir).expect("create symlink");
            assert!(export_toolchain_inventory_json_to_dir(&entries, &sym_dir).is_err());
        }

        let _ = std::fs::remove_dir_all(&base);
    }
}
