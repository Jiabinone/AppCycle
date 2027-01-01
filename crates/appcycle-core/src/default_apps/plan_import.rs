//! 默认应用方案 JSON 安全读取、差异预览与批量还原引擎。

use std::collections::{HashMap, HashSet};
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use super::{DefaultAppSlot, DefaultAppsExport, set_default_app_for_slot};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::security_profile::is_valid_bundle_id;

/// 导入默认应用方案 JSON 的文件体积安全上限（2 MiB）。
pub const MAX_DEFAULT_APPS_IMPORT_BYTES: u64 = 2 * 1024 * 1024;

/// 单个导入方案允许包含的最大槽位数。
pub const MAX_DEFAULT_APPS_IMPORT_SLOTS: usize = 128;

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(all(unix, not(target_os = "macos")))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

/// 单项槽位的导入差异分类状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefaultAppImportStatus {
    WillChange,
    AlreadyMatched,
    UninstalledOnHost,
    UnsetInPlan,
    UnknownSlot,
}

/// 单项槽位的导入差异条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultAppImportEntry {
    pub slot_id: String,
    pub slot_label: String,
    pub spec: String,
    pub is_url_scheme: bool,
    pub current_bundle_id: Option<String>,
    pub current_app_name: String,
    pub target_bundle_id: Option<String>,
    pub target_app_name: String,
    pub status: DefaultAppImportStatus,
}

/// 默认应用导入方案差异预览与待执行计划。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultAppImportPlan {
    pub exported_at: String,
    pub entries: Vec<DefaultAppImportEntry>,
    pub will_change_count: usize,
    pub already_matched_count: usize,
    pub uninstalled_count: usize,
    pub skipped_other_count: usize,
}

/// 执行批量还原后的汇总结果。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultAppImportApplyResult {
    pub updated: usize,
    pub skipped: usize,
    pub failed: Vec<String>,
}

fn has_parent_dir_component(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

fn too_large_err(loc: Locale) -> String {
    pick_for(
        loc,
        "默认应用方案文件超过 2 MiB 安全上限，已拒绝导入",
        "Default apps plan file exceeds 2 MiB safety limit; import rejected",
    )
    .to_string()
}

/// 安全读取并校验外部 `DefaultAppsExport` JSON 文件（拒绝软链、> 2 MiB、空/超限槽位与非法 Bundle ID）。
pub fn load_default_apps_export_file(path: &Path) -> Result<DefaultAppsExport, String> {
    let loc = current_locale();
    if path.as_os_str().is_empty() || has_parent_dir_component(path) {
        return Err(pick_for(
            loc,
            "无效的默认应用方案路径",
            "Invalid default apps plan path",
        )
        .into());
    }

    let smeta = std::fs::symlink_metadata(path).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "无法访问默认应用方案文件: ",
            "Unable to access default apps plan file: ",
            e,
        )
    })?;
    if smeta.file_type().is_symlink() || !smeta.is_file() {
        return Err(pick_for(
            loc,
            "拒绝导入符号链接或非普通文件",
            "Refusing to import symbolic link or non-regular file",
        )
        .into());
    }
    if smeta.len() > MAX_DEFAULT_APPS_IMPORT_BYTES {
        return Err(too_large_err(loc));
    }

    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    opts.custom_flags(O_NOFOLLOW_FLAG);
    let file = opts.open(path).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "打开默认应用方案文件失败: ",
            "Failed to open default apps plan file: ",
            e,
        )
    })?;

    let fmeta = file.metadata().map_err(|e| {
        i18n_core::fmt1(
            loc,
            "校验默认应用方案文件属性失败: ",
            "Failed to inspect default apps plan file: ",
            e,
        )
    })?;
    if !fmeta.is_file() || fmeta.len() > MAX_DEFAULT_APPS_IMPORT_BYTES {
        return Err(too_large_err(loc));
    }

    let mut buf = Vec::new();
    file.take(MAX_DEFAULT_APPS_IMPORT_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| {
            i18n_core::fmt1(
                loc,
                "读取默认应用方案文件失败: ",
                "Failed to read default apps plan file: ",
                e,
            )
        })?;
    if (buf.len() as u64) > MAX_DEFAULT_APPS_IMPORT_BYTES {
        return Err(too_large_err(loc));
    }

    let raw = String::from_utf8(buf).map_err(|_| {
        pick_for(
            loc,
            "默认应用方案文件不是有效的 UTF-8 编码",
            "Default apps plan file is not valid UTF-8",
        )
        .to_string()
    })?;
    let json = raw.trim_start_matches('\u{feff}');
    if json.trim().is_empty() {
        return Err(pick_for(
            loc,
            "默认应用方案 JSON 内容为空",
            "Default apps plan JSON is empty",
        )
        .into());
    }

    let export: DefaultAppsExport = serde_json::from_str(json).map_err(|e| {
        // 原始错误可能回显文件内容，界面只需要类型和出错位置。
        let (line, column) = (e.line(), e.column());
        match loc {
            Locale::ZhHans => format!("默认应用方案格式错误（第 {line} 行，第 {column} 列）"),
            Locale::En => format!("Default apps plan format error at line {line}, column {column}"),
        }
    })?;

    if export.slots.is_empty() {
        return Err(pick_for(
            loc,
            "默认应用方案未包含任何槽位记录",
            "Default apps plan contains no slot entries",
        )
        .into());
    }
    validate_default_app_slots(&export, loc)?;
    Ok(export)
}

