use std::path::Path;

use super::*;

fn sample_cleanup(name: &str, path: &str, kind: CleanupKind) -> CleanupItem {
    CleanupItem {
        id: 1,
        name: name.into(),
        path: path.into(),
        kind,
        size_bytes: 100 * 1024 * 1024,
        age_label: "今天".into(),
        selected: false,
    }
}

#[test]
fn test_cleanup_group_label_go() {
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "Go 编译缓存",
            "~/Library/Caches/go-build",
            CleanupKind::Cache
        )),
        "Go 工具链缓存"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "gopls",
            "~/Library/Caches/gopls",
            CleanupKind::Cache
        )),
        "Go 工具链缓存"
    );
}

#[test]
fn test_cleanup_group_label_rust() {
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "Cargo",
            "~/.cargo/registry/cache",
            CleanupKind::Cache
        )),
        "Rust 工具链缓存"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "Rustup",
            "~/.rustup/downloads",
            CleanupKind::Cache
        )),
        "Rust 工具链缓存"
    );
}

#[test]
fn test_cleanup_group_label_node() {
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "npm",
            "~/.npm/_cacache",
            CleanupKind::Cache
        )),
        "Node 前端缓存"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "pnpm",
            "~/Library/pnpm/store",
            CleanupKind::Cache
        )),
        "Node 前端缓存"
    );
}

#[test]
fn test_cleanup_group_label_python() {
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup("uv", "~/.cache/uv", CleanupKind::Cache)),
        "Python / 数据科学"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "pip",
            "~/Library/Caches/pip",
            CleanupKind::Cache
        )),
        "Python / 数据科学"
    );
}

#[test]
fn test_cleanup_group_label_java_mobile() {
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "Gradle",
            "~/.gradle/caches",
            CleanupKind::Cache
        )),
        "Java / 移动端缓存"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup("Pub", "~/.pub-cache", CleanupKind::Cache)),
        "Java / 移动端缓存"
    );
}

#[test]
fn test_cleanup_group_label_xcode_and_system() {
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "Homebrew",
            "~/Library/Caches/Homebrew",
            CleanupKind::Cache
        )),
        "Xcode / 系统 / Homebrew"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "DerivedData",
            "~/Library/Developer/Xcode/DerivedData",
            CleanupKind::Cache
        )),
        "Xcode / 系统 / Homebrew"
    );
}

#[test]
fn test_cleanup_group_label_other_kinds() {
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "Google",
            "~/Library/Caches/Google",
            CleanupKind::Cache
        )),
        "浏览器与应用缓存"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "Orphan",
            "~/Library/Caches/com.old",
            CleanupKind::Orphan
        )),
        "孤儿残留"
    );
    assert_eq!(
        cleanup::cleanup_group_label(&sample_cleanup(
            "App.dmg",
            "~/Downloads/App.dmg",
            CleanupKind::Installer
        )),
        "安装包"
    );
}

#[test]
fn test_is_messaging_cache_detection() {
    assert!(cleanup::is_messaging_cache(
        "~/Library/Caches/com.tencent.xinWeChat",
        "WeChat"
    ));
    assert!(cleanup::is_messaging_cache(
        "~/Library/Caches/ru.keepcoder.Telegram",
        "Telegram"
    ));
    assert!(cleanup::is_messaging_cache(
        "~/Library/Caches/com.alibaba.DingTalkMac",
        "DingTalk"
    ));
    assert!(!cleanup::is_messaging_cache(
        "~/Library/Caches/go-build",
        "Go 编译缓存"
    ));
}

#[test]
fn test_is_safe_cleanup_path_valid_cases() {
    assert!(cleanup::is_safe_cleanup_path("~/Library/Caches/go-build"));
    assert!(cleanup::is_safe_cleanup_path("~/.cargo/registry/cache"));
    assert!(cleanup::is_safe_cleanup_path("~/go/pkg/mod"));
    assert!(cleanup::is_safe_cleanup_path("~/Downloads/Installer.dmg"));
}

