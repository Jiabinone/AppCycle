use std::collections::HashMap;
use std::net::TcpListener;
use std::process::Command;

use crate::models::{AppEntry, AppSource, Arch, StartupItem, StartupScope};
use crate::proc_ffi::{
    MemoryPressure, PortProtocol, RawProcSample, SIG_TERM, current_uid,
    is_critical_protected_process, query_proc_cwd, read_system_memory_snapshot,
    sample_all_processes, scan_listening_ports_for_pids, send_signal_checked,
};
use crate::runtime::{
    AppFamilyUsage, OrphanProcessKind, ProcessMember, build_runtime_snapshot,
    extract_outermost_app_bundle, format_port_endpoint, freeze_app_family,
    thaw_all_frozen_processes,
};

fn dummy_app(id: usize, name: &str, bundle_id: &str, path: &str, running: bool) -> AppEntry {
    AppEntry {
        id,
        name: name.to_string(),
        icon_text: "DM".to_string(),
        icon_color: 0x2563eb,
        icon_png_path: None,
        bundle_id: bundle_id.to_string(),
        version: "1.0.0".to_string(),
        build_version: None,
        new_version: None,
        sparkle_feed: None,
        source: AppSource::Manual,
        arch: Arch::Arm64,
        signed_by: "Developer ID".to_string(),
        path: path.to_string(),
        binary_size_bytes: 10 * 1024 * 1024,
        last_opened_days: 0,
        last_opened_label: "今天".to_string(),
        running,
        protected: false,
        web_app_url: None,
        residuals: Vec::new(),
    }
}

fn raw_proc(
    pid: u32,
    ppid: u32,
    uid: u32,
    name: &str,
    exe_path: &str,
    footprint: u64,
) -> RawProcSample {
    RawProcSample {
        pid,
        ppid,
        responsible_pid: 0,
        uid,
        status: 2,
        start_tvsec: 100,
        name: name.to_string(),
        exe_path: exe_path.to_string(),
        phys_footprint_bytes: footprint,
        resident_bytes: footprint,
        cpu_time_ns: 0,
        disk_read_bytes: 0,
        disk_written_bytes: 0,
        is_rosetta: false,
    }
}

#[test]
fn memory_pressure_levels_map_accurately() {
    assert_eq!(MemoryPressure::from_kernel_level(1), MemoryPressure::Normal);
    assert_eq!(
        MemoryPressure::from_kernel_level(2),
        MemoryPressure::Warning
    );
    assert_eq!(
        MemoryPressure::from_kernel_level(4),
        MemoryPressure::Critical
    );
}

#[cfg(target_os = "macos")]
#[test]
fn system_memory_and_self_process_sampling_work_on_macos() {
    let mem = read_system_memory_snapshot();
    assert!(mem.total_bytes >= 2 * 1024 * 1024 * 1024);
    assert!(mem.used_bytes > 0 && mem.used_bytes <= mem.total_bytes);
    assert!(mem.app_bytes > 0);
    assert!(mem.wired_bytes > 0);

    let me = std::process::id();
    let procs = sample_all_processes();
    let found = procs.iter().find(|p| p.pid == me).expect("must find self");
    assert_eq!(found.uid, current_uid());
    assert!(found.phys_footprint_bytes > 0);
    assert!(!found.exe_path.is_empty());
    assert!(!found.is_frozen());
}

#[cfg(target_os = "macos")]
#[test]
fn native_socket_scanner_detects_tcp_listener_and_cwd_without_lsof() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let bound_port = listener.local_addr().expect("local addr").port();
    let me = std::process::id();

    let ports = scan_listening_ports_for_pids(&[me]);
    let hit = ports
        .iter()
        .find(|p| p.port == bound_port && p.protocol == PortProtocol::Tcp)
        .expect("must detect bound TCP listening port via proc_pidfdinfo");
    assert_eq!(hit.pid, me);
    assert_eq!(hit.bind_addr, "127.0.0.1");

    let cwd = query_proc_cwd(me).expect("must read test process cwd");
    let expected_cwd = std::env::current_dir().expect("must read current_dir");
    let actual_norm = std::fs::canonicalize(std::path::Path::new(&cwd))
        .unwrap_or_else(|_| std::path::PathBuf::from(&cwd));
    let expected_norm =
        std::fs::canonicalize(&expected_cwd).unwrap_or_else(|_| expected_cwd.clone());
    assert_eq!(actual_norm, expected_norm);

    drop(listener);
    let after = scan_listening_ports_for_pids(&[me]);
    assert!(!after.iter().any(|p| p.port == bound_port));
}

