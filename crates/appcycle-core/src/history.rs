use std::path::{Path, PathBuf};

use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, home_dir, unique_export_path,
    write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::i18n_refresh::relocalize_timestamp_label;
use crate::models::{HistoryEntry, HistoryKind, format_size};

#[path = "history/query.rs"]
pub mod query;

const MAX_HISTORY_ENTRIES: usize = 200;
const MAX_HISTORY_READ_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistorySummary {
    pub total_entries: usize,
    pub update_count: usize,
    pub uninstall_count: usize,
    pub clean_count: usize,
    pub other_count: usize,
    pub total_reclaimed_bytes: u64,
}

pub fn history_path() -> Option<PathBuf> {
    let dir = home_dir()?.join("Library/Application Support/com.appcycle.desktop");
    Some(dir.join("history.json"))
}

pub fn load_history_from_path(path: &Path) -> Vec<HistoryEntry> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn load_history() -> Vec<HistoryEntry> {
    let Some(path) = history_path() else {
        return Vec::new();
    };
    load_history_from_path(&path)
}

/// 只读审计入口。区分尚无历史文件与读取失败。
pub fn load_history_checked() -> Result<Vec<HistoryEntry>, String> {
    let path = history_path().ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    read_history_checked(&path)
}

fn history_read_error(error: impl std::fmt::Display) -> String {
    crate::i18n_err::err_colon("读取操作历史失败", "Failed to read activity history", error)
}

fn read_history_checked(path: &Path) -> Result<Vec<HistoryEntry>, String> {
    use std::io::Read;

    use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat};
    use rustix::io::Errno;

    let loc = current_locale();
    let unsafe_file = pick_for(
        loc,
        "操作历史必须是 8 MiB 以内的普通文件",
        "Activity history must be a regular file of at most 8 MiB",
    );
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(unsafe_file.into());
    };
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let dir = match open(parent, flags | OFlags::DIRECTORY, Mode::empty()) {
        Ok(dir) => dir,
        Err(Errno::NOENT) => return Ok(Vec::new()),
        Err(e) => return Err(history_read_error(e)),
    };
    let info = match statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(info) => info,
        Err(Errno::NOENT) => return Ok(Vec::new()),
        Err(e) => return Err(history_read_error(e)),
    };
    if !FileType::from_raw_mode(info.st_mode).is_file() {
        return Err(unsafe_file.into());
    }
    let fd = openat(&dir, name, flags, Mode::empty()).map_err(history_read_error)?;
    let file = std::fs::File::from(fd);
    let meta = file.metadata().map_err(history_read_error)?;
    if !meta.is_file() || meta.len() > MAX_HISTORY_READ_BYTES {
        return Err(unsafe_file.into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_HISTORY_READ_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(history_read_error)?;
    if bytes.len() as u64 > MAX_HISTORY_READ_BYTES {
        return Err(unsafe_file.into());
    }
    serde_json::from_slice(&bytes)
        .map_err(|e| i18n_core::fmt1(loc, "操作历史格式无效：", "Invalid activity history: ", e))
}

/// 历史按最新优先存储。命令行精确区分安装和配置，限量只作用于匹配结果。
pub fn query_history(
    entries: Vec<HistoryEntry>,
    kind: Option<HistoryKind>,
    reclaimed_only: bool,
    limit: usize,
) -> Vec<HistoryEntry> {
    entries
        .into_iter()
        .filter(|entry| kind.is_none_or(|value| value == entry.kind))
        .filter(|entry| !reclaimed_only || query::has_reclaimed_space(entry))
        .take(limit)
        .collect()
}

pub fn save_history_to_path(path: &Path, entries: &[HistoryEntry]) -> Result<(), String> {
    let loc = current_locale();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| {
            i18n_core::fmt1(loc, "创建目录失败: ", "Failed to create directory: ", e)
        })?;
    }
    let slice = if entries.len() > MAX_HISTORY_ENTRIES {
        &entries[..MAX_HISTORY_ENTRIES]
    } else {
        entries
    };
    let json = serde_json::to_string_pretty(slice).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化历史记录失败: ",
            "Failed to serialize history: ",
            e,
        )
    })?;
    write_file_atomic_nofollow(path, json.as_bytes(), 0o600)
}

