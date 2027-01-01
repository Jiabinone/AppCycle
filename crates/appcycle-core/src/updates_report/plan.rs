use std::collections::HashSet;

use crate::i18n::{Locale, pick_for};
use crate::models::{AppEntry, AppSource, UpdateItem, UpdateSource};

/// 批量选择与升级规划的汇总结果。
#[derive(Clone, Debug, Default)]
pub struct SelectiveUpgradePlan {
    pub brew_items: Vec<UpdateItem>,
    pub toolchain_items: Vec<UpdateItem>,
    pub skipped_running: Vec<String>,
    pub skipped_unsupported: Vec<String>,
    pub total_runnable: usize,
}

/// 生成跨列表刷新与版本变更保持安全的勾选唯一键。
pub fn update_selection_key(item: &UpdateItem) -> String {
    // 其他来源在包名为空白时仍按应用名称勾选，进度键保留原格式。
    let blank = matches!(item.package_name.as_deref(), Some(pkg) if pkg.trim().is_empty());
    let key = if item.source != UpdateSource::Homebrew && blank {
        format!("{:?}:{}", item.source, item.name.trim().to_lowercase())
    } else {
        item.stable_key()
    };
    format!("{key}@{}", item.to_version.trim())
}

fn source_matches(update_source: UpdateSource, app_source: AppSource) -> bool {
    match update_source {
        UpdateSource::Homebrew => app_source == AppSource::Homebrew,
        UpdateSource::AppStore => app_source == AppSource::AppStore,
        UpdateSource::Sparkle => app_source == AppSource::Manual,
        UpdateSource::Toolchain | UpdateSource::All => false,
    }
}

/// 仅判断桌面应用的运行态，独立 Formula 和工具链不继承同名应用的状态。
pub fn is_update_app_running(item: &UpdateItem, apps: &[AppEntry]) -> bool {
    if matches!(item.source, UpdateSource::Toolchain | UpdateSource::All)
        || (item.source == UpdateSource::Homebrew && !item.is_cask)
    {
        return false;
    }

    if let Some(aid) = item.app_id
        && let Some(target) = apps.iter().find(|a| a.id == aid)
    {
        let bid = target.bundle_id.trim();
        if !bid.is_empty() {
            return target.running
                || apps.iter().any(|a| {
                    a.running
                        && !a.bundle_id.trim().is_empty()
                        && a.bundle_id.trim().eq_ignore_ascii_case(bid)
                });
        }
        return target.running;
    }

    if let Some(pkg) = item
        .package_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && apps.iter().any(|a| {
            a.running
                && !a.bundle_id.trim().is_empty()
                && a.bundle_id.trim().eq_ignore_ascii_case(pkg)
        })
    {
        return true;
    }

    let item_name = item.name.trim().to_lowercase();
    let item_pkg = item
        .package_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    apps.iter().any(|a| {
        if !a.running || !source_matches(item.source, a.source) {
            return false;
        }
        let app_name = a.name.trim().to_lowercase();
        if app_name.is_empty() {
            return false;
        }
        app_name == item_name || item_pkg.as_deref().is_some_and(|p| app_name == p)
    })
}

/// 判定该更新条目是否支持免交互串行批量升级（支持 Homebrew 与开发工具链）。
pub fn is_selective_batch_upgradable(item: &UpdateItem) -> bool {
    matches!(
        item.source,
        UpdateSource::Homebrew | UpdateSource::Toolchain
    )
}

/// 根据勾选集合、运行态与应用来源编排安全串行升级计划。
pub fn build_selective_upgrade_plan(
    items: &[UpdateItem],
    selected_keys: &HashSet<String>,
    apps: &[AppEntry],
    skip_running: bool,
) -> SelectiveUpgradePlan {
    let mut plan = SelectiveUpgradePlan::default();

    for item in items {
        let key = update_selection_key(item);
        if !selected_keys.contains(&key) {
            continue;
        }
        if !is_selective_batch_upgradable(item) {
            plan.skipped_unsupported.push(item.name.clone());
            continue;
        }
        if skip_running && is_update_app_running(item, apps) {
            plan.skipped_running.push(item.name.clone());
            continue;
        }
        match item.source {
            UpdateSource::Homebrew => plan.brew_items.push(item.clone()),
            UpdateSource::Toolchain => plan.toolchain_items.push(item.clone()),
            UpdateSource::AppStore | UpdateSource::Sparkle | UpdateSource::All => {
                plan.skipped_unsupported.push(item.name.clone());
            }
        }
    }

    plan.total_runnable = plan.brew_items.len() + plan.toolchain_items.len();
    plan
}

