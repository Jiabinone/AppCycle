use super::*;

fn with_counts(counts: &[usize]) -> MacMigrationBundle {
    MacMigrationBundle {
        schema_version: BUNDLE_SCHEMA_VERSION,
        generated_at: "2027-01-01".into(),
        brewfile_text: String::new(),
        default_apps: DefaultAppsExport {
            exported_at: String::new(),
            slot_count: 0,
            slots: Vec::new(),
        },
        custom_sources: Vec::new(),
        toolchains: counts
            .iter()
            .enumerate()
            .map(|(i, &package_count)| BundleToolchainEntry {
                ecosystem: format!("Tool {i}"),
                package_count,
            })
            .collect(),
    }
}

#[test]
fn package_totals_are_checked_before_writing_or_importing() {
    let dir = crate::update_verify::create_secure_temp_dir("bundle-counts").expect("temp dir");
    let path = dir.join("bundle.json");
    let valid = with_counts(&[usize::MAX - 1, 1, 0]);
    export_mac_migration_bundle_to_path(&valid, &path).expect("exact limit");
    let loaded = load_mac_migration_bundle_from_path(&path).expect("read");
    assert_eq!(checked_package_total(&loaded), Some(usize::MAX));
    let original = std::fs::read(&path).expect("original");

    let invalid = with_counts(&[usize::MAX, 1]);
    assert!(checked_package_total(&invalid).is_none());
    for (loc, expected) in [(Locale::ZhHans, "包总数"), (Locale::En, "package total")] {
        let err = validate_bundle(&invalid, loc).expect_err("overflow");
        assert!(err.contains(expected));
    }
    assert!(export_mac_migration_bundle_to_path(&invalid, &path).is_err());
    assert_eq!(std::fs::read(&path).expect("preserved"), original);
    let bytes = serde_json::to_vec(&invalid).expect("encode");
    std::fs::write(&path, bytes).expect("external bundle");
    assert!(load_mac_migration_bundle_from_path(&path).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn preview_and_runbook_agree_even_for_unvalidated_counts() {
    for (bundle, total) in [
        (with_counts(&[]), 0),
        (with_counts(&[0, 0]), 0),
        (with_counts(&[3, 5, 7]), 15),
        (with_counts(&[usize::MAX, 1]), usize::MAX),
    ] {
        let preview = analyze_bundle_import_with_context(&bundle, &[], &[], &[]);
        assert_eq!(preview.toolchain_package_count, total);
        let en = format_bundle_runbook_markdown(&bundle, Locale::En);
        let zh = format_bundle_runbook_markdown(&bundle, Locale::ZhHans);
        assert!(en.contains(&format!("({total} items)")));
        assert!(zh.contains(&format!("({total} 项)")));
    }
}
