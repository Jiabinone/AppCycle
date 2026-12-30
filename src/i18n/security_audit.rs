use appcycle_core::models::format_size;
use appcycle_core::security_audit::{SecurityAuditItem, SecurityAuditReport};

use crate::i18n::{Locale, pick_for};

pub fn card_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "全机安全与隐私审计台",
        "Security & Privacy Audit Console",
    )
}

pub fn card_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "并发检查已安装应用的签名身份、Apple 公证状态、App 沙盒、系统扩展、敏感隐私权限以及重复 .app 副本。",
        "Inspects installed apps concurrently for code signing, Apple notarization, App Sandbox, System Extensions, sensitive privacy entitlements, and duplicate .app copies.",
    )
}

pub fn toggle_include_system(loc: Locale) -> &'static str {
    pick_for(loc, "包含系统应用", "Include System Apps")
}

pub fn btn_run_audit(loc: Locale, scanned_once: bool, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "审计中…", "Auditing…")
    } else if scanned_once {
        pick_for(loc, "重新审计", "Re-audit")
    } else {
        pick_for(loc, "开始全机审计", "Run Full Audit")
    }
}

pub fn btn_start_cta(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "开始全机安全与隐私审计",
        "Start Security & Privacy Audit",
    )
}

pub fn metric_audited_label(loc: Locale) -> &'static str {
    pick_for(loc, "已审计应用 / 已公证", "Audited / Notarized")
}

pub fn metric_audited_sub(loc: Locale, notarized: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已通过公证 {notarized} 款"),
        Locale::En => format!("{notarized} notarized"),
    }
}

pub fn metric_flagged_label(loc: Locale) -> &'static str {
    pick_for(loc, "未签名 / 未公证", "Unsigned / Unnotarized")
}

pub fn metric_flagged_sub(loc: Locale, unsigned: usize, not_notarized: usize) -> String {
    match loc {
        Locale::ZhHans => format!("未签名 {unsigned} · 未公证 {not_notarized}"),
        Locale::En => format!("{unsigned} unsigned · {not_notarized} unnotarized"),
    }
}

pub fn metric_ext_perm_label(loc: Locale) -> &'static str {
    pick_for(loc, "系统扩展 / 敏感权限", "SysExt / Sensitive Perms")
}

pub fn metric_ext_perm_sub(loc: Locale, sys_ext: usize, sensitive: usize) -> String {
    match loc {
        Locale::ZhHans => format!("系统扩展 {sys_ext} · 敏感权限 {sensitive}"),
        Locale::En => format!("{sys_ext} sys ext · {sensitive} sensitive"),
    }
}

pub fn metric_duplicates_label(loc: Locale) -> &'static str {
    pick_for(loc, "重复应用副本", "Duplicate Copies")
}

pub fn metric_duplicates_sub(loc: Locale, groups: usize, reclaimable: &str) -> String {
    if groups == 0 {
        pick_for(loc, "未发现重复安装", "No duplicate installs").into()
    } else {
        match loc {
            Locale::ZhHans => format!("{groups} 组 · 预计可释放 {reclaimable}"),
            Locale::En => format!("{groups} groups · ~{reclaimable} reclaimable"),
        }
    }
}

pub fn metric_pending(loc: Locale) -> &'static str {
    pick_for(loc, "尚未运行审计", "Not audited yet")
}

pub fn capability_title(loc: Locale) -> &'static str {
    pick_for(loc, "敏感权限分布", "Sensitive Capability Overview")
}

pub fn empty_cta_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "按需扫描全机应用安全画像",
        "On-Demand Mac Security & Privacy Audit",
    )
}

pub fn empty_cta_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "后台并发调用 macOS 原生签名与公证检测（codesign / spctl），只读分析不修改任何应用；重复副本列表现已可直接查看。",
        "Runs macOS signature and notarization checks (codesign / spctl) concurrently in the background without modifying apps. Duplicate copies are already available in the Duplicates tab.",
    )
}

pub fn loading_title(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在并发检测应用签名、公证与隐私权限…",
        "Auditing app signatures, notarization, and entitlements…",
    )
}

pub fn loading_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "大型应用签名校验耗时稍长，结果就绪后将自动展示。",
        "Verifying large app bundles may take a few seconds. Results will appear automatically.",
    )
}

pub fn no_matching_items(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前筛选条件下没有符合的应用。",
        "No applications match the current filter.",
    )
}

pub fn no_duplicates(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "未发现重复的 .app 安装副本，应用目录保持整洁。",
        "No duplicate .app installations detected.",
    )
}

pub fn dup_copies_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 份副本"),
        Locale::En => format!("{count} copies"),
    }
}

pub fn dup_reclaimable(loc: Locale, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("预计可释放 {size}"),
        Locale::En => format!("~{size} reclaimable"),
    }
}

pub fn btn_finder(loc: Locale) -> &'static str {
    pick_for(loc, "访达", "Finder")
}

