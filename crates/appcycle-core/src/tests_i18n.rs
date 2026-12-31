use crate::i18n::{AppLanguage, Locale, parse_locale_tag, pick_for, resolve_locale};
use crate::settings::AppSettings;

#[test]
fn parse_locale_tag_normalizes_bcp47_and_posix_variants() {
    assert_eq!(parse_locale_tag("zh-Hans-CN"), Some(Locale::ZhHans));
    assert_eq!(parse_locale_tag("zh_Hant_TW"), Some(Locale::ZhHans));
    assert_eq!(parse_locale_tag("ZH_CN.UTF-8"), Some(Locale::ZhHans));
    assert_eq!(
        parse_locale_tag("zh-CN@calendar=gregory"),
        Some(Locale::ZhHans)
    );
    assert_eq!(parse_locale_tag("en-US"), Some(Locale::En));
    assert_eq!(parse_locale_tag("en_GB.UTF-8"), Some(Locale::En));
    assert_eq!(parse_locale_tag("  en  "), Some(Locale::En));

    assert_eq!(parse_locale_tag(""), None);
    assert_eq!(parse_locale_tag("   "), None);
    assert_eq!(parse_locale_tag("system"), None);
    assert_eq!(parse_locale_tag("ja-JP"), None);
    assert_eq!(parse_locale_tag("de_DE.UTF-8"), None);
    assert_eq!(parse_locale_tag("C"), None);
}

#[test]
fn resolve_locale_respects_priority_and_fallbacks() {
    let zh_sys = vec!["zh-Hans-CN".to_string()];
    let en_sys = vec!["en-US".to_string()];
    let mixed_sys = vec![
        "ja-JP".to_string(),
        "zh-Hans-CN".to_string(),
        "en-US".to_string(),
    ];
    let unsupported_sys = vec!["ja-JP".to_string(), "de-DE".to_string()];

    // APPCYCLE_LANG 覆盖最高优先级
    assert_eq!(
        resolve_locale(AppLanguage::ZhHans, Some("en_US.UTF-8"), &zh_sys),
        Locale::En
    );
    assert_eq!(
        resolve_locale(AppLanguage::En, Some("zh-CN"), &en_sys),
        Locale::ZhHans
    );

    // 非法或 system 覆盖值忽略，回退到用户显式设置或系统列表
    assert_eq!(
        resolve_locale(AppLanguage::ZhHans, Some("invalid"), &en_sys),
        Locale::ZhHans
    );
    assert_eq!(
        resolve_locale(AppLanguage::System, Some("system"), &zh_sys),
        Locale::ZhHans
    );
    assert_eq!(
        resolve_locale(AppLanguage::System, Some("fr-FR"), &mixed_sys),
        Locale::ZhHans
    );

    // 显式设置优先于系统首选语言
    assert_eq!(resolve_locale(AppLanguage::En, None, &zh_sys), Locale::En);
    assert_eq!(
        resolve_locale(AppLanguage::ZhHans, None, &en_sys),
        Locale::ZhHans
    );

    // System 按序匹配，未覆盖或空列表回退 English
    assert_eq!(
        resolve_locale(AppLanguage::System, None, &mixed_sys),
        Locale::ZhHans
    );
    assert_eq!(
        resolve_locale(AppLanguage::System, None, &unsupported_sys),
        Locale::En
    );
    assert_eq!(resolve_locale(AppLanguage::System, None, &[]), Locale::En);
}

