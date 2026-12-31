use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::fs_utils::{
    compact_local_timestamp_now, expand_home, home_dir, now_timestamp_label, unique_export_path,
    write_file_atomic_nofollow,
};
use crate::i18n::{Locale, pick_for};
use crate::i18n_core;
use crate::security_profile::BtmEntry;

/// macOS 后台任务（BTM）审计摘要统计。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BtmAuditSummary {
    pub total: usize,
    pub allowed_count: usize,
    pub disabled_count: usize,
    pub zombie_count: usize,
    pub launchd_managed_count: usize,
    pub cleanable_user_zombie_count: usize,
    pub privileged_zombie_count: usize,
}

/// 可安全在用户态直接清理的僵尸 BTM 项（关联用户级 `~/Library/LaunchAgents/*.plist`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BtmCleanableZombie {
    pub name: String,
    pub label: String,
    pub plist_path: String,
}

#[derive(Serialize)]
struct BtmAuditJsonExport<'a> {
    generated_at: String,
    locale: &'static str,
    scope: &'a str,
    summary: BtmAuditSummary,
    cleanable_user_zombies: Vec<BtmCleanableZombie>,
    entries: &'a [BtmEntry],
}

fn is_valid_user_agent_plist_name(fname: &str) -> bool {
    !fname.is_empty()
        && !fname.starts_with('.')
        && !fname.starts_with('-')
        && fname.to_ascii_lowercase().ends_with(".plist")
        && !fname.to_ascii_lowercase().starts_with("com.apple.")
        && fname
            .chars()
            .all(|c| !c.is_control() && (c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ')))
}

fn extract_cleanable_user_zombie(entry: &BtmEntry) -> Option<BtmCleanableZombie> {
    if !entry.is_zombie {
        return None;
    }
    let raw_path = entry.linked_startup_path.as_deref()?.trim();
    let label = entry.linked_launchd.as_deref()?.trim();
    if raw_path.is_empty() || label.is_empty() {
        return None;
    }
    if raw_path.chars().any(|c| matches!(c, '\0' | '\r' | '\n'))
        || label.chars().any(|c| matches!(c, '\0' | '\r' | '\n'))
        || label.starts_with('-')
        || label.to_ascii_lowercase().starts_with("com.apple.")
    {
        return None;
    }
    if raw_path.starts_with("/Library/") || raw_path.starts_with("/System/") {
        return None;
    }

    let path_obj = Path::new(raw_path);
    if path_obj
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return None;
    }

    let is_in_user_agents = if let Some(tail) = raw_path.strip_prefix("~/Library/LaunchAgents/") {
        !tail.contains('/') && !tail.contains('\\') && is_valid_user_agent_plist_name(tail)
    } else if let Some(home) = home_dir() {
        let user_agents_dir = home.join("Library/LaunchAgents");
        path_obj.parent() == Some(user_agents_dir.as_path())
            && path_obj
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_valid_user_agent_plist_name)
    } else {
        false
    };

    if !is_in_user_agents {
        return None;
    }

    let expanded = expand_home(raw_path);
    if let Ok(meta) = std::fs::symlink_metadata(&expanded)
        && meta.file_type().is_symlink()
    {
        return None;
    }

    Some(BtmCleanableZombie {
        name: entry.name.clone(),
        label: label.to_string(),
        plist_path: raw_path.to_string(),
    })
}

/// 筛选可安全在用户态直接批量清理的僵尸 BTM 项（仅限 `~/Library/LaunchAgents/` 非 Apple 项，按 `plist_path` 去重）。
pub fn collect_cleanable_user_zombies(entries: &[BtmEntry]) -> Vec<BtmCleanableZombie> {
    let mut seen_paths = HashSet::new();
    let mut out = Vec::new();
    for entry in entries {
        if let Some(target) = extract_cleanable_user_zombie(entry) {
            let dedup_key = expand_home(&target.plist_path)
                .to_string_lossy()
                .into_owned();
            if seen_paths.insert(dedup_key) {
                out.push(target);
            }
        }
    }
    out
}