/// 独立方案和换机档案共用条目校验。换机档案允许不包含任何默认关联。
pub(crate) fn validate_default_app_slots(
    export: &DefaultAppsExport,
    loc: Locale,
) -> Result<(), String> {
    if export.slots.len() > MAX_DEFAULT_APPS_IMPORT_SLOTS {
        return Err(match loc {
            Locale::ZhHans => format!(
                "默认应用方案条目数 ({}) 超过上限 {}",
                export.slots.len(),
                MAX_DEFAULT_APPS_IMPORT_SLOTS
            ),
            Locale::En => format!(
                "Default apps plan has {} slots, exceeding limit {}",
                export.slots.len(),
                MAX_DEFAULT_APPS_IMPORT_SLOTS
            ),
        });
    }

    let (declared, actual) = (export.slot_count, export.slots.len());
    if declared != actual {
        return Err(match loc {
            Locale::ZhHans => format!("方案应有 {declared} 项，实际有 {actual} 项"),
            Locale::En => format!("Expected {declared} entries in the plan, found {actual}"),
        });
    }

    // 在外部文件入口拦截重复关联，避免差异预览静默采用第一项。
    let mut seen = HashSet::new();
    for (index, slot) in export.slots.iter().enumerate() {
        let id = slot.id.trim();
        if id.is_empty() {
            return Err(pick_for(
                loc,
                "方案中有一项缺少类型标识",
                "An entry in the plan has no type identifier",
            )
            .into());
        }
        if !seen.insert(id) {
            let row = index + 1;
            return Err(match loc {
                Locale::ZhHans => format!("方案第 {row} 项的类型重复，请检查文件"),
                Locale::En => format!("Entry {row} repeats a type. Check the plan."),
            });
        }
        if let Some(bid) = slot.current_bundle_id.as_deref()
            && !is_valid_bundle_id(bid)
        {
            return Err(i18n_core::err_invalid_bundle_id(bid, loc));
        }
    }

    Ok(())
}

