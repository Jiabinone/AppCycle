use std::path::Path;

use ed25519_dalek::{Signer, SigningKey};

use crate::self_update::{
    is_trusted_github_asset_url, is_trusted_release_html_url, parse_latest_release_json,
    parse_sha256_file_content, resolve_updatable_bundle_from_exe,
};
use crate::update_verify::verify_ed25519_file;

#[test]
fn test_parse_latest_release_json_valid_and_downgrade_blocked() {
    let raw = r###"{
      "tag_name": "v0.1.5",
      "draft": false,
      "prerelease": false,
      "body": "## 更新日志\n- 支持应用内自更新",
      "html_url": "https://github.com/Jiabinone/AppCycle/releases/tag/v0.1.5",
      "assets": [
        {
          "name": "AppCycle-0.1.5-arm64-macos.zip",
          "browser_download_url": "https://github.com/Jiabinone/AppCycle/releases/download/v0.1.5/AppCycle-0.1.5-arm64-macos.zip"
        },
        {
          "name": "AppCycle-0.1.5-arm64-macos.zip.sha256",
          "browser_download_url": "https://github.com/Jiabinone/AppCycle/releases/download/v0.1.5/AppCycle-0.1.5-arm64-macos.zip.sha256"
        },
        {
          "name": "AppCycle-0.1.5-arm64-macos.zip.sig",
          "browser_download_url": "https://github.com/Jiabinone/AppCycle/releases/download/v0.1.5/AppCycle-0.1.5-arm64-macos.zip.sig"
        }
      ]
    }"###;

    let rel = parse_latest_release_json(raw, "0.1.4")
        .expect("should parse")
        .expect("should detect newer");
    assert_eq!(rel.version, "0.1.5");
    assert!(rel.supports_verified_in_place_update());
    assert!(rel.sha256_url.is_some());
    assert!(rel.sig_url.is_some());

    // 同版本或更老版本必须返回 None（严禁降级）
    assert!(
        parse_latest_release_json(raw, "0.1.5")
            .expect("same")
            .is_none()
    );
    assert!(
        parse_latest_release_json(raw, "0.2.0")
            .expect("newer local")
            .is_none()
    );
}

#[test]
fn test_parse_latest_release_rejects_untrusted_urls_and_skips_prerelease() {
    let prerelease = r#"{
      "tag_name": "v0.2.0-rc1",
      "draft": false,
      "prerelease": true,
      "html_url": "https://github.com/Jiabinone/AppCycle/releases/tag/v0.2.0-rc1",
      "assets": []
    }"#;
    assert!(
        parse_latest_release_json(prerelease, "0.1.4")
            .expect("prerelease skipped")
            .is_none()
    );

    let evil = r#"{
      "tag_name": "v0.1.5",
      "draft": false,
      "prerelease": false,
      "html_url": "https://github.com/Jiabinone/AppCycle/releases/tag/v0.1.5",
      "assets": [
        {
          "name": "AppCycle-0.1.5-arm64-macos.zip",
          "browser_download_url": "https://evil.example.com/AppCycle-0.1.5-arm64-macos.zip"
        }
      ]
    }"#;
    assert!(parse_latest_release_json(evil, "0.1.4").is_err());

    assert!(is_trusted_github_asset_url(
        "https://github.com/Jiabinone/AppCycle/releases/download/v0.1.5/a.zip"
    ));
    assert!(is_trusted_github_asset_url(
        "https://objects.githubusercontent.com/github-production-release-asset/foo"
    ));
    assert!(!is_trusted_github_asset_url(
        "http://github.com/Jiabinone/AppCycle/a.zip"
    ));
    assert!(!is_trusted_release_html_url(
        "https://github.com/other/repo/releases/tag/v1.0.0"
    ));
}

#[test]
fn test_parse_sha256_and_bundle_path_guards() {
    let valid_sha = "2677f76138f80570b8439c3459258eca0914074b42a5220e447698049281718a  AppCycle-0.1.4-arm64-macos.zip\n";
    assert_eq!(
        parse_sha256_file_content(valid_sha).as_deref(),
        Some("2677f76138f80570b8439c3459258eca0914074b42a5220e447698049281718a")
    );
    assert!(parse_sha256_file_content("not-a-sha").is_none());

    // 开发目录 target/debug 与 dist/ 必须拒绝原地自更新
    assert!(
        resolve_updatable_bundle_from_exe(Path::new(
            "/Users/demo/work/AppCycle/target/debug/appcycle"
        ))
        .is_none()
    );
    assert!(
        resolve_updatable_bundle_from_exe(Path::new(
            "/Users/demo/work/AppCycle/dist/AppCycle.app/Contents/MacOS/AppCycle"
        ))
        .is_none()
    );
}

