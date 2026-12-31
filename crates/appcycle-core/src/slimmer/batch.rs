//! 全机 Universal (arm64 + x86_64) 二进制批量瘦身评估与安全执行引擎。

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{estimate_universal_slim, slim_universal_app};
use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, expand_home, home_dir, unique_export_path,
    write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::{AppEntry, AppSource, format_size};
use crate::plist_safe::sanitize_terminal_text;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniversalSlimCandidate {
    pub app_name: String,
    pub bundle_id: String,
    pub version: String,
    pub app_path: String,
    pub running: bool,
    pub binary_count: usize,
    pub total_universal_bytes: u64,
    pub estimated_reclaim_bytes: u64,
    pub blocked_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniversalSlimReport {
    pub scanned_apps: usize,
    pub eligible_count: usize,
    pub blocked_count: usize,
    pub total_universal_bytes: u64,
    pub total_reclaim_bytes: u64,
    pub candidates: Vec<UniversalSlimCandidate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchSlimStatus {
    Succeeded,
    Skipped,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchSlimItemOutcome {
    pub app_name: String,
    pub bundle_id: String,
    pub app_path: String,
    pub status: BatchSlimStatus,
    pub reclaimed_bytes: u64,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchSlimSummary {
    pub attempted: usize,
    pub succeeded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub reclaimed_bytes: u64,
    pub outcomes: Vec<BatchSlimItemOutcome>,
}

fn candidate_from_app(
    app: &AppEntry,
    binary_count: usize,
    total_universal_bytes: u64,
    estimated_reclaim_bytes: u64,
    blocked_reason: Option<String>,
) -> UniversalSlimCandidate {
    UniversalSlimCandidate {
        app_name: app.name.clone(),
        bundle_id: app.bundle_id.clone(),
        version: app.version.clone(),
        app_path: app.path.clone(),
        running: app.running,
        binary_count,
        total_universal_bytes,
        estimated_reclaim_bytes,
        blocked_reason,
    }
}

/// 扫描应用列表，提取可瘦身的 Universal (arm64 + x86_64) 候选应用并按预计释放空间降序排列。
pub fn scan_universal_apps(
    apps: &[AppEntry],
    min_reclaim_bytes: u64,
    app_query: Option<&str>,
) -> UniversalSlimReport {
    let normalized_query = app_query
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(str::to_lowercase);

    let mut scanned_apps = 0usize;
    let mut eligible_count = 0usize;
    let mut blocked_count = 0usize;
    let mut total_universal_bytes = 0u64;
    let mut total_reclaim_bytes = 0u64;
    let mut candidates = Vec::new();

    for app in apps {
        if app.protected || app.source == AppSource::System {
            continue;
        }
        if !expand_home(&app.path).exists() {
            continue;
        }
        if let Some(q) = &normalized_query {
            let matches_name = app.name.to_lowercase().contains(q);
            let matches_bid = app.bundle_id.to_lowercase().contains(q);
            if !matches_name && !matches_bid {
                continue;
            }
        }

        scanned_apps = scanned_apps.saturating_add(1);
        let Ok(est) = estimate_universal_slim(&app.path) else {
            continue;
        };
        if est.binary_count == 0 && est.blocked_reason.is_none() {
            continue;
        }

        if est.blocked_reason.is_some() {
            blocked_count = blocked_count.saturating_add(1);
            if normalized_query.is_some() {
                candidates.push(candidate_from_app(
                    app,
                    est.binary_count,
                    est.total_universal_bytes,
                    est.estimated_reclaim_bytes,
                    est.blocked_reason,
                ));
            }
            continue;
        }

        if est.estimated_reclaim_bytes < min_reclaim_bytes {
            continue;
        }

        eligible_count = eligible_count.saturating_add(1);
        total_universal_bytes = total_universal_bytes.saturating_add(est.total_universal_bytes);
        total_reclaim_bytes = total_reclaim_bytes.saturating_add(est.estimated_reclaim_bytes);
        candidates.push(candidate_from_app(
            app,
            est.binary_count,
            est.total_universal_bytes,
            est.estimated_reclaim_bytes,
            None,
        ));
    }

    candidates.sort_by(|a, b| {
        b.estimated_reclaim_bytes
            .cmp(&a.estimated_reclaim_bytes)
            .then_with(|| a.app_name.cmp(&b.app_name))
            .then_with(|| a.app_path.cmp(&b.app_path))
    });

    UniversalSlimReport {
        scanned_apps,
        eligible_count,
        blocked_count,
        total_universal_bytes,
        total_reclaim_bytes,
        candidates,
    }
}

fn md_cell(raw: &str) -> String {
    escape_markdown_cell(&sanitize_terminal_text(raw))
}

/// 生成中英双语 Markdown Universal 瘦身预估报告（安全转义表格单元与控制字符）。
pub fn format_slim_report_markdown(
    report: &UniversalSlimReport,
    limit: usize,
    loc: Locale,
) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle Universal 二进制瘦身预估报告\n\n",
        "# AppCycle Universal Binary Slim Report\n\n",
    ));

    let total_uni = format_size(report.total_universal_bytes);
    let total_rec = format_size(report.total_reclaim_bytes);
    match loc {
        Locale::ZhHans => {
            out.push_str(&format!("- 已扫描应用：{} 款\n", report.scanned_apps));
            out.push_str(&format!(
                "- 可瘦身应用：{} 款（受限应用 {} 款）\n",
                report.eligible_count, report.blocked_count
            ));
            out.push_str(&format!(
                "- Universal 总体积：{} · 预计可释放：{}\n\n",
                total_uni, total_rec
            ));
        }
        Locale::En => {
            out.push_str(&format!("- Scanned apps: {}\n", report.scanned_apps));
            out.push_str(&format!(
                "- Eligible apps: {} (blocked: {})\n",
                report.eligible_count, report.blocked_count
            ));
            out.push_str(&format!(
                "- Total Universal size: {} · Estimated reclaimable: {}\n\n",
                total_uni, total_rec
            ));
        }
    }

    if report.candidates.is_empty() || limit == 0 {
        out.push_str(pick_for(
            loc,
            "当前筛选条件下未发现可瘦身的 Universal 应用。\n",
            "No Universal (arm64 + x86_64) apps matched the current filter.\n",
        ));
        return out;
    }

    out.push_str(pick_for(
        loc,
        "| # | 应用 | 版本 | 状态 | 二进制数 | 通用体积 | 预计可释放 | 路径 |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
        "| # | App | Version | Status | Binaries | Universal Size | Est. Reclaim | Path |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
    ));

    let shown = report.candidates.len().min(limit);
    for (idx, c) in report.candidates.iter().take(limit).enumerate() {
        let status = if let Some(reason) = &c.blocked_reason {
            match loc {
                Locale::ZhHans => format!("受限：{}", reason),
                Locale::En => format!("Blocked: {}", reason),
            }
        } else if c.running {
            pick_for(loc, "运行中（将跳过）", "Running (will skip)").to_string()
        } else {
            pick_for(loc, "可瘦身", "Ready").to_string()
        };
        let path_code = md_cell(&c.app_path).replace('`', "'");
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | `{}` |\n",
            idx + 1,
            md_cell(&c.app_name),
            md_cell(&c.version),
            md_cell(&status),
            c.binary_count,
            format_size(c.total_universal_bytes),
            format_size(c.estimated_reclaim_bytes),
            path_code,
        ));
    }

    if shown < report.candidates.len() {
        match loc {
            Locale::ZhHans => out.push_str(&format!(
                "\n… 已展示前 {} 项（共 {} 项）\n",
                shown,
                report.candidates.len()
            )),
            Locale::En => out.push_str(&format!(
                "\n... showing top {} of {} items\n",
                shown,
                report.candidates.len()
            )),
        }
    }

    out
}

