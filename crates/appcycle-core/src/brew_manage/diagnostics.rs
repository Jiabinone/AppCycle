//! Homebrew 后台服务 plist 安全解析、尾部日志限流读取与 Markdown 诊断单生成。

use std::fs::OpenOptions;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::brew_manage::BrewServiceEntry;
use crate::fs_utils::{expand_home, home_dir, shorten_home};
use crate::homebrew::is_valid_brew_package_name;
use crate::i18n::{Locale, pick, pick_for};
use crate::plist_safe::{MAX_PLIST_BYTES, read_plist_value_safe, sanitize_terminal_text};

/// 单次尾部日志读取默认/最大字节上限（8 KiB）。
pub const MAX_LOG_TAIL_BYTES: usize = 8 * 1024;
pub const DEFAULT_LOG_TAIL_BYTES: usize = MAX_LOG_TAIL_BYTES;
/// 单次尾部日志默认最大保留行数。
pub const DEFAULT_LOG_TAIL_LINES: usize = 40;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedServicePlist {
    pub program_arguments: Vec<String>,
    pub working_directory: Option<String>,
    pub run_at_load: Option<bool>,
    pub keep_alive: Option<bool>,
    pub stdout_path: Option<String>,
    pub stderr_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrewServiceDiagnostics {
    pub service_name: String,
    pub status: String,
    pub user: String,
    pub plist_path: String,
    pub program_arguments: Vec<String>,
    pub working_directory: Option<String>,
    pub run_at_load: Option<bool>,
    pub keep_alive: Option<bool>,
    pub stdout_path: Option<String>,
    pub stderr_path: Option<String>,
    pub stdout_tail: Option<String>,
    pub stderr_tail: Option<String>,
    pub error_hint: Option<String>,
}

fn non_empty_trimmed(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn io_err(zh: &'static str, en: &'static str, e: impl std::fmt::Display) -> String {
    format!("{}: {}", pick(zh, en), e)
}

fn dict_trimmed_str(dict: &plist::Dictionary, key: &str) -> Option<String> {
    dict.get(key)
        .and_then(|v| v.as_string())
        .and_then(non_empty_trimmed)
}

fn parse_service_plist_dict(dict: &plist::Dictionary) -> ParsedServicePlist {
    let mut program_arguments = Vec::new();
    if let Some(plist::Value::Array(items)) = dict.get("ProgramArguments") {
        for item in items {
            if let plist::Value::String(s) = item
                && let Some(clean) = non_empty_trimmed(s)
            {
                program_arguments.push(clean);
            }
        }
    }
    if program_arguments.is_empty()
        && let Some(clean) = dict_trimmed_str(dict, "Program")
    {
        program_arguments.push(clean);
    }

    let keep_alive = match dict.get("KeepAlive") {
        Some(plist::Value::Boolean(b)) => Some(*b),
        Some(plist::Value::Dictionary(sub)) => Some(!sub.is_empty()),
        _ => None,
    };

    ParsedServicePlist {
        program_arguments,
        working_directory: dict_trimmed_str(dict, "WorkingDirectory"),
        run_at_load: dict.get("RunAtLoad").and_then(|v| v.as_boolean()),
        keep_alive,
        stdout_path: dict_trimmed_str(dict, "StandardOutPath"),
        stderr_path: dict_trimmed_str(dict, "StandardErrorPath"),
    }
}

/// 从内存字节安全解析 launchd 服务 plist 的关键诊断字段（兼容 XML 与 bplist）。
pub fn parse_service_plist_bytes(bytes: &[u8]) -> Result<ParsedServicePlist, String> {
    if (bytes.len() as u64) > MAX_PLIST_BYTES {
        return Err(pick("plist 体积超出安全上限", "plist size exceeds safety limit").to_string());
    }
    let val = plist::Value::from_reader(Cursor::new(bytes))
        .map_err(|e| io_err("解析服务 plist 失败", "Failed to parse service plist", e))?;
    let dict = val.into_dictionary().ok_or_else(|| {
        pick(
            "服务 plist 顶层结构不是 Dictionary",
            "Service plist root is not a Dictionary",
        )
        .to_string()
    })?;
    Ok(parse_service_plist_dict(&dict))
}

fn open_regular_file_nonblock_nofollow(path: &Path) -> Result<std::fs::File, String> {
    let lmeta = std::fs::symlink_metadata(path)
        .map_err(|e| io_err("无法读取日志文件元数据", "Failed to read log metadata", e))?;
    if lmeta.file_type().is_symlink() || !lmeta.is_file() {
        return Err(pick(
            "拒绝读取符号链接或非常规日志文件",
            "Refusing to read symbolic link or non-regular log file",
        )
        .to_string());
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
            .map_err(|e| io_err("安全打开日志文件失败", "Failed to safely open log file", e))?
    };

    #[cfg(not(unix))]
    let file = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| io_err("打开日志文件失败", "Failed to open log file", e))?;

    let fmeta = file.metadata().map_err(|e| {
        io_err(
            "读取日志句柄元数据失败",
            "Failed to read log handle metadata",
            e,
        )
    })?;
    if !fmeta.is_file() {
        return Err(pick(
            "打开后复核发现非常规日志文件",
            "Post-open verification found non-regular log file",
        )
        .to_string());
    }
    Ok(file)
}

/// 安全限流读取日志文件尾部：拒绝符号链接与 FIFO/设备文件，大文件仅从末尾 seek 读取至多 `max_bytes`（上限 8 KiB），
/// 截断保留最后 `max_lines` 行并净化控制字符与 ANSI/OSC 序列。
pub fn read_log_tail_safe(
    path: &Path,
    max_bytes: usize,
    max_lines: usize,
) -> Result<String, String> {
    let mut file = open_regular_file_nonblock_nofollow(path)?;
    if max_bytes == 0 || max_lines == 0 {
        return Ok(String::new());
    }

    let len = file
        .metadata()
        .map_err(|e| io_err("读取日志文件长度失败", "Failed to read log file size", e))?
        .len();
    if len == 0 {
        return Ok(String::new());
    }

    let bounded_bytes = max_bytes.min(MAX_LOG_TAIL_BYTES) as u64;
    let seeked = len > bounded_bytes;
    if seeked {
        let offset = -(bounded_bytes as i64);
        file.seek(SeekFrom::End(offset))
            .map_err(|e| io_err("定位日志文件尾部失败", "Failed to seek log file tail", e))?;
    }

    let mut buf = Vec::with_capacity((len.min(bounded_bytes)) as usize);
    file.take(bounded_bytes)
        .read_to_end(&mut buf)
        .map_err(|e| io_err("读取日志文件尾部失败", "Failed to read log file tail", e))?;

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
    let start = all_lines.len().saturating_sub(max_lines);
    let cleaned: Vec<String> = all_lines[start..]
        .iter()
        .map(|line| sanitize_terminal_text(line))
        .collect();
    Ok(cleaned.join("\n"))
}

fn resolve_plist_candidate(entry: &BrewServiceEntry) -> Option<PathBuf> {
    let raw = entry.plist_path.trim();
    if !raw.is_empty() {
        return Some(expand_home(raw));
    }
    if !is_valid_brew_package_name(&entry.name) {
        return None;
    }
    let plist_name = format!("homebrew.mxcl.{}.plist", entry.name);
    if let Some(home) = home_dir() {
        let user_agent = home.join("Library/LaunchAgents").join(&plist_name);
        if std::fs::symlink_metadata(&user_agent).is_ok() {
            return Some(user_agent);
        }
    }
    let sys_daemon = PathBuf::from("/Library/LaunchDaemons").join(&plist_name);
    if std::fs::symlink_metadata(&sys_daemon).is_ok() {
        return Some(sys_daemon);
    }
    None
}

fn push_hint(target: &mut Option<String>, note: String) {
    match target {
        Some(existing) if !existing.is_empty() => {
            existing.push_str("; ");
            existing.push_str(&note);
        }
        _ => *target = Some(note),
    }
}

fn try_read_configured_log(
    label: &str,
    raw_path: Option<&str>,
    error_hint: &mut Option<String>,
) -> Option<String> {
    let path_str = raw_path?;
    let expanded = expand_home(path_str);
    match std::fs::symlink_metadata(&expanded) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            push_hint(
                error_hint,
                format!(
                    "{} ({}): {}",
                    label,
                    sanitize_terminal_text(path_str),
                    sanitize_terminal_text(&e.to_string())
                ),
            );
            None
        }
        Ok(_) => {
            match read_log_tail_safe(&expanded, DEFAULT_LOG_TAIL_BYTES, DEFAULT_LOG_TAIL_LINES) {
                Ok(tail) => Some(tail),
                Err(e) => {
                    push_hint(
                        error_hint,
                        format!(
                            "{} ({}): {}",
                            label,
                            sanitize_terminal_text(path_str),
                            sanitize_terminal_text(&e)
                        ),
                    );
                    None
                }
            }
        }
    }
}

