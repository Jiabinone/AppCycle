//! APFS 本地快照（Time Machine Local Snapshots）解析、校验与安全清理引擎。

use std::collections::HashMap;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::console_log::append_console_log;
use crate::fs_utils::root_volume_space;
use crate::i18n::{Locale, current_locale, pick_for};

#[path = "apfs_snapshots_report.rs"]
mod report;
pub mod retention;
pub use report::{
    ApfsSnapshotCreateOutput, export_apfs_snapshots_json, format_apfs_snapshots_markdown,
};

const TMUTIL_BIN: &str = "/usr/bin/tmutil";
const DEFAULT_VOLUME: &str = "/";
const LOG_TAG: &str = "apfs-snapshots";
const MIN_THIN_GB: u64 = 1;
const MAX_THIN_GB: u64 = 100;
const BYTES_PER_DECIMAL_GB: u64 = 1_000_000_000;
const TIME_MACHINE_PREFIX: &str = "com.apple.TimeMachine.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApfsSnapshot {
    pub id: String,
    pub date_token: String,
    pub display_time: String,
    #[serde(default)]
    pub age_label: String,
    pub volume: String,
    pub source: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ApfsSnapshotsReport {
    pub volume: String,
    pub available: bool,
    pub snapshots: Vec<ApfsSnapshot>,
    pub volume_total_bytes: u64,
    pub volume_available_bytes: u64,
    pub error: Option<String>,
}

fn parse_ascii_u32(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut acc = 0u32;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    Some(acc)
}

fn parse_snapshot_date_parts(token: &str) -> Option<(u32, u32, u32, u32, u32, u32)> {
    let bytes = token.as_bytes();
    if bytes.len() != 17 || !token.is_ascii() {
        return None;
    }
    if bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'-' {
        return None;
    }
    Some((
        parse_ascii_u32(&bytes[0..4])?,
        parse_ascii_u32(&bytes[5..7])?,
        parse_ascii_u32(&bytes[8..10])?,
        parse_ascii_u32(&bytes[11..13])?,
        parse_ascii_u32(&bytes[13..15])?,
        parse_ascii_u32(&bytes[15..17])?,
    ))
}

/// 严格校验快照时间令牌：仅允许 17 字符 ASCII `YYYY-MM-DD-HHMMSS`。
pub fn is_valid_snapshot_date(token: &str) -> bool {
    snapshot_token_epoch_secs(token).is_some()
}

/// 将合法的 `YYYY-MM-DD-HHMMSS` 格式化为可读时间 `YYYY-MM-DD HH:MM:SS`。
pub fn format_snapshot_date(token: &str) -> Option<String> {
    if !is_valid_snapshot_date(token) {
        return None;
    }
    Some(format!(
        "{} {}:{}:{}",
        &token[0..10],
        &token[11..13],
        &token[13..15],
        &token[15..17]
    ))
}

