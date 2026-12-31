#[cfg(test)]
use super::*;
use crate::models::ResidualFile;
use std::process::Command;

fn app(id: usize, name: &str, path: &str) -> AppEntry {
    AppEntry {
        id,
        name: name.into(),
        icon_text: "A".into(),
        icon_color: 0x3b82f6,
        icon_png_path: None,
        bundle_id: format!("com.example.app{id}"),
        version: "1.0.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: AppSource::Manual,
        arch: Arch::Arm64,
        signed_by: "Dev".into(),
        path: path.into(),
        binary_size_bytes: 1_000,
        last_opened_days: 30,
        last_opened_label: "30d ago".into(),
        running: false,
        protected: false,
        web_app_url: None,
        residuals: Vec::new(),
    }
}

fn res(id: usize, path: &str, size_bytes: u64) -> ResidualFile {
    ResidualFile {
        id,
        category: "Caches".into(),
        path: path.into(),
        size_bytes,
        is_cache: true,
        selected: false,
        shared_with: Vec::new(),
    }
}

#[test]
fn bulk_uninstallable_blocks_protected_system_and_non_app_paths() {
    let mut locked = app(2, "Locked", "/Applications/Locked.app");
    locked.protected = true;
    let mut sys = app(3, "Safari", "/Applications/Safari.app");
    sys.source = AppSource::System;
    let mut cli = app(5, "Cli", "/usr/local/bin/tool");
    cli.source = AppSource::Homebrew;
    let apps = vec![
        app(1, "Demo", "/Applications/Demo.app"),
        locked,
        sys,
        app(4, "SysUtil", "/System/Applications/SysUtil.app"),
        cli,
    ];
    assert_eq!(collect_uninstallable_ids(&apps), HashSet::from([1]));
}

#[test]
fn plan_preserves_shared_residuals_with_remaining_or_protected_apps_and_dedups_selected() {
    let sk = "~/Library/Caches/com.suite.shared";
    let ss = "~/Library/Caches/com.suite.selected_only";
    let ea = "~/Library/Caches/com.suite.app_a";
    let eb = "~/Library/Caches/com.suite.app_b";
    let mut a = app(1, "Suite A", "/Applications/Suite A.app");
    a.residuals = vec![
        res(1, sk, 500),
        res(2, ss, 300),
        res(3, ea, 200),
        res(4, "~/.ssh/id_rsa", 999),
    ];
    let mut b = app(2, "Suite B", "/Applications/Suite B.app");
    b.binary_size_bytes = 2_000;
    b.residuals = vec![res(5, ss, 300), res(6, eb, 400)];
    let mut c = app(3, "Suite Protected", "/Applications/Suite Protected.app");
    c.source = AppSource::System;
    c.protected = true;
    c.residuals = vec![res(7, sk, 500)];

    let plan = build_bulk_uninstall_plan(&[a, b, c], &HashSet::from([1, 2, 3, 999]));
    assert_eq!(plan.skipped_protected, 1);
    assert_eq!(plan.preserved_shared_residual_count, 1);
    assert_eq!(plan.items.len(), 2);
    assert_eq!(plan.total_app_bytes, 3_000);
    assert_eq!(plan.total_residual_bytes, 900);
    assert_eq!(plan.total_bytes(), 3_900);
    assert_eq!(plan.items[0].shared_residual_preserved_count, 1);
    let a_paths: Vec<&str> = plan.items[0]
        .exclusive_residuals
        .iter()
        .map(|r| r.path.as_str())
        .collect();
    let b_paths: Vec<&str> = plan.items[1]
        .exclusive_residuals
        .iter()
        .map(|r| r.path.as_str())
        .collect();
    assert_eq!(a_paths, vec![ss, ea]);
    assert_eq!(b_paths, vec![eb]);
}

#[test]
fn plan_handles_empty_selection_and_ui_copy_helpers() {
    let plan =
        build_bulk_uninstall_plan(&[app(1, "Demo", "/Applications/Demo.app")], &HashSet::new());
    assert!(plan.is_empty() && plan.total_bytes() == 0);
    assert!(format_bulk_plan_summary(&plan, Locale::En).contains("system & protected apps locked"));

    let ok = BulkUninstallSummary {
        outcomes: vec![],
        removed_app_ids: vec![1, 2],
        removed_names: vec!["Alpha".into(), "Beta".into()],
        removed_paths: vec![],
        failed_count: 0,
        total_freed_bytes: 2 * 1024 * 1024,
        total_removed_residuals: 3,
    };
    assert_eq!(
        format_bulk_result_toast(Locale::En, true, &ok),
        "Moved 2 apps (2.0 MB) to Trash"
    );
    let (title, detail, delta) = format_bulk_history_entry(Locale::ZhHans, true, &ok);
    assert!(title.contains("批量卸载 2 款应用") && detail.contains("3 项残留文件"));
    assert_eq!(delta.as_deref(), Some("-2.0 MB"));
    let partial = BulkUninstallSummary {
        failed_count: 1,
        ..ok
    };
    assert!(format_bulk_result_toast(Locale::ZhHans, false, &partial).contains("1 款失败"));
}

