use std::path::Path;

use crate::electron::{parse_app_update_yml, parse_latest_mac_yml_with_sha512};
use crate::process::escape_regex_literal;
use crate::sparkle::auto_update_sparkle_app;
use crate::startup::is_allowed_startup_plist;
use crate::update_verify::{
    is_https_url, unique_dest_path, verify_sha512_base64, verify_team_id_match_values,
};

#[test]
fn test_https_only_for_updates() {
    assert!(is_https_url("https://example.com/app.dmg"));
    assert!(!is_https_url("http://example.com/app.dmg"));
    assert!(!is_https_url("file:///tmp/app.dmg"));
    assert!(!is_https_url(""));

    let res = auto_update_sparkle_app(
        "/Applications/Fake.app",
        "com.example.fake",
        "Fake",
        "http://example.com/Fake.zip",
    );
    assert!(res.is_err());
    assert!(res.unwrap_err().contains("HTTPS"));
}

#[test]
fn test_electron_rejects_http_and_extracts_sha512() {
    let insecure_cfg = "provider: generic\nurl: http://insecure.example.com/updates\n";
    assert!(parse_app_update_yml(insecure_cfg).is_none());

    let yml = "\
version: 1.2.3
files:
  - url: http://evil.example.com/app-arm64.zip
    sha512: BADHASH==
  - url: app-1.2.3-arm64-mac.zip
    sha512: GOODHASH==
";
    let (ver, dl, sha) =
        parse_latest_mac_yml_with_sha512(yml, "https://safe.example.com/releases").unwrap();
    assert_eq!(ver, "1.2.3");
    assert_eq!(
        dl.as_deref(),
        Some("https://safe.example.com/releases/app-1.2.3-arm64-mac.zip")
    );
    assert_eq!(sha.as_deref(), Some("GOODHASH=="));
}

#[test]
fn test_verify_team_id_match_values_strict() {
    assert!(verify_team_id_match_values(Some("ABCDE12345"), Some("ABCDE12345")).is_ok());
    assert!(verify_team_id_match_values(Some("ABCDE12345"), Some("ZZZZZ99999")).is_err());
    assert!(verify_team_id_match_values(Some("ABCDE12345"), None).is_err());
    assert!(verify_team_id_match_values(None, Some("ABCDE12345")).is_err());
    assert!(verify_team_id_match_values(None, None).is_err());
}

