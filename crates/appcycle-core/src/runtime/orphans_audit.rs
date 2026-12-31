//! 运行监控孤儿与后台暗桩进程智能分流、安全批量清理筛选与 Markdown/JSON 审计导出。

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, home_dir, now_timestamp_label, shorten_home,
    unique_export_path, write_file_atomic_nofollow,
};
use crate::i18n::{Locale, pick_for};
use crate::i18n_core;
use crate::plist_safe::sanitize_terminal_text;
use crate::runtime::{OrphanProcessItem, OrphanProcessKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OrphanKindFilter {
    #[default]
    All,
    UninstalledResidual,
    BackgroundAgent,
}

impl OrphanKindFilter {
    pub fn matches(self, kind: OrphanProcessKind) -> bool {
        match self {
            Self::All => true,
            Self::UninstalledResidual => kind == OrphanProcessKind::UninstalledResidual,
            Self::BackgroundAgent => kind == OrphanProcessKind::BackgroundAgent,
        }
    }

    pub fn label_for(self, locale: Locale) -> &'static str {
        match self {
            Self::All => pick_for(locale, "全部", "All"),
            Self::UninstalledResidual => pick_for(locale, "疑似卸载残留", "Uninstall Leftover"),
            Self::BackgroundAgent => pick_for(locale, "后台常驻暗桩", "Background Agent"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanAuditSummary {
    pub total_count: usize,
    pub uninstalled_count: usize,
    pub background_agent_count: usize,
    pub protected_count: usize,
    pub safe_batch_cleanable_count: usize,
    pub total_footprint_bytes: u64,
    pub cleanable_footprint_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrphanAuditExport {
    pub generated_at: String,
    pub locale: String,
    pub filter: OrphanKindFilter,
    pub summary: OrphanAuditSummary,
    pub safe_batch_target_pids: Vec<u32>,
    pub items: Vec<OrphanProcessItem>,
}

/// 严格安全白名单：仅允许批量终结非受保护且 PID > 1 的「疑似卸载残留」进程。
pub fn is_safe_batch_orphan_target(item: &OrphanProcessItem) -> bool {
    item.kind == OrphanProcessKind::UninstalledResidual && !item.is_protected && item.pid > 1
}

/// 汇总当前孤儿与后台暗桩进程的数量、受保护项、安全批量清理项与内存占用。
pub fn summarize_orphan_processes(items: &[OrphanProcessItem]) -> OrphanAuditSummary {
    let mut summary = OrphanAuditSummary {
        total_count: items.len(),
        uninstalled_count: 0,
        background_agent_count: 0,
        protected_count: 0,
        safe_batch_cleanable_count: 0,
        total_footprint_bytes: 0,
        cleanable_footprint_bytes: 0,
    };
    for item in items {
        summary.total_footprint_bytes = summary
            .total_footprint_bytes
            .saturating_add(item.footprint_bytes);
        match item.kind {
            OrphanProcessKind::UninstalledResidual => summary.uninstalled_count += 1,
            OrphanProcessKind::BackgroundAgent => summary.background_agent_count += 1,
        }
        if item.is_protected {
            summary.protected_count += 1;
        }
        if is_safe_batch_orphan_target(item) {
            summary.safe_batch_cleanable_count += 1;
            summary.cleanable_footprint_bytes = summary
                .cleanable_footprint_bytes
                .saturating_add(item.footprint_bytes);
        }
    }
    summary
}

/// 按风险类别与关键词筛选孤儿进程（支持名称、可执行路径、PID 与关联启动项标签）。
pub fn filter_orphan_processes<'a>(
    items: &'a [OrphanProcessItem],
    filter: OrphanKindFilter,
    query: &str,
) -> Vec<&'a OrphanProcessItem> {
    let q = query.trim().to_lowercase();
    items
        .iter()
        .filter(|item| {
            if !filter.matches(item.kind) {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            item.name.to_lowercase().contains(&q)
                || item.exe_path.to_lowercase().contains(&q)
                || item.pid.to_string().contains(&q)
                || item
                    .matched_startup_label
                    .as_deref()
                    .is_some_and(|lbl| lbl.to_lowercase().contains(&q))
        })
        .collect()
}

/// 严格收集可安全一键批量清理的「疑似卸载残留」目标，绝不纳入后台暗桩或受保护进程。
pub fn collect_safe_batch_orphan_targets(items: &[OrphanProcessItem]) -> Vec<&OrphanProcessItem> {
    items
        .iter()
        .filter(|item| is_safe_batch_orphan_target(item))
        .collect()
}

fn clean_md_cell(raw: &str) -> String {
    escape_markdown_cell(&sanitize_terminal_text(raw))
}

fn kind_label(kind: OrphanProcessKind, locale: Locale) -> &'static str {
    match kind {
        OrphanProcessKind::UninstalledResidual => {
            pick_for(locale, "疑似卸载残留", "Uninstall Leftover")
        }
        OrphanProcessKind::BackgroundAgent => pick_for(locale, "后台常驻暗桩", "Background Agent"),
    }
}

fn batch_policy_label(item: &OrphanProcessItem, locale: Locale) -> &'static str {
    if item.is_protected {
        pick_for(locale, "受保护 (跳过)", "Protected (Skip)")
    } else if is_safe_batch_orphan_target(item) {
        pick_for(locale, "可安全批量清理", "Safe Batch Clean")
    } else {
        pick_for(locale, "需人工确认", "Manual Review")
    }
}

/// 生成中英双语孤儿与后台暗桩进程审计 Markdown 报告（完整防御表格注入与终端控制字符污染）。
pub fn format_orphans_audit_markdown(
    items: &[OrphanProcessItem],
    filter: OrphanKindFilter,
    locale: Locale,
) -> String {
    let summary = summarize_orphan_processes(items);
    let mut visible = filter_orphan_processes(items, filter, "");
    visible.sort_by(|a, b| {
        b.footprint_bytes
            .cmp(&a.footprint_bytes)
            .then_with(|| b.cpu_pct.total_cmp(&a.cpu_pct))
            .then_with(|| a.pid.cmp(&b.pid))
    });

    let mut out = String::with_capacity(1024);
    let _ = writeln!(
        out,
        "{}\n",
        pick_for(
            locale,
            "# AppCycle 孤儿与后台暗桩审计报告",
            "# AppCycle Orphan & Background Process Audit"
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
        "- {}: {}",
        pick_for(locale, "筛选视图", "Filter Scope"),
        filter.label_for(locale)
    );
    let _ = writeln!(
        out,
        "- {}: {} ({}: {} · {}: {} · {}: {})",
        pick_for(locale, "进程总览", "Process Overview"),
        match locale {
            Locale::ZhHans => format!(
                "{} 项 ({})",
                summary.total_count,
                crate::format_size(summary.total_footprint_bytes)
            ),
            Locale::En => format!(
                "{} items ({})",
                summary.total_count,
                crate::format_size(summary.total_footprint_bytes)
            ),
        },
        pick_for(locale, "疑似卸载残留", "Uninstall Leftover"),
        summary.uninstalled_count,
        pick_for(locale, "后台常驻暗桩", "Background Agent"),
        summary.background_agent_count,
        pick_for(locale, "系统保护", "Protected"),
        summary.protected_count,
    );
    let _ = writeln!(
        out,
        "- {}: {}\n",
        pick_for(locale, "可一键安全清理", "Safe Batch Cleanable"),
        match locale {
            Locale::ZhHans => format!(
                "{} 项 ({})",
                summary.safe_batch_cleanable_count,
                crate::format_size(summary.cleanable_footprint_bytes)
            ),
            Locale::En => format!(
                "{} items ({})",
                summary.safe_batch_cleanable_count,
                crate::format_size(summary.cleanable_footprint_bytes)
            ),
        }
    );

    if visible.is_empty() {
        let _ = writeln!(
            out,
            "{}",
            pick_for(
                locale,
                "当前筛选条件下未检测到孤儿或后台暗桩进程。",
                "No orphan or background processes match the current filter."
            )
        );
        return out;
    }

    let _ = writeln!(
        out,
        "{}\n| --- | --- | --- | --- | --- | --- | --- |",
        pick_for(
            locale,
            "| PID | 进程名 | 类型 | 物理内存 | CPU% | 清理策略 | 关联启动项 / 可执行路径 |",
            "| PID | Process | Kind | Memory | CPU% | Policy | Startup Item / Executable Path |"
        )
    );
    for item in visible {
        let path_cell = clean_md_cell(&shorten_home(Path::new(&item.exe_path)));
        let attr_cell = match item.matched_startup_label.as_deref() {
            Some(lbl) if !lbl.trim().is_empty() => {
                format!("{} ({})", clean_md_cell(lbl), path_cell)
            }
            _ => path_cell,
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {:.1}% | {} | {} |",
            item.pid,
            clean_md_cell(&item.name),
            kind_label(item.kind, locale),
            crate::format_size(item.footprint_bytes),
            item.cpu_pct,
            batch_policy_label(item, locale),
            attr_cell,
        );
    }

    out
}

fn ensure_real_export_dir(dir: &Path, locale: Locale) -> Result<(), String> {
    if std::fs::symlink_metadata(dir).is_err() {
        std::fs::create_dir_all(dir).map_err(|e| {
            i18n_core::fmt1(
                locale,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        i18n_core::fmt1(
            locale,
            "校验导出目录失败：",
            "Failed to inspect export directory: ",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            locale,
            "导出目录无效或为符号链接",
            "Export directory is invalid or a symbolic link",
        )
        .into());
    }
    Ok(())
}

/// 将孤儿进程审计 JSON 报告原子写入指定目录（`0o600` 权限，防同秒覆盖并拒绝符号链接目录）。
pub fn export_orphans_audit_json_to_dir(
    items: &[OrphanProcessItem],
    filter: OrphanKindFilter,
    dir: &Path,
    locale: Locale,
) -> Result<PathBuf, String> {
    ensure_real_export_dir(dir, locale)?;
    let visible: Vec<OrphanProcessItem> = filter_orphan_processes(items, filter, "")
        .into_iter()
        .cloned()
        .collect();
    let safe_batch_target_pids = collect_safe_batch_orphan_targets(items)
        .into_iter()
        .map(|item| item.pid)
        .collect();
    let payload = OrphanAuditExport {
        generated_at: now_timestamp_label(),
        locale: match locale {
            Locale::ZhHans => "zh-Hans".to_string(),
            Locale::En => "en".to_string(),
        },
        filter,
        summary: summarize_orphan_processes(items),
        safe_batch_target_pids,
        items: visible,
    };
    let json = serde_json::to_string_pretty(&payload).map_err(|e| {
        i18n_core::fmt1(
            locale,
            "序列化孤儿审计报告失败：",
            "Failed to serialize orphan audit report: ",
            e,
        )
    })?;
    let stamp = compact_local_timestamp_now();
    let path = unique_export_path(dir, &format!("AppCycle-Orphans-{stamp}"), "json");
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将孤儿进程审计 JSON 报告原子写入 `~/Downloads/AppCycle-Orphans-<YYYYMMDD-HHMMSS>.json`（`0o600` 权限）。
pub fn export_orphans_audit_json_to_downloads(
    items: &[OrphanProcessItem],
    filter: OrphanKindFilter,
    locale: Locale,
) -> Result<String, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(locale))?;
    let path = export_orphans_audit_json_to_dir(items, filter, &downloads, locale)?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn mk_orphan(
        pid: u32,
        name: &str,
        exe_path: &str,
        kind: OrphanProcessKind,
        footprint_bytes: u64,
        startup_label: Option<&str>,
        is_protected: bool,
    ) -> OrphanProcessItem {
        OrphanProcessItem {
            pid,
            start_tvsec: 1_700_000_000 + u64::from(pid),
            name: name.to_string(),
            exe_path: exe_path.to_string(),
            icon_png_path: None,
            icon_text: "O".to_string(),
            icon_color: 0x3b82f6,
            kind,
            footprint_bytes,
            cpu_pct: 1.5,
            matched_startup_id: startup_label.map(|_| 1),
            matched_startup_label: startup_label.map(str::to_string),
            is_protected,
        }
    }

    #[test]
    fn summarize_and_collect_safe_targets_exclude_protected_agents_and_init() {
        let items = vec![
            mk_orphan(
                420,
                "GhostHelper",
                "/Users/test/.Trash/OldApp.app/Contents/MacOS/GhostHelper",
                OrphanProcessKind::UninstalledResidual,
                120 * 1024 * 1024,
                None,
                false,
            ),
            mk_orphan(
                1,
                "launchd-like",
                "/sbin/launchd",
                OrphanProcessKind::UninstalledResidual,
                10 * 1024 * 1024,
                None,
                false,
            ),
            mk_orphan(
                510,
                "ProtectedResidual",
                "/Library/Apple/SystemHelper",
                OrphanProcessKind::UninstalledResidual,
                30 * 1024 * 1024,
                None,
                true,
            ),
            mk_orphan(
                620,
                "WeChatAgent",
                "/Applications/WeChat.app/Contents/MacOS/WeChatAgent",
                OrphanProcessKind::BackgroundAgent,
                80 * 1024 * 1024,
                Some("com.tencent.xinWeChat.agent"),
                false,
            ),
        ];

        let summary = summarize_orphan_processes(&items);
        assert_eq!(summary.total_count, 4);
        assert_eq!(summary.uninstalled_count, 3);
        assert_eq!(summary.background_agent_count, 1);
        assert_eq!(summary.protected_count, 1);
        assert_eq!(summary.safe_batch_cleanable_count, 1);
        assert_eq!(summary.total_footprint_bytes, 240 * 1024 * 1024);
        assert_eq!(summary.cleanable_footprint_bytes, 120 * 1024 * 1024);

        let safe_targets = collect_safe_batch_orphan_targets(&items);
        assert_eq!(safe_targets.len(), 1);
        assert_eq!(safe_targets[0].pid, 420);
    }

    #[test]
    fn filter_orphan_processes_matches_kind_name_path_pid_and_startup_label() {
        let items = vec![
            mk_orphan(
                1001,
                "AdobeUpdater",
                "/Library/Application Support/Adobe/Updater",
                OrphanProcessKind::UninstalledResidual,
                50 * 1024 * 1024,
                Some("com.adobe.ARMDC"),
                false,
            ),
            mk_orphan(
                2002,
                "DockerBackend",
                "/Applications/Docker.app/Contents/MacOS/DockerBackend",
                OrphanProcessKind::BackgroundAgent,
                250 * 1024 * 1024,
                Some("com.docker.helper"),
                false,
            ),
        ];

        assert_eq!(
            filter_orphan_processes(&items, OrphanKindFilter::All, "").len(),
            2
        );
        assert_eq!(
            filter_orphan_processes(&items, OrphanKindFilter::UninstalledResidual, "").len(),
            1
        );
        assert_eq!(
            filter_orphan_processes(&items, OrphanKindFilter::BackgroundAgent, "").len(),
            1
        );
        // 关键词匹配 PID、路径与关联启动项标签
        assert_eq!(
            filter_orphan_processes(&items, OrphanKindFilter::All, "1001")[0].name,
            "AdobeUpdater"
        );
        assert_eq!(
            filter_orphan_processes(&items, OrphanKindFilter::All, "Application Support")[0].pid,
            1001
        );
        assert_eq!(
            filter_orphan_processes(&items, OrphanKindFilter::All, "com.docker.helper")[0].pid,
            2002
        );
        // 类别互斥：搜索 Docker 但筛选 UninstalledResidual 应为空
        assert!(
            filter_orphan_processes(&items, OrphanKindFilter::UninstalledResidual, "docker")
                .is_empty()
        );
    }

    #[test]
    fn format_orphans_audit_markdown_sanitizes_injection_and_supports_bilingual() {
        let items = vec![mk_orphan(
            777,
            "Evil|\x1b[31mProc\nNext",
            "/tmp/evil|bin\r\nrun",
            OrphanProcessKind::UninstalledResidual,
            64 * 1024 * 1024,
            Some("com.evil|\x1b]0;title\x07label"),
            false,
        )];

        let zh = format_orphans_audit_markdown(&items, OrphanKindFilter::All, Locale::ZhHans);
        assert!(zh.contains("# AppCycle 孤儿与后台暗桩审计报告"));
        assert!(zh.contains("Evil\\|Proc Next"));
        assert!(zh.contains("/tmp/evil\\|bin  run"));
        assert!(zh.contains("com.evil\\|label"));
        assert!(!zh.contains('\x1b'));
        assert!(!zh.contains('\x07'));
        assert!(!zh.contains('\r'));

        let en =
            format_orphans_audit_markdown(&items, OrphanKindFilter::BackgroundAgent, Locale::En);
        assert!(en.contains("# AppCycle Orphan & Background Process Audit"));
        assert!(en.contains("No orphan or background processes match the current filter."));
    }

    #[test]
    fn export_orphans_audit_json_writes_0600_atomic_file_and_rejects_symlink_dir() {
        let base = std::env::temp_dir().join(format!(
            "appcycle_orphans_audit_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("create temp dir");
        let real_dir = base.join("exports");
        let items = vec![mk_orphan(
            888,
            "LeftoverHelper",
            "/Users/test/Library/Application Support/OldApp/LeftoverHelper",
            OrphanProcessKind::UninstalledResidual,
            40 * 1024 * 1024,
            None,
            false,
        )];

        let path1 =
            export_orphans_audit_json_to_dir(&items, OrphanKindFilter::All, &real_dir, Locale::En)
                .expect("export json 1");
        let path2 =
            export_orphans_audit_json_to_dir(&items, OrphanKindFilter::All, &real_dir, Locale::En)
                .expect("export json 2");
        assert_ne!(path1, path2);
        assert!(
            path1
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n.starts_with("AppCycle-Orphans-") && n.ends_with(".json"))
        );

        let mode = std::fs::metadata(&path1)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        let raw = std::fs::read_to_string(&path1).expect("read json");
        let parsed: OrphanAuditExport = serde_json::from_str(&raw).expect("roundtrip");
        assert_eq!(parsed.summary.safe_batch_cleanable_count, 1);
        assert_eq!(parsed.safe_batch_target_pids, vec![888]);
        assert_eq!(parsed.items.len(), 1);

        let sym_dir = base.join("sym_exports");
        std::os::unix::fs::symlink(&real_dir, &sym_dir).expect("symlink");
        assert!(
            export_orphans_audit_json_to_dir(
                &items,
                OrphanKindFilter::All,
                &sym_dir,
                Locale::ZhHans
            )
            .is_err()
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
