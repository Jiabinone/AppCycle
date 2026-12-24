use std::collections::HashSet;

use crate::adopt::{
    adopt_app_to_homebrew_with_progress, extract_installed_cask_identities_from_json,
    match_adoptable_casks_from_json,
};
use crate::models::{AppEntry, AppSource, Arch};

fn sample_app(id: usize, name: &str, bundle_id: &str, path: &str, version: &str) -> AppEntry {
    AppEntry {
        id,
        name: name.into(),
        bundle_id: bundle_id.into(),
        version: version.into(),
        build_version: None,
        new_version: None,
        source: AppSource::Manual,
        arch: Arch::Arm64,
        path: path.into(),
        binary_size_bytes: 1024,
        last_opened_label: "今天".into(),
        last_opened_days: 0,
        running: false,
        protected: false,
        signed_by: "Developer ID".into(),
        sparkle_feed: None,
        icon_text: "AP".into(),
        icon_color: 0x3b82f6,
        icon_png_path: None,
        web_app_url: None,
        residuals: Vec::new(),
    }
}

#[test]
fn test_match_adoptable_casks_strict_bundle_id_and_app_name() {
    let json = r#"[
      {
        "token": "raycast",
        "name": ["Raycast"],
        "version": "1.85.0",
        "homepage": "https://raycast.com",
        "artifacts": [
          {"app": ["Raycast.app"], "target": "/Applications/Raycast.app"},
          {"uninstall": [{"quit": "com.raycast.macos"}]}
        ]
      },
      {
        "token": "raycast@beta",
        "name": ["Raycast Beta"],
        "version": "1.86.0",
        "artifacts": [
          {"app": ["Raycast.app"]},
          {"uninstall": [{"quit": "com.raycast.macos"}]}
        ]
      },
      {
        "token": "telegram",
        "name": ["Telegram for macOS"],
        "version": "11.0",
        "artifacts": [
          {"app": ["Telegram.app"]},
          {"uninstall": [{"quit": "ru.keepcoder.Telegram"}]}
        ]
      },
      {
        "token": "pkg-only-app",
        "name": ["PkgOnly"],
        "version": "2.0.0",
        "artifacts": [
          {"pkg": ["PkgOnly.pkg"]},
          {"uninstall": [{"quit": "com.example.pkgonly"}]}
        ]
      },
      {
        "token": "old-deprecated",
        "name": ["Old"],
        "version": "1.0.0",
        "deprecated": true,
        "artifacts": [
          {"app": ["Old.app"]},
          {"uninstall": [{"quit": "com.example.old"}]}
        ]
      }
    ]"#;

    let mut app_store = sample_app(
        2,
        "Raycast",
        "com.raycast.macos",
        "/Applications/Raycast.app",
        "1.85.0",
    );
    app_store.source = AppSource::AppStore;

    let apps = vec![
        sample_app(
            1,
            "Raycast",
            "com.raycast.macos",
            "/Applications/Raycast.app",
            "1.84.0",
        ),
        app_store,
        sample_app(
            3,
            "Telegram",
            "com.tdesktop.telegram",
            "/Applications/Telegram.app",
            "5.0.0",
        ),
        sample_app(
            4,
            "Raycast",
            "com.raycast.macos",
            "/Users/test/Applications/Raycast.app",
            "1.84.0",
        ),
        sample_app(
            5,
            "PkgOnly",
            "com.example.pkgonly",
            "/Applications/PkgOnly.app",
            "1.0.0",
        ),
        sample_app(
            6,
            "Old",
            "com.example.old",
            "/Applications/Old.app",
            "1.0.0",
        ),
    ];

    let res = match_adoptable_casks_from_json(json, &apps, &HashSet::new());
    assert_eq!(res.len(), 1);
    let cand = res.get(&1).expect("should match Raycast");
    assert_eq!(cand.token, "raycast");
    assert!(cand.is_upgrade);
    assert!(!cand.is_downgrade);
    assert!(!cand.is_same_version);
}

#[test]
fn test_match_adoptable_casks_detects_same_version_and_downgrade() {
    let json = r#"[
      {
        "token": "keka",
        "name": ["Keka"],
        "version": "1.4.0",
        "artifacts": [
          {"app": ["Keka.app"]},
          {"zap": [{"trash": ["~/Library/Preferences/com.aone.keka.plist"]}]}
        ]
      }
    ]"#;

    let apps = vec![
        sample_app(
            10,
            "Keka",
            "com.aone.keka",
            "/Applications/Keka.app",
            "1.4.0",
        ),
        sample_app(
            11,
            "Keka",
            "com.aone.keka",
            "/Applications/Keka.app",
            "1.5.0",
        ),
    ];
    let res = match_adoptable_casks_from_json(json, &apps, &HashSet::new());
    let same = res.get(&10).expect("same version");
    assert!(same.is_same_version);
    assert!(!same.is_downgrade);

    let down = res.get(&11).expect("downgrade");
    assert!(down.is_downgrade);
    assert!(!down.is_upgrade);

    let installed: HashSet<String> = ["keka".to_string()].into_iter().collect();
    let res2 = match_adoptable_casks_from_json(json, &apps, &installed);
    assert!(res2.is_empty());
}