/// 汇总 BTM 条目状态、launchd 联动数量与用户态可直管僵尸数量。
pub fn summarize_btm_entries(entries: &[BtmEntry]) -> BtmAuditSummary {
    let mut summary = BtmAuditSummary {
        total: entries.len(),
        ..BtmAuditSummary::default()
    };
    let mut seen_cleanable = HashSet::new();

    for entry in entries {
        if entry.is_enabled {
            summary.allowed_count += 1;
        } else if !entry.is_zombie {
            summary.disabled_count += 1;
        }
        if entry.linked_startup_path.is_some() && entry.linked_launchd.is_some() {
            summary.launchd_managed_count += 1;
        }
        if entry.is_zombie {
            summary.zombie_count += 1;
            if let Some(cleanable) = extract_cleanable_user_zombie(entry) {
                let key = expand_home(&cleanable.plist_path)
                    .to_string_lossy()
                    .into_owned();
                if seen_cleanable.insert(key) {
                    summary.cleanable_user_zombie_count += 1;
                }
            } else {
                summary.privileged_zombie_count += 1;
            }
        }
    }
    summary
}

fn strip_ansi_sequences(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                    continue;
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.peek() == Some(&'\\')) {
                            if c == '\x1b' {
                                chars.next();
                            }
                            break;
                        }
                    }
                    continue;
                }
                _ => continue,
            }
        }
        out.push(ch);
    }
    out
}

fn sanitize_md_cell(raw: &str) -> String {
    let no_ansi = strip_ansi_sequences(raw);
    let mut out = String::with_capacity(no_ansi.len());
    let mut prev_ws = false;
    for ch in no_ansi.chars() {
        match ch {
            '|' => {
                out.push_str("\\|");
                prev_ws = false;
            }
            '\r' | '\n' | '\t' | ' ' => {
                if !prev_ws {
                    out.push(' ');
                    prev_ws = true;
                }
            }
            _ if ch.is_control() => {}
            _ => {
                out.push(ch);
                prev_ws = false;
            }
        }
    }
    out.trim().to_string()
}

fn sanitize_md_code(raw: &str) -> String {
    sanitize_md_cell(raw).replace('`', "'")
}

fn btm_status_text(entry: &BtmEntry, loc: Locale) -> &'static str {
    if entry.is_zombie {
        pick_for(loc, "僵尸残留", "Zombie")
    } else if entry.is_enabled {
        pick_for(loc, "已允许", "Allowed")
    } else {
        pick_for(loc, "已禁用", "Disabled")
    }
}

fn format_path_and_launchd_col(entry: &BtmEntry) -> String {
    let url = entry.url_path.trim();
    let label = entry
        .linked_launchd
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (url.is_empty(), label) {
        (false, Some(lbl)) => {
            format!("`{}` (`{}`)", sanitize_md_code(url), sanitize_md_code(lbl))
        }
        (false, None) => format!("`{}`", sanitize_md_code(url)),
        (true, Some(lbl)) => format!("launchd: `{}`", sanitize_md_code(lbl)),
        (true, None) => "-".to_string(),
    }
}