fn export_universal_slim_report_to_dir_at(
    report: &UniversalSlimReport,
    dir: &Path,
    stamp: &str,
    locale: Locale,
) -> Result<String, String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                locale,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            format!(
                "{}: {e}",
                pick_for(
                    locale,
                    "创建导出目录失败",
                    "Failed to create export directory"
                )
            )
        })?;
    }
    let content = format_slim_report_markdown(report, usize::MAX, locale);
    let path = unique_export_path(dir, &format!("AppCycle-Universal-Slim-{stamp}"), "md");
    write_file_atomic_nofollow(&path, content.as_bytes(), 0o600)?;
    Ok(path.to_string_lossy().to_string())
}

/// 将 Universal 二进制瘦身预估报告以 `0o600` 原子写入 `~/Downloads`（防符号链接与同秒覆盖）。
pub fn export_universal_slim_report_to_downloads(
    report: &UniversalSlimReport,
    locale: Locale,
) -> Result<String, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| crate::i18n_core::err_no_home_dir(locale))?;
    let stamp = compact_local_timestamp_now();
    export_universal_slim_report_to_dir_at(report, &downloads, &stamp, locale)
}

/// 安全批量瘦身：先过滤受限或正在运行的应用，再逐一调用带备份回滚的 `slim_universal_app`。
pub fn slim_apps_batch(candidates: &[UniversalSlimCandidate]) -> BatchSlimSummary {
    let loc = current_locale();
    let mut attempted = 0usize;
    let mut succeeded = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut reclaimed_bytes = 0u64;
    let mut outcomes = Vec::with_capacity(candidates.len());

    for c in candidates {
        if let Some(reason) = &c.blocked_reason {
            skipped = skipped.saturating_add(1);
            outcomes.push(BatchSlimItemOutcome {
                app_name: c.app_name.clone(),
                bundle_id: c.bundle_id.clone(),
                app_path: c.app_path.clone(),
                status: BatchSlimStatus::Skipped,
                reclaimed_bytes: 0,
                message: reason.clone(),
            });
            continue;
        }
        if c.running {
            skipped = skipped.saturating_add(1);
            outcomes.push(BatchSlimItemOutcome {
                app_name: c.app_name.clone(),
                bundle_id: c.bundle_id.clone(),
                app_path: c.app_path.clone(),
                status: BatchSlimStatus::Skipped,
                reclaimed_bytes: 0,
                message: pick_for(
                    loc,
                    "应用正在运行，已安全跳过（请先退出后再瘦身）",
                    "App is currently running; skipped safely (quit before thinning)",
                )
                .to_string(),
            });
            continue;
        }

        attempted = attempted.saturating_add(1);
        match slim_universal_app(&c.app_path) {
            Ok(bytes) => {
                succeeded = succeeded.saturating_add(1);
                reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                outcomes.push(BatchSlimItemOutcome {
                    app_name: c.app_name.clone(),
                    bundle_id: c.bundle_id.clone(),
                    app_path: c.app_path.clone(),
                    status: BatchSlimStatus::Succeeded,
                    reclaimed_bytes: bytes,
                    message: pick_for(
                        loc,
                        "已完成 arm64 瘦身并重签 Ad-hoc 签名",
                        "Thinned to arm64 and re-signed with ad-hoc signature",
                    )
                    .to_string(),
                });
            }
            Err(err) => {
                failed = failed.saturating_add(1);
                outcomes.push(BatchSlimItemOutcome {
                    app_name: c.app_name.clone(),
                    bundle_id: c.bundle_id.clone(),
                    app_path: c.app_path.clone(),
                    status: BatchSlimStatus::Failed,
                    reclaimed_bytes: 0,
                    message: err,
                });
            }
        }
    }

    BatchSlimSummary {
        attempted,
        succeeded,
        skipped,
        failed,
        reclaimed_bytes,
        outcomes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Arch;
    use std::path::Path;

    const TEST_CPU_TYPE_X86_64: u32 = 0x0100_0007;
    const TEST_CPU_TYPE_ARM64: u32 = 0x0100_000C;

    fn build_fat_header(entries: &[(u32, u32, u64, u64)]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(8 + entries.len() * 20);
        buf.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        buf.extend_from_slice(&(entries.len() as u32).to_be_bytes());
        for &(cputype, cpusubtype, offset, size) in entries {
            buf.extend_from_slice(&cputype.to_be_bytes());
            buf.extend_from_slice(&cpusubtype.to_be_bytes());
            buf.extend_from_slice(&(offset as u32).to_be_bytes());
            buf.extend_from_slice(&(size as u32).to_be_bytes());
            buf.extend_from_slice(&14u32.to_be_bytes());
        }
        buf
    }

    fn create_fake_fat_app(root: &Path, name: &str, arm64_size: u64, x86_size: u64) -> String {
        let app_dir = root.join(format!("{name}.app"));
        let macos_dir = app_dir.join("Contents/MacOS");
        std::fs::create_dir_all(&macos_dir).expect("mkdir macos");
        let hdr = build_fat_header(&[
            (TEST_CPU_TYPE_ARM64, 0, 16_384, arm64_size),
            (TEST_CPU_TYPE_X86_64, 3, 16_384 + arm64_size, x86_size),
        ]);
        let file_len = (16_384 + arm64_size + x86_size) as usize;
        let mut bytes = vec![0u8; file_len];
        bytes[..hdr.len()].copy_from_slice(&hdr);
        std::fs::write(macos_dir.join(name), &bytes).expect("write fat bin");
        app_dir.to_string_lossy().to_string()
    }

    fn create_fake_thin_app(root: &Path, name: &str) -> String {
        let app_dir = root.join(format!("{name}.app"));
        let macos_dir = app_dir.join("Contents/MacOS");
        std::fs::create_dir_all(&macos_dir).expect("mkdir macos");
        let mut bytes = vec![0u8; 40_960];
        bytes[..4].copy_from_slice(&[0xCF, 0xFA, 0xED, 0xFE]);
        std::fs::write(macos_dir.join(name), &bytes).expect("write thin bin");
        app_dir.to_string_lossy().to_string()
    }

    fn mk_app(
        id: usize,
        name: &str,
        bundle_id: &str,
        path: String,
        source: AppSource,
        running: bool,
        protected: bool,
    ) -> AppEntry {
        AppEntry {
            id,
            name: name.to_string(),
            icon_text: "A".to_string(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: bundle_id.to_string(),
            version: "1.0.0".to_string(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source,
            arch: Arch::Universal,
            signed_by: String::new(),
            path,
            binary_size_bytes: 0,
            last_opened_days: 0,
            last_opened_label: "Today".to_string(),
            running,
            protected,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    #[test]
    fn scan_universal_apps_sorts_filters_threshold_and_retains_blocked_on_query() {
        let dir =
            crate::update_verify::create_secure_temp_dir("appcycle-batch-slim-scan").expect("tmp");

        let large_path = create_fake_fat_app(&dir, "LargeApp", 32_768, 81_920);
        let alpha_path = create_fake_fat_app(&dir, "AlphaApp", 32_768, 40_960);
        let beta_path = create_fake_fat_app(&dir, "BetaApp", 32_768, 40_960);
        let tiny_path = create_fake_fat_app(&dir, "TinyApp", 32_768, 16_384);
        let thin_path = create_fake_thin_app(&dir, "ThinApp");

        let mas_path = create_fake_fat_app(&dir, "StoreApp", 32_768, 65_536);
        let mas_receipt_dir = Path::new(&mas_path).join("Contents/_MASReceipt");
        std::fs::create_dir_all(&mas_receipt_dir).expect("mkdir mas");
        std::fs::write(mas_receipt_dir.join("receipt"), b"mas").expect("write receipt");

        let sys_path = create_fake_fat_app(&dir, "SysApp", 32_768, 65_536);
        let missing_path = dir.join("Missing.app").to_string_lossy().to_string();

        let apps = vec![
            mk_app(
                1,
                "BetaApp",
                "com.example.beta",
                beta_path,
                AppSource::Manual,
                false,
                false,
            ),
            mk_app(
                2,
                "LargeApp",
                "com.example.large",
                large_path,
                AppSource::Manual,
                true,
                false,
            ),
            mk_app(
                3,
                "AlphaApp",
                "com.example.alpha",
                alpha_path,
                AppSource::Homebrew,
                false,
                false,
            ),
            mk_app(
                4,
                "TinyApp",
                "com.example.tiny",
                tiny_path,
                AppSource::Manual,
                false,
                false,
            ),
            mk_app(
                5,
                "ThinApp",
                "com.example.thin",
                thin_path,
                AppSource::Manual,
                false,
                false,
            ),
            mk_app(
                6,
                "StoreApp",
                "com.example.store",
                mas_path,
                AppSource::AppStore,
                false,
                false,
            ),
            mk_app(
                7,
                "SysApp",
                "com.apple.sys",
                sys_path,
                AppSource::System,
                false,
                true,
            ),
            mk_app(
                8,
                "MissingApp",
                "com.example.missing",
                missing_path,
                AppSource::Manual,
                false,
                false,
            ),
        ];

        // 阈值 30_000：跳过 SysApp/MissingApp/ThinApp/TinyApp，保留 StoreApp 计入 blocked_count 但不混入默认预览候选
        let report = scan_universal_apps(&apps, 30_000, None);
        assert_eq!(report.scanned_apps, 6);
        assert_eq!(report.eligible_count, 3);
        assert_eq!(report.blocked_count, 1);
        assert_eq!(report.total_reclaim_bytes, 81_920 + 40_960 + 40_960);
        let names: Vec<&str> = report
            .candidates
            .iter()
            .map(|c| c.app_name.as_str())
            .collect();
        assert_eq!(names, vec!["LargeApp", "AlphaApp", "BetaApp"]);
        assert!(report.candidates[0].running);

        // 显式按 bundle_id 查询受限应用：保留 blocked_reason 便于排障
        let queried_mas = scan_universal_apps(&apps, 30_000, Some("EXAMPLE.STORE"));
        assert_eq!(queried_mas.scanned_apps, 1);
        assert_eq!(queried_mas.eligible_count, 0);
        assert_eq!(queried_mas.blocked_count, 1);
        assert_eq!(queried_mas.candidates.len(), 1);
        assert_eq!(queried_mas.candidates[0].app_name, "StoreApp");
        assert!(queried_mas.candidates[0].blocked_reason.is_some());

        // 显式按名称查询可瘦身项（不区分大小写）
        let queried_alpha = scan_universal_apps(&apps, 30_000, Some("alpha"));
        assert_eq!(queried_alpha.candidates.len(), 1);
        assert_eq!(queried_alpha.candidates[0].app_name, "AlphaApp");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slim_apps_batch_skips_running_and_blocked_candidates_safely() {
        let candidates = vec![
            UniversalSlimCandidate {
                app_name: "RunningApp".to_string(),
                bundle_id: "com.example.run".to_string(),
                version: "1.0".to_string(),
                app_path: "/Applications/NonExistentRunning.app".to_string(),
                running: true,
                binary_count: 1,
                total_universal_bytes: 100_000,
                estimated_reclaim_bytes: 50_000,
                blocked_reason: None,
            },
            UniversalSlimCandidate {
                app_name: "BlockedApp".to_string(),
                bundle_id: "com.example.blocked".to_string(),
                version: "2.0".to_string(),
                app_path: "/Applications/NonExistentBlocked.app".to_string(),
                running: false,
                binary_count: 0,
                total_universal_bytes: 0,
                estimated_reclaim_bytes: 0,
                blocked_reason: Some("Mac App Store app".to_string()),
            },
        ];

        let summary = slim_apps_batch(&candidates);
        assert_eq!(summary.attempted, 0);
        assert_eq!(summary.succeeded, 0);
        assert_eq!(summary.skipped, 2);
        assert_eq!(summary.failed, 0);
        assert_eq!(summary.reclaimed_bytes, 0);
        assert_eq!(summary.outcomes.len(), 2);
        assert_eq!(summary.outcomes[0].status, BatchSlimStatus::Skipped);
        assert_eq!(summary.outcomes[1].status, BatchSlimStatus::Skipped);
        assert_eq!(summary.outcomes[1].message, "Mac App Store app");
    }

    #[test]
    fn format_slim_report_markdown_renders_bilingual_and_escapes_cells() {
        let report = UniversalSlimReport {
            scanned_apps: 5,
            eligible_count: 2,
            blocked_count: 1,
            total_universal_bytes: 200 * 1024 * 1024,
            total_reclaim_bytes: 90 * 1024 * 1024,
            candidates: vec![
                UniversalSlimCandidate {
                    app_name: "Pipe | App\nLine2".to_string(),
                    bundle_id: "com.example.pipe".to_string(),
                    version: "1.2|3".to_string(),
                    app_path: "/Applications/Pipe|App`Test.app".to_string(),
                    running: true,
                    binary_count: 3,
                    total_universal_bytes: 120 * 1024 * 1024,
                    estimated_reclaim_bytes: 50 * 1024 * 1024,
                    blocked_reason: None,
                },
                UniversalSlimCandidate {
                    app_name: "SecondApp".to_string(),
                    bundle_id: "com.example.second".to_string(),
                    version: "2.0".to_string(),
                    app_path: "/Applications/SecondApp.app".to_string(),
                    running: false,
                    binary_count: 1,
                    total_universal_bytes: 80 * 1024 * 1024,
                    estimated_reclaim_bytes: 40 * 1024 * 1024,
                    blocked_reason: None,
                },
            ],
        };

        let zh = format_slim_report_markdown(&report, 1, Locale::ZhHans);
        assert!(zh.contains("# AppCycle Universal"));
        assert!(zh.contains("Pipe \\| App Line2"));
        assert!(zh.contains("1.2\\|3"));
        assert!(zh.contains("`/Applications/Pipe\\|App'Test.app`"));
        assert!(!zh.contains("SecondApp"));
        assert!(zh.contains("前 1 项"));

        let en = format_slim_report_markdown(&report, 10, Locale::En);
        assert!(en.contains("# AppCycle Universal"));
        assert!(!en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(en.contains("SecondApp"));
        assert!(en.contains("Running"));
    }

    #[test]
    fn export_universal_slim_report_writes_content_0600_empty_and_unique_path() {
        let dir =
            crate::update_verify::create_secure_temp_dir("appcycle-slim-export").expect("tmp");
        let populated = UniversalSlimReport {
            scanned_apps: 3,
            eligible_count: 1,
            blocked_count: 1,
            total_universal_bytes: 100 * 1024 * 1024,
            total_reclaim_bytes: 45 * 1024 * 1024,
            candidates: vec![UniversalSlimCandidate {
                app_name: "DemoApp".to_string(),
                bundle_id: "com.example.demo".to_string(),
                version: "2.1.0".to_string(),
                app_path: "/Applications/DemoApp.app".to_string(),
                running: false,
                binary_count: 2,
                total_universal_bytes: 100 * 1024 * 1024,
                estimated_reclaim_bytes: 45 * 1024 * 1024,
                blocked_reason: None,
            }],
        };

        let p1 = export_universal_slim_report_to_dir_at(
            &populated,
            &dir,
            "20261231-220000",
            Locale::ZhHans,
        )
        .expect("export populated");
        assert!(p1.ends_with("AppCycle-Universal-Slim-20261231-220000.md"));
        let content1 = std::fs::read_to_string(&p1).expect("read p1");
        assert!(content1.contains("# AppCycle Universal 二进制瘦身预估报告"));
        assert!(content1.contains("| 1 | DemoApp | 2.1.0 |"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&p1).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let empty = UniversalSlimReport {
            scanned_apps: 2,
            eligible_count: 0,
            blocked_count: 0,
            total_universal_bytes: 0,
            total_reclaim_bytes: 0,
            candidates: Vec::new(),
        };
        let p2 =
            export_universal_slim_report_to_dir_at(&empty, &dir, "20261231-220000", Locale::En)
                .expect("export empty");
        assert!(p2.ends_with("AppCycle-Universal-Slim-20261231-220000-2.md"));
        assert_eq!(std::fs::read_to_string(&p1).expect("p1 intact"), content1);
        let content2 = std::fs::read_to_string(&p2).expect("read p2");
        assert!(content2.contains("# AppCycle Universal Binary Slim Report"));
        assert!(content2.contains("No Universal (arm64 + x86_64) apps matched"));
        assert!(!content2.contains("| # | App |"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