#[test]
fn test_is_safe_cleanup_path_blocks_traversal_and_system() {
    assert!(!cleanup::is_safe_cleanup_path(""));
    assert!(!cleanup::is_safe_cleanup_path(
        "~/Library/Caches/../../.ssh"
    ));
    assert!(!cleanup::is_safe_cleanup_path("/System/Library/Caches/foo"));
    assert!(!cleanup::is_safe_cleanup_path(
        "~/Library/Caches/com.apple.Safari"
    ));
    assert!(!cleanup::is_safe_cleanup_path(
        "~/Library/Caches/com.appcycle.desktop"
    ));
}

#[test]
fn test_is_safe_cleanup_path_rejects_relative() {
    assert!(!cleanup::is_safe_cleanup_path("Library/Caches/foo"));
    assert!(!cleanup::is_safe_cleanup_path("foo/bar"));
}

#[test]
fn test_matches_running_app_by_bundle_and_name() {
    let running = vec![
        ("Google Chrome".to_string(), "com.google.Chrome".to_string()),
        ("WeChat".to_string(), "com.tencent.xinWeChat".to_string()),
    ];
    let chrome_cache = sample_cleanup(
        "Chrome",
        "~/Library/Caches/com.google.Chrome",
        CleanupKind::Cache,
    );
    let go_cache = sample_cleanup("Go", "~/Library/Caches/go-build", CleanupKind::Cache);
    assert!(cleanup::matches_running_app(&chrome_cache, &running));
    assert!(!cleanup::matches_running_app(&go_cache, &running));
}

#[test]
fn test_matches_running_app_empty_list() {
    let go = sample_cleanup("Go", "~/Library/Caches/go-build", CleanupKind::Cache);
    assert!(!cleanup::matches_running_app(&go, &[]));
}

#[test]
fn test_matches_running_app_skips_installers_and_orphans() {
    let running = vec![("Cometixy".to_string(), "com.example.cometixy".to_string())];
    let dmg = sample_cleanup(
        "激活Cometixy.dmg",
        "~/Documents/AppPatchWork/Cometixy/src/激活Cometixy.dmg",
        CleanupKind::Installer,
    );
    let orphan = sample_cleanup(
        "Cometixy orphan",
        "~/Library/Caches/com.example.cometixy",
        CleanupKind::Orphan,
    );
    assert!(!cleanup::matches_running_app(&dmg, &running));
    assert!(!cleanup::matches_running_app(&orphan, &running));
}

#[test]
fn test_is_safe_for_auto_clean_rules() {
    let running = vec![("WeChat".into(), "com.tencent.xinWeChat".into())];
    let go = sample_cleanup("Go", "~/Library/Caches/go-build", CleanupKind::Cache);
    let orphan = sample_cleanup("Old", "~/Library/Caches/com.old", CleanupKind::Orphan);
    let installer = sample_cleanup("A.dmg", "~/Downloads/A.dmg", CleanupKind::Installer);
    let msg = sample_cleanup(
        "Telegram",
        "~/Library/Caches/ru.keepcoder.Telegram",
        CleanupKind::Cache,
    );
    let run = sample_cleanup(
        "WeChat",
        "~/Library/Caches/com.tencent.xinWeChat",
        CleanupKind::Cache,
    );
    assert!(cleanup::is_safe_for_auto_clean(&go, &running));
    assert!(!cleanup::is_safe_for_auto_clean(&orphan, &running));
    assert!(!cleanup::is_safe_for_auto_clean(&installer, &running));
    assert!(!cleanup::is_safe_for_auto_clean(&msg, &running));
    assert!(!cleanup::is_safe_for_auto_clean(&run, &running));
}

#[test]
fn test_settings_new_fields_backward_compatible() {
    let legacy = r#"{"dark_mode":false}"#;
    let parsed: AppSettings = serde_json::from_str(legacy).unwrap();
    assert!(!parsed.dark_mode);
    assert!(!parsed.auto_clean_enabled);
    assert_eq!(parsed.auto_clean_threshold_mb, 2048);
    assert_eq!(parsed.auto_clean_interval_hours, 168);
    assert_eq!(parsed.auto_check_updates_hours, 6);
    assert!(parsed.notify_on_new_updates);
    assert!(parsed.shortcuts_enabled);
    assert_eq!(parsed.shortcut_search, "f");
    assert_eq!(parsed.shortcut_rescan, "r");
    assert_eq!(parsed.shortcut_settings, ",");
}

