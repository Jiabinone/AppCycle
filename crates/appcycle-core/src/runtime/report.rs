//! 运行监控诊断报告：统一内存/进程家族汇总、安全 Markdown 渲染与 0o600 原子 JSON 导出。

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::doctor::memory_pressure_label_for;
use crate::fs_utils::{home_dir, now_timestamp_label, shorten_home, write_file_atomic_nofollow};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::plist_safe::sanitize_terminal_text;
use crate::runtime::{AppFamilyUsage, OrphanProcessItem, OrphanProcessKind, RuntimeSnapshot};

impl RuntimeSnapshot {
    /// 搜索子进程时保留整组资源占用，整机内存与进程总数仍取原始采样。
    pub fn retain_process_matches(&mut self, query: &str) {
        use super::orphans_audit::{OrphanKindFilter, filter_orphan_processes};

        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return;
        }
        let matches = |text: &str| text.to_lowercase().contains(&q);
        self.families.retain(|family| {
            matches(&family.display_name)
                || family.lead_pid.to_string().contains(&q)
                || family.bundle_id.as_deref().is_some_and(matches)
                || family.app_path.as_deref().is_some_and(matches)
                || family.members.iter().any(|member| {
                    matches(&member.name)
                        || matches(&member.exe_path)
                        || member.pid.to_string().contains(&q)
                })
        });
        self.frozen_family_count = self.families.iter().filter(|f| f.is_frozen()).count();
        self.orphans = filter_orphan_processes(&self.orphans, OrphanKindFilter::All, &q)
            .into_iter()
            .cloned()
            .collect();
    }
}

/// 运行监控诊断汇总指标（供 JSON 报告头部与外部对比脚本直接读取）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuntimeReportSummary {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f32,
    pub pressure_label: String,
    pub app_bytes: u64,
    pub wired_bytes: u64,
    pub compressed_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub cached_files_bytes: u64,
    pub family_count: usize,
    pub total_processes: usize,
    pub frozen_family_count: usize,
    pub orphan_count: usize,
    pub orphan_total_footprint_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeExportReport {
    pub generated_at: String,
    pub summary: RuntimeReportSummary,
    pub snapshot: RuntimeSnapshot,
}

