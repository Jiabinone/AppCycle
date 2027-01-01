use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::i18n::Locale;
use crate::models::{UpdateItem, UpdateSource};
use crate::update_verify::is_https_url;

const MIN_VALID_UNIX_SECS: i64 = 946_684_800; // 2000-01-01T00:00:00Z
const MAX_VALID_UNIX_SECS: i64 = 4_102_444_800; // 2100-01-01T00:00:00Z

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Howard Hinnant 公历转自 1970-01-01 起的天数。
pub(crate) fn days_from_civil(year: i64, month: u32, day: u32) -> Option<i64> {
    // 先限制外部传入的年份，避免在校验时间戳之前就溢出。
    if !(0..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let max_d = days_in_month(year, month);
    if day == 0 || day > max_d {
        return None;
    }
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = u64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + u64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe as i64 - 719_468)
}

/// Howard Hinnant 自 1970-01-01 起的天数转 `(year, month, day)`。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

fn parse_tz_offset_hhmm(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("z") || s.eq_ignore_ascii_case("gmt") || s.eq_ignore_ascii_case("utc")
    {
        return Some(0);
    }
    match s.to_ascii_uppercase().as_str() {
        "EST" => return Some(-5 * 3600),
        "EDT" => return Some(-4 * 3600),
        "CST" => return Some(-6 * 3600),
        "CDT" => return Some(-5 * 3600),
        "MST" => return Some(-7 * 3600),
        "MDT" => return Some(-6 * 3600),
        "PST" => return Some(-8 * 3600),
        "PDT" => return Some(-7 * 3600),
        _ => {}
    }
    let sign = match s.as_bytes().first().copied() {
        Some(b'+') => 1i64,
        Some(b'-') => -1i64,
        _ => return None,
    };
    let rest = &s[1..];
    // 固定字节切片前排除多字节字符和字段内的额外正负号。
    if !rest.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return None;
    }
    let (h_str, m_str) = if let Some((h, m)) = rest.split_once(':') {
        (h, m)
    } else if rest.len() == 4 {
        (&rest[..2], &rest[2..4])
    } else if rest.len() == 2 {
        (rest, "00")
    } else {
        return None;
    };
    let hh: i64 = h_str.parse().ok()?;
    let mm: i64 = m_str.parse().ok()?;
    if hh > 14 || mm >= 60 {
        return None;
    }
    Some(sign * (hh * 3600 + mm * 60))
}

/// 获取本机 UTC 时区偏移秒数（进程生命周期内缓存一次 `/bin/date +%z`，失败回退 UTC+8）。
pub fn local_utc_offset_secs() -> i64 {
    static OFFSET: OnceLock<i64> = OnceLock::new();
    *OFFSET.get_or_init(|| {
        Command::new("/bin/date")
            .arg("+%z")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                let s = String::from_utf8_lossy(&o.stdout);
                parse_tz_offset_hhmm(s.trim())
            })
            .unwrap_or(8 * 3600)
    })
}

fn split_local_datetime(unix_secs: i64, offset_secs: i64) -> (i64, u32, u32, u32, u32, u32, i64) {
    let local = unix_secs.saturating_add(offset_secs);
    let days = local.div_euclid(86_400);
    let sec_of_day = local.rem_euclid(86_400) as u32;
    let (y, m, d) = civil_from_days(days);
    let hh = sec_of_day / 3600;
    let mm = (sec_of_day % 3600) / 60;
    let ss = sec_of_day % 60;
    (y, m, d, hh, mm, ss, days)
}

/// 将 Unix 秒格式化为本机时区的 `YYYY-MM-DD HH:MM`。
pub fn format_local_datetime(unix_secs: i64) -> String {
    let (y, m, d, hh, mm, _, _) = split_local_datetime(unix_secs, local_utc_offset_secs());
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, hh, mm)
}

fn parse_hms(hms: &str) -> Option<(u32, u32, u32)> {
    let mut parts = hms.split(':');
    let hh: u32 = parts.next()?.parse().ok()?;
    let mm: u32 = parts.next()?.parse().ok()?;
    let ss_part = parts.next().unwrap_or("0");
    let ss_clean = ss_part.split('.').next().unwrap_or(ss_part);
    let ss: u32 = ss_clean.parse().ok()?;
    if hh >= 24 || mm >= 60 || ss > 60 {
        return None;
    }
    Some((hh, mm, ss.min(59)))
}

