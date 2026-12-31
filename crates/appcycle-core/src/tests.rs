use super::*;
use std::path::Path;

#[test]
fn test_format_size() {
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(2048), "2 KB");
    assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
    assert_eq!(format_size(2 * 1024 * 1024 * 1024), "2.00 GB");
}

#[test]
fn test_protected_paths() {
    assert!(trash::is_protected_path(Path::new(
        "/System/Library/CoreServices"
    )));
    assert!(trash::is_protected_path(Path::new(
        "/Applications/Safari.app"
    )));
    assert!(!trash::is_protected_path(Path::new(
        "/Applications/Figma.app"
    )));
}

#[test]
fn test_icon_fallback() {
    assert_eq!(icon_fallback_text("Visual Studio Code"), "VS");
    assert_eq!(icon_fallback_text("Xcode"), "XC");
}

#[test]
fn test_settings_default_roundtrip() {
    let mut s = AppSettings::default();
    let json = serde_json::to_string(&s).unwrap();
    let parsed: AppSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(s, parsed);

    // 跳过单一版本：同版忽略、新版仍提醒
    s.skip_version("com.netease.mumu.nemux", "1.10.10");
    assert!(s.is_update_ignored("com.netease.mumu.nemux", "1.10.10"));
    assert!(!s.is_update_ignored("com.netease.mumu.nemux", "1.10.11"));
    assert_eq!(s.ignored_count(), 1);

    // 永久忽略整个应用：任意版本均忽略
    s.ignore_app("com.netease.mumu.nemux");
    assert!(s.is_update_ignored("com.netease.mumu.nemux", "2.0.0"));
    assert_eq!(s.ignored_count(), 1);

    // 恢复提醒
    s.unignore_key("com.netease.mumu.nemux");
    assert!(!s.is_update_ignored("com.netease.mumu.nemux", "2.0.0"));
    assert_eq!(s.ignored_count(), 0);
}

#[test]
fn test_brewfile_and_json_export() {
    let apps = vec![AppEntry {
        id: 1,
        name: "Visual Studio Code".into(),
        icon_text: "VS".into(),
        icon_color: 0x0284c7,
        icon_png_path: None,
        bundle_id: "com.microsoft.VSCode".into(),
        version: "1.99.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: AppSource::Homebrew,
        arch: Arch::Universal,
        signed_by: "Microsoft".into(),
        path: "/Applications/Visual Studio Code.app".into(),
        binary_size_bytes: 1000,
        last_opened_days: 0,
        last_opened_label: "今天".into(),
        running: true,
        protected: false,
        web_app_url: None,
        residuals: vec![],
    }];
    let brewfile = homebrew::export_brewfile_preview(&apps);
    assert!(brewfile.contains("cask \"visual-studio-code\""));
    let json = homebrew::export_apps_json(&apps).unwrap();
    assert!(json.contains("com.microsoft.VSCode"));
}

#[test]
fn test_sparkle_version_and_appcast_parse() {
    assert!(sparkle::is_newer_version("1.10.0", "1.9.2"));
    assert!(sparkle::is_newer_version("v2.0", "1.9.9"));
    assert!(!sparkle::is_newer_version("1.9.2", "1.9.2"));
    assert!(!sparkle::is_newer_version("1.8.0", "1.9.2"));

    let sample_xml = r#"
        <rss><channel>
          <item>
            <title>Version 2.1.0</title>
            <enclosure url="https://example.com/App-2.1.0.dmg" sparkle:shortVersionString="2.1.0" sparkle:version="210" />
          </item>
          <item>
            <title>Version 2.3.1</title>
            <enclosure url="https://example.com/App-2.3.1.dmg" sparkle:shortVersionString="2.3.1" sparkle:version="231" />
          </item>
        </channel></rss>
        "#;
    let parsed = sparkle::parse_appcast_latest(sample_xml).unwrap();
    assert_eq!(parsed.0, "2.3.1");
    assert_eq!(
        parsed.1.as_deref(),
        Some("https://example.com/App-2.3.1.dmg")
    );
    assert_eq!(
        sparkle::detect_package_ext("https://example.com/ForkLift.zip?token=abc"),
        Some("zip")
    );
    assert_eq!(
        sparkle::detect_package_ext("https://example.com/app.DMG"),
        Some("dmg")
    );
    assert_eq!(
        sparkle::detect_package_ext("https://example.com/app.pkg"),
        Some("pkg")
    );
    assert_eq!(
        sparkle::detect_package_ext("https://example.com/releases"),
        None
    );
}

