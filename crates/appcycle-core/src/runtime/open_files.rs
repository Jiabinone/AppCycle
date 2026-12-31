//! 运行监控单进程打开文件句柄与外置卷宗锁定只读透视引擎（基于 `/usr/sbin/lsof -n -P -w -p <pid> -F ftn`）。

use std::collections::HashSet;
use std::fmt::Write as _;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::fs_utils::{escape_markdown_cell, home_dir};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::plist_safe::sanitize_terminal_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenFileCategory {
    Volume,
    UserFile,
    CacheOrLog,
    SocketOrPipe,
    System,
}

impl OpenFileCategory {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::Volume => pick_for(loc, "外置卷宗", "Volume"),
            Self::UserFile => pick_for(loc, "用户文件", "User File"),
            Self::CacheOrLog => pick_for(loc, "缓存/日志", "Cache/Log"),
            Self::SocketOrPipe => pick_for(loc, "Socket/管道", "Socket/Pipe"),
            Self::System => pick_for(loc, "系统/其他", "System"),
        }
    }

    const fn priority_rank(self) -> u8 {
        match self {
            Self::Volume => 0,
            Self::UserFile => 1,
            Self::CacheOrLog => 2,
            Self::SocketOrPipe => 3,
            Self::System => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFileEntry {
    pub fd: String,
    pub file_type: String,
    pub path: String,
    pub category: OpenFileCategory,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessOpenFilesSummary {
    pub pid: u32,
    pub total_fds: usize,
    pub regular_file_count: usize,
    pub volume_lock_count: usize,
    pub socket_or_pipe_count: usize,
    pub entries: Vec<OpenFileEntry>,
    pub truncated: bool,
}

fn is_socket_or_pipe_type(ft_upper: &str) -> bool {
    matches!(
        ft_upper,
        "IPV4" | "IPV6" | "UNIX" | "PIPE" | "FIFO" | "KQUEUE" | "SYSTM" | "NPOLICY" | "PSXSHM"
    )
}

fn is_cache_or_log_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    path.contains("/Caches/")
        || path.contains("/Cache/")
        || path.contains("/.cache/")
        || path.contains("/Logs/")
        || lower.contains("/logs/")
        || path.starts_with("/tmp/")
        || path.starts_with("/private/tmp/")
        || path.starts_with("/var/tmp/")
        || path.starts_with("/private/var/tmp/")
        || path.contains("/tmp/")
        || lower.ends_with(".log")
        || lower.ends_with(".tmp")
}

fn is_user_home_path(path: &str, home_prefix: Option<&str>) -> bool {
    home_prefix.is_some_and(|prefix| path.starts_with(prefix))
        || path.starts_with("/Users/")
        || path.starts_with("/home/")
        || path.starts_with("~/")
}

fn classify_open_file(file_type: &str, path: &str, home_prefix: Option<&str>) -> OpenFileCategory {
    if path.starts_with("/Volumes/") {
        return OpenFileCategory::Volume;
    }
    let ft_upper = file_type.to_ascii_uppercase();
    if is_socket_or_pipe_type(&ft_upper) {
        return OpenFileCategory::SocketOrPipe;
    }
    if is_cache_or_log_path(path) {
        return OpenFileCategory::CacheOrLog;
    }
    let is_reg_or_dir = matches!(ft_upper.as_str(), "REG" | "DIR" | "");
    if is_reg_or_dir && is_user_home_path(path, home_prefix) {
        return OpenFileCategory::UserFile;
    }
    OpenFileCategory::System
}

#[derive(Default)]
struct PendingFdRecord {
    fd: String,
    file_type: String,
    path: String,
}

fn flush_pending_record(
    pending: &mut Option<PendingFdRecord>,
    home_prefix: Option<&str>,
    seen: &mut HashSet<(String, String)>,
    summary: &mut ProcessOpenFilesSummary,
) {
    let Some(rec) = pending.take() else {
        return;
    };
    if rec.fd.is_empty() {
        return;
    }
    if !seen.insert((rec.fd.clone(), rec.path.clone())) {
        return;
    }

    summary.total_fds = summary.total_fds.saturating_add(1);
    let ft_upper = rec.file_type.to_ascii_uppercase();
    if matches!(ft_upper.as_str(), "REG" | "DIR") {
        summary.regular_file_count = summary.regular_file_count.saturating_add(1);
    }
    if rec.path.starts_with("/Volumes/") {
        summary.volume_lock_count = summary.volume_lock_count.saturating_add(1);
    }
    if matches!(
        ft_upper.as_str(),
        "IPV4" | "IPV6" | "UNIX" | "PIPE" | "FIFO"
    ) {
        summary.socket_or_pipe_count = summary.socket_or_pipe_count.saturating_add(1);
    }

    if !rec.path.is_empty() {
        let category = classify_open_file(&rec.file_type, &rec.path, home_prefix);
        summary.entries.push(OpenFileEntry {
            fd: rec.fd,
            file_type: rec.file_type,
            path: rec.path,
            category,
        });
    }
}

/// 解析 `/usr/sbin/lsof -n -P -p <pid> -F ftn` 的机器可读字段流（纯函数）。
pub fn parse_lsof_field_output(pid: u32, raw: &str, max_entries: usize) -> ProcessOpenFilesSummary {
    let home_prefix = home_dir().map(|h| {
        let s = h.to_string_lossy();
        let trimmed = s.trim_end_matches('/');
        format!("{trimmed}/")
    });
    let mut summary = ProcessOpenFilesSummary {
        pid,
        ..Default::default()
    };
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut pending: Option<PendingFdRecord> = None;

    for line in raw.lines() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with('p') {
            flush_pending_record(
                &mut pending,
                home_prefix.as_deref(),
                &mut seen,
                &mut summary,
            );
            continue;
        }
        if let Some(fd_val) = line.strip_prefix('f') {
            flush_pending_record(
                &mut pending,
                home_prefix.as_deref(),
                &mut seen,
                &mut summary,
            );
            let fd = sanitize_terminal_text(fd_val.trim());
            if !fd.is_empty() {
                pending = Some(PendingFdRecord {
                    fd,
                    ..Default::default()
                });
            }
            continue;
        }
        if let Some(type_val) = line.strip_prefix('t') {
            if let Some(rec) = pending.as_mut() {
                rec.file_type = sanitize_terminal_text(type_val.trim());
            }
            continue;
        }
        if let Some(name_val) = line.strip_prefix('n')
            && let Some(rec) = pending.as_mut()
        {
            rec.path = sanitize_terminal_text(name_val.trim());
        }
    }
    flush_pending_record(
        &mut pending,
        home_prefix.as_deref(),
        &mut seen,
        &mut summary,
    );

    summary
        .entries
        .sort_by_key(|entry| entry.category.priority_rank());

    if summary.entries.len() > max_entries {
        summary.entries.truncate(max_entries);
        summary.truncated = true;
    }

    summary
}

/// 只读探测指定进程的打开文件句柄与 `/Volumes/` 外置卷宗占用情况。
pub fn inspect_process_open_files(
    pid: u32,
    max_entries: usize,
) -> Result<ProcessOpenFilesSummary, String> {
    let loc = current_locale();
    if pid == 0 {
        return Err(pick_for(loc, "无效的进程 PID", "Invalid process PID").to_string());
    }
    let output = Command::new("/usr/sbin/lsof")
        .args(["-n", "-P", "-w", "-p", &pid.to_string(), "-F", "ftn"])
        .output()
        .map_err(|e| match loc {
            Locale::ZhHans => format!("无法执行 lsof 读取进程句柄 (PID {}): {}", pid, e),
            Locale::En => format!("Failed to run lsof for process (PID {}): {}", pid, e),
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let summary = parse_lsof_field_output(pid, &stdout, max_entries);

    if !output.status.success() && summary.total_fds == 0 {
        return Err(match loc {
            Locale::ZhHans => {
                format!("进程已退出或无权限读取打开文件 (PID {})", pid)
            }
            Locale::En => {
                format!(
                    "Process exited or permission denied when reading open files (PID {})",
                    pid
                )
            }
        });
    }

    Ok(summary)
}

fn clean_md(raw: &str) -> String {
    escape_markdown_cell(&sanitize_terminal_text(raw))
}

/// 生成进程打开文件句柄与卷宗锁定清单 Markdown 报告（已转义单元格管道符与换行）。
pub fn format_open_files_markdown(
    summary: &ProcessOpenFilesSummary,
    proc_name: &str,
    loc: Locale,
) -> String {
    let name_disp = {
        let cleaned = clean_md(proc_name);
        if cleaned.is_empty() {
            format!("PID {}", summary.pid)
        } else {
            cleaned
        }
    };

    let mut out = String::with_capacity(1024);
    let _ = writeln!(
        out,
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "### 进程打开文件与卷宗 ({} · PID {})",
                name_disp, summary.pid
            ),
            Locale::En => format!(
                "### Process Open Files & Volumes ({} · PID {})",
                name_disp, summary.pid
            ),
        }
    );
    let _ = writeln!(
        out,
        "{}\n",
        match loc {
            Locale::ZhHans => format!(
                "- 总句柄: {} · 常规文件: {} · 外置卷宗锁定: {} · Socket/管道: {}",
                summary.total_fds,
                summary.regular_file_count,
                summary.volume_lock_count,
                summary.socket_or_pipe_count
            ),
            Locale::En => format!(
                "- Total FDs: {} · Regular Files: {} · Volume Locks: {} · Sockets/Pipes: {}",
                summary.total_fds,
                summary.regular_file_count,
                summary.volume_lock_count,
                summary.socket_or_pipe_count
            ),
        }
    );

    if summary.entries.is_empty() {
        let _ = writeln!(
            out,
            "{}",
            pick_for(
                loc,
                "暂无可读打开文件或网络端点记录。",
                "No readable open files or network endpoints recorded.",
            )
        );
        return out;
    }

    let _ = writeln!(
        out,
        "{}",
        pick_for(
            loc,
            "| FD | 类型 | 类别 | 路径 / 端点 |\n| --- | --- | --- | --- |",
            "| FD | Type | Category | Path / Endpoint |\n| --- | --- | --- | --- |",
        )
    );
    for entry in &summary.entries {
        let fd = clean_md(&entry.fd);
        let ftype = if entry.file_type.trim().is_empty() {
            "—".to_string()
        } else {
            clean_md(&entry.file_type)
        };
        let cat = clean_md(entry.category.label_for(loc));
        let path = clean_md(&entry.path);
        let _ = writeln!(out, "| {} | {} | {} | {} |", fd, ftype, cat, path);
    }
    if summary.truncated {
        let _ = writeln!(
            out,
            "\n{}",
            match loc {
                Locale::ZhHans => format!(
                    "> 注：已按排障优先级截断展示前 {} 条（进程总句柄 {}）。",
                    summary.entries.len(),
                    summary.total_fds
                ),
                Locale::En => format!(
                    "> Note: Truncated to top {} prioritized entries (of {} total FDs).",
                    summary.entries.len(),
                    summary.total_fds
                ),
            }
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_lsof_sorts_by_priority_counts_and_deduplicates() {
        let sample = "\
p4242
fcwd
tDIR
n/System/Applications
f0
tCHR
n/dev/null
f3
tIPv4
n127.0.0.1:5173->127.0.0.1:54321
f4
tPIPE
n->0x123456
f5
tREG
n/Users/alice/Library/Caches/com.app/cache.db
f6
tREG
n/Users/alice/Documents/spec.md
f7
tREG
n/Volumes/ExternalSSD/movie.mov
f7
tREG
n/Volumes/ExternalSSD/movie.mov
f8
tKQUEUE
f9
tFIFO
n/tmp/app.fifo
f10
tREG
n/private/tmp/session.tmp
";
        let sum = parse_lsof_field_output(4242, sample, 40);
        assert_eq!(sum.pid, 4242);
        assert_eq!(sum.total_fds, 10);
        assert_eq!(sum.regular_file_count, 5); // cwd(DIR) + 4 REG
        assert_eq!(sum.volume_lock_count, 1);
        assert_eq!(sum.socket_or_pipe_count, 3); // IPv4 + PIPE + FIFO
        assert!(!sum.truncated);

        // KQUEUE (f8) has no path so excluded from entries; 9 entries remain.
        assert_eq!(sum.entries.len(), 9);
        assert_eq!(sum.entries[0].category, OpenFileCategory::Volume);
        assert_eq!(sum.entries[0].path, "/Volumes/ExternalSSD/movie.mov");
        assert_eq!(sum.entries[1].category, OpenFileCategory::UserFile);
        assert_eq!(sum.entries[1].path, "/Users/alice/Documents/spec.md");
        assert_eq!(sum.entries[2].category, OpenFileCategory::CacheOrLog);
        assert_eq!(sum.entries[3].category, OpenFileCategory::CacheOrLog);
        assert_eq!(sum.entries[4].category, OpenFileCategory::SocketOrPipe);
        assert_eq!(sum.entries[5].category, OpenFileCategory::SocketOrPipe);
        assert_eq!(sum.entries[6].category, OpenFileCategory::SocketOrPipe);
        assert_eq!(sum.entries[7].category, OpenFileCategory::System);
        assert_eq!(sum.entries[8].category, OpenFileCategory::System);
    }

    #[test]
    fn parse_lsof_handles_truncation_and_malformed_or_empty_input() {
        let empty = parse_lsof_field_output(100, "", 40);
        assert_eq!(empty.total_fds, 0);
        assert!(empty.entries.is_empty());
        assert!(!empty.truncated);

        let malformed = "\
tREG
n/orphan/line/without/fd
garbage line
f12
tunix
n/tmp/sock.unix
f13
tREG
n/Users/bob/notes.log
f14
tREG
n/Volumes/USB/backup.dmg
";
        let sum = parse_lsof_field_output(99, malformed, 2);
        assert_eq!(sum.total_fds, 3);
        assert_eq!(sum.volume_lock_count, 1);
        assert!(sum.truncated);
        assert_eq!(sum.entries.len(), 2);
        assert_eq!(sum.entries[0].category, OpenFileCategory::Volume);
        assert_eq!(sum.entries[1].category, OpenFileCategory::CacheOrLog);
    }

    #[test]
    fn inspect_process_open_files_rejects_zero_pid() {
        let err = inspect_process_open_files(0, 40).expect_err("pid 0 should fail");
        assert!(!err.is_empty());
    }

    #[test]
    fn format_open_files_markdown_escapes_pipes_newlines_and_supports_bilingual() {
        let sum = ProcessOpenFilesSummary {
            pid: 777,
            total_fds: 5,
            regular_file_count: 2,
            volume_lock_count: 1,
            socket_or_pipe_count: 1,
            entries: vec![OpenFileEntry {
                fd: "4".to_string(),
                file_type: "REG".to_string(),
                path: "/Volumes/Disk|A\nline2.db".to_string(),
                category: OpenFileCategory::Volume,
            }],
            truncated: true,
        };

        let zh = format_open_files_markdown(&sum, "My|App\nName", Locale::ZhHans);
        assert!(zh.contains("PID 777"));
        assert!(zh.contains("My\\|App Name"));
        assert!(zh.contains("总句柄: 5"));
        assert!(zh.contains("外置卷宗锁定: 1"));
        assert!(zh.contains("/Volumes/Disk\\|A line2.db"));
        assert!(zh.contains("截断展示前 1 条"));

        let en = format_open_files_markdown(&sum, "MyApp", Locale::En);
        assert!(en.contains("Process Open Files & Volumes (MyApp · PID 777)"));
        assert!(en.contains("Total FDs: 5"));
        assert!(en.contains("Volume Locks: 1"));
        assert!(en.contains("| FD | Type | Category | Path / Endpoint |"));
        assert!(en.contains("Truncated to top 1 prioritized entries"));
    }
}