#[test]
fn test_discover_nested_vendor_paths_ignores_regular_app() {
    let res = residuals::discover_nested_vendor_paths("Calculator", "com.apple.calculator");
    assert!(res.is_empty());
}

#[test]
fn test_cleanup_kind_labels() {
    assert_eq!(CleanupKind::Cache.label(), "应用缓存");
    assert_eq!(CleanupKind::Orphan.label(), "孤儿残留");
    assert_eq!(CleanupKind::Installer.label(), "下载安装包");
}

#[test]
fn test_startup_scope_variants() {
    assert_ne!(StartupScope::UserAgent, StartupScope::SystemDaemon);
    assert_eq!(StartupScope::LoginItem.label(), "登录项");
}

#[test]
fn test_history_entry_delta_label() {
    let e = HistoryEntry {
        kind: HistoryKind::Clean,
        title: "t".into(),
        detail: "d".into(),
        timestamp: "now".into(),
        delta_label: Some("-1 MB".into()),
    };
    assert_eq!(e.delta_label.as_deref(), Some("-1 MB"));
}

#[test]
fn test_cleanup_group_order_deterministic() {
    let c = sample_cleanup("C", "~/.cargo/registry/cache", CleanupKind::Cache);
    assert_eq!(cleanup::cleanup_group_label(&c), "Rust 工具链缓存");
    assert_eq!(cleanup::cleanup_group_label(&c), "Rust 工具链缓存");
}

#[test]
fn test_is_safe_cleanup_path_allows_library_logs() {
    assert!(cleanup::is_safe_cleanup_path("~/Library/Logs"));
    assert!(cleanup::is_safe_cleanup_path("~/Library/Logs/JetBrains"));
}

#[test]
fn test_is_safe_cleanup_path_documents_only_installers() {
    assert!(cleanup::is_safe_cleanup_path(
        "~/Documents/deepseek-harness/DSH-Pocket-1.0.5.dmg"
    ));
    assert!(cleanup::is_safe_cleanup_path("~/Desktop/App.pkg"));
    assert!(!cleanup::is_safe_cleanup_path("~/Documents/notes.txt"));
    assert!(!cleanup::is_safe_cleanup_path("~/Documents/work"));
    assert!(!cleanup::is_safe_cleanup_path("~/Desktop/photo.png"));
}

#[test]
fn test_should_skip_installer_dir_excludes_dev_fixtures() {
    assert!(cleanup::should_skip_installer_dir("node_modules"));
    assert!(cleanup::should_skip_installer_dir("testdata"));
    assert!(cleanup::should_skip_installer_dir("target"));
    assert!(cleanup::should_skip_installer_dir(".git"));
    assert!(!cleanup::should_skip_installer_dir("AppPatchWork"));
    assert!(!cleanup::should_skip_installer_dir("deepseek-harness"));
}

#[test]
fn test_parse_df_volume_space() {
    let sample = "\
Filesystem     1024-blocks      Used Available Capacity iused ifree %iused  Mounted on
/dev/disk3s5     482797652 241398826 241398826    50%  123456 999999   11%   /System/Volumes/Data
";
    let vs = fs_utils::parse_df_volume_space(sample).unwrap();
    assert_eq!(vs.total_bytes, 482_797_652 * 1024);
    assert_eq!(vs.available_bytes, 241_398_826 * 1024);
    assert!((vs.used_ratio() - 0.5).abs() < 0.01);
    assert!((vs.free_ratio() - 0.5).abs() < 0.01);
    assert!(fs_utils::parse_df_volume_space("header only").is_none());
}