#[test]
fn test_electron_yml_and_cask_version_parse() {
    let app_yml = r#"
provider: generic
url: https://releases.cherry-ai.com
updaterCacheDirName: cherrystudio-updater
"#;
    let cfg = electron::parse_app_update_yml(app_yml).unwrap();
    assert_eq!(
        cfg.latest_url,
        "https://releases.cherry-ai.com/latest-mac.yml"
    );

    let latest_yml = r#"
version: 2.2.11
files:
  - url: Cherry-Studio-2.2.11-arm64.zip
    sha512: abc
  - url: Cherry-Studio-2.2.11-arm64.dmg
    sha512: def
"#;
    let (ver, dl) = electron::parse_latest_mac_yml(latest_yml, &cfg.base_url).unwrap();
    assert_eq!(ver, "2.2.11");
    assert_eq!(
        dl.as_deref(),
        Some("https://releases.cherry-ai.com/Cherry-Studio-2.2.11-arm64.zip")
    );

    assert_eq!(brew_api::normalize_cask_version("4.7.9,489"), "4.7.9");
    assert_eq!(brew_api::normalize_cask_version("8.12.17"), "8.12.17");
    assert_eq!(brew_api::normalize_cask_version("4.0.1-53be01da"), "4.0.1");
    assert!(!sparkle::is_newer_version("4.0.1-53be01da", "4.0.1"));
    assert!(!sparkle::is_newer_than_app(
        "4.2.1.100",
        "4.2.1",
        Some("270692")
    ));
    assert!(!sparkle::is_newer_than_app("5.0.9-2", "5.0.9", Some("132")));
    assert!(!sparkle::is_newer_than_app(
        "16.118.26121439",
        "16.118",
        Some("16.118.26121439")
    ));
    assert!(!sparkle::is_newer_than_app(
        "2.20.5.2645",
        "2.20.5",
        Some("2645")
    ));
    assert!(sparkle::is_newer_than_app("4.2.2", "4.2.1", Some("270692")));
    assert!(sparkle::is_newer_than_app("1.10.0", "1.9.6", None));

    // 确认 XML 实体 `&amp;` 会被正确反转义，避免 fbcdn 等签名 URL 报 403 Bad URL hash
    let escaped_xml = r#"<item><enclosure url="https://cdn.example.com/app.zip?a=1&amp;oh=xyz&amp;oe=123" sparkle:shortVersionString="20.0" /></item>"#;
    let (v, u) = sparkle::parse_appcast_latest(escaped_xml).unwrap();
    assert_eq!(v, "20.0");
    assert_eq!(
        u.as_deref(),
        Some("https://cdn.example.com/app.zip?a=1&oh=xyz&oe=123")
    );

    let xml =
        autostart::build_login_agent_plist("/Applications/AppCycle.app/Contents/MacOS/AppCycle");
    assert!(xml.contains("com.appcycle.desktop.login"));
    assert!(xml.contains("/Applications/AppCycle.app/Contents/MacOS/AppCycle"));
    assert!(xml.contains("<key>RunAtLoad</key>"));

    let arts = vec![serde_json::json!({
        "uninstall": [{"quit": "ru.keepcoder.Telegram"}]
    })];
    assert_eq!(
        brew_api::extract_cask_bundle_ids(&arts),
        vec!["ru.keepcoder.telegram".to_string()]
    );
}