#[test]
fn critical_process_protection_blocks_self_and_macos_core_daemons() {
    let me = std::process::id();
    assert!(is_critical_protected_process(0, "", "kernel_task"));
    assert!(is_critical_protected_process(1, "/sbin/launchd", "launchd"));
    assert!(is_critical_protected_process(me, "/tmp/test", "my_test"));
    assert!(is_critical_protected_process(
        88,
        "/System/Library/PrivateFrameworks/SkyLight.framework/Resources/WindowServer",
        "WindowServer"
    ));
    assert!(is_critical_protected_process(
        520,
        "/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow",
        "loginwindow"
    ));
    assert!(is_critical_protected_process(
        999,
        "/Applications/AppCycle.app/Contents/MacOS/AppCycle",
        "AppCycle"
    ));
    assert!(send_signal_checked(me, None, SIG_TERM, "/tmp/self", "self").is_err());
    assert!(send_signal_checked(1, None, SIG_TERM, "/sbin/launchd", "launchd").is_err());
    // 严格拦截负有符号截断风险（u32::MAX / i32::MAX as u32 + 1 绝不可变成 kill(-1, ...)）
    assert!(is_critical_protected_process(u32::MAX, "/tmp/x", "x"));
    assert!(send_signal_checked(u32::MAX, None, SIG_TERM, "/tmp/x", "x").is_err());
    assert!(send_signal_checked((i32::MAX as u32) + 1, None, SIG_TERM, "/tmp/x", "x").is_err());
}

#[test]
fn port_endpoint_formatting_handles_wildcards_ipv4_and_ipv6() {
    assert_eq!(format_port_endpoint("0.0.0.0", 3000), "127.0.0.1:3000");
    assert_eq!(format_port_endpoint("*", 8080), "127.0.0.1:8080");
    assert_eq!(
        format_port_endpoint("192.168.1.10", 5173),
        "192.168.1.10:5173"
    );
    assert_eq!(format_port_endpoint("::", 3306), "[::1]:3306");
    assert_eq!(format_port_endpoint("::1", 6379), "[::1]:6379");
    assert_eq!(format_port_endpoint("fe80::1", 9000), "[fe80::1]:9000");
}

