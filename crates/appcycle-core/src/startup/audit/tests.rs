use super::*;
use plist::{Dictionary, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn make_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "appcycle-startup-audit-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn sample_plist_dict() -> Dictionary {
    let mut ka = Dictionary::new();
    ka.insert("SuccessfulExit".into(), Value::Boolean(false));
    ka.insert("Crashed".into(), Value::Boolean(true));

    let mut dict = Dictionary::new();
    dict.insert("Label".into(), Value::String("com.example.worker".into()));
    dict.insert(
        "ProgramArguments".into(),
        Value::Array(vec![
            Value::String("/Applications/My App.app/Contents/MacOS/worker".into()),
            Value::String("--mode".into()),
            Value::String("daemon".into()),
        ]),
    );
    dict.insert("Program".into(), Value::String("/usr/bin/fallback".into()));
    dict.insert("RunAtLoad".into(), Value::Boolean(true));
    dict.insert("KeepAlive".into(), Value::Dictionary(ka));
    dict.insert("StartInterval".into(), Value::Integer(300.into()));
    let mut cal = Dictionary::new();
    cal.insert("Minute".into(), Value::Integer(0.into()));
    cal.insert("Hour".into(), Value::Integer(9.into()));
    cal.insert("Weekday".into(), Value::Integer(1.into()));
    dict.insert("StartCalendarInterval".into(), Value::Dictionary(cal));
    dict.insert(
        "WorkingDirectory".into(),
        Value::String("/var/tmp/worker".into()),
    );
    dict.insert(
        "StandardOutPath".into(),
        Value::String("/tmp/worker.out.log".into()),
    );
    dict.insert(
        "StandardErrorPath".into(),
        Value::String("/tmp/worker.err.log".into()),
    );
    dict
}

