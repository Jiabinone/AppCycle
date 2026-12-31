use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::admin_session::*;
use crate::fs_utils::{decode_base64, encode_base64};

#[test]
fn osascript_real_socket_handshake_auth_and_lock_cleanup() {
    assert_eq!(encode_base64(b"hello"), "aGVsbG8=");
    assert_eq!(encode_base64(b"AppCycle!"), "QXBwQ3ljbGUh");
    let (uid, gid) = current_uid_gid().expect("uid/gid");
    let pid = std::process::id();
    let (session_dir, sock_path, token_path, token) =
        prepare_session_dir(uid).expect("prepare_session_dir");
    assert!(sock_path.to_string_lossy().len() < 100);

    // 故意注入 PERL5OPT 恶意开关，验证 env -i + sanitized_osascript_command 完全免疫环境注入
    let apple_script = build_launch_applescript(&session_dir, pid, uid, gid, 60, false);
    let out = sanitized_osascript_command()
        .env("PERL5OPT", "-e")
        .env("PERL5LIB", "/tmp/nonexistent_evil_inc")
        .arg("-e")
        .arg(&apple_script)
        .output()
        .expect("run osascript");
    assert!(
        out.status.success(),
        "osascript failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let mut ready = false;
    for _ in 0..200 {
        if sock_path.exists()
            && send_session_command_expect_uid(&sock_path, &token, "PING", uid).is_ok()
        {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(ready, "helper socket should bind and pass PING handshake");
    assert!(!token_path.exists());

    // 若要求对端必须是 uid=0（生产默认值），当非 root 测试进程冒充服务端时必须在发送 token 前被拒绝
    if uid != 0 {
        assert!(send_session_command_expect_uid(&sock_path, &token, "PING", 0).is_err());
    }

    // 错误 token 必须被拒绝
    assert!(send_session_command_expect_uid(&sock_path, &"0".repeat(64), "PING", uid).is_err());

    // 非白名单/com.apple 必须被 Perl 端二次拒绝
    assert!(
        send_session_command_expect_uid(
            &sock_path,
            &token,
            "REMOVE\tcom.apple.test\t/Library/LaunchDaemons/com.apple.test.plist",
            uid
        )
        .is_err()
    );
    assert!(
        send_session_command_expect_uid(&sock_path, &token, "REMOVE\tbad\t/tmp/evil.plist", uid)
            .is_err()
    );

    // REMOVE_EXT 必须拒绝非白名单目录、穿越路径、非法后缀与 com.apple.*
    assert!(
        send_session_command_expect_uid(
            &sock_path,
            &token,
            "REMOVE_EXT\t/Applications/Foo.app",
            uid
        )
        .is_err()
    );
    assert!(
        send_session_command_expect_uid(
            &sock_path,
            &token,
            "REMOVE_EXT\t/Library/QuickLook/com.apple.test.qlgenerator",
            uid
        )
        .is_err()
    );
    assert!(
        send_session_command_expect_uid(
            &sock_path,
            &token,
            "REMOVE_EXT\t/Library/QuickLook/../etc",
            uid
        )
        .is_err()
    );
    assert!(
        send_session_command_expect_uid(
            &sock_path,
            &token,
            "REMOVE_EXT\t/Library/QuickLook/bad.plist",
            uid
        )
        .is_err()
    );
    assert!(send_session_command_expect_uid(&sock_path, &token, "DUMP_BTM\textra", uid).is_err());
    assert!(send_session_command_expect_uid(&sock_path, &token, "RESET_BTM", uid).is_err());
    assert!(send_session_command_expect_uid(&sock_path, &token, "RESET_BTM\textra", uid).is_err());
    assert_eq!(decode_base64("aGVsbG8=").ok(), Some(b"hello".to_vec()));
    assert!(decode_base64("!!!").is_err());

    assert!(send_session_command_expect_uid(&sock_path, &token, "LOCK", uid).is_ok());
    for _ in 0..200 {
        if !session_dir.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!sock_path.exists());
    assert!(!session_dir.exists());
}

#[test]
fn non_privileged_helper_expires_after_idle_timeout() {
    let ttl: u64 = if std::env::var_os("APPCYCLE_TEST_FULL_TTL").is_some() {
        300
    } else {
        2
    };
    let (uid, gid) = current_uid_gid().unwrap();
    let (dir, socket, token_path, token) = prepare_session_dir(uid).unwrap();
    let script_b64 = encode_base64(crate::admin_helper_script::helper_perl_source().as_bytes());
    let start = Instant::now();
    let out = Command::new("/usr/bin/env")
        .args([
            "-i",
            "PATH=/usr/bin:/bin:/usr/sbin:/sbin",
            "/usr/bin/perl",
            "-e",
            DAEMON_PERL_BOOTSTRAP,
            &script_b64,
            dir.to_str().unwrap(),
            &std::process::id().to_string(),
            &uid.to_string(),
            &gid.to_string(),
            &ttl.to_string(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let mut ping_ok = false;
    while start.elapsed() < Duration::from_secs(2) {
        if socket.exists() && send_session_command_expect_uid(&socket, &token, "PING", uid).is_ok()
        {
            ping_ok = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(ping_ok);
    assert!(!token_path.exists());
    while dir.exists() && start.elapsed() < Duration::from_secs(ttl + 3) {
        std::thread::sleep(Duration::from_millis(15));
    }
    // Perl `time()` has 1s integer granularity, so `now - last_active >= ttl`
    // is only guaranteed to take strictly more than `(ttl - 1)` seconds.
    assert!(start.elapsed() >= Duration::from_millis(ttl.saturating_sub(1).saturating_mul(900)));
    assert!(!socket.exists() && !dir.exists());
}

#[test]
fn ensure_private_dir_rejects_symlink_without_chmod() {
    let (uid, _) = current_uid_gid().expect("uid");
    let tmp = std::env::temp_dir().join(format!("appcycle_symlink_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let real_target = tmp.join("real_target");
    let link_path = tmp.join("ac_r_link");
    std::fs::create_dir_all(&real_target).expect("mkdir target");
    std::fs::set_permissions(&real_target, std::fs::Permissions::from_mode(0o755))
        .expect("chmod 755");
    std::os::unix::fs::symlink(&real_target, &link_path).expect("symlink");

    assert!(ensure_private_dir_0700(&link_path, uid).is_err());
    let target_mode = std::fs::metadata(&real_target).expect("meta").mode() & 0o777;
    assert_eq!(
        target_mode, 0o755,
        "symlink target mode must remain untouched"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn remaining_secs_is_lock_free_while_session_mutex_held() {
    let _guard = test_hold_session_mutex();
    test_publish_expires_at(Instant::now() + Duration::from_secs(120));
    let rem = admin_session_remaining_secs();
    assert!(rem.is_some() && rem.unwrap_or(0) > 0);
    test_clear_expires_at();
    assert_eq!(admin_session_remaining_secs(), None);
}