#[test]
fn app_settings_language_serialization_and_legacy_compat() {
    // 缺失 language 字段的旧配置无缝默认 System，且不误触发 offline_mode
    let legacy = r#"{"dark_mode": false, "offline_mode": false}"#;
    let parsed: AppSettings = serde_json::from_str(legacy).expect("legacy json should parse");
    assert_eq!(parsed.language, AppLanguage::System);
    assert!(!parsed.dark_mode);
    assert!(!parsed.offline_mode);

    // 三档值序列化往返一致
    for (lang, expected_json) in [
        (AppLanguage::System, "\"system\""),
        (AppLanguage::ZhHans, "\"zh-Hans\""),
        (AppLanguage::En, "\"en\""),
    ] {
        let settings = AppSettings {
            language: lang,
            ..Default::default()
        };
        let json = serde_json::to_string(&settings).expect("serialize settings");
        assert!(json.contains(&format!("\"language\":{}", expected_json)));
        let roundtrip: AppSettings = serde_json::from_str(&json).expect("roundtrip settings");
        assert_eq!(roundtrip.language, lang);
    }

    // 未知语言字符串宽容回退 System
    let unknown = r#"{"language": "ja-JP", "offline_mode": false}"#;
    let parsed_unknown: AppSettings =
        serde_json::from_str(unknown).expect("unknown lang should fallback gracefully");
    assert_eq!(parsed_unknown.language, AppLanguage::System);
    assert!(!parsed_unknown.offline_mode);
}

#[test]
fn pick_for_returns_matching_localized_text() {
    assert_eq!(pick_for(Locale::ZhHans, "设置", "Settings"), "设置");
    assert_eq!(pick_for(Locale::En, "设置", "Settings"), "Settings");
}

#[test]
fn core_domain_labels_switch_cleanly_between_zh_and_en() {
    use crate::cleanup::cleanup_group_label_for;
    use crate::extensions::{ExtensionItem, ExtensionKind, ExtensionStateTone};
    use crate::models::{
        AppSource, Arch, CleanupItem, CleanupKind, HistoryKind, ResidualFile, StartupScope,
        UpdateSource, WebAppKind, suite_display_name_for,
    };
    use crate::security_profile::{BtmEntry, TccService};

    assert_eq!(AppSource::Manual.label_for(Locale::ZhHans), "手动安装");
    assert_eq!(AppSource::Manual.label_for(Locale::En), "Manual");
    assert_eq!(AppSource::System.label_for(Locale::ZhHans), "系统内置");
    assert_eq!(AppSource::System.label_for(Locale::En), "System");

    assert_eq!(Arch::Unknown.label_for(Locale::ZhHans), "未知架构");
    assert_eq!(Arch::Unknown.label_for(Locale::En), "Unknown");
    assert_eq!(Arch::Unknown.short_for(Locale::ZhHans), "未知");
    assert_eq!(Arch::Unknown.short_for(Locale::En), "Unknown");

    assert_eq!(
        WebAppKind::Safari.source_label_for(Locale::ZhHans),
        "Safari 网页应用"
    );
    assert_eq!(
        WebAppKind::Safari.source_label_for(Locale::En),
        "Safari Web App"
    );
    assert_eq!(
        WebAppKind::Doubao.arch_label_for(Locale::En),
        "Doubao Web App Container"
    );

    let shared_res = ResidualFile {
        id: 1,
        category: "Application Support".into(),
        path: "~/Library/Application Support/Demo".into(),
        size_bytes: 1024,
        is_cache: false,
        selected: false,
        shared_with: vec!["OtherApp".into()],
    };
    assert_eq!(
        shared_res.safety_label_for(Locale::ZhHans),
        "共享数据 · 谨慎"
    );
    assert_eq!(
        shared_res.safety_label_for(Locale::En),
        "Shared Data · Caution"
    );

    assert_eq!(suite_display_name_for(&[], "", Locale::ZhHans), "其他应用");
    assert_eq!(suite_display_name_for(&[], "", Locale::En), "Other Apps");
    assert_eq!(
        suite_display_name_for(&[], "bytedance", Locale::En),
        "ByteDance"
    );

    assert_eq!(UpdateSource::All.label_for(Locale::En), "All");
    assert_eq!(UpdateSource::Toolchain.label_for(Locale::En), "Toolchain");

    assert_eq!(CleanupKind::Cache.label_for(Locale::ZhHans), "应用缓存");
    assert_eq!(CleanupKind::Cache.label_for(Locale::En), "App Cache");
    assert_eq!(
        CleanupKind::AiModel.label_for(Locale::En),
        "Local AI Models"
    );

    assert_eq!(StartupScope::LoginItem.label_for(Locale::En), "Login Item");
    assert_eq!(HistoryKind::Uninstall.label_for(Locale::En), "Uninstall");

    let cargo_cache = CleanupItem {
        id: 1,
        name: "Rust Cargo".into(),
        path: "~/.cargo/registry/cache".into(),
        kind: CleanupKind::Cache,
        size_bytes: 10_000_000,
        age_label: "today".into(),
        selected: false,
    };
    assert_eq!(
        cleanup_group_label_for(&cargo_cache, Locale::ZhHans),
        "Rust 工具链缓存"
    );
    assert_eq!(
        cleanup_group_label_for(&cargo_cache, Locale::En),
        "Rust Toolchain Cache"
    );

    assert_eq!(
        ExtensionKind::InputMethod.label_for(Locale::En),
        "Input Method"
    );
    let ext = ExtensionItem {
        id: 1,
        kind: ExtensionKind::AppPlugin,
        name: "Demo".into(),
        identifier: "com.demo.ext".into(),
        version: "1.0".into(),
        state: "已启用".into(),
        host_app: None,
        host_bundle_id: None,
        path: None,
        icon_png_path: None,
        orphan_residual: false,
    };
    assert_eq!(
        ext.state_display_for(Locale::En),
        ("Enabled".into(), ExtensionStateTone::Enabled)
    );

    let btm = BtmEntry {
        name: "Demo".into(),
        developer_name: "Dev".into(),
        team_id: "TEAM".into(),
        item_type: "background tasks (0x2000)".into(),
        disposition: "enabled".into(),
        url_path: String::new(),
        is_enabled: true,
        is_zombie: false,
        linked_launchd: None,
        host_app: None,
        host_bundle_id: None,
        linked_startup_path: None,
        linked_startup_enabled: None,
        path_exists: false,
        icon_png_path: None,
    };
    assert_eq!(
        btm.item_type_label_for(Locale::ZhHans),
        "系统后台活动总许可"
    );
    assert_eq!(
        btm.item_type_label_for(Locale::En),
        "Background Activity Permission"
    );
    assert_eq!(
        TccService::SystemPolicyAllFiles.label_for(Locale::En),
        "Reset Full Disk Access"
    );
}