fn parse_iso_timestamp(s: &str) -> Option<i64> {
    let trimmed = s.trim();
    if trimmed.len() < 10 {
        return None;
    }
    let date_part = trimmed.get(..10)?;
    let mut dp = date_part.split('-');
    let year: i64 = dp.next()?.parse().ok()?;
    let month: u32 = dp.next()?.parse().ok()?;
    let day: u32 = dp.next()?.parse().ok()?;
    let days = days_from_civil(year, month, day)?;

    // 纯日期 YYYY-MM-DD：按本地 00:00:00 存储，便于格式化时识别为仅日期精度
    if trimmed.len() == 10 {
        let ts = days
            .checked_mul(86_400)?
            .checked_sub(local_utc_offset_secs())?;
        return (MIN_VALID_UNIX_SECS..=MAX_VALID_UNIX_SECS)
            .contains(&ts)
            .then_some(ts);
    }

    let sep = trimmed.as_bytes().get(10).copied()?;
    if sep != b'T' && sep != b't' && sep != b' ' {
        return None;
    }
    let rest = trimmed[11..].trim();
    let (time_part, tz_offset) =
        if let Some(t) = rest.strip_suffix('Z').or_else(|| rest.strip_suffix('z')) {
            (t, 0i64)
        } else if let Some(pos) = rest.rfind(['+', '-']) {
            let tz_str = &rest[pos..];
            let off = parse_tz_offset_hhmm(tz_str)?;
            (&rest[..pos], off)
        } else {
            (rest, 0i64)
        };
    let (hh, mm, ss) = parse_hms(time_part.trim())?;
    let utc = days
        .checked_mul(86_400)?
        .checked_add(i64::from(hh) * 3600 + i64::from(mm) * 60 + i64::from(ss))?
        .checked_sub(tz_offset)?;
    (MIN_VALID_UNIX_SECS..=MAX_VALID_UNIX_SECS)
        .contains(&utc)
        .then_some(utc)
}

fn parse_month_abbr(m: &str) -> Option<u32> {
    match m.to_ascii_lowercase().as_str() {
        "jan" | "january" => Some(1),
        "feb" | "february" => Some(2),
        "mar" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "may" => Some(5),
        "jun" | "june" => Some(6),
        "jul" | "july" => Some(7),
        "aug" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "dec" | "december" => Some(12),
        _ => None,
    }
}

fn parse_rfc2822_timestamp(s: &str) -> Option<i64> {
    let body = match s.split_once(',') {
        Some((_, after)) => after.trim(),
        None => s.trim(),
    };
    let tokens: Vec<&str> = body.split_whitespace().collect();
    if tokens.len() < 4 {
        return None;
    }
    let day: u32 = tokens[0].parse().ok()?;
    let month = parse_month_abbr(tokens[1])?;
    let mut year: i64 = tokens[2].parse().ok()?;
    if year < 100 {
        year += 2000;
    }
    let (hh, mm, ss) = parse_hms(tokens[3])?;
    let tz_offset = tokens
        .get(4)
        .and_then(|t| parse_tz_offset_hhmm(t))
        .unwrap_or(0);
    let days = days_from_civil(year, month, day)?;
    let utc = days
        .checked_mul(86_400)?
        .checked_add(i64::from(hh) * 3600 + i64::from(mm) * 60 + i64::from(ss))?
        .checked_sub(tz_offset)?;
    (MIN_VALID_UNIX_SECS..=MAX_VALID_UNIX_SECS)
        .contains(&utc)
        .then_some(utc)
}

/// 解析 ISO 8601（含纯日期 `YYYY-MM-DD`）或 RFC 2822 / HTTP-date 为 Unix 秒。
pub fn parse_release_timestamp(raw: &str) -> Option<i64> {
    let cleaned = raw.trim().trim_matches(['"', '\'']).trim();
    if cleaned.is_empty() {
        return None;
    }
    parse_iso_timestamp(cleaned).or_else(|| parse_rfc2822_timestamp(cleaned))
}

fn format_published_label_at(
    unix_secs: i64,
    now_secs: i64,
    offset_secs: i64,
    locale: Locale,
) -> String {
    let (now_y, _, _, _, _, _, now_days) = split_local_datetime(now_secs, offset_secs);
    let (y, m, d, hh, mm, ss, ts_days) = split_local_datetime(unix_secs, offset_secs);
    let delta_days = now_days - ts_days;
    let date_only = hh == 0 && mm == 0 && ss == 0;

    match locale {
        Locale::ZhHans => {
            if delta_days == 0 {
                if date_only {
                    "发布于 今天".into()
                } else {
                    format!("发布于 今天 {:02}:{:02}", hh, mm)
                }
            } else if delta_days == 1 {
                if date_only {
                    "发布于 昨天".into()
                } else {
                    format!("发布于 昨天 {:02}:{:02}", hh, mm)
                }
            } else if y == now_y {
                if date_only {
                    format!("发布于 {:02}-{:02}", m, d)
                } else {
                    format!("发布于 {:02}-{:02} {:02}:{:02}", m, d, hh, mm)
                }
            } else {
                format!("发布于 {:04}-{:02}-{:02}", y, m, d)
            }
        }
        Locale::En => {
            if delta_days == 0 {
                if date_only {
                    "Released today".into()
                } else {
                    format!("Released today {:02}:{:02}", hh, mm)
                }
            } else if delta_days == 1 {
                if date_only {
                    "Released yesterday".into()
                } else {
                    format!("Released yesterday {:02}:{:02}", hh, mm)
                }
            } else if y == now_y {
                if date_only {
                    format!("Released {:02}-{:02}", m, d)
                } else {
                    format!("Released {:02}-{:02} {:02}:{:02}", m, d, hh, mm)
                }
            } else {
                format!("Released {:04}-{:02}-{:02}", y, m, d)
            }
        }
    }
}