#[test]
fn family_aggregation_merges_nested_helpers_and_stops_at_loginwindow() {
    let uid = current_uid();
    assert_eq!(
        extract_outermost_app_bundle(
            "/Applications/ChatGPT.app/Contents/Frameworks/ChatGPT Helper (Renderer).app/Contents/MacOS/ChatGPT Helper"
        ),
        Some("/Applications/ChatGPT.app")
    );

    let apps = vec![dummy_app(
        1,
        "DemoIDE",
        "com.example.demoide",
        "/Applications/DemoIDE.app",
        true,
    )];
    let procs = vec![
        raw_proc(
            520,
            1,
            uid,
            "loginwindow",
            "/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow",
            100 * 1024 * 1024,
        ),
        // 挂在 loginwindow 下的独立命令行服务，绝不能被吸进 loginwindow.app
        raw_proc(
            900,
            520,
            uid,
            "redis-server",
            "/opt/homebrew/bin/redis-server",
            50 * 1024 * 1024,
        ),
        // 主应用 + 嵌套 Helper .app + 派生语言服务器子进程
        raw_proc(
            2000,
            1,
            uid,
            "DemoIDE",
            "/Applications/DemoIDE.app/Contents/MacOS/DemoIDE",
            300 * 1024 * 1024,
        ),
        raw_proc(
            2001,
            2000,
            uid,
            "DemoIDE Helper",
            "/Applications/DemoIDE.app/Contents/Frameworks/DemoIDE Helper.app/Contents/MacOS/DemoIDE Helper",
            500 * 1024 * 1024,
        ),
        raw_proc(
            2002,
            2000,
            uid,
            "rust-analyzer",
            "/Users/dev/.cargo/bin/rust-analyzer",
            400 * 1024 * 1024,
        ),
    ];
    let mut cpu = HashMap::new();
    cpu.insert(2000, 12.5);
    cpu.insert(2002, 25.0);

    let snap = build_runtime_snapshot(Default::default(), &procs, &cpu, &apps, &[], false);

    let ide = snap
        .families
        .iter()
        .find(|f| f.display_name == "DemoIDE")
        .expect("DemoIDE family");
    assert_eq!(ide.process_count, 3);
    assert_eq!(ide.lead_pid, 2000);
    assert_eq!(ide.total_footprint_bytes, 1200 * 1024 * 1024);
    assert!((ide.total_cpu_pct - 37.5).abs() < 0.01);

    let lw = snap
        .families
        .iter()
        .find(|f| f.display_name == "loginwindow")
        .expect("loginwindow family");
    assert_eq!(lw.process_count, 1);
    assert_eq!(lw.total_footprint_bytes, 100 * 1024 * 1024);
    assert!(lw.is_protected);

    assert!(
        snap.families
            .iter()
            .any(|f| f.display_name == "redis-server")
    );
}

#[test]
fn orphan_detector_catches_trash_and_headless_agents_without_appex_false_positives() {
    let uid = current_uid();
    let apps = vec![
        dummy_app(
            1,
            "ActiveIDE",
            "com.example.active",
            "/Applications/ActiveIDE.app",
            true,
        ),
        dummy_app(
            2,
            "ClosedCleaner",
            "com.example.cleaner",
            "/Applications/ClosedCleaner.app",
            false,
        ),
        dummy_app(
            3,
            "SafariExtHost",
            "com.example.ext",
            "/Applications/SafariExtHost.app",
            false,
        ),
    ];
    let startups = vec![StartupItem {
        id: 77,
        name: "com.ghost.gateway".into(),
        publisher: "Ghost".into(),
        path: "/Users/dev/Library/LaunchAgents/com.ghost.gateway.plist".into(),
        scope: StartupScope::UserAgent,
        enabled: true,
        protected: false,
        description: String::new(),
        program_path: Some("/Users/dev/.ghost/bin/ghostd".into()),
        missing_binary: false,
        running_pid: Some(4003),
    }];

    let procs = vec![
        // 1. 活跃主程序 + 其派生的 Xcode Developer Python 工具链（均不应报孤儿）
        raw_proc(
            3000,
            1,
            uid,
            "ActiveIDE",
            "/Applications/ActiveIDE.app/Contents/MacOS/ActiveIDE",
            200 * 1024 * 1024,
        ),
        raw_proc(
            3001,
            3000,
            uid,
            "Python",
            "/Applications/Xcode.app/Contents/Developer/Library/Frameworks/Python.app/Contents/MacOS/Python",
            50 * 1024 * 1024,
        ),
        // 2. 标准 .appex Safari 扩展（不应误报暗桩）
        raw_proc(
            3002,
            1,
            uid,
            "ExtPlugin",
            "/Applications/SafariExtHost.app/Contents/PlugIns/ExtPlugin.appex/Contents/MacOS/ExtPlugin",
            20 * 1024 * 1024,
        ),
        // 3. 位于废纸篓的幽灵进程（必须抓为疑似卸载残留！）
        raw_proc(
            4001,
            1,
            uid,
            "OldHelper",
            "/Users/dev/.Trash/OldApp.app/Contents/Helpers/OldHelper",
            30 * 1024 * 1024,
        ),
        // 4. 主程序未开但 LoginItems 独立常驻运行（必须抓为后台暗桩！）
        raw_proc(
            4002,
            1,
            uid,
            "CleanerMonitor",
            "/Applications/ClosedCleaner.app/Contents/Library/LoginItems/CleanerMonitor.app/Contents/MacOS/CleanerMonitor",
            45 * 1024 * 1024,
        ),
        // 5. LaunchAgent 拉起的第三方守护进程（必须抓为后台暗桩并绑定 StartupItem #77！）
        raw_proc(
            4003,
            1,
            uid,
            "ghostd",
            "/Users/dev/.ghost/bin/ghostd",
            60 * 1024 * 1024,
        ),
    ];

    let snap = build_runtime_snapshot(
        Default::default(),
        &procs,
        &HashMap::new(),
        &apps,
        &startups,
        false,
    );

    assert_eq!(snap.orphans.len(), 3);
    assert_eq!(snap.orphans[0].pid, 4001);
    assert_eq!(snap.orphans[0].kind, OrphanProcessKind::UninstalledResidual);

    let ghost = snap
        .orphans
        .iter()
        .find(|o| o.pid == 4003)
        .expect("ghostd orphan");
    assert_eq!(ghost.kind, OrphanProcessKind::BackgroundAgent);
    assert_eq!(ghost.matched_startup_id, Some(77));

    assert!(snap.orphans.iter().any(|o| o.pid == 4002));
    assert!(!snap.orphans.iter().any(|o| o.pid == 3001 || o.pid == 3002));
}