#[test]
fn test_allocated_file_bytes_sparse_file() {
    let tmp = std::env::temp_dir().join("appcycle_sparse_test.img");
    {
        let f = std::fs::File::create(&tmp).unwrap();
        // 设置表观逻辑大小为 64 MB，但不写入任何物理块
        f.set_len(64 * 1024 * 1024).unwrap();
    }
    let meta = std::fs::metadata(&tmp).unwrap();
    let allocated = fs_utils::allocated_file_bytes(&meta);
    let _ = std::fs::remove_file(&tmp);
    assert_eq!(meta.len(), 64 * 1024 * 1024);
    // macOS APFS 对未写入任何块的纯稀疏文件可能报告 0 blocks（此时函数安全回退 meta.len()）
    // 或少量元数据块（<< 64 MB）；确保该函数不会 panic 且返回合理值
    assert!(allocated <= 64 * 1024 * 1024);
}

#[test]
fn test_startup_display_name_and_badges() {
    let make = |name: &str, prog: Option<&str>| StartupItem {
        id: 1,
        name: name.into(),
        publisher: "pub".into(),
        path: "~/Library/LaunchAgents/test.plist".into(),
        scope: StartupScope::UserAgent,
        enabled: true,
        protected: false,
        description: "d".into(),
        program_path: prog.map(str::to_string),
        missing_binary: false,
        running_pid: None,
    };
    let aria2 = make("homebrew.mxcl.aria2", Some("/opt/homebrew/bin/aria2c"));
    assert_eq!(aria2.display_name(), "aria2");
    assert_eq!(aria2.source_badge(), Some("Homebrew"));
    assert_eq!(aria2.icon_style().0, "HB");
    assert!(aria2.linked_app_bundle_path().is_none());

    let redis = make(
        "sh.brew.redis",
        Some("/opt/homebrew/opt/redis/bin/redis-server"),
    );
    assert_eq!(redis.display_name(), "redis");
    assert_eq!(redis.source_badge(), Some("Homebrew"));

    let jb = make("jetbrains.vmoptions", Some("sh"));
    assert_eq!(jb.display_name(), "JetBrains vmoptions");
    assert_eq!(jb.source_badge(), Some("JetBrains"));
    assert_eq!(jb.icon_style().0, "JB");

    // İ 转为小写时会多出组合字符，后缀必须来自原标签。
    let suffix = format!("{}-后台", "İ".repeat(24));
    for prefix in ["Homebrew.MXCL.", "SH.Brew."] {
        let raw = format!("{prefix}{suffix}");
        let service = make(&raw, None);
        assert_eq!(service.display_name(), suffix);
        assert_eq!(service.source_badge(), Some("Homebrew"));
        assert_eq!(service.icon_style().0, "HB");
        assert_eq!(service.name, raw);
    }
    let ide = make("JETBRAINS.İdea中文版", None);
    assert_eq!(ide.display_name(), "JetBrains İdea中文版");
    assert_eq!(ide.icon_style().0, "JB");
    for raw in ["sh.brew.", "jetbrains.", "homebrew.mxcl.", "应用.İ", ""] {
        assert_eq!(make(raw, None).display_name(), raw);
    }

    let app = make(
        "com.taobao.desktop",
        Some("/Applications/淘宝桌面版.app/Contents/MacOS/淘宝桌面版"),
    );
    assert_eq!(
        app.linked_app_bundle_path().as_deref(),
        Some("/Applications/淘宝桌面版.app")
    );
}

#[test]
fn test_parse_launchctl_list() {
    let sample = "\
PID\tStatus\tLabel
1234\t0\tsh.brew.redis
-\t0\thomebrew.mxcl.aria2
567\t-15\tcom.example.agent
";
    let map = startup::parse_launchctl_list(sample);
    assert_eq!(map.get("sh.brew.redis"), Some(&1234));
    assert_eq!(map.get("com.example.agent"), Some(&567));
    assert!(!map.contains_key("homebrew.mxcl.aria2"));
}

#[test]
fn test_binary_is_missing_checks_absolute_paths_only() {
    assert!(!startup::binary_is_missing("sh"));
    assert!(!startup::binary_is_missing(""));
    assert!(startup::binary_is_missing(
        "/nonexistent/path/to/appcycle_missing_bin_12345"
    ));
    assert!(!startup::binary_is_missing("/bin/sh"));
}

