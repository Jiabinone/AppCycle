use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use crate::fs_utils::{expand_home, shorten_home};
use crate::i18n::{Locale, pick_for};
use crate::models::format_size;
use crate::plist_safe::sanitize_terminal_text;

use super::audit::{StartupPlistInspection, inspect_startup_plist};

/// 默认截取尾部日志最大行数。
pub const DEFAULT_LOG_TAIL_LINES: usize = 40;
/// 默认从日志文件尾部最多读取的字节数（64 KiB）。
pub const DEFAULT_LOG_TAIL_BYTES: usize = 64 * 1024;
/// 单次尾部读取允许的最大字节上限（256 KiB，防止调用方传参过大导致内存暴涨）。
pub const MAX_LOG_TAIL_BYTES: usize = 256 * 1024;

/// launchd 日志尾部读取状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogTailStatus {
    Ok,
    NotConfigured,
    NotFound,
    PermissionDenied,
    UnsafePath,
    ReadError(String),
}

/// launchd 单个日志流（stdout / stderr）的尾部快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchdLogTail {
    pub path: String,
    pub status: LogTailStatus,
    pub lines: Vec<String>,
    pub file_size_bytes: u64,
    pub truncated: bool,
}

/// launchd 条目深度检视快照：包含解析后的 plist 参数与双路尾部日志。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupDetailSnapshot {
    pub inspection: StartupPlistInspection,
    pub stdout_tail: Option<LaunchdLogTail>,
    pub stderr_tail: Option<LaunchdLogTail>,
}

fn unsafe_tail(display_path: String) -> LaunchdLogTail {
    LaunchdLogTail {
        path: display_path,
        status: LogTailStatus::UnsafePath,
        lines: Vec::new(),
        file_size_bytes: 0,
        truncated: false,
    }
}

fn status_tail(display_path: String, status: LogTailStatus) -> LaunchdLogTail {
    LaunchdLogTail {
        path: display_path,
        status,
        lines: Vec::new(),
        file_size_bytes: 0,
        truncated: false,
    }
}

fn resolve_safe_log_path(raw_path: &str) -> Result<PathBuf, LaunchdLogTail> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(status_tail(String::new(), LogTailStatus::NotConfigured));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(unsafe_tail(sanitize_terminal_text(trimmed)));
    }
    if Path::new(trimmed)
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(unsafe_tail(sanitize_terminal_text(trimmed)));
    }
    if trimmed.starts_with('~') && trimmed != "~" && !trimmed.starts_with("~/") {
        return Err(unsafe_tail(sanitize_terminal_text(trimmed)));
    }
    let expanded = expand_home(trimmed);
    if !expanded.is_absolute()
        || expanded
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(unsafe_tail(sanitize_terminal_text(trimmed)));
    }
    Ok(expanded)
}

fn classify_io_error(err: &std::io::Error) -> LogTailStatus {
    match err.kind() {
        ErrorKind::NotFound => LogTailStatus::NotFound,
        ErrorKind::PermissionDenied => LogTailStatus::PermissionDenied,
        _ => {
            #[cfg(unix)]
            {
                // ELOOP (macOS=62, Linux=40) 表示 O_NOFOLLOW 拦截到符号链接
                if matches!(err.raw_os_error(), Some(62) | Some(40)) {
                    return LogTailStatus::UnsafePath;
                }
            }
            LogTailStatus::ReadError(sanitize_terminal_text(&err.to_string()))
        }
    }
}

