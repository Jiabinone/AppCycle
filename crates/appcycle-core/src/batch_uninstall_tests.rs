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
fn selection_and_completion_track_paths_and_bundle_ids_across_rescans() {
    let a = app(1, "Demo", "/Applications/Demo.app");
    let mut b = app(2, "Demo", "/Applications/Other/Demo.app");
    b.bundle_id.clone_from(&a.bundle_id);
    let mut selection = BulkAppSelection::default();
    assert!(selection.toggle(&a));
    assert!(selection.contains(&a));
    assert!(!selection.contains(&b));
    let old = [a.clone(), b.clone()];
    let plan = build_bulk_uninstall_plan(&old, &selection.current_ids(&old));
    assert_eq!(plan.items.len(), 1);
    let mut renumbered = a.clone();
    renumbered.id = 8;
    b.id = 1;
    let current = [b, renumbered];
    let ids = selection.current_ids(&current);
    assert_eq!(ids, HashSet::from([8]));
    assert!(plan.same_targets(&build_bulk_uninstall_plan(&current, &ids)));
    let summary = BulkUninstallSummary {
        removed_paths: vec![a.path.clone()],
        removed_app_ids: vec![1],
        ..Default::default()
    };
    let removed = plan.removed_selection(&summary);
    assert_eq!(removed.current_ids(&current), ids);
    let mut replaced = a.clone();
    replaced.bundle_id = "org.example.other".into();
    assert!(!removed.contains(&replaced));
    selection.select_all(std::slice::from_ref(&replaced));
    selection.forget(&removed);
    assert!(selection.contains(&replaced));
    replaced.protected = true;
    selection.retain_apps(std::slice::from_ref(&replaced));
    replaced.protected = false;
    assert!(!selection.contains(&replaced));
}

#[test]
fn partial_completion_keeps_failed_targets_selected_after_renumbering() {
    let mut apps = [
        app(1, "A", "/Applications/A.app"),
        app(2, "B", "/Applications/B.app"),
    ];
    let mut selected = BulkAppSelection::default();
    selected.select_all(&apps);
    let plan = build_bulk_uninstall_plan(&apps, &selected.current_ids(&apps));
    apps.reverse();
    apps[0].id = 1;
    apps[1].id = 2;
    assert!(plan.same_targets(&build_bulk_uninstall_plan(
        &apps,
        &selected.current_ids(&apps)
    )));
    let summary = BulkUninstallSummary {
        removed_app_ids: vec![1],
        removed_paths: vec!["/Applications/A.app".into()],
        failed_count: 1,
        ..Default::default()
    };
    let removed = plan.removed_selection(&summary);
    assert_eq!(removed.current_ids(&apps), HashSet::from([2]));
    selected.forget(&removed);
    assert_eq!(selected.current_ids(&apps), HashSet::from([1]));
    assert!(selected.contains(&apps[0]));
}

#[test]
fn duplicate_scan_ids_and_changed_removal_targets_are_rejected() {
    let mut a = app(1, "Demo", "/Applications/Demo.app");
    let b = app(1, "Other", "/Applications/Other.app");
    let mut selected = BulkAppSelection::default();
    selected.select_all(std::slice::from_ref(&a));
    assert!(selected.current_ids(&[a.clone(), b]).is_empty());
    let build = |item: &AppEntry| {
        build_bulk_uninstall_plan(std::slice::from_ref(item), &HashSet::from([1]))
    };
    let initial = build(&a);
    assert!(!initial.is_empty());
    a.running = true;
    assert!(!initial.same_targets(&build(&a)));
    a.running = false;
    a.residuals
        .push(res(1, "~/Library/Caches/com.example.demo", 2));
    assert!(!initial.same_targets(&build(&a)));
    a.residuals.clear();
    a.bundle_id.push_str(".replacement");
    assert!(!initial.same_targets(&build(&a)));
    a.protected = true;
    assert!(!initial.same_targets(&build(&a)));
}

fn write_info(bundle: &Path, id: &str) {
    let mut dict = plist::Dictionary::new();
    dict.insert("CFBundleIdentifier".into(), plist::Value::String(id.into()));
    plist::Value::Dictionary(dict)
        .to_file_xml(bundle.join("Contents/Info.plist"))
        .expect("write plist");
}