pub fn summarize_runtime_snapshot(snap: &RuntimeSnapshot) -> RuntimeReportSummary {
    let mem = snap.memory;
    let used_percent = if mem.total_bytes == 0 {
        0.0
    } else {
        ((mem.used_bytes as f64 / mem.total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32
    };
    let frozen_from_families = snap.families.iter().filter(|f| f.is_frozen()).count();
    let orphan_total_footprint_bytes = snap
        .orphans
        .iter()
        .fold(0u64, |acc, item| acc.saturating_add(item.footprint_bytes));
    RuntimeReportSummary {
        total_bytes: mem.total_bytes,
        used_bytes: mem.used_bytes,
        used_percent,
        pressure_label: mem.pressure.label().to_string(),
        app_bytes: mem.app_bytes,
        wired_bytes: mem.wired_bytes,
        compressed_bytes: mem.compressed_bytes,
        swap_used_bytes: mem.swap_used_bytes,
        swap_total_bytes: mem.swap_total_bytes,
        cached_files_bytes: mem.cached_files_bytes,
        family_count: snap.families.len(),
        total_processes: snap.total_processes,
        frozen_family_count: snap.frozen_family_count.max(frozen_from_families),
        orphan_count: snap.orphans.len(),
        orphan_total_footprint_bytes,
    }
}

fn escape_md_cell(raw: &str) -> String {
    sanitize_terminal_text(raw)
        .replace('|', "\\|")
        .trim()
        .to_string()
}

fn orphan_kind_label(kind: OrphanProcessKind, locale: Locale) -> &'static str {
    match kind {
        OrphanProcessKind::UninstalledResidual => {
            pick_for(locale, "疑似卸载残留", "Uninstall Leftover")
        }
        OrphanProcessKind::BackgroundAgent => pick_for(locale, "后台常驻暗桩", "Background Agent"),
    }
}

fn family_status_label(fam: &AppFamilyUsage, locale: Locale) -> String {
    if fam.is_frozen() {
        if fam.is_partially_frozen() {
            return match locale {
                Locale::ZhHans => format!("已冻结 ({}/{})", fam.frozen_count, fam.process_count),
                Locale::En => format!("Frozen ({}/{})", fam.frozen_count, fam.process_count),
            };
        }
        return pick_for(locale, "已冻结", "Frozen").to_string();
    }
    if fam.has_rosetta {
        return "Rosetta".to_string();
    }
    if fam.is_protected {
        return pick_for(locale, "系统保护", "Protected").to_string();
    }
    pick_for(locale, "活跃", "Active").to_string()
}

/// 生成中英双语 Markdown 运行监控诊断报告，对进程名、路径与 Bundle ID 做终端控制符与表格转义清洗。
pub fn format_runtime_markdown(
    snap: &RuntimeSnapshot,
    sort_by_cpu: bool,
    only_orphans: bool,
    limit: usize,
    locale: Locale,
) -> String {
    let sum = summarize_runtime_snapshot(snap);
    let mem = snap.memory;
    let pressure = memory_pressure_label_for(mem.pressure, locale);
    let mut out = String::with_capacity(2048);

    let _ = writeln!(
        out,
        "{}\n",
        pick_for(
            locale,
            "# AppCycle 运行监控诊断报告",
            "# AppCycle Runtime Diagnostic Report"
        )
    );
    let _ = writeln!(
        out,
        "- {}: {}",
        pick_for(locale, "导出时间", "Generated at"),
        now_timestamp_label()
    );
    let _ = writeln!(
        out,
        "- {}: {} / {} ({:.1}%) · {}: {}",
        pick_for(locale, "统一内存", "Unified Memory"),
        crate::format_size(mem.used_bytes),
        crate::format_size(mem.total_bytes),
        sum.used_percent,
        pick_for(locale, "内存压力", "Pressure"),
        pressure
    );
    let _ = writeln!(
        out,
        "- {}: App {} · {} {} · {} {}",
        pick_for(locale, "内存构成", "Breakdown"),
        crate::format_size(mem.app_bytes),
        pick_for(locale, "联动", "Wired"),
        crate::format_size(mem.wired_bytes),
        pick_for(locale, "压缩", "Compressed"),
        crate::format_size(mem.compressed_bytes),
    );
    let _ = writeln!(
        out,
        "- {}: {} / {} · {}: {}",
        pick_for(locale, "交换内存 (Swap)", "Swap Used"),
        crate::format_size(mem.swap_used_bytes),
        crate::format_size(mem.swap_total_bytes),
        pick_for(locale, "文件缓存", "Cached Files"),
        crate::format_size(mem.cached_files_bytes),
    );
    let _ = writeln!(
        out,
        "- {}: {} · {} · {} · {}\n",
        pick_for(locale, "活跃负载", "Active Workload"),
        match locale {
            Locale::ZhHans => format!("{} 个应用家族", sum.family_count),
            Locale::En => format!("{} app families", sum.family_count),
        },
        match locale {
            Locale::ZhHans => format!("{} 个进程", sum.total_processes),
            Locale::En => format!("{} processes", sum.total_processes),
        },
        match locale {
            Locale::ZhHans => format!("{} 个冻结", sum.frozen_family_count),
            Locale::En => format!("{} frozen", sum.frozen_family_count),
        },
        match locale {
            Locale::ZhHans => format!(
                "{} 个孤儿进程 ({})",
                sum.orphan_count,
                crate::format_size(sum.orphan_total_footprint_bytes)
            ),
            Locale::En => format!(
                "{} orphan processes ({})",
                sum.orphan_count,
                crate::format_size(sum.orphan_total_footprint_bytes)
            ),
        },
    );

    if !only_orphans {
        let mut sorted_families: Vec<&AppFamilyUsage> = snap.families.iter().collect();
        if sort_by_cpu {
            sorted_families.sort_by(|a, b| {
                b.total_cpu_pct
                    .total_cmp(&a.total_cpu_pct)
                    .then_with(|| b.total_footprint_bytes.cmp(&a.total_footprint_bytes))
            });
        } else {
            sorted_families.sort_by(|a, b| {
                b.total_footprint_bytes
                    .cmp(&a.total_footprint_bytes)
                    .then_with(|| b.total_cpu_pct.total_cmp(&a.total_cpu_pct))
            });
        }
        let shown = limit.min(sorted_families.len());
        let sort_label = if sort_by_cpu {
            pick_for(locale, "CPU 占用", "CPU%")
        } else {
            pick_for(locale, "物理内存", "Physical Memory")
        };
        let _ = writeln!(
            out,
            "{}\n",
            match locale {
                Locale::ZhHans => format!(
                    "## Top 应用家族（按{}降序，展示前 {} / {} 项）",
                    sort_label,
                    shown,
                    sorted_families.len()
                ),
                Locale::En => format!(
                    "## Top App Families (Sorted by {}, Top {} / {})",
                    sort_label,
                    shown,
                    sorted_families.len()
                ),
            }
        );

        if shown == 0 {
            let _ = writeln!(
                out,
                "{}\n",
                pick_for(
                    locale,
                    "列表中没有活跃的应用进程家族。",
                    "No active app families in this report."
                )
            );
        } else {
            let _ = writeln!(
                out,
                "{}\n| --- | --- | --- | --- | --- | --- |",
                pick_for(
                    locale,
                    "| 应用家族 | Bundle ID | 进程数 | 物理内存 | CPU% | 状态 |",
                    "| App Family | Bundle ID | Procs | Memory | CPU% | Status |"
                )
            );
            for fam in sorted_families.into_iter().take(limit) {
                let bid = fam
                    .bundle_id
                    .as_deref()
                    .map(escape_md_cell)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "-".to_string());
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {:.1}% | {} |",
                    escape_md_cell(&fam.display_name),
                    bid,
                    fam.process_count,
                    crate::format_size(fam.total_footprint_bytes),
                    fam.total_cpu_pct,
                    family_status_label(fam, locale),
                );
            }
            out.push('\n');
        }
    }

    let mut sorted_orphans: Vec<&OrphanProcessItem> = snap.orphans.iter().collect();
    if sort_by_cpu {
        sorted_orphans.sort_by(|a, b| {
            b.cpu_pct
                .total_cmp(&a.cpu_pct)
                .then_with(|| b.footprint_bytes.cmp(&a.footprint_bytes))
        });
    } else {
        sorted_orphans.sort_by(|a, b| {
            b.footprint_bytes
                .cmp(&a.footprint_bytes)
                .then_with(|| b.cpu_pct.total_cmp(&a.cpu_pct))
        });
    }
    let _ = writeln!(
        out,
        "{}\n",
        match locale {
            Locale::ZhHans => format!(
                "## 孤儿与后台常驻进程（{} 项，合计 {}）",
                sum.orphan_count,
                crate::format_size(sum.orphan_total_footprint_bytes)
            ),
            Locale::En => format!(
                "## Orphan & Background Processes ({} items, total {})",
                sum.orphan_count,
                crate::format_size(sum.orphan_total_footprint_bytes)
            ),
        }
    );

    if sorted_orphans.is_empty() || limit == 0 {
        let _ = writeln!(
            out,
            "{}",
            pick_for(
                locale,
                "列表中没有孤儿或后台常驻进程。",
                "No orphan or background processes in this report."
            )
        );
    } else {
        let _ = writeln!(
            out,
            "{}\n| --- | --- | --- | --- | --- | --- |",
            pick_for(
                locale,
                "| PID | 进程名 | 类型 | 物理内存 | CPU% | 关联归属 / 路径 |",
                "| PID | Process | Type | Memory | CPU% | Attribution / Path |"
            )
        );
        for o in sorted_orphans.into_iter().take(limit) {
            let short_path = escape_md_cell(&shorten_home(Path::new(&o.exe_path)));
            let attribution = match o.matched_startup_label.as_deref() {
                Some(label) if !label.trim().is_empty() => {
                    format!("{} ({})", escape_md_cell(label), short_path)
                }
                _ => short_path,
            };
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {:.1}% | {} |",
                o.pid,
                escape_md_cell(&o.name),
                orphan_kind_label(o.kind, locale),
                crate::format_size(o.footprint_bytes),
                o.cpu_pct,
                attribution,
            );
        }
    }

    out
}

