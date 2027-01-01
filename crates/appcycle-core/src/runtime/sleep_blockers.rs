//! 运行监控休眠拦截雷达：原生 `pmset -g assertions` 解析、保护进程判定、筛选与 Markdown 审计导出。

use std::collections::HashMap;
use std::fmt::Write as _;
#[cfg(target_os = "macos")]
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::fs_utils::{escape_markdown_cell, now_timestamp_label};
use crate::i18n::{Locale, pick, pick_for};
use crate::plist_safe::sanitize_terminal_text;
#[cfg(target_os = "macos")]
use crate::proc_ffi::query_pid_live_identity;
use crate::proc_protect::is_critical_protected_process;

const PROTECTED_SLEEP_DAEMONS: &[&str] = &[
    "powerd",
    "WindowServer",
    "coreaudiod",
    "mds",
    "mds_stores",
    "backupd",
    "loginwindow",
    "kernel_task",
    "cloudd",
    "apsd",
    "bluetoothd",
    "runningboardd",
    "AppCycle",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SleepBlockerCategory {
    SystemSleep,    // PreventUserIdleSystemSleep / PreventSystemSleep / NoIdleSleepAssertion
    DisplaySleep,   // PreventUserIdleDisplaySleep / NoDisplaySleepAssertion
    DiskOrNetwork,  // PreventDiskIdle / NetworkClientActive / ExternalMedia
    BackgroundTask, // BackgroundTask / ApplePushServiceTask / SoftwareUpdateTask
    Other,
}

impl SleepBlockerCategory {
    pub fn from_assertion_type(assertion_type: &str) -> Self {
        match assertion_type.trim() {
            "PreventUserIdleSystemSleep" | "PreventSystemSleep" | "NoIdleSleepAssertion" => {
                Self::SystemSleep
            }
            "PreventUserIdleDisplaySleep" | "NoDisplaySleepAssertion" => Self::DisplaySleep,
            "PreventDiskIdle" | "NetworkClientActive" | "ExternalMedia" => Self::DiskOrNetwork,
            "BackgroundTask" | "ApplePushServiceTask" | "SoftwareUpdateTask" => {
                Self::BackgroundTask
            }
            _ => Self::Other,
        }
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::SystemSleep => 0,
            Self::DisplaySleep => 1,
            Self::DiskOrNetwork => 2,
            Self::BackgroundTask => 3,
            Self::Other => 4,
        }
    }

    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::SystemSleep => pick_for(loc, "阻止系统休眠", "System Sleep"),
            Self::DisplaySleep => pick_for(loc, "阻止息屏", "Display Sleep"),
            Self::DiskOrNetwork => pick_for(loc, "磁盘 / 网络活跃", "Disk / Network"),
            Self::BackgroundTask => pick_for(loc, "后台系统任务", "Background Task"),
            Self::Other => pick_for(loc, "其他断言", "Other"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SleepBlockerFilter {
    #[default]
    All,
    SystemSleep,
    DisplaySleep,
    Actionable, // !protected && pid > 0
}

impl SleepBlockerFilter {
    pub fn matches(self, item: &SleepBlockerItem) -> bool {
        match self {
            Self::All => true,
            Self::SystemSleep => item.category == SleepBlockerCategory::SystemSleep,
            Self::DisplaySleep => item.category == SleepBlockerCategory::DisplaySleep,
            Self::Actionable => !item.protected && item.pid > 0,
        }
    }

    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::All => pick_for(loc, "全部", "All"),
            Self::SystemSleep => pick_for(loc, "阻止系统休眠", "System Sleep"),
            Self::DisplaySleep => SleepBlockerCategory::DisplaySleep.label_for(loc),
            Self::Actionable => pick_for(loc, "可治理", "Actionable"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepBlockerItem {
    pub pid: u32,
    pub process_name: String,
    pub assertion_type: String,
    pub category: SleepBlockerCategory,
    pub reason: String,
    pub duration_secs: u64,
    pub duration_label: String,
    pub details: Option<String>,
    pub created_for_pid: Option<u32>,
    pub protected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepBlockersSnapshot {
    pub system_sleep_blocked: bool,
    pub display_sleep_blocked: bool,
    pub prevent_system_sleep_count: u32,
    pub prevent_user_idle_system_sleep_count: u32,
    pub prevent_user_idle_display_sleep_count: u32,
    pub items: Vec<SleepBlockerItem>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PmsetSection {
    None,
    SystemWide,
    ByProcess,
    Other,
}

fn parse_duration_hms(raw: &str) -> Option<u64> {
    let mut parts = raw.split(':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let mins: u64 = parts.next()?.parse().ok()?;
    let secs: u64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || mins >= 60 || secs >= 60 {
        return None;
    }
    Some(
        hours
            .saturating_mul(3600)
            .saturating_add(mins.saturating_mul(60))
            .saturating_add(secs),
    )
}

fn parse_assertion_line(trimmed: &str) -> Option<SleepBlockerItem> {
    let rest = trimmed.strip_prefix("pid ")?;
    let paren_open = rest.find('(')?;
    let pid: u32 = rest[..paren_open].trim().parse().ok()?;
    if pid == 0 {
        return None;
    }

    let after_open = &rest[paren_open + 1..];
    // 名称和原因都可能有方括号，只认紧跟在名称右括号与冒号之后的断言编号。
    let (process_name, after_id, duration_label, duration_secs) =
        after_open.match_indices('[').find_map(|(pos, _)| {
            let name = after_open[..pos]
                .trim_end()
                .strip_suffix(':')?
                .trim_end()
                .strip_suffix(')')?
                .trim();
            let (id, tail) = after_open[pos + 1..].split_once(']')?;
            let digits = id.strip_prefix("0x").or_else(|| id.strip_prefix("0X"));
            let valid = match digits {
                Some(hex) => !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()),
                None => !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()),
            };
            if name.is_empty() || name.contains(" named: \"") || !valid {
                return None;
            }
            let duration = tail.split_whitespace().next()?;
            let secs = parse_duration_hms(duration)?;
            Some((name, tail.trim_start(), duration, secs))
        })?;
    let after_dur = after_id[duration_label.len()..].trim_start();
    let assertion_type = after_dur.split_whitespace().next()?;
    let after_type = after_dur.strip_prefix(assertion_type)?.trim_start();
    let reason = if let Some(after_named) = after_type.strip_prefix("named:") {
        let val = after_named.trim();
        if let Some(unquoted) = val.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            unquoted.to_string()
        } else {
            val.to_string()
        }
    } else {
        after_type.to_string()
    };

    let category = SleepBlockerCategory::from_assertion_type(assertion_type);
    let protected = is_sleep_blocker_protected(pid, process_name, "");

    Some(SleepBlockerItem {
        pid,
        process_name: process_name.to_string(),
        assertion_type: assertion_type.to_string(),
        category,
        reason,
        duration_secs,
        duration_label: duration_label.to_string(),
        details: None,
        created_for_pid: None,
        protected,
    })
}

/// 解析 `/usr/bin/pmset -g assertions` 原始文本输出为结构化休眠拦截快照。
pub fn parse_pmset_assertions(output: &str) -> SleepBlockersSnapshot {
    let mut snap = SleepBlockersSnapshot::default();
    let mut section = PmsetSection::None;
    let mut current: Option<SleepBlockerItem> = None;

    for raw_line in output.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if !raw_line.starts_with(char::is_whitespace) {
            if let Some(item) = current.take() {
                snap.items.push(item);
            }
            if trimmed.starts_with("Assertion status system-wide:") {
                section = PmsetSection::SystemWide;
            } else if trimmed.starts_with("Listed by owning process:") {
                section = PmsetSection::ByProcess;
            } else if trimmed.starts_with("Kernel Assertions:")
                || trimmed.starts_with("Idle sleep preventers:")
            {
                section = PmsetSection::Other;
            }
            continue;
        }

        match section {
            PmsetSection::SystemWide => {
                let mut cols = trimmed.split_whitespace();
                if let (Some(key), Some(val_str), None) = (cols.next(), cols.next(), cols.next())
                    && let Ok(val) = val_str.parse::<u32>()
                {
                    match key {
                        "PreventSystemSleep" => snap.prevent_system_sleep_count = val,
                        "PreventUserIdleSystemSleep" => {
                            snap.prevent_user_idle_system_sleep_count = val;
                        }
                        "PreventUserIdleDisplaySleep" => {
                            snap.prevent_user_idle_display_sleep_count = val;
                        }
                        _ => {}
                    }
                }
            }
            PmsetSection::ByProcess => {
                if trimmed.starts_with("pid ") {
                    if let Some(item) = current.take() {
                        snap.items.push(item);
                    }
                    current = parse_assertion_line(trimmed);
                } else if let Some(item) = current.as_mut() {
                    if let Some(det) = trimmed.strip_prefix("Details:") {
                        let clean = det.trim();
                        if !clean.is_empty() {
                            item.details = Some(clean.to_string());
                        }
                    } else if let Some(cfp) = trimmed.strip_prefix("Created for PID:") {
                        let digits = cfp.trim().trim_end_matches('.');
                        if let Ok(cpid) = digits.parse::<u32>()
                            && cpid > 0
                        {
                            item.created_for_pid = Some(cpid);
                        }
                    }
                }
            }
            PmsetSection::None | PmsetSection::Other => {}
        }
    }

    if let Some(item) = current.take() {
        snap.items.push(item);
    }

    snap.items.sort_by(|a, b| {
        a.category
            .priority_rank()
            .cmp(&b.category.priority_rank())
            .then_with(|| b.duration_secs.cmp(&a.duration_secs))
            .then_with(|| a.pid.cmp(&b.pid))
            .then_with(|| a.assertion_type.cmp(&b.assertion_type))
    });

    snap.system_sleep_blocked = snap.prevent_system_sleep_count > 0
        || snap.prevent_user_idle_system_sleep_count > 0
        || snap
            .items
            .iter()
            .any(|i| i.category == SleepBlockerCategory::SystemSleep);
    snap.display_sleep_blocked = snap.prevent_user_idle_display_sleep_count > 0
        || snap
            .items
            .iter()
            .any(|i| i.category == SleepBlockerCategory::DisplaySleep);

    snap
}

/// 判定断言持有进程是否属于受保护系统核心进程（禁止通过 UI 终止）。
pub fn is_sleep_blocker_protected(pid: u32, process_name: &str, exe_path: &str) -> bool {
    if pid <= 1 || pid == std::process::id() {
        return true;
    }
    if is_critical_protected_process(pid, exe_path, process_name) {
        return true;
    }
    let name = process_name.trim();
    PROTECTED_SLEEP_DAEMONS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name))
}

/// 实时执行 `/usr/bin/pmset -g assertions` 并结合内核存活路径补齐系统进程保护标记。
pub fn scan_sleep_blockers() -> Result<SleepBlockersSnapshot, String> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("/usr/bin/pmset")
            .args(["-g", "assertions"])
            .output()
            .map_err(|e| {
                format!(
                    "{}: {}",
                    pick(
                        "执行 pmset 电源断言扫描失败",
                        "Failed to run pmset assertions"
                    ),
                    e
                )
            })?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                pick(
                    "pmset 电源断言扫描返回非零状态",
                    "pmset exited with non-zero status",
                )
                .to_string()
            } else {
                format!("{}: {}", pick("pmset 扫描失败", "pmset failed"), err)
            });
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut snap = parse_pmset_assertions(&stdout);
        let mut exe_cache: HashMap<u32, String> = HashMap::with_capacity(snap.items.len());
        for item in &mut snap.items {
            let exe = exe_cache.entry(item.pid).or_insert_with(|| {
                query_pid_live_identity(item.pid)
                    .map(|(_, path, _)| path)
                    .unwrap_or_default()
            });
            item.protected = is_sleep_blocker_protected(item.pid, &item.process_name, exe);
        }
        Ok(snap)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = HashMap::<u32, String>::new();
        Err(pick(
            "休眠拦截检测仅支持 macOS 平台",
            "Sleep blockers inspection is only supported on macOS",
        )
        .to_string())
    }
}