#[test]
fn markdown_export_escapes_cells_and_supports_both_locales() {
    let mut a = app(1, "Pipe | App\nName", "/Applications/Pipe|App.app");
    a.source = AppSource::Homebrew;
    a.binary_size_bytes = 2 * 1024 * 1024;
    a.bundle_id = "com.example.pipe|app".into();
    a.new_version = Some("2.0.0".into());
    a.running = true;
    a.residuals = vec![res(1, "~/Library/Caches/com.example.pipe", 1024 * 1024)];

    let md_zh = format_bulk_selection_markdown(&[&a], Locale::ZhHans);
    assert!(md_zh.contains("# AppCycle 已选应用清单") && md_zh.contains("Pipe \\| App Name"));
    assert!(md_zh.contains("com.example.pipe\\|app") && md_zh.contains("1.0.0 → 2.0.0"));
    assert!(md_zh.contains("| 运行中 |"));
    let md_en = format_bulk_selection_markdown(&[&a], Locale::En);
    assert!(md_en.contains("# AppCycle Selected Apps Inventory"));
    assert!(md_en.contains("1 selected app") && md_en.contains("| Running |"));
    let empty = format_bulk_selection_markdown(&[], Locale::En);
    assert!(empty.contains("No applications are currently selected."));
}

fn isolated_exec(test_name: &str, check: impl FnOnce(&Path)) {
    let exe = std::env::current_exe().expect("current_exe");
    let key = "APPCYCLE_BATCH_UNINSTALL_SANDBOX";
    if let Some(root) = std::env::var_os(key) {
        let root = Path::new(&root);
        assert_eq!(Some(root.to_path_buf()), crate::fs_utils::home_dir());
        check(root);
        return;
    }
    let dir =
        crate::update_verify::create_secure_temp_dir("appcycle-bulk-uninst").expect("temp_dir");
    let canon = dir.canonicalize().expect("canon");
    let out = Command::new(exe)
        .args(["--exact", &format!("batch_uninstall::tests::{test_name}")])
        .env("HOME", &canon)
        .env(key, &canon)
        .output()
        .expect("spawn");
    let _ = std::fs::remove_dir_all(&canon);
    assert!(out.status.success());
}

#[test]
fn execute_plan_removes_real_bundles_and_exclusive_residuals_in_tempdir() {
    isolated_exec(
        "execute_plan_removes_real_bundles_and_exclusive_residuals_in_tempdir",
        |home| {
            let (apps_dir, caches_dir) = (home.join("Applications"), home.join("Library/Caches"));
            let (p1, p2, pk) = (
                apps_dir.join("Alpha.app"),
                apps_dir.join("Beta.app"),
                apps_dir.join("Keep.app"),
            );
            for p in [&p1, &p2, &pk] {
                std::fs::create_dir_all(p.join("Contents")).expect("mkdir bundle");
                std::fs::write(p.join("Contents/Info.plist"), b"plist").expect("write plist");
            }
            let (ra, rab, rk) = (
                caches_dir.join("com.test.alpha"),
                caches_dir.join("com.test.shared_ab"),
                caches_dir.join("com.test.shared_keep"),
            );
            for r in [&ra, &rab, &rk] {
                std::fs::create_dir_all(r).expect("mkdir res");
                std::fs::write(r.join("data.bin"), b"1234").expect("write");
            }
            let mut a1 = app(1, "Alpha", &p1.to_string_lossy());
            a1.residuals = vec![
                res(1, "~/Library/Caches/com.test.alpha", 200),
                res(2, "~/Library/Caches/com.test.shared_ab", 300),
                res(3, "~/Library/Caches/com.test.shared_keep", 500),
            ];
            let mut a2 = app(2, "Beta", &p2.to_string_lossy());
            a2.binary_size_bytes = 2_000;
            a2.residuals = vec![res(4, "~/Library/Caches/com.test.shared_ab", 300)];
            let mut a3 = app(
                3,
                "Missing",
                &apps_dir.join("Missing.app").to_string_lossy(),
            );
            a3.binary_size_bytes = 4_000;
            let mut a4 = app(4, "Keep", &pk.to_string_lossy());
            a4.binary_size_bytes = 8_000;
            a4.residuals = vec![res(5, "~/Library/Caches/com.test.shared_keep", 500)];

            let plan = build_bulk_uninstall_plan(&[a1, a2, a3, a4], &HashSet::from([1, 2, 3]));
            assert_eq!(plan.items.len(), 3);
            assert_eq!(plan.preserved_shared_residual_count, 1);
            let sum = execute_bulk_uninstall_plan(&plan, false);
            assert_eq!(sum.removed_app_ids, vec![1, 2]);
            assert_eq!(sum.failed_count, 1);
            assert_eq!(sum.total_removed_residuals, 2);
            assert_eq!(sum.total_freed_bytes, 3_500);
            assert!(!p1.exists() && !p2.exists() && !ra.exists() && !rab.exists());
            assert!(pk.exists() && rk.exists());
        },
    );
}