pub fn save_history(entries: &[HistoryEntry]) -> Result<(), String> {
    let loc = current_locale();
    let path = history_path().ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    save_history_to_path(&path, entries)
}

pub fn clear_history() -> Result<(), String> {
    save_history(&[])
}

pub fn parse_reclaimed_bytes_from_delta(delta: &str) -> Option<u64> {
    let rest = delta.trim().strip_prefix('-')?.trim();
    let mut num_end = 0usize;
    let mut dot_count = 0usize;
    let mut digit_count = 0usize;
    for (idx, ch) in rest.char_indices() {
        if ch.is_ascii_digit() {
            digit_count += 1;
            num_end = idx + ch.len_utf8();
        } else if ch == '.' && dot_count == 0 {
            dot_count += 1;
            num_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if digit_count == 0 {
        return None;
    }
    let num_str = &rest[..num_end];
    let unit_str = rest[num_end..].trim();
    if unit_str.is_empty() {
        return None;
    }
    let multiplier: u64 = match unit_str.to_ascii_uppercase().as_str() {
        "B" => 1,
        "KB" => 1024,
        "MB" => 1024 * 1024,
        "GB" => 1024 * 1024 * 1024,
        "TB" => 1024_u64.saturating_pow(4),
        _ => return None,
    };
    let val: f64 = num_str.parse().ok()?;
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    let scaled = val * (multiplier as f64);
    if !scaled.is_finite() || scaled >= (u64::MAX as f64) {
        Some(u64::MAX)
    } else {
        Some(scaled.round() as u64)
    }
}

pub fn summarize_history(entries: &[HistoryEntry]) -> HistorySummary {
    let mut summary = HistorySummary {
        total_entries: entries.len(),
        ..HistorySummary::default()
    };
    for entry in entries {
        match entry.kind {
            HistoryKind::Update => summary.update_count += 1,
            HistoryKind::Uninstall => summary.uninstall_count += 1,
            HistoryKind::Clean => summary.clean_count += 1,
            HistoryKind::Config | HistoryKind::Install => summary.other_count += 1,
        }
        if let Some(delta) = entry.delta_label.as_deref()
            && let Some(bytes) = parse_reclaimed_bytes_from_delta(delta)
        {
            summary.total_reclaimed_bytes = summary.total_reclaimed_bytes.saturating_add(bytes);
        }
    }
    summary
}

pub fn format_history_entry_summary_for(entry: &HistoryEntry, loc: Locale) -> String {
    let ts = relocalize_timestamp_label(&entry.timestamp, loc);
    format!("[{}] {} — {}", ts, entry.title, entry.detail)
}

pub fn format_history_entry_summary(entry: &HistoryEntry) -> String {
    format_history_entry_summary_for(entry, current_locale())
}

pub fn format_history_markdown(entries: &[HistoryEntry], loc: Locale) -> String {
    let summary = summarize_history(entries);
    let reclaimed = format_size(summary.total_reclaimed_bytes);
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 操作历史审计报告\n\n",
        "# AppCycle Activity Audit Report\n\n",
    ));
    match loc {
        Locale::ZhHans => {
            out.push_str(&format!(
                "- 总记录数：{}\n- 升级：{} · 卸载：{} · 清理：{} · 其他：{}\n- 累计释放空间：{}\n\n",
                summary.total_entries,
                summary.update_count,
                summary.uninstall_count,
                summary.clean_count,
                summary.other_count,
                reclaimed
            ));
        }
        Locale::En => {
            out.push_str(&format!(
                "- Total entries: {}\n- Updates: {} · Uninstalls: {} · Cleanups: {} · Other: {}\n- Total reclaimed space: {}\n\n",
                summary.total_entries,
                summary.update_count,
                summary.uninstall_count,
                summary.clean_count,
                summary.other_count,
                reclaimed
            ));
        }
    }
    if entries.is_empty() {
        out.push_str(pick_for(loc, "暂无操作记录。\n", "No activity records.\n"));
        return out;
    }
    out.push_str(pick_for(
        loc,
        "| 时间 | 类型 | 操作 | 详情 | 空间变化 |\n| --- | --- | --- | --- | --- |\n",
        "| Time | Kind | Title | Detail | Delta |\n| --- | --- | --- | --- | --- |\n",
    ));
    for entry in entries {
        let delta = entry.delta_label.as_deref().unwrap_or("-");
        let ts = relocalize_timestamp_label(&entry.timestamp, loc);
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            escape_markdown_cell(&ts),
            escape_markdown_cell(entry.kind.label_for(loc)),
            escape_markdown_cell(&entry.title),
            escape_markdown_cell(&entry.detail),
            escape_markdown_cell(delta),
        ));
    }
    out
}