/// 将发布时间戳格式化为面向软件更新卡片的紧凑本地标签。
pub fn format_published_label(unix_secs: i64, locale: Locale) -> String {
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(unix_secs);
    format_published_label_at(unix_secs, now_secs, local_utc_offset_secs(), locale)
}

/// 向 HTTPS 资源发起轻量 `HEAD` 请求，提取最后一个 `Last-Modified` 响应头为 Unix 秒。
pub fn probe_http_last_modified(url: &str) -> Option<i64> {
    if crate::settings::offline_checks() || !is_https_url(url) {
        return None;
    }
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSIL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--max-time",
            "2",
            "--retry",
            "0",
            "-A",
            "AppCycle-Updater/0.1",
            "--",
            url,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let headers = String::from_utf8_lossy(&out.stdout);
    let mut last_mod: Option<&str> = None;
    for line in headers.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("last-modified")
        {
            last_mod = Some(v.trim());
        }
    }
    last_mod.and_then(parse_release_timestamp)
}

fn load_cached_cask_urls(tokens: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if tokens.is_empty() {
        return out;
    }
    let Some(cache_file) =
        crate::cache::cache_path().and_then(|p| p.parent().map(|d| d.join("brew_casks.json")))
    else {
        return out;
    };
    let Ok(raw) = std::fs::read_to_string(cache_file) else {
        return out;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return out;
    };
    let Some(arr) = val.as_array() else {
        return out;
    };
    let wanted: std::collections::HashSet<String> =
        tokens.iter().map(|t| t.to_ascii_lowercase()).collect();
    for rec in arr {
        let Some(tok) = rec.get("token").and_then(|v| v.as_str()) else {
            continue;
        };
        let low = tok.to_ascii_lowercase();
        if !wanted.contains(&low) {
            continue;
        }
        if let Some(u) = rec.get("url").and_then(|v| v.as_str())
            && is_https_url(u)
        {
            out.insert(low, u.to_string());
        }
    }
    out
}

fn probe_itunes_release_date_by_adam_id(adam_id: &str) -> Option<i64> {
    if crate::settings::offline_checks() || !crate::appstore::is_valid_mas_app_id(adam_id) {
        return None;
    }
    for url in [
        format!("https://itunes.apple.com/lookup?id={}&country=cn", adam_id),
        format!("https://itunes.apple.com/lookup?id={}", adam_id),
    ] {
        let Ok(out) = Command::new("/usr/bin/curl")
            .args([
                "-fsSL",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-filesize",
                "1048576",
                "--max-time",
                "2.5",
                "--retry",
                "0",
                "--",
                &url,
            ])
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
            && let Some(date_str) = val
                .get("results")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|item| item.get("currentVersionReleaseDate"))
                .and_then(|v| v.as_str())
            && let Some(ts) = parse_release_timestamp(date_str)
        {
            return Some(ts);
        }
    }
    None
}

enum ProbeTask {
    Head(usize, String),
    ItunesAdamId(usize, String),
}

