//! 无头批量清理规划、执行与双语 Markdown 报告生成（与 GPUI 完全解耦）。

use serde::Serialize;

use super::{
    is_messaging_cache, is_safe_cleanup_target, is_safe_for_auto_clean, matches_running_app,
};
use crate::fs_utils::escape_markdown_cell;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::{CleanupItem, CleanupKind, format_size};
use crate::plist_safe::sanitize_terminal_text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupPlanOptions {
    pub kinds: Vec<CleanupKind>,
    pub safe_only: bool,
    pub limit: usize,
}

impl Default for CleanupPlanOptions {
    fn default() -> Self {
        Self {
            kinds: Vec::new(),
            safe_only: true,
            limit: 50,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CleanupSkipReason {
    UnsafePath,
    RunningApp,
    NotAutoSafe,
    KindFiltered,
}

#[derive(Clone, Debug, Serialize)]
pub struct CleanupPlan {
    pub safe_only: bool,
    pub matched_count: usize,
    pub matched_bytes: u64,
    /// 按容量排序并限量后的目标体积，与实际提交给执行器的列表一致。
    pub target_bytes: u64,
    pub skipped_running_count: usize,
    pub skipped_unsafe_count: usize,
    pub skipped_policy_count: usize,
    pub targets: Vec<CleanupItem>,
}

impl CleanupPlan {
    /// 文本与 Markdown 共用本次执行范围，避免将所有匹配项都算成预计释放量。
    pub fn preview_scope(&self, loc: Locale) -> String {
        let matched = self.matched_count;
        let planned = self.targets.len();
        let size = format_size(self.target_bytes);
        match (loc, planned < matched) {
            (Locale::ZhHans, true) => {
                format!("命中 {matched} 项，本次 {planned} 项，预计释放 {size}")
            }
            (Locale::ZhHans, false) => format!("本次 {planned} 项，预计释放 {size}"),
            (Locale::En, true) => {
                format!("{matched} matched, {planned} planned, {size} reclaimable")
            }
            (Locale::En, false) => format!("{planned} planned, {size} reclaimable"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CleanupApplyReport {
    pub safe_only: bool,
    pub use_trash: bool,
    pub cleaned_count: usize,
    pub reclaimed_bytes: u64,
    pub errors: Vec<String>,
}

/// 将 CLI `--kind` 分类参数解析为 `CleanupKind`（大小写不敏感）。
pub fn parse_cleanup_kind_token(token: &str) -> Option<CleanupKind> {
    match token.trim().to_ascii_lowercase().as_str() {
        "cache" => Some(CleanupKind::Cache),
        "orphan" => Some(CleanupKind::Orphan),
        "installer" => Some(CleanupKind::Installer),
        "xcode" => Some(CleanupKind::Xcode),
        "container" => Some(CleanupKind::Container),
        "ai" | "ai-model" => Some(CleanupKind::AiModel),
        _ => None,
    }
}

/// 判定单个清理项是否进入本次清理计划，并返回具体的安全跳过原因。
pub fn classify_cleanup_item(
    item: &CleanupItem,
    running_apps: &[(String, String)],
    opts: &CleanupPlanOptions,
) -> Result<(), CleanupSkipReason> {
    if !opts.kinds.is_empty() && !opts.kinds.contains(&item.kind) {
        return Err(CleanupSkipReason::KindFiltered);
    }
    if !is_safe_cleanup_target(&item.path) {
        return Err(CleanupSkipReason::UnsafePath);
    }
    if matches_running_app(item, running_apps) {
        return Err(CleanupSkipReason::RunningApp);
    }
    if opts.safe_only && !is_safe_for_auto_clean(item, running_apps) {
        return Err(CleanupSkipReason::NotAutoSafe);
    }
    Ok(())
}

/// 按安全策略、分类筛选与容量降序生成无副作用清理预览计划。
pub fn build_cleanup_plan(
    items: &[CleanupItem],
    running_apps: &[(String, String)],
    opts: &CleanupPlanOptions,
) -> CleanupPlan {
    let mut skipped_running_count = 0usize;
    let mut skipped_unsafe_count = 0usize;
    let mut skipped_policy_count = 0usize;
    let mut matched = Vec::new();
    let mut matched_bytes = 0u64;

    for item in items {
        match classify_cleanup_item(item, running_apps, opts) {
            Ok(()) => {
                matched_bytes = matched_bytes.saturating_add(item.size_bytes);
                matched.push(item.clone());
            }
            Err(CleanupSkipReason::UnsafePath) => {
                skipped_unsafe_count += 1;
            }
            Err(CleanupSkipReason::RunningApp) => {
                skipped_running_count += 1;
            }
            Err(CleanupSkipReason::NotAutoSafe) => {
                skipped_policy_count += 1;
            }
            Err(CleanupSkipReason::KindFiltered) => {}
        }
    }

    matched.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.id.cmp(&b.id))
    });
    let matched_count = matched.len();
    matched.truncate(opts.limit);
    let target_bytes = matched
        .iter()
        .fold(0u64, |sum, item| sum.saturating_add(item.size_bytes));

    CleanupPlan {
        safe_only: opts.safe_only,
        matched_count,
        matched_bytes,
        target_bytes,
        skipped_running_count,
        skipped_unsafe_count,
        skipped_policy_count,
        targets: matched,
    }
}

/// 执行清理计划：逐条二次校验路径安全边界后调用 `remove_item`，绝不绕过核心安全护栏。
pub fn execute_cleanup_plan(plan: &CleanupPlan, use_trash: bool) -> CleanupApplyReport {
    let loc = current_locale();
    let mut cleaned_count = 0usize;
    let mut reclaimed_bytes = 0u64;
    let mut errors = Vec::new();

    for item in &plan.targets {
        if !is_safe_cleanup_target(&item.path) {
            let safe_path = sanitize_terminal_text(&item.path);
            errors.push(match loc {
                Locale::ZhHans => format!("安全拦截受保护或非法路径：{}", safe_path),
                Locale::En => format!("Blocked unsafe or protected cleanup path: {}", safe_path),
            });
            continue;
        }
        if plan.safe_only
            && (item.kind != CleanupKind::Cache || is_messaging_cache(&item.path, &item.name))
        {
            let safe_name = sanitize_terminal_text(&item.name);
            errors.push(match loc {
                Locale::ZhHans => format!("安全模式拦截高风险项：{}", safe_name),
                Locale::En => format!("Safe mode blocked non-auto-safe item: {}", safe_name),
            });
            continue;
        }
        match crate::trash::remove_item(&item.path, use_trash) {
            Ok(()) => {
                cleaned_count += 1;
                reclaimed_bytes = reclaimed_bytes.saturating_add(item.size_bytes);
            }
            Err(err) => {
                let safe_path = sanitize_terminal_text(&item.path);
                let safe_err = sanitize_terminal_text(&err);
                errors.push(format!("{}: {}", safe_path, safe_err));
            }
        }
    }

    CleanupApplyReport {
        safe_only: plan.safe_only,
        use_trash,
        cleaned_count,
        reclaimed_bytes,
        errors,
    }
}

fn md_cell(raw: &str) -> String {
    escape_markdown_cell(&sanitize_terminal_text(raw))
}

/// 生成中英双语 Markdown 清理预览清单（过滤控制字符并转义表格管道符）。
pub fn format_cleanup_plan_markdown(plan: &CleanupPlan, locale: Locale) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        locale,
        "# AppCycle 安全清理预览清单\n\n",
        "# AppCycle Safe Cleanup Preview\n\n",
    ));
    let mode_label = if plan.safe_only {
        pick_for(
            locale,
            "仅低风险自动安全缓存（默认保护模式）",
            "Safe auto-clean caches only (default protected mode)",
        )
    } else {
        pick_for(
            locale,
            "已开启 `--all` 扩展清理（仍拦截运行中应用与受保护路径）",
            "`--all` extended mode (running apps and protected paths still blocked)",
        )
    };
    let scope = plan.preview_scope(locale);
    match locale {
        Locale::ZhHans => {
            out.push_str(&format!("- 清理模式：{mode_label}\n"));
            out.push_str(&format!("- {scope}\n"));
            out.push_str(&format!(
                "- 安全跳过：运行中应用 {} 项 · 受保护路径 {} 项 · 安全策略跳过 {} 项\n\n",
                plan.skipped_running_count, plan.skipped_unsafe_count, plan.skipped_policy_count
            ));
        }
        Locale::En => {
            out.push_str(&format!("- Mode: {mode_label}\n"));
            out.push_str(&format!("- {scope}\n"));
            out.push_str(&format!(
                "- Skipped safely: {} running · {} unsafe · {} policy\n\n",
                plan.skipped_running_count, plan.skipped_unsafe_count, plan.skipped_policy_count
            ));
        }
    }

    if plan.targets.is_empty() {
        out.push_str(pick_for(
            locale,
            "当前筛选条件下无可清理条目。\n",
            "No cleanup targets matched the current filter.\n",
        ));
        return out;
    }

    out.push_str(pick_for(
        locale,
        "| # | 名称 | 分类 | 大小 | 时效 | 路径 |\n| --- | --- | --- | --- | --- | --- |\n",
        "| # | Name | Kind | Size | Age | Path |\n| --- | --- | --- | --- | --- | --- |\n",
    ));
    for (idx, item) in plan.targets.iter().enumerate() {
        let path_code = md_cell(&item.path).replace('`', "'");
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | `{}` |\n",
            idx + 1,
            md_cell(&item.name),
            md_cell(item.kind.label_for(locale)),
            format_size(item.size_bytes),
            md_cell(&item.age_label),
            path_code
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: usize, name: &str, path: &str, kind: CleanupKind, size_bytes: u64) -> CleanupItem {
        CleanupItem {
            id,
            name: name.to_string(),
            path: path.to_string(),
            kind,
            size_bytes,
            age_label: "Today".to_string(),
            selected: false,
        }
    }

    #[test]
    fn parse_cleanup_kind_token_accepts_all_documented_tokens_case_insensitively() {
        assert_eq!(parse_cleanup_kind_token("cache"), Some(CleanupKind::Cache));
        assert_eq!(
            parse_cleanup_kind_token(" CACHE "),
            Some(CleanupKind::Cache)
        );
        assert_eq!(
            parse_cleanup_kind_token("Orphan"),
            Some(CleanupKind::Orphan)
        );
        assert_eq!(
            parse_cleanup_kind_token("installer"),
            Some(CleanupKind::Installer)
        );
        assert_eq!(parse_cleanup_kind_token("Xcode"), Some(CleanupKind::Xcode));
        assert_eq!(
            parse_cleanup_kind_token("container"),
            Some(CleanupKind::Container)
        );
        assert_eq!(parse_cleanup_kind_token("ai"), Some(CleanupKind::AiModel));
        assert_eq!(
            parse_cleanup_kind_token("AI-Model"),
            Some(CleanupKind::AiModel)
        );
        assert_eq!(parse_cleanup_kind_token(""), None);
        assert_eq!(parse_cleanup_kind_token("unknown"), None);
    }

    #[test]
    fn build_cleanup_plan_safe_only_filters_risks_and_sorts_desc() {
        let items = vec![
            item(
                1,
                "Go Build",
                "~/Library/Caches/go-build",
                CleanupKind::Cache,
                100,
            ),
            item(
                2,
                "Running App",
                "~/Library/Caches/com.example.runner",
                CleanupKind::Cache,
                500,
            ),
            item(
                3,
                "Telegram",
                "~/Library/Caches/ru.keepcoder.Telegram",
                CleanupKind::Cache,
                400,
            ),
            item(
                4,
                "Old Orphan",
                "~/Library/Application Support/com.old.app",
                CleanupKind::Orphan,
                300,
            ),
            item(
                5,
                "Evil Path",
                "~/Library/Caches/../../etc/passwd",
                CleanupKind::Cache,
                999,
            ),
            item(
                6,
                "Pip Cache",
                "~/Library/Caches/pip",
                CleanupKind::Cache,
                250,
            ),
        ];
        let running = vec![("Runner".to_string(), "com.example.runner".to_string())];
        let plan = build_cleanup_plan(&items, &running, &CleanupPlanOptions::default());

        assert!(plan.safe_only);
        assert_eq!(plan.matched_count, 2);
        assert_eq!(plan.matched_bytes, 350);
        assert_eq!(plan.target_bytes, 350);
        assert_eq!(plan.skipped_running_count, 1);
        assert_eq!(plan.skipped_unsafe_count, 1);
        assert_eq!(plan.skipped_policy_count, 2);
        assert_eq!(plan.targets.len(), 2);
        assert_eq!(plan.targets[0].id, 6);
        assert_eq!(plan.targets[1].id, 1);
    }

    #[test]
    fn build_cleanup_plan_all_mode_respects_kinds_limit_and_still_blocks_unsafe_and_running() {
        let items = vec![
            item(
                1,
                "Installer A",
                "~/Downloads/a.dmg",
                CleanupKind::Installer,
                200,
            ),
            item(
                2,
                "Installer B",
                "~/Downloads/b.pkg",
                CleanupKind::Installer,
                600,
            ),
            item(
                3,
                "Orphan C",
                "~/Library/Application Support/com.old.c",
                CleanupKind::Orphan,
                400,
            ),
            item(
                4,
                "Running Cache",
                "~/Library/Caches/com.example.runner",
                CleanupKind::Cache,
                700,
            ),
            item(
                5,
                "Unsafe Installer",
                "/etc/passwd",
                CleanupKind::Installer,
                800,
            ),
        ];
        let running = vec![("Runner".to_string(), "com.example.runner".to_string())];
        let opts = CleanupPlanOptions {
            kinds: vec![CleanupKind::Installer, CleanupKind::Cache],
            safe_only: false,
            limit: 1,
        };
        let plan = build_cleanup_plan(&items, &running, &opts);

        assert!(!plan.safe_only);
        assert_eq!(plan.matched_count, 2);
        assert_eq!(plan.matched_bytes, 800);
        assert_eq!(plan.target_bytes, 600);
        let json = serde_json::to_value(&plan).expect("serialize plan");
        assert_eq!(json["matched_bytes"], 800);
        assert_eq!(json["target_bytes"], 600);
        let zh = format_cleanup_plan_markdown(&plan, Locale::ZhHans);
        assert!(zh.contains("命中 2 项") && zh.contains("本次 1 项"));
        assert!(zh.contains("预计释放 600 B") && !zh.contains("800 B"));
        let en = format_cleanup_plan_markdown(&plan, Locale::En);
        assert!(en.contains("2 matched") && en.contains("1 planned"));
        assert!(en.contains("600 B") && !en.contains("800 B"));
        assert_eq!(plan.skipped_running_count, 1);
        assert_eq!(plan.skipped_unsafe_count, 1);
        assert_eq!(plan.skipped_policy_count, 0);
        assert_eq!(plan.targets.len(), 1);
        assert_eq!(plan.targets[0].id, 2);
    }

    #[test]
    fn target_size_is_zero_for_empty_plans_and_saturates_for_large_items() {
        let opts = CleanupPlanOptions::default();
        assert_eq!(build_cleanup_plan(&[], &[], &opts).target_bytes, 0);
        let items = [
            item(1, "A", "~/Library/Caches/a", CleanupKind::Cache, u64::MAX),
            item(2, "B", "~/Library/Caches/b", CleanupKind::Cache, 500),
        ];
        let plan = build_cleanup_plan(&items, &[], &opts);
        assert_eq!(plan.targets.len(), 2);
        assert_eq!(plan.target_bytes, u64::MAX);
        assert_eq!(plan.matched_bytes, u64::MAX);
    }

    #[test]
    fn execute_cleanup_plan_blocks_unsafe_paths_and_removes_safe_temp_cache() {
        let unsafe_plan = CleanupPlan {
            safe_only: false,
            matched_count: 1,
            matched_bytes: 10,
            target_bytes: 10,
            skipped_running_count: 0,
            skipped_unsafe_count: 0,
            skipped_policy_count: 0,
            targets: vec![item(1, "Bad", "/etc/hosts", CleanupKind::Cache, 10)],
        };
        let blocked = execute_cleanup_plan(&unsafe_plan, true);
        assert_eq!(blocked.cleaned_count, 0);
        assert_eq!(blocked.reclaimed_bytes, 0);
        assert_eq!(blocked.errors.len(), 1);

        if let Some(home) = crate::fs_utils::home_dir() {
            let cache_root = home.join("Library/Caches");
            if std::fs::create_dir_all(&cache_root).is_ok() {
                let test_dir =
                    cache_root.join(format!("appcycle-batch-test-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&test_dir);
                if std::fs::create_dir_all(&test_dir).is_ok() {
                    let payload = test_dir.join("dummy.bin");
                    std::fs::write(&payload, b"hello").expect("write dummy");
                    let short_path = crate::fs_utils::shorten_home(&test_dir);
                    let safe_plan = CleanupPlan {
                        safe_only: true,
                        matched_count: 1,
                        matched_bytes: 5,
                        target_bytes: 5,
                        skipped_running_count: 0,
                        skipped_unsafe_count: 0,
                        skipped_policy_count: 0,
                        targets: vec![item(2, "Test Cache", &short_path, CleanupKind::Cache, 5)],
                    };
                    let report = execute_cleanup_plan(&safe_plan, false);
                    let _ = std::fs::remove_dir_all(&test_dir);
                    assert_eq!(report.cleaned_count, 1);
                    assert_eq!(report.reclaimed_bytes, 5);
                    assert!(report.errors.is_empty());
                    assert!(!test_dir.exists());
                }
            }
        }
    }

    #[test]
    fn format_cleanup_plan_markdown_escapes_special_chars_in_both_locales() {
        let empty_plan = CleanupPlan {
            safe_only: true,
            matched_count: 0,
            matched_bytes: 0,
            target_bytes: 0,
            skipped_running_count: 1,
            skipped_unsafe_count: 0,
            skipped_policy_count: 2,
            targets: Vec::new(),
        };
        let empty_zh = format_cleanup_plan_markdown(&empty_plan, Locale::ZhHans);
        let empty_en = format_cleanup_plan_markdown(&empty_plan, Locale::En);
        assert!(empty_zh.contains("AppCycle"));
        assert!(empty_zh.contains("无可清理"));
        assert!(empty_en.contains("No cleanup targets"));

        let plan = CleanupPlan {
            safe_only: false,
            matched_count: 1,
            matched_bytes: 2048,
            target_bytes: 2048,
            skipped_running_count: 0,
            skipped_unsafe_count: 0,
            skipped_policy_count: 0,
            targets: vec![item(
                1,
                "Evil|Name\x1b[31m\nNext",
                "~/Library/Caches/test|dir`quote",
                CleanupKind::Cache,
                2048,
            )],
        };
        let md_zh = format_cleanup_plan_markdown(&plan, Locale::ZhHans);
        let md_en = format_cleanup_plan_markdown(&plan, Locale::En);
        assert!(md_zh.contains("Evil\\|Name Next"));
        assert!(md_en.contains("Evil\\|Name Next"));
        assert!(!md_zh.contains('\x1b'));
        assert!(md_en.contains("`~/Library/Caches/test\\|dir'quote`"));
    }
}
