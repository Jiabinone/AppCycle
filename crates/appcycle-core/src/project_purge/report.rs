use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::format_size;
use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, home_dir, now_timestamp_label,
    unique_export_path, write_file_atomic_nofollow,
};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;

use super::{PurgeArtifact, PurgeArtifactKind, PurgeProjectGroup, summarize_purge_by_kind};

/// 开发者项目清理分组排序模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PurgeSortMode {
    /// 按总可清理体积降序（默认）。
    #[default]
    SizeDesc,
    /// 按最久未活跃天数降序（安全清理优先）。
    StaleDesc,
    /// 按项目名称忽略大小写 A–Z 升序。
    NameAsc,
}

fn kind_label_for(kind: PurgeArtifactKind, loc: Locale) -> &'static str {
    match kind {
        PurgeArtifactKind::RustTarget => "Rust target",
        PurgeArtifactKind::NodeModules => "node_modules",
        PurgeArtifactKind::PythonVenv => "Python venv",
        PurgeArtifactKind::NextBuild => "Next.js .next",
        PurgeArtifactKind::GradleCache => "Gradle .gradle",
        PurgeArtifactKind::CocoaPods => "CocoaPods Pods",
        PurgeArtifactKind::JsDist => pick_for(loc, "前端 dist", "Frontend dist"),
        PurgeArtifactKind::BuildDir => pick_for(loc, "构建产物 build", "Build output"),
        PurgeArtifactKind::SwiftBuild => "Swift .build",
        PurgeArtifactKind::ModernWebCache => pick_for(loc, "现代前端缓存", "Modern Web Cache"),
        PurgeArtifactKind::DartTool => "Flutter/Dart .dart_tool",
        PurgeArtifactKind::ZigBuild => pick_for(loc, "Zig 构建缓存", "Zig Build Cache"),
    }
}

/// 按指定模式对项目清理分组进行确定性多级排序。
pub fn sort_purge_groups(groups: &mut [PurgeProjectGroup], mode: PurgeSortMode) {
    groups.sort_by(|a, b| match mode {
        PurgeSortMode::SizeDesc => b
            .total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| b.inactive_days.cmp(&a.inactive_days))
            .then_with(|| {
                a.project_name
                    .to_lowercase()
                    .cmp(&b.project_name.to_lowercase())
            })
            .then_with(|| a.project_name.cmp(&b.project_name))
            .then_with(|| a.project_dir.cmp(&b.project_dir)),
        PurgeSortMode::StaleDesc => b
            .inactive_days
            .cmp(&a.inactive_days)
            .then_with(|| b.total_bytes.cmp(&a.total_bytes))
            .then_with(|| {
                a.project_name
                    .to_lowercase()
                    .cmp(&b.project_name.to_lowercase())
            })
            .then_with(|| a.project_name.cmp(&b.project_name))
            .then_with(|| a.project_dir.cmp(&b.project_dir)),
        PurgeSortMode::NameAsc => a
            .project_name
            .to_lowercase()
            .cmp(&b.project_name.to_lowercase())
            .then_with(|| b.total_bytes.cmp(&a.total_bytes))
            .then_with(|| a.project_name.cmp(&b.project_name))
            .then_with(|| a.project_dir.cmp(&b.project_dir)),
    });
}

/// 零磁盘重扫：仅在当前 `kind_filter` 范围内，将 `inactive_days >= min_stale_days` 的产物设为勾选，
/// 其余可见项取消勾选；不可见分类保持原状态。返回 `(matched_count, matched_bytes)`。
pub fn select_stale_purge_artifacts(
    items: &mut [PurgeArtifact],
    kind_filter: Option<PurgeArtifactKind>,
    min_stale_days: u32,
) -> (usize, u64) {
    let mut matched_count = 0usize;
    let mut matched_bytes = 0u64;
    for item in items {
        if !kind_filter.is_none_or(|kind| item.kind == kind) {
            continue;
        }
        if item.inactive_days >= min_stale_days {
            item.selected = true;
            matched_count += 1;
            matched_bytes = matched_bytes.saturating_add(item.size_bytes);
        } else {
            item.selected = false;
        }
    }
    (matched_count, matched_bytes)
}