/// 将导入方案与当前本机槽位逐项比对，生成无副作用的差异预览与还原计划。
pub fn plan_default_apps_import(
    current_slots: &[DefaultAppSlot],
    imported: &DefaultAppsExport,
) -> DefaultAppImportPlan {
    let current_map: HashMap<&str, &DefaultAppSlot> =
        current_slots.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut seen_ids = HashSet::new();
    let mut plan = DefaultAppImportPlan {
        exported_at: imported.exported_at.clone(),
        ..Default::default()
    };

    for imp in &imported.slots {
        if !seen_ids.insert(imp.id.as_str()) {
            continue;
        }
        let Some(cur) = current_map.get(imp.id.as_str()).copied() else {
            let slot_label = if imp.label.trim().is_empty() {
                imp.id.clone()
            } else {
                imp.label.clone()
            };
            let target_app_name = if imp.current_app_name.trim().is_empty() {
                imp.current_bundle_id
                    .clone()
                    .unwrap_or_else(|| "-".to_string())
            } else {
                imp.current_app_name.clone()
            };
            plan.skipped_other_count += 1;
            plan.entries.push(DefaultAppImportEntry {
                slot_id: imp.id.clone(),
                slot_label,
                spec: imp.spec.clone(),
                is_url_scheme: imp.is_url_scheme,
                current_bundle_id: None,
                current_app_name: "-".to_string(),
                target_bundle_id: imp.current_bundle_id.clone(),
                target_app_name,
                status: DefaultAppImportStatus::UnknownSlot,
            });
            continue;
        };

        let Some(target_bid) = imp
            .current_bundle_id
            .as_deref()
            .filter(|bid| is_valid_bundle_id(bid))
        else {
            plan.skipped_other_count += 1;
            plan.entries.push(DefaultAppImportEntry {
                slot_id: cur.id.clone(),
                slot_label: cur.label.clone(),
                spec: cur.spec.clone(),
                is_url_scheme: cur.is_url_scheme,
                current_bundle_id: cur.current_bundle_id.clone(),
                current_app_name: cur.current_app_name.clone(),
                target_bundle_id: None,
                target_app_name: "-".to_string(),
                status: DefaultAppImportStatus::UnsetInPlan,
            });
            continue;
        };

        let already_matched = cur
            .current_bundle_id
            .as_deref()
            .is_some_and(|cur_bid| cur_bid.eq_ignore_ascii_case(target_bid));
        if already_matched {
            plan.already_matched_count += 1;
            plan.entries.push(DefaultAppImportEntry {
                slot_id: cur.id.clone(),
                slot_label: cur.label.clone(),
                spec: cur.spec.clone(),
                is_url_scheme: cur.is_url_scheme,
                current_bundle_id: cur.current_bundle_id.clone(),
                current_app_name: cur.current_app_name.clone(),
                target_bundle_id: Some(target_bid.to_string()),
                target_app_name: cur.current_app_name.clone(),
                status: DefaultAppImportStatus::AlreadyMatched,
            });
            continue;
        }

        if let Some(cand) = cur
            .candidates
            .iter()
            .find(|c| c.bundle_id.eq_ignore_ascii_case(target_bid))
        {
            plan.will_change_count += 1;
            plan.entries.push(DefaultAppImportEntry {
                slot_id: cur.id.clone(),
                slot_label: cur.label.clone(),
                spec: cur.spec.clone(),
                is_url_scheme: cur.is_url_scheme,
                current_bundle_id: cur.current_bundle_id.clone(),
                current_app_name: cur.current_app_name.clone(),
                target_bundle_id: Some(cand.bundle_id.clone()),
                target_app_name: cand.display_name.clone(),
                status: DefaultAppImportStatus::WillChange,
            });
        } else {
            let target_app_name = if imp.current_app_name.trim().is_empty() {
                target_bid.to_string()
            } else {
                imp.current_app_name.clone()
            };
            plan.uninstalled_count += 1;
            plan.entries.push(DefaultAppImportEntry {
                slot_id: cur.id.clone(),
                slot_label: cur.label.clone(),
                spec: cur.spec.clone(),
                is_url_scheme: cur.is_url_scheme,
                current_bundle_id: cur.current_bundle_id.clone(),
                current_app_name: cur.current_app_name.clone(),
                target_bundle_id: Some(target_bid.to_string()),
                target_app_name,
                status: DefaultAppImportStatus::UninstalledOnHost,
            });
        }
    }

    plan
}

