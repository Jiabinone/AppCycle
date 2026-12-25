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

#[test]
fn companion_updater_not_installed_in_caskroom_uses_sparkle_instead_of_brew_upgrade() {
    use crate::brew_api::match_online_cask_updates_from_json;
    use crate::models::UpdateSource;

    let casks_json = r#"[
      {
        "token": "microsoft-excel",
        "name": ["Microsoft Excel"],
        "version": "16.118.26121929",
        "artifacts": [
          {"uninstall": [{"quit": "com.microsoft.autoupdate2"}]},
          {"zap": [{"trash": ["~/Library/Preferences/com.microsoft.Excel.plist"]}]}
        ]
      },
      {
        "token": "microsoft-auto-update",
        "name": ["Microsoft Auto Update"],
        "version": "4.87.26121439",
        "url": "https://res.public.onecdn.static.microsoft/MAU_4.87.26121439.pkg",
        "sha256": "1c46ce6153986c9edc72c247d49c46ead0aa7553680ac00611bd6ec7b93c6445",
        "artifacts": [
          {"uninstall": [{"quit": ["com.microsoft.autoupdate2"]}]},
          {"zap": [{"trash": ["~/Library/Preferences/com.microsoft.autoupdate2.plist"]}]}
        ]
      }
    ]"#;

    let installed_excel: HashSet<String> = ["microsoft-excel".to_string()].into_iter().collect();
    let (_, bids) = extract_installed_cask_identities_from_json(casks_json, &installed_excel);
    assert!(bids.contains("com.microsoft.excel"));
    assert!(!bids.contains("com.microsoft.autoupdate2"));

    let mut mau = sample_app(
        7,
        "Microsoft AutoUpdate",
        "com.microsoft.autoupdate2",
        "/Library/Application Support/Microsoft/MAU2.0/Microsoft AutoUpdate.app",
        "4.86",
    );
    mau.build_version = Some("4.86.26110224".into());
    mau.source = AppSource::Homebrew;
    let mut apps = vec![mau];

    let items = match_online_cask_updates_from_json(casks_json, &mut apps, &installed_excel, 1);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].source, UpdateSource::Sparkle);
    assert!(!items[0].is_cask);
    assert_eq!(items[0].from_version, "4.86.26110224");
    assert_eq!(items[0].to_version, "4.87.26121439");

    apps[0].new_version = None;
    let installed_mau: HashSet<String> =
        ["microsoft-auto-update".to_string()].into_iter().collect();
    let brew_items = match_online_cask_updates_from_json(casks_json, &mut apps, &installed_mau, 1);
    assert_eq!(brew_items.len(), 1);
    assert_eq!(brew_items[0].source, UpdateSource::Homebrew);
    assert!(brew_items[0].is_cask);
}

#[test]
fn ranked_bundle_ids_prefers_primary_cask_blocks_short_generic_quit_and_strips_team_prefix() {
    use crate::brew_api::{extract_cask_bundle_ids, extract_cask_bundle_ids_ranked};

    let intune_art: Vec<serde_json::Value> =
        serde_json::from_str(r#"[{"uninstall": [{"quit": "com.microsoft.autoupdate2"}]}]"#)
            .unwrap();
    let mau_art: Vec<serde_json::Value> = serde_json::from_str(
        r#"[{"uninstall": [{"quit": ["com.microsoft.autoupdate2"]}]}, {"zap": [{"trash": ["~/Library/Preferences/com.microsoft.autoupdate2.plist"]}]}]"#,
    )
    .unwrap();
    let s_intune = extract_cask_bundle_ids_ranked("intune-company-portal", &intune_art)[0].1;
    let s_mau = extract_cask_bundle_ids_ranked("microsoft-auto-update", &mau_art)[0].1;
    assert!(s_mau >= 20 && s_intune < 20);

    // 短通用 token（如 `mac` / `app`）不得将弱 `uninstall.quit` 误提升至 >= 20 主归属分
    let ray_quit: Vec<serde_json::Value> =
        serde_json::from_str(r#"[{"uninstall": [{"quit": "com.raycast.macos"}]}]"#).unwrap();
    let s_short_mac = extract_cask_bundle_ids_ranked("mac", &ray_quit)[0].1;
    let s_raycast = extract_cask_bundle_ids_ranked("raycast", &ray_quit)[0].1;
    assert!(s_short_mac < 20 && s_raycast >= 20);

    let macro_art: Vec<serde_json::Value> = serde_json::from_str(
        r#"[{"zap": [{"trash": ["~/Library/Application Scripts/$(TeamIdentifierPrefix)com.tencent.xinWeChat"]}]}]"#,
    )
    .unwrap();
    assert_eq!(
        extract_cask_bundle_ids(&macro_art),
        vec!["com.tencent.xinwechat".to_string()]
    );

    let team10_art: Vec<serde_json::Value> = serde_json::from_str(
        r#"[{"zap": [{"trash": ["~/Library/Group Containers/5A4RE8SF68.com.tencent.xinWeChat"]}]}]"#,
    )
    .unwrap();
    assert_eq!(
        extract_cask_bundle_ids(&team10_art),
        vec!["com.tencent.xinwechat".to_string()]
    );
}