fn open_regular_log_file(path: &Path) -> Result<(std::fs::File, u64), LogTailStatus> {
    let lmeta = std::fs::symlink_metadata(path).map_err(|e| classify_io_error(&e))?;
    if lmeta.file_type().is_symlink() || !lmeta.file_type().is_file() {
        return Err(LogTailStatus::UnsafePath);
    }

    #[cfg(unix)]
    let file = {
        use std::os::unix::fs::OpenOptionsExt;

        #[cfg(target_os = "macos")]
        const SAFE_OPEN_FLAGS: i32 = 0x0004 | 0x0100; // O_NONBLOCK | O_NOFOLLOW
        #[cfg(not(target_os = "macos"))]
        const SAFE_OPEN_FLAGS: i32 = 0;

        OpenOptions::new()
            .read(true)
            .custom_flags(SAFE_OPEN_FLAGS)
            .open(path)
            .map_err(|e| classify_io_error(&e))?
    };

    #[cfg(not(unix))]
    let file = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| classify_io_error(&e))?;

    let fmeta = file.metadata().map_err(|e| classify_io_error(&e))?;
    if !fmeta.is_file() {
        return Err(LogTailStatus::UnsafePath);
    }
    Ok((file, fmeta.len()))
}

/// 安全只读截取 launchd 日志文件尾部：
/// 1. 仅允许绝对路径（支持 `~/` 展开），严禁 `..` 穿越、控制字符、符号链接与目录/FIFO/设备文件；
/// 2. 仅从文件末尾 seek 读取最多 `max_bytes`（上限 256 KiB）并截取最后 `max_lines` 行；
/// 3. 清洗所有 ANSI/OSC 转义与控制字符，保证 UI 与 Markdown 输出安全。
pub fn read_launchd_log_tail(raw_path: &str, max_lines: usize, max_bytes: usize) -> LaunchdLogTail {
    let expanded = match resolve_safe_log_path(raw_path) {
        Ok(p) => p,
        Err(tail) => return tail,
    };
    let display_path = sanitize_terminal_text(&shorten_home(&expanded));

    let (mut file, file_size_bytes) = match open_regular_log_file(&expanded) {
        Ok(v) => v,
        Err(status) => return status_tail(display_path, status),
    };

    if file_size_bytes == 0 {
        return LaunchdLogTail {
            path: display_path,
            status: LogTailStatus::Ok,
            lines: Vec::new(),
            file_size_bytes: 0,
            truncated: false,
        };
    }

    let bounded_bytes = max_bytes.min(MAX_LOG_TAIL_BYTES) as u64;
    if bounded_bytes == 0 || max_lines == 0 {
        return LaunchdLogTail {
            path: display_path,
            status: LogTailStatus::Ok,
            lines: Vec::new(),
            file_size_bytes,
            truncated: file_size_bytes > 0,
        };
    }

    let seeked = file_size_bytes > bounded_bytes;
    if seeked && let Err(e) = file.seek(SeekFrom::End(-(bounded_bytes as i64))) {
        return status_tail(display_path, classify_io_error(&e));
    }

    let cap = file_size_bytes.min(bounded_bytes) as usize;
    let mut buf = Vec::with_capacity(cap);
    if let Err(e) = file.take(bounded_bytes).read_to_end(&mut buf) {
        return status_tail(display_path, classify_io_error(&e));
    }

    let raw = String::from_utf8_lossy(&buf);
    let slice = if seeked {
        if let Some(pos) = raw.find('\n')
            && !raw[pos + 1..].trim_end_matches(['\r', '\n']).is_empty()
        {
            &raw[pos + 1..]
        } else {
            raw.trim_start_matches('\u{FFFD}')
        }
    } else {
        raw.as_ref()
    };

    let all_lines: Vec<&str> = slice.lines().collect();
    let lines_truncated = all_lines.len() > max_lines;
    let start = all_lines.len().saturating_sub(max_lines);
    let lines = all_lines[start..]
        .iter()
        .map(|line| sanitize_terminal_text(line))
        .collect();

    LaunchdLogTail {
        path: display_path,
        status: LogTailStatus::Ok,
        lines,
        file_size_bytes,
        truncated: seeked || lines_truncated,
    }
}