fn is_safe_snapshot_line(line: &str) -> bool {
    !line.is_empty()
        && line
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// 将 `YYYY-MM-DD-HHMMSS` 转为近似 Unix 秒级时间戳，用于计算快照相对年龄标签。
fn snapshot_token_epoch_secs(token: &str) -> Option<u64> {
    let (year, month, day, hour, minute, second) = parse_snapshot_date_parts(token)?;
    if !(2000..=2199).contains(&year) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    // 与日期解析共用公历校验，避免无效月末被折算到下个月参与保留策略。
    let days = crate::release_date::days_from_civil(i64::from(year), month, day)?;
    Some(
        u64::try_from(days)
            .ok()?
            .saturating_mul(86_400)
            .saturating_add(u64::from(hour) * 3600)
            .saturating_add(u64::from(minute) * 60)
            .saturating_add(u64::from(second)),
    )
}

/// 根据快照时间令牌与当前时间戳生成可读相对年龄标签（双语）。
pub fn snapshot_age_label_for(date_token: &str, now_epoch_secs: u64, loc: Locale) -> String {
    let Some(snap_secs) = snapshot_token_epoch_secs(date_token) else {
        return String::new();
    };
    let Some(diff) = now_epoch_secs.checked_sub(snap_secs) else {
        return pick_for(loc, "晚于本机时间", "Ahead of local time").to_string();
    };
    if diff < 3600 {
        pick_for(loc, "1 小时内", "< 1h ago").to_string()
    } else if diff < 86_400 {
        let h = diff / 3600;
        match loc {
            Locale::ZhHans => format!("{h} 小时前"),
            Locale::En => format!("{h}h ago"),
        }
    } else {
        let d = diff / 86_400;
        match loc {
            Locale::ZhHans => format!("{d} 天前"),
            Locale::En => format!("{d}d ago"),
        }
    }
}

/// 读取当前宿主本地时区的民用纪元秒数，使 `tmutil` 本地时间令牌与当前时间处于同一时区基准。
fn current_local_civil_epoch_secs() -> u64 {
    let utc_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    #[cfg(unix)]
    {
        #[repr(C)]
        struct PosixTm {
            tm_sec: std::os::raw::c_int,
            tm_min: std::os::raw::c_int,
            tm_hour: std::os::raw::c_int,
            tm_mday: std::os::raw::c_int,
            tm_mon: std::os::raw::c_int,
            tm_year: std::os::raw::c_int,
            tm_wday: std::os::raw::c_int,
            tm_yday: std::os::raw::c_int,
            tm_isdst: std::os::raw::c_int,
            tm_gmtoff: std::os::raw::c_long,
            tm_zone: *const std::os::raw::c_char,
        }
        unsafe extern "C" {
            fn localtime_r(timep: *const i64, result: *mut PosixTm) -> *mut PosixTm;
        }
        let now_i64 = utc_secs.min(i64::MAX as u64) as i64;
        let mut tm = PosixTm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            tm_gmtoff: 0,
            tm_zone: std::ptr::null(),
        };
        let ptr = unsafe { localtime_r(&now_i64, &mut tm) };
        if !ptr.is_null() {
            return now_i64.saturating_add(tm.tm_gmtoff).max(0) as u64;
        }
    }
    utc_secs
}

fn parse_snapshot_line(
    line: &str,
    volume: &str,
    now_local_secs: u64,
    loc: Locale,
) -> Option<ApfsSnapshot> {
    let trimmed = line.trim();
    if !is_safe_snapshot_line(trimmed) {
        return None;
    }
    let (date_token, source) = if is_valid_snapshot_date(trimmed) {
        (trimmed, "APFS Local")
    } else if let Some(rest) = trimmed.strip_prefix(TIME_MACHINE_PREFIX) {
        let candidate = rest.strip_suffix(".local").unwrap_or(rest);
        if !is_valid_snapshot_date(candidate) {
            return None;
        }
        (candidate, "Time Machine")
    } else {
        let rest = trimmed.strip_suffix(".local")?;
        let (_, candidate) = rest.rsplit_once('.')?;
        if !is_valid_snapshot_date(candidate) {
            return None;
        }
        (candidate, "APFS Local")
    };

    Some(ApfsSnapshot {
        id: trimmed.to_string(),
        date_token: date_token.to_string(),
        display_time: format_snapshot_date(date_token)?,
        age_label: snapshot_age_label_for(date_token, now_local_secs, loc),
        volume: volume.to_string(),
        source: source.to_string(),
    })
}

