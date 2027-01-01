use super::*;
use appcycle_core::proc_ffi::PortProtocol;
use appcycle_core::runtime::sleep_blockers::{SleepBlockerCategory, SleepBlockerItem};

fn s(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_string()).collect()
}

fn mk_port(port: u16, bind_addr: &str, pid: u32, is_protected: bool) -> ListeningPortItem {
    ListeningPortItem {
        port,
        protocol: PortProtocol::Tcp,
        bind_addr: bind_addr.to_string(),
        pid,
        start_tvsec: 100,
        process_name: format!("dev-{pid}"),
        exe_path: format!("/usr/local/bin/dev-{pid}"),
        icon_png_path: None,
        icon_text: "D".to_string(),
        icon_color: 0,
        project_cwd: Some("/tmp/proj".to_string()),
        host_family_name: None,
        host_app_id: None,
        footprint_bytes: 4096,
        is_protected,
    }
}

#[test]
fn single_port_release_uses_preview_scope_and_selects_each_process_once() {
    let ports = vec![
        mk_port(3000, "127.0.0.1", 101, false),
        mk_port(3000, "::1", 101, false),
        mk_port(3000, "0.0.0.0", 202, false),
        mk_port(3000, "192.168.1.10", 303, false),
        mk_port(8080, "::", 404, false),
    ];
    let pids = |args: &[&str]| {
        let opts = parse_ports_options(&s(args), false, Locale::En).expect("valid args");
        scoped_ports(ports.clone(), opts)
            .into_iter()
            .map(|item| item.pid)
            .collect::<Vec<_>>()
    };
    assert_eq!(pids(&["3000", "--loopback"]), [101, 101]);
    assert_eq!(pids(&["3000", "--loopback", "--force"]), [101]);
    assert_eq!(pids(&["3000", "--exposed", "--kill"]), [202, 303]);
    assert_eq!(pids(&[":3000", "--kill"]), [101, 202, 303]);
    assert!(pids(&["8080", "--loopback", "--kill"]).is_empty());
}

#[test]
fn single_port_filters_bindings_before_grouping_by_process_identity() {
    let opts = parse_ports_options(&s(&["80", "--exposed", "--kill"]), false, Locale::En)
        .expect("valid release");
    let mut reused = mk_port(80, "::", 202, false);
    reused.start_tvsec = 200;
    let ports = vec![
        mk_port(80, "::1", 202, false),
        mk_port(80, "0.0.0.0", 202, false),
        reused,
    ];
    let selected = scoped_ports(ports, opts);
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[0].bind_addr, "0.0.0.0");
    assert_eq!(selected[1].start_tvsec, 200);
}

#[test]
fn parse_ports_options_covers_exposure_markdown_and_release_dev() {
    let exposed = parse_ports_options(&s(&["--exposed", "--markdown"]), false, Locale::En)
        .expect("exposed+markdown");
    assert_eq!(exposed.exposure_filter, PortExposureFilter::LanExposedOnly);
    assert!(exposed.as_markdown);

    let loopback = parse_ports_options(
        &s(&[":3000", "--loopback", "--json"]),
        false,
        Locale::ZhHans,
    )
    .expect("loopback+port");
    assert_eq!(loopback.target_port, Some(3000));
    assert_eq!(loopback.exposure_filter, PortExposureFilter::LoopbackOnly);
    assert!(loopback.as_json);

    let batch = parse_ports_options(
        &s(&["--release-dev", "--yes", "--force", "--exposed"]),
        false,
        Locale::En,
    )
    .expect("release-dev");
    assert!(batch.release_dev && batch.yes && batch.force);
    assert_eq!(batch.exposure_filter, PortExposureFilter::LanExposedOnly);
}

#[test]
fn parse_ports_options_rejects_conflicts_and_unsafe_release_dev() {
    assert_eq!(
        parse_ports_options(&s(&["--exposed", "--loopback"]), false, Locale::En).unwrap_err(),
        i18n_cli::err_ports_exposure_conflict(Locale::En)
    );
    assert_eq!(
        parse_ports_options(&s(&["--json", "--markdown"]), false, Locale::ZhHans).unwrap_err(),
        i18n_cli::err_doctor_conflicting_formats(Locale::ZhHans)
    );
    assert_eq!(
        parse_ports_options(&s(&["--markdown"]), true, Locale::En).unwrap_err(),
        i18n_cli::err_doctor_conflicting_formats(Locale::En)
    );
    assert_eq!(
        parse_ports_options(&s(&["--release-dev"]), false, Locale::En).unwrap_err(),
        i18n_cli::err_ports_release_dev_needs_yes(Locale::En)
    );
    assert_eq!(
        parse_ports_options(&s(&["--release-dev", "--yes", "3000"]), false, Locale::En)
            .unwrap_err(),
        i18n_cli::err_ports_release_dev_conflict(Locale::En)
    );
    assert_eq!(
        parse_ports_options(
            &s(&["--release-dev", "--yes", "--kill"]),
            false,
            Locale::ZhHans
        )
        .unwrap_err(),
        i18n_cli::err_ports_release_dev_conflict(Locale::ZhHans)
    );
    assert_eq!(
        parse_ports_options(&s(&["--kill"]), false, Locale::En).unwrap_err(),
        i18n_cli::err_ports_kill_needs_port(Locale::En)
    );
    assert_eq!(
        run_cli_ports_ext(&s(&["--release-dev"]), false),
        ExitCode::FAILURE
    );
}

