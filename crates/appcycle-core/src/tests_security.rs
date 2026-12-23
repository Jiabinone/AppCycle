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