/// 解析 `tmutil listlocalsnapshots` 或 `tmutil listlocalsnapshotdates` 输出。
/// 忽略标题行与异常令牌，按 `date_token` 去重并按最新时间倒序排列。
pub fn parse_tmutil_snapshots(output: &str, volume: &str) -> Vec<ApfsSnapshot> {
    let vol = match volume.trim() {
        "" => DEFAULT_VOLUME,
        v => v,
    };
    let now_local_secs = current_local_civil_epoch_secs();
    let loc = current_locale();
    let mut by_date: HashMap<String, ApfsSnapshot> = HashMap::new();
    for line in output.lines() {
        let Some(snap) = parse_snapshot_line(line, vol, now_local_secs, loc) else {
            continue;
        };
        match by_date.get(&snap.date_token) {
            Some(existing) if existing.id != existing.date_token || snap.id == snap.date_token => {}
            _ => {
                by_date.insert(snap.date_token.clone(), snap);
            }
        }
    }
    let mut snapshots: Vec<ApfsSnapshot> = by_date.into_values().collect();
    snapshots.sort_by(|a, b| b.date_token.cmp(&a.date_token));
    snapshots
}

fn is_permission_denied(stderr: &str, stdout: &str) -> bool {
    let combined = format!("{}\n{}", stderr, stdout).to_ascii_lowercase();
    [
        "permission denied",
        "operation not permitted",
        "must be run as root",
        "requires root",
        "not authorized",
        "privilege",
    ]
    .iter()
    .any(|needle| combined.contains(needle))
}

fn concise_output(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join(" | ")
}

fn invalid_date_error(locale: Locale, token: &str) -> String {
    format!(
        "{}{}",
        pick_for(
            locale,
            "无效的快照时间格式（需为 YYYY-MM-DD-HHMMSS）：",
            "Invalid snapshot date format (expected YYYY-MM-DD-HHMMSS): ",
        ),
        token
    )
}

fn invalid_thin_gb_error(locale: Locale, gb: u64) -> String {
    match locale {
        Locale::ZhHans => format!(
            "瘦身额度需在 {}–{} GB 之间（当前：{} GB）",
            MIN_THIN_GB, MAX_THIN_GB, gb
        ),
        Locale::En => format!(
            "Thin target must be between {} and {} GB (got {} GB)",
            MIN_THIN_GB, MAX_THIN_GB, gb
        ),
    }
}

fn format_spawn_error(locale: Locale, err: &std::io::Error) -> String {
    format!(
        "{}{}",
        pick_for(
            locale,
            "无法调用 /usr/bin/tmutil：",
            "Failed to invoke /usr/bin/tmutil: ",
        ),
        err
    )
}

fn format_command_error(locale: Locale, op: &str, stderr: &str, stdout: &str) -> String {
    if is_permission_denied(stderr, stdout) {
        return pick_for(
            locale,
            "操作被 macOS 拒绝：需要管理员权限（或授予完全磁盘访问权限）",
            "Permission denied by macOS: administrator privileges (or Full Disk Access) may be required",
        )
        .to_string();
    }
    let detail = concise_output(if !stderr.trim().is_empty() {
        stderr
    } else {
        stdout
    });
    if detail.is_empty() {
        match locale {
            Locale::ZhHans => format!("tmutil {} 执行失败", op),
            Locale::En => format!("tmutil {} failed", op),
        }
    } else {
        match locale {
            Locale::ZhHans => format!("tmutil {} 执行失败：{}", op, detail),
            Locale::En => format!("tmutil {} failed: {}", op, detail),
        }
    }
}

