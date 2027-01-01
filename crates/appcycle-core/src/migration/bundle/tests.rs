use super::*;
use crate::default_apps::{DefaultAppCandidate, DefaultAppSlot};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

fn temp_bundle_dir(tag: &str) -> PathBuf {
    crate::update_verify::create_secure_temp_dir(&format!("appcycle-bundle-{tag}")).expect("dir")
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
fn source_plan_requires_the_original_file_and_keeps_its_input() {
    let dir = temp_bundle_dir("source");
    let path = dir.join("custom_sources.json");
    std::fs::write(&path, "[]").expect("empty");
    let mut bundle = sample_bundle();
    bundle.brewfile_text.clear();
    let preview = || analyze_with_sources(&bundle, &[], &[], CustomSourceSnapshot::read(&path));
    let pre = preview();
    assert_eq!(pre.new_custom_source_count, Some(1));
    let plan = pre.source_plan.expect("writable preview");
    let other = r#"[{"name":"Other","cask":"other"}]"#;
    std::fs::write(&path, other).expect("local edit");
    assert!(merge_bundle_custom_sources(plan).is_err());
    assert_eq!(std::fs::read_to_string(&path).expect("kept"), other);

    let pre = preview();
    let plan = pre.source_plan.expect("refreshed");
    assert_eq!(merge_bundle_custom_sources(plan.clone()).expect("merge"), 1);
    assert!(merge_bundle_custom_sources(plan).is_err());
    let loaded = CustomSourceSnapshot::read(&path).expect("merged list");
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded[0].name, "Other");
    assert_eq!(loaded[1].name, "Ghostty");
    let pre = preview();
    assert_eq!(pre.new_custom_source_count, Some(0));
    assert!(pre.source_plan.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unreadable_sources_leave_the_previous_backup_and_other_sections_intact() {
    let dir = temp_bundle_dir("unreadable");
    let path = dir.join("custom_sources.json");
    let output = dir.join("existing.json");
    std::fs::write(&path, "[").expect("damaged");
    std::fs::write(&output, "prior backup").expect("old");
    let mut bundle = sample_bundle();
    bundle.brewfile_text.clear();
    let invalid = CustomSourceSnapshot::read(&path);
    assert!(invalid.is_err());
    let result = build_with_sources(&[], invalid.clone())
        .and_then(|b| export_mac_migration_bundle_to_path(&b, &output));
    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&output).expect("old"),
        "prior backup"
    );
    let pre = analyze_with_sources(&bundle, &[], &[], invalid.clone());
    assert_eq!(pre.new_custom_source_count, None);
    assert!(pre.source_plan.is_none());
    assert_eq!(pre.toolchain_package_count, 3);
    assert_eq!(pre.bundle.default_apps, bundle.default_apps);
    bundle.custom_sources.clear();
    let no_sources = analyze_with_sources(&bundle, &[], &[], invalid);
    assert_eq!(no_sources.new_custom_source_count, Some(0));
    assert!(no_sources.source_plan.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn first_merge_can_create_a_missing_file_and_keeps_template_entries() {
    let dir = temp_bundle_dir("first-use");
    let path = dir.join("custom_sources.json");
    let mut bundle = sample_bundle();
    bundle.brewfile_text.clear();
    bundle.custom_sources[0].name = "Example".into();
    bundle.custom_sources[0].url = Some("https://example.invalid/app".into());
    let sources = CustomSourceSnapshot::read(&path).expect("defaults");
    let original = sources.len();
    let preview = analyze_with_sources(&bundle, &[], &[], Ok(sources));
    assert!(!path.exists());
    let plan = preview.source_plan.expect("ready");
    assert_eq!(merge_bundle_custom_sources(plan).expect("apply"), 1);
    let saved = CustomSourceSnapshot::read(&path).expect("saved");
    assert_eq!(saved.len(), original + 1);
    assert_eq!(saved[original].name, "Example");
    let _ = std::fs::remove_dir_all(dir);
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
    let preview = analyze_bundle_import_with_context(&bundle, &cur_slots, &existing_sources, &[]);
    assert_eq!(preview.brewfile_entries.len(), 3);
    assert_eq!(preview.default_apps_plan.will_change_count, 1);
    assert_eq!(preview.new_custom_source_count, Some(1));
    assert!(preview.source_plan.is_none());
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