fn format_days_for(days: u32, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => {
            if days == 0 {
                "今天".to_string()
            } else {
                format!("{days} 天")
            }
        }
        Locale::En => {
            if days == 1 {
                "1 day".to_string()
            } else {
                format!("{days} days")
            }
        }
    }
}

/// 格式化开发者项目清理 Markdown 审计报告（包含扫描根目录、汇总统计、生态分类表与项目明细表）。
pub fn format_purge_markdown(items: &[PurgeArtifact], roots: &[String], loc: Locale) -> String {
    let mut out = String::new();
    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let selected_count = items.iter().filter(|i| i.selected).count();
    let selected_bytes: u64 = items
        .iter()
        .filter(|i| i.selected)
        .map(|i| i.size_bytes)
        .sum();
    let roots_display = if roots.is_empty() {
        pick_for(loc, "（未配置）", "(none configured)").to_string()
    } else {
        roots
            .iter()
            .map(|r| escape_markdown_cell(r))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let _ = writeln!(
        out,
        "# {}\n",
        pick_for(
            loc,
            "AppCycle — 开发者项目清理审计报告",
            "AppCycle — Developer Project Purge Audit Report"
        )
    );
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "生成时间", "Generated"),
        now_timestamp_label()
    );
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "扫描根目录", "Scan Roots"),
        roots_display
    );
    let _ = writeln!(
        out,
        "- **{}**: {} ({})",
        pick_for(loc, "产物总计", "Total Artifacts"),
        items.len(),
        format_size(total_bytes)
    );
    let _ = writeln!(
        out,
        "- **{}**: {} ({})\n",
        pick_for(loc, "已勾选待清理", "Selected for Purge"),
        selected_count,
        format_size(selected_bytes)
    );

    if items.is_empty() {
        let _ = writeln!(
            out,
            "> {}",
            pick_for(
                loc,
                "当前视图下无符合条件的项目构建产物。",
                "No matching project build artifacts in the current view."
            )
        );
        return out;
    }

    let _ = writeln!(
        out,
        "## {}\n",
        pick_for(loc, "按生态分类汇总", "Summary by Ecosystem")
    );
    let _ = writeln!(
        out,
        "{}\n| --- | ---: | ---: | ---: |",
        pick_for(
            loc,
            "| 生态类型 | 产物数量 | 占用体积 | 体积占比 |",
            "| Ecosystem | Count | Size | Share |"
        )
    );
    for summary in summarize_purge_by_kind(items) {
        let share = if total_bytes > 0 {
            (summary.total_bytes as f64 / total_bytes as f64) * 100.0
        } else {
            0.0
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {:.1}% |",
            escape_markdown_cell(kind_label_for(summary.kind, loc)),
            summary.count,
            format_size(summary.total_bytes),
            share
        );
    }

    let _ = writeln!(
        out,
        "\n## {}\n",
        pick_for(loc, "项目产物明细", "Artifact Details")
    );
    let _ = writeln!(
        out,
        "{}\n| --- | --- | ---: | ---: | :---: | --- |",
        pick_for(
            loc,
            "| 项目 | 类型 | 体积 | 静置时长 | 已勾选 | 产物路径 |",
            "| Project | Kind | Size | Inactive | Selected | Artifact Path |"
        )
    );

    let mut sorted: Vec<&PurgeArtifact> = items.iter().collect();
    sorted.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| b.inactive_days.cmp(&a.inactive_days))
            .then_with(|| {
                a.project_name
                    .to_lowercase()
                    .cmp(&b.project_name.to_lowercase())
            })
            .then_with(|| a.artifact_path.cmp(&b.artifact_path))
    });

    for item in sorted {
        let checked = if item.selected {
            pick_for(loc, "是", "Yes")
        } else {
            pick_for(loc, "否", "No")
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | `{}` |",
            escape_markdown_cell(&item.project_name),
            escape_markdown_cell(kind_label_for(item.kind, loc)),
            format_size(item.size_bytes),
            escape_markdown_cell(&format_days_for(item.inactive_days, loc)),
            checked,
            escape_markdown_cell(&item.artifact_path),
        );
    }

    out
}