#[test]
fn test_ed25519_self_update_signature_roundtrip() {
    let seed = [7u8; 32];
    let sk = SigningKey::from_bytes(&seed);
    let pk_bytes = sk.verifying_key().to_bytes();

    let dir = crate::update_verify::create_secure_temp_dir("appcycle-selfupd-sig").unwrap();
    let payload = dir.join("release.zip");
    let data = b"fake-appcycle-release-zip-bytes";
    std::fs::write(&payload, data).unwrap();
    let sig = sk.sign(data).to_bytes();

    // 使用与 appcycle-sign 相同的 Base64 编码验证客户端 verify_ed25519_file 100% 互通
    let b64 = |bytes: &[u8]| -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in bytes.chunks(3) {
            let n = ((c[0] as u32) << 16)
                | ((c.get(1).copied().unwrap_or(0) as u32) << 8)
                | (c.get(2).copied().unwrap_or(0) as u32);
            s.push(T[((n >> 18) & 63) as usize] as char);
            s.push(T[((n >> 12) & 63) as usize] as char);
            s.push(if c.len() > 1 {
                T[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            s.push(if c.len() > 2 {
                T[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        s
    };

    let pk_b64 = b64(&pk_bytes);
    let sig_b64 = b64(&sig);
    assert!(verify_ed25519_file(&payload, &pk_b64, &sig_b64).is_ok());

    std::fs::write(&payload, b"tampered-bytes").unwrap();
    assert!(verify_ed25519_file(&payload, &pk_b64, &sig_b64).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn release_gate_rejects_incomplete_or_mismatched_artifacts() {
    use crate::self_update::verify_release_artifacts;
    use std::fs;
    let dir = crate::update_verify::create_secure_temp_dir("release-gate").unwrap();
    let zip = dir.join("Demo.zip");
    let sha = zip.with_extension("zip.sha256");
    let sig = zip.with_extension("zip.sig");
    fs::write(&zip, b"abc").unwrap();
    let verify = || verify_release_artifacts(&zip, "1.0").unwrap_err();
    assert!(verify().contains(".sha256"));
    let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fs::write(&sha, format!("{digest}  Demo.zip\n")).unwrap();
    assert!(verify().contains(".sig"));
    fs::write(&sig, "invalid").unwrap();
    assert!(verify().contains("edSignature"));
    fs::write(&zip, b"changed").unwrap();
    assert!(verify().contains("SHA-256"));
    fs::write(&sha, format!("{digest}  Other.zip\n")).unwrap();
    assert!(verify().contains("文件名"));
    fs::remove_file(&sig).unwrap();
    std::os::unix::fs::symlink(&sha, &sig).unwrap();
    assert!(verify().contains("类型或大小"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sparkle_public_ed_key_allows_cask_sha256_but_rejects_unsigned_without_digest() {
    use crate::update_verify::{UpdateVerifySpec, verify_update_package_integrity};
    use std::fs;

    let dir = crate::update_verify::create_secure_temp_dir("edkey-cask-sha256").unwrap();
    let app = dir.join("VMPal.app");
    fs::create_dir_all(app.join("Contents")).unwrap();
    fs::write(
        app.join("Contents/Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>com.tableplus.VMPal</string>
  <key>SUPublicEDKey</key><string>YgOe15pkgXV0xxPbMgyl8C//gU3vl48M7xDYTW0w2BM=</string>
</dict></plist>"#,
    )
    .unwrap();

    let pkg = dir.join("VMPal.dmg");
    fs::write(&pkg, b"abc").unwrap();
    let sha256_abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    // 1. 既无 sparkle:edSignature 又无强摘要 -> 严格拒绝
    let no_digest = UpdateVerifySpec::default();
    let err = verify_update_package_integrity(&pkg, &app, &no_digest, |_, _| {}).unwrap_err();
    assert!(err.contains("SUPublicEDKey"));

    // 2. Homebrew Cask API 提供匹配的 SHA-256 -> 放行并完成 SHA-256 校验
    let with_sha256 = UpdateVerifySpec {
        expected_sha256: Some(sha256_abc.into()),
        ..Default::default()
    };
    assert!(verify_update_package_integrity(&pkg, &app, &with_sha256, |_, _| {}).is_ok());

    // 3. SHA-256 不匹配 -> 严格拒绝
    let bad_sha256 = UpdateVerifySpec {
        expected_sha256: Some("0".repeat(64)),
        ..Default::default()
    };
    assert!(verify_update_package_integrity(&pkg, &app, &bad_sha256, |_, _| {}).is_err());

    let _ = fs::remove_dir_all(dir);
}
