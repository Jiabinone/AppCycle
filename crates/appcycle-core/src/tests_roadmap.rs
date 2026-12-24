use std::fs;
use std::path::PathBuf;

use crate::brew_manage::{parse_autoremove_preview, parse_brew_services};
use crate::cleanup::{cleanup_group_label, is_safe_cleanup_path, is_safe_for_auto_clean};
use crate::console_log::{
    append_console_log, clear_console_logs, format_console_logs_plain, snapshot_console_logs,
};
use crate::default_apps::{scan_default_app_slots, set_default_app_for_slot};
use crate::extensions::{
    ExtensionItem, ExtensionKind, ExtensionStateTone, count_extensions_for_app,
    is_removable_standalone_extension_path, mark_orphan_extensions, parse_pluginkit_output,
    parse_system_extensions, resolve_browser_extension_icon,
};
use crate::migration::{BrewfileEntryKind, parse_brewfile};
use crate::models::{CleanupItem, CleanupKind};
use crate::project_purge::{
    PurgeArtifactKind, group_purge_artifacts, is_safe_purge_target, scan_project_artifacts,
};
use crate::security_profile::{
    AppSecurityProfile, is_valid_bundle_id, parse_btm_dump, parse_codesign_dvv,
    parse_entitlements_xml, parse_spctl_output,
};
use crate::space_lens::{
    delete_space_entry, is_space_protected_path, scan_space_directory, space_breadcrumbs,
};
use crate::toolchain::{
    is_valid_cargo_crate, is_valid_npm_pkg, is_valid_rustup_channel, is_valid_toolchain_pkg,
    parse_cargo_install_update, parse_npm_outdated_json, parse_rustup_check,
};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("appcycle_test_{}_{}", tag, nanos));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn parse_brewfile_filters_invalid_and_dedups() {
    let raw = "\u{feff}
# comment
tap \"jiabinone/tap\"
tap(\"jiabinone/tap\")
tap \"--bad-flag\"
brew\t\"ripgrep\"
brew 'fd', args: [\"HEAD\"]
cask(\"appcycle\")
cask \"../escape\"
mas \"Xcode\", id: 497799835
";
    let parsed = parse_brewfile(raw);
    assert_eq!(parsed.len(), 5);
    assert_eq!(parsed[0].kind, BrewfileEntryKind::Tap);
    assert_eq!(parsed[0].name, "jiabinone/tap");
    assert_eq!(parsed[1].kind, BrewfileEntryKind::Formula);
    assert_eq!(parsed[1].name, "ripgrep");
    assert_eq!(parsed[2].name, "fd");
    assert_eq!(parsed[3].kind, BrewfileEntryKind::Cask);
    assert_eq!(parsed[3].name, "appcycle");
    assert_eq!(parsed[4].kind, BrewfileEntryKind::Mas);
    assert_eq!(parsed[4].mas_id, Some(497799835));
}

#[test]
fn parse_brew_autoremove_and_services_output() {
    let ar = "==> Would autoremove 2 unneeded formulae:\nlibnghttp2\nopenssl@3   pcre2\n";
    let pkgs = parse_autoremove_preview(ar);
    assert_eq!(pkgs, vec!["libnghttp2", "openssl@3", "pcre2"]);

    let svc = "\
Name          Status  User       File
redis         started jiabinfeng ~/Library/LaunchAgents/homebrew.mxcl.redis.plist
postgresql@16 none
";
    let services = parse_brew_services(svc);
    assert_eq!(services.len(), 2);
    assert_eq!(services[0].name, "redis");
    assert!(services[0].is_running());
    assert_eq!(services[1].name, "postgresql@16");
    assert!(!services[1].is_running());

    // Tap 校验与核心仓库保护
    assert!(crate::brew_manage::is_valid_tap_name("jiabinone/tap"));
    assert!(!crate::brew_manage::is_valid_tap_name("ripgrep"));
    assert!(!crate::brew_manage::is_valid_tap_name("a/b/c"));
    assert!(!crate::brew_manage::is_valid_tap_name("--force/tap"));
    assert!(crate::brew_manage::is_protected_core_tap("homebrew/core"));
    assert!(crate::brew_manage::is_protected_core_tap("Homebrew/Cask"));
    assert!(crate::brew_manage::is_protected_core_tap("homebrew/bundle"));
    assert!(crate::brew_manage::is_protected_core_tap(
        "homebrew/command-not-found"
    ));
    assert!(crate::brew_manage::untap_brew_repo("homebrew/core").is_err());
    assert!(crate::brew_manage::untap_brew_repo("--evil").is_err());
}

#[test]
fn console_log_ring_buffer_strips_ansi() {
    clear_console_logs();
    append_console_log("Brew", "\x1b[32m==> Upgrading foo\x1b[0m", false);
    let logs = snapshot_console_logs();
    assert!(!logs.is_empty());
    assert!(logs.iter().any(|l| l.line == "==> Upgrading foo"));
    assert!(format_console_logs_plain().contains("==> Upgrading foo"));
}

#[test]
fn project_purge_scans_and_guards_boundaries() {
    let root = unique_temp_dir("purge");
    let rust_proj = root.join("demo-rust");
    let target = rust_proj.join("target");
    let _ = fs::create_dir_all(&target);
    let _ = fs::write(rust_proj.join("Cargo.toml"), "[package]\nname=\"demo\"\n");
    // 写 1.2 MB 保证超过最小阈值
    let blob = vec![b'a'; 1_250_000];
    let _ = fs::write(target.join("artifact.bin"), &blob);

    // 伪造一个没有 Cargo.toml 的普通 target 目录不应被误识别
    let plain_dir = root.join("notes").join("target");
    let _ = fs::create_dir_all(&plain_dir);
    let _ = fs::write(plain_dir.join("big.bin"), &blob);

    let roots = vec![root.to_string_lossy().to_string()];
    let items = scan_project_artifacts(&roots, 0);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, PurgeArtifactKind::RustTarget);
    assert_eq!(items[0].project_name, "demo-rust");

    let groups = group_purge_artifacts(&items);
    assert_eq!(groups.len(), 1);
    assert!(is_safe_purge_target(&items[0].artifact_path, &roots));
    assert!(!is_safe_purge_target("/System/Library", &roots));
    assert!(!is_safe_purge_target(&rust_proj.to_string_lossy(), &roots));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn special_cleanup_kinds_never_auto_clean() {
    let item = CleanupItem {
        id: 1,
        name: "Ollama 本地大模型权重".into(),
        path: "~/.ollama/models/blobs".into(),
        kind: CleanupKind::AiModel,
        size_bytes: 5_000_000_000,
        age_label: "今天".into(),
        selected: false,
    };
    assert!(is_safe_cleanup_path(&item.path));
    assert!(!is_safe_for_auto_clean(&item, &[]));
    assert!(cleanup_group_label(&item).contains("AI"));
}

#[test]
fn security_profile_parsers_and_btm_zombie_detection() {
    let mut prof = AppSecurityProfile::default();
    parse_codesign_dvv(
        "Authority=Developer ID Application: Example Inc (TEAM123456)\nTeamIdentifier=TEAM123456\nCodeDirectory v=20500 size=100 flags=0x10000(runtime)\n",
        &mut prof,
    );
    assert_eq!(prof.team_id, "TEAM123456");
    assert!(prof.hardened_runtime);

    parse_entitlements_xml(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>com.apple.security.app-sandbox</key><true/>
  <key>com.apple.security.device.camera</key><true/>
  <key>com.apple.security.device.audio-input</key><false/>
</dict></plist>"#,
        &mut prof,
    );
    assert!(prof.sandboxed);
    assert!(prof.sensitive_entitlements.contains(&"摄像头".to_string()));
    assert!(!prof.sensitive_entitlements.contains(&"麦克风".to_string()));

    parse_spctl_output("source=Notarized Developer ID", true, &mut prof);
    assert!(prof.notarized_ok);
    assert!(prof.notarized_status.contains("公证"));

    let btm_raw = "\
#1:
    Name: GhostHelper
    Developer Name: OldVendor
    Team Identifier: ABCD123456
    Type: daemon (0x10)
    Disposition: [enabled, allowed, visible, notified] (11)
    URL: file:///Library/LaunchDaemons/com.ghost.nonexistent.12345.plist
";
    let active_daemon = crate::models::StartupItem {
        id: 1,
        name: "GhostHelper".into(),
        publisher: "OldVendor".into(),
        path: "~/Library/LaunchAgents/com.ghost.nonexistent.12345.plist".into(),
        scope: crate::models::StartupScope::UserAgent,
        enabled: true,
        protected: false,
        description: "agent".into(),
        program_path: None,
        missing_binary: false,
        running_pid: None,
    };
    let btm = parse_btm_dump(btm_raw, &[], &[active_daemon]);
    assert_eq!(btm.len(), 1);
    assert!(btm[0].is_zombie);
    assert!(btm[0].is_enabled);
    // 不同父目录同名 plist 绝不能跨作用域误绑为 launchd 可直管
    assert_eq!(btm[0].linked_startup_path, None);

    // 验证 URL: (null) 清洗中文化，以及 Bundle ID 前缀自动归入同一宿主应用（如 Surge helper -> Surge）
    let surge_app = crate::models::AppEntry {
        id: 10,
        name: "Surge".into(),
        icon_text: "SU".into(),
        icon_color: 0,
        icon_png_path: None,
        bundle_id: "com.nssurge.surge-mac".into(),
        version: "5.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: crate::models::AppSource::Manual,
        arch: crate::models::Arch::Universal,
        signed_by: "Surge Networks Inc.".into(),
        path: "/Applications/Surge.app".into(),
        binary_size_bytes: 1,
        last_opened_days: 0,
        last_opened_label: "今天".into(),
        running: true,
        protected: false,
        web_app_url: None,
        residuals: Vec::new(),
    };
    let surge_btm_raw = "\
#1:
    Name: com.nssurge.surge-mac.helper
    Developer Name: Surge Networks Inc.
    Type: daemon (0x10)
    Disposition: [enabled, allowed] (11)
    URL: file:///Library/LaunchDaemons/com.nssurge.surge-mac.helper.plist
#2:
    Name: Surge - background tasks
    Developer Name: Surge Networks Inc.
    Type: background tasks (0x2000)
    Disposition: [enabled, allowed] (11)
    URL: (null)
";
    let surge_btm = parse_btm_dump(surge_btm_raw, &[surge_app], &[]);
    assert_eq!(surge_btm.len(), 2);
    assert_eq!(surge_btm[0].host_app.as_deref(), Some("Surge"));
    assert_eq!(surge_btm[1].host_app.as_deref(), Some("Surge"));
    let bg_item = surge_btm
        .iter()
        .find(|e| e.name.contains("background tasks"))
        .expect("bg item");
    assert_eq!(bg_item.url_path, "");
    assert_eq!(bg_item.item_type_label(), "系统后台活动总许可");
    assert!(is_valid_bundle_id("com.appcycle.desktop"));
    assert!(!is_valid_bundle_id("--evil"));
}

#[test]
fn space_lens_scans_and_blocks_protected_delete() {
    let root = unique_temp_dir("space");
    let sub = root.join("bigdir");
    let _ = fs::create_dir_all(&sub);
    let _ = fs::write(sub.join("data.bin"), vec![1u8; 65_536]);

    let snap = scan_space_directory(&root.to_string_lossy()).expect("scan should succeed");
    assert_eq!(snap.entries.len(), 1);
    assert_eq!(snap.entries[0].name, "bigdir");
    assert!(snap.total_bytes >= 4096);
    assert!(!space_breadcrumbs(&root.to_string_lossy()).is_empty());
    assert!(delete_space_entry("/System", true).is_err());
    if let Some(home) = crate::fs_utils::home_dir() {
        assert_eq!(crate::fs_utils::expand_home("~"), home);
        assert!(is_space_protected_path(&home.join(".ssh")));
        assert!(is_space_protected_path(&home.join("Library/Keychains")));
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn extensions_parsers_and_host_counting() {
    let sysext = "\
1 extension(s)
--- com.apple.system_extension.network_extension
enabled\tactive\tteamID\tbundleID (version)\tname\t[state]
*\t*\t9Z87654321\tcom.vendor.vpn.sysext (2.1/21)\tVendorVPN\t[activated enabled]
";
    let s_list = parse_system_extensions(sysext);
    assert_eq!(s_list.len(), 1);
    assert_eq!(s_list[0].identifier, "com.vendor.vpn.sysext");
    assert_eq!(s_list[0].version, "2.1/21");

    let plug = "\
+    com.vendor.app.finder(1.0)\t/Applications/Vendor.app/Contents/PlugIns/FinderSync.appex
+    com.apple.share.AirDrop(1.0)\t/System/Library/PrivateFrameworks/AirDrop.appex
";
    let p_list = parse_pluginkit_output(plug);
    assert_eq!(p_list.len(), 1);
    assert_eq!(p_list[0].state, "已启用");

    let exts = vec![ExtensionItem {
        id: 1,
        kind: ExtensionKind::SystemExtension,
        name: "Ext".into(),
        identifier: "com.vendor.app.netext".into(),
        version: "1.0".into(),
        state: "activated".into(),
        host_app: Some("Vendor".into()),
        host_bundle_id: Some("com.vendor.app".into()),
        path: None,
        icon_png_path: None,
        orphan_residual: false,
    }];
    assert_eq!(count_extensions_for_app(&exts, "com.vendor.app"), 1);

    // 当 apps 尚未扫描（为空）时绝不误标；传入非空 apps 后才标记无宿主插件，且不误标输入法
    let mut ext_list = vec![
        ExtensionItem {
            id: 1,
            kind: ExtensionKind::QuickLookOrSpotlight,
            name: "SogouSkinFileQuickLook".into(),
            identifier: "com.sogou.SogouSkinFileQuickLook".into(),
            version: "1".into(),
            state: "系统级 QuickLook".into(),
            host_app: None,
            host_bundle_id: None,
            path: Some("/Library/QuickLook/SogouSkinFileQuickLook.qlgenerator".into()),
            icon_png_path: None,
            orphan_residual: false,
        },
        ExtensionItem {
            id: 2,
            kind: ExtensionKind::InputMethod,
            name: "DoubaoIme".into(),
            identifier: "com.bytedance.inputmethod.doubaoime".into(),
            version: "1.1.3".into(),
            state: "系统级输入法".into(),
            host_app: None,
            host_bundle_id: None,
            path: Some("/Library/Input Methods/DoubaoIme.app".into()),
            icon_png_path: None,
            orphan_residual: false,
        },
        ExtensionItem {
            id: 3,
            kind: ExtensionKind::QuickLookOrSpotlight,
            name: "GithubStandaloneQL".into(),
            identifier: "com.github.other.quicklook".into(),
            version: "1".into(),
            state: "系统级 QuickLook".into(),
            host_app: None,
            host_bundle_id: None,
            path: Some("/Library/QuickLook/GithubStandaloneQL.qlgenerator".into()),
            icon_png_path: None,
            orphan_residual: false,
        },
    ];
    mark_orphan_extensions(&mut ext_list, &[]);
    assert!(!ext_list[0].orphan_residual);

    let dummy_app = crate::models::AppEntry {
        id: 1,
        name: "DummyGithubApp".into(),
        icon_text: "DG".into(),
        icon_color: 0,
        icon_png_path: None,
        bundle_id: "com.github.someone.app".into(),
        version: "1.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: crate::models::AppSource::Manual,
        arch: crate::models::Arch::Universal,
        signed_by: "Dev".into(),
        path: "/Applications/DummyGithubApp.app".into(),
        binary_size_bytes: 1,
        last_opened_days: 1,
        last_opened_label: "今天".into(),
        running: false,
        protected: false,
        web_app_url: None,
        residuals: Vec::new(),
    };
    mark_orphan_extensions(&mut ext_list, &[dummy_app]);
    assert!(ext_list[0].orphan_residual);
    assert!(!ext_list[1].orphan_residual);
    assert!(ext_list[2].orphan_residual);
    assert!(ext_list[0].is_removable());
    assert!(ext_list[1].is_removable());
    assert!(!is_removable_standalone_extension_path(
        std::path::Path::new("/Applications/Safari.app")
    ));
    assert!(!is_removable_standalone_extension_path(
        std::path::Path::new("/Library/QuickLook/com.apple.test.qlgenerator")
    ));
    assert!(!is_removable_standalone_extension_path(
        std::path::Path::new("/Library/QuickLook/../etc/hosts")
    ));
    assert!(
        crate::extensions::remove_standalone_extension("/Applications/Safari.app", true).is_err()
    );

    // 浏览器扩展图标提取与状态中文化
    assert_eq!(
        exts[0].state_display(),
        ("已激活".into(), ExtensionStateTone::Active)
    );
    let root = std::env::temp_dir().join(format!("appcycle_ext_icon_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let ver_dir = root.join("1.0.0");
    let icons_dir = ver_dir.join("icons");
    std::fs::create_dir_all(&icons_dir).expect("mkdir icons");
    let p128 = icons_dir.join("128.png");
    let outside = root.join("outside.png");
    std::fs::write(&p128, b"png128").expect("write 128");
    std::fs::write(&outside, b"outside").expect("write outside");
    let link_escape = icons_dir.join("escape.png");
    std::os::unix::fs::symlink(&outside, &link_escape).expect("symlink");
    let manifest = serde_json::json!({
        "icons": {
            "256": "../outside.png",
            "192": "icons/escape.png",
            "512": "icons/logo.svg",
            "128": "/icons/128.png"
        }
    });
    assert_eq!(
        resolve_browser_extension_icon(&ver_dir, &manifest),
        std::fs::canonicalize(&p128).ok()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn toolchain_parsers_and_validation() {
    let rustup = "stable-aarch64-apple-darwin - Update available : 1.85.0 (abc) -> 1.86.0 (def)\n";
    let r = parse_rustup_check(rustup);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].1, "1.85.0");
    assert_eq!(r[0].2, "1.86.0");

    let npm = r#"{"typescript":{"current":"5.7.2","wanted":"5.8.0","latest":"5.8.2"}}"#;
    let n = parse_npm_outdated_json(npm);
    assert_eq!(
        n,
        vec![("typescript".into(), "5.7.2".into(), "5.8.2".into())]
    );

    let cargo = "Package     Installed  Latest  Needs update\nripgrep     v14.1.0    v14.1.1 Yes\nfd-find     v10.2.0    v10.2.0 No\n";
    let c = parse_cargo_install_update(cargo);
    assert_eq!(
        c,
        vec![("ripgrep".into(), "14.1.0".into(), "14.1.1".into())]
    );

    assert!(is_valid_toolchain_pkg("@types/node"));
    assert!(is_valid_npm_pkg("@types/node"));
    assert!(!is_valid_npm_pkg("https://evil.example/pkg.tgz"));
    assert!(!is_valid_npm_pkg("file:///tmp/evil"));
    assert!(!is_valid_npm_pkg("foo@1.0@2.0"));
    assert!(is_valid_rustup_channel("stable-aarch64-apple-darwin"));
    assert!(!is_valid_rustup_channel("stable/../../evil"));
    assert!(is_valid_cargo_crate("fd-find"));
    assert!(!is_valid_cargo_crate("foo:bar"));
    assert!(!is_valid_toolchain_pkg("--global"));
}

#[test]
fn default_apps_slot_scan_and_guard() {
    let slots = scan_default_app_slots(&[]);
    assert!(slots.len() >= 8);
    assert!(set_default_app_for_slot("https", true, "--invalid").is_err());
    assert!(set_default_app_for_slot("unknown.uti", false, "com.apple.Safari").is_err());
}

#[test]
fn startup_batch_remove_blocks_apple_and_non_whitelist() {
    let items = vec![
        (
            "/Library/LaunchDaemons/com.apple.test.plist".into(),
            "com.apple.test".into(),
        ),
        ("/tmp/evil.plist".into(), "com.evil.demo".into()),
    ];
    let (removed, errors) =
        crate::startup::remove_startup_items_batch(&items, true).expect("batch should not crash");
    assert_eq!(removed, 0);
    assert_eq!(errors.len(), 2);
}

#[test]
fn admin_session_validates_daemon_path_and_label_strictly() {
    use crate::admin_session::validate_daemon_request;
    use std::path::Path;

    assert!(
        validate_daemon_request(
            Path::new("/Library/LaunchDaemons/com.vendor.helper.plist"),
            "com.vendor.helper"
        )
        .is_ok()
    );
    assert!(
        validate_daemon_request(
            Path::new("/Library/LaunchDaemons/com.apple.core.plist"),
            "com.apple.core"
        )
        .is_err()
    );
    assert!(
        validate_daemon_request(
            Path::new("/Library/LaunchDaemons/sub/foo.plist"),
            "com.vendor.foo"
        )
        .is_err()
    );
    assert!(
        validate_daemon_request(
            Path::new("/Library/LaunchDaemons/../etc/passwd.plist"),
            "com.vendor.foo"
        )
        .is_err()
    );
    assert!(
        validate_daemon_request(
            Path::new("/Library/LaunchDaemons/com.vendor.foo.plist"),
            "bad label; rm -rf /"
        )
        .is_err()
    );
}

#[test]
fn security_hardening_regression_guards() {
    // 1. console_log 过滤 OSC 序列与控制字符
    clear_console_logs();
    append_console_log(
        "Test",
        "\x1b]0;EvilTitle\x07\x1b[31mhello\x08world\x1b[0m",
        false,
    );
    let logs = snapshot_console_logs();
    assert!(logs.iter().any(|l| l.line == "helloworld"));

    // 2. migration 拒读软链 Brewfile，且注释字段清洗换行防注入
    let tmp = unique_temp_dir("sec_mig");
    let real_bf = tmp.join("real.Brewfile");
    let sym_bf = tmp.join("sym.Brewfile");
    let _ = fs::write(&real_bf, "brew \"ripgrep\"\n");
    let _ = std::os::unix::fs::symlink(&real_bf, &sym_bf);
    assert!(crate::migration::read_brewfile_from_path(&sym_bf).is_err());

    let evil_app = crate::models::AppEntry {
        id: 1,
        name: "Bad\ntap \"attacker/evil\"".into(),
        icon_text: "BA".into(),
        icon_color: 0,
        icon_png_path: None,
        bundle_id: "com.evil\ncask \"pwn\"".into(),
        version: "1.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: crate::models::AppSource::Manual,
        arch: crate::models::Arch::Universal,
        signed_by: "Dev".into(),
        path: "/Applications/Bad.app".into(),
        binary_size_bytes: 1,
        last_opened_days: 0,
        last_opened_label: "今天".into(),
        running: false,
        protected: false,
        web_app_url: None,
        residuals: Vec::new(),
    };
    let preview = crate::migration::build_migration_preview(std::slice::from_ref(&evil_app));
    assert!(
        !preview
            .brewfile_text
            .lines()
            .any(|l| l.starts_with("tap \"attacker/evil\""))
    );
    assert!(
        !preview
            .brewfile_text
            .lines()
            .any(|l| l.starts_with("cask \"pwn\""))
    );

    // 2b. migration 支持导入 AppCycle 导出的 appcycle-apps.json（纯确定性比对 + 控制字符清洗 + 条数上限）
    let mut brew_app = evil_app.clone();
    brew_app.name = "Warp".into();
    brew_app.bundle_id = "dev.warp.Warp-Stable".into();
    brew_app.source = crate::models::AppSource::Homebrew;
    let mut manual_app = evil_app;
    manual_app.name = "\x1b[31mMissingTool\x07\nInject".into();
    manual_app.bundle_id = "com.example.missing".into();
    manual_app.source = crate::models::AppSource::Manual;
    let json = crate::homebrew::export_apps_json(&[brew_app.clone(), manual_app]).expect("json");
    let empty_casks = std::collections::HashSet::new();
    let entries = crate::migration::parse_apps_json_entries_with_casks(
        &json,
        std::slice::from_ref(&brew_app),
        &empty_casks,
    )
    .expect("parsed");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "MissingTool Inject");
    assert!(!entries[0].installed);
    assert!(!entries[0].is_auto_installable());
    assert_eq!(entries[1].name, "warp");
    assert!(entries[1].installed);
    assert!(entries[1].is_auto_installable());

    // Brewfile mas 控制字符清洗与条数封顶
    let mas_dirty = parse_brewfile("mas \"\\x1b[31mXcode\x07\", id: 497799835\n");
    assert_eq!(mas_dirty.len(), 1);
    assert!(!mas_dirty[0].name.contains('\x07'));
    let huge_bf: String = (0..2200).map(|i| format!("brew \"pkg-{}\"\n", i)).collect();
    assert_eq!(
        parse_brewfile(&huge_bf).len(),
        crate::migration::MAX_MIGRATION_ENTRIES
    );

    // 3. project_purge 复验父项目标记：无 Cargo.toml 的裸 target 必须被拒绝
    let fake_target = tmp.join("plain").join("target");
    let _ = fs::create_dir_all(&fake_target);
    let roots = vec![tmp.to_string_lossy().to_string()];
    assert!(!is_safe_purge_target(
        &fake_target.to_string_lossy(),
        &roots
    ));

    // 4. space_lens 保护主流浏览器配置目录，并允许文件名含双点号（非 ParentDir）
    if let Some(home) = crate::fs_utils::home_dir() {
        assert!(is_space_protected_path(&home.join("Library/Safari")));
        assert!(is_space_protected_path(
            &home.join("Library/Application Support/Google/Chrome")
        ));
    }
    let dotted = tmp.join("notes..v1.txt");
    let _ = fs::write(&dotted, b"ok");
    assert!(delete_space_entry(&dotted.to_string_lossy(), false).is_ok());

    let _ = fs::remove_dir_all(&tmp);
}
