use super::*;
use appcycle_core::startup::audit::StartupPlistInspection;

fn tail(
    path: &str,
    status: LogTailStatus,
    lines: Vec<&str>,
    size: u64,
    truncated: bool,
) -> LaunchdLogTail {
    LaunchdLogTail {
        path: path.into(),
        status,
        lines: lines.into_iter().map(str::to_string).collect(),
        file_size_bytes: size,
        truncated,
    }
}

#[test]
fn drawer_state_handles_toggle_loading_refresh_and_smart_default_tab() {
    let key = "~/Library/LaunchAgents/com.appcycle.test-inspector-drawer.plist";
    assert!(
        !is_inspector_expanded(key)
            && toggle_inspector_expanded(key)
            && is_inspector_expanded(key)
            && !toggle_inspector_expanded(key)
    );
    assert!(
        begin_inspect_load(key, false)
            && is_inspector_loading(key)
            && !begin_inspect_load(key, false)
            && !begin_inspect_load(key, true)
    );

    let inspection = StartupPlistInspection {
        label: "com.example.agent".into(),
        path: key.into(),
        command_line: Some("/usr/local/bin/agent".into()),
        run_at_load: Some(true),
        keep_alive: Some("true".into()),
        start_interval_secs: None,
        start_calendar_interval: None,
        working_directory: Some("/tmp".into()),
        stdout_path: Some("/tmp/out.log".into()),
        stderr_path: Some("/tmp/err.log".into()),
        xml_excerpt: "<plist/>".into(),
    };
    let snap = StartupDetailSnapshot {
        inspection,
        stdout_tail: Some(tail("/tmp/out.log", LogTailStatus::Ok, vec![], 0, false)),
        stderr_tail: Some(tail(
            "/tmp/err.log",
            LogTailStatus::Ok,
            vec!["fatal error"],
            12,
            false,
        )),
    };
    finish_inspect_load(key, Ok(snap.clone()));
    assert!(!is_inspector_loading(key) && inspector_cached_result(key) == Some(Ok(snap)));
    assert_eq!(active_log_tab(key), LogStreamTab::Stderr);

    set_active_log_tab(key, LogStreamTab::Stdout);
    assert_eq!(active_log_tab(key), LogStreamTab::Stdout);
    assert!(!begin_inspect_load(key, false) && begin_inspect_load(key, true));
    finish_inspect_load(key, Err("temp failure".into()));
    assert_eq!(active_log_tab(key), LogStreamTab::Stdout);
}

#[test]
fn bilingual_log_helpers_cover_all_statuses() {
    let missing = tail(
        "~/Library/Logs/missing.log",
        LogTailStatus::NotFound,
        vec![],
        0,
        false,
    );
    assert_eq!(log_tab_chip_suffix(Some(&missing), Locale::ZhHans), "缺失");
    assert_eq!(log_tab_chip_suffix(Some(&missing), Locale::En), "Missing");
    assert!(revealable_log_path(Some(&missing)).is_none());
    assert!(
        log_status_message(Some(&missing), LogStreamTab::Stdout, Locale::ZhHans)
            .contains("尚未生成")
    );

    let ok_trunc = tail(
        "~/Library/Logs/app.log",
        LogTailStatus::Ok,
        vec!["ready"],
        2048,
        true,
    );
    assert_eq!(
        revealable_log_path(Some(&ok_trunc)).as_deref(),
        Some("~/Library/Logs/app.log")
    );
    assert!(
        log_meta_caption(Some(&ok_trunc), Locale::ZhHans)
            .is_some_and(|c| c.contains("仅显示末尾 40 行"))
    );
    assert!(
        log_meta_caption(Some(&ok_trunc), Locale::En)
            .is_some_and(|c| c.contains("showing last 40 lines"))
    );

    let unsafe_tail = tail("/tmp/link.log", LogTailStatus::UnsafePath, vec![], 0, false);
    assert!(
        log_status_message(Some(&unsafe_tail), LogStreamTab::Stderr, Locale::En)
            .contains("safety policy")
    );
}