#[test]
fn bundle_preflight_rejects_a_replacement_or_link_without_removing_it() {
    let base = crate::update_verify::create_secure_temp_dir("bulk-check").expect("temp");
    let target = base.join("Demo.app");
    std::fs::create_dir_all(target.join("Contents")).expect("bundle");
    let path = target.to_str().expect("path");
    assert!(!matches_installed_bundle(path, "org.demo"));
    write_info(&target, "org.demo");
    assert!(matches_installed_bundle(path, "org.demo"));
    assert!(!matches_installed_bundle(path, ""));
    let alias = base.join("Alias.app");
    std::os::unix::fs::symlink(&target, &alias).expect("alias");
    assert!(!matches_installed_bundle(
        alias.to_str().expect("alias path"),
        "org.demo"
    ));
    write_info(&target, "org.other");
    assert!(!matches_installed_bundle(path, "org.demo"));
    assert!(target.is_dir());
    let _ = std::fs::remove_dir_all(base);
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
fn residual_cleanup_waits_for_every_owner_but_not_unrelated_apps() {
    let shared = "~/Library/Caches/com.suite.selected";
    let private_a = "~/Library/Caches/com.suite.alpha";
    let private_b = "~/Library/Caches/com.suite.beta";
    let mut a = app(1, "Alpha", "/Applications/Alpha.app");
    let mut b = app(2, "Beta", "/Applications/Beta.app");
    let c = app(3, "Gamma", "/Applications/Gamma.app");
    a.residuals = vec![res(1, shared, 300), res(2, private_a, 200)];
    b.residuals = vec![
        res(3, shared, 300),
        res(4, shared, 300),
        res(5, private_b, 400),
    ];
    let apps = [a, b, c];
    let selected = HashSet::from([1, 2, 3]);
    let plan = build_bulk_uninstall_plan(&apps, &selected);
    assert_eq!(plan.total_residual_count(), 3);
    assert_eq!(plan.total_residual_bytes, 900);
    assert_eq!(plan.items[0].exclusive_residuals[0].owner_paths.len(), 2);
    let mut reversed = apps.clone();
    reversed.reverse();
    assert!(plan.same_targets(&build_bulk_uninstall_plan(&reversed, &selected)));
    for loc in [Locale::ZhHans, Locale::En] {
        let hint = pick_for(loc, "关联应用全部卸载", "all apps using them");
        let (_, text, _) = format_bulk_modal_copy(&plan, true, false, loc);
        assert!(text.contains(hint));
    }
    for (failed, expected, bytes) in [
        (1, vec![private_b], 400),
        (2, vec![private_a], 200),
        (3, vec![shared, private_a, private_b], 900),
    ] {
        let mut summary = simulated_outcomes(&plan, failed);
        let mut removed = Vec::new();
        residuals::apply_after_uninstall(&plan, &mut summary, |path| {
            removed.push(path.to_string());
            true
        });
        assert_eq!(removed, expected);
        assert_eq!(summary.total_removed_residuals, removed.len());
        assert_eq!(summary.total_freed_bytes, 2_000 + bytes);
        let successful: u64 = summary.outcomes.iter().map(|o| o.freed_bytes).sum();
        assert_eq!(summary.total_freed_bytes, successful);
    }

    let mut changed = apps;
    changed[1].residuals.retain(|r| r.path != shared);
    let unshared = build_bulk_uninstall_plan(&changed, &selected);
    assert_eq!(unshared.total_bytes(), plan.total_bytes());
    assert!(!plan.same_targets(&unshared));
}

fn simulated_outcomes(plan: &BulkUninstallPlan, failed: usize) -> BulkUninstallSummary {
    let mut summary = BulkUninstallSummary::default();
    for item in &plan.items {
        let removed = item.app_id != failed;
        let freed_bytes = if removed { item.binary_size_bytes } else { 0 };
        summary.total_freed_bytes += freed_bytes;
        summary.outcomes.push(BulkUninstallItemOutcome {
            app_id: item.app_id,
            path: item.path.clone(),
            name: item.name.clone(),
            removed,
            freed_bytes,
            removed_residuals: 0,
            error: None,
        });
    }
    summary
}

#[test]
fn nested_references_and_unconfirmed_cleanup_do_not_count_as_freed() {
    let parent = "~/Library/Caches/org.example.parent";
    let mut a = app(1, "Alpha", "/Applications/Alpha.app");
    let mut b = app(2, "Beta", "/Applications/Beta.app");
    a.residuals = vec![res(1, parent, 500)];
    b.residuals = vec![res(2, &format!("{parent}/data"), 300)];
    let apps = [a, b];
    for only in [1, 2] {
        let plan = build_bulk_uninstall_plan(&apps, &HashSet::from([only]));
        assert_eq!(plan.total_residual_count(), 0);
        assert_eq!(plan.preserved_shared_residual_count, 1);
    }
    let plan = build_bulk_uninstall_plan(&apps, &HashSet::from([1, 2]));
    assert_eq!(plan.total_residual_count(), 1);
    assert_eq!(plan.total_residual_bytes, 500);
    for failed in [1, 2] {
        let mut summary = simulated_outcomes(&plan, failed);
        let mut attempts = 0;
        residuals::apply_after_uninstall(&plan, &mut summary, |_| {
            attempts += 1;
            true
        });
        assert_eq!(attempts, 0);
        assert_eq!(summary.total_freed_bytes, 1_000);
    }
    let mut summary = simulated_outcomes(&plan, 0);
    residuals::apply_after_uninstall(&plan, &mut summary, |_| false);
    assert_eq!(summary.total_removed_residuals, 0);
    assert_eq!(summary.total_freed_bytes, 2_000);
    let mut legacy = plan;
    legacy.items[0].exclusive_residuals[0].owner_paths.clear();
    residuals::apply_after_uninstall(&legacy, &mut summary, |_| true);
    assert_eq!(summary.total_removed_residuals, 0);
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
            for (p, id) in [(&p1, 1), (&p2, 2), (&pk, 4)] {
                std::fs::create_dir_all(p.join("Contents")).expect("mkdir bundle");
                write_info(p, &format!("com.example.app{id}"));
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