#[test]
fn test_suite_grouping_and_shared_dedup() {
    let mk = |id: usize, name: &str, bundle_id: &str, bin: u64, res: Vec<ResidualFile>| AppEntry {
        id,
        name: name.into(),
        icon_text: "X".into(),
        icon_color: 0,
        icon_png_path: None,
        bundle_id: bundle_id.into(),
        version: "1.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: AppSource::Manual,
        arch: Arch::Arm64,
        signed_by: "test".into(),
        path: format!("/Applications/{name}.app"),
        binary_size_bytes: bin,
        last_opened_days: 0,
        last_opened_label: "今天".into(),
        running: false,
        protected: false,
        web_app_url: None,
        residuals: res,
    };
    let shared = ResidualFile {
        id: 1,
        category: "Group Containers".into(),
        path: "~/Library/Group Containers/2BUA8C4S2C.com.1password".into(),
        size_bytes: 500,
        is_cache: false,
        selected: true,
        shared_with: Vec::new(),
    };
    let mut apps = vec![
        mk(
            1,
            "1Password",
            "com.1password.1password",
            300,
            vec![shared.clone()],
        ),
        mk(
            2,
            "1Password for Safari",
            "com.1password.safari",
            100,
            vec![shared],
        ),
    ];
    assert_eq!(apps[0].suite_key(), "1password");
    assert_eq!(apps[1].suite_key(), "1password");
    assert_eq!(apps[1].companion_role(), Some("Safari 扩展"));

    mark_shared_residuals(&mut apps);
    assert_eq!(
        apps[0].residuals[0].shared_with,
        vec!["1Password for Safari"]
    );
    assert_eq!(apps[1].residuals[0].shared_with, vec!["1Password"]);
    assert!(!apps[0].residuals[0].selected);
    assert!(!apps[1].residuals[0].selected);
    assert_eq!(apps[0].residuals[0].safety_label(), "共享数据 · 谨慎");

    let refs: Vec<&AppEntry> = apps.iter().collect();
    assert_eq!(suite_display_name(&refs, "1password"), "1Password");
    // 去重后应为 300 + 100 + 500 = 900（而非 1400）
    assert_eq!(deduped_total_bytes(&refs), 900);
}

fn sample_app(
    id: usize,
    name: &str,
    bundle_id: &str,
    bin: u64,
    res: Vec<ResidualFile>,
) -> AppEntry {
    AppEntry {
        id,
        name: name.into(),
        icon_text: "A".into(),
        icon_color: 0,
        icon_png_path: None,
        bundle_id: bundle_id.into(),
        version: "1.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: AppSource::Manual,
        arch: Arch::Arm64,
        signed_by: "test".into(),
        path: format!("/Applications/{name}.app"),
        binary_size_bytes: bin,
        last_opened_days: 0,
        last_opened_label: "今天".into(),
        running: false,
        protected: false,
        web_app_url: None,
        residuals: res,
    }
}

#[test]
fn test_strip_ansi_sequences() {
    let raw = "\x1b[33mWarning:\x1b[0m Not upgrading wechat";
    assert_eq!(homebrew::strip_ansi(raw), "Warning: Not upgrading wechat");
    assert_eq!(homebrew::strip_ansi("plain text"), "plain text");
}

#[test]
fn test_strip_ansi_empty_and_multiline() {
    assert_eq!(homebrew::strip_ansi(""), "");
    assert_eq!(
        homebrew::strip_ansi("\x1b[1;32mLine1\x1b[0m\n\x1b[31mLine2\x1b[0m"),
        "Line1\nLine2"
    );
}

#[test]
fn test_suite_key_variants() {
    let a = sample_app(1, "Excel", "com.microsoft.Excel", 0, vec![]);
    let b = sample_app(2, "Kiri", "dev.kiri.app", 0, vec![]);
    let c = sample_app(3, "Custom", "standalone", 0, vec![]);
    let d = sample_app(4, "Fallback", "", 0, vec![]);
    assert_eq!(a.suite_key(), "microsoft");
    assert_eq!(b.suite_key(), "kiri");
    assert_eq!(c.suite_key(), "standalone");
    assert_eq!(d.suite_key(), "fallback");
}

#[test]
fn test_companion_roles() {
    assert_eq!(
        sample_app(1, "1Password for Safari", "com.1password.safari", 0, vec![]).companion_role(),
        Some("Safari 扩展")
    );
    assert_eq!(
        sample_app(2, "Clipper for Chrome", "com.example.chrome", 0, vec![]).companion_role(),
        Some("Chrome 扩展")
    );
    assert_eq!(
        sample_app(
            3,
            "Microsoft AutoUpdate",
            "com.microsoft.autoupdate2",
            0,
            vec![]
        )
        .companion_role(),
        Some("更新器")
    );
    assert_eq!(
        sample_app(4, "Foo Uninstaller", "com.foo.uninstall", 0, vec![]).companion_role(),
        Some("卸载器")
    );
    assert_eq!(
        sample_app(5, "Bar Helper", "com.bar.helper", 0, vec![]).companion_role(),
        Some("辅助组件")
    );
    assert_eq!(
        sample_app(6, "JetBrains Toolbox", "com.jetbrains.toolbox", 0, vec![]).companion_role(),
        Some("工具箱")
    );
    assert_eq!(
        sample_app(7, "Visual Studio Code", "com.microsoft.VSCode", 0, vec![]).companion_role(),
        None
    );
}