/// 解析指定 launchd `.plist` 并安全采集 `StandardOutPath` / `StandardErrorPath` 尾部日志。
pub fn inspect_startup_item_with_logs(
    plist_path: &Path,
    max_lines: usize,
) -> Result<StartupDetailSnapshot, String> {
    let inspection = inspect_startup_plist(plist_path)?;
    let stdout_tail = inspection
        .stdout_path
        .as_deref()
        .map(|p| read_launchd_log_tail(p, max_lines, DEFAULT_LOG_TAIL_BYTES));
    let stderr_tail = inspection
        .stderr_path
        .as_deref()
        .map(|p| read_launchd_log_tail(p, max_lines, DEFAULT_LOG_TAIL_BYTES));
    Ok(StartupDetailSnapshot {
        inspection,
        stdout_tail,
        stderr_tail,
    })
}

fn safe_code_fence(content: &str) -> String {
    let mut max_run = 0usize;
    let mut cur_run = 0usize;
    for ch in content.chars() {
        if ch == '`' {
            cur_run += 1;
            max_run = max_run.max(cur_run);
        } else {
            cur_run = 0;
        }
    }
    "`".repeat((max_run + 1).max(3))
}

fn format_inline_code(raw: &str) -> String {
    let clean = sanitize_terminal_text(raw);
    let fence = safe_code_fence(&clean);
    if fence.len() == 3 {
        format!("`{clean}`")
    } else {
        format!("{fence} {clean} {fence}")
    }
}

fn format_log_tail_section(
    out: &mut String,
    stream_name: &str,
    tail: Option<&LaunchdLogTail>,
    loc: Locale,
) {
    let _ = writeln!(out, "\n## {stream_name}");
    let Some(tail) = tail else {
        let _ = writeln!(
            out,
            "- **{}**: {}",
            pick_for(loc, "状态", "Status"),
            pick_for(loc, "plist 未配置日志路径", "Not configured in plist")
        );
        return;
    };

    if !tail.path.is_empty() {
        let _ = writeln!(
            out,
            "- **{}**: {}",
            pick_for(loc, "路径", "Path"),
            format_inline_code(&tail.path)
        );
    }

    match &tail.status {
        LogTailStatus::Ok => {
            let size_label = format_size(tail.file_size_bytes);
            let mut meta = match loc {
                Locale::ZhHans => format!("可读（文件大小 {size_label}）"),
                Locale::En => format!("Readable ({size_label})"),
            };
            if tail.truncated {
                meta.push_str(pick_for(loc, " · 已截断尾部", " · Tail truncated"));
            }
            let _ = writeln!(out, "- **{}**: {meta}", pick_for(loc, "状态", "Status"));
            if tail.lines.is_empty() {
                let _ = writeln!(
                    out,
                    "\n> {}",
                    pick_for(loc, "日志文件当前为空。", "Log file is currently empty.")
                );
            } else {
                let body = tail.lines.join("\n");
                let fence = safe_code_fence(&body);
                let _ = writeln!(out, "\n{fence}log\n{body}\n{fence}");
            }
        }
        LogTailStatus::NotConfigured => {
            let _ = writeln!(
                out,
                "- **{}**: {}",
                pick_for(loc, "状态", "Status"),
                pick_for(loc, "未配置日志路径", "Not configured")
            );
        }
        LogTailStatus::NotFound => {
            let _ = writeln!(
                out,
                "- **{}**: {}",
                pick_for(loc, "状态", "Status"),
                pick_for(
                    loc,
                    "日志文件尚未生成或不存在",
                    "Log file does not exist yet"
                )
            );
        }
        LogTailStatus::PermissionDenied => {
            let _ = writeln!(
                out,
                "- **{}**: {}",
                pick_for(loc, "状态", "Status"),
                pick_for(
                    loc,
                    "权限不足，无法读取该日志文件",
                    "Permission denied reading log file"
                )
            );
        }
        LogTailStatus::UnsafePath => {
            let _ = writeln!(
                out,
                "- **{}**: {}",
                pick_for(loc, "状态", "Status"),
                pick_for(
                    loc,
                    "路径不安全（拒绝符号链接、相对路径、路径穿越或非常规文件）",
                    "Unsafe path (rejected symlink, relative path, traversal, or non-regular file)"
                )
            );
        }
        LogTailStatus::ReadError(err) => {
            let _ = writeln!(
                out,
                "- **{}**: {} ({})",
                pick_for(loc, "状态", "Status"),
                pick_for(loc, "读取失败", "Read error"),
                sanitize_terminal_text(err)
            );
        }
    }
}

