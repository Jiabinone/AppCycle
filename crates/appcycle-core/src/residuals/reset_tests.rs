#[cfg(test)]
use super::*;

fn mk(id: usize, cat: &str, path: &str, sz: u64, cache: bool) -> ResidualFile {
    ResidualFile {
        id,
        category: cat.to_string(),
        path: path.to_string(),
        size_bytes: sz,
        is_cache: cache,
        selected: true,
        shared_with: Vec::new(),
    }
}

fn mode_of(p: &Path) -> u32 {
    std::fs::symlink_metadata(p)
        .expect("m")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn classifies_all_reset_categories_accurately() {
    use ResetCategory::*;
    let c = |cat, sub, cache| classify_residual_category(cat, &format!("~/Library/{sub}"), cache);
    assert_eq!(c("Caches", "Caches/com.demo.app", true), CachesAndLogs);
    assert_eq!(c("Logs", "Logs/Demo", true), CachesAndLogs);
    assert_eq!(
        c("HTTPStorages", "HTTPStorages/com.demo", true),
        CachesAndLogs
    );
    assert_eq!(c("WebKit", "WebKit/com.demo", true), CachesAndLogs);
    assert_eq!(
        c("Cookies", "Cookies/com.demo.binarycookies", true),
        CachesAndLogs
    );
    assert_eq!(
        c(
            "CrashReporter",
            "Application Support/CrashReporter/Demo.plist",
            true
        ),
        CachesAndLogs
    );
    assert_eq!(
        c("Preferences", "Preferences/com.demo.app.plist", false),
        Preferences
    );
    assert_eq!(
        c("LaunchAgents", "LaunchAgents/com.demo.agent.plist", false),
        Preferences
    );
    assert_eq!(
        c("Application Support", "Application Support/Demo", false),
        AppSupportAndData
    );
    assert_eq!(
        c("Containers", "Containers/com.demo.app", false),
        ContainersAndState
    );
    assert_eq!(
        c("Group Containers", "Group Containers/group.com.demo", false),
        ContainersAndState
    );
    assert_eq!(
        c(
            "Saved Application State",
            "Saved Application State/com.demo.app.savedState",
            true
        ),
        ContainersAndState
    );
}

#[test]
fn summarize_and_select_exclude_shared_and_unsafe_targets() {
    let mut shared = mk(
        4,
        "Application Support",
        "~/Library/Application Support/SharedSuite",
        9_999,
        false,
    );
    shared.shared_with = vec!["CompanionApp".into()];
    let residuals = vec![
        mk(1, "Caches", "~/Library/Caches/com.demo.app", 1_000, true),
        mk(2, "Logs", "~/Library/Logs/com.demo.app", 500, true),
        mk(
            3,
            "Preferences",
            "~/Library/Preferences/com.demo.app.plist",
            200,
            false,
        ),
        shared,
        mk(
            5,
            "Preferences",
            "~/Library/Preferences/com.apple.Safari.plist",
            888,
            false,
        ),
        mk(
            6,
            "Application Support",
            "~/Library/Application Support/../evil",
            777,
            false,
        ),
        mk(
            7,
            "Saved Application State",
            "~/Library/Saved Application State/com.demo.app.savedState",
            300,
            true,
        ),
    ];
    let summaries = summarize_reset_categories(&residuals);
    assert_eq!(summaries.len(), 3);
    assert_eq!(summaries[0].category, ResetCategory::CachesAndLogs);
    assert_eq!(summaries[0].item_count, 2);
    assert_eq!(summaries[0].total_bytes, 1_500);
    assert_eq!(summaries[1].category, ResetCategory::Preferences);
    assert_eq!(summaries[1].total_bytes, 200);
    assert_eq!(summaries[2].category, ResetCategory::ContainersAndState);
    assert_eq!(summaries[2].total_bytes, 300);

    let selected = select_reset_targets(&residuals, &[ResetCategory::Preferences]);
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].id, 3);
}