#[test]
fn test_escape_applescript_string_sanitizes_controls_and_quotes() {
    let raw = "hello \"world\" \\ line1\nline2\r\0!";
    assert_eq!(
        fs_utils::escape_applescript_string(raw),
        "hello \\\"world\\\" \\\\ line1line2!"
    );
}

#[test]
fn test_is_allowed_startup_plist_whitelist() {
    assert!(startup::is_allowed_startup_plist(Path::new(
        "/Library/LaunchDaemons/com.example.foo.plist"
    )));
    assert!(!startup::is_allowed_startup_plist(Path::new(
        "/Library/LaunchDaemons/../Preferences/evil.plist"
    )));
    assert!(!startup::is_allowed_startup_plist(Path::new(
        "/Library/LaunchDaemons/not_a_plist.txt"
    )));
    assert!(!startup::is_allowed_startup_plist(Path::new("/etc/passwd")));
    if let Some(home) = fs_utils::home_dir() {
        assert!(startup::is_allowed_startup_plist(
            &home.join("Library/LaunchAgents/homebrew.mxcl.aria2.plist")
        ));
    }
}

#[test]
fn test_is_protected_path_blocks_traversal_and_system_dirs() {
    assert!(trash::is_protected_path(Path::new("/")));
    assert!(trash::is_protected_path(Path::new(
        "/Applications/../System/Library/CoreServices/Finder.app"
    )));
    assert!(trash::is_protected_path(Path::new(
        "/Library/Apple/System/Library/Extensions"
    )));
    assert!(trash::is_protected_path(Path::new(
        "/private/var/db/receipts"
    )));
    assert!(!trash::is_protected_path(Path::new(
        "/Applications/Example.app"
    )));
}

#[test]
fn test_safari_web_app_grouping_and_labels() {
    let app = AppEntry {
        id: 1,
        name: "YT Music".into(),
        icon_text: "YM".into(),
        icon_color: 0xef4444,
        icon_png_path: None,
        bundle_id: "com.apple.Safari.WebApp.70023B91-0FCE-48AC-A7C2-7D69CC67F7F9".into(),
        version: "1.0".into(),
        build_version: Some("1".into()),
        new_version: None,
        sparkle_feed: None,
        source: AppSource::Manual,
        arch: Arch::Unknown,
        signed_by: "本地安装应用".into(),
        path: "/Users/test/Applications/YT Music.app".into(),
        binary_size_bytes: 232 * 1024,
        last_opened_days: 5,
        last_opened_label: "5 天前".into(),
        running: false,
        protected: false,
        web_app_url: Some("https://music.youtube.com/?source=pwa".into()),
        residuals: Vec::new(),
    };
    assert!(app.is_safari_web_app());
    assert_eq!(app.suite_key(), "safari-webapp");
    assert_eq!(
        suite_display_name(&[&app], "safari-webapp"),
        "Safari 网页应用"
    );
    assert_eq!(app.source_label(), "Safari 网页应用");
    assert_eq!(app.arch_short_label(), "Web 容器");
    assert_eq!(app.arch_label(), "WebKit 网页应用容器");
}

#[test]
fn test_is_valid_cask_token() {
    assert!(brew_api::is_valid_cask_token("visual-studio-code"));
    assert!(brew_api::is_valid_cask_token("raycast"));
    assert!(brew_api::is_valid_cask_token("emacs@nightly"));
    assert!(!brew_api::is_valid_cask_token(""));
    assert!(!brew_api::is_valid_cask_token("-rf"));
    assert!(!brew_api::is_valid_cask_token("bad token"));
    assert!(!brew_api::is_valid_cask_token("bad;rm"));
}