/// 仅对 `WillChange` 条目执行 CoreServices 默认应用切换，其余状态安全跳过。
pub fn apply_default_apps_import_plan(plan: &DefaultAppImportPlan) -> DefaultAppImportApplyResult {
    let mut res = DefaultAppImportApplyResult::default();
    for entry in &plan.entries {
        if entry.status != DefaultAppImportStatus::WillChange {
            res.skipped += 1;
            continue;
        }
        let Some(target_bid) = entry.target_bundle_id.as_deref() else {
            res.skipped += 1;
            continue;
        };
        if !is_valid_bundle_id(target_bid) {
            res.failed
                .push(format!("{}: {}", entry.slot_label, target_bid));
            continue;
        }
        match set_default_app_for_slot(&entry.spec, entry.is_url_scheme, target_bid) {
            Ok(()) => res.updated += 1,
            Err(err) => res.failed.push(format!("{}: {}", entry.slot_label, err)),
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::default_apps::DefaultAppCandidate;
    use std::path::PathBuf;

    fn mk_slot(
        id: &str,
        spec: &str,
        current: Option<(&str, &str)>,
        cands: &[(&str, &str)],
    ) -> DefaultAppSlot {
        DefaultAppSlot {
            id: id.to_string(),
            category: "Code & Docs".to_string(),
            label: format!("Slot {id}"),
            spec: spec.to_string(),
            is_url_scheme: id == "https" || id == "mailto",
            current_bundle_id: current.map(|(bid, _)| bid.to_string()),
            current_app_name: current
                .map(|(_, name)| name.to_string())
                .unwrap_or_else(|| "System Default".to_string()),
            candidates: cands
                .iter()
                .map(|(bid, name)| DefaultAppCandidate {
                    bundle_id: (*bid).to_string(),
                    display_name: (*name).to_string(),
                })
                .collect(),
        }
    }

    fn temp_test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "appcycle-plan-import-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn load_default_apps_export_file_accepts_valid_and_rejects_bad_inputs() {
        let dir = temp_test_dir("load");

        let invalid = dir.join("invalid.json");
        let bad_count = "\u{feff}\n{\"slot_count\":\"private-content\"}";
        std::fs::write(&invalid, bad_count).expect("bad count");
        let error = load_default_apps_export_file(&invalid).expect_err("invalid count");
        assert!(!error.contains("private-content"));
        assert!(error.contains("格式错误（第 2 行") || error.contains("format error at line 2"));

        let valid_export = DefaultAppsExport {
            exported_at: "2026-12-31 22:00:00".to_string(),
            slot_count: 2,
            slots: vec![
                mk_slot(
                    "markdown",
                    "net.daringfireball.markdown",
                    Some(("dev.zed.Zed", "Zed")),
                    &[("dev.zed.Zed", "Zed")],
                ),
                mk_slot("json", "public.json", None, &[]),
            ],
        };
        let valid_path = dir.join("valid.json");
        std::fs::write(
            &valid_path,
            serde_json::to_string_pretty(&valid_export).unwrap(),
        )
        .unwrap();
        let loaded = load_default_apps_export_file(&valid_path).unwrap();
        assert_eq!(loaded, valid_export);

        // 1) Reject empty slots
        let empty_slots = DefaultAppsExport {
            exported_at: "2026-12-31 22:00:00".to_string(),
            slot_count: 0,
            slots: Vec::new(),
        };
        let empty_path = dir.join("empty_slots.json");
        std::fs::write(&empty_path, serde_json::to_string(&empty_slots).unwrap()).unwrap();
        assert!(load_default_apps_export_file(&empty_path).is_err());

        // 2) Reject > 128 slots
        let too_many_slots = DefaultAppsExport {
            exported_at: "2026-12-31 22:00:00".to_string(),
            slot_count: 129,
            slots: (0..129)
                .map(|i| mk_slot(&format!("slot_{i}"), "public.plain-text", None, &[]))
                .collect(),
        };
        let too_many_path = dir.join("too_many.json");
        std::fs::write(
            &too_many_path,
            serde_json::to_string(&too_many_slots).unwrap(),
        )
        .unwrap();
        assert!(load_default_apps_export_file(&too_many_path).is_err());

        // 3) Reject invalid bundle id
        let bad_bid = DefaultAppsExport {
            exported_at: "2026-12-31 22:00:00".to_string(),
            slot_count: 1,
            slots: vec![mk_slot(
                "markdown",
                "net.daringfireball.markdown",
                Some(("--evil-flag", "Evil")),
                &[],
            )],
        };
        let bad_bid_path = dir.join("bad_bid.json");
        std::fs::write(&bad_bid_path, serde_json::to_string(&bad_bid).unwrap()).unwrap();
        assert!(load_default_apps_export_file(&bad_bid_path).is_err());

        // 4) Reject symlink
        #[cfg(unix)]
        {
            let link_path = dir.join("symlink.json");
            std::os::unix::fs::symlink(&valid_path, &link_path).unwrap();
            assert!(load_default_apps_export_file(&link_path).is_err());
        }

        // 5) Reject oversized file (> 2 MiB)
        let big_path = dir.join("oversized.json");
        let big_file = std::fs::File::create(&big_path).unwrap();
        big_file.set_len(MAX_DEFAULT_APPS_IMPORT_BYTES + 1).unwrap();
        assert!(load_default_apps_export_file(&big_path).is_err());

        // 6) Reject parent dir traversal
        assert!(load_default_apps_export_file(Path::new("../escape.json")).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_import_rejects_mismatched_counts_and_duplicate_associations() {
        let dir = temp_test_dir("integrity");
        let path = dir.join("plan.json");
        let load = |plan: &DefaultAppsExport| {
            let data = serde_json::to_vec(plan).expect("encode");
            std::fs::write(&path, data).expect("write fixture");
            load_default_apps_export_file(&path)
        };
        let mut plan = DefaultAppsExport {
            exported_at: "2027-01-01 10:00:00".into(),
            slot_count: 2,
            slots: vec![
                mk_slot("json", "public.json", Some(("dev.zed.Zed", "Zed")), &[]),
                mk_slot("future", "public.future", None, &[]),
            ],
        };
        assert_eq!(load(&plan).expect("unknown type allowed"), plan);
        for count in [1, 3] {
            plan.slot_count = count;
            assert!(load(&plan).is_err());
        }
        plan.slot_count = 2;
        plan.slots[1] = plan.slots[0].clone();
        assert!(load(&plan).is_err());
        plan.slots[1].id = " json ".into();
        plan.slots[1].current_bundle_id = Some("com.apple.TextEdit".into());
        assert!(load(&plan).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn plan_default_apps_import_classifies_all_five_statuses() {
        let host_slots = vec![
            mk_slot(
                "https",
                "https",
                Some(("com.apple.Safari", "Safari")),
                &[
                    ("com.apple.Safari", "Safari"),
                    ("company.thebrowser.Browser", "Arc"),
                ],
            ),
            mk_slot(
                "markdown",
                "net.daringfireball.markdown",
                Some(("dev.zed.Zed", "Zed")),
                &[("dev.zed.Zed", "Zed")],
            ),
            mk_slot(
                "json",
                "public.json",
                Some(("com.apple.TextEdit", "TextEdit")),
                &[("com.apple.TextEdit", "TextEdit")],
            ),
            mk_slot(
                "yaml",
                "public.yaml",
                Some(("com.apple.TextEdit", "TextEdit")),
                &[("com.apple.TextEdit", "TextEdit")],
            ),
        ];

        let imported = DefaultAppsExport {
            exported_at: "2026-12-30 10:00:00".to_string(),
            slot_count: 5,
            slots: vec![
                // Case-insensitive candidate match -> WillChange (uses canonical host candidate casing)
                mk_slot(
                    "https",
                    "https",
                    Some(("COMPANY.thebrowser.Browser", "Arc Old")),
                    &[],
                ),
                // Case-insensitive current match -> AlreadyMatched
                mk_slot(
                    "markdown",
                    "net.daringfireball.markdown",
                    Some(("DEV.zed.Zed", "Zed")),
                    &[],
                ),
                // Not in host candidates -> UninstalledOnHost
                mk_slot(
                    "json",
                    "public.json",
                    Some(("com.sublimetext.4", "Sublime Text")),
                    &[],
                ),
                // No bundle_id in plan -> UnsetInPlan
                mk_slot("yaml", "public.yaml", None, &[]),
                // Unknown slot id -> UnknownSlot
                mk_slot(
                    "future_slot",
                    "public.future",
                    Some(("com.example.Future", "FutureApp")),
                    &[],
                ),
            ],
        };

        let plan = plan_default_apps_import(&host_slots, &imported);
        assert_eq!(plan.exported_at, "2026-12-30 10:00:00");
        assert_eq!(plan.will_change_count, 1);
        assert_eq!(plan.already_matched_count, 1);
        assert_eq!(plan.uninstalled_count, 1);
        assert_eq!(plan.skipped_other_count, 2);
        assert_eq!(plan.entries.len(), 5);

        assert_eq!(plan.entries[0].status, DefaultAppImportStatus::WillChange);
        assert_eq!(
            plan.entries[0].target_bundle_id.as_deref(),
            Some("company.thebrowser.Browser")
        );
        assert_eq!(plan.entries[0].target_app_name, "Arc");

        assert_eq!(
            plan.entries[1].status,
            DefaultAppImportStatus::AlreadyMatched
        );
        assert_eq!(
            plan.entries[2].status,
            DefaultAppImportStatus::UninstalledOnHost
        );
        assert_eq!(plan.entries[2].target_app_name, "Sublime Text");
        assert_eq!(plan.entries[3].status, DefaultAppImportStatus::UnsetInPlan);
        assert_eq!(plan.entries[4].status, DefaultAppImportStatus::UnknownSlot);
    }

    #[test]
    fn plan_dedups_duplicate_slots_and_blocks_invalid_direct_bundle_id() {
        let host_slots = vec![mk_slot(
            "json",
            "public.json",
            Some(("com.apple.TextEdit", "TextEdit")),
            &[("dev.zed.Zed", "Zed")],
        )];
        let imported = DefaultAppsExport {
            exported_at: "2026-12-31 12:00:00".to_string(),
            slot_count: 2,
            slots: vec![
                mk_slot("json", "public.json", Some(("dev.zed.Zed", "Zed")), &[]),
                mk_slot(
                    "json",
                    "public.json",
                    Some(("com.apple.TextEdit", "TextEdit")),
                    &[],
                ),
            ],
        };
        let plan = plan_default_apps_import(&host_slots, &imported);
        assert_eq!(plan.entries.len(), 1);
        assert_eq!(plan.will_change_count, 1);

        let unsafe_imported = DefaultAppsExport {
            exported_at: "2026-12-31 12:00:00".to_string(),
            slot_count: 1,
            slots: vec![mk_slot(
                "json",
                "public.json",
                Some(("--bad-id", "Bad")),
                &[],
            )],
        };
        let safe_plan = plan_default_apps_import(&host_slots, &unsafe_imported);
        assert_eq!(safe_plan.will_change_count, 0);
        assert_eq!(
            safe_plan.entries[0].status,
            DefaultAppImportStatus::UnsetInPlan
        );
    }

    #[test]
    fn apply_default_apps_import_plan_short_circuits_when_no_changes() {
        let host_slots = vec![
            mk_slot(
                "markdown",
                "net.daringfireball.markdown",
                Some(("dev.zed.Zed", "Zed")),
                &[("dev.zed.Zed", "Zed")],
            ),
            mk_slot(
                "json",
                "public.json",
                Some(("com.apple.TextEdit", "TextEdit")),
                &[],
            ),
        ];
        let imported = DefaultAppsExport {
            exported_at: "2026-12-31 12:00:00".to_string(),
            slot_count: 3,
            slots: vec![
                mk_slot(
                    "markdown",
                    "net.daringfireball.markdown",
                    Some(("dev.zed.Zed", "Zed")),
                    &[],
                ),
                mk_slot(
                    "json",
                    "public.json",
                    Some(("com.sublimetext.4", "Sublime Text")),
                    &[],
                ),
                mk_slot("unknown", "public.unknown", None, &[]),
            ],
        };
        let plan = plan_default_apps_import(&host_slots, &imported);
        assert_eq!(plan.will_change_count, 0);

        let applied = apply_default_apps_import_plan(&plan);
        assert_eq!(applied.updated, 0);
        assert_eq!(applied.skipped, 3);
        assert!(applied.failed.is_empty());
    }

    #[test]
    fn apply_default_apps_import_plan_reports_invalid_spec_failure_without_panicking() {
        let plan = DefaultAppImportPlan {
            exported_at: "2026-12-31 12:00:00".to_string(),
            entries: vec![DefaultAppImportEntry {
                slot_id: "custom".to_string(),
                slot_label: "Custom Slot".to_string(),
                spec: "public.unsupported.custom".to_string(),
                is_url_scheme: false,
                current_bundle_id: None,
                current_app_name: "System Default".to_string(),
                target_bundle_id: Some("dev.zed.Zed".to_string()),
                target_app_name: "Zed".to_string(),
                status: DefaultAppImportStatus::WillChange,
            }],
            will_change_count: 1,
            already_matched_count: 0,
            uninstalled_count: 0,
            skipped_other_count: 0,
        };
        let applied = apply_default_apps_import_plan(&plan);
        assert_eq!(applied.updated, 0);
        assert_eq!(applied.skipped, 0);
        assert_eq!(applied.failed.len(), 1);
        assert!(applied.failed[0].contains("Custom Slot"));
    }
}