/// 采集指定 Homebrew 后台服务的 plist 配置与 stdout/stderr 尾部日志（纯只读、安全降级）。
pub fn inspect_brew_service_diagnostics(entry: &BrewServiceEntry) -> BrewServiceDiagnostics {
    let mut error_hint: Option<String> = None;
    let resolved_plist = resolve_plist_candidate(entry);
    let plist_display = if !entry.plist_path.trim().is_empty() {
        entry.plist_path.trim().to_string()
    } else if let Some(ref p) = resolved_plist {
        shorten_home(p)
    } else {
        String::new()
    };

    let parsed = match resolved_plist {
        Some(ref path) => match read_plist_value_safe(path) {
            Ok(val) => match val.into_dictionary() {
                Some(dict) => parse_service_plist_dict(&dict),
                None => {
                    push_hint(
                        &mut error_hint,
                        pick(
                            "服务 plist 顶层结构不是 Dictionary",
                            "Service plist root is not a Dictionary",
                        )
                        .to_string(),
                    );
                    ParsedServicePlist::default()
                }
            },
            Err(e) => {
                push_hint(&mut error_hint, sanitize_terminal_text(&e));
                ParsedServicePlist::default()
            }
        },
        None => {
            push_hint(
                &mut error_hint,
                pick(
                    "未发现服务的 LaunchAgent/LaunchDaemon plist 文件",
                    "No LaunchAgent/LaunchDaemon plist found for this service",
                )
                .to_string(),
            );
            ParsedServicePlist::default()
        }
    };

    let stdout_tail =
        try_read_configured_log("stdout", parsed.stdout_path.as_deref(), &mut error_hint);
    let stderr_tail =
        try_read_configured_log("stderr", parsed.stderr_path.as_deref(), &mut error_hint);

    BrewServiceDiagnostics {
        service_name: entry.name.clone(),
        status: entry.status.clone(),
        user: entry.user.clone(),
        plist_path: plist_display,
        program_arguments: parsed.program_arguments,
        working_directory: parsed.working_directory,
        run_at_load: parsed.run_at_load,
        keep_alive: parsed.keep_alive,
        stdout_path: parsed.stdout_path,
        stderr_path: parsed.stderr_path,
        stdout_tail,
        stderr_tail,
        error_hint,
    }
}

