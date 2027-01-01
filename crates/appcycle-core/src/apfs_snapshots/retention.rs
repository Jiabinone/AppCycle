//! APFS 本地快照保留策略规划与安全批量裁剪引擎。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, current_locale};

use super::{
    ApfsSnapshot, current_local_civil_epoch_secs, delete_local_apfs_snapshot, format_snapshot_date,
    invalid_date_error, is_valid_snapshot_date, snapshot_token_epoch_secs,
};

/// APFS 本地快照保留策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApfsRetentionPolicy {
    /// 保留最新的 N 份本地快照（强制至少保留最新 1 份）。
    KeepLatest(usize),
    /// 保留最近 N 小时内的本地快照（强制至少保留最新 1 份）。
    KeepWithinHours(u64),
}

impl Default for ApfsRetentionPolicy {
    fn default() -> Self {
        Self::KeepLatest(3)
    }
}

/// 根据保留策略生成的确定性裁剪预览计划。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApfsRetentionPlan {
    pub policy: ApfsRetentionPolicy,
    pub total_count: usize,
    pub keep_tokens: Vec<String>,
    pub delete_tokens: Vec<String>,
    pub oldest_delete_display: Option<String>,
    pub newest_delete_display: Option<String>,
}

/// 批量裁剪执行结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApfsBatchPruneResult {
    pub deleted: usize,
    pub failed: Vec<(String, String)>,
}

/// 读取当前宿主本地民用纪元秒数，供策略规划计算快照年龄使用。
pub fn current_local_epoch_secs() -> u64 {
    current_local_civil_epoch_secs()
}

fn resolved_display_time(snapshot: &ApfsSnapshot) -> String {
    let trimmed = snapshot.display_time.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    format_snapshot_date(&snapshot.date_token).unwrap_or_else(|| snapshot.date_token.clone())
}

/// 按日期去重并降序规划。未来快照不参与裁剪，实际历史至少保留最新一份。
pub fn plan_apfs_retention(
    snapshots: &[ApfsSnapshot],
    policy: ApfsRetentionPolicy,
    now_epoch_secs: u64,
) -> ApfsRetentionPlan {
    let mut deduped = BTreeMap::new();
    for snap in snapshots {
        if let Some(timestamp) = snapshot_token_epoch_secs(&snap.date_token) {
            deduped
                .entry(snap.date_token.clone())
                .or_insert_with(|| (timestamp, resolved_display_time(snap)));
        }
    }

    let total_count = deduped.len();
    let mut keep_tokens = Vec::new();
    let mut delete_entries = Vec::new();
    let mut historical_count = 0usize;
    for (token, (timestamp, display)) in deduped.into_iter().rev() {
        // 时钟回拨后日期靠前的快照可能仍在未来，不能用它抵扣历史保留名额。
        let Some(age) = now_epoch_secs.checked_sub(timestamp) else {
            keep_tokens.push(token);
            continue;
        };
        historical_count += 1;
        let keep = match policy {
            ApfsRetentionPolicy::KeepLatest(limit) => historical_count <= limit.max(1),
            ApfsRetentionPolicy::KeepWithinHours(hours) => {
                historical_count == 1 || age <= hours.saturating_mul(3600)
            }
        };
        if keep {
            keep_tokens.push(token);
        } else {
            delete_entries.push((token, display));
        }
    }

    let newest_delete_display = delete_entries.first().map(|(_, d)| d.clone());
    let oldest_delete_display = delete_entries.last().map(|(_, d)| d.clone());
    let delete_tokens = delete_entries.into_iter().map(|(t, _)| t).collect();

    ApfsRetentionPlan {
        policy,
        total_count,
        keep_tokens,
        delete_tokens,
        oldest_delete_display,
        newest_delete_display,
    }
}

fn prune_apfs_snapshots_with<F>(tokens: &[String], mut delete_fn: F) -> ApfsBatchPruneResult
where
    F: FnMut(&str) -> Result<String, String>,
{
    let locale = current_locale();
    let mut result = ApfsBatchPruneResult::default();
    for token in tokens {
        if !is_valid_snapshot_date(token) {
            result
                .failed
                .push((token.clone(), invalid_date_error(locale, token)));
            continue;
        }
        match delete_fn(token) {
            Ok(_) => result.deleted += 1,
            Err(err) => result.failed.push((token.clone(), err)),
        }
    }
    result
}