#[test]
fn test_suite_display_name_known_and_fallback() {
    let a = sample_app(1, "Word", "com.microsoft.Word", 0, vec![]);
    let b = sample_app(2, "Excel", "com.microsoft.Excel", 0, vec![]);
    assert_eq!(suite_display_name(&[&a, &b], "microsoft"), "Microsoft");

    let x = sample_app(3, "Alpha", "io.alpha.app", 0, vec![]);
    let y = sample_app(4, "Alpha Helper", "io.alpha.helper", 0, vec![]);
    assert_eq!(suite_display_name(&[&x, &y], "alpha"), "Alpha");

    assert_eq!(suite_display_name(&[], "customkit"), "Customkit");
    assert_eq!(suite_display_name(&[], ""), "其他应用");
}

#[test]
fn test_mark_shared_residuals_clears_after_removal() {
    let res = ResidualFile {
        id: 1,
        category: "Application Support".into(),
        path: "~/Library/Application Support/Shared".into(),
        size_bytes: 1000,
        is_cache: false,
        selected: true,
        shared_with: Vec::new(),
    };
    let mut apps = vec![
        sample_app(1, "AppA", "com.demo.a", 10, vec![res.clone()]),
        sample_app(2, "AppB", "com.demo.b", 10, vec![res]),
    ];
    mark_shared_residuals(&mut apps);
    assert_eq!(apps[0].residuals[0].shared_with, vec!["AppB"]);
    assert!(!apps[0].residuals[0].selected);

    apps.remove(1);
    mark_shared_residuals(&mut apps);
    assert!(apps[0].residuals[0].shared_with.is_empty());
}

#[test]
fn test_deduped_total_bytes_distinct_and_empty() {
    assert_eq!(deduped_total_bytes(&[]), 0);
    let r1 = ResidualFile {
        id: 1,
        category: "Caches".into(),
        path: "~/Library/Caches/com.a".into(),
        size_bytes: 200,
        is_cache: true,
        selected: true,
        shared_with: Vec::new(),
    };
    let r2 = ResidualFile {
        id: 2,
        category: "Caches".into(),
        path: "~/Library/Caches/com.b".into(),
        size_bytes: 300,
        is_cache: true,
        selected: true,
        shared_with: Vec::new(),
    };
    let a = sample_app(1, "A", "com.a", 100, vec![r1]);
    let b = sample_app(2, "B", "com.b", 400, vec![r2]);
    assert_eq!(deduped_total_bytes(&[&a, &b]), 1000);
}

#[test]
fn test_residual_safety_labels() {
    let mk_res = |category: &str, path: &str, is_cache: bool, shared: Vec<String>| ResidualFile {
        id: 1,
        category: category.into(),
        path: path.into(),
        size_bytes: 1,
        is_cache,
        selected: false,
        shared_with: shared,
    };
    assert_eq!(
        mk_res("Group Containers", "~/x", false, vec!["Other".into()]).safety_label(),
        "共享数据 · 谨慎"
    );
    assert_eq!(
        mk_res("System", "/Library/Application Support/X", false, vec![]).safety_label(),
        "系统级 · 谨慎"
    );
    assert_eq!(
        mk_res("Caches", "~/Library/Caches/X", true, vec![]).safety_label(),
        "安全清理"
    );
    assert_eq!(
        mk_res(
            "Preferences",
            "~/Library/Preferences/X.plist",
            false,
            vec![]
        )
        .safety_label(),
        "配置项"
    );
    assert_eq!(
        mk_res(
            "Application Support",
            "~/Library/Application Support/X",
            false,
            vec![]
        )
        .safety_label(),
        "用户数据 · 谨慎"
    );
}