/// 生成包含启动命令、触发策略、工作目录与 stdout/stderr 尾部日志的完整排障 Markdown。
pub fn format_startup_detail_markdown(snapshot: &StartupDetailSnapshot, loc: Locale) -> String {
    let info = &snapshot.inspection;
    let label = sanitize_terminal_text(&info.label);
    let mut out = String::new();
    let _ = writeln!(out, "# launchd · {label}\n");

    let mut triggers = vec![
        format!(
            "`RunAtLoad={}`",
            info.run_at_load
                .map_or("-", |b| if b { "true" } else { "false" })
        ),
        format!("`KeepAlive={}`", info.keep_alive.as_deref().unwrap_or("-")),
        format!(
            "`StartInterval={}`",
            info.start_interval_secs.map_or_else(
                || "-".to_string(),
                |s| match loc {
                    Locale::ZhHans => format!("{s} 秒"),
                    Locale::En => format!("{s}s"),
                },
            )
        ),
    ];
    if let Some(cal) = info.start_calendar_interval.as_deref() {
        triggers.push(format!(
            "`StartCalendarInterval={}`",
            sanitize_terminal_text(cal)
        ));
    }

    let cmd_cell = info
        .command_line
        .as_deref()
        .map(format_inline_code)
        .unwrap_or_else(|| pick_for(loc, "未声明", "Not specified").to_string());
    let wd_cell = info
        .working_directory
        .as_deref()
        .map(format_inline_code)
        .unwrap_or_else(|| "-".to_string());

    let _ = writeln!(out, "- **Label**: {}", format_inline_code(&label));
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "配置文件", "Plist Path"),
        format_inline_code(&info.path)
    );
    let _ = writeln!(
        out,
        "- **{}**: {cmd_cell}",
        pick_for(loc, "启动命令", "Command")
    );
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "触发策略", "Triggers"),
        triggers.join(" · ")
    );
    let _ = writeln!(
        out,
        "- **{}**: {wd_cell}",
        pick_for(loc, "工作目录", "WorkingDirectory")
    );

    format_log_tail_section(
        &mut out,
        "StandardOutPath (stdout)",
        snapshot.stdout_tail.as_ref(),
        loc,
    );
    format_log_tail_section(
        &mut out,
        "StandardErrorPath (stderr)",
        snapshot.stderr_tail.as_ref(),
        loc,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "appcycle_startup_logs_{tag}_{}_{nanos}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn read_tail_sanitizes_control_chars_and_handles_empty_or_missing() {
        let dir = make_temp_dir("sanitize");
        let log_path = dir.join("agent.log");
        std::fs::write(
            &log_path,
            "line1 \x1b[31mred\x1b[0m\nline2 \x1b]52;c;abc\x07ok\x08\n",
        )
        .expect("write log");

        let tail = read_launchd_log_tail(&log_path.to_string_lossy(), 40, 64 * 1024);
        assert_eq!(tail.status, LogTailStatus::Ok);
        assert!(!tail.truncated);
        assert_eq!(tail.lines, vec!["line1 red", "line2 ok "]);
        assert!(tail.file_size_bytes > 0);

        let empty_path = dir.join("empty.log");
        std::fs::write(&empty_path, b"").expect("write empty");
        let empty_tail = read_launchd_log_tail(&empty_path.to_string_lossy(), 40, 64 * 1024);
        assert_eq!(empty_tail.status, LogTailStatus::Ok);
        assert!(empty_tail.lines.is_empty());
        assert_eq!(empty_tail.file_size_bytes, 0);
        assert!(!empty_tail.truncated);

        let missing = dir.join("missing.log");
        let missing_tail = read_launchd_log_tail(&missing.to_string_lossy(), 40, 64 * 1024);
        assert_eq!(missing_tail.status, LogTailStatus::NotFound);

        let blank_tail = read_launchd_log_tail("   ", 40, 64 * 1024);
        assert_eq!(blank_tail.status, LogTailStatus::NotConfigured);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_tail_truncates_by_max_bytes_and_max_lines_from_end() {
        let dir = make_temp_dir("truncate");
        let big_log = dir.join("big.log");
        let mut content = String::new();
        for i in 1..=200 {
            content.push_str(&format!("entry-{i:03}-payload-0123456789abcdef\n"));
        }
        std::fs::write(&big_log, content.as_bytes()).expect("write big log");

        // 限制 max_bytes 为 512 字节且 max_lines 为 5 行，只应保留最后 5 行完整内容
        let tail = read_launchd_log_tail(&big_log.to_string_lossy(), 5, 512);
        assert_eq!(tail.status, LogTailStatus::Ok);
        assert!(tail.truncated);
        assert_eq!(tail.file_size_bytes, content.len() as u64);
        assert_eq!(tail.lines.len(), 5);
        assert_eq!(tail.lines[0], "entry-196-payload-0123456789abcdef");
        assert_eq!(tail.lines[4], "entry-200-payload-0123456789abcdef");

        // 文件小于 max_bytes 但行数超出 max_lines，也应截取最后 N 行并标记 truncated
        let tail_lines_only = read_launchd_log_tail(&big_log.to_string_lossy(), 3, 64 * 1024);
        assert_eq!(tail_lines_only.status, LogTailStatus::Ok);
        assert!(tail_lines_only.truncated);
        assert_eq!(tail_lines_only.lines.len(), 3);
        assert_eq!(
            tail_lines_only.lines[2],
            "entry-200-payload-0123456789abcdef"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn read_tail_rejects_unsafe_paths_symlinks_and_directories() {
        let dir = make_temp_dir("unsafe");
        let real_log = dir.join("real.log");
        std::fs::write(&real_log, b"secret\n").expect("write real");
        let link_log = dir.join("link.log");
        std::os::unix::fs::symlink(&real_log, &link_log).expect("symlink");

        assert_eq!(
            read_launchd_log_tail("relative/path.log", 40, 1024).status,
            LogTailStatus::UnsafePath
        );
        assert_eq!(
            read_launchd_log_tail("/tmp/../etc/passwd", 40, 1024).status,
            LogTailStatus::UnsafePath
        );
        assert_eq!(
            read_launchd_log_tail("/tmp/bad\npath.log", 40, 1024).status,
            LogTailStatus::UnsafePath
        );
        assert_eq!(
            read_launchd_log_tail("~other/test.log", 40, 1024).status,
            LogTailStatus::UnsafePath
        );
        assert_eq!(
            read_launchd_log_tail(&link_log.to_string_lossy(), 40, 1024).status,
            LogTailStatus::UnsafePath
        );
        assert_eq!(
            read_launchd_log_tail(&dir.to_string_lossy(), 40, 1024).status,
            LogTailStatus::UnsafePath
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspect_with_logs_and_bilingual_markdown_render_complete_diagnostic() {
        let dir = make_temp_dir("inspect");
        let out_log = dir.join("stdout.log");
        let err_log = dir.join("stderr.log");
        std::fs::write(&out_log, "boot ok\nlistening on :9000\n").expect("write out");
        std::fs::write(&err_log, "```fence-break\nfatal: port busy\n").expect("write err");

        let plist_path = dir.join("com.example.worker.plist");
        let plist_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.example.worker</string>
  <key>ProgramArguments</key>
  <array>
    <string>/usr/local/bin/worker</string>
    <string>--port</string>
    <string>9000</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StartInterval</key><integer>300</integer>
  <key>WorkingDirectory</key><string>/var/tmp/worker</string>
  <key>StandardOutPath</key><string>{}</string>
  <key>StandardErrorPath</key><string>{}</string>
</dict>
</plist>"#,
            out_log.display(),
            err_log.display()
        );
        std::fs::write(&plist_path, plist_xml).expect("write plist");

        let snap = inspect_startup_item_with_logs(&plist_path, 40).expect("inspect with logs");
        assert_eq!(snap.inspection.label, "com.example.worker");
        assert_eq!(
            snap.stdout_tail.as_ref().map(|t| &t.status),
            Some(&LogTailStatus::Ok)
        );
        assert_eq!(snap.stderr_tail.as_ref().map(|t| t.lines.len()), Some(2));

        let zh = format_startup_detail_markdown(&snap, Locale::ZhHans);
        assert!(zh.contains("# launchd · com.example.worker"));
        assert!(zh.contains("启动命令"));
        assert!(zh.contains("/usr/local/bin/worker --port 9000"));
        assert!(zh.contains("RunAtLoad=true"));
        assert!(zh.contains("300 秒"));
        assert!(zh.contains("listening on :9000"));
        assert!(zh.contains("````log"));
        assert!(zh.contains("fatal: port busy"));

        let en = format_startup_detail_markdown(&snap, Locale::En);
        assert!(en.contains("Command"));
        assert!(en.contains("Triggers"));
        assert!(en.contains("300s"));
        assert!(en.contains("WorkingDirectory"));
        assert!(en.contains("StandardOutPath (stdout)"));
        assert!(en.contains("StandardErrorPath (stderr)"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_handles_unconfigured_and_missing_log_streams() {
        let dir = make_temp_dir("md_missing");
        let missing_err = dir.join("missing.err.log");
        let plist_path = dir.join("com.example.minimal.plist");
        let plist_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>Label</key><string>com.example.minimal</string>
  <key>StandardErrorPath</key><string>{}</string>
</dict>
</plist>"#,
            missing_err.display()
        );
        std::fs::write(&plist_path, plist_xml).expect("write plist");

        let snap = inspect_startup_item_with_logs(&plist_path, 40).expect("inspect minimal");
        assert!(snap.stdout_tail.is_none());
        assert_eq!(
            snap.stderr_tail.as_ref().map(|t| &t.status),
            Some(&LogTailStatus::NotFound)
        );

        let zh = format_startup_detail_markdown(&snap, Locale::ZhHans);
        assert!(zh.contains("plist 未配置日志路径"));
        assert!(zh.contains("日志文件尚未生成或不存在"));

        let en = format_startup_detail_markdown(&snap, Locale::En);
        assert!(en.contains("Not configured in plist"));
        assert!(en.contains("Log file does not exist yet"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_tail_handles_utf8_boundary_and_zero_line_limit() {
        let dir = make_temp_dir("utf8_boundary");
        let log_path = dir.join("utf8.log");
        let payload = format!("{}\n末尾中文日志行\n", "中".repeat(40));
        std::fs::write(&log_path, payload.as_bytes()).expect("write utf8 log");

        // 从多字节字符中间截断，仍能安全跳过残缺首行并完整保留末尾中文行
        let tail = read_launchd_log_tail(&log_path.to_string_lossy(), 10, 32);
        assert_eq!(tail.status, LogTailStatus::Ok);
        assert!(tail.truncated);
        assert_eq!(tail.lines, vec!["末尾中文日志行"]);

        // max_lines == 0 时不读取内容但保留文件体积与截断标记
        let zero_lines = read_launchd_log_tail(&log_path.to_string_lossy(), 0, 1024);
        assert_eq!(zero_lines.status, LogTailStatus::Ok);
        assert!(zero_lines.lines.is_empty());
        assert_eq!(zero_lines.file_size_bytes, payload.len() as u64);
        assert!(zero_lines.truncated);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