#[test]
fn test_match_adoptable_casks_blocks_beta_fallback_when_stable_already_installed() {
    let json = r#"[
      {
        "token": "iterm2",
        "name": ["iTerm2"],
        "version": "3.7.10",
        "artifacts": [
          {"app": ["iTerm.app"], "target": "/Applications/iTerm.app"},
          {"zap": [{"trash": ["~/Library/Preferences/com.googlecode.iterm2.plist"]}]}
        ]
      },
      {
        "token": "iterm2@beta",
        "name": ["iTerm2"],
        "version": "3.7.11beta1",
        "artifacts": [
          {"app": ["iTerm.app"], "target": "/Applications/iTerm.app"},
          {"zap": [{"trash": ["~/Library/Preferences/com.googlecode.iterm2.plist"]}]}
        ]
      }
    ]"#;

    let apps = vec![sample_app(
        30,
        "iTerm2",
        "com.googlecode.iterm2",
        "/Applications/iTerm.app",
        "3.7.10",
    )];

    // 当 iterm2 已经由 Homebrew 安装时，绝不能再退化推荐冲突的 iterm2@beta
    let installed: HashSet<String> = ["iterm2".to_string()].into_iter().collect();
    let res = match_adoptable_casks_from_json(json, &apps, &installed);
    assert!(res.is_empty());

    // 即使未安装稳定版，如果库里只有 @beta，也不应推给稳定版应用
    let only_beta = r#"[
      {
        "token": "iterm2@beta",
        "name": ["iTerm2"],
        "version": "3.7.11beta1",
        "artifacts": [
          {"app": ["iTerm.app"]},
          {"zap": [{"trash": ["~/Library/Preferences/com.googlecode.iterm2.plist"]}]}
        ]
      }
    ]"#;
    let res_beta = match_adoptable_casks_from_json(only_beta, &apps, &HashSet::new());
    assert!(res_beta.is_empty());

    // 已安装 Cask 的真实 .app 名与 Bundle ID 提取能准确识别 iTerm.app -> iterm2
    let (app_names, bids) = extract_installed_cask_identities_from_json(json, &installed);
    assert!(app_names.contains("iterm.app"));
    assert!(bids.contains("com.googlecode.iterm2"));
}

#[test]
fn test_match_adoptable_casks_prefers_surge_v6_over_surge_at_4() {
    let json = r#"[
      {
        "token": "surge",
        "name": ["Surge"],
        "version": "6.13.1,13110,195e6289",
        "artifacts": [
          {"app": ["Surge.app"], "target": "/Applications/Surge.app"},
          {"zap": [{"trash": [
            "~/Library/Application Support/com.nssurge.surge-mac",
            "~/Library/Preferences/com.nssurge.surge*"
          ]}]}
        ]
      },
      {
        "token": "surge@4",
        "name": ["Surge"],
        "version": "4.11.2,2016,b4c9dad3",
        "artifacts": [
          {"app": ["Surge.app"], "target": "/Applications/Surge.app"},
          {"zap": [{"trash": [
            "~/Library/Preferences/com.nssurge.surge-mac.plist"
          ]}]}
        ]
      }
    ]"#;

    let apps = vec![
        sample_app(
            20,
            "Surge",
            "com.nssurge.surge-mac",
            "/Applications/Surge.app",
            "6.13.1",
        ),
        sample_app(
            21,
            "Surge",
            "com.nssurge.surge-mac",
            "/Applications/Surge.app",
            "5.9.0",
        ),
    ];
    let res = match_adoptable_casks_from_json(json, &apps, &HashSet::new());
    let v6 = res.get(&20).expect("should match surge v6");
    assert_eq!(v6.token, "surge");
    assert!(v6.is_same_version);

    let only_v4 = r#"[
      {
        "token": "surge@4",
        "name": ["Surge"],
        "version": "4.11.2",
        "artifacts": [
          {"app": ["Surge.app"]},
          {"zap": [{"trash": ["~/Library/Preferences/com.nssurge.surge-mac.plist"]}]}
        ]
      }
    ]"#;
    let res_only_v4 = match_adoptable_casks_from_json(only_v4, &apps, &HashSet::new());
    assert!(res_only_v4.is_empty());
}

#[test]
fn test_adopt_rejects_invalid_token_and_non_applications_path() {
    let err = adopt_app_to_homebrew_with_progress(
        "/Applications/Raycast.app",
        "com.raycast.macos",
        "Raycast",
        false,
        "--force",
        true,
        |_, _| {},
    )
    .unwrap_err();
    assert!(err.contains("非法") || err.contains("Homebrew"));

    let err2 = adopt_app_to_homebrew_with_progress(
        "/Users/demo/Applications/Raycast.app",
        "com.raycast.macos",
        "Raycast",
        false,
        "raycast",
        true,
        |_, _| {},
    )
    .unwrap_err();
    assert!(err2.contains("/Applications") || err2.contains("Homebrew"));
}