#[test]
fn test_update_item_stable_key_normalizes_case_and_package() {
    let u1 = UpdateItem {
        id: 1,
        app_id: Some(10),
        name: "GitHub Desktop".into(),
        package_name: Some("  GitHub ".into()),
        icon_text: "G".into(),
        icon_color: 0,
        from_version: "4.0.0".into(),
        to_version: "4.0.1".into(),
        source: UpdateSource::Homebrew,
        is_cask: true,
        download_url: None,
        expected_sha512: None,
        expected_sha256: None,
        expected_ed_signature: None,
        require_integrity_check: false,
        published_at: None,
        manual_download_only: false,
        notes: String::new(),
    };
    let mut u2 = u1.clone();
    u2.id = 99;
    u2.package_name = Some("github".into());
    assert_eq!(u1.stable_key(), u2.stable_key());
}

#[test]
fn test_settings_ignore_and_skip_counts() {
    let mut s = AppSettings::default();
    assert_eq!(s.ignored_count(), 0);
    s.skip_version("com.a.app", "1.2.3");
    assert!(s.is_update_ignored("COM.A.APP", "1.2.3"));
    assert!(!s.is_update_ignored("com.a.app", "1.2.4"));
    s.ignore_app("com.b.app");
    assert!(s.is_app_ignored("com.b.app"));
    assert_eq!(s.ignored_count(), 2);
    s.unignore_key("com.b.app");
    assert!(!s.is_app_ignored("com.b.app"));
    assert_eq!(s.ignored_count(), 1);
}

#[test]
fn test_sparkle_is_newer_version_edge_cases() {
    assert!(sparkle::is_newer_version("1.2.0", "1.1.9"));
    assert!(sparkle::is_newer_version("2.0", "1.99.99"));
    assert!(!sparkle::is_newer_version("1.2.0", "1.2.0"));
    assert!(!sparkle::is_newer_version("1.1.9", "1.2.0"));
    assert!(!sparkle::is_newer_version("4.2.1", "4.2.1.100"));
}

#[test]
fn test_sparkle_parse_appcast_missing_item_returns_none() {
    assert!(sparkle::parse_appcast_latest("<rss><channel></channel></rss>").is_none());
}

#[test]
fn test_format_size_units() {
    assert_eq!(format_size(0), "0 B");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1024), "1 KB");
    assert_eq!(format_size(1024 * 1024), "1.0 MB");
    assert_eq!(format_size(1024 * 1024 * 1024), "1.00 GB");
}

#[test]
fn test_arch_and_source_labels() {
    assert_eq!(Arch::Arm64.short(), "ARM64");
    assert_eq!(Arch::Universal.short(), "Universal");
    assert_eq!(Arch::Intel.short(), "Intel");
    assert_eq!(AppSource::Homebrew.label(), "Homebrew");
    assert_eq!(AppSource::AppStore.label(), "App Store");
    assert_eq!(AppSource::Manual.label(), "手动安装");
    assert_eq!(AppSource::System.label(), "系统内置");
}

#[test]
fn test_brew_api_extract_cask_bundle_ids_empty_and_dedup() {
    let arts = vec![
        serde_json::json!({"uninstall": [{"quit": "com.foo.Bar"}]}),
        serde_json::json!({"uninstall": [{"quit": "com.foo.bar"}]}),
    ];
    assert_eq!(
        brew_api::extract_cask_bundle_ids(&arts),
        vec!["com.foo.bar".to_string()]
    );
    assert!(brew_api::extract_cask_bundle_ids(&[]).is_empty());
}

#[test]
fn test_app_entry_size_helpers() {
    let app = sample_app(
        1,
        "Demo",
        "com.demo.app",
        1000,
        vec![
            ResidualFile {
                id: 1,
                category: "Caches".into(),
                path: "~/c".into(),
                size_bytes: 300,
                is_cache: true,
                selected: true,
                shared_with: Vec::new(),
            },
            ResidualFile {
                id: 2,
                category: "Application Support".into(),
                path: "~/s".into(),
                size_bytes: 700,
                is_cache: false,
                selected: false,
                shared_with: Vec::new(),
            },
        ],
    );
    assert_eq!(app.data_size_bytes(), 1000);
    assert_eq!(app.cache_size_bytes(), 300);
    assert_eq!(app.total_size_bytes(), 2000);
    assert_eq!(app.selected_residual_bytes(), 300);
}