/// 生成当前筛选范围的 macOS 后台任务（BTM）安全审计 Markdown 报告。
pub fn format_btm_audit_markdown(entries: &[BtmEntry], scope_label: &str, loc: Locale) -> String {
    let summary = summarize_btm_entries(entries);
    let mut out = String::new();

    let _ = writeln!(
        out,
        "# {}\n",
        pick_for(
            loc,
            "AppCycle · macOS 后台任务 (BTM) 安全审计报告",
            "AppCycle · macOS Background Task Management (BTM) Audit Report",
        )
    );
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "生成时间", "Generated"),
        now_timestamp_label()
    );
    let scope_display = if scope_label.trim().is_empty() {
        pick_for(loc, "全部", "All").to_string()
    } else {
        sanitize_md_cell(scope_label)
    };
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "筛选范围", "Filter Scope"),
        scope_display
    );
    let summary_line = match loc {
        Locale::ZhHans => format!(
            "- **总览统计**: 共 {} 项 · 已允许 {} · 已禁用 {} · 僵尸残留 {} · launchd 可直管 {} · 可直管用户级僵尸 {} · 系统/提权僵尸 {}",
            summary.total,
            summary.allowed_count,
            summary.disabled_count,
            summary.zombie_count,
            summary.launchd_managed_count,
            summary.cleanable_user_zombie_count,
            summary.privileged_zombie_count,
        ),
        Locale::En => format!(
            "- **Summary**: {} total · {} allowed · {} disabled · {} zombies · {} launchd-managed · {} cleanable user zombies · {} privileged zombies",
            summary.total,
            summary.allowed_count,
            summary.disabled_count,
            summary.zombie_count,
            summary.launchd_managed_count,
            summary.cleanable_user_zombie_count,
            summary.privileged_zombie_count,
        ),
    };
    let _ = writeln!(out, "{summary_line}\n");

    if entries.is_empty() {
        let _ = writeln!(
            out,
            "> {}",
            pick_for(
                loc,
                "当前筛选视图下无 BTM 后台任务记录。",
                "No BTM background task entries in the current filter view.",
            )
        );
        return out;
    }

    let _ = writeln!(
        out,
        "{}\n| --- | --- | --- | --- | --- | --- |",
        pick_for(
            loc,
            "| 名称 | 状态 | 开发者 | 类型 | 宿主应用 | 路径 / launchd 标签 |",
            "| Name | Status | Developer | Type | Host App | Path / launchd Label |",
        )
    );

    for entry in entries {
        let dev_col = if entry.developer_name.trim().is_empty() {
            "-".to_string()
        } else {
            sanitize_md_cell(&entry.developer_name)
        };
        let host_col = entry
            .host_app
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(sanitize_md_cell)
            .unwrap_or_else(|| "-".to_string());
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            sanitize_md_cell(&entry.name),
            sanitize_md_cell(btm_status_text(entry, loc)),
            dev_col,
            sanitize_md_cell(entry.item_type_label_for(loc)),
            host_col,
            format_path_and_launchd_col(entry),
        );
    }
    out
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

