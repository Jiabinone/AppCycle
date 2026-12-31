use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use plist::Value;

use crate::fs_utils::{
    expand_home, home_dir, now_timestamp_label, shorten_home, write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::models::{StartupItem, StartupScope};

const MAX_XML_EXCERPT_CHARS: usize = 4000;
const CALENDAR_INTERVAL_KEYS: [&str; 5] = ["Month", "Day", "Weekday", "Hour", "Minute"];
const MAX_CALENDAR_ENTRIES: usize = 6;

/// 解析后的 launchd `.plist` 启动配置快照（用于单条排障卡片复制）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupPlistInspection {
    pub label: String,
    pub path: String,
    pub command_line: Option<String>,
    pub run_at_load: Option<bool>,
    pub keep_alive: Option<String>,
    pub start_interval_secs: Option<u64>,
    pub start_calendar_interval: Option<String>,
    pub working_directory: Option<String>,
    pub stdout_path: Option<String>,
    pub stderr_path: Option<String>,
    pub xml_excerpt: String,
}

fn shell_quote_arg(arg: &str) -> String {
    if !arg.is_empty()
        && arg.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b'=' | b':' | b',')
        })
    {
        return arg.to_string();
    }
    format!("'{}'", arg.replace('\'', "'\\''"))
}

fn non_empty_str(dict: &plist::Dictionary, key: &str) -> Option<String> {
    dict.get(key)
        .and_then(Value::as_string)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn format_sorted_dict_entries(dict: &plist::Dictionary) -> String {
    let mut pairs: Vec<(&str, String)> = dict
        .iter()
        .map(|(k, v)| (k.as_str(), summarize_plist_scalar(v)))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(b.0));
    pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn summarize_plist_scalar(val: &Value) -> String {
    match val {
        Value::Boolean(b) => b.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Real(r) => r.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(arr) => format!("[{} items]", arr.len()),
        Value::Dictionary(dict) => format!("{{{}}}", format_sorted_dict_entries(dict)),
        Value::Data(bytes) => format!("<{} bytes>", bytes.len()),
        Value::Date(_) => "<date>".to_string(),
        _ => "<value>".to_string(),
    }
}

fn summarize_keep_alive(val: &Value) -> Option<String> {
    match val {
        Value::Boolean(b) => Some(b.to_string()),
        Value::Dictionary(dict) if dict.is_empty() => Some("dict ({})".to_string()),
        Value::Dictionary(dict) => Some(format!("dict ({})", format_sorted_dict_entries(dict))),
        _ => None,
    }
}

fn format_calendar_int(val: &Value) -> Option<String> {
    val.as_unsigned_integer()
        .map(|n| n.to_string())
        .or_else(|| val.as_signed_integer().map(|n| n.to_string()))
}

fn format_calendar_extra_scalar(val: &Value) -> Option<String> {
    match val {
        Value::Boolean(b) => Some(b.to_string()),
        Value::Integer(_) => format_calendar_int(val),
        Value::Real(r) => Some(r.to_string()),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        _ => None,
    }
}

fn summarize_calendar_dict(dict: &plist::Dictionary) -> Option<String> {
    if dict.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for key in CALENDAR_INTERVAL_KEYS {
        if let Some(formatted) = dict.get(key).and_then(format_calendar_int) {
            parts.push(format!("{key}={formatted}"));
        }
    }
    let mut extras: Vec<(&str, String)> = dict
        .iter()
        .filter(|(k, _)| {
            let key = k.trim();
            !key.is_empty() && !CALENDAR_INTERVAL_KEYS.contains(&k.as_str())
        })
        .filter_map(|(k, v)| format_calendar_extra_scalar(v).map(|val| (k.as_str(), val)))
        .collect();
    extras.sort_by(|a, b| a.0.cmp(b.0));
    for (k, v) in extras {
        parts.push(format!("{k}={v}"));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

/// 将 launchd `StartCalendarInterval`（单字典或字典数组）格式化为可读触发摘要。
pub fn summarize_start_calendar_interval(val: &Value) -> Option<String> {
    match val {
        Value::Dictionary(dict) => summarize_calendar_dict(dict),
        Value::Array(arr) => {
            let entries: Vec<String> = arr
                .iter()
                .filter_map(Value::as_dictionary)
                .filter_map(summarize_calendar_dict)
                .collect();
            if entries.is_empty() {
                None
            } else if entries.len() > MAX_CALENDAR_ENTRIES {
                let omitted = entries.len() - MAX_CALENDAR_ENTRIES;
                Some(format!(
                    "{} (+{omitted})",
                    entries[..MAX_CALENDAR_ENTRIES].join("; ")
                ))
            } else {
                Some(entries.join("; "))
            }
        }
        _ => None,
    }
}

fn truncate_xml_excerpt(raw: &str, max_chars: usize) -> String {
    let total_chars = raw.chars().count();
    if total_chars <= max_chars {
        return raw.trim_end().to_string();
    }
    let prefix: String = raw.chars().take(max_chars).collect();
    let trimmed = prefix.trim_end();
    let omitted = total_chars.saturating_sub(max_chars);
    let note = match current_locale() {
        Locale::ZhHans => format!("<!-- ... 已截断，省略后续 {omitted} 字符 ... -->"),
        Locale::En => format!("<!-- ... truncated ({omitted} chars omitted) ... -->"),
    };
    format!("{trimmed}\n{note}")
}

/// 安全读取并解析 `.plist`（兼容 XML 与 Apple Binary Plist），拒绝符号链接与超限大文件。
pub fn inspect_startup_plist(path: &Path) -> Result<StartupPlistInspection, String> {
    let loc = current_locale();
    let resolved = expand_home(&path.to_string_lossy());
    let meta = std::fs::symlink_metadata(&resolved).map_err(|_| {
        i18n_core::fmt1(
            loc,
            "配置文件不存在：",
            "Configuration file not found: ",
            resolved.display(),
        )
    })?;
    if meta.file_type().is_symlink() {
        return Err(i18n_core::fmt1(
            loc,
            "拒绝读取符号链接 plist 文件：",
            "Refusing to read symbolic link plist: ",
            resolved.display(),
        ));
    }
    if !meta.file_type().is_file() {
        return Err(i18n_core::fmt1(
            loc,
            "配置路径不是常规文件：",
            "Configuration path is not a regular file: ",
            resolved.display(),
        ));
    }

    let val = crate::plist_safe::read_plist_value_safe(&resolved)?;
    let dict = val.as_dictionary().ok_or_else(|| {
        pick_for(
            loc,
            "plist 顶层结构不是字典",
            "plist root is not a dictionary",
        )
        .to_string()
    })?;

    let label = non_empty_str(dict, "Label").unwrap_or_else(|| {
        resolved
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown")
            .to_string()
    });

    let args_cmd = dict
        .get("ProgramArguments")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_string)
                .map(shell_quote_arg)
                .collect::<Vec<_>>()
        })
        .filter(|parts| !parts.is_empty())
        .map(|parts| parts.join(" "));
    let command_line =
        args_cmd.or_else(|| non_empty_str(dict, "Program").map(|s| shell_quote_arg(&s)));

    let run_at_load = dict.get("RunAtLoad").and_then(Value::as_boolean);
    let keep_alive = dict.get("KeepAlive").and_then(summarize_keep_alive);
    let start_interval_secs = dict.get("StartInterval").and_then(|v| {
        v.as_unsigned_integer()
            .or_else(|| v.as_signed_integer().and_then(|n| u64::try_from(n).ok()))
    });
    let start_calendar_interval = dict
        .get("StartCalendarInterval")
        .and_then(summarize_start_calendar_interval);

    let mut xml_buf = Vec::new();
    val.to_writer_xml(&mut xml_buf).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "格式化 plist XML 失败：",
            "Failed to format plist XML: ",
            e,
        )
    })?;
    let raw_xml = String::from_utf8_lossy(&xml_buf);
    let xml_excerpt = truncate_xml_excerpt(raw_xml.as_ref(), MAX_XML_EXCERPT_CHARS);

    Ok(StartupPlistInspection {
        label,
        path: shorten_home(&resolved),
        command_line,
        run_at_load,
        keep_alive,
        start_interval_secs,
        start_calendar_interval,
        working_directory: non_empty_str(dict, "WorkingDirectory"),
        stdout_path: non_empty_str(dict, "StandardOutPath"),
        stderr_path: non_empty_str(dict, "StandardErrorPath"),
        xml_excerpt,
    })
}