/// 串行批量删除指定快照日期令牌列表；单条失败会记录详情并继续处理后续快照。
pub fn prune_apfs_snapshots_by_tokens(tokens: &[String]) -> ApfsBatchPruneResult {
    prune_apfs_snapshots_with(tokens, delete_local_apfs_snapshot)
}

/// 格式化双语保留策略裁剪预览摘要。
pub fn format_retention_plan_summary(plan: &ApfsRetentionPlan, loc: Locale) -> String {
    if plan.total_count == 0 {
        return match loc {
            Locale::ZhHans => "暂无可规划的合法本地快照".to_string(),
            Locale::En => "No valid local snapshots to plan".to_string(),
        };
    }

    let keep_n = plan.keep_tokens.len();
    let del_n = plan.delete_tokens.len();
    if del_n == 0 {
        return match loc {
            Locale::ZhHans => format!("当前 {keep_n} 份快照已符合保留策略，无需清理"),
            Locale::En => {
                if keep_n == 1 {
                    "Current 1 snapshot matches policy — nothing to prune".to_string()
                } else {
                    format!("All {keep_n} snapshots match policy — nothing to prune")
                }
            }
        };
    }

    let range_text = match (&plan.oldest_delete_display, &plan.newest_delete_display) {
        (Some(oldest), Some(newest)) if oldest == newest => Some(oldest.clone()),
        (Some(oldest), Some(newest)) => Some(format!("{oldest} ~ {newest}")),
        (Some(only), None) | (None, Some(only)) => Some(only.clone()),
        (None, None) => None,
    };

    match (loc, range_text) {
        (Locale::ZhHans, Some(range)) => {
            format!("将保留最新 {keep_n} 份，待清理 {del_n} 份（{range}）")
        }
        (Locale::ZhHans, None) => {
            format!("将保留最新 {keep_n} 份，待清理 {del_n} 份")
        }
        (Locale::En, Some(range)) => {
            format!("Keep latest {keep_n}, prune {del_n} ({range})")
        }
        (Locale::En, None) => {
            format!("Keep latest {keep_n}, prune {del_n}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_snap(token: &str) -> ApfsSnapshot {
        ApfsSnapshot {
            id: format!("com.apple.TimeMachine.{token}.local"),
            date_token: token.to_string(),
            display_time: format_snapshot_date(token).unwrap_or_default(),
            age_label: String::new(),
            volume: "/".to_string(),
            source: "Time Machine".to_string(),
        }
    }

    #[test]
    fn plan_keep_latest_3_and_7_orders_descending_and_records_range() {
        let snaps = vec![
            make_snap("2026-06-10-080000"),
            make_snap("2026-06-14-120000"),
            make_snap("2026-06-11-090000"),
            make_snap("2026-06-13-180000"),
            make_snap("2026-06-12-150000"),
        ];
        let now = snapshot_token_epoch_secs("2026-06-15-000000").unwrap();

        let plan3 = plan_apfs_retention(&snaps, ApfsRetentionPolicy::KeepLatest(3), now);
        assert_eq!(plan3.total_count, 5);
        assert_eq!(
            plan3.keep_tokens,
            vec![
                "2026-06-14-120000",
                "2026-06-13-180000",
                "2026-06-12-150000",
            ]
        );
        assert_eq!(
            plan3.delete_tokens,
            vec!["2026-06-11-090000", "2026-06-10-080000"]
        );
        assert_eq!(
            plan3.oldest_delete_display.as_deref(),
            Some("2026-06-10 08:00:00")
        );
        assert_eq!(
            plan3.newest_delete_display.as_deref(),
            Some("2026-06-11 09:00:00")
        );

        let plan7 = plan_apfs_retention(&snaps, ApfsRetentionPolicy::KeepLatest(7), now);
        assert_eq!(plan7.total_count, 5);
        assert_eq!(plan7.keep_tokens.len(), 5);
        assert!(plan7.delete_tokens.is_empty());
        assert_eq!(plan7.oldest_delete_display, None);
        assert_eq!(plan7.newest_delete_display, None);
    }

    #[test]
    fn future_snapshots_do_not_displace_the_latest_past_backup() {
        let now = snapshot_token_epoch_secs("2027-01-01-000000").expect("now");
        let snaps = [
            make_snap("2026-12-20-000000"),
            make_snap("2027-01-01-000001"),
            make_snap("2026-12-25-000000"),
            make_snap("2027-01-02-000000"),
        ];
        for policy in [
            ApfsRetentionPolicy::KeepLatest(0),
            ApfsRetentionPolicy::KeepLatest(1),
            ApfsRetentionPolicy::KeepWithinHours(24),
        ] {
            let plan = plan_apfs_retention(&snaps, policy, now);
            assert_eq!(plan.total_count, 4);
            assert_eq!(
                plan.keep_tokens,
                vec![
                    "2027-01-02-000000",
                    "2027-01-01-000001",
                    "2026-12-25-000000",
                ]
            );
            assert_eq!(plan.delete_tokens, vec!["2026-12-20-000000"]);
            assert_eq!(
                plan.oldest_delete_display.as_deref(),
                Some("2026-12-20 00:00:00")
            );
            assert_eq!(plan.newest_delete_display, plan.oldest_delete_display);
            let future = plan_apfs_retention(&snaps, policy, 0);
            assert_eq!(future.keep_tokens.len(), 4);
            assert!(future.delete_tokens.is_empty());
            assert!(future.oldest_delete_display.is_none());
        }
    }

    #[test]
    fn snapshot_at_current_second_counts_toward_the_quota() {
        let now = snapshot_token_epoch_secs("2027-01-01-000000").expect("now");
        let snaps = [
            make_snap("2027-01-01-000001"),
            make_snap("2027-01-01-000000"),
            make_snap("2026-12-31-235959"),
        ];
        let plan = plan_apfs_retention(&snaps, ApfsRetentionPolicy::KeepLatest(1), now);
        assert_eq!(
            plan.keep_tokens,
            vec!["2027-01-01-000001", "2027-01-01-000000"]
        );
        assert_eq!(plan.delete_tokens, vec!["2026-12-31-235959"]);
    }

    #[test]
    fn plan_keep_latest_zero_always_protects_newest_snapshot() {
        let snaps = vec![
            make_snap("2026-06-10-080000"),
            make_snap("2026-06-14-120000"),
        ];
        let now = snapshot_token_epoch_secs("2026-06-15-000000").unwrap();
        let plan = plan_apfs_retention(&snaps, ApfsRetentionPolicy::KeepLatest(0), now);
        assert_eq!(plan.keep_tokens, vec!["2026-06-14-120000"]);
        assert_eq!(plan.delete_tokens, vec!["2026-06-10-080000"]);

        let single = vec![make_snap("2026-06-14-120000")];
        let single_plan = plan_apfs_retention(&single, ApfsRetentionPolicy::KeepLatest(0), now);
        assert_eq!(single_plan.keep_tokens, vec!["2026-06-14-120000"]);
        assert!(single_plan.delete_tokens.is_empty());
    }

    #[test]
    fn plan_keep_within_hours_protects_latest_when_all_expired() {
        let now = snapshot_token_epoch_secs("2026-06-20-120000").unwrap();
        let all_old = vec![
            make_snap("2026-06-10-080000"),
            make_snap("2026-06-18-100000"),
            make_snap("2026-06-15-090000"),
        ];
        let plan = plan_apfs_retention(&all_old, ApfsRetentionPolicy::KeepWithinHours(24), now);
        assert_eq!(plan.total_count, 3);
        assert_eq!(plan.keep_tokens, vec!["2026-06-18-100000"]);
        assert_eq!(
            plan.delete_tokens,
            vec!["2026-06-15-090000", "2026-06-10-080000"]
        );

        let mixed = vec![
            make_snap("2026-06-20-110000"), // 1h ago -> keep
            make_snap("2026-06-19-120000"), // exactly 24h ago -> keep
            make_snap("2026-06-19-115959"), // 24h + 1s ago -> delete
        ];
        let mixed_plan = plan_apfs_retention(&mixed, ApfsRetentionPolicy::KeepWithinHours(24), now);
        assert_eq!(
            mixed_plan.keep_tokens,
            vec!["2026-06-20-110000", "2026-06-19-120000"]
        );
        assert_eq!(mixed_plan.delete_tokens, vec!["2026-06-19-115959"]);
        assert_eq!(
            mixed_plan.oldest_delete_display.as_deref(),
            Some("2026-06-19 11:59:59")
        );
        assert_eq!(
            mixed_plan.newest_delete_display.as_deref(),
            Some("2026-06-19 11:59:59")
        );
    }

    #[test]
    fn plan_filters_invalid_tokens_and_deduplicates_and_handles_empty() {
        let now = snapshot_token_epoch_secs("2026-06-20-120000").unwrap();
        let empty = plan_apfs_retention(&[], ApfsRetentionPolicy::KeepLatest(3), now);
        assert_eq!(empty.total_count, 0);
        assert!(empty.keep_tokens.is_empty());
        assert!(empty.delete_tokens.is_empty());

        let mut dup_empty_display = make_snap("2026-06-20-100000");
        dup_empty_display.display_time.clear();
        let mixed = vec![
            dup_empty_display,
            make_snap("2026-06-20-100000"),
            make_snap("bad-token;rm -rf /"),
            make_snap("2026-99-99-999999"),
            make_snap("2026-06-31-100000"),
            make_snap("2026-06-19-100000"),
        ];
        let plan = plan_apfs_retention(&mixed, ApfsRetentionPolicy::KeepLatest(1), now);
        assert_eq!(plan.total_count, 2);
        assert_eq!(plan.keep_tokens, vec!["2026-06-20-100000"]);
        assert_eq!(plan.delete_tokens, vec!["2026-06-19-100000"]);
        assert_eq!(
            plan.oldest_delete_display.as_deref(),
            Some("2026-06-19 10:00:00")
        );
    }

    #[test]
    fn format_retention_plan_summary_covers_all_states_in_zh_and_en() {
        let now = snapshot_token_epoch_secs("2026-06-20-120000").unwrap();
        let empty_plan = plan_apfs_retention(&[], ApfsRetentionPolicy::KeepLatest(3), now);
        assert_eq!(
            format_retention_plan_summary(&empty_plan, Locale::ZhHans),
            "暂无可规划的合法本地快照"
        );
        assert_eq!(
            format_retention_plan_summary(&empty_plan, Locale::En),
            "No valid local snapshots to plan"
        );

        let compliant = plan_apfs_retention(
            &[make_snap("2026-06-20-100000")],
            ApfsRetentionPolicy::KeepLatest(3),
            now,
        );
        assert!(format_retention_plan_summary(&compliant, Locale::ZhHans).contains("无需清理"));
        assert!(format_retention_plan_summary(&compliant, Locale::En).contains("nothing to prune"));

        let prune_multi = plan_apfs_retention(
            &[
                make_snap("2026-06-20-100000"),
                make_snap("2026-06-19-100000"),
                make_snap("2026-06-18-100000"),
            ],
            ApfsRetentionPolicy::KeepLatest(1),
            now,
        );
        let zh = format_retention_plan_summary(&prune_multi, Locale::ZhHans);
        let en = format_retention_plan_summary(&prune_multi, Locale::En);
        assert!(zh.contains("保留最新 1 份") && zh.contains("待清理 2 份"));
        assert!(zh.contains("2026-06-18 10:00:00 ~ 2026-06-19 10:00:00"));
        assert!(en.contains("Keep latest 1, prune 2"));
        assert!(en.contains("2026-06-18 10:00:00 ~ 2026-06-19 10:00:00"));
    }

    #[test]
    fn batch_prune_validates_tokens_and_continues_on_partial_failure() {
        let tokens = vec![
            "2026-06-18-100000".to_string(),
            "../bad-token".to_string(),
            "2026-06-17-100000".to_string(),
            "2026-06-16-100000".to_string(),
        ];
        let mut called_with = Vec::new();
        let res = prune_apfs_snapshots_with(&tokens, |tok| {
            called_with.push(tok.to_string());
            if tok == "2026-06-17-100000" {
                Err("mock permission denied".to_string())
            } else {
                Ok(format!("deleted {tok}"))
            }
        });
        assert_eq!(
            called_with,
            vec![
                "2026-06-18-100000",
                "2026-06-17-100000",
                "2026-06-16-100000"
            ]
        );
        assert_eq!(res.deleted, 2);
        assert_eq!(res.failed.len(), 2);
        assert_eq!(res.failed[0].0, "../bad-token");
        assert_eq!(res.failed[1].0, "2026-06-17-100000");
        assert_eq!(res.failed[1].1, "mock permission denied");
    }

    #[test]
    fn public_prune_rejects_invalid_tokens_without_invoking_tmutil() {
        let res = prune_apfs_snapshots_by_tokens(&[
            "".to_string(),
            "2026-06-18-100000;id".to_string(),
            "2026-99-99-999999".to_string(),
        ]);
        assert_eq!(res.deleted, 0);
        assert_eq!(res.failed.len(), 3);
    }
}
