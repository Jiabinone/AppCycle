//! 操作历史组合筛选与安全保留裁剪引擎。

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::history::{
    MAX_HISTORY_ENTRIES, history_path, parse_reclaimed_bytes_from_delta, save_history_to_path,
};
use crate::i18n::current_locale;
use crate::i18n_core;
use crate::models::{HistoryEntry, HistoryKind};
use crate::release_date::format_local_datetime;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistoryTimeScope {
    #[default]
    All,
    Today,
    YesterdayOrToday,
    Older,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistoryFilterOptions {
    pub kind: Option<HistoryKind>,
    pub reclaimed_only: bool,
    pub time_scope: HistoryTimeScope,
}

impl HistoryFilterOptions {
    pub fn has_active_filters(self) -> bool {
        self.kind.is_some() || self.reclaimed_only || self.time_scope != HistoryTimeScope::All
    }
}

#[derive(Clone, Debug)]
pub struct HistoryRetentionPlan {
    pub keep_latest: usize,
    pub kept_count: usize,
    pub pruned_count: usize,
    pub kept_entries: Vec<HistoryEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DayBucket {
    Today,
    Yesterday,
    Older,
}

fn local_today_and_yesterday_ymd() -> (String, String) {
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let today_dt = format_local_datetime(now_secs);
    let yesterday_dt = format_local_datetime(now_secs.saturating_sub(86_400));
    let today = today_dt.get(..10).unwrap_or("1970-01-01").to_string();
    let yesterday = yesterday_dt.get(..10).unwrap_or("1970-01-01").to_string();
    (today, yesterday)
}

fn starts_with_ascii_word_ci(haystack: &str, prefix: &str) -> bool {
    let Some(head) = haystack.get(..prefix.len()) else {
        return false;
    };
    if !head.eq_ignore_ascii_case(prefix) {
        return false;
    }
    match haystack.as_bytes().get(prefix.len()) {
        None => true,
        Some(b) => !b.is_ascii_alphanumeric(),
    }
}

fn is_ymd_prefix(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 10 {
        return false;
    }
    let digits_and_dashes = b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit);
    if !digits_and_dashes {
        return false;
    }
    match b.get(10) {
        None => true,
        Some(next) => !next.is_ascii_digit() && *next != b'-',
    }
}

fn is_md_prefix(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 5 {
        return false;
    }
    let digits_and_dash = b[0..2].iter().all(u8::is_ascii_digit)
        && b[2] == b'-'
        && b[3..5].iter().all(u8::is_ascii_digit);
    if !digits_and_dash {
        return false;
    }
    match b.get(5) {
        None => true,
        Some(next) => !next.is_ascii_digit() && *next != b'-',
    }
}

fn classify_timestamp_against(raw: &str, today_ymd: &str, yesterday_ymd: &str) -> DayBucket {
    let s = raw.trim();
    if s.starts_with("今天") || starts_with_ascii_word_ci(s, "Today") {
        return DayBucket::Today;
    }
    if s.starts_with("昨天") || starts_with_ascii_word_ci(s, "Yesterday") {
        return DayBucket::Yesterday;
    }
    if is_ymd_prefix(s)
        && let Some(ymd) = s.get(..10)
    {
        if ymd == today_ymd {
            return DayBucket::Today;
        }
        if ymd == yesterday_ymd {
            return DayBucket::Yesterday;
        }
        return DayBucket::Older;
    }
    if is_md_prefix(s)
        && let Some(md) = s.get(..5)
    {
        if today_ymd.get(5..10) == Some(md) {
            return DayBucket::Today;
        }
        if yesterday_ymd.get(5..10) == Some(md) {
            return DayBucket::Yesterday;
        }
        return DayBucket::Older;
    }
    DayBucket::Older
}

pub fn has_reclaimed_space(entry: &HistoryEntry) -> bool {
    entry
        .delta_label
        .as_deref()
        .and_then(parse_reclaimed_bytes_from_delta)
        .is_some_and(|bytes| bytes > 0)
}

pub fn count_reclaimed_entries(entries: &[HistoryEntry]) -> usize {
    entries.iter().filter(|e| has_reclaimed_space(e)).count()
}

/// 按原始标题和详情检索，不把本地化时间或类型标签算作命中。
pub fn search_history(
    mut entries: Vec<HistoryEntry>,
    search: &str,
    kind: Option<HistoryKind>,
    reclaimed_only: bool,
    limit: usize,
) -> Vec<HistoryEntry> {
    let needle = search.trim().to_lowercase();
    if !needle.is_empty() {
        entries.retain(|entry| {
            entry.title.to_lowercase().contains(&needle)
                || entry.detail.to_lowercase().contains(&needle)
        });
    }
    super::query_history(entries, kind, reclaimed_only, limit)
}

fn matches_history_options_with_dates(
    entry: &HistoryEntry,
    opts: &HistoryFilterOptions,
    today_ymd: &str,
    yesterday_ymd: &str,
) -> bool {
    let kind_ok = match opts.kind {
        None => true,
        Some(HistoryKind::Config) => {
            matches!(entry.kind, HistoryKind::Config | HistoryKind::Install)
        }
        Some(target) => entry.kind == target,
    };
    if !kind_ok {
        return false;
    }
    if opts.reclaimed_only && !has_reclaimed_space(entry) {
        return false;
    }
    if opts.time_scope == HistoryTimeScope::All {
        return true;
    }
    let bucket = classify_timestamp_against(&entry.timestamp, today_ymd, yesterday_ymd);
    match opts.time_scope {
        HistoryTimeScope::All => true,
        HistoryTimeScope::Today => bucket == DayBucket::Today,
        HistoryTimeScope::YesterdayOrToday => {
            matches!(bucket, DayBucket::Today | DayBucket::Yesterday)
        }
        HistoryTimeScope::Older => bucket == DayBucket::Older,
    }
}

pub fn matches_history_options(entry: &HistoryEntry, opts: &HistoryFilterOptions) -> bool {
    if opts.time_scope == HistoryTimeScope::All {
        return matches_history_options_with_dates(entry, opts, "", "");
    }
    let (today_ymd, yesterday_ymd) = local_today_and_yesterday_ymd();
    matches_history_options_with_dates(entry, opts, &today_ymd, &yesterday_ymd)
}

pub fn filter_history_entries<'a>(
    entries: &'a [HistoryEntry],
    opts: &HistoryFilterOptions,
) -> Vec<&'a HistoryEntry> {
    if opts.time_scope == HistoryTimeScope::All {
        return entries
            .iter()
            .filter(|e| matches_history_options_with_dates(e, opts, "", ""))
            .collect();
    }
    let (today_ymd, yesterday_ymd) = local_today_and_yesterday_ymd();
    entries
        .iter()
        .filter(|e| matches_history_options_with_dates(e, opts, &today_ymd, &yesterday_ymd))
        .collect()
}