#[test]
fn test_electron_parse_invalid_yml_returns_none() {
    assert!(electron::parse_app_update_yml("foo: bar\n").is_none());
    assert!(electron::parse_latest_mac_yml("files: []\n", "https://example.com").is_none());
}

#[test]
fn test_fs_utils_shorten_home_and_protected() {
    assert!(trash::is_protected_path(std::path::Path::new(
        "/System/Library/CoreServices/Finder.app"
    )));
    assert!(!trash::is_protected_path(std::path::Path::new(
        "/Applications/Visual Studio Code.app"
    )));
}

#[test]
fn test_update_source_labels() {
    assert_eq!(UpdateSource::All.label(), "全部");
    assert_eq!(UpdateSource::Homebrew.label(), "Homebrew");
    assert_eq!(UpdateSource::AppStore.label(), "App Store");
    assert_eq!(UpdateSource::Sparkle.label(), "Sparkle");
}

#[test]
fn test_should_skip_dynamic_cache() {
    assert!(cleanup::should_skip_dynamic_cache("com.apple.Safari"));
    assert!(cleanup::should_skip_dynamic_cache("com.appcycle.desktop"));
    assert!(cleanup::should_skip_dynamic_cache("CloudKit"));
    assert!(cleanup::should_skip_dynamic_cache(".hidden"));
    assert!(!cleanup::should_skip_dynamic_cache("go-build"));
    assert!(!cleanup::should_skip_dynamic_cache(
        "com.google.antigravity"
    ));
}

#[test]
fn test_chromium_series_web_apps_grouping_and_labels() {
    let make_pwa = |name: &str, bid: &str, path: &str, url: Option<&str>| AppEntry {
        id: 1,
        name: name.into(),
        icon_text: "PW".into(),
        icon_color: 0x3b82f6,
        icon_png_path: None,
        bundle_id: bid.into(),
        version: "1.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: AppSource::Manual,
        arch: Arch::Universal,
        signed_by: "Ad-hoc".into(),
        path: path.into(),
        binary_size_bytes: 512 * 1024,
        last_opened_days: 0,
        last_opened_label: "今天".into(),
        running: false,
        protected: false,
        web_app_url: url.map(str::to_string),
        residuals: Vec::new(),
    };

    let chrome = make_pwa(
        "YouTube",
        "com.google.Chrome.app.agimnkijcaahngcdmfeangaknmldooml",
        "/Users/demo/Applications/Chrome Apps.localized/YouTube.app",
        Some("https://www.youtube.com/"),
    );
    assert!(chrome.is_web_app());
    assert!(!chrome.is_safari_web_app());
    assert_eq!(chrome.web_app_kind(), Some(WebAppKind::Chrome));
    assert_eq!(chrome.source_label(), "Chrome 网页应用");
    assert_eq!(chrome.arch_short_label(), "Web 容器");
    assert_eq!(chrome.arch_label(), "Chrome 网页应用容器");
    assert_eq!(chrome.suite_key(), "chrome-webapp");
    assert_eq!(
        suite_display_name(&[&chrome], "chrome-webapp"),
        "Chrome 网页应用"
    );

    let edge = make_pwa(
        "Teams Web",
        "com.microsoft.edgemac.app.cifhbcnohmdccbgoicgdjpfamggdegmo",
        "/Users/demo/Applications/Edge Apps.localized/Teams Web.app",
        Some("https://teams.microsoft.com/"),
    );
    assert_eq!(edge.web_app_kind(), Some(WebAppKind::Edge));
    assert_eq!(edge.source_label(), "Edge 网页应用");
    assert_eq!(
        suite_display_name(&[&edge], &edge.suite_key()),
        "Edge 网页应用"
    );

    let brave = make_pwa(
        "Linear",
        "com.brave.Browser.app.abcdefg",
        "/Users/demo/Applications/Brave Browser Apps.localized/Linear.app",
        None,
    );
    assert_eq!(brave.web_app_kind(), Some(WebAppKind::Brave));
    assert_eq!(brave.source_label(), "Brave 网页应用");

    let doubao = make_pwa(
        "豆包",
        "com.bytedance.doubao.app.xyz",
        "/Users/demo/Applications/Doubao Apps.localized/豆包.app",
        Some("https://www.doubao.com/"),
    );
    assert_eq!(doubao.web_app_kind(), Some(WebAppKind::Doubao));
    assert_eq!(doubao.source_label(), "豆包网页应用");

    let generic_chromium = make_pwa(
        "Custom PWA",
        "org.chromium.Chromium.app.12345",
        "/Users/demo/Applications/Chromium Apps.localized/Custom PWA.app",
        Some("https://example.com/"),
    );
    assert_eq!(generic_chromium.web_app_kind(), Some(WebAppKind::Chromium));
    assert_eq!(generic_chromium.source_label(), "Chromium 网页应用");

    // Chrome 主程序本身不应被误判为网页应用
    let chrome_main = make_pwa(
        "Google Chrome",
        "com.google.Chrome",
        "/Applications/Google Chrome.app",
        None,
    );
    assert!(!chrome_main.is_web_app());
    assert_eq!(chrome_main.suite_key(), "google");
}