fn status_summary(item: &StartupItem, loc: Locale) -> String {
    let base = if item.missing_binary {
        pick_for(loc, "目标已失效", "Missing Binary")
    } else if item.enabled {
        pick_for(loc, "已启用", "Enabled")
    } else {
        pick_for(loc, "已禁用", "Disabled")
    };
    let mut parts = vec![base.to_string()];
    if let Some(pid) = item.running_pid {
        parts.push(match loc {
            Locale::ZhHans => format!("运行中 (PID {pid})"),
            Locale::En => format!("Running (PID {pid})"),
        });
    }
    if item.protected {
        parts.push(pick_for(loc, "白名单锁定", "Protected").to_string());
    }
    parts.join(" · ")
}

fn escape_md_cell(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = false;
    for ch in raw.chars() {
        match ch {
            '|' => {
                out.push_str("\\|");
                prev_ws = false;
            }
            '\r' | '\n' => {
                if !prev_ws {
                    out.push(' ');
                    prev_ws = true;
                }
            }
            _ => {
                out.push(ch);
                prev_ws = ch == ' ';
            }
        }
    }
    out.trim().to_string()
}

fn compact_local_timestamp() -> String {
    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local = unix_secs.saturating_add(crate::release_date::local_utc_offset_secs());
    let (days, sec_of_day) = (local.div_euclid(86_400), local.rem_euclid(86_400) as u32);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let year = yoe as i64 + era * 400 + i64::from(month <= 2);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        year,
        month,
        day,
        sec_of_day / 3600,
        (sec_of_day % 3600) / 60,
        sec_of_day % 60
    )
}