#[derive(Serialize)]
struct PurgeKindSummaryExport {
    kind: PurgeArtifactKind,
    label: &'static str,
    count: usize,
    total_bytes: u64,
}

#[derive(Serialize)]
struct PurgeAuditExport<'a> {
    generated_at: String,
    roots: &'a [String],
    total_count: usize,
    total_bytes: u64,
    selected_count: usize,
    selected_bytes: u64,
    kind_summaries: Vec<PurgeKindSummaryExport>,
    artifacts: &'a [PurgeArtifact],
}

fn ensure_real_export_dir(dir: &Path, loc: Locale) -> Result<(), String> {
    if std::fs::symlink_metadata(dir).is_err() {
        std::fs::create_dir_all(dir).map_err(|e| {
            i18n_core::fmt1(
                loc,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "校验导出目录失败：",
            "Failed to inspect export directory: ",
            e,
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

fn export_purge_json_to_dir_with_stamp(
    items: &[PurgeArtifact],
    roots: &[String],
    dir: &Path,
    stamp: &str,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    ensure_real_export_dir(dir, loc)?;

    let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
    let selected_count = items.iter().filter(|i| i.selected).count();
    let selected_bytes: u64 = items
        .iter()
        .filter(|i| i.selected)
        .map(|i| i.size_bytes)
        .sum();
    let kind_summaries = summarize_purge_by_kind(items)
        .into_iter()
        .map(|s| PurgeKindSummaryExport {
            kind: s.kind,
            label: kind_label_for(s.kind, loc),
            count: s.count,
            total_bytes: s.total_bytes,
        })
        .collect();

    let payload = PurgeAuditExport {
        generated_at: now_timestamp_label(),
        roots,
        total_count: items.len(),
        total_bytes,
        selected_count,
        selected_bytes,
        kind_summaries,
        artifacts: items,
    };
    let json = serde_json::to_string_pretty(&payload).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化项目清理审计报告失败：",
            "Failed to serialize project purge audit report: ",
            e,
        )
    })?;
    let path = unique_export_path(dir, &format!("AppCycle-ProjectPurge-{stamp}"), "json");
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将开发者项目清理审计 JSON 报告原子写入指定目录（`AppCycle-ProjectPurge-<timestamp>.json`，权限 `0o600`，防同秒覆写并拒绝符号链接目录）。
pub fn export_purge_json_to_dir(
    items: &[PurgeArtifact],
    roots: &[String],
    dir: &Path,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp_now();
    export_purge_json_to_dir_with_stamp(items, roots, dir, &stamp)
}

/// 将开发者项目清理审计 JSON 报告原子写入 `~/Downloads/AppCycle-ProjectPurge-<timestamp>.json`（`0o600` 权限）。
pub fn export_purge_json_to_downloads(
    items: &[PurgeArtifact],
    roots: &[String],
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    export_purge_json_to_dir(items, roots, &downloads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "appcycle-purge-report-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn mk_artifact(
        id: usize,
        project_name: &str,
        kind: PurgeArtifactKind,
        size_bytes: u64,
        inactive_days: u32,
        selected: bool,
    ) -> PurgeArtifact {
        PurgeArtifact {
            id,
            project_name: project_name.to_string(),
            project_dir: format!("~/Code/{project_name}"),
            artifact_path: format!("~/Code/{project_name}/{}", kind.dir_name()),
            kind,
            size_bytes,
            inactive_days,
            age_label: format!("{inactive_days} days ago"),
            selected,
        }
    }

    fn mk_group(name: &str, dir: &str, total_bytes: u64, inactive_days: u32) -> PurgeProjectGroup {
        PurgeProjectGroup {
            project_name: name.to_string(),
            project_dir: dir.to_string(),
            total_bytes,
            inactive_days,
            items: Vec::new(),
        }
    }

    #[test]
    fn sort_purge_groups_covers_all_modes_and_tie_breakers() {
        let base = vec![
            mk_group("zeta", "~/Code/zeta", 500, 10),
            mk_group("Beta", "~/Code/Beta", 500, 45),
            mk_group("alpha", "~/Code/alpha", 500, 45),
            mk_group("delta", "~/Code/delta", 900, 5),
            mk_group("gamma", "~/Code/gamma", 200, 45),
        ];

        // SizeDesc: total_bytes desc -> inactive_days desc -> name asc (case-insensitive)
        let mut by_size = base.clone();
        sort_purge_groups(&mut by_size, PurgeSortMode::SizeDesc);
        let names_size: Vec<&str> = by_size.iter().map(|g| g.project_name.as_str()).collect();
        assert_eq!(names_size, vec!["delta", "alpha", "Beta", "zeta", "gamma"]);

        // StaleDesc: inactive_days desc -> total_bytes desc -> name asc (case-insensitive)
        let mut by_stale = base.clone();
        sort_purge_groups(&mut by_stale, PurgeSortMode::StaleDesc);
        let names_stale: Vec<&str> = by_stale.iter().map(|g| g.project_name.as_str()).collect();
        assert_eq!(names_stale, vec!["alpha", "Beta", "gamma", "zeta", "delta"]);

        // NameAsc: case-insensitive name asc -> total_bytes desc
        let mut by_name = vec![
            mk_group("zeta", "~/Code/zeta", 100, 1),
            mk_group("beta", "~/Code/beta-small", 200, 1),
            mk_group("Beta", "~/Code/beta-big", 800, 1),
            mk_group("Alpha", "~/Code/Alpha", 300, 1),
        ];
        sort_purge_groups(&mut by_name, PurgeSortMode::NameAsc);
        let dirs_name: Vec<&str> = by_name.iter().map(|g| g.project_dir.as_str()).collect();
        assert_eq!(
            dirs_name,
            vec![
                "~/Code/Alpha",
                "~/Code/beta-big",
                "~/Code/beta-small",
                "~/Code/zeta"
            ]
        );
    }

    #[test]
    fn select_stale_purge_artifacts_respects_filter_threshold_and_zero_hits() {
        let mut items = vec![
            mk_artifact(
                1,
                "rust-old",
                PurgeArtifactKind::RustTarget,
                1_000,
                30,
                false,
            ),
            mk_artifact(
                2,
                "rust-fresh",
                PurgeArtifactKind::RustTarget,
                2_000,
                29,
                true,
            ),
            mk_artifact(
                3,
                "node-old",
                PurgeArtifactKind::NodeModules,
                4_000,
                60,
                false,
            ),
            mk_artifact(
                4,
                "node-fresh",
                PurgeArtifactKind::NodeModules,
                8_000,
                3,
                true,
            ),
        ];

        // 仅在 RustTarget 范围内智选 >=30 天：1 被选中，2 取消勾选，3/4（NodeModules）保持原状
        let (count, bytes) =
            select_stale_purge_artifacts(&mut items, Some(PurgeArtifactKind::RustTarget), 30);
        assert_eq!((count, bytes), (1, 1_000));
        assert!(items[0].selected);
        assert!(!items[1].selected);
        assert!(!items[2].selected);
        assert!(items[3].selected);

        // 全量范围内智选 >=30 天：1 与 3 选中，2 与 4 取消勾选
        let (count_all, bytes_all) = select_stale_purge_artifacts(&mut items, None, 30);
        assert_eq!((count_all, bytes_all), (2, 5_000));
        assert!(items[0].selected && !items[1].selected && items[2].selected && !items[3].selected);

        // 零命中边界：全部可见项应被取消勾选，返回 (0, 0)
        let (count_zero, bytes_zero) = select_stale_purge_artifacts(&mut items, None, 365);
        assert_eq!((count_zero, bytes_zero), (0, 0));
        assert!(items.iter().all(|i| !i.selected));
    }

    #[test]
    fn format_purge_markdown_escapes_table_cells_and_handles_empty_state() {
        let roots = vec!["~/Code | Main\nLine2".to_string()];
        let empty_zh = format_purge_markdown(&[], &roots, Locale::ZhHans);
        assert!(empty_zh.contains("AppCycle — 开发者项目清理审计报告"));
        assert!(empty_zh.contains("Code \\| Main Line2"));
        assert!(empty_zh.contains("当前视图下无符合条件的项目构建产物。"));

        let empty_en = format_purge_markdown(&[], &[], Locale::En);
        assert!(empty_en.contains("AppCycle — Developer Project Purge Audit Report"));
        assert!(empty_en.contains("(none configured)"));
        assert!(empty_en.contains("No matching project build artifacts in the current view."));

        let items = vec![PurgeArtifact {
            id: 1,
            project_name: "app | core\n2".to_string(),
            project_dir: "~/Code/app".to_string(),
            artifact_path: "~/Code/app | v2/target".to_string(),
            kind: PurgeArtifactKind::RustTarget,
            size_bytes: 2 * 1024 * 1024,
            inactive_days: 42,
            age_label: "42 days ago".to_string(),
            selected: true,
        }];
        let md = format_purge_markdown(&items, &roots, Locale::En);
        assert!(md.contains("Summary by Ecosystem"));
        assert!(md.contains("Artifact Details"));
        assert!(md.contains("app \\| core 2"));
        assert!(md.contains("`~/Code/app \\| v2/target`"));
        assert!(md.contains("| Yes |"));
        // 表格数据行中的管道符均被转义，不应破坏 6 列结构
        let detail_row = md
            .lines()
            .find(|l| l.contains("app \\| core 2"))
            .expect("detail row");
        assert!(detail_row.starts_with("| app \\| core 2 | Rust target |"));
    }

    #[test]
    fn export_purge_json_to_dir_writes_0600_prevents_collision_and_rejects_symlinks() {
        let root_tmp = temp_dir("json");
        let export_dir = root_tmp.join("exports");
        let items = vec![mk_artifact(
            1,
            "demo-rs",
            PurgeArtifactKind::RustTarget,
            3_145_728,
            45,
            true,
        )];
        let roots = vec!["~/Code".to_string()];

        let p1 =
            export_purge_json_to_dir_with_stamp(&items, &roots, &export_dir, "20261231-223000")
                .expect("first export");
        assert_eq!(
            p1.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-ProjectPurge-20261231-223000.json")
        );
        let mode = fs::metadata(&p1).expect("stat").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        let body = fs::read_to_string(&p1).expect("read json");
        let parsed: serde_json::Value = serde_json::from_str(&body).expect("valid json");
        assert_eq!(parsed["total_count"], 1);
        assert_eq!(parsed["total_bytes"], 3_145_728);
        assert_eq!(parsed["selected_count"], 1);
        assert_eq!(parsed["artifacts"][0]["project_name"], "demo-rs");

        // 同秒防覆写
        let p2 =
            export_purge_json_to_dir_with_stamp(&items, &roots, &export_dir, "20261231-223000")
                .expect("second export");
        assert_eq!(
            p2.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-ProjectPurge-20261231-223000-2.json")
        );
        assert!(p1.exists() && p2.exists());

        // 公开入口也可正常工作
        let p3 = export_purge_json_to_dir(&items, &roots, &export_dir).expect("public export");
        assert!(p3.exists());

        // 拒绝符号链接目录
        let sym_dir = root_tmp.join("sym_exports");
        std::os::unix::fs::symlink(&export_dir, &sym_dir).expect("symlink");
        assert!(export_purge_json_to_dir(&items, &roots, &sym_dir).is_err());

        let _ = fs::remove_dir_all(&root_tmp);
    }
}