#[test]
fn inspect_xml_and_binary_plist_extracts_args_triggers_and_xml() {
    let dir = make_temp_dir("xml-bin");
    let xml_path = dir.join("com.example.worker.xml.plist");
    let bin_path = dir.join("com.example.worker.bin.plist");
    let val = Value::Dictionary(sample_plist_dict());
    val.to_file_xml(&xml_path).expect("write xml plist");
    val.to_file_binary(&bin_path).expect("write binary plist");

    for p in [&xml_path, &bin_path] {
        let info = inspect_startup_plist(p).expect("inspect plist");
        assert_eq!(info.label, "com.example.worker");
        assert_eq!(
            info.command_line.as_deref(),
            Some("'/Applications/My App.app/Contents/MacOS/worker' --mode daemon")
        );
        assert_eq!(info.run_at_load, Some(true));
        let ka = info.keep_alive.as_deref().expect("keep_alive");
        assert!(ka.contains("SuccessfulExit=false"));
        assert!(ka.contains("Crashed=true"));
        assert_eq!(info.start_interval_secs, Some(300));
        assert_eq!(
            info.start_calendar_interval.as_deref(),
            Some("Weekday=1, Hour=9, Minute=0")
        );
        assert_eq!(info.working_directory.as_deref(), Some("/var/tmp/worker"));
        assert_eq!(info.stdout_path.as_deref(), Some("/tmp/worker.out.log"));
        assert_eq!(info.stderr_path.as_deref(), Some("/tmp/worker.err.log"));
        assert!(info.xml_excerpt.contains("<key>Label</key>"));
        assert!(info.xml_excerpt.contains("com.example.worker"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inspect_fallback_program_boolean_keepalive_and_rejects_symlinks_and_invalid() {
    let dir = make_temp_dir("edge");
    let fallback_path = dir.join("fallback.plist");
    let mut dict = Dictionary::new();
    dict.insert("Label".into(), Value::String("com.example.simple".into()));
    dict.insert(
        "Program".into(),
        Value::String("/usr/local/bin/simple".into()),
    );
    dict.insert("KeepAlive".into(), Value::Boolean(true));
    Value::Dictionary(dict)
        .to_file_xml(&fallback_path)
        .expect("write fallback plist");

    let info = inspect_startup_plist(&fallback_path).expect("inspect fallback");
    assert_eq!(info.command_line.as_deref(), Some("/usr/local/bin/simple"));
    assert_eq!(info.keep_alive.as_deref(), Some("true"));

    // 符号链接必须被拒绝
    #[cfg(unix)]
    {
        let link_path = dir.join("link.plist");
        std::os::unix::fs::symlink(&fallback_path, &link_path).expect("create symlink");
        assert!(inspect_startup_plist(&link_path).is_err());
    }

    // 不存在路径与非字典 plist 必须报错
    assert!(inspect_startup_plist(&dir.join("missing.plist")).is_err());
    let array_plist = dir.join("array.plist");
    Value::Array(vec![Value::String("x".into())])
        .to_file_xml(&array_plist)
        .expect("write array plist");
    assert!(inspect_startup_plist(&array_plist).is_err());

    // 超长含中文 UTF-8 XML 必须安全截断
    let long_path = dir.join("long.plist");
    let mut long_dict = Dictionary::new();
    long_dict.insert("Label".into(), Value::String("com.example.long".into()));
    long_dict.insert("Program".into(), Value::String("中文路径".repeat(1500)));
    Value::Dictionary(long_dict)
        .to_file_xml(&long_path)
        .expect("write long plist");
    let long_info = inspect_startup_plist(&long_path).expect("inspect long plist");
    assert!(long_info.xml_excerpt.contains("truncated") || long_info.xml_excerpt.contains("截断"));

    let _ = std::fs::remove_dir_all(&dir);
}

fn sample_item(
    id: usize,
    name: &str,
    scope: StartupScope,
    enabled: bool,
    missing_binary: bool,
    running_pid: Option<u32>,
    description: &str,
) -> StartupItem {
    StartupItem {
        id,
        name: name.into(),
        publisher: "Example Inc".into(),
        path: format!("~/Library/LaunchAgents/{name}.plist"),
        scope,
        enabled,
        protected: false,
        description: description.into(),
        program_path: Some("/usr/local/bin/example".into()),
        missing_binary,
        running_pid,
    }
}

#[test]
fn format_plist_summary_renders_bilingual_troubleshooting_card() {
    let item = sample_item(
        1,
        "com.example.worker",
        crate::models::StartupScope::UserAgent,
        true,
        false,
        Some(4321),
        "启动命令：/usr/local/bin/worker",
    );
    let info = StartupPlistInspection {
        label: "com.example.worker".to_string(),
        path: "~/Library/LaunchAgents/com.example.worker.plist".to_string(),
        command_line: Some("/usr/local/bin/worker --daemon".to_string()),
        run_at_load: Some(true),
        keep_alive: Some("dict (Crashed=true)".to_string()),
        start_interval_secs: Some(60),
        start_calendar_interval: None,
        working_directory: Some("/var/tmp".to_string()),
        stdout_path: Some("/tmp/out.log".to_string()),
        stderr_path: Some("/tmp/err.log".to_string()),
        xml_excerpt: "<plist><dict><key>Label</key></dict></plist>".to_string(),
    };

    let zh = format_startup_plist_summary(&item, &info, Locale::ZhHans);
    assert!(zh.contains("com.example.worker"));
    assert!(zh.contains("PID 4321"));
    assert!(zh.contains("/usr/local/bin/worker --daemon"));
    assert!(zh.contains("RunAtLoad"));
    assert!(zh.contains("KeepAlive"));
    assert!(zh.contains("60"));
    assert!(!zh.contains("StartCalendarInterval"));
    assert!(zh.contains("/tmp/out.log"));
    assert!(zh.contains("```xml"));

    let en = format_startup_plist_summary(&item, &info, Locale::En);
    assert!(en.contains("Command"));
    assert!(en.contains("Running"));
    assert!(!en.contains("StartCalendarInterval"));
    assert!(en.contains("```xml"));

    let mut cal_info = info;
    cal_info.start_calendar_interval = Some("Weekday=1, Hour=9, Minute=0".to_string());
    let zh_cal = format_startup_plist_summary(&item, &cal_info, Locale::ZhHans);
    assert!(zh_cal.contains("· `StartCalendarInterval=Weekday=1, Hour=9, Minute=0`"));
    let en_cal = format_startup_plist_summary(&item, &cal_info, Locale::En);
    assert!(en_cal.contains("· `StartCalendarInterval=Weekday=1, Hour=9, Minute=0`"));
}

#[test]
fn summarize_start_calendar_interval_handles_dict_array_truncation_and_invalid() {
    // 1. 单字典：固定时间粒度顺序 + 其他非空标量按字典序追加
    let mut d = Dictionary::new();
    d.insert("Minute".into(), Value::Integer(5.into()));
    d.insert("Month".into(), Value::Integer(12.into()));
    d.insert("Hour".into(), Value::Integer(8.into()));
    d.insert("Day".into(), Value::Integer(25.into()));
    d.insert("Weekday".into(), Value::Integer(5.into()));
    d.insert("ZNote".into(), Value::String("holiday".into()));
    d.insert("ANote".into(), Value::Boolean(true));
    d.insert("EmptyNote".into(), Value::String("   ".into()));
    assert_eq!(
        summarize_start_calendar_interval(&Value::Dictionary(d)).as_deref(),
        Some("Month=12, Day=25, Weekday=5, Hour=8, Minute=5, ANote=true, ZNote=holiday")
    );

    // 2. 空字典、仅含空字符串或非标量的字典、以及非字典/数组类型返回 None
    assert_eq!(
        summarize_start_calendar_interval(&Value::Dictionary(Dictionary::new())),
        None
    );
    let mut invalid_dict = Dictionary::new();
    invalid_dict.insert("Empty".into(), Value::String("".into()));
    invalid_dict.insert(
        "Nested".into(),
        Value::Array(vec![Value::Integer(1.into())]),
    );
    assert_eq!(
        summarize_start_calendar_interval(&Value::Dictionary(invalid_dict)),
        None
    );
    assert_eq!(
        summarize_start_calendar_interval(&Value::Integer(42.into())),
        None
    );
    assert_eq!(
        summarize_start_calendar_interval(&Value::String("09:00".into())),
        None
    );

    // 3. 数组：过滤无效/空项并用 "; " 拼接
    let mut morning = Dictionary::new();
    morning.insert("Hour".into(), Value::Integer(9.into()));
    morning.insert("Minute".into(), Value::Integer(0.into()));
    let mut evening = Dictionary::new();
    evening.insert("Hour".into(), Value::Integer(18.into()));
    evening.insert("Minute".into(), Value::Integer(30.into()));
    let arr = Value::Array(vec![
        Value::Dictionary(morning),
        Value::Dictionary(Dictionary::new()),
        Value::String("ignored".into()),
        Value::Dictionary(evening),
    ]);
    assert_eq!(
        summarize_start_calendar_interval(&arr).as_deref(),
        Some("Hour=9, Minute=0; Hour=18, Minute=30")
    );

    // 4. 数组刚好 6 条不截断，超过 6 条有效条目时截断并附 (+N)
    let exact_six: Vec<Value> = (0..6)
        .map(|h| {
            let mut item = Dictionary::new();
            item.insert("Hour".into(), Value::Integer(h.into()));
            item.insert("Minute".into(), Value::Integer(0.into()));
            Value::Dictionary(item)
        })
        .collect();
    assert_eq!(
        summarize_start_calendar_interval(&Value::Array(exact_six)).as_deref(),
        Some(
            "Hour=0, Minute=0; Hour=1, Minute=0; Hour=2, Minute=0; Hour=3, Minute=0; Hour=4, Minute=0; Hour=5, Minute=0"
        )
    );

    let many: Vec<Value> = (0..8)
        .map(|h| {
            let mut item = Dictionary::new();
            item.insert("Hour".into(), Value::Integer(h.into()));
            item.insert("Minute".into(), Value::Integer(0.into()));
            Value::Dictionary(item)
        })
        .collect();
    assert_eq!(
        summarize_start_calendar_interval(&Value::Array(many)).as_deref(),
        Some(
            "Hour=0, Minute=0; Hour=1, Minute=0; Hour=2, Minute=0; Hour=3, Minute=0; Hour=4, Minute=0; Hour=5, Minute=0 (+2)"
        )
    );

    // 5. 全无效数组返回 None
    assert_eq!(
        summarize_start_calendar_interval(&Value::Array(vec![
            Value::Dictionary(Dictionary::new())
        ])),
        None
    );
}

#[test]
fn format_audit_markdown_escapes_pipes_newlines_and_summarizes_counts() {
    let a = sample_item(
        1,
        "homebrew.mxcl.redis",
        StartupScope::UserAgent,
        true,
        false,
        Some(9001),
        "启动命令：/opt/homebrew/opt/redis/bin/redis-server | line1\nline2",
    );
    let b = sample_item(
        2,
        "com.broken.daemon",
        StartupScope::SystemDaemon,
        false,
        true,
        None,
        "启动程序：/missing/bin",
    );
    let refs = vec![&a, &b];
    let zh = format_startup_audit_markdown(&refs, "全部", Locale::ZhHans);
    assert!(zh.contains("全部") && zh.contains("2") && zh.contains("\\|"));
    assert!(!zh.contains("line1\nline2") && zh.contains("line1 line2"));
    assert!(zh.contains("9001") && zh.contains("com.broken.daemon"));

    let en = format_startup_audit_markdown(&refs, "All", Locale::En);
    assert!(en.contains("Missing Binary") && en.contains("All"));
    assert!(format_startup_audit_markdown(&[], "Broken", Locale::En).contains("0"));
}

#[test]
fn export_audit_markdown_writes_0600_and_rejects_symlinks() {
    let dir = make_temp_dir("export");
    let a = sample_item(
        1,
        "com.example.agent",
        StartupScope::UserAgent,
        true,
        false,
        None,
        "cmd",
    );
    let refs = vec![&a];
    let out_path = export_startup_audit_markdown_to_dir(&refs, "All", &dir, Locale::En)
        .expect("export markdown");
    let fname = out_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    assert!(fname.starts_with("AppCycle-Startup-") && fname.ends_with(".md"));
    assert_eq!(fname.len(), "AppCycle-Startup-YYYYMMDD-HHMMSS.md".len());
    assert!(
        std::fs::read_to_string(&out_path)
            .expect("read md")
            .contains("com.example.agent")
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&out_path)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        let real_dir = dir.join("real");
        std::fs::create_dir_all(&real_dir).expect("mkdir real");
        let sym_dir = dir.join("symdir");
        std::os::unix::fs::symlink(&real_dir, &sym_dir).expect("symlink dir");
        assert!(export_startup_audit_markdown_to_dir(&refs, "All", &sym_dir, Locale::En).is_err());

        let decoy = dir.join("decoy.md");
        std::fs::write(&decoy, "decoy").expect("write decoy");
        let sym_target = real_dir.join("AppCycle-Startup-20261231-120000.md");
        std::os::unix::fs::symlink(&decoy, &sym_target).expect("symlink target");
        assert!(
            export_startup_audit_markdown_to_dir_at(
                &refs,
                "All",
                &real_dir,
                Locale::En,
                "20261231-120000"
            )
            .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(&decoy).expect("read decoy"),
            "decoy"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