/// 生成单条 launchd 配置的结构化 Markdown 排障卡片。
pub fn format_startup_plist_summary(
    item: &StartupItem,
    info: &StartupPlistInspection,
    loc: Locale,
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# launchd · {}\n", item.display_name());
    let opt_code = |s: Option<&str>| {
        s.map(|v| format!("`{v}`"))
            .unwrap_or_else(|| "-".to_string())
    };
    let mut triggers = format!(
        "`RunAtLoad={}` · `KeepAlive={}` · `StartInterval={}`",
        info.run_at_load
            .map_or("-", |b| if b { "true" } else { "false" }),
        info.keep_alive.as_deref().unwrap_or("-"),
        info.start_interval_secs.map_or_else(
            || "-".to_string(),
            |s| match loc {
                Locale::ZhHans => format!("{s} 秒"),
                Locale::En => format!("{s}s"),
            },
        ),
    );
    if let Some(cal) = info.start_calendar_interval.as_deref() {
        let _ = write!(triggers, " · `StartCalendarInterval={cal}`");
    }
    let rows = [
        ("Label", format!("`{}`", info.label)),
        (pick_for(loc, "状态", "Status"), status_summary(item, loc)),
        (
            pick_for(loc, "作用域", "Scope"),
            item.scope.label_for(loc).into(),
        ),
        (
            pick_for(loc, "配置文件", "Plist Path"),
            format!("`{}`", info.path),
        ),
        (
            pick_for(loc, "启动命令", "Command"),
            info.command_line
                .as_deref()
                .map(|c| format!("`{c}`"))
                .unwrap_or_else(|| pick_for(loc, "未声明", "Not specified").into()),
        ),
        (pick_for(loc, "触发规则", "Triggers"), triggers),
        (
            "WorkingDirectory",
            opt_code(info.working_directory.as_deref()),
        ),
        ("StandardOutPath", opt_code(info.stdout_path.as_deref())),
        ("StandardErrorPath", opt_code(info.stderr_path.as_deref())),
    ];
    for (k, v) in rows {
        let _ = writeln!(out, "- **{k}**: {v}");
    }
    let fence = if info.xml_excerpt.contains("```") {
        "````"
    } else {
        "```"
    };
    let _ = writeln!(out, "\n{fence}xml\n{}\n{fence}", info.xml_excerpt);
    out
}