#[derive(Serialize)]
struct RuntimeExportPayload<'a> {
    generated_at: String,
    summary: RuntimeReportSummary,
    snapshot: &'a RuntimeSnapshot,
}

fn ensure_export_dir(dir: &Path, loc: Locale) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "{}: {}",
            pick_for(loc, "创建导出目录失败", "Failed to create export directory"),
            e
        )
    })?;
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        format!(
            "{}: {}",
            pick_for(
                loc,
                "校验导出目录失败",
                "Failed to inspect export directory"
            ),
            e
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

/// 将当前运行态快照与汇总以格式化 JSON 原子写入指定目录（`0o600` 权限，拒绝符号链接）。
pub fn export_runtime_json_to_dir(snap: &RuntimeSnapshot, dir: &Path) -> Result<PathBuf, String> {
    let loc = current_locale();
    ensure_export_dir(dir, loc)?;
    let payload = RuntimeExportPayload {
        generated_at: now_timestamp_label(),
        summary: summarize_runtime_snapshot(snap),
        snapshot: snap,
    };
    let json = crate::serialize_pretty_json(&payload)?;
    let path = dir.join(format!(
        "AppCycle-Runtime-{}.json",
        crate::fs_utils::compact_local_timestamp_now()
    ));
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将当前运行态快照以格式化 JSON 原子写入 `~/Downloads/AppCycle-Runtime-<YYYYMMDD-HHMMSS>.json`（`0o600` 权限）。
pub fn export_runtime_json_to_downloads(snap: &RuntimeSnapshot) -> Result<PathBuf, String> {
    let loc = current_locale();
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| crate::i18n_core::err_no_home_dir(loc))?;
    export_runtime_json_to_dir(snap, &downloads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proc_ffi::{MemoryPressure, SystemMemorySnapshot};

    fn sample_family(
        name: &str,
        bundle_id: Option<&str>,
        footprint_bytes: u64,
        cpu_pct: f32,
        process_count: usize,
        frozen_count: usize,
    ) -> AppFamilyUsage {
        AppFamilyUsage {
            family_key: format!("/Applications/{name}.app"),
            display_name: name.to_string(),
            app_id: Some(1),
            bundle_id: bundle_id.map(str::to_string),
            app_path: Some(format!("/Applications/{name}.app")),
            icon_png_path: None,
            icon_text: "AP".to_string(),
            icon_color: 0x3b82f6,
            lead_pid: 1001,
            total_footprint_bytes: footprint_bytes,
            total_cpu_pct: cpu_pct,
            process_count,
            frozen_count,
            has_rosetta: false,
            is_protected: false,
            is_user_owned: true,
            members: Vec::new(),
        }
    }

    fn sample_orphan(
        pid: u32,
        name: &str,
        exe_path: &str,
        kind: OrphanProcessKind,
        footprint_bytes: u64,
        cpu_pct: f32,
        matched_startup_label: Option<&str>,
    ) -> OrphanProcessItem {
        OrphanProcessItem {
            pid,
            start_tvsec: 123,
            name: name.to_string(),
            exe_path: exe_path.to_string(),
            icon_png_path: None,
            icon_text: "OR".to_string(),
            icon_color: 0xef4444,
            kind,
            footprint_bytes,
            cpu_pct,
            matched_startup_id: matched_startup_label.map(|_| 7),
            matched_startup_label: matched_startup_label.map(str::to_string),
            is_protected: false,
        }
    }

    #[test]
    fn process_search_keeps_entire_matching_families_before_limiting() {
        let mut family = sample_family("Studio", Some("org.demo.editor"), 80, 0.0, 2, 1);
        for (pid, name) in [(1001, "Studio"), (1234, "渲染 Helper")] {
            family.members.push(crate::runtime::ProcessMember {
                pid,
                ppid: 1,
                start_tvsec: 100,
                name: name.into(),
                exe_path: format!("/bin/{name}"),
                footprint_bytes: 40,
                cpu_pct: 0.0,
                is_frozen: pid == 1234,
                is_rosetta: false,
            });
        }
        for query in ["1234", "渲染 HELPER", "EDITOR", "/bin/渲染", "studio.app"] {
            let mut snapshot = RuntimeSnapshot::default();
            snapshot
                .families
                .push(sample_family("Big", None, 90, 1.0, 1, 0));
            snapshot.families.push(family.clone());
            snapshot.retain_process_matches(query);
            assert_eq!(snapshot.families.len(), 1);
            assert_eq!(snapshot.families[0].members.len(), 2);
            assert_eq!(snapshot.frozen_family_count, 1);
            let md = format_runtime_markdown(&snapshot, false, false, 1, Locale::En);
            assert!(md.contains("Studio") && !md.contains("Big"));
        }
    }

    #[test]
    fn summarize_runtime_snapshot_handles_empty_and_populated_snapshots() {
        let empty = RuntimeSnapshot::default();
        let empty_sum = summarize_runtime_snapshot(&empty);
        assert_eq!(empty_sum.total_bytes, 0);
        assert_eq!(empty_sum.used_bytes, 0);
        assert_eq!(empty_sum.used_percent, 0.0);
        assert_eq!(empty_sum.family_count, 0);
        assert_eq!(empty_sum.total_processes, 0);
        assert_eq!(empty_sum.frozen_family_count, 0);
        assert_eq!(empty_sum.orphan_count, 0);
        assert_eq!(empty_sum.orphan_total_footprint_bytes, 0);

        let snap = RuntimeSnapshot {
            memory: SystemMemorySnapshot {
                pressure: MemoryPressure::Warning,
                total_bytes: 16 * 1024 * 1024 * 1024,
                used_bytes: 12 * 1024 * 1024 * 1024,
                app_bytes: 7 * 1024 * 1024 * 1024,
                wired_bytes: 3 * 1024 * 1024 * 1024,
                compressed_bytes: 2 * 1024 * 1024 * 1024,
                cached_files_bytes: 1024 * 1024 * 1024,
                swap_used_bytes: 512 * 1024 * 1024,
                swap_total_bytes: 2 * 1024 * 1024 * 1024,
            },
            families: vec![
                sample_family(
                    "Safari",
                    Some("com.apple.Safari"),
                    2_000_000_000,
                    12.5,
                    8,
                    0,
                ),
                sample_family(
                    "Xcode",
                    Some("com.apple.dt.Xcode"),
                    4_000_000_000,
                    3.0,
                    5,
                    2,
                ),
            ],
            orphans: vec![
                sample_orphan(
                    501,
                    "GhostHelper",
                    "/Users/test/Library/Application Support/Ghost/helper",
                    OrphanProcessKind::UninstalledResidual,
                    150_000_000,
                    1.2,
                    None,
                ),
                sample_orphan(
                    502,
                    "UpdaterAgent",
                    "/Library/PrivilegedHelperTools/updater",
                    OrphanProcessKind::BackgroundAgent,
                    50_000_000,
                    0.4,
                    Some("com.vendor.updater"),
                ),
            ],
            ports: Vec::new(),
            total_processes: 312,
            frozen_family_count: 1,
        };

        let sum = summarize_runtime_snapshot(&snap);
        assert_eq!(sum.total_bytes, 16 * 1024 * 1024 * 1024);
        assert_eq!(sum.used_bytes, 12 * 1024 * 1024 * 1024);
        assert!((sum.used_percent - 75.0).abs() < 0.01);
        assert_eq!(sum.pressure_label, MemoryPressure::Warning.label());
        assert_eq!(sum.app_bytes, 7 * 1024 * 1024 * 1024);
        assert_eq!(sum.wired_bytes, 3 * 1024 * 1024 * 1024);
        assert_eq!(sum.compressed_bytes, 2 * 1024 * 1024 * 1024);
        assert_eq!(sum.swap_used_bytes, 512 * 1024 * 1024);
        assert_eq!(sum.swap_total_bytes, 2 * 1024 * 1024 * 1024);
        assert_eq!(sum.cached_files_bytes, 1024 * 1024 * 1024);
        assert_eq!(sum.family_count, 2);
        assert_eq!(sum.total_processes, 312);
        assert_eq!(sum.frozen_family_count, 1);
        assert_eq!(sum.orphan_count, 2);
        assert_eq!(sum.orphan_total_footprint_bytes, 200_000_000);

        let mut filtered = snap;
        filtered.retain_process_matches("  COM.VENDOR  ");
        assert_eq!(filtered.orphans.len(), 1);
        assert_eq!(filtered.orphans[0].pid, 502);
        assert!(filtered.families.is_empty());
        assert_eq!(filtered.total_processes, 312);
        assert_eq!(filtered.frozen_family_count, 0);
        filtered.retain_process_matches("unmatched");
        assert!(filtered.orphans.is_empty());
    }

    #[test]
    fn format_runtime_markdown_supports_bilingual_sort_orphans_only_and_sanitization() {
        let snap = RuntimeSnapshot {
            memory: SystemMemorySnapshot {
                pressure: MemoryPressure::Critical,
                total_bytes: 32 * 1024 * 1024 * 1024,
                used_bytes: 28 * 1024 * 1024 * 1024,
                app_bytes: 18 * 1024 * 1024 * 1024,
                wired_bytes: 6 * 1024 * 1024 * 1024,
                compressed_bytes: 4 * 1024 * 1024 * 1024,
                cached_files_bytes: 2 * 1024 * 1024 * 1024,
                swap_used_bytes: 4 * 1024 * 1024 * 1024,
                swap_total_bytes: 8 * 1024 * 1024 * 1024,
            },
            families: vec![
                sample_family(
                    "MemHeavy",
                    Some("com.example.mem"),
                    8_000_000_000,
                    2.0,
                    4,
                    0,
                ),
                sample_family(
                    "Cpu|Burst\x1b[31mApp\x1b[0m\r\n",
                    Some("com.example.cpu|id\x07"),
                    1_000_000_000,
                    85.5,
                    3,
                    3,
                ),
            ],
            orphans: vec![sample_orphan(
                901,
                "Evil|Orphan\x1b]52;c;abc\x07",
                "/tmp/bad|path\nline",
                OrphanProcessKind::UninstalledResidual,
                250_000_000,
                14.5,
                Some("com.evil|agent\x1b[2J"),
            )],
            ports: Vec::new(),
            total_processes: 420,
            frozen_family_count: 1,
        };

        let md_mem_zh = format_runtime_markdown(&snap, false, false, 10, Locale::ZhHans);
        assert!(md_mem_zh.contains("# AppCycle 运行监控诊断报告"));
        assert!(md_mem_zh.contains("临界"));
        assert!(md_mem_zh.contains("Cpu\\|BurstApp"));
        assert!(md_mem_zh.contains("com.example.cpu\\|id"));
        assert!(md_mem_zh.contains("Evil\\|Orphan"));
        assert!(md_mem_zh.contains("/tmp/bad\\|path line"));
        assert!(!md_mem_zh.contains('\x1b'));
        assert!(!md_mem_zh.contains('\r'));
        let pos_mem = md_mem_zh.find("MemHeavy").expect("MemHeavy present");
        let pos_cpu = md_mem_zh.find("Cpu\\|BurstApp").expect("CpuBurst present");
        assert!(
            pos_mem < pos_cpu,
            "sort_by_cpu=false must put MemHeavy first"
        );

        let md_cpu_en = format_runtime_markdown(&snap, true, false, 1, Locale::En);
        assert!(md_cpu_en.contains("# AppCycle Runtime Diagnostic Report"));
        assert!(md_cpu_en.contains("Critical"));
        assert!(md_cpu_en.contains("Cpu\\|BurstApp"));
        assert!(
            !md_cpu_en.contains("MemHeavy"),
            "limit=1 with sort_by_cpu=true should only include top CPU family"
        );

        let md_orphans_en = format_runtime_markdown(&snap, false, true, 10, Locale::En);
        assert!(!md_orphans_en.contains("## Top App Families"));
        assert!(md_orphans_en.contains("Evil\\|Orphan"));
        assert!(md_orphans_en.contains("901"));
    }

    #[test]
    fn export_runtime_json_to_dir_writes_0600_roundtrips_and_rejects_symlinks() {
        let base = std::env::temp_dir().join(format!(
            "appcycle-runtime-report-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let export_dir = base.join("out");

        let snap = RuntimeSnapshot {
            memory: SystemMemorySnapshot {
                pressure: MemoryPressure::Normal,
                total_bytes: 16 * 1024 * 1024 * 1024,
                used_bytes: 8 * 1024 * 1024 * 1024,
                ..Default::default()
            },
            families: vec![sample_family(
                "Finder",
                Some("com.apple.finder"),
                300_000_000,
                0.5,
                1,
                0,
            )],
            orphans: Vec::new(),
            ports: Vec::new(),
            total_processes: 180,
            frozen_family_count: 0,
        };

        let path =
            export_runtime_json_to_dir(&snap, &export_dir).expect("export json must succeed");
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("filename must be utf8");
        assert!(fname.starts_with("AppCycle-Runtime-"));
        assert!(fname.ends_with(".json"));

        let raw = std::fs::read_to_string(&path).expect("read exported json");
        let parsed: RuntimeExportReport =
            serde_json::from_str(&raw).expect("parse exported runtime json");
        assert!(!parsed.generated_at.is_empty());
        assert_eq!(parsed.summary.family_count, 1);
        assert_eq!(parsed.summary.total_processes, 180);
        assert_eq!(parsed.snapshot.families[0].display_name, "Finder");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("stat exported json")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);

            let sym_dir = base.join("sym_out");
            std::os::unix::fs::symlink(&export_dir, &sym_dir).expect("create symlink dir");
            assert!(export_runtime_json_to_dir(&snap, &sym_dir).is_err());
        }

        let _ = std::fs::remove_dir_all(&base);
    }
}
