//! 全机健康体检与量化评分引擎（与 GPUI 完全解耦）。

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::apfs_snapshots::list_local_apfs_snapshots;
use crate::fs_utils::{now_timestamp_label, root_volume_space};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::format_size;
use crate::plist_safe::sanitize_terminal_text;
use crate::proc_ffi::MemoryPressure;
use crate::runtime::sample_runtime_once;
use crate::scan_local_full;
use crate::security_audit::detect_duplicate_apps;
use crate::settings::AppSettings;

const GIB: u64 = 1024 * 1024 * 1024;
const DISK_CRITICAL_BYTES: u64 = 15 * GIB;
const DISK_WARNING_BYTES: u64 = 35 * GIB;
const CACHE_HIGH_BYTES: u64 = 10 * GIB;
const CACHE_MODERATE_BYTES: u64 = 3 * GIB;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoctorSeverity {
    Critical,
    Warning,
    Info,
}

impl DoctorSeverity {
    const fn rank(self) -> u8 {
        match self {
            Self::Critical => 3,
            Self::Warning => 2,
            Self::Info => 1,
        }
    }

    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::Critical => pick_for(loc, "严重", "Critical"),
            Self::Warning => pick_for(loc, "警告", "Warning"),
            Self::Info => pick_for(loc, "提示", "Info"),
        }
    }

    pub fn label(self) -> &'static str {
        self.label_for(current_locale())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoctorGrade {
    Excellent,
    Good,
    Fair,
    Attention,
}

impl DoctorGrade {
    pub const fn from_score(score: u8) -> Self {
        if score >= 90 {
            Self::Excellent
        } else if score >= 75 {
            Self::Good
        } else if score >= 55 {
            Self::Fair
        } else {
            Self::Attention
        }
    }

    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::Excellent => pick_for(loc, "优秀", "Excellent"),
            Self::Good => pick_for(loc, "良好", "Good"),
            Self::Fair => pick_for(loc, "一般", "Fair"),
            Self::Attention => pick_for(loc, "需关注", "Attention"),
        }
    }

    pub fn label(self) -> &'static str {
        self.label_for(current_locale())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoctorCategory {
    Storage,
    Security,
    Runtime,
    Startup,
    System,
}