pub fn btn_inspect_app(loc: Locale) -> &'static str {
    pick_for(loc, "定位应用", "Inspect App")
}

pub fn btn_inspect_tcc(loc: Locale) -> &'static str {
    pick_for(loc, "查看详情 & 权限", "Inspect & TCC")
}

pub fn meta_authority_unknown(loc: Locale) -> &'static str {
    pick_for(loc, "未知签名者", "Unknown Signer")
}

pub fn meta_notarized(loc: Locale, ok: bool) -> &'static str {
    if ok {
        pick_for(loc, "已公证", "Notarized")
    } else {
        pick_for(loc, "未公证", "Not Notarized")
    }
}

pub fn meta_sandbox(loc: Locale, sandboxed: bool) -> &'static str {
    if sandboxed {
        pick_for(loc, "沙盒", "Sandboxed")
    } else {
        pick_for(loc, "非沙盒", "Non-Sandboxed")
    }
}

pub fn meta_hardened(loc: Locale, hardened: bool) -> &'static str {
    if hardened {
        pick_for(loc, "加固运行", "Hardened Runtime")
    } else {
        pick_for(loc, "未加固", "No Hardened Runtime")
    }
}

pub fn meta_sysext(loc: Locale) -> &'static str {
    pick_for(loc, "含系统扩展", "System Extension")
}

pub fn item_meta_line(loc: Locale, item: &SecurityAuditItem) -> String {
    let signer = if item.authority.trim().is_empty() {
        meta_authority_unknown(loc).into()
    } else if item.team_id.trim().is_empty() || item.authority.contains(item.team_id.trim()) {
        item.authority.clone()
    } else {
        format!("{} ({})", item.authority, item.team_id)
    };
    let mut parts = vec![
        signer,
        meta_notarized(loc, item.notarized_ok).into(),
        meta_sandbox(loc, item.sandboxed).into(),
        meta_hardened(loc, item.hardened_runtime).into(),
    ];
    if item.has_system_extension {
        parts.push(meta_sysext(loc).into());
    }
    parts.join(" · ")
}

#[derive(Clone, Copy)]
pub enum MetricTone {
    Muted,
    Text,
    Accent,
    Success,
    Warning,
    Danger,
}

pub fn summary_metric_rows(
    loc: Locale,
    report: Option<&SecurityAuditReport>,
    dup_count: usize,
    dup_reclaimable_bytes: u64,
) -> [(&'static str, String, String, MetricTone); 4] {
    let pend = metric_pending(loc);
    let mut rows = [
        (
            metric_audited_label(loc),
            "—".into(),
            pend.into(),
            MetricTone::Muted,
        ),
        (
            metric_flagged_label(loc),
            "—".into(),
            pend.into(),
            MetricTone::Muted,
        ),
        (
            metric_ext_perm_label(loc),
            "—".into(),
            pend.into(),
            MetricTone::Muted,
        ),
        (
            metric_duplicates_label(loc),
            dup_count.to_string(),
            metric_duplicates_sub(loc, dup_count, &format_size(dup_reclaimable_bytes)),
            if dup_count == 0 {
                MetricTone::Success
            } else {
                MetricTone::Warning
            },
        ),
    ];
    if let Some(r) = report {
        let t2 = if r.unsigned_or_adhoc_count > 0 {
            MetricTone::Danger
        } else if r.not_notarized_count > 0 {
            MetricTone::Warning
        } else {
            MetricTone::Success
        };
        let has_ext_or_perm = r.system_extension_count > 0 || r.sensitive_apps_count > 0;
        rows[0] = (
            metric_audited_label(loc),
            r.audited_apps.to_string(),
            metric_audited_sub(loc, r.notarized_count),
            MetricTone::Text,
        );
        rows[1] = (
            metric_flagged_label(loc),
            format!("{} / {}", r.unsigned_or_adhoc_count, r.not_notarized_count),
            metric_flagged_sub(loc, r.unsigned_or_adhoc_count, r.not_notarized_count),
            t2,
        );
        rows[2] = (
            metric_ext_perm_label(loc),
            format!("{} / {}", r.system_extension_count, r.sensitive_apps_count),
            metric_ext_perm_sub(loc, r.system_extension_count, r.sensitive_apps_count),
            if has_ext_or_perm {
                MetricTone::Accent
            } else {
                MetricTone::Text
            },
        );
    }
    rows
}

pub fn audit_done_toast(loc: Locale, audited: usize, flagged: usize, duplicates: usize) -> String {
    match loc {
        Locale::ZhHans => {
            format!(
                "全机安全审计完成：共 {audited} 款应用，风险提示 {flagged} 项，重复组 {duplicates} 组"
            )
        }
        Locale::En => {
            format!(
                "Security audit complete: {audited} apps audited, {flagged} flagged, {duplicates} duplicate groups"
            )
        }
    }
}