pub fn plan_history_retention(
    entries: &[HistoryEntry],
    keep_latest: usize,
) -> HistoryRetentionPlan {
    // 与 save_history_to_path 的持久化上限一致，避免回传磁盘上不存在的记录。
    let kept_count = entries.len().min(keep_latest).min(MAX_HISTORY_ENTRIES);
    let pruned_count = entries.len().saturating_sub(kept_count);
    HistoryRetentionPlan {
        keep_latest,
        kept_count,
        pruned_count,
        kept_entries: entries[..kept_count].to_vec(),
    }
}

pub fn prune_history_keep_latest_at(
    path: &Path,
    entries: &[HistoryEntry],
    keep_latest: usize,
) -> Result<HistoryRetentionPlan, String> {
    let plan = plan_history_retention(entries, keep_latest);
    save_history_to_path(path, &plan.kept_entries)?;
    Ok(plan)
}

pub fn prune_history_keep_latest(
    entries: &[HistoryEntry],
    keep_latest: usize,
) -> Result<HistoryRetentionPlan, String> {
    let loc = current_locale();
    let path = history_path().ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    prune_history_keep_latest_at(&path, entries, keep_latest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::load_history_from_path;
    use std::path::PathBuf;

    fn mk_entry(
        kind: HistoryKind,
        title: &str,
        timestamp: &str,
        delta_label: Option<&str>,
    ) -> HistoryEntry {
        HistoryEntry {
            kind,
            title: title.to_string(),
            detail: "detail".to_string(),
            timestamp: timestamp.to_string(),
            delta_label: delta_label.map(str::to_string),
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "appcycle_history_query_test_{}_{}_{}",
            tag,
            std::process::id(),
            nanos
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn cli_search_checks_title_and_detail_before_limit_and_keeps_exact_kind() {
        let mut first = mk_entry(HistoryKind::Config, "目录设置", "Today", Some("-4 MB"));
        first.detail = "~/项目/Paper Tools [1]".into();
        let entries = vec![
            mk_entry(HistoryKind::Config, "Other", "Paper Tools", Some("-1 MB")),
            mk_entry(HistoryKind::Install, "Paper Tools", "Today", Some("-2 MB")),
            mk_entry(HistoryKind::Config, "Paper Tools", "Today", Some("-0 B")),
            first,
            mk_entry(
                HistoryKind::Config,
                "Paper Tools",
                "Yesterday",
                Some("-5 MB"),
            ),
        ];
        let matches = |term: &str, limit| {
            search_history(
                entries.clone(),
                term,
                Some(HistoryKind::Config),
                true,
                limit,
            )
        };
        let recent = matches("  PAPER tools ", 1);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].title, "目录设置");
        assert_eq!(matches("项目", 10).len(), 1);
        assert_eq!(matches("[1]", 10).len(), 1);
        assert!(matches(".*", 10).is_empty());
        assert!(matches("yesterday", 10).is_empty());
        assert_eq!(matches("", 10).len(), 3);
        assert_eq!(matches("paper", 10).len(), 2);
        assert!(matches("paper", 0).is_empty());
    }

    #[test]
    fn test_matches_history_options_kind_and_reclaimed_only() {
        let clean_reclaimed = mk_entry(
            HistoryKind::Clean,
            "Xcode Cache",
            "今天 10:00",
            Some("-512.0 MB"),
        );
        let clean_zero = mk_entry(HistoryKind::Clean, "Empty", "Today 10:05", Some("-0 B"));
        let update_positive = mk_entry(
            HistoryKind::Update,
            "Raycast",
            "今天 11:00",
            Some("+12.0 MB"),
        );
        let install_other = mk_entry(HistoryKind::Install, "ripgrep", "今天 12:00", None);
        let config_other = mk_entry(HistoryKind::Config, "Shell", "今天 13:00", None);

        let all_opts = HistoryFilterOptions::default();
        assert!(!all_opts.has_active_filters());
        assert!(matches_history_options(&clean_reclaimed, &all_opts));
        assert!(matches_history_options(&clean_zero, &all_opts));
        assert!(matches_history_options(&update_positive, &all_opts));

        let other_kind = HistoryFilterOptions {
            kind: Some(HistoryKind::Config),
            reclaimed_only: false,
            time_scope: HistoryTimeScope::All,
        };
        assert!(other_kind.has_active_filters());
        assert!(matches_history_options(&install_other, &other_kind));
        assert!(matches_history_options(&config_other, &other_kind));
        assert!(!matches_history_options(&clean_reclaimed, &other_kind));

        let reclaimed_opts = HistoryFilterOptions {
            kind: None,
            reclaimed_only: true,
            time_scope: HistoryTimeScope::All,
        };
        assert!(matches_history_options(&clean_reclaimed, &reclaimed_opts));
        assert!(!matches_history_options(&clean_zero, &reclaimed_opts));
        assert!(!matches_history_options(&update_positive, &reclaimed_opts));
        assert!(!matches_history_options(&install_other, &reclaimed_opts));
        assert_eq!(
            count_reclaimed_entries(&[
                clean_reclaimed,
                clean_zero,
                update_positive,
                install_other,
                config_other
            ]),
            1
        );
    }

    #[test]
    fn test_matches_history_options_time_scopes_bilingual_and_absolute() {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let today_abs = format_local_datetime(now_secs);
        let yesterday_abs = format_local_datetime(now_secs.saturating_sub(86_400));
        let today_md = format!("{} 09:30", &today_abs[5..10]);
        let yesterday_md = format!("{} 09:30", &yesterday_abs[5..10]);

        let zh_today = mk_entry(HistoryKind::Clean, "zh_today", "今天 15:41", Some("-10 MB"));
        let en_today = mk_entry(
            HistoryKind::Clean,
            "en_today",
            "Today 15:41",
            Some("-10 MB"),
        );
        let abs_today = mk_entry(HistoryKind::Clean, "abs_today", &today_abs, Some("-10 MB"));
        let md_today = mk_entry(HistoryKind::Clean, "md_today", &today_md, Some("-10 MB"));

        let zh_yest = mk_entry(HistoryKind::Clean, "zh_yest", "昨天 08:20", Some("-20 MB"));
        let en_yest = mk_entry(
            HistoryKind::Clean,
            "en_yest",
            "Yesterday 08:20",
            Some("-20 MB"),
        );
        let abs_yest = mk_entry(HistoryKind::Clean, "abs_yest", &yesterday_abs, None);
        let md_yest = mk_entry(HistoryKind::Clean, "md_yest", &yesterday_md, None);

        let old_abs = mk_entry(
            HistoryKind::Uninstall,
            "old_abs",
            "2023-01-15 14:00",
            Some("-1.20 GB"),
        );
        let old_md = mk_entry(HistoryKind::Update, "old_md", "01-15 14:00", None);
        let entries = vec![
            zh_today, en_today, abs_today, md_today, zh_yest, en_yest, abs_yest, md_yest, old_abs,
            old_md,
        ];

        let today_only = filter_history_entries(
            &entries,
            &HistoryFilterOptions {
                kind: None,
                reclaimed_only: false,
                time_scope: HistoryTimeScope::Today,
            },
        );
        let today_titles: Vec<&str> = today_only.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(
            today_titles,
            vec!["zh_today", "en_today", "abs_today", "md_today"]
        );

        let recent = filter_history_entries(
            &entries,
            &HistoryFilterOptions {
                kind: None,
                reclaimed_only: false,
                time_scope: HistoryTimeScope::YesterdayOrToday,
            },
        );
        assert_eq!(recent.len(), 8);

        let older = filter_history_entries(
            &entries,
            &HistoryFilterOptions {
                kind: None,
                reclaimed_only: false,
                time_scope: HistoryTimeScope::Older,
            },
        );
        let older_titles: Vec<&str> = older.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(older_titles, vec!["old_abs", "old_md"]);

        let combo = filter_history_entries(
            &entries,
            &HistoryFilterOptions {
                kind: Some(HistoryKind::Uninstall),
                reclaimed_only: true,
                time_scope: HistoryTimeScope::Older,
            },
        );
        assert_eq!(combo.len(), 1);
        assert_eq!(combo[0].title, "old_abs");
    }

    #[test]
    fn test_classify_timestamp_against_year_boundary_and_invalid_prefixes() {
        assert_eq!(
            classify_timestamp_against("2027-01-01 00:01", "2027-01-01", "2026-12-31"),
            DayBucket::Today
        );
        assert_eq!(
            classify_timestamp_against("2026-12-31 23:59", "2027-01-01", "2026-12-31"),
            DayBucket::Yesterday
        );
        assert_eq!(
            classify_timestamp_against("12-31 23:59", "2027-01-01", "2026-12-31"),
            DayBucket::Yesterday
        );
        assert_eq!(
            classify_timestamp_against("Today", "2027-01-01", "2026-12-31"),
            DayBucket::Today
        );
        assert_eq!(
            classify_timestamp_against("Todayx", "2027-01-01", "2026-12-31"),
            DayBucket::Older
        );
        assert_eq!(
            classify_timestamp_against("", "2027-01-01", "2026-12-31"),
            DayBucket::Older
        );
    }

    #[test]
    fn test_plan_and_prune_history_retention_boundaries_and_atomic_write() {
        let entries: Vec<HistoryEntry> = (0..5)
            .map(|i| {
                mk_entry(
                    HistoryKind::Clean,
                    &format!("entry-{i}"),
                    "今天 10:00",
                    None,
                )
            })
            .collect();

        let no_prune = plan_history_retention(&entries, 10);
        assert_eq!(no_prune.keep_latest, 10);
        assert_eq!(no_prune.kept_count, 5);
        assert_eq!(no_prune.pruned_count, 0);
        assert_eq!(no_prune.kept_entries.len(), 5);

        let exact_keep = plan_history_retention(&entries, 5);
        assert_eq!(exact_keep.kept_count, 5);
        assert_eq!(exact_keep.pruned_count, 0);

        let zero_keep = plan_history_retention(&entries, 0);
        assert_eq!(zero_keep.kept_count, 0);
        assert_eq!(zero_keep.pruned_count, 5);
        assert!(zero_keep.kept_entries.is_empty());

        let dir = temp_dir("prune");
        let path = dir.join("history.json");
        let many = vec![entries[0].clone(); MAX_HISTORY_ENTRIES + 1];
        let capped = prune_history_keep_latest_at(&path, &many, many.len()).expect("cap history");
        assert_eq!(capped.kept_count, MAX_HISTORY_ENTRIES);
        assert_eq!(capped.pruned_count, 1);
        assert_eq!(
            capped.kept_entries.len(),
            load_history_from_path(&path).len()
        );

        let plan = prune_history_keep_latest_at(&path, &entries, 2).expect("prune atomically");
        assert_eq!(plan.keep_latest, 2);
        assert_eq!(plan.kept_count, 2);
        assert_eq!(plan.pruned_count, 3);
        assert_eq!(plan.kept_entries[0].title, "entry-0");
        assert_eq!(plan.kept_entries[1].title, "entry-1");

        let loaded = load_history_from_path(&path);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].title, "entry-0");
        assert_eq!(loaded[1].title, "entry-1");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