impl DoctorCategory {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::Storage => pick_for(loc, "存储空间", "Storage"),
            Self::Security => pick_for(loc, "安全与副本", "Security"),
            Self::Runtime => pick_for(loc, "运行态", "Runtime"),
            Self::Startup => pick_for(loc, "启动项", "Startup"),
            Self::System => pick_for(loc, "系统权限", "System"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorFinding {
    pub id: String,
    pub category: DoctorCategory,
    pub severity: DoctorSeverity,
    pub deduction: u8,
    pub title: String,
    pub detail: String,
    pub suggested_command: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DoctorMetrics {
    pub volume_available_bytes: u64,
    pub volume_total_bytes: u64,
    pub volume_free_ratio: f32,
    pub apfs_snapshot_count: usize,
    pub cleanable_bytes: u64,
    pub app_count: usize,
    pub duplicate_app_groups: usize,
    pub orphan_process_count: usize,
    pub memory_pressure: MemoryPressure,
    pub broken_startup_count: usize,
    pub fda_granted: bool,
}

impl DoctorMetrics {
    /// 总量为零代表采集失败。真实满盘仍有总量，可用空间为零。
    pub fn volume_text(&self, loc: Locale, show_total: bool) -> String {
        if self.volume_total_bytes == 0 {
            return pick_for(loc, "未知", "Unavailable").into();
        }
        let available = format_size(self.volume_available_bytes);
        let pct = self.volume_free_ratio * 100.0;
        if show_total {
            let total = format_size(self.volume_total_bytes);
            format!("{available} / {total} ({pct:.1}%)")
        } else {
            format!("{available} ({pct:.1}%)")
        }
    }

    pub fn no_findings_summary(&self, loc: Locale) -> &'static str {
        if self.volume_total_bytes == 0 {
            pick_for(
                loc,
                "已检查的项目未发现异常，磁盘容量未知。",
                "No issues in completed checks. Disk capacity was unavailable.",
            )
        } else {
            pick_for(loc, "未发现异常项。", "No issues detected.")
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DoctorInput {
    pub volume_available_bytes: u64,
    pub volume_total_bytes: u64,
    pub apfs_snapshot_count: usize,
    pub cleanable_bytes: u64,
    pub app_count: usize,
    pub duplicate_app_groups: usize,
    pub orphan_process_count: usize,
    pub memory_pressure: MemoryPressure,
    pub broken_startup_count: usize,
    pub fda_granted: bool,
    pub generated_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub score: u8,
    pub grade: DoctorGrade,
    pub generated_at: String,
    pub metrics: DoctorMetrics,
    pub findings: Vec<DoctorFinding>,
}

const SNAPSHOTS_UNAVAILABLE: &str = "apfs_snapshots_unavailable";

impl DoctorReport {
    /// 分数沿用原有扣分规则，缺少存储指标时避免把部分结果标为整机评级。
    pub fn has_partial_results(&self) -> bool {
        self.metrics.volume_total_bytes == 0 || self.snapshot_count().is_none()
    }

    pub fn score_label(&self, loc: Locale) -> &'static str {
        if self.has_partial_results() {
            pick_for(loc, "部分结果", "Partial results")
        } else {
            self.grade.label_for(loc)
        }
    }

    /// 沿用原有数字字段，新增提示标识区分读取失败和确实为空。
    pub fn snapshot_count(&self) -> Option<usize> {
        let missing = self.findings.iter().any(|f| f.id == SNAPSHOTS_UNAVAILABLE);
        (!missing).then_some(self.metrics.apfs_snapshot_count)
    }

    pub fn snapshot_count_text(&self, loc: Locale) -> String {
        self.snapshot_count()
            .map(|n| n.to_string())
            .unwrap_or_else(|| pick_for(loc, "未知", "Unavailable").into())
    }
}

pub fn memory_pressure_label_for(pressure: MemoryPressure, loc: Locale) -> &'static str {
    match pressure {
        MemoryPressure::Normal => pick_for(loc, "正常", "Normal"),
        MemoryPressure::Warning => pick_for(loc, "偏高", "Elevated"),
        MemoryPressure::Critical => pick_for(loc, "临界", "Critical"),
    }
}

fn compute_free_ratio(available_bytes: u64, total_bytes: u64) -> f32 {
    if total_bytes == 0 {
        return 0.0;
    }
    (available_bytes as f64 / total_bytes as f64).clamp(0.0, 1.0) as f32
}

#[derive(Clone, Copy)]
#[repr(usize)]
enum Rule {
    DiskCrit,
    DiskWarn,
    SnapMany,
    SnapMod,
    CacheHigh,
    CacheMod,
    Dupes,
    MemCrit,
    MemWarn,
    Orphans,
    Startup,
    Fda,
}

fn push_rule(
    out: &mut Vec<DoctorFinding>,
    loc: Locale,
    rule: Rule,
    ded_override: Option<u8>,
    detail: String,
) {
    use DoctorCategory::{
        Runtime as R, Security as Sec, Startup as St, Storage as Sto, System as Sys,
    };
    use DoctorSeverity::{Critical as C, Info as I, Warning as W};
    const METAS: [(&str, DoctorCategory, DoctorSeverity, u8, Option<&str>); 12] = [
        ("disk_low_free", Sto, C, 25, Some("appcycle large-files")),
        ("disk_tight_free", Sto, W, 12, Some("appcycle large-files")),
        (
            "apfs_snapshots_many",
            Sto,
            W,
            10,
            Some("appcycle snapshots"),
        ),
        (
            "apfs_snapshots_moderate",
            Sto,
            I,
            3,
            Some("appcycle snapshots"),
        ),
        ("cleanable_caches_high", Sto, W, 10, Some("appcycle purge")),
        (
            "cleanable_caches_moderate",
            Sto,
            I,
            4,
            Some("appcycle purge"),
        ),
        (
            "duplicate_apps",
            Sec,
            W,
            4,
            Some("appcycle audit --duplicates-only"),
        ),
        ("memory_pressure_critical", R, C, 20, Some("appcycle ps")),
        ("memory_pressure_warning", R, W, 10, Some("appcycle ps")),
        ("orphans_running", R, W, 8, Some("appcycle ps --orphans")),
        ("broken_startup_items", St, I, 0, None),
        ("fda_missing", Sys, I, 5, None),
    ];
    const TITLES: [(&str, &str); 12] = [
        ("系统卷可用空间严重不足", "Critically low disk free space"),
        ("系统卷可用空间偏紧", "Disk free space is getting low"),
        (
            "APFS 本地快照堆积较多",
            "Many local APFS snapshots accumulated",
        ),
        (
            "存在多个 APFS 本地快照",
            "Multiple local APFS snapshots present",
        ),
        (
            "可清理缓存与开发垃圾体积较大",
            "Large cleanable caches and build artifacts",
        ),
        (
            "存在一定量可清理缓存与开发垃圾",
            "Moderate cleanable caches and build artifacts",
        ),
        (
            "存在重复安装的应用副本",
            "Duplicate app installations detected",
        ),
        ("统一内存压力处于临界状态", "Memory pressure is critical"),
        ("统一内存压力偏高", "Memory pressure is elevated"),
        (
            "检测到孤儿残余或后台暗桩进程",
            "Orphan or lingering background processes detected",
        ),
        (
            "存在失效的 LaunchAgent 启动项",
            "Broken LaunchAgent startup items detected",
        ),
        (
            "尚未授予完全磁盘访问权限 (FDA)",
            "Full Disk Access (FDA) is not granted",
        ),
    ];
    let idx = rule as usize;
    let (id, cat, sev, ded, cmd) = METAS[idx];
    let (zh, en) = TITLES[idx];
    out.push(DoctorFinding {
        id: id.into(),
        category: cat,
        severity: sev,
        deduction: ded_override.unwrap_or(ded),
        title: pick_for(loc, zh, en).into(),
        detail,
        suggested_command: cmd.map(str::to_string),
    });
}

fn collect_storage_findings(
    input: &DoctorInput,
    free_ratio: f32,
    loc: Locale,
    out: &mut Vec<DoctorFinding>,
) {
    if input.volume_total_bytes > 0 {
        let (av, tot, pct) = (
            format_size(input.volume_available_bytes),
            format_size(input.volume_total_bytes),
            format!("{:.1}%", free_ratio * 100.0),
        );
        if free_ratio < 0.10 || input.volume_available_bytes < DISK_CRITICAL_BYTES {
            let d = match loc {
                Locale::ZhHans => format!("仅剩 {av} / {tot}（{pct}），低于 10% 或 15 GB 警戒线。"),
                Locale::En => format!("Only {av} / {tot} ({pct} free) left, below 10% or 15 GB."),
            };
            push_rule(out, loc, Rule::DiskCrit, None, d);
        } else if free_ratio < 0.20 || input.volume_available_bytes < DISK_WARNING_BYTES {
            let d = match loc {
                Locale::ZhHans => {
                    format!("剩余 {av} / {tot}（{pct}），低于 20% 或 35 GB 建议余量。")
                }
                Locale::En => format!("{av} / {tot} ({pct} free) left, below 20% or 35 GB."),
            };
            push_rule(out, loc, Rule::DiskWarn, None, d);
        }
    }

    let snaps = input.apfs_snapshot_count;
    if snaps >= 8 {
        let d = match loc {
            Locale::ZhHans => format!("根卷存在 {snaps} 个本地快照，可能占用大量可清除空间。"),
            Locale::En => format!("{snaps} local APFS snapshots on /, holding purgeable space."),
        };
        push_rule(out, loc, Rule::SnapMany, None, d);
    } else if (3..=7).contains(&snaps) {
        let d = match loc {
            Locale::ZhHans => format!("根卷当前保留 {snaps} 个本地 APFS 快照，可按需检视。"),
            Locale::En => format!("{snaps} local APFS snapshots on /; review as needed."),
        };
        push_rule(out, loc, Rule::SnapMod, None, d);
    }

    let sz = format_size(input.cleanable_bytes);
    if input.cleanable_bytes >= CACHE_HIGH_BYTES {
        let d = match loc {
            Locale::ZhHans => format!("扫描到 {sz} 可安全回收缓存与构建产物（≥ 10 GB）。"),
            Locale::En => format!("Detected {sz} of reclaimable caches and artifacts (≥ 10 GB)."),
        };
        push_rule(out, loc, Rule::CacheHigh, None, d);
    } else if input.cleanable_bytes >= CACHE_MODERATE_BYTES {
        let d = match loc {
            Locale::ZhHans => format!("扫描到 {sz} 可回收缓存与构建产物（≥ 3 GB）。"),
            Locale::En => format!("Detected {sz} of reclaimable caches and artifacts (≥ 3 GB)."),
        };
        push_rule(out, loc, Rule::CacheMod, None, d);
    }
}

fn collect_system_findings(input: &DoctorInput, loc: Locale, out: &mut Vec<DoctorFinding>) {
    if input.duplicate_app_groups > 0 {
        let g = input.duplicate_app_groups;
        let d = match loc {
            Locale::ZhHans => {
                format!("检测到 {g} 组相同 Bundle ID 的重复应用副本，浪费空间且易冲突。")
            }
            Locale::En => format!(
                "Found {g} duplicate app {} sharing identical bundle IDs.",
                if g == 1 { "group" } else { "groups" }
            ),
        };
        push_rule(out, loc, Rule::Dupes, Some((g.min(3) * 4) as u8), d);
    }

    match input.memory_pressure {
        MemoryPressure::Critical => push_rule(
            out,
            loc,
            Rule::MemCrit,
            None,
            pick_for(
                loc,
                "物理内存与 Swap 承压严重，建议排查高占用应用或冻结闲置进程。",
                "Memory and swap are under heavy pressure; inspect top app families.",
            )
            .into(),
        ),
        MemoryPressure::Warning => push_rule(
            out,
            loc,
            Rule::MemWarn,
            None,
            pick_for(
                loc,
                "当前内存占用偏高，建议查看各应用家族真实内存排行。",
                "Memory utilization is elevated; review active app families.",
            )
            .into(),
        ),
        MemoryPressure::Normal => {}
    }

    if input.orphan_process_count > 0 {
        let n = input.orphan_process_count;
        let d = match loc {
            Locale::ZhHans => format!("发现 {n} 个脱离主窗口或疑似已卸载应用的后台残留进程。"),
            Locale::En => format!(
                "Found {n} leftover or background {} still running.",
                if n == 1 { "process" } else { "processes" }
            ),
        };
        push_rule(out, loc, Rule::Orphans, None, d);
    }

    if input.broken_startup_count > 0 {
        let n = input.broken_startup_count;
        let d = match loc {
            Locale::ZhHans => format!("发现 {n} 项指向已缺失可执行文件的自启动配置。"),
            Locale::En => format!(
                "Found {n} startup {} pointing to missing binaries.",
                if n == 1 { "item" } else { "items" }
            ),
        };
        push_rule(out, loc, Rule::Startup, None, d);
    }

    if !input.fda_granted {
        push_rule(
            out,
            loc,
            Rule::Fda,
            None,
            pick_for(
                loc,
                "请在“系统设置 > 隐私与安全性 > 完全磁盘访问权限”中授权以解锁完整扫描。",
                "Grant Full Disk Access in System Settings > Privacy & Security for full scanning.",
            )
            .into(),
        );
    }
}

/// 纯确定性体检评分与诊断规则引擎。
pub fn evaluate_doctor_report(input: &DoctorInput, loc: Locale) -> DoctorReport {
    let free_ratio = compute_free_ratio(input.volume_available_bytes, input.volume_total_bytes);
    let mut findings = Vec::new();
    collect_storage_findings(input, free_ratio, loc, &mut findings);
    collect_system_findings(input, loc, &mut findings);
    findings.sort_by(|a, b| {
        b.severity
            .rank()
            .cmp(&a.severity.rank())
            .then_with(|| b.deduction.cmp(&a.deduction))
    });

    let total_deduction: u16 = findings.iter().map(|f| u16::from(f.deduction)).sum();
    let score = 100u8.saturating_sub(total_deduction.min(100) as u8);

    DoctorReport {
        score,
        grade: DoctorGrade::from_score(score),
        generated_at: input.generated_at.clone(),
        metrics: DoctorMetrics {
            volume_available_bytes: input.volume_available_bytes,
            volume_total_bytes: input.volume_total_bytes,
            volume_free_ratio: free_ratio,
            apfs_snapshot_count: input.apfs_snapshot_count,
            cleanable_bytes: input.cleanable_bytes,
            app_count: input.app_count,
            duplicate_app_groups: input.duplicate_app_groups,
            orphan_process_count: input.orphan_process_count,
            memory_pressure: input.memory_pressure,
            broken_startup_count: input.broken_startup_count,
            fda_granted: input.fda_granted,
        },
        findings,
    }
}

fn evaluate_collected(
    mut input: DoctorInput,
    snapshots: Option<usize>,
    loc: Locale,
) -> DoctorReport {
    input.apfs_snapshot_count = snapshots.unwrap_or_default();
    let mut report = evaluate_doctor_report(&input, loc);
    if snapshots.is_none() {
        report.findings.push(DoctorFinding {
            id: SNAPSHOTS_UNAVAILABLE.into(),
            category: DoctorCategory::Storage,
            severity: DoctorSeverity::Info,
            deduction: 0,
            title: pick_for(loc, "未能读取 APFS 快照", "APFS snapshots unavailable").into(),
            detail: pick_for(
                loc,
                "本次评分未计入快照数量，可稍后重新体检。",
                "The snapshot count was excluded from this score. Try again later.",
            )
            .into(),
            suggested_command: Some("appcycle snapshots".into()),
        });
    }
    report
}

/// 采集本机真实指标并生成健康体检报告（耗时或权限受限场景自动优雅降级）。
pub fn run_system_doctor(settings: &AppSettings) -> DoctorReport {
    let snap = scan_local_full(settings);
    let apfs = list_local_apfs_snapshots();
    let (volume_available_bytes, volume_total_bytes) = match root_volume_space() {
        Some(v) => (v.available_bytes, v.total_bytes),
        None if apfs.volume_total_bytes > 0 => {
            (apfs.volume_available_bytes, apfs.volume_total_bytes)
        }
        None => (0, 0),
    };
    let snapshots = (apfs.available && apfs.error.is_none()).then_some(apfs.snapshots.len());
    let cleanable_bytes: u64 = snap.cleanup_items.iter().map(|c| c.size_bytes).sum();
    let duplicate_app_groups = detect_duplicate_apps(&snap.apps).len();
    let broken_startup_count = snap
        .startup_items
        .iter()
        .filter(|s| s.missing_binary)
        .count();
    let runtime = sample_runtime_once(&snap.apps, &snap.startup_items, false, false);

    let input = DoctorInput {
        volume_available_bytes,
        volume_total_bytes,
        apfs_snapshot_count: 0,
        cleanable_bytes,
        app_count: snap.apps.len(),
        duplicate_app_groups,
        orphan_process_count: runtime.orphans.len(),
        memory_pressure: runtime.memory.pressure,
        broken_startup_count,
        fda_granted: snap.fda_granted,
        generated_at: now_timestamp_label(),
    };
    evaluate_collected(input, snapshots, current_locale())
}

/// 渲染结构化双语 Markdown 体检报告（动态文本逐字段净化，保留换行格式）。
pub fn render_doctor_markdown(report: &DoctorReport, loc: Locale) -> String {
    let m = &report.metrics;
    let disk_val = m.volume_text(loc, true);
    let fda_val = if m.fda_granted {
        pick_for(loc, "已授权", "Granted")
    } else {
        pick_for(loc, "未授权", "Not Granted")
    };

    let mut md = String::with_capacity(1024);
    let _ = writeln!(
        md,
        "{}\n",
        pick_for(
            loc,
            "# AppCycle 全机健康体检报告",
            "# AppCycle System Health Report"
        )
    );
    let grade = report.score_label(loc);
    let generated_at = sanitize_terminal_text(&report.generated_at);
    let _ = writeln!(
        md,
        "- **{}**: **{}/100** ({grade})",
        pick_for(loc, "健康评分", "Health Score"),
        report.score
    );
    let _ = writeln!(
        md,
        "- **{}**: {generated_at}\n",
        pick_for(loc, "体检时间", "Generated At")
    );
    let _ = writeln!(
        md,
        "{}\n",
        pick_for(loc, "## 关键指标摘要", "## Key Metrics")
    );
    let _ = writeln!(
        md,
        "{}\n| --- | --- |",
        pick_for(loc, "| 指标 | 当前值 |", "| Metric | Value |")
    );

    let mut row = |zh, en, val: &str| {
        let _ = writeln!(md, "| {} | {val} |", pick_for(loc, zh, en));
    };
    row("系统卷可用空间", "Disk Available Space", &disk_val);
    row(
        "APFS 本地快照",
        "Local APFS Snapshots",
        &report.snapshot_count_text(loc),
    );
    row(
        "可清理缓存与垃圾",
        "Cleanable Caches & Leftovers",
        &format_size(m.cleanable_bytes),
    );
    row("已安装应用总数", "Installed Apps", &m.app_count.to_string());
    row(
        "重复应用组",
        "Duplicate App Groups",
        &m.duplicate_app_groups.to_string(),
    );
    row(
        "统一内存压力",
        "Memory Pressure",
        memory_pressure_label_for(m.memory_pressure, loc),
    );
    row(
        "孤儿与暗桩进程",
        "Orphan Processes",
        &m.orphan_process_count.to_string(),
    );
    row(
        "失效启动项",
        "Broken Startup Items",
        &m.broken_startup_count.to_string(),
    );
    row("完全磁盘访问权限 (FDA)", "Full Disk Access (FDA)", fda_val);

    let _ = writeln!(
        md,
        "\n{}\n",
        pick_for(
            loc,
            "## 诊断发现与修复建议",
            "## Findings & Recommendations"
        )
    );
    if report.findings.is_empty() {
        let _ = writeln!(md, "{}", m.no_findings_summary(loc));
    } else {
        for f in &report.findings {
            let ded = if f.deduction > 0 {
                format!(" (-{})", f.deduction)
            } else {
                String::new()
            };
            let _ = writeln!(
                md,
                "- **[{}]** [{}]{ded} **{}**：{}",
                f.severity.label_for(loc),
                f.category.label_for(loc),
                sanitize_terminal_text(&f.title),
                sanitize_terminal_text(&f.detail)
            );
            if let Some(cmd) = &f.suggested_command {
                let _ = writeln!(
                    md,
                    "{}`{}`",
                    pick_for(loc, "  - 建议命令：", "  - Suggested command: "),
                    sanitize_terminal_text(cmd)
                );
            }
        }
    }
    md.trim_end().to_string()
}

#[path = "doctor/remediation.rs"]
pub mod remediation;
pub use remediation::*;

#[path = "doctor/history.rs"]
pub mod history;
pub use history::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod snapshot_tests {
    use super::*;

    #[test]
    fn unavailable_snapshots_are_informational_and_roundtrip_through_history() {
        let input = DoctorInput {
            volume_available_bytes: 200 * GIB,
            volume_total_bytes: 500 * GIB,
            apfs_snapshot_count: 9,
            cleanable_bytes: 2 * GIB,
            fda_granted: true,
            generated_at: "2027-01-01".into(),
            ..Default::default()
        };
        for (loc, unknown) in [(Locale::ZhHans, "未知"), (Locale::En, "Unavailable")] {
            let report = evaluate_collected(input.clone(), None, loc);
            assert_eq!(report.score, 100);
            assert!(report.has_partial_results());
            let label = pick_for(loc, "部分结果", "Partial results");
            assert_eq!(report.score_label(loc), label);
            assert_eq!(report.snapshot_count(), None);
            assert_eq!(report.findings.len(), 1);
            assert_eq!(report.findings[0].severity, DoctorSeverity::Info);
            assert_eq!(report.findings[0].deduction, 0);
            let history = DoctorHistoryEntry::from_report(&report);
            assert_eq!(history.info_count, 1);
            assert_eq!(history.finding_ids, [SNAPSHOTS_UNAVAILABLE]);
            let json = serde_json::to_string(&report).expect("serialize");
            let decoded: DoctorReport = serde_json::from_str(&json).expect("decode");
            assert_eq!(decoded.snapshot_count(), None);
            let md = render_doctor_markdown(&decoded, loc);
            assert!(md.contains(unknown) && md.contains("2.00 GB"));
            assert!(md.contains(label) && !md.contains(report.grade.label_for(loc)));
            let empty = evaluate_collected(input.clone(), Some(0), loc);
            assert!(!empty.has_partial_results());
            assert_eq!(empty.score_label(loc), empty.grade.label_for(loc));
            assert!(empty.findings.is_empty());
            assert_eq!(empty.snapshot_count_text(loc), "0");
            let many = evaluate_collected(input.clone(), Some(9), loc);
            assert_eq!(many.snapshot_count(), Some(9));
            assert_eq!(many.score, 90);
        }
    }
}