#[cfg(target_os = "macos")]
#[test]
fn freeze_and_auto_thaw_safety_net_restores_stopped_process() {
    let mut child = Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .expect("spawn sleep child");
    let cpid = child.id();

    let child_sample = sample_all_processes()
        .into_iter()
        .find(|p| p.pid == cpid)
        .expect("sample spawned child");

    // 验证 TOCTOU / PID 复用保护：若 expected_start_tvsec 与内核真实 start_tvsec 不一致，必须拒绝发送信号
    assert!(
        send_signal_checked(
            cpid,
            Some(child_sample.start_tvsec.saturating_add(999)),
            SIG_TERM,
            "/bin/sleep",
            "sleep",
        )
        .is_err()
    );

    let fam = AppFamilyUsage {
        family_key: "bin:/bin/sleep".into(),
        display_name: "sleep-test".into(),
        app_id: None,
        bundle_id: None,
        app_path: None,
        icon_png_path: None,
        icon_text: "SL".into(),
        icon_color: 0,
        lead_pid: cpid,
        total_footprint_bytes: 1024,
        total_cpu_pct: 0.0,
        process_count: 1,
        frozen_count: 0,
        has_rosetta: false,
        is_protected: false,
        is_user_owned: true,
        members: vec![ProcessMember {
            pid: cpid,
            ppid: std::process::id(),
            start_tvsec: child_sample.start_tvsec,
            name: "sleep".into(),
            exe_path: "/bin/sleep".into(),
            footprint_bytes: 1024,
            cpu_pct: 0.0,
            is_frozen: false,
            is_rosetta: false,
        }],
    };

    let frozen = freeze_app_family(&fam).expect("freeze child");
    assert_eq!(frozen, 1);

    let after_freeze = sample_all_processes();
    let p_frozen = after_freeze
        .iter()
        .find(|p| p.pid == cpid)
        .expect("find frozen child");
    assert!(p_frozen.is_frozen(), "kernel status must be SSTOP (4)");

    // 验证退出安全网自动解冻
    let thawed = thaw_all_frozen_processes();
    assert!(thawed >= 1);

    let after_thaw = sample_all_processes();
    let p_thawed = after_thaw
        .iter()
        .find(|p| p.pid == cpid)
        .expect("find thawed child");
    assert!(!p_thawed.is_frozen(), "kernel status must leave SSTOP");

    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(target_os = "macos")]