/// 生成当前筛选视图的 launchd 自启动审计 Markdown 报告。
pub fn format_startup_audit_markdown(
    items: &[&StartupItem],
    filter_label: &str,
    loc: Locale,
) -> String {
    let total = items.len();
    let enabled = items.iter().filter(|i| i.enabled).count();
    let running = items.iter().filter(|i| i.running_pid.is_some()).count();
    let missing = items.iter().filter(|i| i.missing_binary).count();
    let user_agents = items
        .iter()
        .filter(|i| i.scope == StartupScope::UserAgent)
        .count();
    let system_daemons = items
        .iter()
        .filter(|i| i.scope == StartupScope::SystemDaemon)
        .count();

    let mut out = String::new();
    let _ = writeln!(
        out,
        "# {}\n",
        pick_for(
            loc,
            "AppCycle · launchd 自启动审计报告",
            "AppCycle · launchd Startup Audit Report"
        )
    );
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "生成时间", "Generated"),
        now_timestamp_label()
    );
    let _ = writeln!(
        out,
        "- **{}**: {filter_label}",
        pick_for(loc, "筛选视图", "Filter View")
    );
    let summary_line = match loc {
        Locale::ZhHans => format!(
            "- **总览统计**: 共 {total} 项 · 已启用 {enabled} · 运行中 {running} · 目标已失效 {missing} · 用户级 Agent {user_agents} · 系统级 Daemon {system_daemons}"
        ),
        Locale::En => format!(
            "- **Summary**: {total} total · {enabled} enabled · {running} running · {missing} Missing Binary · {user_agents} User Agents · {system_daemons} System Daemons"
        ),
    };
    let _ = writeln!(out, "{summary_line}\n");

    if items.is_empty() {
        let _ = writeln!(
            out,
            "> {}",
            pick_for(
                loc,
                "当前筛选视图下无自启动项记录。",
                "No startup items in the current filter view."
            )
        );
        return out;
    }

    let _ = writeln!(
        out,
        "{}\n| --- | --- | --- | --- | --- | --- |",
        pick_for(
            loc,
            "| 名称 / Label | 作用域 | 状态 | PID | 配置文件 | 描述 |",
            "| Name / Label | Scope | Status | PID | Plist Path | Description |",
        )
    );

    for item in items {
        let disp = item.display_name();
        let name_col = if disp != item.name {
            format!("{disp} ({})", item.name)
        } else {
            item.name.clone()
        };
        let pid_col = item
            .running_pid
            .map(|p| p.to_string())
            .unwrap_or_else(|| "-".to_string());
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | `{}` | {} |",
            escape_md_cell(&name_col),
            escape_md_cell(item.scope.label_for(loc)),
            escape_md_cell(&status_summary(item, loc)),
            escape_md_cell(&pid_col),
            escape_md_cell(&item.path),
            escape_md_cell(&item.description),
        );
    }
    out
}

fn ensure_real_export_dir(dir: &Path, loc: Locale) -> Result<(), String> {
    if std::fs::symlink_metadata(dir).is_err() {
        std::fs::create_dir_all(dir).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "校验导出目录失败：",
            "Failed to inspect export directory: ",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            loc,
            "导出目录无效或为符号链接",
            "Export directory is invalid or a symbolic link",
        )
        .into());
    }
    Ok(())
}

fn export_startup_audit_markdown_to_dir_at(
    items: &[&StartupItem],
    filter_label: &str,
    dir: &Path,
    loc: Locale,
    stamp: &str,
) -> Result<PathBuf, String> {
    ensure_real_export_dir(dir, loc)?;
    let content = format_startup_audit_markdown(items, filter_label, loc);
    let path = dir.join(format!("AppCycle-Startup-{stamp}.md"));
    write_file_atomic_nofollow(&path, content.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将 launchd 自启动审计 Markdown 报告原子写入指定目录（`0o600` 权限，拒绝符号链接）。
pub fn export_startup_audit_markdown_to_dir(
    items: &[&StartupItem],
    filter_label: &str,
    dir: &Path,
    loc: Locale,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp();
    export_startup_audit_markdown_to_dir_at(items, filter_label, dir, loc, &stamp)
}

/// 将 launchd 自启动审计 Markdown 报告原子写入 `~/Downloads/AppCycle-Startup-<YYYYMMDD-HHMMSS>.md`。
pub fn export_startup_audit_markdown_to_downloads(
    items: &[&StartupItem],
    filter_label: &str,
    loc: Locale,
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_startup_audit_markdown_to_dir(items, filter_label, &downloads, loc)
}

#[cfg(test)]
mod tests;