pub fn format_history_json(entries: &[HistoryEntry]) -> Result<String, String> {
    let loc = current_locale();
    serde_json::to_string_pretty(entries).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化历史记录失败: ",
            "Failed to serialize history: ",
            e,
        )
    })
}

pub fn export_history_report_to_dir(
    dir: &Path,
    entries: &[HistoryEntry],
    as_json: bool,
    loc: Locale,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "创建导出目录失败: ",
            "Failed to create export directory: ",
            e,
        )
    })?;
    let content = if as_json {
        serde_json::to_string_pretty(entries).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "序列化历史记录失败: ",
                "Failed to serialize history: ",
                e,
            )
        })?
    } else {
        format_history_markdown(entries, loc)
    };
    let stamp = compact_local_timestamp_now();
    let ext = if as_json { "json" } else { "md" };
    let path = unique_export_path(dir, &format!("AppCycle-History-{stamp}"), ext);
    write_file_atomic_nofollow(&path, content.as_bytes(), 0o600)?;
    Ok(path)
}

pub fn export_history_report_to_downloads(
    entries: &[HistoryEntry],
    as_json: bool,
    loc: Locale,
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_history_report_to_dir(&downloads, entries, as_json, loc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_entry(
        kind: HistoryKind,
        title: &str,
        detail: &str,
        timestamp: &str,
        delta_label: Option<&str>,
    ) -> HistoryEntry {
        HistoryEntry {
            kind,
            title: title.to_string(),
            detail: detail.to_string(),
            timestamp: timestamp.to_string(),
            delta_label: delta_label.map(str::to_string),
        }
    }

    fn temp_test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "appcycle_history_test_{}_{}_{}",
            tag,
            std::process::id(),
            nanos
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn checked_history_distinguishes_absence_from_unsafe_or_corrupt_input() {
        use std::fs;
        use std::os::unix::fs::symlink;

        let dir = temp_test_dir("checked");
        let path = dir.join("history.json");
        assert!(read_history_checked(&path).expect("missing").is_empty());
        let entry = sample_entry(HistoryKind::Clean, "Logs", "Done", "Today", Some("-2 MB"));
        save_history_to_path(&path, &[entry]).expect("save");
        let loaded = read_history_checked(&path).expect("read");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Logs");
        let link = dir.join("history-link.json");
        symlink(&path, &link).expect("link");
        assert!(read_history_checked(&link).is_err());
        assert!(read_history_checked(&dir).is_err());
        fs::write(&path, "{").expect("corrupt");
        assert!(read_history_checked(&path).is_err());
        fs::File::create(&path)
            .expect("create")
            .set_len(MAX_HISTORY_READ_BYTES + 1)
            .expect("resize");
        assert!(read_history_checked(&path).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn history_query_limits_after_exact_kind_and_positive_reclamation() {
        let entries = vec![
            sample_entry(HistoryKind::Install, "App", "", "Today", Some("-2 MB")),
            sample_entry(HistoryKind::Config, "Zero", "", "Today", Some("-0 B")),
            sample_entry(HistoryKind::Config, "New", "", "Today", Some("-1 MB")),
            sample_entry(HistoryKind::Config, "Old", "", "Yesterday", Some("-3 MB")),
        ];
        let filtered = query_history(entries, Some(HistoryKind::Config), true, 1);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].title, "New");
        assert!(query_history(filtered, Some(HistoryKind::Clean), false, 1).is_empty());
    }

    #[test]
    fn test_parse_reclaimed_bytes_from_delta() {
        assert_eq!(parse_reclaimed_bytes_from_delta("-512 B"), Some(512));
        assert_eq!(
            parse_reclaimed_bytes_from_delta("-800 KB"),
            Some(800 * 1024)
        );
        assert_eq!(
            parse_reclaimed_bytes_from_delta("-420.5 MB"),
            Some((420.5 * 1024.0 * 1024.0_f64).round() as u64)
        );
        assert_eq!(
            parse_reclaimed_bytes_from_delta("-1.25 GB"),
            Some((1.25 * 1024.0 * 1024.0 * 1024.0_f64).round() as u64)
        );
        assert_eq!(
            parse_reclaimed_bytes_from_delta("-2 TB"),
            Some(2 * 1024_u64.pow(4))
        );
        assert_eq!(
            parse_reclaimed_bytes_from_delta(" - 1.5 mb "),
            Some((1.5 * 1024.0 * 1024.0_f64).round() as u64)
        );
        assert_eq!(parse_reclaimed_bytes_from_delta("-0 B"), Some(0));
        assert_eq!(parse_reclaimed_bytes_from_delta("+1.2 GB"), None);
        assert_eq!(parse_reclaimed_bytes_from_delta("1.2 GB"), None);
        assert_eq!(parse_reclaimed_bytes_from_delta(""), None);
        assert_eq!(parse_reclaimed_bytes_from_delta("-"), None);
        assert_eq!(parse_reclaimed_bytes_from_delta("-100"), None);
        assert_eq!(parse_reclaimed_bytes_from_delta("-10 items"), None);
        assert_eq!(parse_reclaimed_bytes_from_delta("-1.2.3 MB"), None);
        assert_eq!(parse_reclaimed_bytes_from_delta("-1e5 GB"), None);
        assert_eq!(
            parse_reclaimed_bytes_from_delta("-99999999999 TB"),
            Some(u64::MAX)
        );
    }

    #[test]
    fn test_summarize_history_counts_and_reclaimed_bytes() {
        let entries = vec![
            sample_entry(
                HistoryKind::Update,
                "Raycast",
                "1.80 -> 1.81",
                "2026-12-31 10:00",
                None,
            ),
            sample_entry(
                HistoryKind::Uninstall,
                "OldApp",
                "Moved to Trash",
                "2026-12-31 10:05",
                Some("-1.50 GB"),
            ),
            sample_entry(
                HistoryKind::Clean,
                "Xcode Cache",
                "Cleared caches",
                "2026-12-31 10:10",
                Some("-512.0 MB"),
            ),
            sample_entry(
                HistoryKind::Config,
                "Default Browser",
                "Safari",
                "2026-12-31 10:15",
                Some("+200 MB"),
            ),
            sample_entry(
                HistoryKind::Install,
                "ripgrep",
                "Installed via brew",
                "2026-12-31 10:20",
                None,
            ),
        ];

        let summary = summarize_history(&entries);
        assert_eq!(summary.total_entries, 5);
        assert_eq!(summary.update_count, 1);
        assert_eq!(summary.uninstall_count, 1);
        assert_eq!(summary.clean_count, 1);
        assert_eq!(summary.other_count, 2);
        let expected_bytes =
            ((1.5 * 1024.0 * 1024.0 * 1024.0_f64) + (512.0 * 1024.0 * 1024.0_f64)).round() as u64;
        assert_eq!(summary.total_reclaimed_bytes, expected_bytes);
    }

    #[test]
    fn test_format_history_markdown_bilingual_and_empty() {
        let empty_zh = format_history_markdown(&[], Locale::ZhHans);
        assert!(empty_zh.contains("操作历史"));
        assert!(empty_zh.contains("暂无"));

        let empty_en = format_history_markdown(&[], Locale::En);
        assert!(empty_en.contains("Activity Audit Report"));
        assert!(empty_en.contains("No activity records"));

        let entries = vec![sample_entry(
            HistoryKind::Clean,
            "Cache | Logs",
            "Cleaned\n2 items",
            "2026-12-31 11:00",
            Some("-256.0 MB"),
        )];
        let md_zh = format_history_markdown(&entries, Locale::ZhHans);
        assert!(md_zh.contains("256.0 MB"));
        assert!(md_zh.contains("Cache \\| Logs"));
        assert!(md_zh.contains("Cleaned 2 items"));
        assert!(md_zh.contains("2026-12-31 11:00"));

        let md_en = format_history_markdown(&entries, Locale::En);
        assert!(md_en.contains("Clean"));
        assert!(md_en.contains("-256.0 MB"));
    }

    #[test]
    fn test_format_history_json_roundtrip() {
        let entries = vec![sample_entry(
            HistoryKind::Uninstall,
            "FooApp",
            "Moved to Trash",
            "2026-12-31 12:00",
            Some("-1.00 GB"),
        )];
        let json = format_history_json(&entries).expect("serialize history json");
        let parsed: Vec<HistoryEntry> =
            serde_json::from_str(&json).expect("deserialize history json");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].title, "FooApp");
        assert_eq!(parsed[0].delta_label.as_deref(), Some("-1.00 GB"));
    }

    #[test]
    fn test_save_load_and_export_atomic_roundtrip() {
        let dir = temp_test_dir("atomic");
        let history_file = dir.join("nested/history.json");
        let entries = vec![sample_entry(
            HistoryKind::Clean,
            "Logs",
            "Removed logs",
            "2026-12-31 13:00",
            Some("-128 KB"),
        )];

        save_history_to_path(&history_file, &entries).expect("save history atomically");
        let loaded = load_history_from_path(&history_file);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Logs");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&history_file)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        let md_path =
            export_history_report_to_dir(&dir, &entries, false, Locale::ZhHans).expect("export md");
        assert!(md_path.exists());
        let fname = md_path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("filename");
        assert!(fname.starts_with("AppCycle-History-"));
        assert!(fname.ends_with(".md"));
        let md_body = std::fs::read_to_string(&md_path).expect("read md");
        assert!(md_body.contains("Logs"));

        let json_path =
            export_history_report_to_dir(&dir, &entries, true, Locale::En).expect("export json");
        let jname = json_path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("json filename");
        assert!(jname.ends_with(".json"));
        let json_body = std::fs::read_to_string(&json_path).expect("read json");
        let roundtrip: Vec<HistoryEntry> =
            serde_json::from_str(&json_body).expect("parse exported json");
        assert_eq!(roundtrip.len(), 1);

        let second_json_path =
            export_history_report_to_dir(&dir, &[], true, Locale::En).expect("export second json");
        assert_ne!(second_json_path, json_path);
        assert!(json_path.exists());
        assert_eq!(
            std::fs::read_to_string(&json_path).expect("first json preserved"),
            json_body
        );
        let second_roundtrip: Vec<HistoryEntry> = serde_json::from_str(
            &std::fs::read_to_string(&second_json_path).expect("read second json"),
        )
        .expect("parse second json");
        assert!(second_roundtrip.is_empty());

        assert_eq!(
            crate::fs_utils::format_compact_local_timestamp(1_700_000_000, 0),
            "20231114-221320"
        );
        assert_eq!(
            crate::fs_utils::format_compact_local_timestamp(1_700_000_000, 8 * 3600),
            "20231115-061320"
        );
        assert_eq!(
            format_history_entry_summary(&entries[0]),
            "[2026-12-31 13:00] Logs — Removed logs"
        );
        let rel_entry = sample_entry(
            HistoryKind::Update,
            "air",
            "Updated air",
            "今天 15:41",
            None,
        );
        assert_eq!(
            format_history_entry_summary_for(&rel_entry, Locale::En),
            "[Today 15:41] air — Updated air"
        );
        assert_eq!(
            format_history_entry_summary_for(&rel_entry, Locale::ZhHans),
            "[今天 15:41] air — Updated air"
        );
        let rel_md = format_history_markdown(&[rel_entry], Locale::En);
        assert!(rel_md.contains("| Today 15:41 |"));
        assert!(!rel_md.contains("今天 15:41"));

        #[cfg(unix)]
        {
            let link_path = dir.join("symlink_history.json");
            std::os::unix::fs::symlink(&history_file, &link_path).expect("create symlink");
            assert!(save_history_to_path(&link_path, &entries).is_err());
        }

        let many: Vec<HistoryEntry> = (0..(MAX_HISTORY_ENTRIES + 15))
            .map(|i| {
                sample_entry(
                    HistoryKind::Clean,
                    &format!("Item {i}"),
                    "detail",
                    "2026-12-31 13:00",
                    None,
                )
            })
            .collect();
        save_history_to_path(&history_file, &many).expect("save truncated history");
        assert_eq!(
            load_history_from_path(&history_file).len(),
            MAX_HISTORY_ENTRIES
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