/// 一键收集当前列表中安全可批量升级项的稳定勾选键。
pub fn collect_safe_selectable_keys(
    items: &[UpdateItem],
    apps: &[AppEntry],
    skip_running: bool,
) -> HashSet<String> {
    items
        .iter()
        .filter(|item| {
            is_selective_batch_upgradable(item)
                && !(skip_running && is_update_app_running(item, apps))
        })
        .map(update_selection_key)
        .collect()
}

/// 生成跳过项（运行中应用与不支持批量升级来源）的双语提示文本。
pub fn format_skipped_notice(loc: Locale, plan: &SelectiveUpgradePlan) -> Option<String> {
    let mut parts = Vec::new();
    let sep = pick_for(loc, "、", ", ");
    if !plan.skipped_running.is_empty() {
        let names = plan.skipped_running.join(sep);
        parts.push(match loc {
            Locale::ZhHans => format!("已跳过运行中应用：{names}"),
            Locale::En => format!("Skipped running: {names}"),
        });
    }
    if !plan.skipped_unsupported.is_empty() {
        let names = plan.skipped_unsupported.join(sep);
        parts.push(match loc {
            Locale::ZhHans => format!("暂不支持批量升级：{names}"),
            Locale::En => format!("Unsupported for batch: {names}"),
        });
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(pick_for(loc, "；", "; ")))
    }
}

/// 生成定向批量升级完成后的双语 Toast 汇总文案。
pub fn format_batch_summary_toast(
    loc: Locale,
    ok_cnt: usize,
    fail_list: &[(String, String)],
    skipped_notice: Option<&str>,
) -> String {
    let base = if fail_list.is_empty() {
        match loc {
            Locale::ZhHans => format!("定向批量升级完成：已更新 {ok_cnt} 项"),
            Locale::En => format!("Selective batch complete: {ok_cnt} updated"),
        }
    } else {
        let (first_name, first_err) = &fail_list[0];
        match loc {
            Locale::ZhHans => format!(
                "定向批量升级完成：成功 {ok_cnt} 项，失败 {} 项（{first_name}：{first_err}）",
                fail_list.len()
            ),
            Locale::En => format!(
                "Selective batch finished: {ok_cnt} ok, {} failed ({first_name}: {first_err})",
                fail_list.len()
            ),
        }
    };
    match skipped_notice {
        Some(note) if !note.is_empty() => format!("{base} · {note}"),
        _ => base,
    }
}

/// 生成定向批量升级审计历史详情。
pub fn format_batch_history_detail(
    loc: Locale,
    succeeded: &[String],
    failed: &[(String, String)],
    skipped_notice: Option<&str>,
) -> String {
    let sep = pick_for(loc, "、", ", ");
    let mut parts = Vec::new();
    if !succeeded.is_empty() {
        parts.push(match loc {
            Locale::ZhHans => format!("已升级：{}", succeeded.join(sep)),
            Locale::En => format!("Upgraded: {}", succeeded.join(sep)),
        });
    }
    if !failed.is_empty() {
        let names: Vec<&str> = failed.iter().map(|(n, _)| n.as_str()).collect();
        parts.push(match loc {
            Locale::ZhHans => format!("失败：{}", names.join(sep)),
            Locale::En => format!("Failed: {}", names.join(sep)),
        });
    }
    if let Some(note) = skipped_notice
        && !note.is_empty()
    {
        parts.push(note.to_string());
    }
    parts.join(" · ")
}

/// 生成「跳过运行中」筛选胶囊文案。
pub fn format_skip_running_pill_label(loc: Locale, active: bool, hidden_count: usize) -> String {
    if active && hidden_count > 0 {
        match loc {
            Locale::ZhHans => format!("跳过运行中 ({hidden_count})"),
            Locale::En => format!("Skip Running ({hidden_count})"),
        }
    } else {
        pick_for(loc, "跳过运行中", "Skip Running").to_string()
    }
}