#[test]
fn backup_copies_files_and_nested_dirs_skips_symlinks_and_enforces_perms_and_limits() {
    let sandbox = crate::update_verify::create_secure_temp_dir("appcycle-reset-backup-test")
        .expect("create temp sandbox");
    let src = sandbox.join("src");
    let b_root = sandbox.join("backups");
    std::fs::create_dir_all(src.join("AppSupport/nested")).expect("mkdir src");
    std::fs::create_dir_all(&b_root).expect("mkdir backup_root");

    let plist = src.join("com.demo.app.plist");
    std::fs::write(&plist, b"plist-data-123").expect("write plist");
    std::fs::write(
        src.join("AppSupport/nested/settings.json"),
        b"{\"theme\":\"dark\"}",
    )
    .expect("write nested");

    let outside = sandbox.join("outside_secret.txt");
    std::fs::write(&outside, b"do-not-follow").expect("write outside");
    std::os::unix::fs::symlink(&outside, src.join("AppSupport/nested/escape_link"))
        .expect("nested link");
    let direct_link = src.join("direct_symlink");
    std::os::unix::fs::symlink(&outside, &direct_link).expect("direct link");
    let huge = src.join("huge_cache.bin");
    std::fs::write(&huge, b"small-placeholder-on-disk").expect("write huge");

    let ps = |p: &Path| p.to_string_lossy().to_string();
    let targets = vec![
        mk(1, "Preferences", &ps(&plist), 14, false),
        mk(
            2,
            "Application Support",
            &ps(&src.join("AppSupport")),
            16,
            false,
        ),
        mk(3, "Application Support", &ps(&direct_link), 13, false),
        mk(4, "Caches", &ps(&huge), 128 * 1024 * 1024, true),
    ];

    let res = backup_residuals_before_reset("Demo App", "com.demo.app", &targets, Some(&b_root))
        .expect("backup succeeds");
    assert_eq!(res.backed_up_count, 2);
    assert_eq!(res.backed_up_bytes, 30);
    assert_eq!(res.skipped_large_count, 1);

    let session = PathBuf::from(&res.backup_dir);
    assert_eq!(mode_of(&session), 0o700);
    let m_path = session.join("manifest.json");
    assert_eq!(mode_of(&m_path), 0o600);

    let manifest: ResetBackupManifest =
        serde_json::from_str(&std::fs::read_to_string(&m_path).expect("read")).expect("parse");
    assert_eq!(manifest.app_name, "Demo App");
    assert_eq!(manifest.bundle_id, "com.demo.app");
    assert_eq!(manifest.items.len(), 2);
    assert_eq!(
        std::fs::read(session.join(&manifest.items[0].backup_rel_path)).expect("r"),
        b"plist-data-123"
    );
    let item2_dir = session.join(&manifest.items[1].backup_rel_path);
    assert_eq!(
        std::fs::read(item2_dir.join("nested/settings.json")).expect("r"),
        b"{\"theme\":\"dark\"}"
    );
    assert!(std::fs::symlink_metadata(item2_dir.join("nested/escape_link")).is_err());

    let res2 =
        backup_residuals_before_reset("Demo App", "com.demo.app", &targets[..1], Some(&b_root))
            .expect("second backup succeeds");
    assert_ne!(res.backup_dir, res2.backup_dir);

    let big_real = src.join("oversized_real.dat");
    std::fs::write(&big_real, vec![b'x'; 2048]).expect("write 2KB");
    let tight = mk(10, "Preferences", &ps(&big_real), 0, false);
    let res_tight = backup_residuals_before_reset_with_limit(
        "Demo App",
        "com.demo.app",
        &[tight],
        Some(&b_root),
        512,
        256,
    )
    .expect("tight backup");
    assert_eq!(res_tight.backed_up_count, 0);
    assert_eq!(res_tight.skipped_large_count, 1);

    let _ = std::fs::remove_dir_all(&sandbox);
}