#[test]
fn resolve_chrome_i18n_name_for_respects_locale_priority_and_fallback() {
    use crate::extensions::resolve_chrome_i18n_name_for;

    let root = std::env::temp_dir().join(format!(
        "appcycle_chrome_i18n_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let zh_dir = root.join("_locales/zh_CN");
    let en_dir = root.join("_locales/en");
    let en_us_dir = root.join("_locales/en_US");
    std::fs::create_dir_all(&zh_dir).expect("mkdir zh_CN");
    std::fs::create_dir_all(&en_dir).expect("mkdir en");
    std::fs::create_dir_all(&en_us_dir).expect("mkdir en_US");

    std::fs::write(
        zh_dir.join("messages.json"),
        r#"{"appName": {"message": "密码管理器"}, "onlyZh": {"message": "仅中文名"}}"#,
    )
    .expect("write zh_CN");
    std::fs::write(
        en_dir.join("messages.json"),
        r#"{"appName": {"message": "Password Manager"}}"#,
    )
    .expect("write en");
    std::fs::write(
        en_us_dir.join("messages.json"),
        r#"{"appName": {"message": "Password Manager US"}, "usOnly": {"message": "US Extension"}}"#,
    )
    .expect("write en_US");

    // 英文优先 en -> en_US -> zh_CN；中文优先 zh_CN -> en -> en_US
    assert_eq!(
        resolve_chrome_i18n_name_for(&root, "__MSG_appName__", Locale::En),
        "Password Manager"
    );
    assert_eq!(
        resolve_chrome_i18n_name_for(&root, "__MSG_appName__", Locale::ZhHans),
        "密码管理器"
    );
    assert_eq!(
        resolve_chrome_i18n_name_for(&root, "__MSG_usOnly__", Locale::En),
        "US Extension"
    );
    assert_eq!(
        resolve_chrome_i18n_name_for(&root, "__MSG_onlyZh__", Locale::En),
        "仅中文名"
    );
    assert_eq!(
        resolve_chrome_i18n_name_for(&root, "Plain Name", Locale::En),
        "Plain Name"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn json_schema_keys_and_enum_identifiers_stay_locale_invariant() {
    use crate::models::{
        AppEntry, AppSource, Arch, CleanupItem, CleanupKind, StartupItem, StartupScope,
        SystemSnapshot, UpdateItem, UpdateSource,
    };

    let make_snapshot = |loc: Locale| SystemSnapshot {
        apps: vec![AppEntry {
            id: 1,
            name: "Demo".into(),
            icon_text: "DE".into(),
            icon_color: 0x2563eb,
            icon_png_path: None,
            bundle_id: "com.demo.app".into(),
            version: "1.0.0".into(),
            build_version: None,
            new_version: Some("1.1.0".into()),
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: "Developer".into(),
            path: "/Applications/Demo.app".into(),
            binary_size_bytes: 1024,
            last_opened_days: 0,
            last_opened_label: pick_for(loc, "今天", "Today").into(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: vec![],
        }],
        updates: vec![UpdateItem {
            id: 1,
            app_id: Some(1),
            name: "Demo".into(),
            package_name: None,
            icon_text: "DE".into(),
            icon_color: 0x2563eb,
            from_version: "1.0.0".into(),
            to_version: "1.1.0".into(),
            source: UpdateSource::Sparkle,
            is_cask: false,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: String::new(),
        }],
        cleanup_items: vec![CleanupItem {
            id: 1,
            name: "Cache".into(),
            path: "~/Library/Caches/Demo".into(),
            kind: CleanupKind::Cache,
            size_bytes: 4096,
            age_label: pick_for(loc, "今天", "Today").into(),
            selected: false,
        }],
        startup_items: vec![StartupItem {
            id: 1,
            name: "com.demo.agent".into(),
            publisher: "demo".into(),
            path: "~/Library/LaunchAgents/com.demo.agent.plist".into(),
            scope: StartupScope::UserAgent,
            enabled: true,
            protected: false,
            description: String::new(),
            program_path: None,
            missing_binary: false,
            running_pid: None,
        }],
        fda_granted: true,
    };

    fn collect_keys(val: &serde_json::Value, prefix: &str, out: &mut Vec<String>) {
        if let Some(obj) = val.as_object() {
            for (k, v) in obj {
                let path = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{}.{}", prefix, k)
                };
                out.push(path.clone());
                collect_keys(v, &path, out);
            }
        } else if let Some(arr) = val.as_array()
            && let Some(first) = arr.first()
        {
            collect_keys(first, &format!("{}[]", prefix), out);
        }
    }

    let zh_val = serde_json::to_value(make_snapshot(Locale::ZhHans)).expect("zh json");
    let en_val = serde_json::to_value(make_snapshot(Locale::En)).expect("en json");

    let mut zh_keys = Vec::new();
    let mut en_keys = Vec::new();
    collect_keys(&zh_val, "", &mut zh_keys);
    collect_keys(&en_val, "", &mut en_keys);
    assert_eq!(zh_keys, en_keys);

    // 枚举标识符在 JSON 中保持英文原值
    assert_eq!(zh_val["apps"][0]["source"], "Manual");
    assert_eq!(en_val["apps"][0]["source"], "Manual");
    assert_eq!(zh_val["apps"][0]["arch"], "Arm64");
    assert_eq!(en_val["apps"][0]["arch"], "Arm64");
    assert_eq!(zh_val["updates"][0]["source"], "Sparkle");
    assert_eq!(en_val["updates"][0]["source"], "Sparkle");
    assert_eq!(zh_val["cleanup_items"][0]["kind"], "Cache");
    assert_eq!(en_val["cleanup_items"][0]["kind"], "Cache");
    assert_eq!(zh_val["startup_items"][0]["scope"], "UserAgent");
    assert_eq!(en_val["startup_items"][0]["scope"], "UserAgent");
}

#[test]
fn relocalize_app_state_roundtrips_cached_labels_without_mixing_languages() {
    use crate::i18n_refresh::relocalize_app_state;
    use crate::models::{
        AppEntry, AppSource, Arch, CleanupItem, CleanupKind, StartupItem, StartupScope, UpdateItem,
        UpdateSource,
    };
    use crate::project_purge::{PurgeArtifact, PurgeArtifactKind};

    let mut apps = vec![AppEntry {
        id: 1,
        name: "Demo".into(),
        icon_text: "D".into(),
        icon_color: 0,
        icon_png_path: None,
        bundle_id: "com.example.demo".into(),
        version: "1.0.0".into(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        path: "/Applications/Demo.app".into(),
        source: AppSource::Manual,
        arch: Arch::Arm64,
        running: false,
        protected: false,
        last_opened_days: 5,
        last_opened_label: "5 天前".into(),
        binary_size_bytes: 1024,
        residuals: Vec::new(),
        signed_by: "Apple Inc. (系统保护)".into(),
        web_app_url: None,
    }];
    let mut cleanup = vec![CleanupItem {
        id: 1,
        name: "Xcode DerivedData 编译缓存".into(),
        path: "~/Library/Developer/Xcode/DerivedData".into(),
        kind: CleanupKind::Xcode,
        size_bytes: 100,
        age_label: "1 个月前".into(),
        selected: false,
    }];
    let mut startup = vec![StartupItem {
        id: 1,
        name: "DemoAgent".into(),
        path: "~/Library/LaunchAgents/com.example.plist".into(),
        scope: StartupScope::UserAgent,
        publisher: "Demo".into(),
        description: "启动程序：/usr/local/bin/demo".into(),
        program_path: Some("/usr/local/bin/demo".into()),
        missing_binary: false,
        enabled: true,
        running_pid: None,
        protected: false,
    }];
    let mut updates = vec![UpdateItem {
        id: 1,
        app_id: Some(1),
        name: "Demo".into(),
        package_name: Some("demo".into()),
        icon_text: "DE".into(),
        icon_color: 0x2563eb,
        from_version: "1.0.0".into(),
        to_version: "1.1.0".into(),
        source: UpdateSource::Homebrew,
        is_cask: true,
        download_url: None,
        expected_sha512: None,
        expected_sha256: None,
        expected_ed_signature: None,
        require_integrity_check: false,
        published_at: None,
        manual_download_only: false,
        notes: "Homebrew Cask 可用更新 (Demo)".into(),
    }];
    let mut purge = vec![PurgeArtifact {
        id: 1,
        project_name: "app".into(),
        project_dir: "~/code/app".into(),
        artifact_path: "~/code/app/target".into(),
        kind: PurgeArtifactKind::RustTarget,
        size_bytes: 2048,
        inactive_days: 3,
        age_label: "3 天前".into(),
        selected: false,
    }];

    relocalize_app_state(
        &mut apps,
        &mut cleanup,
        &mut startup,
        &mut updates,
        &mut purge,
        Locale::En,
    );
    assert_eq!(apps[0].last_opened_label, "5 days ago");
    assert_eq!(apps[0].signed_by, "Apple Inc. (System)");
    assert_eq!(cleanup[0].name, "Xcode DerivedData Build Cache");
    assert_eq!(cleanup[0].age_label, "1 month ago");
    assert_eq!(startup[0].description, "Program: /usr/local/bin/demo");
    assert_eq!(updates[0].notes, "Homebrew Cask update available (Demo)");
    assert_eq!(purge[0].age_label, "3 days ago");

    relocalize_app_state(
        &mut apps,
        &mut cleanup,
        &mut startup,
        &mut updates,
        &mut purge,
        Locale::ZhHans,
    );
    assert_eq!(apps[0].last_opened_label, "5 天前");
    assert_eq!(apps[0].signed_by, "Apple Inc. (系统保护)");
    assert_eq!(cleanup[0].name, "Xcode DerivedData 编译缓存");
    assert_eq!(cleanup[0].age_label, "1 个月前");
    assert_eq!(startup[0].description, "启动程序：/usr/local/bin/demo");
    assert_eq!(updates[0].notes, "Homebrew Cask 可用更新 (Demo)");
    assert_eq!(purge[0].age_label, "3 天前");
}