/// 仅针对最终筛出有更新且尚无 `published_at` 的少数条目，并发轻量补全发布时间（最多 6 路，单条 <= 2.5s）。
pub fn enrich_missing_published_dates(updates: &mut [UpdateItem]) {
    if crate::settings::offline_checks() || updates.is_empty() {
        return;
    }
    let brew_cask_tokens: Vec<String> = updates
        .iter()
        .filter(|u| {
            u.published_at.is_none()
                && u.source == UpdateSource::Homebrew
                && u.is_cask
                && u.download_url.is_none()
        })
        .filter_map(|u| u.package_name.clone())
        .collect();
    let cask_urls = load_cached_cask_urls(&brew_cask_tokens);

    let mut tasks = Vec::new();
    for (idx, item) in updates.iter().enumerate() {
        if item.published_at.is_some() {
            continue;
        }
        if let Some(dl) = item.download_url.as_deref()
            && is_https_url(dl)
        {
            tasks.push(ProbeTask::Head(idx, dl.to_string()));
            continue;
        }
        if item.source == UpdateSource::Homebrew
            && item.is_cask
            && let Some(pkg) = item.package_name.as_deref()
            && let Some(u) = cask_urls.get(&pkg.to_ascii_lowercase())
        {
            tasks.push(ProbeTask::Head(idx, u.clone()));
            continue;
        }
        if item.source == UpdateSource::AppStore
            && let Some(pkg) = item.package_name.as_deref()
            && crate::appstore::is_valid_mas_app_id(pkg)
        {
            tasks.push(ProbeTask::ItunesAdamId(idx, pkg.to_string()));
        }
    }

    if tasks.is_empty() {
        return;
    }

    let next_idx = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, i64)>> = Mutex::new(Vec::new());
    let workers = tasks.len().min(6);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    let Some(task) = tasks.get(i) else {
                        break;
                    };
                    if crate::settings::offline_checks() {
                        break;
                    }
                    let res = match task {
                        ProbeTask::Head(idx, url) => {
                            probe_http_last_modified(url).map(|ts| (*idx, ts))
                        }
                        ProbeTask::ItunesAdamId(idx, adam_id) => {
                            probe_itunes_release_date_by_adam_id(adam_id).map(|ts| (*idx, ts))
                        }
                    };
                    if let Some(pair) = res
                        && let Ok(mut g) = results.lock()
                    {
                        g.push(pair);
                    }
                }
            });
        }
    });

    if let Ok(resolved) = results.into_inner() {
        for (idx, ts) in resolved {
            if let Some(item) = updates.get_mut(idx) {
                item.published_at = Some(ts);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iso8601_and_rfc2822_and_rejects_invalid() {
        // 2026-12-30T15:37:24Z
        let iso = parse_release_timestamp("2026-12-30T15:37:24Z").expect("iso z");
        let iso_ms = parse_release_timestamp("2026-12-30T15:37:24.760Z").expect("iso ms");
        assert_eq!(iso, iso_ms);

        let iso_tz = parse_release_timestamp("2026-12-30T23:37:24+08:00").expect("iso +08:00");
        assert_eq!(iso, iso_tz);

        // Thu, 31 Dec 2026 04:13:09 GMT
        let rfc = parse_release_timestamp("Thu, 31 Dec 2026 04:13:09 GMT").expect("rfc gmt");
        let rfc_iso = parse_release_timestamp("2026-12-31T04:13:09Z").expect("same iso");
        assert_eq!(rfc, rfc_iso);

        let rfc_num = parse_release_timestamp("31 Dec 2026 12:13:09 +0800").expect("rfc +0800");
        assert_eq!(rfc, rfc_num);

        // Date-only
        let date_only = parse_release_timestamp("2026-12-11").expect("date only");
        let (y, m, d, hh, mm, ss, _) = split_local_datetime(date_only, local_utc_offset_secs());
        assert_eq!((y, m, d, hh, mm, ss), (2026, 12, 11, 0, 0, 0));

        // Invalid
        assert!(parse_release_timestamp("").is_none());
        assert!(parse_release_timestamp("not-a-date").is_none());
        assert!(parse_release_timestamp("2026-02-30").is_none());
        assert!(parse_release_timestamp("1995-01-01T00:00:00Z").is_none());
        assert!(parse_release_timestamp("2026-12-30T15:37:24+中0").is_none());
        assert!(parse_release_timestamp("31 Dec 9223372036854775807 04:13:09 GMT").is_none());
        assert!(parse_tz_offset_hhmm("+08:-01").is_none());
    }

    #[test]
    fn formats_relative_and_absolute_labels() {
        let off = 8 * 3600;
        let now = parse_release_timestamp("2026-12-31T08:00:00Z").expect("now"); // 12-31 16:00 +08
        let today = parse_release_timestamp("2026-12-31T01:12:00Z").expect("today"); // 12-31 09:12 +08
        let yesterday = parse_release_timestamp("2026-12-30T15:37:24Z").expect("yest"); // 12-30 23:37 +08
        let earlier = parse_release_timestamp("2026-11-25T02:00:00Z").expect("earlier"); // 11-25 10:00 +08
        let last_year = parse_release_timestamp("2025-12-01T00:00:00Z").expect("last year");

        assert_eq!(
            format_published_label_at(today, now, off, Locale::ZhHans),
            "发布于 今天 09:12"
        );
        assert_eq!(
            format_published_label_at(today, now, off, Locale::En),
            "Released today 09:12"
        );
        assert_eq!(
            format_published_label_at(yesterday, now, off, Locale::ZhHans),
            "发布于 昨天 23:37"
        );
        assert_eq!(
            format_published_label_at(earlier, now, off, Locale::ZhHans),
            "发布于 11-25 10:00"
        );
        assert_eq!(
            format_published_label_at(last_year, now, off, Locale::ZhHans),
            "发布于 2025-12-01"
        );
    }
}