#[test]
fn test_parse_and_search_casks_scores_and_filters_disabled() {
    let sample = r#"[
        {
            "token": "raycast",
            "name": ["Raycast"],
            "desc": "Control your tools with a few keystrokes",
            "homepage": "https://raycast.com",
            "version": "1.90.0",
            "sha256": "no_check",
            "deprecated": false,
            "disabled": false,
            "artifacts": [{"uninstall": [{"quit": "com.raycast.macos"}]}]
        },
        {
            "token": "old-app",
            "name": ["Old App"],
            "desc": "Raycast alternative",
            "version": "1.0.0",
            "disabled": true,
            "artifacts": []
        },
        {
            "token": "keka",
            "name": ["Keka"],
            "desc": "File archiver",
            "version": "1.4.0",
            "disabled": false,
            "artifacts": []
        }
    ]"#;
    let mut bids = std::collections::HashSet::new();
    bids.insert("com.raycast.macos".to_string());
    let names = std::collections::HashSet::new();

    let hits = brew_api::parse_and_search_casks(sample, "ray", &bids, &names, 10);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].token, "raycast");
    assert!(hits[0].installed);
    assert!(hits[0].sha256.is_none());

    let featured = brew_api::parse_and_search_casks(sample, "", &bids, &names, 10);
    assert_eq!(featured.len(), 2);
    assert_eq!(featured[0].token, "raycast");
    assert_eq!(featured[1].token, "keka");
}

#[test]
fn test_discover_github_and_asset_picker() {
    let gh_json = r#"{
        "items": [{
            "full_name": "Jiabinone/AppCycle",
            "description": "macOS app manager",
            "stargazers_count": 128,
            "language": "Rust",
            "html_url": "https://github.com/Jiabinone/AppCycle"
        }]
    }"#;
    let items = discover::parse_github_search_json(gh_json);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].stars, Some(128));
    assert_eq!(items[0].badge.as_deref(), Some("Rust"));

    let rel_json = r#"{
        "tag_name": "v1.2.3",
        "assets": [
            {"name": "app-linux-x64.zip", "browser_download_url": "https://x/linux.zip"},
            {"name": "app-intel.dmg", "browser_download_url": "https://x/intel.dmg"},
            {"name": "app-arm64.dmg", "browser_download_url": "https://x/arm64.dmg"}
        ]
    }"#;
    let (tag, url) = discover::pick_best_macos_asset(rel_json).expect("native installer");
    assert_eq!(tag, "v1.2.3");
    let expected = if cfg!(target_arch = "aarch64") {
        "https://x/arm64.dmg"
    } else {
        "https://x/intel.dmg"
    };
    assert_eq!(url, expected);
}

#[test]
fn test_discover_custom_sources_and_formulae() {
    let custom_json = r#"[
        {"name": "MyTool", "desc": "Internal CLI", "version": "2.0", "url": "https://example.com", "cask": "mytool"}
    ]"#;
    let hits = discover::parse_custom_sources_json(custom_json, "internal");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].badge.as_deref(), Some("cask: mytool"));

    let formula_json = r#"[
        {"name": "ripgrep", "desc": "Search tool", "versions": {"stable": "14.1.0"}, "disabled": false},
        {"name": "dead", "desc": "Search tool", "versions": {"stable": "1.0.0"}, "disabled": true}
    ]"#;
    let f_hits = discover::parse_and_search_formulae(formula_json, "search", 10);
    assert_eq!(f_hits.len(), 1);
    assert_eq!(f_hits[0].name, "ripgrep");
}

#[test]
fn test_is_complete_json_array_rejects_truncated() {
    let valid = format!("[{}]", "a".repeat(1200));
    let truncated = format!("[{}", "a".repeat(1200));
    assert!(brew_api::is_complete_json_array(&valid));
    assert!(!brew_api::is_complete_json_array(&truncated));
    assert!(!brew_api::is_complete_json_array("[]"));
}

#[test]
fn test_default_custom_source_entries_contains_appcycle() {
    let entries = discover::default_custom_source_entries();
    assert!(entries.iter().any(|e| {
        e.name == "AppCycle" && e.url.as_deref() == Some("https://github.com/Jiabinone/AppCycle")
    }));
}