/// 生成多选批量操作条的左侧摘要文本。
pub fn format_batch_bar_summary(
    loc: Locale,
    selected_count: usize,
    plan: &SelectiveUpgradePlan,
) -> String {
    let skipped_count = plan.skipped_running.len() + plan.skipped_unsupported.len();
    if selected_count == 0 {
        pick_for(
            loc,
            "多选模式 · 勾选更新项进行批量升级或忽略",
            "Select Mode · Check updates to upgrade or ignore",
        )
        .to_string()
    } else if skipped_count > 0 {
        match loc {
            Locale::ZhHans => format!(
                "已选 {selected_count} 项（可批量升级 {} · 跳过 {skipped_count}）",
                plan.total_runnable
            ),
            Locale::En => format!(
                "{selected_count} selected ({} runnable · {skipped_count} skipped)",
                plan.total_runnable
            ),
        }
    } else {
        match loc {
            Locale::ZhHans => format!("已选中 {selected_count} 项"),
            Locale::En => format!("{selected_count} selected"),
        }
    }
}

/// 若开启「跳过运行中应用」，过滤运行中桌面应用并返回被隐藏的数量。
pub fn filter_running_updates(
    source_items: &[UpdateItem],
    apps: &[AppEntry],
    skip_running: bool,
) -> (Vec<UpdateItem>, usize) {
    if !skip_running {
        return (source_items.to_vec(), 0);
    }
    let mut visible = Vec::with_capacity(source_items.len());
    let mut hidden_count = 0usize;
    for item in source_items {
        if is_update_app_running(item, apps) {
            hidden_count += 1;
        } else {
            visible.push(item.clone());
        }
    }
    (visible, hidden_count)
}