#[test]
fn runtime_icon_resolver_extracts_icons_for_dock_notification_center_and_webkit() {
    let mut budget = 16usize;
    // 1. 系统 CoreServices Dock.app 真实图标
    let (dock_bid, dock_png) = crate::runtime_icons::resolve_runtime_icon_and_bundle(
        "Dock",
        None,
        Some("/System/Library/CoreServices/Dock.app"),
        "/System/Library/CoreServices/Dock.app/Contents/MacOS/Dock",
        &[],
        &mut budget,
    );
    assert_eq!(dock_bid.as_deref(), Some("com.apple.dock"));
    assert!(dock_png.is_some_and(|p| p.is_file()));

    // 2. NotificationCenter（Info.plist 无 CFBundleIconFile，走 CoreTypes Notifications.icns 映射）
    let (_, nc_png) = crate::runtime_icons::resolve_runtime_icon_and_bundle(
        "NotificationCenter",
        None,
        Some("/System/Library/CoreServices/NotificationCenter.app"),
        "/System/Library/CoreServices/NotificationCenter.app/Contents/MacOS/NotificationCenter",
        &[],
        &mut budget,
    );
    assert!(nc_png.is_some_and(|p| p.is_file()));

    // 3. WebKit XPC 服务（走 Safari 图标映射）
    let (wk_bid, wk_png) = crate::runtime_icons::resolve_runtime_icon_and_bundle(
        "com.apple.WebKit.WebContent.Enh",
        None,
        None,
        "/System/Volumes/Preboot/Cryptexes/OS/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent",
        &[],
        &mut budget,
    );
    if std::path::Path::new("/Applications/Safari.app").exists() {
        assert!(wk_png.is_some_and(|p| p.is_file()));
    }
    let _ = wk_bid;

    // 4. QuickLookUIService（走 Preview.app 图标映射）
    let (_, ql_png) = crate::runtime_icons::resolve_runtime_icon_and_bundle(
        "QuickLookUIService",
        None,
        None,
        "/System/Library/Frameworks/QuickLookUI.framework/Versions/A/XPCServices/QuickLookUIService.xpc/Contents/MacOS/QuickLookUIService",
        &[],
        &mut budget,
    );
    if std::path::Path::new("/System/Applications/Preview.app").exists() {
        assert!(ql_png.is_some_and(|p| p.is_file()));
    }

    // 5. loginwindow 全彩用户会话图标 + 无点拼接第三方 Helper Bundle ID 继承主应用图标
    let (_, lw_png) = crate::runtime_icons::resolve_runtime_icon_and_bundle(
        "loginwindow",
        Some("com.apple.loginwindow"),
        Some("/System/Library/CoreServices/loginwindow.app"),
        "/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow",
        &[],
        &mut budget,
    );
    assert!(lw_png.as_ref().is_some_and(|p| p.is_file()));

    let mut host_app = dummy_app(
        99,
        "DemoTranslator",
        "com.example.demotrans",
        "/Applications/DemoTranslator.app",
        true,
    );
    host_app.icon_png_path = lw_png.clone();
    let (_, helper_png) = crate::runtime_icons::resolve_runtime_icon_and_bundle(
        "DemoTranslatorHelper",
        Some("com.example.demotransHelper"),
        None,
        "/Library/PrivilegedHelperTools/com.example.demotransHelper",
        &[host_app],
        &mut budget,
    );
    assert_eq!(helper_png, lw_png);
}