/// 按类别和关键词过滤休眠断言，PID 可匹配持有进程或发起进程。
pub fn filter_sleep_blockers<'a>(
    items: &'a [SleepBlockerItem],
    filter: SleepBlockerFilter,
    query: &str,
) -> Vec<&'a SleepBlockerItem> {
    let q = query.trim().to_lowercase();
    items
        .iter()
        .filter(|item| {
            if !filter.matches(item) {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            item.process_name.to_lowercase().contains(&q)
                || item.assertion_type.to_lowercase().contains(&q)
                || item.reason.to_lowercase().contains(&q)
                || item.pid.to_string().contains(&q)
                || item
                    .created_for_pid
                    .is_some_and(|pid| pid.to_string().contains(&q))
                || item
                    .details
                    .as_deref()
                    .is_some_and(|d| d.to_lowercase().contains(&q))
        })
        .collect()
}

fn clean_md(raw: &str) -> String {
    escape_markdown_cell(&sanitize_terminal_text(raw))
}

/// 生成中英双语休眠拦截与电源断言 Markdown 审计报告（完整转义表格内 `|` 与换行）。
pub fn format_sleep_blockers_markdown(snap: &SleepBlockersSnapshot, loc: Locale) -> String {
    let mut out = String::with_capacity(1024);
    let _ = writeln!(
        out,
        "{}\n",
        pick_for(
            loc,
            "# AppCycle 休眠拦截与电源断言审计报告",
            "# AppCycle Sleep Blockers & Power Assertions Report",
        )
    );
    let _ = writeln!(
        out,
        "- {}: {}",
        pick_for(loc, "导出时间", "Generated at"),
        now_timestamp_label()
    );
    let _ = writeln!(
        out,
        "- {}: {} | {}: {} | {}: {}",
        pick_for(loc, "阻止系统休眠", "PreventSystemSleep"),
        snap.prevent_system_sleep_count,
        pick_for(loc, "阻止空闲休眠", "PreventUserIdleSystemSleep"),
        snap.prevent_user_idle_system_sleep_count,
        pick_for(loc, "阻止息屏", "PreventUserIdleDisplaySleep"),
        snap.prevent_user_idle_display_sleep_count,
    );
    let _ = writeln!(
        out,
        "- {}: {} ({})\n",
        pick_for(loc, "当前态势", "Overall Status"),
        if snap.system_sleep_blocked || snap.display_sleep_blocked {
            pick_for(loc, "存在活跃休眠拦截", "Sleep blockers active")
        } else {
            pick_for(
                loc,
                "无活跃休眠拦截，可正常休眠",
                "No active sleep blockers",
            )
        },
        match loc {
            Locale::ZhHans => format!("共 {} 条断言", snap.items.len()),
            Locale::En => format!("{} assertions", snap.items.len()),
        }
    );

    if snap.items.is_empty() {
        let _ = writeln!(
            out,
            "{}",
            pick_for(
                loc,
                "当前无活跃的进程级电源断言。",
                "No active process-level power assertions found.",
            )
        );
        return out;
    }

    let _ = writeln!(
        out,
        "{}",
        pick_for(
            loc,
            "| PID | 进程 | 类别 | 断言类型 | 持续时长 | 原因与详情 | 状态 |",
            "| PID | Process | Category | Assertion | Duration | Reason & Details | Status |",
        )
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- | --- |");

    for item in &snap.items {
        let mut reason_buf = item.reason.clone();
        if let Some(cpid) = item.created_for_pid {
            let tag = format!(
                " [{}{cpid}]",
                pick_for(loc, "代持 PID ", "Created for PID: ")
            );
            reason_buf.push_str(&tag);
        }
        if let Some(ref det) = item.details {
            reason_buf.push_str(" — ");
            reason_buf.push_str(det);
        }
        let status = if item.protected {
            pick_for(loc, "受保护", "Protected")
        } else {
            pick_for(loc, "可治理", "Actionable")
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | `{}` | {} | {} | {} |",
            item.pid,
            clean_md(&item.process_name),
            clean_md(item.category.label_for(loc)),
            clean_md(&item.assertion_type),
            clean_md(&item.duration_label),
            clean_md(&reason_buf),
            clean_md(status),
        );
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_PMSET_OUTPUT: &str = r#"2026-12-31 23:03:23 +0800 
Assertion status system-wide:
   BackgroundTask                 0
   PreventDiskIdle                1
   ApplePushServiceTask           0
   UserIsActive                   0
   PreventUserIdleDisplaySleep    1
   SoftwareUpdateTask             0
   PreventSystemSleep             1
   PreventSystemSleepSecurityIndicator 0
   ExternalMedia                  0
   PreventUserIdleSystemSleep     1
   NetworkClientActive            0
Listed by owning process:
   pid 392(mds): [0x00034759000b911c] 00:01:59 BackgroundTask named: "com.apple.metadata.mds.power"  
   pid 378(powerd): [0x0002fc9200019fc4] 05:21:03 PreventUserIdleSystemSleep named: "Powerd - Prevent sleep while display is on"  
   pid 87531(caffeinate): [0x0003212e00018928] 105:12:03 PreventUserIdleSystemSleep named: "caffeinate command-line tool"  
	Details: caffeinate asserting on behalf of Process ID 87528
	Created for PID: 87528. 
	Localized=THE CAFFEINATE TOOL IS PREVENTING SLEEP.
   pid 47309(Antigravity): [0x000304e60005a436] 04:45:30 NoDisplaySleepAssertion named: "Electron"  
   pid invalid(broken): [0x1] 00:01:00 PreventSystemSleep named: "skip me"
   pid 999(bad_time): [0x1] xx:yy:zz PreventSystemSleep named: "skip me too"
Kernel Assertions: 0x100=MAGICWAKE
   id=548  level=255 0x100=MAGICWAKE creat=2026/12/29 09:35  mod=2026/12/31 17:52 description=en0 owner=IOSkywalkNetworkBSDClient
"#;

    #[test]
    fn parses_real_pmset_assertions_with_metadata_sorting_and_malformed_skip() {
        let snap = parse_pmset_assertions(SAMPLE_PMSET_OUTPUT);
        assert!(snap.system_sleep_blocked);
        assert!(snap.display_sleep_blocked);
        assert_eq!(snap.prevent_system_sleep_count, 1);
        assert_eq!(snap.prevent_user_idle_system_sleep_count, 1);
        assert_eq!(snap.prevent_user_idle_display_sleep_count, 1);
        assert_eq!(snap.items.len(), 4);

        // Priority: SystemSleep (sorted by duration desc) -> DisplaySleep -> BackgroundTask
        assert_eq!(snap.items[0].pid, 87531);
        assert_eq!(snap.items[0].process_name, "caffeinate");
        assert_eq!(snap.items[0].category, SleepBlockerCategory::SystemSleep);
        assert_eq!(snap.items[0].duration_label, "105:12:03");
        assert_eq!(snap.items[0].duration_secs, 105 * 3600 + 12 * 60 + 3);
        assert_eq!(snap.items[0].reason, "caffeinate command-line tool");
        assert_eq!(
            snap.items[0].details.as_deref(),
            Some("caffeinate asserting on behalf of Process ID 87528")
        );
        assert_eq!(snap.items[0].created_for_pid, Some(87528));
        assert!(!snap.items[0].protected);

        assert_eq!(snap.items[1].pid, 378);
        assert_eq!(snap.items[1].process_name, "powerd");
        assert!(snap.items[1].protected);

        assert_eq!(snap.items[2].pid, 47309);
        assert_eq!(snap.items[2].category, SleepBlockerCategory::DisplaySleep);
        assert!(!snap.items[2].protected);

        assert_eq!(snap.items[3].pid, 392);
        assert_eq!(snap.items[3].category, SleepBlockerCategory::BackgroundTask);
        assert!(snap.items[3].protected);
    }

    #[test]
    fn parses_process_names_with_spaces_parentheses_and_other_categories() {
        let raw = r#"Assertion status system-wide:
   PreventSystemSleep             0
   PreventUserIdleSystemSleep     0
   PreventUserIdleDisplaySleep    0
Listed by owning process:
   pid 4210(Google Chrome Helper (Renderer)): [0x0001] 00:08:15 PreventDiskIdle named: "Disk sync"
   pid 5100(Custom Tool): [0x0002] 00:00:45 CustomUnknownAssertion named: "Wake check"
"#;
        let snap = parse_pmset_assertions(raw);
        assert!(!snap.system_sleep_blocked);
        assert!(!snap.display_sleep_blocked);
        assert_eq!(snap.items.len(), 2);
        assert_eq!(
            snap.items[0].process_name,
            "Google Chrome Helper (Renderer)"
        );
        assert_eq!(snap.items[0].category, SleepBlockerCategory::DiskOrNetwork);
        assert_eq!(snap.items[1].process_name, "Custom Tool");
        assert_eq!(snap.items[1].category, SleepBlockerCategory::Other);
    }

    #[test]
    fn bracketed_names_and_reasons_keep_their_own_assertion_metadata() {
        let raw = r#"Listed by owning process:
   pid 812(文件同步 [Beta] (Worker)): [0x0001] 02:01:03 PreventSystemSleep named: "Save [3] (phase): [0x005] 00:00:10 Backup"
      Details: archive [A]
      Created for PID: 731.
   pid 902(Broken [Beta]): [0x0002] 00:68:10 PreventSystemSleep named: "invalid (x): [0x2] 00:01:01 PreventSystemSleep"
      Details: unrelated
      Created for PID: 999.
   pid 913(Notifier (Mac): [123] (QA): [Stable]) :   [0x00af] 00:01:00 PreventUserIdleDisplaySleep named: "Show [ready]"
   pid 915(Broken): [] 00:01:00 PreventDiskIdle
   pid 916(Broken): [0x1 00:01:00 PreventDiskIdle
Kernel Assertions: none
"#;
        let snap = parse_pmset_assertions(raw);
        assert_eq!(snap.items.len(), 2);
        assert!(snap.system_sleep_blocked && snap.display_sleep_blocked);
        let matches = filter_sleep_blockers(&snap.items, SleepBlockerFilter::All, "[beta]");
        assert_eq!(matches.len(), 1);
        let worker = matches[0];
        assert_eq!(worker.process_name, "文件同步 [Beta] (Worker)");
        assert_eq!(worker.pid, 812);
        assert_eq!(worker.created_for_pid, Some(731));
        let origin = filter_sleep_blockers(&snap.items, SleepBlockerFilter::All, "731");
        assert_eq!(origin, matches);
        assert_eq!(worker.details.as_deref(), Some("archive [A]"));
        assert_eq!(worker.duration_secs, 7263);
        assert_eq!(worker.reason, "Save [3] (phase): [0x005] 00:00:10 Backup");
        assert_eq!(
            snap.items[1].process_name,
            "Notifier (Mac): [123] (QA): [Stable]"
        );
        assert_eq!(snap.items[1].reason, "Show [ready]");
        assert!(snap.items[1].details.is_none());
        assert_eq!(snap.items[1].created_for_pid, None);
        for loc in [Locale::En, Locale::ZhHans] {
            let md = format_sleep_blockers_markdown(&snap, loc);
            assert!(md.contains("文件同步 [Beta] (Worker)"));
            assert!(md.contains("Notifier (Mac): [123] (QA): [Stable]"));
            assert!(!md.contains("unrelated"));
        }
    }

    #[test]
    fn protects_critical_system_daemons_and_allows_user_apps() {
        assert!(is_sleep_blocker_protected(0, "kernel_task", ""));
        assert!(is_sleep_blocker_protected(1, "launchd", "/sbin/launchd"));
        assert!(is_sleep_blocker_protected(std::process::id(), "app", ""));
        for name in [
            "powerd",
            "WindowServer",
            "coreaudiod",
            "mds",
            "mds_stores",
            "backupd",
            "loginwindow",
            "kernel_task",
            "cloudd",
            "apsd",
            "bluetoothd",
            "runningboardd",
            "AppCycle",
        ] {
            assert!(
                is_sleep_blocker_protected(500, name, ""),
                "{name} should be protected"
            );
        }
        assert!(is_sleep_blocker_protected(
            400,
            "CustomHelper",
            "/System/Library/CoreServices/CustomHelper"
        ));
        assert!(!is_sleep_blocker_protected(
            87531,
            "caffeinate",
            "/usr/bin/caffeinate"
        ));
        assert!(!is_sleep_blocker_protected(
            47309,
            "Antigravity",
            "/Applications/Antigravity.app/Contents/MacOS/Electron"
        ));
    }

    #[test]
    fn filters_by_category_actionable_and_search_query() {
        let snap = parse_pmset_assertions(SAMPLE_PMSET_OUTPUT);
        assert_eq!(
            filter_sleep_blockers(&snap.items, SleepBlockerFilter::All, "").len(),
            4
        );
        let sys = filter_sleep_blockers(&snap.items, SleepBlockerFilter::SystemSleep, "");
        assert_eq!(sys.len(), 2);
        let disp = filter_sleep_blockers(&snap.items, SleepBlockerFilter::DisplaySleep, "");
        assert_eq!(disp.len(), 1);
        assert_eq!(disp[0].pid, 47309);
        let act = filter_sleep_blockers(&snap.items, SleepBlockerFilter::Actionable, "");
        assert_eq!(act.len(), 2);
        assert!(act.iter().all(|i| !i.protected));

        assert_eq!(
            filter_sleep_blockers(&snap.items, SleepBlockerFilter::All, "87528").len(),
            1
        );
        assert_eq!(
            filter_sleep_blockers(&snap.items, SleepBlockerFilter::All, "NoDisplaySleep").len(),
            1
        );
    }

    #[test]
    fn formats_markdown_report_and_escapes_table_cells() {
        let mut snap = parse_pmset_assertions(SAMPLE_PMSET_OUTPUT);
        snap.items[0].reason = "bad | pipe\nline2".to_string();
        let md_zh = format_sleep_blockers_markdown(&snap, Locale::ZhHans);
        assert!(md_zh.contains("休眠拦截"));
        assert!(md_zh.contains("阻止息屏") && md_zh.contains("代持 PID 87528"));
        assert_eq!(
            SleepBlockerFilter::DisplaySleep.label_for(Locale::ZhHans),
            "阻止息屏"
        );
        assert!(md_zh.contains("| PID |"));
        assert!(md_zh.contains(r"bad \| pipe line2"));

        let md_en = format_sleep_blockers_markdown(&snap, Locale::En);
        assert!(md_en.contains("Sleep Blockers"));
        assert!(md_en.contains(r"bad \| pipe line2"));

        let empty_md =
            format_sleep_blockers_markdown(&SleepBlockersSnapshot::default(), Locale::En);
        assert!(empty_md.contains("No active"));
    }
}