#[test]
fn test_launchctl_system_print_and_keepalive_enabled_resolution() {
    let sample = r#"
	services = {
		       0      - 	com.apple.backgroundassets.managed.relay.service
		   16547      - 	ddns-go
		    2845      - 	com.nssurge.surge-mac.helper
		   30822    -15 	com.qiuchenly.hayaku.daemon
		       0      0 	com.microsoft.office.licensingV3.helper
	}
	disabled services = {
		"ddns-go" => enabled
		"com.youqu.todesk.service" => disabled
		"com.nssurge.surge-mac.helper" => enabled
	}
"#;
    let (pids, overrides) = startup::parse_launchctl_print_system(sample);
    assert_eq!(pids.get("ddns-go"), Some(&16547));
    assert_eq!(pids.get("com.nssurge.surge-mac.helper"), Some(&2845));
    assert_eq!(pids.get("com.qiuchenly.hayaku.daemon"), Some(&30822));
    assert!(!pids.contains_key("com.microsoft.office.licensingV3.helper"));
    assert_eq!(overrides.get("ddns-go"), Some(&false));
    assert_eq!(overrides.get("com.youqu.todesk.service"), Some(&true));

    // ddns-go 场景：Disabled=false, RunAtLoad=false, KeepAlive=true => 必须判定为启用
    let mut ddns_dict = plist::Dictionary::new();
    ddns_dict.insert("Disabled".into(), plist::Value::Boolean(false));
    ddns_dict.insert("RunAtLoad".into(), plist::Value::Boolean(false));
    ddns_dict.insert("KeepAlive".into(), plist::Value::Boolean(true));
    assert!(startup::resolve_startup_enabled(&ddns_dict, None, None));
    assert!(startup::resolve_startup_enabled(
        &ddns_dict,
        Some(false),
        Some(16547)
    ));
    // 当系统 launchd 覆盖表显式标记为 disabled 时，优先级最高
    assert!(!startup::resolve_startup_enabled(
        &ddns_dict,
        Some(true),
        None
    ));

    // 无点号 label 但位于 /opt/homebrew/bin 下的服务应识别发布者为 Homebrew
    assert_eq!(
        startup::infer_startup_publisher("ddns-go", Some("/opt/homebrew/bin/ddns-go")),
        "Homebrew"
    );
    assert_eq!(
        startup::infer_startup_publisher("com.nssurge.surge-mac.helper", None),
        "nssurge"
    );

    // 用户级 LaunchAgents 放行中文/Unicode plist（如 淘宝桌面版.plist），系统级与危险字符仍严防
    if let Some(home) = fs_utils::home_dir() {
        let user_cn = home.join("Library/LaunchAgents/淘宝桌面版.plist");
        assert!(startup::is_allowed_startup_plist(&user_cn));
        let user_bad = home.join("Library/LaunchAgents/evil;rm.plist");
        assert!(!startup::is_allowed_startup_plist(&user_bad));
    }
    assert!(!startup::is_allowed_startup_plist(std::path::Path::new(
        "/Library/LaunchDaemons/淘宝桌面版.plist"
    )));
}