#[test]
fn test_custom_source_validate_and_merge() {
    let bad_url = discover::CustomSourceEntry {
        name: "Bad".into(),
        desc: String::new(),
        version: String::new(),
        url: Some("ftp://invalid".into()),
        cask: None,
    };
    assert!(discover::validate_custom_source_entry(&bad_url).is_err());

    let bad_cask = discover::CustomSourceEntry {
        name: "BadCask".into(),
        desc: String::new(),
        version: String::new(),
        url: None,
        cask: Some("foo;rm -rf /".into()),
    };
    assert!(discover::validate_custom_source_entry(&bad_cask).is_err());

    let existing = discover::default_custom_source_entries();
    let incoming = r#"[
        {"name": "AppCycle", "desc": "Updated", "version": "0.2.0", "url": "https://github.com/Jiabinone/AppCycle", "cask": null},
        {"name": "Raycast", "desc": "Launcher", "version": "latest", "url": "https://raycast.com", "cask": "raycast"}
    ]"#;
    let (merged, count) = discover::merge_custom_sources_json(&existing, incoming).unwrap();
    assert_eq!(count, 2);
    assert_eq!(merged.len(), 3);
    assert_eq!(merged[0].version, "0.2.0");
}

#[test]
fn test_count_by_source_counts_each_variant() {
    let mk = |source: discover::DiscoverSource| discover::DiscoverItem {
        id: "x".into(),
        source,
        name: "X".into(),
        desc: String::new(),
        version: "1".into(),
        badge: None,
        stars: None,
        homepage: None,
        download_url: None,
        installed: false,
    };
    let items = vec![
        mk(discover::DiscoverSource::Cask),
        mk(discover::DiscoverSource::Cask),
        mk(discover::DiscoverSource::Formula),
        mk(discover::DiscoverSource::GitHub),
        mk(discover::DiscoverSource::Custom),
    ];
    assert_eq!(discover::count_by_source(&items), (2, 1, 1, 1));
}

#[test]
fn test_find_installer_pkg_in_dmg_root() {
    let dir = std::env::temp_dir().join(format!(
        "appcycle-test-pkg-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let pkg = dir.join("AdGuard.pkg");
    std::fs::write(&pkg, b"dummy").unwrap();
    let found = crate::sparkle::find_installer_pkg(&dir, 2);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(found.as_deref(), Some(pkg.as_path()));
}

#[test]
fn test_discover_hot_keywords_mixes_history_and_trending() {
    let raw = r#"{"items":[
        {"cask":"codex"},
        {"cask":"claude-code@latest"},
        {"cask":"tap/owner/app"},
        {"cask":"visual-studio-code"},
        {"cask":"google-chrome"},
        {"cask":"chatgpt"}
    ]}"#;
    let trending = crate::discover_hot::parse_trending_casks_json(raw, 10);
    assert_eq!(
        trending,
        vec!["codex", "visual-studio-code", "google-chrome", "chatgpt"]
    );
    let history = vec!["zed".into(), "codex".into()];
    let mixed = crate::discover_hot::build_hot_keywords(&history, &trending, 5);
    assert_eq!(
        mixed,
        vec![
            "zed",
            "codex",
            "visual-studio-code",
            "google-chrome",
            "chatgpt"
        ]
    );
}

#[test]
fn test_parse_itunes_lookup_json() {
    let raw = r#"{"resultCount":1,"results":[
        {"kind":"software","bundleId":"com.tencent.xinWeChat","trackId":1,"version":"9.9.9"},
        {"kind":"mac-software","bundleId":"com.tencent.xinWeChat","trackId":836500024,"version":"4.2.1","releaseNotes":"Bug fixes\nMore details"}
    ]}"#;
    let parsed = crate::appstore::parse_itunes_lookup_json(raw, "com.tencent.xinWeChat");
    assert_eq!(
        parsed,
        Some((
            "4.2.1".to_string(),
            "macappstore://apps.apple.com/app/id836500024".to_string(),
            Some("Bug fixes".to_string())
        ))
    );
    assert!(crate::appstore::parse_itunes_lookup_json(raw, "com.other.app").is_none());
}