#[test]
fn test_verify_sha512_base64_matches_and_rejects_tamper() {
    let tmp = std::env::temp_dir().join("appcycle_test_sha512.bin");
    std::fs::write(&tmp, b"hello appcycle").unwrap();
    // echo -n "hello appcycle" | openssl dgst -sha512 -binary | base64
    let expected = "7lX6Q1/nS4U1/1K3p3f3jK3zN0y8e7b1"; // intentionally wrong first
    assert!(verify_sha512_base64(&tmp, expected).is_err());

    let out = std::process::Command::new("sh")
        .args([
            "-c",
            "openssl dgst -sha512 -binary \"$1\" | base64",
            "--",
            tmp.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let real_b64 = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert!(verify_sha512_base64(&tmp, &real_b64).is_ok());
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn test_unique_dest_path_avoids_overwrite_and_traversal() {
    let dir = std::env::temp_dir().join("appcycle_test_unique_dest");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let safe = unique_dest_path(&dir, "../../evil.pkg");
    assert_eq!(safe, dir.join("evil.pkg"));

    std::fs::write(&safe, b"existing").unwrap();
    let second = unique_dest_path(&dir, "evil.pkg");
    assert_ne!(second, safe);
    assert!(second.starts_with(&dir));
    assert!(
        second
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap()
            .ends_with(".pkg")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_escape_regex_literal_escapes_metacharacters() {
    let raw = "/Applications/App (1.0)+Beta[test].app/Contents/";
    let escaped = escape_regex_literal(raw);
    assert_eq!(
        escaped,
        r"/Applications/App \(1\.0\)\+Beta\[test\]\.app/Contents/"
    );
}

#[test]
fn test_startup_plist_rejects_symlink_in_launch_agents() {
    let Some(home) = crate::fs_utils::home_dir() else {
        return;
    };
    let agents_dir = home.join("Library/LaunchAgents");
    let _ = std::fs::create_dir_all(&agents_dir);
    let link_path = agents_dir.join("com.appcycle.symlink_security_test.plist");
    let target = Path::new("/etc/hosts");
    let _ = std::fs::remove_file(&link_path);
    if std::os::unix::fs::symlink(target, &link_path).is_ok() {
        assert!(!is_allowed_startup_plist(&link_path));
        let _ = std::fs::remove_file(&link_path);
    }
}

#[test]
fn test_ed25519_verify_rfc8032_and_rejects_tamper() {
    // RFC 8032 TEST 1 (empty message)
    let pk_b64 = "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=";
    let sig_b64 = "5fQ07k7y5V3r2s1f0+Z9L8x6c4v2b0n8m6k4j2h0g8f6d4s2a0p8o6i4u2y0t8r6e4w2q0=="; // wrong
    let real_sig_hex = "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b";
    let real_sig_bytes: Vec<u8> = (0..real_sig_hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&real_sig_hex[i..i + 2], 16).unwrap())
        .collect();
    let real_sig_b64 = std::process::Command::new("sh")
        .args(["-c", "openssl base64 -A"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(&real_sig_bytes)?;
            c.wait_with_output()
        })
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap();

    let tmp = std::env::temp_dir().join("appcycle_test_ed25519_empty.bin");
    std::fs::write(&tmp, b"").unwrap();
    assert!(crate::update_verify::verify_ed25519_file(&tmp, pk_b64, &real_sig_b64).is_ok());
    assert!(crate::update_verify::verify_ed25519_file(&tmp, pk_b64, sig_b64).is_err());

    std::fs::write(&tmp, b"tampered").unwrap();
    assert!(crate::update_verify::verify_ed25519_file(&tmp, pk_b64, &real_sig_b64).is_err());
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn test_verify_sha256_hex_matches_and_rejects_tamper() {
    let tmp = std::env::temp_dir().join("appcycle_test_sha256.bin");
    std::fs::write(&tmp, b"hello appcycle").unwrap();
    let out = std::process::Command::new("shasum")
        .args(["-a", "256", tmp.to_str().unwrap()])
        .output()
        .unwrap();
    let real_hex = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .to_uppercase();
    assert!(crate::update_verify::verify_sha256_hex(&tmp, &real_hex).is_ok());
    assert!(crate::update_verify::verify_sha256_hex(&tmp, &"0".repeat(64)).is_err());
    assert!(crate::update_verify::verify_sha256_hex(&tmp, "short").is_err());
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn test_extract_pkg_team_id_from_pkgutil_output() {
    let out = r#"
Package "AdGuardInstaller.pkg":
   Status: signed by a developer certificate issued by Apple for distribution
   Notarization: trusted by the Apple notary service
   Signed with a trusted timestamp on: 2026-12-01 10:00:00 +0000
   Certificate Chain:
    1. Developer ID Installer: Adguard Software Limited (TC3Q7MAJXF)
       Expires: 2028-02-01 22:12:15 +0000
    2. Developer ID Certification Authority
"#;
    assert_eq!(
        crate::update_verify::extract_pkg_team_id_from_output(out).as_deref(),
        Some("TC3Q7MAJXF")
    );
    assert_eq!(
        crate::update_verify::extract_pkg_team_id_from_output("Status: unsigned"),
        None
    );
}

#[test]
fn test_parse_appcast_extracts_ed_signature() {
    let xml = r#"
<rss><channel><item>
  <title>Version 2.0</title>
  <enclosure url="https://example.com/App-2.0.zip"
             sparkle:shortVersionString="2.0"
             sparkle:edSignature="ABCDEF1234==" />
</item></channel></rss>
"#;
    let (ver, url, ed_sig) = crate::sparkle::parse_appcast_latest_with_sig(xml).unwrap();
    assert_eq!(ver, "2.0");
    assert_eq!(url.as_deref(), Some("https://example.com/App-2.0.zip"));
    assert_eq!(ed_sig.as_deref(), Some("ABCDEF1234=="));
}

#[test]
fn test_electron_missing_sha512_rejected_when_required() {
    let tmp = std::env::temp_dir().join("appcycle_test_req_sha512.bin");
    let app_dir = std::env::temp_dir().join("appcycle_test_dummy_no_key.app");
    std::fs::write(&tmp, b"abc").unwrap();
    let _ = std::fs::create_dir_all(&app_dir);
    let spec = crate::update_verify::UpdateVerifySpec {
        expected_sha512: None,
        expected_sha256: None,
        expected_ed_signature: None,
        require_sha512: true,
    };
    let res =
        crate::update_verify::verify_update_package_integrity(&tmp, &app_dir, &spec, |_, _| {});
    assert!(res.is_err());
    assert!(res.unwrap_err().contains("SHA-512"));
    let _ = std::fs::remove_file(&tmp);
    let _ = std::fs::remove_dir_all(&app_dir);
}

#[test]
fn test_is_protected_path_case_insensitive_and_symlink() {
    assert!(crate::trash::is_protected_path(Path::new(
        "/system/Library/CoreServices"
    )));
    assert!(crate::trash::is_protected_path(Path::new(
        "/applications/safari.app"
    )));
    assert!(crate::trash::is_protected_path(Path::new("/etc/hosts")));

    let link = std::env::temp_dir().join("appcycle_test_sys_link");
    let _ = std::fs::remove_file(&link);
    if std::os::unix::fs::symlink("/System/Library", &link).is_ok() {
        assert!(crate::trash::is_protected_path(&link));
        let _ = std::fs::remove_file(&link);
    }
}

#[test]
fn test_cleanup_path_prefix_boundary_and_symlink_target() {
    assert!(!crate::cleanup::is_safe_cleanup_path(
        "~/Library/Logs_evil/foo"
    ));
    assert!(!crate::cleanup::is_safe_cleanup_path(
        "~/go/pkg/mod_backup/x"
    ));
    assert!(!crate::cleanup::is_safe_cleanup_path("~/Downloads"));
    assert!(crate::cleanup::is_safe_cleanup_path("~/Library/Logs/MyApp"));
    assert!(crate::cleanup::is_safe_cleanup_path("~/Downloads/test.dmg"));

    if let Some(home) = crate::fs_utils::home_dir() {
        let dl = home.join("Downloads");
        let _ = std::fs::create_dir_all(&dl);
        let link = dl.join("appcycle_sec_test_symlink.dmg");
        let _ = std::fs::remove_file(&link);
        if std::os::unix::fs::symlink("/etc/hosts", &link).is_ok() {
            assert!(!crate::cleanup::is_safe_cleanup_target(
                "~/Downloads/appcycle_sec_test_symlink.dmg"
            ));
            let _ = std::fs::remove_file(&link);
        }
    }
}

#[test]
fn test_is_valid_brew_package_name_blocks_flags() {
    assert!(crate::homebrew::is_valid_brew_package_name("python@3.12"));
    assert!(crate::homebrew::is_valid_brew_package_name(
        "homebrew/cask/raycast"
    ));
    assert!(!crate::homebrew::is_valid_brew_package_name("--force"));
    assert!(!crate::homebrew::is_valid_brew_package_name("-v"));
    assert!(!crate::homebrew::is_valid_brew_package_name("../evil"));
    assert!(!crate::homebrew::is_valid_brew_package_name("foo;id"));
}

#[test]
fn test_is_valid_launchd_label_and_open_https_only() {
    assert!(crate::startup::is_valid_launchd_label("com.example.agent"));
    assert!(!crate::startup::is_valid_launchd_label("-bad"));
    assert!(!crate::startup::is_valid_launchd_label("a;rm -rf /"));
    assert!(!crate::startup::is_valid_launchd_label(""));

    assert!(crate::update_verify::open_https_url("http://example.com").is_err());
    assert!(crate::update_verify::open_https_url("file:///etc/passwd").is_err());
    assert!(crate::update_verify::open_store_url("javascript:alert(1)").is_err());
}

#[test]
fn test_autostart_plist_escapes_xml_special_chars() {
    let weird = "/Applications/My & <App> \"Test\"/Contents/MacOS/App";
    let xml = crate::autostart::build_login_agent_plist(weird);
    let parsed = plist::Value::from_reader_xml(xml.as_bytes()).unwrap();
    let args = parsed
        .as_dictionary()
        .unwrap()
        .get("ProgramArguments")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(args[0].as_string(), Some(weird));
}

#[test]
fn test_is_protected_path_blocks_top_level_dirs() {
    assert!(crate::trash::is_protected_path(Path::new("/Applications")));
    assert!(crate::trash::is_protected_path(Path::new("/Library/")));
    assert!(crate::trash::is_protected_path(Path::new("/Users")));
    assert!(!crate::trash::is_protected_path(Path::new(
        "/Applications/Foo.app"
    )));
    if let Some(home) = crate::fs_utils::home_dir() {
        assert!(crate::trash::is_protected_path(&home));
        assert!(crate::trash::is_protected_path(&home.join("Downloads")));
        assert!(!crate::trash::is_protected_path(
            &home.join("Downloads/test.dmg")
        ));
    }
}

#[test]
fn test_is_safe_residual_target_blocks_ssh_and_documents() {
    assert!(!crate::cleanup::is_safe_residual_target("~/.ssh/id_rsa"));
    assert!(!crate::cleanup::is_safe_residual_target(
        "~/Documents/secret.txt"
    ));
    assert!(!crate::cleanup::is_safe_residual_target(
        "/Library/Caches/com.apple.Safari"
    ));
    assert!(crate::cleanup::is_safe_residual_target(
        "~/Library/LaunchAgents/com.example.foo.plist"
    ));
    assert!(crate::cleanup::is_safe_residual_target(
        "/Library/Caches/com.example.foo"
    ));
}

#[test]
fn test_startup_plist_rejects_control_chars_and_apple_filename() {
    let Some(home) = crate::fs_utils::home_dir() else {
        return;
    };
    let agents = home.join("Library/LaunchAgents");
    assert!(!is_allowed_startup_plist(
        &agents.join("com.apple.foo.plist")
    ));
    assert!(!is_allowed_startup_plist(&agents.join("bad\nname.plist")));
    assert!(!is_allowed_startup_plist(&agents.join("-flag.plist")));
}

#[test]
fn test_create_secure_temp_dir_exclusive_and_0700() {
    use std::os::unix::fs::PermissionsExt;
    let d1 = crate::update_verify::create_secure_temp_dir("appcycle-sec-tmp").unwrap();
    let d2 = crate::update_verify::create_secure_temp_dir("appcycle-sec-tmp").unwrap();
    assert_ne!(d1, d2);
    let mode = std::fs::metadata(&d1).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
    let _ = std::fs::remove_dir_all(&d1);
    let _ = std::fs::remove_dir_all(&d2);
}

#[test]
fn test_bundle_relative_name_rejects_traversal_and_abs() {
    assert!(crate::icon::is_safe_bundle_relative_name("AppIcon.icns"));
    assert!(!crate::icon::is_safe_bundle_relative_name("/etc/passwd"));
    assert!(!crate::icon::is_safe_bundle_relative_name("../secret.icns"));
    assert!(!crate::icon::is_safe_bundle_relative_name("sub/icon.icns"));
    assert!(!crate::icon::is_safe_bundle_relative_name(".hidden"));
}

#[test]
fn test_unique_dest_path_avoids_dangling_symlink() {
    let dir = std::env::temp_dir().join("appcycle_test_dangling_link");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let link = dir.join("update.pkg");
    let _ = std::os::unix::fs::symlink("/nonexistent/target.pkg", &link);
    let safe = unique_dest_path(&dir, "update.pkg");
    assert_ne!(safe, link);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_cleanup_blocks_system_configuration_and_apple_support() {
    assert!(!crate::cleanup::is_safe_residual_target(
        "/Library/Preferences/SystemConfiguration/preferences.plist"
    ));
    assert!(!crate::cleanup::is_safe_residual_target(
        "/Library/Application Support/Apple/foo"
    ));
    assert!(!crate::cleanup::is_safe_residual_target(
        "~/Library/Preferences/.GlobalPreferences.plist"
    ));
}

#[test]
fn test_electron_yml_does_not_cross_bind_top_level_sha512() {
    let yml = "\
version: 2.0.0
files:
  - url: app-2.0.0-arm64.zip
path: app-2.0.0-x64.zip
sha512: TOPLEVEL_HASH==
";
    let (ver, dl, sha) =
        parse_latest_mac_yml_with_sha512(yml, "https://example.com/releases").unwrap();
    assert_eq!(ver, "2.0.0");
    assert_eq!(
        dl.as_deref(),
        Some("https://example.com/releases/app-2.0.0-arm64.zip")
    );
    assert!(sha.is_none());
}

#[test]
fn test_sparkle_appcast_attr_boundary_and_single_quotes() {
    let xml = r#"
<rss><channel>
  <itemFoo><enclosure url="https://evil.example.com/bad.zip" sparkle:version="9.9.9" /></itemFoo>
  <item>
    <enclosure custom:url="https://wrong.example.com/x.zip"
               url='https://good.example.com/App-2.1.zip'
               sparkle:shortVersionString='2.1'
               sparkle:edSignature='SIGOK==' />
  </item>
</channel></rss>
"#;
    let (ver, url, ed_sig) = crate::sparkle::parse_appcast_latest_with_sig(xml).unwrap();
    assert_eq!(ver, "2.1");
    assert_eq!(url.as_deref(), Some("https://good.example.com/App-2.1.zip"));
    assert_eq!(ed_sig.as_deref(), Some("SIGOK=="));
}

#[test]
fn test_is_valid_github_repo_blocks_traversal_and_query() {
    assert!(crate::discover::is_valid_github_repo("Jiabinone/AppCycle"));
    assert!(!crate::discover::is_valid_github_repo(
        "owner/repo?per_page=1"
    ));
    assert!(!crate::discover::is_valid_github_repo("../a/b"));
    assert!(!crate::discover::is_valid_github_repo("a/b/c"));
    assert!(!crate::discover::is_valid_github_repo("owner/"));
}

#[test]
fn test_verify_zip_uncompressed_size_on_small_zip() {
    let dir = crate::update_verify::create_secure_temp_dir("appcycle-zip-test").unwrap();
    let payload = dir.join("hello.txt");
    let zip_path = dir.join("hello.zip");
    std::fs::write(&payload, b"hello zip").unwrap();
    let ok = std::process::Command::new("/usr/bin/ditto")
        .args(["-c", "-k"])
        .arg(&payload)
        .arg(&zip_path)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    assert!(crate::update_verify::verify_zip_uncompressed_size(&zip_path).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}
