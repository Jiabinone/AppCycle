//! 全机安全与隐私审计核心引擎（重复应用检测、签名/公证/沙盒/敏感权限聚合与过滤）。

pub mod triage;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::{AppEntry, AppSource};
use crate::security_profile::{AppSecurityProfile, inspect_app_security_profile};

const MAX_AUDIT_WORKERS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateAppCopy {
    pub app_id: usize,
    pub name: String,
    pub path: String,
    pub version: String,
    pub source: AppSource,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateAppGroup {
    pub bundle_id: String,
    pub display_name: String,
    pub copies: Vec<DuplicateAppCopy>,
    pub reclaimable_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditRiskLevel {
    Clean,
    Attention,
    High,
}

impl AuditRiskLevel {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::Clean => pick_for(loc, "正常", "Clean"),
            Self::Attention => pick_for(loc, "需关注", "Attention"),
            Self::High => pick_for(loc, "高风险", "High Risk"),
        }
    }

    pub fn label(self) -> &'static str {
        self.label_for(current_locale())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SecurityAuditFilter {
    #[default]
    All,
    Risky,
    NotNotarized,
    SystemExt,
    NonSandboxed,
    SensitivePerms,
    Duplicates,
}

impl SecurityAuditFilter {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::All => pick_for(loc, "全部", "All"),
            Self::Risky => pick_for(loc, "存在风险", "Risky"),
            Self::NotNotarized => pick_for(loc, "未公证", "Not Notarized"),
            Self::SystemExt => pick_for(loc, "系统扩展", "System Extensions"),
            Self::NonSandboxed => pick_for(loc, "非沙盒", "Non-Sandboxed"),
            Self::SensitivePerms => pick_for(loc, "敏感权限", "Sensitive Permissions"),
            Self::Duplicates => pick_for(loc, "重复副本", "Duplicates"),
        }
    }

    pub fn label(self) -> &'static str {
        self.label_for(current_locale())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SecurityAuditItem {
    pub app_id: usize,
    pub name: String,
    pub bundle_id: String,
    pub path: String,
    pub version: String,
    pub source: AppSource,
    pub team_id: String,
    pub authority: String,
    pub notarized_ok: bool,
    pub notarized_status: String,
    pub hardened_runtime: bool,
    pub sandboxed: bool,
    pub has_system_extension: bool,
    pub unsigned_or_adhoc: bool,
    pub sensitive_entitlements: Vec<String>,
    pub risk_level: AuditRiskLevel,
    pub risk_reasons: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityBucket {
    pub capability: String,
    pub app_count: usize,
    pub app_ids: Vec<usize>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SecurityAuditReport {
    pub audited_apps: usize,
    pub notarized_count: usize,
    pub unsigned_or_adhoc_count: usize,
    pub not_notarized_count: usize,
    pub system_extension_count: usize,
    pub non_sandboxed_count: usize,
    pub sensitive_apps_count: usize,
    pub items: Vec<SecurityAuditItem>,
    pub capability_buckets: Vec<CapabilityBucket>,
    pub duplicates: Vec<DuplicateAppGroup>,
}

impl SecurityAuditReport {
    /// 即使调用方只展示部分记录，风险阈值也按完整审计结果判断。
    pub fn count_at_or_above(&self, threshold: AuditRiskLevel) -> usize {
        let rank = risk_rank(threshold);
        self.items
            .iter()
            .filter(|item| risk_rank(item.risk_level) >= rank)
            .count()
    }
}

fn normalize_app_path(path: &str) -> String {
    path.trim().trim_end_matches('/').to_lowercase()
}

fn risk_rank(level: AuditRiskLevel) -> u8 {
    match level {
        AuditRiskLevel::Clean => 0,
        AuditRiskLevel::Attention => 1,
        AuditRiskLevel::High => 2,
    }
}

fn dedup_entitlements(raw: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in raw {
        let trimmed = item.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn detect_duplicate_apps(apps: &[AppEntry]) -> Vec<DuplicateAppGroup> {
    let mut by_bundle: HashMap<String, Vec<&AppEntry>> = HashMap::new();
    for app in apps {
        let bid = app.bundle_id.trim().to_lowercase();
        if !bid.is_empty() {
            by_bundle.entry(bid).or_default().push(app);
        }
    }

    let mut groups = Vec::new();
    for (bundle_id, entries) in by_bundle {
        let mut seen_paths = HashSet::new();
        let mut copies = Vec::new();
        for app in entries {
            let norm = normalize_app_path(&app.path);
            if norm.is_empty() || !seen_paths.insert(norm) {
                continue;
            }
            // 重复安装副本共享同一份 ~/Library 用户数据，仅按 .app 本体体积统计各副本大小与可回收估算，避免把共享数据重复累加。
            copies.push(DuplicateAppCopy {
                app_id: app.id,
                name: app.name.clone(),
                path: app.path.clone(),
                version: app.version.clone(),
                source: app.source,
                total_bytes: app.binary_size_bytes,
            });
        }
        if copies.len() < 2 {
            continue;
        }
        copies.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.app_id.cmp(&b.app_id)));
        let total_sum = copies
            .iter()
            .fold(0u64, |acc, c| acc.saturating_add(c.total_bytes));
        let max_copy = copies.iter().map(|c| c.total_bytes).max().unwrap_or(0);
        let display_name = copies
            .iter()
            .find(|c| !c.name.trim().is_empty())
            .map(|c| c.name.clone())
            .unwrap_or_else(|| bundle_id.clone());

        groups.push(DuplicateAppGroup {
            bundle_id,
            display_name,
            copies,
            reclaimable_bytes: total_sum.saturating_sub(max_copy),
        });
    }

    groups.sort_by(|a, b| {
        b.reclaimable_bytes
            .cmp(&a.reclaimable_bytes)
            .then_with(|| {
                a.display_name
                    .to_lowercase()
                    .cmp(&b.display_name.to_lowercase())
            })
            .then_with(|| a.bundle_id.cmp(&b.bundle_id))
    });
    groups
}

pub fn build_security_audit_report(
    apps: &[AppEntry],
    profiles: &[(usize, AppSecurityProfile)],
    loc: Locale,
) -> SecurityAuditReport {
    let app_by_id: HashMap<usize, &AppEntry> = apps.iter().map(|a| (a.id, a)).collect();
    let mut items = Vec::with_capacity(profiles.len());
    let mut cap_map: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let (mut notarized_count, mut unsigned_or_adhoc_count, mut not_notarized_count) = (0, 0, 0);
    let (mut system_extension_count, mut non_sandboxed_count, mut sensitive_apps_count) = (0, 0, 0);

    for (app_id, profile) in profiles {
        let Some(app) = app_by_id.get(app_id) else {
            continue;
        };

        let sensitive_entitlements = dedup_entitlements(&profile.sensitive_entitlements);
        let is_third_party = app.source != AppSource::System;
        let unsigned_or_adhoc = profile.authority.trim().is_empty()
            || profile.authority.to_lowercase().contains("ad-hoc")
            || (profile.team_id.trim().is_empty() && !profile.notarized_ok && is_third_party);
        let not_notarized = !profile.notarized_ok && is_third_party;
        let non_sandboxed = !profile.sandboxed && is_third_party;
        let no_hardened = !profile.hardened_runtime && is_third_party;
        let has_sensitive = !sensitive_entitlements.is_empty();

        let risk_level = if unsigned_or_adhoc || not_notarized {
            AuditRiskLevel::High
        } else if profile.has_system_extension || has_sensitive || no_hardened {
            AuditRiskLevel::Attention
        } else {
            AuditRiskLevel::Clean
        };

        let reason_flags = [
            (unsigned_or_adhoc, "未签名/临时签名", "Unsigned / Ad-hoc"),
            (not_notarized, "未通过公证", "Not Notarized"),
            (
                profile.has_system_extension,
                "含系统扩展",
                "System Extension",
            ),
            (no_hardened, "未启用加固运行", "No Hardened Runtime"),
            (non_sandboxed, "非沙盒", "Non-Sandboxed"),
            (has_sensitive, "含敏感权限", "Sensitive Permissions"),
        ];
        let risk_reasons = reason_flags
            .into_iter()
            .filter(|(flag, _, _)| *flag)
            .map(|(_, zh, en)| pick_for(loc, zh, en).to_string())
            .collect();

        notarized_count += usize::from(profile.notarized_ok);
        unsigned_or_adhoc_count += usize::from(unsigned_or_adhoc);
        not_notarized_count += usize::from(not_notarized);
        system_extension_count += usize::from(profile.has_system_extension);
        non_sandboxed_count += usize::from(non_sandboxed);
        sensitive_apps_count += usize::from(has_sensitive);

        for cap in &sensitive_entitlements {
            cap_map.entry(cap.clone()).or_default().push(app.id);
        }

        items.push(SecurityAuditItem {
            app_id: app.id,
            name: app.name.clone(),
            bundle_id: app.bundle_id.clone(),
            path: app.path.clone(),
            version: app.version.clone(),
            source: app.source,
            team_id: profile.team_id.clone(),
            authority: profile.authority.clone(),
            notarized_ok: profile.notarized_ok,
            notarized_status: profile.notarized_status.clone(),
            hardened_runtime: profile.hardened_runtime,
            sandboxed: profile.sandboxed,
            has_system_extension: profile.has_system_extension,
            unsigned_or_adhoc,
            sensitive_entitlements,
            risk_level,
            risk_reasons,
        });
    }

    items.sort_by(|a, b| {
        risk_rank(b.risk_level)
            .cmp(&risk_rank(a.risk_level))
            .then_with(|| {
                b.sensitive_entitlements
                    .len()
                    .cmp(&a.sensitive_entitlements.len())
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.app_id.cmp(&b.app_id))
    });

    let mut capability_buckets: Vec<CapabilityBucket> = cap_map
        .into_iter()
        .map(|(capability, mut app_ids)| {
            app_ids.sort_unstable();
            app_ids.dedup();
            CapabilityBucket {
                capability,
                app_count: app_ids.len(),
                app_ids,
            }
        })
        .collect();
    capability_buckets.sort_by(|a, b| {
        b.app_count
            .cmp(&a.app_count)
            .then_with(|| {
                a.capability
                    .to_lowercase()
                    .cmp(&b.capability.to_lowercase())
            })
            .then_with(|| a.capability.cmp(&b.capability))
    });

    SecurityAuditReport {
        audited_apps: items.len(),
        notarized_count,
        unsigned_or_adhoc_count,
        not_notarized_count,
        system_extension_count,
        non_sandboxed_count,
        sensitive_apps_count,
        items,
        capability_buckets,
        duplicates: detect_duplicate_apps(apps),
    }
}

pub fn filter_audit_items<'a>(
    report: &'a SecurityAuditReport,
    filter: SecurityAuditFilter,
    query: &str,
) -> Vec<&'a SecurityAuditItem> {
    let q = query.trim().to_lowercase();
    let dup_ids: HashSet<usize> = if filter == SecurityAuditFilter::Duplicates {
        report
            .duplicates
            .iter()
            .flat_map(|g| g.copies.iter().map(|c| c.app_id))
            .collect()
    } else {
        HashSet::new()
    };

    report
        .items
        .iter()
        .filter(|item| match filter {
            SecurityAuditFilter::All => true,
            SecurityAuditFilter::Risky => {
                matches!(
                    item.risk_level,
                    AuditRiskLevel::High | AuditRiskLevel::Attention
                )
            }
            SecurityAuditFilter::NotNotarized => {
                !item.notarized_ok && item.source != AppSource::System
            }
            SecurityAuditFilter::SystemExt => item.has_system_extension,
            SecurityAuditFilter::NonSandboxed => {
                !item.sandboxed && item.source != AppSource::System
            }
            SecurityAuditFilter::SensitivePerms => !item.sensitive_entitlements.is_empty(),
            SecurityAuditFilter::Duplicates => dup_ids.contains(&item.app_id),
        })
        .filter(|item| {
            q.is_empty()
                || item.name.to_lowercase().contains(&q)
                || item.bundle_id.to_lowercase().contains(&q)
                || item.authority.to_lowercase().contains(&q)
                || item.team_id.to_lowercase().contains(&q)
                || item
                    .sensitive_entitlements
                    .iter()
                    .any(|e| e.to_lowercase().contains(&q))
        })
        .collect()
}

pub fn run_security_audit(apps: &[AppEntry], include_system_apps: bool) -> SecurityAuditReport {
    let candidates: Vec<&AppEntry> = apps
        .iter()
        .filter(|app| !app.is_web_app() && (include_system_apps || app.source != AppSource::System))
        .collect();
    if candidates.is_empty() {
        return build_security_audit_report(apps, &[], current_locale());
    }

    let worker_count = candidates.len().min(MAX_AUDIT_WORKERS);
    let next_idx = AtomicUsize::new(0);
    let mut profiles = Vec::with_capacity(candidates.len());

    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..worker_count)
            .map(|_| {
                let (cands, idx_ref) = (&candidates, &next_idx);
                scope.spawn(move || {
                    let mut local = Vec::new();
                    while let Some(app) = cands.get(idx_ref.fetch_add(1, Ordering::Relaxed)) {
                        let p = inspect_app_security_profile(Path::new(&app.path), &app.bundle_id);
                        local.push((app.id, p));
                    }
                    local
                })
            })
            .collect();
        for handle in handles {
            if let Ok(chunk) = handle.join() {
                profiles.extend(chunk);
            }
        }
    });

    build_security_audit_report(apps, &profiles, current_locale())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Arch, ResidualFile};

    fn mk(id: usize, bid: &str, path: &str, src: AppSource, bytes: u64) -> AppEntry {
        let name = bid.rsplit('.').next().unwrap_or(bid);
        AppEntry {
            id,
            name: name.into(),
            icon_text: "A".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: bid.into(),
            version: "1.0.0".into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: src,
            arch: Arch::Arm64,
            signed_by: String::new(),
            path: path.into(),
            binary_size_bytes: bytes,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    fn pf(bid: &str) -> AppSecurityProfile {
        AppSecurityProfile {
            bundle_id: bid.into(),
            team_id: "TEAM123".into(),
            authority: "Developer ID Application: Example (TEAM123)".into(),
            notarized_status: "已公证".into(),
            notarized_ok: true,
            hardened_runtime: true,
            sandboxed: true,
            has_system_extension: false,
            sensitive_entitlements: Vec::new(),
        }
    }

    #[test]
    fn detect_duplicates_groups_and_reclaimable_bytes() {
        let mut a1 = mk(1, "com.ex.Alpha", "/u/Alpha.app", AppSource::Manual, 200);
        a1.residuals.push(ResidualFile {
            id: 1,
            category: "Caches".into(),
            path: "/tmp/c".into(),
            size_bytes: 50,
            is_cache: true,
            selected: true,
            shared_with: Vec::new(),
        });
        let apps = vec![
            a1,
            mk(2, "com.ex.alpha", "/A/Alpha.app", AppSource::Homebrew, 500),
            mk(3, "com.ex.alpha", "/A/Alpha.app/", AppSource::Homebrew, 500),
            mk(4, "com.ex.beta", "/A/Beta.app", AppSource::Manual, 1000),
            mk(5, "com.ex.beta", "/u/Beta.app", AppSource::Manual, 800),
            mk(6, "", "/A/N1.app", AppSource::Manual, 100),
            mk(7, "  ", "/A/N2.app", AppSource::Manual, 100),
            mk(8, "com.ex.solo", "/A/Solo.app", AppSource::AppStore, 999),
        ];
        let g = detect_duplicate_apps(&apps);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].bundle_id, "com.ex.beta");
        assert_eq!(g[0].reclaimable_bytes, 800);
        assert_eq!(g[0].copies[0].path, "/A/Beta.app");
        assert_eq!(g[1].bundle_id, "com.ex.alpha");
        assert_eq!(g[1].reclaimable_bytes, 200);
        assert_eq!((g[1].copies.len(), g[1].copies[1].total_bytes), (2, 200));
    }

    #[test]
    fn build_report_risks_counts_buckets_and_sorting() {
        use AppSource as S;
        let apps = vec![
            mk(1, "com.a.Clean", "/A/Clean.app", S::AppStore, 100),
            mk(2, "com.a.Un", "/A/Un.app", S::Manual, 200),
            mk(3, "com.a.NN", "/A/NN.app", S::Homebrew, 300),
            mk(4, "com.a.SE", "/A/SE.app", S::Manual, 400),
            mk(5, "com.a.Pm", "/A/Pm.app", S::Manual, 500),
            mk(6, "com.apple.Finder", "/S/Finder.app", S::System, 600),
        ];
        let mut p2 = pf("com.a.Un");
        (p2.authority, p2.team_id) = ("ad-hoc".into(), String::new());
        (p2.notarized_ok, p2.sandboxed) = (false, false);
        let mut p3 = pf("com.a.NN");
        (p3.notarized_ok, p3.sandboxed) = (false, false);
        p3.sensitive_entitlements = vec!["Camera".into(), "Microphone".into()];
        let mut p4 = pf("com.a.SE");
        (p4.has_system_extension, p4.sandboxed) = (true, false);
        p4.sensitive_entitlements = vec!["Camera".into()];
        let mut p5 = pf("com.a.Pm");
        p5.hardened_runtime = false;
        p5.sensitive_entitlements = vec!["Accessibility".into(), "Camera".into()];
        let mut p6 = pf("com.apple.Finder");
        p6.team_id.clear();
        (p6.notarized_ok, p6.hardened_runtime, p6.sandboxed) = (false, false, false);

        let ps = [
            (1, pf("com.a.Clean")),
            (2, p2),
            (3, p3),
            (4, p4),
            (5, p5),
            (6, p6),
        ];
        let r = build_security_audit_report(&apps, &ps, Locale::En);
        let (a, b, c) = (r.audited_apps, r.notarized_count, r.unsigned_or_adhoc_count);
        assert_eq!((a, b, c), (6, 3, 1));
        assert_eq!((r.not_notarized_count, r.system_extension_count), (2, 1));
        assert_eq!((r.non_sandboxed_count, r.sensitive_apps_count), (3, 3));
        let order: Vec<_> = r.items.iter().map(|i| (i.app_id, i.risk_level)).collect();
        use AuditRiskLevel::{Attention as At, Clean as Cl, High as Hi};
        assert_eq!(
            order,
            vec![(3, Hi), (2, Hi), (5, At), (4, At), (1, Cl), (6, Cl)]
        );
        assert!(r.items[1].unsigned_or_adhoc);
        assert_eq!(r.count_at_or_above(Hi), 2);
        assert_eq!(r.count_at_or_above(At), 4);
        assert_eq!(r.count_at_or_above(Cl), r.audited_apps);
        assert_eq!(r.capability_buckets[0].capability, "Camera");
        assert_eq!(r.capability_buckets[0].app_ids, vec![3, 4, 5]);
        assert_eq!(r.capability_buckets[1].capability, "Accessibility");
    }

    #[test]
    fn risk_threshold_checks_the_entire_report_even_if_unsorted() {
        use AuditRiskLevel::{Attention, High};

        let mut report = SecurityAuditReport::default();
        assert_eq!(report.count_at_or_above(Attention), 0);
        let apps = [mk(1, "org.clean", "/A/Clean.app", AppSource::Manual, 100)];
        let clean = build_security_audit_report(&apps, &[(1, pf("org.clean"))], Locale::En);
        report.items = vec![clean.items[0].clone(); 22];
        report.audited_apps = report.items.len();
        assert_eq!(report.count_at_or_above(Attention), 0);
        report.items[20].risk_level = Attention;
        assert_eq!(report.count_at_or_above(Attention), 1);
        assert_eq!(report.count_at_or_above(High), 0);
        report.items[21].risk_level = High;
        assert_eq!(report.count_at_or_above(Attention), 2);
        assert_eq!(report.count_at_or_above(High), 1);
    }

    #[test]
    fn filter_audit_items_all_predicates_and_queries() {
        let apps = vec![
            mk(1, "com.dup.Tool", "/A/Dup.app", AppSource::Manual, 100),
            mk(2, "com.dup.Tool", "/u/Dup.app", AppSource::Manual, 100),
            mk(3, "com.net.Guard", "/A/Net.app", AppSource::Homebrew, 200),
        ];
        let mut p1 = pf("com.dup.Tool");
        (p1.notarized_ok, p1.sandboxed) = (false, false);
        let mut p3 = pf("com.net.Guard");
        (p3.has_system_extension, p3.team_id) = (true, "GUARD999".into());
        p3.sensitive_entitlements = vec!["Screen Recording".into()];

        let ps = [(1, p1), (2, pf("com.dup.Tool")), (3, p3)];
        let r = build_security_audit_report(&apps, &ps, Locale::ZhHans);
        let f = |flt, q| filter_audit_items(&r, flt, q).len();
        use SecurityAuditFilter as F;
        assert_eq!(f(F::All, ""), 3);
        assert_eq!(f(F::Risky, ""), 2);
        assert_eq!(f(F::NotNotarized, ""), 1);
        assert_eq!(f(F::SystemExt, ""), 1);
        assert_eq!(f(F::NonSandboxed, ""), 1);
        assert_eq!(f(F::SensitivePerms, ""), 1);
        assert_eq!(f(F::Duplicates, ""), 2);
        assert_eq!(f(F::All, "guard999"), 1);
        assert_eq!(f(F::All, "screen recording"), 1);
        assert_eq!(f(F::All, "COM.DUP.TOOL"), 2);
        assert_eq!(f(F::All, "missing"), 0);
    }

    #[test]
    fn bilingual_labels_empty_inputs_and_edge_cases() {
        assert_eq!(AuditRiskLevel::Clean.label_for(Locale::ZhHans), "正常");
        assert_eq!(AuditRiskLevel::Attention.label_for(Locale::En), "Attention");
        assert_eq!(AuditRiskLevel::High.label_for(Locale::ZhHans), "高风险");

        let empty = build_security_audit_report(&[], &[], Locale::En);
        assert_eq!(empty.audited_apps, 0);
        assert!(filter_audit_items(&empty, SecurityAuditFilter::All, "").is_empty());

        let apps = vec![
            mk(10, "com.e.Auth", "/A/EA.app", AppSource::Manual, 100),
            mk(11, "com.e.Team", "/A/NT.app", AppSource::Manual, 100),
        ];
        let mut p10 = pf("com.e.Auth");
        p10.authority.clear();
        p10.sensitive_entitlements = vec!["Camera".into(), " camera ".into(), "".into()];
        let mut p11 = pf("com.e.Team");
        p11.team_id.clear();
        p11.notarized_ok = false;

        let ps = [(10, p10), (11, p11), (999, pf("missing"))];
        let r = build_security_audit_report(&apps, &ps, Locale::ZhHans);
        assert_eq!((r.audited_apps, r.unsigned_or_adhoc_count), (2, 2));
        assert_eq!(r.capability_buckets[0].app_count, 1);
        assert!(r.items.iter().all(|i| i.risk_level == AuditRiskLevel::High));
    }

    #[test]
    fn run_security_audit_skips_web_and_optional_system_apps() {
        use AppSource as S;
        let mut web = mk(1, "com.apple.safari.webapp.yt", "/u/YT.app", S::Manual, 10);
        web.web_app_url = Some("https://youtube.com".into());
        let sys = mk(2, "com.apple.finder", "/S/Finder.app", S::System, 10);
        let r = run_security_audit(&[web, sys], false);
        assert_eq!((r.audited_apps, r.items.len()), (0, 0));
    }

    #[test]
    fn detect_duplicate_apps_uses_binary_size_without_double_counting_shared_residuals() {
        let shared = crate::models::ResidualFile {
            id: 1,
            category: "Application Support".into(),
            path: "~/Library/Application Support/Foo".into(),
            size_bytes: 5_000,
            is_cache: false,
            selected: false,
            shared_with: Vec::new(),
        };
        let mut a = mk(
            1,
            "com.example.foo",
            "/Applications/Foo.app",
            AppSource::Manual,
            500,
        );
        let mut b = mk(
            2,
            "com.example.foo",
            "/Users/u/Applications/Foo.app",
            AppSource::Manual,
            400,
        );
        a.residuals.push(shared.clone());
        b.residuals.push(shared);
        let dupes = detect_duplicate_apps(&[a, b]);
        assert_eq!(dupes.len(), 1);
        assert_eq!(dupes[0].reclaimable_bytes, 400);
    }
}
