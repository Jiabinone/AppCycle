//! 需要真实偏好或应用目录的端到端检查。子进程单独指定 HOME，避免污染并行测试和本机设置。
use crate::AppSettings;
use crate::update_verify::create_secure_temp_dir;
use std::fs;
use std::path::Path;
use std::process::Command;

fn isolated(test: &str, check: impl FnOnce(&Path)) {
    let exe = std::env::current_exe().unwrap();
    let key = "APPCYCLE_TEST_SANDBOX";
    if let Some(root) = std::env::var_os(key) {
        let root = Path::new(&root);
        assert_eq!(Some(root.to_path_buf()), crate::fs_utils::home_dir());
        assert_eq!(fs::read_to_string(root.join("test-name")).unwrap(), test);
        check(root);
        return;
    }
    let dir = create_secure_temp_dir("appcycle-home").unwrap();
    fs::write(dir.join("test-name"), test).unwrap();
    let output = Command::new(exe)
        .args(["--exact", &format!("tests_isolated::{test}"), "--nocapture"])
        .env("HOME", &dir)
        .env(key, &dir)
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(
        output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn offline_scans_and_cached_search() {
    isolated("offline_scans_and_cached_search", |home| {
        use crate::{brew_api, discover, self_update};
        use std::os::unix::fs::PermissionsExt;
        let mut settings = AppSettings::load();
        assert!(!settings.offline_mode);
        assert!(!crate::settings::offline_checks());
        settings.offline_mode = true;
        settings.sync_offline_checks();
        assert!(crate::settings::offline_checks());
        assert!(!AppSettings::settings_path().unwrap().exists());
        assert!(!AppSettings::load().offline_mode);
        assert!(brew_api::refresh_brew_catalog_caches().is_err());
        assert!(discover::search_formulae("fixture", 2).is_empty());
        assert!(!home.join("Library/Caches/com.appcycle.desktop").exists());
        let path = settings.save().unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(AppSettings::load().offline_mode && crate::settings::offline_checks());

        let result =
            crate::scan_updates_for_apps_full_with_progress(Vec::new(), true, true, |_, _| {
                panic!("离线时不应启动更新批次")
            });
        assert!(result.0.is_empty() && result.1.is_empty());
        assert_eq!(
            self_update::check_self_update("0.1.0").unwrap_err(),
            "离线模式已开启"
        );
        assert!(brew_api::refresh_brew_catalog_caches().is_err());
        assert!(discover::search_github_repos("appcycle-test", 1).is_empty());
        assert!(crate::appstore::lookup_app_store_latest("com.example.test").is_none());
        let cache = home.join("Library/Caches/com.appcycle.desktop");
        fs::create_dir_all(&cache).unwrap();
        let json = format!(
            r#"[{{"name":"fixture","versions":{{"stable":"2"}},"desc":"{}"}}]"#,
            "x".repeat(1200)
        );
        let catalog = cache.join("brew_formulae.json");
        fs::write(&catalog, json).unwrap();
        fs::File::open(&catalog)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH)
            .unwrap();
        let results = discover::search_formulae("fixture", 2);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].version, "2");
        settings.offline_mode = false;
        settings.save().unwrap();
        assert!(!crate::settings::offline_checks());
        fs::write(&path, "{").unwrap();
        assert!(AppSettings::load().offline_mode);
    });
}

#[cfg(target_os = "macos")]
fn make_bundle(app: &Path, version: &str) {
    let contents = app.join("Contents");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    fs::copy("/usr/bin/true", contents.join("MacOS/TestApp")).unwrap();
    fs::write(
        contents.join("Info.plist"),
        format!(
            r#"<?xml version="1.0"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>TestApp</string>
<key>CFBundleIdentifier</key><string>org.example.fixture</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
</dict></plist>"#
        ),
    )
    .unwrap();
    assert!(
        Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(app)
            .status()
            .unwrap()
            .success()
    );
}

#[cfg(target_os = "macos")]
#[test]
fn snapshot_restore_roundtrip() {
    isolated("snapshot_restore_roundtrip", |home| {
        use crate::rollback::*;
        let app = home.join("Applications/TestApp.app");
        make_bundle(&app, "1.0");
        assert!(create_apfs_snapshot(&app, "org.example.wrong", "TestApp", "1.0").is_err());
        assert!(list_all_rollbacks().is_empty());
        let snapshot = create_apfs_snapshot(&app, "org.example.fixture", "TestApp", "1.0").unwrap();
        assert_eq!(list_all_rollbacks().len(), 1);
        assert!(snapshot.cdhash.is_some());
        make_bundle(&app, "2.0");
        let mut invalid = snapshot.clone();
        invalid.bundle_id = "org.example.wrong".into();
        assert!(restore_rollback_snapshot(&invalid).is_err());
        let mut wrong_hash = snapshot.clone();
        wrong_hash.cdhash = Some("bad".into());
        assert!(restore_rollback_snapshot(&wrong_hash).is_err());
        let version = || crate::update_verify::read_app_version_info(&app).unwrap().0;
        assert_eq!(version(), "2.0");
        restore_rollback_snapshot(&snapshot).unwrap();
        assert_eq!(version(), "1.0");
        assert!(
            Command::new("/usr/bin/codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(&app)
                .status()
                .unwrap()
                .success()
        );
        delete_rollback_snapshot(&snapshot).unwrap();
        assert!(list_all_rollbacks().is_empty());
    });
}