fn sanitize_multiline_tail(raw: &str) -> String {
    raw.lines()
        .map(sanitize_terminal_text)
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_code_fence(lang: &str, body: &str) -> String {
    let fence = if body.contains("```") { "````" } else { "```" };
    format!("{fence}{lang}\n{body}\n{fence}")
}

fn format_opt_bool(val: Option<bool>, loc: Locale) -> &'static str {
    match val {
        Some(true) => pick_for(loc, "是 (true)", "true"),
        Some(false) => pick_for(loc, "否 (false)", "false"),
        None => pick_for(loc, "未设置", "unset"),
    }
}

fn append_md_tail_section(
    out: &mut String,
    heading: &str,
    tail: Option<&str>,
    unavailable_msg: &str,
    loc: Locale,
) {
    out.push_str(heading);
    match tail {
        Some(t) if !t.trim().is_empty() => {
            out.push_str(&format_code_fence("log", &sanitize_multiline_tail(t)));
            out.push('\n');
        }
        Some(_) => out.push_str(pick_for(
            loc,
            "_（日志文件为空）_\n",
            "_(log file is empty)_\n",
        )),
        None => out.push_str(unavailable_msg),
    }
}

/// 生成可直接复制粘贴给同事或 AI 排障的双语 Markdown 服务诊断单。
pub fn format_brew_service_diagnostics_markdown(
    diag: &BrewServiceDiagnostics,
    loc: Locale,
) -> String {
    let name = sanitize_terminal_text(&diag.service_name);
    let status = sanitize_terminal_text(&diag.status);
    let user = non_empty_trimmed(&diag.user)
        .map(|s| sanitize_terminal_text(&s))
        .unwrap_or_else(|| pick_for(loc, "未指定", "default").to_string());
    let plist_path = non_empty_trimmed(&diag.plist_path)
        .map(|s| sanitize_terminal_text(&s))
        .unwrap_or_else(|| pick_for(loc, "无", "none").to_string());
    let cmd = if diag.program_arguments.is_empty() {
        pick_for(loc, "未知（未解析到 ProgramArguments）", "unknown").to_string()
    } else {
        diag.program_arguments
            .iter()
            .map(|a| sanitize_terminal_text(a))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let workdir = diag
        .working_directory
        .as_deref()
        .map(sanitize_terminal_text)
        .unwrap_or_else(|| pick_for(loc, "未设置", "unset").to_string());
    let stdout_path = diag
        .stdout_path
        .as_deref()
        .map(sanitize_terminal_text)
        .unwrap_or_else(|| pick_for(loc, "未配置", "not configured").to_string());
    let stderr_path = diag
        .stderr_path
        .as_deref()
        .map(sanitize_terminal_text)
        .unwrap_or_else(|| pick_for(loc, "未配置", "not configured").to_string());
    let flags = format!(
        "{} / {}",
        format_opt_bool(diag.run_at_load, loc),
        format_opt_bool(diag.keep_alive, loc)
    );

    let title = match loc {
        Locale::ZhHans => format!("# Homebrew 服务诊断单：{}\n\n", name),
        Locale::En => format!("# Homebrew Service Diagnostics: {}\n\n", name),
    };
    let mut out = title;
    let rows = [
        ("服务状态", "Status", status),
        ("运行用户", "User", user),
        ("Plist 路径", "Plist Path", plist_path),
        ("启动命令", "Command", cmd),
        ("工作目录", "Working Directory", workdir),
        ("RunAtLoad / KeepAlive", "RunAtLoad / KeepAlive", flags),
        ("标准输出路径", "StandardOutPath", stdout_path),
        ("错误输出路径", "StandardErrorPath", stderr_path),
    ];
    for (zh, en, val) in rows {
        out.push_str(&format!("- **{}**: `{}`\n", pick_for(loc, zh, en), val));
    }
    if let Some(ref hint) = diag.error_hint {
        out.push_str(&format!(
            "- **{}**: {}\n",
            pick_for(loc, "诊断提示", "Diagnostic Hint"),
            sanitize_terminal_text(hint)
        ));
    }

    append_md_tail_section(
        &mut out,
        pick_for(
            loc,
            "\n## 标准输出尾部日志 (stdout)\n\n",
            "\n## Standard Output Tail (stdout)\n\n",
        ),
        diag.stdout_tail.as_deref(),
        pick_for(
            loc,
            "_（未读取到 stdout 日志）_\n",
            "_(stdout log unavailable)_\n",
        ),
        loc,
    );
    append_md_tail_section(
        &mut out,
        pick_for(
            loc,
            "\n## 错误输出尾部日志 (stderr)\n\n",
            "\n## Standard Error Tail (stderr)\n\n",
        ),
        diag.stderr_tail.as_deref(),
        pick_for(
            loc,
            "_（未读取到 stderr 日志）_\n",
            "_(stderr log unavailable)_\n",
        ),
        loc,
    );
    out
}

fn push_console_tail(lines: &mut Vec<String>, stream: &str, tail: Option<&str>, loc: Locale) {
    if let Some(raw) = tail {
        let clean = sanitize_multiline_tail(raw);
        if !clean.trim().is_empty() {
            lines.push(format!(
                "--- {} ({} {}) ---",
                stream,
                clean.lines().count(),
                pick_for(loc, "行", "lines")
            ));
            lines.push(clean);
        }
    }
}

/// 生成写入内置折叠控制台的诊断日志块：`(标准输出信息块, 错误与告警输出块)`。
pub fn format_brew_service_console_blocks(
    diag: &BrewServiceDiagnostics,
    loc: Locale,
) -> (String, String) {
    let mut info = Vec::new();
    let mut err = Vec::new();
    let name = sanitize_terminal_text(&diag.service_name);
    let status = sanitize_terminal_text(&diag.status);
    let plist_str = non_empty_trimmed(&diag.plist_path)
        .map(|s| sanitize_terminal_text(&s))
        .unwrap_or_else(|| pick_for(loc, "未提供", "none").to_string());
    info.push(format!(
        "=== {} ({}) | plist: {} ===",
        name, status, plist_str
    ));

    if !diag.program_arguments.is_empty() {
        let cmd = diag
            .program_arguments
            .iter()
            .map(|a| sanitize_terminal_text(a))
            .collect::<Vec<_>>()
            .join(" ");
        info.push(format!("{}: {}", pick_for(loc, "启动命令", "Command"), cmd));
    }
    if let Some(ref wd) = diag.working_directory {
        info.push(format!(
            "{}: {}",
            pick_for(loc, "工作目录", "WorkDir"),
            sanitize_terminal_text(wd)
        ));
    }
    if diag.run_at_load.is_some() || diag.keep_alive.is_some() {
        info.push(format!(
            "RunAtLoad: {} | KeepAlive: {}",
            format_opt_bool(diag.run_at_load, loc),
            format_opt_bool(diag.keep_alive, loc)
        ));
    }
    if let Some(ref p) = diag.stdout_path {
        info.push(format!("StandardOutPath: {}", sanitize_terminal_text(p)));
    }
    if let Some(ref p) = diag.stderr_path {
        info.push(format!("StandardErrorPath: {}", sanitize_terminal_text(p)));
    }
    push_console_tail(&mut info, "stdout", diag.stdout_tail.as_deref(), loc);

    if let Some(ref hint) = diag.error_hint {
        err.push(format!(
            "{}: {}",
            pick_for(loc, "诊断提示", "Hint"),
            sanitize_terminal_text(hint)
        ));
    }
    push_console_tail(&mut err, "stderr", diag.stderr_tail.as_deref(), loc);

    (info.join("\n"), err.join("\n"))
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
            "appcycle_brew_diag_{}_{}_{}",
            tag,
            std::process::id(),
            nanos
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn parse_service_plist_bytes_extracts_launchd_fields() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>homebrew.mxcl.postgresql@16</string>
    <key>ProgramArguments</key>
    <array>
        <string>/opt/homebrew/opt/postgresql@16/bin/postgres</string>
        <string>-D</string>
        <string>/opt/homebrew/var/postgresql@16</string>
    </array>
    <key>WorkingDirectory</key>
    <string>/opt/homebrew/var</string>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>Crashed</key>
        <true/>
    </dict>
    <key>StandardOutPath</key>
    <string>/opt/homebrew/var/log/postgresql@16.log</string>
    <key>StandardErrorPath</key>
    <string>/opt/homebrew/var/log/postgresql@16.err.log</string>
</dict>
</plist>"#;

        let parsed = parse_service_plist_bytes(xml.as_bytes()).expect("parse plist");
        assert_eq!(
            parsed.program_arguments,
            vec![
                "/opt/homebrew/opt/postgresql@16/bin/postgres",
                "-D",
                "/opt/homebrew/var/postgresql@16"
            ]
        );
        assert_eq!(
            parsed.working_directory.as_deref(),
            Some("/opt/homebrew/var")
        );
        assert_eq!(parsed.run_at_load, Some(true));
        assert_eq!(parsed.keep_alive, Some(true));
        assert_eq!(
            parsed.stdout_path.as_deref(),
            Some("/opt/homebrew/var/log/postgresql@16.log")
        );
        assert_eq!(
            parsed.stderr_path.as_deref(),
            Some("/opt/homebrew/var/log/postgresql@16.err.log")
        );
    }

    #[test]
    fn read_log_tail_safe_bounds_large_files_and_sanitizes_ansi() {
        let dir = make_temp_dir("tail");
        let log_path = dir.join("service.log");

        let mut content = String::new();
        for idx in 1..=350 {
            content.push_str(&format!(
                "2026-12-31T10:00:00Z INFO line-{:03} \x1b[31mred\x1b[0m\x1b]52;c;abc\x07 payload-padding-0123456789abcdef\n",
                idx
            ));
        }
        assert!(content.len() > DEFAULT_LOG_TAIL_BYTES);
        std::fs::write(&log_path, &content).expect("write large log");

        let tail = read_log_tail_safe(&log_path, DEFAULT_LOG_TAIL_BYTES, 15).expect("read tail");
        let lines: Vec<&str> = tail.lines().collect();
        assert_eq!(lines.len(), 15);
        assert!(lines[0].contains("line-336"));
        assert!(lines[14].contains("line-350"));
        assert!(!tail.contains('\x1b'));
        assert!(!tail.contains("52;c;abc"));
        assert!(lines[14].contains("red payload-padding"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn read_log_tail_safe_rejects_symlinks_and_directories() {
        let dir = make_temp_dir("symlink");
        let real_log = dir.join("real.log");
        std::fs::write(&real_log, "secret line\n").expect("write real");
        let link_log = dir.join("link.log");
        std::os::unix::fs::symlink(&real_log, &link_log).expect("symlink");

        assert!(read_log_tail_safe(&real_log, 4096, 20).is_ok());
        assert!(read_log_tail_safe(&link_log, 4096, 20).is_err());
        assert!(read_log_tail_safe(&dir, 4096, 20).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspect_brew_service_diagnostics_reads_plist_and_degrades_gracefully() {
        let dir = make_temp_dir("inspect");
        let out_log = dir.join("svc.out.log");
        let err_log = dir.join("svc.err.log");
        std::fs::write(&out_log, "ready on port 6379\n").expect("write out");
        std::fs::write(&err_log, "warn: maxclients adjusted\n").expect("write err");

        let plist_path = dir.join("homebrew.mxcl.redis.plist");
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
    <key>ProgramArguments</key>
    <array><string>/opt/homebrew/bin/redis-server</string></array>
    <key>WorkingDirectory</key><string>/opt/homebrew/var</string>
    <key>RunAtLoad</key><false/>
    <key>KeepAlive</key><true/>
    <key>StandardOutPath</key><string>{}</string>
    <key>StandardErrorPath</key><string>{}</string>
</dict></plist>"#,
            out_log.display(),
            err_log.display()
        );
        std::fs::write(&plist_path, xml).expect("write plist");

        let entry = BrewServiceEntry {
            name: "redis".to_string(),
            status: "started".to_string(),
            user: "tester".to_string(),
            plist_path: plist_path.to_string_lossy().to_string(),
        };
        let diag = inspect_brew_service_diagnostics(&entry);
        assert_eq!(diag.service_name, "redis");
        assert_eq!(
            diag.program_arguments,
            vec!["/opt/homebrew/bin/redis-server"]
        );
        assert_eq!(diag.stdout_tail.as_deref(), Some("ready on port 6379"));
        assert_eq!(
            diag.stderr_tail.as_deref(),
            Some("warn: maxclients adjusted")
        );
        assert!(diag.error_hint.is_none());

        // 缺失 plist 时优雅降级
        let missing = BrewServiceEntry {
            name: "ghost".to_string(),
            status: "error".to_string(),
            user: String::new(),
            plist_path: dir.join("missing.plist").to_string_lossy().to_string(),
        };
        let degraded = inspect_brew_service_diagnostics(&missing);
        assert_eq!(degraded.service_name, "ghost");
        assert!(degraded.program_arguments.is_empty());
        assert!(degraded.error_hint.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_brew_service_diagnostics_markdown_supports_zh_and_en() {
        let diag = BrewServiceDiagnostics {
            service_name: "postgresql@16".to_string(),
            status: "error".to_string(),
            user: "jiabin".to_string(),
            plist_path: "~/Library/LaunchAgents/homebrew.mxcl.postgresql@16.plist".to_string(),
            program_arguments: vec![
                "/opt/homebrew/opt/postgresql@16/bin/postgres".to_string(),
                "-D".to_string(),
                "/opt/homebrew/var/postgresql@16".to_string(),
            ],
            working_directory: Some("/opt/homebrew/var".to_string()),
            run_at_load: Some(true),
            keep_alive: Some(false),
            stdout_path: Some("/opt/homebrew/var/log/pg.log".to_string()),
            stderr_path: Some("/opt/homebrew/var/log/pg.err.log".to_string()),
            stdout_tail: Some("database system is starting up".to_string()),
            stderr_tail: Some("FATAL: lock file already exists".to_string()),
            error_hint: None,
        };

        let zh = format_brew_service_diagnostics_markdown(&diag, Locale::ZhHans);
        assert!(zh.contains("# Homebrew 服务诊断单：postgresql@16"));
        assert!(zh.contains("- **服务状态**: `error`"));
        assert!(zh.contains("## 标准输出尾部日志 (stdout)"));
        assert!(zh.contains("## 错误输出尾部日志 (stderr)"));
        assert!(zh.contains("FATAL: lock file already exists"));

        let en = format_brew_service_diagnostics_markdown(&diag, Locale::En);
        assert!(en.contains("# Homebrew Service Diagnostics: postgresql@16"));
        assert!(en.contains("- **Status**: `error`"));
        assert!(en.contains("## Standard Output Tail (stdout)"));
        assert!(en.contains("## Standard Error Tail (stderr)"));
        assert!(en.contains("database system is starting up"));
    }
}