fn run_tmutil_logged(locale: Locale, op: &str, args: &[&str]) -> Result<String, String> {
    append_console_log(LOG_TAG, &format!("tmutil {}", args.join(" ")), false);
    let output = Command::new(TMUTIL_BIN)
        .args(args)
        .output()
        .map_err(|err| {
            let msg = format_spawn_error(locale, &err);
            append_console_log(LOG_TAG, &msg, true);
            msg
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout_summary = concise_output(&stdout);
    if !stdout_summary.is_empty() {
        append_console_log(LOG_TAG, &stdout_summary, false);
    }
    if !stderr.trim().is_empty() {
        append_console_log(LOG_TAG, stderr.trim(), !output.status.success());
    }
    if !output.status.success() {
        return Err(format_command_error(locale, op, &stderr, &stdout));
    }
    Ok(stdout_summary)
}

/// 读取当前根卷容量与本机 APFS 本地快照列表。
pub fn list_local_apfs_snapshots() -> ApfsSnapshotsReport {
    let locale = current_locale();
    let (volume_total_bytes, volume_available_bytes) = root_volume_space()
        .map(|s| (s.total_bytes, s.available_bytes))
        .unwrap_or((0, 0));

    let output = match Command::new(TMUTIL_BIN)
        .args(["listlocalsnapshots", DEFAULT_VOLUME])
        .output()
    {
        Ok(out) => out,
        Err(err) => {
            return ApfsSnapshotsReport {
                volume: DEFAULT_VOLUME.to_string(),
                available: false,
                snapshots: Vec::new(),
                volume_total_bytes,
                volume_available_bytes,
                error: Some(format_spawn_error(locale, &err)),
            };
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return ApfsSnapshotsReport {
            volume: DEFAULT_VOLUME.to_string(),
            available: false,
            snapshots: Vec::new(),
            volume_total_bytes,
            volume_available_bytes,
            error: Some(format_command_error(
                locale,
                "listlocalsnapshots",
                &stderr,
                &stdout,
            )),
        };
    }

    ApfsSnapshotsReport {
        volume: DEFAULT_VOLUME.to_string(),
        available: true,
        snapshots: parse_tmutil_snapshots(&stdout, DEFAULT_VOLUME),
        volume_total_bytes,
        volume_available_bytes,
        error: None,
    }
}

/// 校验本地快照瘦身目标（1–100 GB），返回按十进制换算的字节数。
pub fn validate_thin_gb(gb: u64) -> Result<u64, String> {
    if !(MIN_THIN_GB..=MAX_THIN_GB).contains(&gb) {
        return Err(invalid_thin_gb_error(current_locale(), gb));
    }
    Ok(gb.saturating_mul(BYTES_PER_DECIMAL_GB))
}

/// 从 `tmutil localsnapshot` 输出中提取并校验合法的 17 位快照日期令牌（`YYYY-MM-DD-HHMMSS`）。
pub fn parse_created_snapshot_date(output: &str) -> Option<String> {
    for line in output.lines() {
        for token in line.split_whitespace() {
            if is_valid_snapshot_date(token) {
                return Some(token.to_string());
            }
        }
    }
    None
}

/// 创建新的 APFS 本地快照（调用 `/usr/bin/tmutil localsnapshot`）。
pub fn create_local_apfs_snapshot() -> Result<String, String> {
    let locale = current_locale();
    #[cfg(not(target_os = "macos"))]
    {
        return Err(pick_for(
            locale,
            "仅支持在 macOS 上创建 APFS 本地快照",
            "Creating APFS local snapshots is only supported on macOS",
        )
        .to_string());
    }
    #[cfg(target_os = "macos")]
    {
        let summary = run_tmutil_logged(locale, "localsnapshot", &["localsnapshot"])?;
        Ok(format_created_snapshot_message(locale, &summary))
    }
}

fn format_created_snapshot_message(locale: Locale, summary: &str) -> String {
    if let Some(date_token) = parse_created_snapshot_date(summary)
        && let Some(display) = format_snapshot_date(&date_token)
    {
        return match locale {
            Locale::ZhHans => format!("已创建本地 APFS 快照：{}", display),
            Locale::En => format!("Created local APFS snapshot: {}", display),
        };
    }
    match (locale, summary.is_empty()) {
        (Locale::ZhHans, true) => "已创建本地 APFS 快照".to_string(),
        (Locale::ZhHans, false) => format!("已创建本地 APFS 快照：{}", summary),
        (Locale::En, true) => "Created local APFS snapshot".to_string(),
        (Locale::En, false) => format!("Created local APFS snapshot: {}", summary),
    }
}

/// 安全瘦身 APFS 本地快照（调用 `/usr/bin/tmutil thinlocalsnapshots / <bytes> 4`）。
pub fn thin_local_apfs_snapshots(gb: u64) -> Result<String, String> {
    let locale = current_locale();
    let bytes_arg = validate_thin_gb(gb)?.to_string();
    let summary = run_tmutil_logged(
        locale,
        "thinlocalsnapshots",
        &["thinlocalsnapshots", DEFAULT_VOLUME, &bytes_arg, "4"],
    )?;
    Ok(match (locale, summary.is_empty()) {
        (Locale::ZhHans, true) => format!("已完成 APFS 本地快照瘦身（目标 {} GB）", gb),
        (Locale::ZhHans, false) => {
            format!("已完成 APFS 本地快照瘦身（目标 {} GB）：{}", gb, summary)
        }
        (Locale::En, true) => format!("Thinned APFS local snapshots (target {} GB)", gb),
        (Locale::En, false) => format!(
            "Thinned APFS local snapshots (target {} GB): {}",
            gb, summary
        ),
    })
}

/// 删除指定日期令牌对应的 APFS 本地快照（严格校验后再调用 `/usr/bin/tmutil deletelocalsnapshots`）。
pub fn delete_local_apfs_snapshot(date_token: &str) -> Result<String, String> {
    let locale = current_locale();
    if !is_valid_snapshot_date(date_token) {
        return Err(invalid_date_error(locale, date_token));
    }
    let summary = run_tmutil_logged(
        locale,
        "deletelocalsnapshots",
        &["deletelocalsnapshots", date_token],
    )?;
    Ok(match (locale, summary.is_empty()) {
        (Locale::ZhHans, true) => format!("已删除本地快照 {}", date_token),
        (Locale::ZhHans, false) => format!("已删除本地快照 {}：{}", date_token, summary),
        (Locale::En, true) => format!("Deleted local snapshot {}", date_token),
        (Locale::En, false) => format!("Deleted local snapshot {}: {}", date_token, summary),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_snapshot_dates_pass_strict_check() {
        for ok in [
            "2026-12-30-141522",
            "2000-01-01-000000",
            "2000-02-29-235959",
            "2024-02-29-120000",
            "2199-12-31-235959",
            "2026-04-12-093015",
        ] {
            assert!(is_valid_snapshot_date(ok), "expected valid: {ok}");
        }
    }

    #[test]
    fn invalid_and_injection_snapshot_dates_are_rejected() {
        let bad_cases = [
            "",
            "2026-12-30",
            "2026-12-30-14152",
            "2026-12-30-1415220",
            "1999-12-31-235959",
            "2200-01-01-000000",
            "2026-00-10-120000",
            "2026-13-10-120000",
            "2026-04-00-120000",
            "2026-04-31-120000",
            "2026-02-29-120000",
            "2100-02-29-120000",
            "2024-02-30-120000",
            "2026-04-32-120000",
            "2026-04-12-240000",
            "2026-04-12-126000",
            "2026-04-12-120060",
            "2026/04/12-093015",
            "2026-04-12 093015",
            "-2026-04-12-093015",
            "--help",
            "2026-04-12-093015;rm -rf /",
            "2026-04-12-093015.local",
            "../2026-04-12-093015",
            "2026-04-12-09301a",
            "２０２６-04-12-093015",
        ];
        for case in bad_cases {
            assert!(!is_valid_snapshot_date(case), "expected rejected: {case:?}");
        }
    }

    #[test]
    fn format_snapshot_date_formats_valid_and_rejects_invalid() {
        assert_eq!(
            format_snapshot_date("2026-12-30-141522").as_deref(),
            Some("2026-12-30 14:15:22")
        );
        assert_eq!(
            format_snapshot_date("2026-04-12-093015").as_deref(),
            Some("2026-04-12 09:30:15")
        );
        assert_eq!(format_snapshot_date("2026-13-12-093015"), None);
        assert_eq!(format_snapshot_date(""), None);
    }

    #[test]
    fn parse_tmutil_listlocalsnapshots_and_sort_newest_first() {
        let output = "\
Snapshots for disk /:
com.apple.TimeMachine.2026-04-10-080000.local
com.apple.TimeMachine.2026-04-12-093015.local

com.apple.TimeMachine.2026-04-11-231500.local
malformed line without token
com.apple.TimeMachine.2026-99-99-999999.local
com.apple.TimeMachine.2026-04-12-093015.local;echo pwned
";
        let snaps = parse_tmutil_snapshots(output, "/");
        assert_eq!(snaps.len(), 3);
        assert_eq!(snaps[0].date_token, "2026-04-12-093015");
        assert_eq!(snaps[0].id, "com.apple.TimeMachine.2026-04-12-093015.local");
        assert_eq!(snaps[0].display_time, "2026-04-12 09:30:15");
        assert_eq!(snaps[0].volume, "/");
        assert_eq!(snaps[0].source, "Time Machine");
        assert_eq!(snaps[1].date_token, "2026-04-11-231500");
        assert_eq!(snaps[2].date_token, "2026-04-10-080000");
    }

    #[test]
    fn parse_tmutil_listlocalsnapshotdates_and_deduplicate() {
        let output = "\
Snapshot dates for disk /:
2026-04-12-093015
2026-04-11-120000
com.apple.TimeMachine.2026-04-12-093015.local
2026-04-11-120000
com.apple.apfs.2026-04-13-010203.local
";
        let snaps = parse_tmutil_snapshots(output, " / ");
        assert_eq!(snaps.len(), 3);
        assert_eq!(snaps[0].date_token, "2026-04-13-010203");
        assert_eq!(snaps[0].source, "APFS Local");
        assert_eq!(snaps[1].date_token, "2026-04-12-093015");
        assert_eq!(snaps[1].id, "com.apple.TimeMachine.2026-04-12-093015.local");
        assert_eq!(snaps[1].source, "Time Machine");
        assert_eq!(snaps[2].date_token, "2026-04-11-120000");
        assert_eq!(snaps[2].source, "APFS Local");
        assert_eq!(snaps[2].volume, "/");
    }

    #[test]
    fn parse_empty_and_header_only_outputs_returns_empty() {
        assert!(parse_tmutil_snapshots("", "/").is_empty());
        assert!(parse_tmutil_snapshots("Snapshots for disk /:\n   \n", "").is_empty());
    }

    #[test]
    fn validate_thin_gb_enforces_bounds_and_decimal_bytes() {
        assert_eq!(validate_thin_gb(1), Ok(1_000_000_000));
        assert_eq!(validate_thin_gb(10), Ok(10_000_000_000));
        assert_eq!(validate_thin_gb(100), Ok(100_000_000_000));
        assert!(validate_thin_gb(0).is_err());
        assert!(validate_thin_gb(101).is_err());
        assert!(validate_thin_gb(u64::MAX).is_err());
    }

    #[test]
    fn delete_and_thin_reject_invalid_inputs_before_spawning() {
        assert!(delete_local_apfs_snapshot("../2026-04-12-093015;id").is_err());
        assert!(thin_local_apfs_snapshots(0).is_err());
        assert!(thin_local_apfs_snapshots(500).is_err());
    }

    #[test]
    fn bilingual_error_messages_cover_zh_and_en() {
        let zh = invalid_date_error(Locale::ZhHans, "bad");
        let en = invalid_date_error(Locale::En, "bad");
        assert!(zh.contains("bad") && en.contains("bad") && zh != en);
        assert!(invalid_thin_gb_error(Locale::ZhHans, 0).contains("1–100"));
        assert!(invalid_thin_gb_error(Locale::En, 0).contains("1 and 100"));

        let perm_zh = format_command_error(Locale::ZhHans, "delete", "Permission denied", "");
        let perm_en = format_command_error(Locale::En, "delete", "Operation not permitted", "");
        assert!(perm_zh.contains("权限"));
        assert!(perm_en.to_ascii_lowercase().contains("permission"));
    }

    #[test]
    fn future_snapshot_age_is_distinct_from_the_current_hour() {
        let token = "2028-01-01-000000";
        let at = snapshot_token_epoch_secs(token).unwrap();
        for (loc, future, recent) in [
            (Locale::ZhHans, "晚于本机时间", "1 小时内"),
            (Locale::En, "Ahead of local time", "< 1h ago"),
        ] {
            assert_eq!(snapshot_age_label_for(token, at - 1, loc), future);
            assert_eq!(snapshot_age_label_for(token, at, loc), recent);
            assert!(snapshot_age_label_for("invalid", 0, loc).is_empty());
        }
    }

    #[test]
    fn snapshot_age_label_formats_hours_and_days_in_both_locales() {
        let base = snapshot_token_epoch_secs("2026-06-15-100000").unwrap();
        assert_eq!(
            snapshot_age_label_for("2026-06-15-100000", base + 1200, Locale::ZhHans),
            "1 小时内"
        );
        assert_eq!(
            snapshot_age_label_for("2026-06-15-100000", base + 1200, Locale::En),
            "< 1h ago"
        );
        assert_eq!(
            snapshot_age_label_for("2026-06-15-100000", base + 3 * 3600, Locale::ZhHans),
            "3 小时前"
        );
        assert_eq!(
            snapshot_age_label_for("2026-06-15-100000", base + 3 * 3600, Locale::En),
            "3h ago"
        );
        assert_eq!(
            snapshot_age_label_for("2026-06-15-100000", base + 2 * 86_400, Locale::ZhHans),
            "2 天前"
        );
        assert_eq!(
            snapshot_age_label_for("2026-06-15-100000", base + 2 * 86_400, Locale::En),
            "2d ago"
        );
        assert!(current_local_civil_epoch_secs() > 1_700_000_000);
    }

    #[test]
    fn list_local_apfs_snapshots_returns_valid_report_on_host() {
        let report = list_local_apfs_snapshots();
        assert_eq!(report.volume, "/");
        if report.available {
            assert!(report.error.is_none());
            for snap in &report.snapshots {
                assert!(is_valid_snapshot_date(&snap.date_token));
                assert!(!snap.display_time.is_empty());
            }
        }
    }

    #[test]
    fn parse_created_snapshot_date_extracts_valid_and_rejects_injection() {
        assert_eq!(
            parse_created_snapshot_date("Created local snapshot with date: 2026-12-31-204500")
                .as_deref(),
            Some("2026-12-31-204500")
        );
        assert_eq!(
            parse_created_snapshot_date(
                "  Note: creating...\nCreated local snapshot with date: 2026-01-05-090501 \n"
            )
            .as_deref(),
            Some("2026-01-05-090501")
        );
        assert_eq!(
            parse_created_snapshot_date("Created local snapshot with date: 2026-99-99-999999"),
            None
        );
        assert_eq!(
            parse_created_snapshot_date(
                "Created local snapshot with date: 2026-12-31-204500;rm -rf /"
            ),
            None
        );
        assert_eq!(
            parse_created_snapshot_date("Created local snapshot with date: ../2026-12-31-204500"),
            None
        );
        assert_eq!(parse_created_snapshot_date(""), None);
    }

    #[test]
    fn format_created_snapshot_message_formats_bilingual_output() {
        let zh = format_created_snapshot_message(
            Locale::ZhHans,
            "Created local snapshot with date: 2026-12-31-204500",
        );
        let en = format_created_snapshot_message(
            Locale::En,
            "Created local snapshot with date: 2026-12-31-204500",
        );
        assert_eq!(zh, "已创建本地 APFS 快照：2026-12-31 20:45:00");
        assert_eq!(en, "Created local APFS snapshot: 2026-12-31 20:45:00");

        assert_eq!(
            format_created_snapshot_message(Locale::ZhHans, ""),
            "已创建本地 APFS 快照"
        );
        assert_eq!(
            format_created_snapshot_message(Locale::En, ""),
            "Created local APFS snapshot"
        );
    }
}