#[test]
fn format_ports_text_and_markdown_render_exposure_tags_and_summaries() {
    let ports = vec![
        mk_port(3000, "127.0.0.1", 101, false),
        mk_port(5173, "0.0.0.0", 202, false),
        mk_port(8080, "192.168.1.10", 303, true),
    ];
    let zh = format_ports_text(&ports, None, PortExposureFilter::All, Locale::ZhHans);
    assert!(zh.contains("Loopback") && zh.contains("LAN 0.0.0.0") && zh.contains("LAN Bind"));
    assert!(
        zh.contains("总数 3") && zh.contains("局域网暴露 2") && zh.contains("可安全释放进程 2")
    );

    let en = format_ports_text(&ports, None, PortExposureFilter::All, Locale::En);
    assert!(
        en.contains("3 total")
            && en.contains("2 LAN-exposed")
            && en.contains("2 releasable processes")
    );
    assert!(
        format_ports_text(&[], None, PortExposureFilter::LanExposedOnly, Locale::En)
            .contains("exposure filter")
    );
    assert!(format_ports_markdown(&ports, Locale::En).contains("| :5173 |"));
}

#[test]
fn format_sleep_blockers_text_and_batch_json_work_in_both_locales() {
    let snap = SleepBlockersSnapshot {
        system_sleep_blocked: true,
        display_sleep_blocked: false,
        prevent_system_sleep_count: 1,
        prevent_user_idle_system_sleep_count: 1,
        prevent_user_idle_display_sleep_count: 0,
        items: vec![SleepBlockerItem {
            pid: 8888,
            process_name: "caffeinate".to_string(),
            assertion_type: "PreventUserIdleSystemSleep".to_string(),
            category: SleepBlockerCategory::SystemSleep,
            reason: "stay awake".to_string(),
            duration_secs: 60,
            duration_label: "00:01:00".to_string(),
            details: Some("for PID 777".to_string()),
            created_for_pid: Some(777),
            protected: false,
        }],
    };
    let zh = format_sleep_blockers_text(&snap, 2, true, Locale::ZhHans);
    assert!(
        zh.contains("8888")
            && zh.contains("caffeinate")
            && zh.contains("代持 PID 777")
            && zh.contains("可治理")
            && zh.contains("显示 1/2 条")
    );
    let en = format_sleep_blockers_text(&SleepBlockersSnapshot::default(), 2, true, Locale::En);
    assert!(en.contains("system-protected"));
    assert!(format_sleep_blockers_markdown(&snap, Locale::En).contains("| 8888 |"));

    let json = format_batch_release_json(&[BatchReleaseOutcomeItem {
        pid: 101,
        process_name: "node".to_string(),
        ports: vec![3000, 3001],
        released: true,
        message: "ok".to_string(),
    }])
    .expect("batch json");
    assert!(json.contains("\"pid\": 101") && json.contains("[3000, 3001]"));
}

#[test]
fn batch_skips_invalid_identities_and_marks_partial_failure() {
    let mut missing = mk_port(3000, "127.0.0.1", 101, false);
    missing.start_tvsec = 0;
    let valid = mk_port(4000, "::1", 202, false);
    let protected = mk_port(5000, "::", 303, true);
    let mut invoked = Vec::new();
    let items = batch_release_outcomes(&[&missing, &valid, &protected], Locale::En, |target| {
        invoked.push(target.pid);
        (true, "ok".to_string())
    });
    assert_eq!(invoked, [202]);
    assert_eq!(items.len(), 2);
    assert_eq!(
        batch_exit_code(&items, ExitCode::SUCCESS),
        ExitCode::FAILURE
    );
    let json = format_batch_release_json(&items).expect("batch output");
    assert!(json.contains("Skipped") && json.contains("\"released\": false"));
    assert!(json.contains("\"pid\": 202") && !json.contains("\"pid\": 303"));
    let skipped = batch_release_outcomes(&[&missing], Locale::ZhHans, |_| (true, String::new()));
    assert!(skipped[0].message.contains("跳过"));
    assert_eq!(batch_exit_code(&[], ExitCode::FAILURE), ExitCode::FAILURE);
    assert_eq!(batch_exit_code(&[], ExitCode::SUCCESS), ExitCode::SUCCESS);
}