/// 生成定向批量升级启动 Toast 文案。
pub fn format_selective_start_toast(
    loc: Locale,
    total: usize,
    skipped_notice: Option<&str>,
) -> String {
    match (skipped_notice, loc) {
        (Some(note), Locale::ZhHans) => format!("开始定向升级 {total} 项 · {note}"),
        (Some(note), Locale::En) => format!("Starting {total} upgrades · {note}"),
        (None, Locale::ZhHans) => format!("开始定向批量升级 {total} 项…"),
        (None, Locale::En) => format!("Starting selective upgrade for {total} items…"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Arch;

    fn make_app(
        id: usize,
        name: &str,
        bundle_id: &str,
        source: AppSource,
        running: bool,
    ) -> AppEntry {
        AppEntry {
            id,
            name: name.to_string(),
            icon_text: "A".into(),
            icon_color: 0x3b82f6,
            icon_png_path: None,
            bundle_id: bundle_id.to_string(),
            version: "1.0.0".into(),
            build_version: None,
            new_version: Some("1.1.0".into()),
            sparkle_feed: None,
            source,
            arch: Arch::Arm64,
            signed_by: "Developer ID".into(),
            path: format!("/Applications/{name}.app"),
            binary_size_bytes: 1024,
            last_opened_days: 0,
            last_opened_label: "Today".into(),
            running,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    fn make_update(
        id: usize,
        app_id: Option<usize>,
        name: &str,
        pkg: Option<&str>,
        source: UpdateSource,
        to_version: &str,
    ) -> UpdateItem {
        UpdateItem {
            id,
            app_id,
            name: name.to_string(),
            package_name: pkg.map(str::to_string),
            icon_text: "U".into(),
            icon_color: 0x3b82f6,
            from_version: "1.0.0".into(),
            to_version: to_version.to_string(),
            source,
            is_cask: source == UpdateSource::Homebrew,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: String::new(),
        }
    }

    #[test]
    fn selection_key_tracks_source_target_and_to_version() {
        let a = make_update(
            1,
            Some(10),
            "Ghostty",
            Some(" Ghostty "),
            UpdateSource::Homebrew,
            "1.2.0",
        );
        let b = make_update(
            99,
            None,
            "Ghostty",
            Some("ghostty"),
            UpdateSource::Homebrew,
            "1.2.0",
        );
        let c = make_update(
            1,
            Some(10),
            "Ghostty",
            Some("ghostty"),
            UpdateSource::Homebrew,
            "1.3.0",
        );
        let d = make_update(
            2,
            None,
            "Raycast",
            Some("   "),
            UpdateSource::Sparkle,
            "1.81.0",
        );

        assert_eq!(update_selection_key(&a), "Homebrew:cask:ghostty@1.2.0");
        assert_eq!(update_selection_key(&a), update_selection_key(&b));
        assert_ne!(update_selection_key(&a), update_selection_key(&c));
        assert_eq!(update_selection_key(&d), "Sparkle:raycast@1.81.0");
    }

    #[test]
    fn same_name_cask_and_formula_are_independently_selectable() {
        let source = UpdateSource::Homebrew;
        let cask = make_update(1, None, "Demo", Some("demo"), source, "2");
        let mut formula = cask.clone();
        formula.id = 2;
        formula.is_cask = false;
        assert_eq!(cask.stable_key(), "Homebrew:cask:demo");
        assert_eq!(formula.stable_key(), "Homebrew:formula:demo");
        for loc in [Locale::ZhHans, Locale::En] {
            assert_eq!(cask.source_label_for(loc), "Homebrew Cask");
            assert_eq!(formula.source_label_for(loc), "Homebrew Formula");
            let mut other = cask.clone();
            other.source = UpdateSource::Toolchain;
            assert_eq!(other.source_label_for(loc), other.source.label_for(loc));
        }
        let items = [cask, formula];
        let keys = collect_safe_selectable_keys(&items, &[], false);
        assert_eq!(keys.len(), 2);
        for item in &items {
            let selected = HashSet::from([update_selection_key(item)]);
            let plan = build_selective_upgrade_plan(&items, &selected, &[], false);
            assert_eq!(plan.total_runnable, 1);
            assert_eq!(plan.brew_items[0].is_cask, item.is_cask);
        }
        let mut changed = items[1].clone();
        changed.to_version = "3".into();
        assert_eq!(changed.stable_key(), items[1].stable_key());
        assert!(!keys.contains(&update_selection_key(&changed)));
    }

    #[test]
    fn running_match_prefers_bundle_id_then_same_source_name_case_insensitive_and_ignores_toolchain()
     {
        let apps = vec![
            make_app(
                1,
                "Ghostty",
                "com.mitchellh.ghostty",
                AppSource::Homebrew,
                false,
            ),
            make_app(
                2,
                "Ghostty Beta",
                "COM.MITCHELLH.GHOSTTY",
                AppSource::Manual,
                true,
            ),
            make_app(
                3,
                "Slack",
                "com.tinyspeck.slackmacgap",
                AppSource::AppStore,
                true,
            ),
            make_app(4, "Raycast", "com.raycast.macos", AppSource::Manual, true),
            make_app(5, "Ruff", "com.astral.ruff", AppSource::Manual, true),
        ];

        // 通过 app_id 关联的 bundle_id（忽略大小写）匹配到运行中副本
        let ghostty = make_update(
            1,
            Some(1),
            "Ghostty",
            Some("ghostty"),
            UpdateSource::Homebrew,
            "1.2.0",
        );
        assert!(is_update_app_running(&ghostty, &apps));

        // package_name 直接为 bundle_id（忽略大小写）
        let by_pkg_bid = make_update(
            2,
            None,
            "Ghostty Custom",
            Some("com.mitchellh.ghostty"),
            UpdateSource::Homebrew,
            "1.2.0",
        );
        assert!(is_update_app_running(&by_pkg_bid, &apps));

        // 不同源同名不误判：AppStore 的 Slack 在运行，Homebrew 同名未关联则不算
        let brew_slack = make_update(
            3,
            None,
            "slack",
            Some("slack"),
            UpdateSource::Homebrew,
            "4.40.0",
        );
        assert!(!is_update_app_running(&brew_slack, &apps));

        // 同源应用名（忽略大小写）匹配：Sparkle <-> Manual
        let raycast_sparkle =
            make_update(4, None, "raycast", None, UpdateSource::Sparkle, "1.81.0");
        assert!(is_update_app_running(&raycast_sparkle, &apps));

        // 工具链始终返回 false，即使存在同名运行中应用
        let ruff_tc = make_update(
            5,
            None,
            "Ruff",
            Some("uv:ruff"),
            UpdateSource::Toolchain,
            "0.9.0",
        );
        assert!(!is_update_app_running(&ruff_tc, &apps));
    }

    #[test]
    fn skip_running_keeps_formula_even_when_a_cask_has_the_same_name() {
        let apps = [make_app(
            7,
            "Demo",
            "org.demo.app",
            AppSource::Homebrew,
            true,
        )];
        let cask = make_update(1, None, "Demo", Some("demo"), UpdateSource::Homebrew, "2");
        let mut formula = cask.clone();
        formula.id = 2;
        formula.is_cask = false;
        formula.name = "demo (Formula)".into();
        let items = [cask, formula];
        let (visible, hidden) = filter_running_updates(&items, &apps, true);
        assert_eq!(hidden, 1);
        assert_eq!(visible.len(), 1);
        assert!(!visible[0].is_cask);
        let safe = collect_safe_selectable_keys(&items, &apps, true);
        assert_eq!(safe, HashSet::from([update_selection_key(&items[1])]));
        let all = collect_safe_selectable_keys(&items, &apps, false);
        let plan = build_selective_upgrade_plan(&items, &all, &apps, true);
        assert_eq!(plan.skipped_running, ["Demo"]);
        assert_eq!(plan.total_runnable, 1);
        assert!(!plan.brew_items[0].is_cask);

        let mut stale = items[1].clone();
        stale.package_name = Some("org.demo.app".into());
        assert!(!is_update_app_running(&stale, &apps));
        stale.app_id = Some(7);
        assert!(!is_update_app_running(&stale, &apps));
    }

    #[test]
    fn selective_plan_respects_skip_running_toggle() {
        let apps = vec![
            make_app(
                1,
                "Ghostty",
                "com.mitchellh.ghostty",
                AppSource::Homebrew,
                true,
            ),
            make_app(
                2,
                "iTerm2",
                "com.googlecode.iterm2",
                AppSource::Homebrew,
                false,
            ),
        ];
        let items = vec![
            make_update(
                1,
                Some(1),
                "Ghostty",
                Some("ghostty"),
                UpdateSource::Homebrew,
                "1.2.0",
            ),
            make_update(
                2,
                Some(2),
                "iTerm2",
                Some("iterm2"),
                UpdateSource::Homebrew,
                "3.5.10",
            ),
        ];
        let selected: HashSet<String> = items.iter().map(update_selection_key).collect();

        let plan_skip = build_selective_upgrade_plan(&items, &selected, &apps, true);
        assert_eq!(plan_skip.brew_items.len(), 1);
        assert_eq!(plan_skip.brew_items[0].name, "iTerm2");
        assert_eq!(plan_skip.skipped_running, vec!["Ghostty".to_string()]);
        assert!(plan_skip.skipped_unsupported.is_empty());
        assert_eq!(plan_skip.total_runnable, 1);

        let plan_allow = build_selective_upgrade_plan(&items, &selected, &apps, false);
        assert_eq!(plan_allow.brew_items.len(), 2);
        assert!(plan_allow.skipped_running.is_empty());
        assert_eq!(plan_allow.total_runnable, 2);
    }

    #[test]
    fn selective_plan_groups_homebrew_and_toolchain_and_marks_appstore_sparkle_unsupported() {
        let apps = vec![make_app(
            1,
            "OrbStack",
            "dev.kdrag0n.OrbStack",
            AppSource::Homebrew,
            false,
        )];
        let items = vec![
            make_update(
                1,
                Some(1),
                "OrbStack",
                Some("orbstack"),
                UpdateSource::Homebrew,
                "1.9.0",
            ),
            make_update(
                2,
                None,
                "Xcode",
                Some("497799835"),
                UpdateSource::AppStore,
                "16.2",
            ),
            make_update(3, None, "Raycast", None, UpdateSource::Sparkle, "1.85.0"),
            make_update(
                4,
                None,
                "stable (Rustup)",
                Some("rustup:stable"),
                UpdateSource::Toolchain,
                "1.85.0",
            ),
        ];
        let selected: HashSet<String> = items.iter().map(update_selection_key).collect();

        let plan = build_selective_upgrade_plan(&items, &selected, &apps, true);
        assert_eq!(plan.brew_items.len(), 1);
        assert_eq!(plan.brew_items[0].name, "OrbStack");
        assert_eq!(plan.toolchain_items.len(), 1);
        assert_eq!(plan.toolchain_items[0].name, "stable (Rustup)");
        assert_eq!(
            plan.skipped_unsupported,
            vec!["Xcode".to_string(), "Raycast".to_string()]
        );
        assert!(plan.skipped_running.is_empty());
        assert_eq!(plan.total_runnable, 2);
    }

    #[test]
    fn collect_safe_selectable_keys_filters_running_and_unsupported() {
        let apps = vec![
            make_app(
                1,
                "Ghostty",
                "com.mitchellh.ghostty",
                AppSource::Homebrew,
                true,
            ),
            make_app(2, "jq", "com.example.jq", AppSource::Homebrew, false),
        ];
        let items = vec![
            make_update(
                1,
                Some(1),
                "Ghostty",
                Some("ghostty"),
                UpdateSource::Homebrew,
                "1.2.0",
            ),
            make_update(
                2,
                Some(2),
                "jq",
                Some("jq"),
                UpdateSource::Homebrew,
                "1.7.1",
            ),
            make_update(
                3,
                None,
                "ripgrep (Cargo)",
                Some("cargo:ripgrep"),
                UpdateSource::Toolchain,
                "14.1.1",
            ),
            make_update(
                4,
                None,
                "Pages",
                Some("409201541"),
                UpdateSource::AppStore,
                "14.2",
            ),
            make_update(5, None, "Raycast", None, UpdateSource::Sparkle, "1.85.0"),
        ];

        let safe_skip = collect_safe_selectable_keys(&items, &apps, true);
        assert_eq!(safe_skip.len(), 2);
        assert!(safe_skip.contains(&update_selection_key(&items[1])));
        assert!(safe_skip.contains(&update_selection_key(&items[2])));
        assert!(!safe_skip.contains(&update_selection_key(&items[0])));

        let safe_all = collect_safe_selectable_keys(&items, &apps, false);
        assert_eq!(safe_all.len(), 3);
        assert!(safe_all.contains(&update_selection_key(&items[0])));
    }

    #[test]
    fn selective_plan_handles_empty_items_and_empty_selection() {
        let apps = vec![make_app(
            1,
            "OrbStack",
            "dev.kdrag0n.OrbStack",
            AppSource::Homebrew,
            false,
        )];
        let items = vec![make_update(
            1,
            Some(1),
            "OrbStack",
            Some("orbstack"),
            UpdateSource::Homebrew,
            "1.9.0",
        )];

        let selected = HashSet::from([update_selection_key(&items[0])]);
        let empty_items_plan = build_selective_upgrade_plan(&[], &selected, &apps, true);
        assert_eq!(empty_items_plan.total_runnable, 0);
        assert!(empty_items_plan.brew_items.is_empty());
        assert!(empty_items_plan.toolchain_items.is_empty());

        let empty_sel_plan = build_selective_upgrade_plan(&items, &HashSet::new(), &apps, true);
        assert_eq!(empty_sel_plan.total_runnable, 0);
        assert!(empty_sel_plan.skipped_running.is_empty());
        assert!(empty_sel_plan.skipped_unsupported.is_empty());

        assert!(collect_safe_selectable_keys(&[], &apps, true).is_empty());
    }

    #[test]
    fn skipped_notice_and_summary_toast_align_zh_and_en() {
        let plan = SelectiveUpgradePlan {
            brew_items: vec![],
            toolchain_items: vec![],
            skipped_running: vec!["Ghostty".into()],
            skipped_unsupported: vec!["Xcode".into()],
            total_runnable: 0,
        };
        let zh_note = format_skipped_notice(Locale::ZhHans, &plan).expect("zh note");
        assert!(zh_note.contains("已跳过运行中应用：Ghostty"));
        assert!(zh_note.contains("暂不支持批量升级：Xcode"));

        let en_note = format_skipped_notice(Locale::En, &plan).expect("en note");
        assert!(en_note.contains("Skipped running: Ghostty"));
        assert!(en_note.contains("Unsupported for batch: Xcode"));

        let toast_zh = format_batch_summary_toast(Locale::ZhHans, 2, &[], Some(&zh_note));
        assert!(toast_zh.contains("定向批量升级完成：已更新 2 项"));
        assert!(toast_zh.contains("Ghostty"));

        let detail_en = format_batch_history_detail(
            Locale::En,
            &["jq".into()],
            &[("ruff".into(), "timeout".into())],
            Some(&en_note),
        );
        assert!(detail_en.contains("Upgraded: jq"));
        assert!(detail_en.contains("Failed: ruff"));
        assert!(detail_en.contains("Skipped running: Ghostty"));
    }
}