/// 将 BTM 安全审计 JSON 报告原子写入指定目录（防同秒覆盖，`0o600` 权限，拒绝符号链接）。
pub fn export_btm_audit_json_to_dir(
    entries: &[BtmEntry],
    scope_label: &str,
    dir: &Path,
    loc: Locale,
) -> Result<PathBuf, String> {
    ensure_real_export_dir(dir, loc)?;
    let summary = summarize_btm_entries(entries);
    let cleanable_user_zombies = collect_cleanable_user_zombies(entries);
    let payload = BtmAuditJsonExport {
        generated_at: now_timestamp_label(),
        locale: match loc {
            Locale::ZhHans => "zh-Hans",
            Locale::En => "en",
        },
        scope: scope_label,
        summary,
        cleanable_user_zombies,
        entries,
    };
    let json = serde_json::to_string_pretty(&payload).map_err(|e| {
        i18n_core::fmt1(
            loc,
            "序列化 BTM 审计报告失败：",
            "Failed to serialize BTM audit report: ",
            e,
        )
    })?;
    let stamp = compact_local_timestamp_now();
    let path = unique_export_path(dir, &format!("AppCycle-BTM-Audit-{stamp}"), "json");
    write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将 BTM 安全审计 JSON 报告原子写入 `~/Downloads/AppCycle-BTM-Audit-<YYYYMMDD-HHMMSS>.json`（`0o600` 权限）。
pub fn export_btm_audit_json_to_downloads(
    entries: &[BtmEntry],
    scope_label: &str,
    loc: Locale,
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_btm_audit_json_to_dir(entries, scope_label, &downloads, loc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn mk_btm(
        name: &str,
        is_enabled: bool,
        is_zombie: bool,
        url_path: &str,
        linked_launchd: Option<&str>,
        linked_startup_path: Option<&str>,
    ) -> BtmEntry {
        BtmEntry {
            name: name.to_string(),
            developer_name: "Example Dev".to_string(),
            team_id: "TEAM123456".to_string(),
            item_type: "background tasks (0x2000)".to_string(),
            disposition: if is_enabled {
                "[enabled, allowed]".to_string()
            } else {
                "[disabled]".to_string()
            },
            url_path: url_path.to_string(),
            is_enabled,
            is_zombie,
            linked_launchd: linked_launchd.map(str::to_string),
            host_app: Some("Example.app".to_string()),
            host_bundle_id: Some("com.example.app".to_string()),
            linked_startup_path: linked_startup_path.map(str::to_string),
            linked_startup_enabled: linked_launchd.map(|_| is_enabled),
            path_exists: !is_zombie,
            icon_png_path: None,
        }
    }

    #[test]
    fn summarize_btm_entries_counts_all_categories_accurately() {
        let entries = vec![
            mk_btm(
                "ActiveHelper",
                true,
                false,
                "/Applications/Foo.app/Contents/Library/LoginItems/Helper.app",
                None,
                None,
            ),
            mk_btm(
                "DisabledAgent",
                false,
                false,
                "~/Library/LaunchAgents/com.foo.disabled.plist",
                Some("com.foo.disabled"),
                Some("~/Library/LaunchAgents/com.foo.disabled.plist"),
            ),
            mk_btm(
                "UserZombieA",
                true,
                true,
                "~/Library/LaunchAgents/com.foo.zombie.plist",
                Some("com.foo.zombie"),
                Some("~/Library/LaunchAgents/com.foo.zombie.plist"),
            ),
            mk_btm(
                "SysZombieB",
                false,
                true,
                "/Library/LaunchDaemons/com.bar.daemon.plist",
                Some("com.bar.daemon"),
                Some("/Library/LaunchDaemons/com.bar.daemon.plist"),
            ),
        ];

        let summary = summarize_btm_entries(&entries);
        assert_eq!(summary.total, 4);
        assert_eq!(summary.allowed_count, 2);
        assert_eq!(summary.disabled_count, 1);
        assert_eq!(summary.zombie_count, 2);
        assert_eq!(summary.launchd_managed_count, 3);
        assert_eq!(summary.cleanable_user_zombie_count, 1);
        assert_eq!(summary.privileged_zombie_count, 1);
    }

    #[test]
    fn collect_cleanable_user_zombies_filters_safely_and_dedups() {
        let entries = vec![
            // Valid user zombie
            mk_btm(
                "UserZombie1",
                false,
                true,
                "/Users/u/Library/LaunchAgents/com.foo.zombie.plist",
                Some("com.foo.zombie"),
                Some("~/Library/LaunchAgents/com.foo.zombie.plist"),
            ),
            // Duplicate plist path should be deduplicated
            mk_btm(
                "UserZombie1Dup",
                false,
                true,
                "/Users/u/Library/LaunchAgents/com.foo.zombie.plist",
                Some("com.foo.zombie"),
                Some("~/Library/LaunchAgents/com.foo.zombie.plist"),
            ),
            // Non-zombie must be excluded
            mk_btm(
                "HealthyAgent",
                true,
                false,
                "~/Library/LaunchAgents/com.foo.healthy.plist",
                Some("com.foo.healthy"),
                Some("~/Library/LaunchAgents/com.foo.healthy.plist"),
            ),
            // System daemon must be excluded
            mk_btm(
                "SystemDaemonZombie",
                false,
                true,
                "/Library/LaunchDaemons/com.bar.sys.plist",
                Some("com.bar.sys"),
                Some("/Library/LaunchDaemons/com.bar.sys.plist"),
            ),
            // System LaunchAgent must be excluded
            mk_btm(
                "SystemAgentZombie",
                false,
                true,
                "/Library/LaunchAgents/com.bar.sysagent.plist",
                Some("com.bar.sysagent"),
                Some("/Library/LaunchAgents/com.bar.sysagent.plist"),
            ),
            // Apple service must be excluded
            mk_btm(
                "AppleZombie",
                false,
                true,
                "~/Library/LaunchAgents/com.apple.helper.plist",
                Some("com.apple.helper"),
                Some("~/Library/LaunchAgents/com.apple.helper.plist"),
            ),
            // Path traversal must be excluded
            mk_btm(
                "TraversalZombie",
                false,
                true,
                "~/Library/LaunchAgents/../Preferences/com.evil.plist",
                Some("com.evil"),
                Some("~/Library/LaunchAgents/../Preferences/com.evil.plist"),
            ),
            // Missing launchd label must be excluded
            mk_btm(
                "NoLabelZombie",
                false,
                true,
                "~/Library/LaunchAgents/com.nolabel.plist",
                None,
                Some("~/Library/LaunchAgents/com.nolabel.plist"),
            ),
        ];

        let cleanable = collect_cleanable_user_zombies(&entries);
        assert_eq!(cleanable.len(), 1);
        assert_eq!(cleanable[0].name, "UserZombie1");
        assert_eq!(cleanable[0].label, "com.foo.zombie");
        assert_eq!(
            cleanable[0].plist_path,
            "~/Library/LaunchAgents/com.foo.zombie.plist"
        );
    }

    #[test]
    fn format_btm_audit_markdown_bilingual_and_escapes_cells() {
        let mut special = mk_btm(
            "Foo | Bar\nHelper",
            false,
            true,
            "/tmp/`evil`|path.plist",
            Some("com.foo|bar"),
            Some("~/Library/LaunchAgents/com.foo.plist"),
        );
        special.developer_name = "Dev | \x1b[31mRed\x1b[0m".to_string();
        special.host_app = Some("Host | App".to_string());

        let md_zh =
            format_btm_audit_markdown(&[special.clone()], "僵尸残留 | 搜索", Locale::ZhHans);
        assert!(md_zh.contains("AppCycle · macOS 后台任务 (BTM) 安全审计报告"));
        assert!(md_zh.contains("僵尸残留 \\| 搜索"));
        assert!(md_zh.contains("Foo \\| Bar Helper"));
        assert!(md_zh.contains("Dev \\| Red"));
        assert!(md_zh.contains("Host \\| App"));
        assert!(md_zh.contains("`/tmp/'evil'\\|path.plist`"));
        assert!(md_zh.contains("僵尸残留"));

        let md_en = format_btm_audit_markdown(&[special], "Zombies", Locale::En);
        assert!(md_en.contains("AppCycle · macOS Background Task Management (BTM) Audit Report"));
        assert!(md_en.contains("Zombies"));
        assert!(md_en.contains("1 cleanable user zombies"));
        assert!(
            md_en
                .contains("| Name | Status | Developer | Type | Host App | Path / launchd Label |")
        );

        let empty_en = format_btm_audit_markdown(&[], "All", Locale::En);
        assert!(empty_en.contains("No BTM background task entries in the current filter view."));
    }

    #[test]
    fn export_btm_audit_json_to_dir_writes_0600_unique_and_rejects_symlinks() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-btm-export")
            .expect("create temp dir");
        let entries = vec![mk_btm(
            "UserZombie",
            false,
            true,
            "~/Library/LaunchAgents/com.foo.zombie.plist",
            Some("com.foo.zombie"),
            Some("~/Library/LaunchAgents/com.foo.zombie.plist"),
        )];

        let p1 = export_btm_audit_json_to_dir(&entries, "All", &dir, Locale::En)
            .expect("export first json");
        assert!(p1.exists());
        let mode = std::fs::metadata(&p1).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        let body = std::fs::read_to_string(&p1).expect("read json");
        let parsed: serde_json::Value = serde_json::from_str(&body).expect("parse json");
        assert_eq!(parsed["scope"], "All");
        assert_eq!(parsed["summary"]["total"], 1);
        assert_eq!(parsed["summary"]["cleanable_user_zombie_count"], 1);
        assert_eq!(
            parsed["cleanable_user_zombies"][0]["label"],
            "com.foo.zombie"
        );
        assert_eq!(parsed["entries"][0]["name"], "UserZombie");

        let p2 = export_btm_audit_json_to_dir(&entries, "All", &dir, Locale::En)
            .expect("export second json");
        assert_ne!(p1, p2);
        assert!(p2.exists());

        let sym_dir = dir.join("sym-export");
        std::os::unix::fs::symlink(&dir, &sym_dir).expect("create symlink");
        assert!(export_btm_audit_json_to_dir(&entries, "All", &sym_dir, Locale::En).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