#[test]
fn red_team_guards_block_pid_wraparound_name_spoofing_and_prefix_collision() {
    use crate::proc_ffi::{
        SIG_TERM, is_critical_protected_process, is_input_method_process,
        is_protected_bundle_or_app_name, query_pid_live_identity, query_proc_cwd,
        scan_listening_ports_for_pids, send_signal_checked,
    };

    // 1. 非法/负数截断 PID 必须全部 fail-closed 返回空或拒绝信号（验证 ret <= 0 防 -1 as usize 回绕）
    assert!(query_pid_live_identity(0).is_none());
    assert!(query_pid_live_identity(u32::MAX).is_none());
    assert!(query_pid_live_identity(999_999_999).is_none());
    assert!(query_proc_cwd(0).is_none());
    assert!(query_proc_cwd(u32::MAX).is_none());
    assert!(scan_listening_ports_for_pids(&[0, u32::MAX, 999_999_999]).is_empty());
    assert!(send_signal_checked(u32::MAX, Some(1), SIG_TERM, "/tmp/x", "x").is_err());
    assert!(send_signal_checked(999_999_999, Some(1), 999, "/tmp/x", "x").is_err());

    // 2. 核心进程保护：系统目录内的 Finder 受保护，但 /tmp/Finder 伪造进程名不得免疫治理
    assert!(is_critical_protected_process(
        500,
        "/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder",
        "Finder"
    ));
    assert!(is_critical_protected_process(501, "/usr/sbin/sshd", "sshd"));
    assert!(!is_critical_protected_process(502, "/tmp/Finder", "Finder"));

    // 3. AppleScript 宿主保护与输入法冻结保护识别
    assert!(is_protected_bundle_or_app_name(
        "com.apple.finder",
        "EvilSpoof"
    ));
    assert!(is_protected_bundle_or_app_name(
        "com.appcycle.desktop",
        "Anything"
    ));
    assert!(is_input_method_process(
        "/Library/Input Methods/DoubaoIme.app/Contents/MacOS/DoubaoIme"
    ));

    // 4. StartupItem program_path 边界检查：/usr/local/bin/foo 不得误匹配 /usr/local/bin/foobar
    let uid = current_uid();
    let startups = vec![StartupItem {
        id: 1,
        name: "com.vendor.foo".into(),
        publisher: "Vendor".into(),
        path: "/Users/dev/Library/LaunchAgents/com.vendor.foo.plist".into(),
        scope: StartupScope::UserAgent,
        enabled: true,
        protected: false,
        description: String::new(),
        program_path: Some("/Users/dev/Library/Application Support/Vendor/foo".into()),
        missing_binary: false,
        running_pid: None,
    }];
    let procs = vec![raw_proc(
        7001,
        1,
        uid,
        "foobar",
        "/Users/dev/Library/Application Support/Vendor/foobar",
        10 * 1024 * 1024,
    )];
    let snap = build_runtime_snapshot(
        Default::default(),
        &procs,
        &HashMap::new(),
        &[],
        &startups,
        false,
    );
    assert_eq!(snap.orphans.len(), 1);
    assert_eq!(
        snap.orphans[0].matched_startup_id, None,
        "prefix without slash boundary must not bind unrelated startup item"
    );

    // 5. XPC responsible_pid 归并 + 普通自带桌面 App（如 Safari）运行态允许正常退出（不因 WebKit 子进程或防卸载标志锁死）
    let mut safari_app = dummy_app(
        10,
        "Safari",
        "com.apple.Safari",
        "/Applications/Safari.app",
        true,
    );
    safari_app.protected = true; // 磁盘禁止卸载
    let safari_main = raw_proc(
        8000,
        1,
        uid,
        "Safari",
        "/Applications/Safari.app/Contents/MacOS/Safari",
        220 * 1024 * 1024,
    );
    let mut webkit_tab = raw_proc(
        8001,
        1, // launchd 拉起 ppid=1
        uid,
        "com.apple.WebKit.WebContent",
        "/System/Volumes/Preboot/Cryptexes/Incoming/OS/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent",
        480 * 1024 * 1024,
    );
    webkit_tab.responsible_pid = 8000; // macOS 内核 responsibility 指向 Safari 主进程

    let s2 = build_runtime_snapshot(
        Default::default(),
        &[safari_main, webkit_tab],
        &HashMap::new(),
        &[safari_app],
        &[],
        false,
    );
    assert_eq!(
        s2.families.len(),
        1,
        "WebKit tab must merge into Safari family"
    );
    let sf = &s2.families[0];
    assert_eq!(sf.display_name, "Safari");
    assert_eq!(sf.lead_pid, 8000);
    assert_eq!(sf.process_count, 2);
    assert_eq!(sf.total_footprint_bytes, 700 * 1024 * 1024);
    assert!(
        !sf.is_protected,
        "Safari must allow normal runtime quit even though disk uninstall is protected"
    );
}
