use std::cmp::Reverse;
use std::path::Path;

use appcycle_core::AppEntry;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::models::format_size;
use appcycle_core::runtime::{AppFamilyUsage, ListeningPortItem};

use crate::app_view::NavSection;
use crate::i18n::{Locale, pick_for, runtime as i18n_rt};
use crate::runtime_actions::RuntimeSubTab;

use super::{PaletteAction, PaletteItem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PalettePrefixIntent {
    Freeze(String),
    Resume(String),
    RevealApp(String),
}

pub(crate) fn parse_prefix_intent(raw_query: &str) -> Option<PalettePrefixIntent> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (head, rest) = match trimmed.split_once(char::is_whitespace) {
        Some((h, r)) => (h, r.trim()),
        None => (trimmed, ""),
    };
    match head.to_ascii_lowercase().as_str() {
        "freeze" | "冻结" => Some(PalettePrefixIntent::Freeze(rest.to_string())),
        "resume" | "thaw" | "解冻" | "恢复" => {
            Some(PalettePrefixIntent::Resume(rest.to_string()))
        }
        "reveal" | "finder" | "定位" => Some(PalettePrefixIntent::RevealApp(rest.to_string())),
        _ => None,
    }
}

pub(crate) fn empty_runtime_snapshot_item(
    loc: Locale,
    sampling: bool,
    want_frozen: bool,
) -> PaletteItem {
    let title = if sampling {
        pick_for(
            loc,
            "正在采样进程家族快照，请稍候…",
            "Sampling process family snapshot, please wait…",
        )
    } else if want_frozen {
        pick_for(
            loc,
            "运行态快照尚未就绪，回车前往「运行监控」查看已冻结进程",
            "Runtime snapshot not ready; press Enter to inspect frozen processes",
        )
    } else {
        pick_for(
            loc,
            "运行态快照尚未就绪，回车前往「运行监控」立即采样",
            "Runtime snapshot not ready; press Enter to sample in Runtime",
        )
    };
    PaletteItem {
        title: title.to_string(),
        subtitle: pick_for(
            loc,
            "按回车切换到「运行监控」并刷新实时进程树",
            "Press Enter to open Runtime Monitor and refresh live process tree",
        )
        .to_string(),
        tag: pick_for(loc, "运行监控", "Runtime"),
        icon: None,
        action: PaletteAction::Navigate(NavSection::Runtime),
    }
}

pub(crate) fn build_freeze_or_resume_items(
    families: &[AppFamilyUsage],
    needle: &str,
    want_frozen: bool,
    loc: Locale,
) -> Vec<PaletteItem> {
    let n = needle.trim().to_lowercase();
    let mut matched: Vec<&AppFamilyUsage> = families
        .iter()
        .filter(|f| !f.is_protected && f.is_frozen() == want_frozen)
        .filter(|f| {
            n.is_empty()
                || f.display_name.to_lowercase().contains(&n)
                || f.bundle_id
                    .as_deref()
                    .is_some_and(|b| b.to_lowercase().contains(&n))
                || f.family_key.to_lowercase().contains(&n)
        })
        .collect();

    matched.sort_by(|a, b| {
        Reverse(a.total_footprint_bytes)
            .cmp(&Reverse(b.total_footprint_bytes))
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    if !want_frozen {
        matched.truncate(6);
    }

    let mut items: Vec<PaletteItem> = matched
        .into_iter()
        .map(|f| {
            let mem = format_size(f.total_footprint_bytes);
            let title = if want_frozen {
                match loc {
                    Locale::ZhHans => format!("解冻恢复 {}", f.display_name),
                    Locale::En => format!("Resume {}", f.display_name),
                }
            } else {
                match loc {
                    Locale::ZhHans => format!("冻结 {}", f.display_name),
                    Locale::En => format!("Freeze {}", f.display_name),
                }
            };
            let subtitle = match loc {
                Locale::ZhHans => {
                    if want_frozen {
                        if f.is_partially_frozen() {
                            format!(
                                "物理内存 {} · {} 个进程（已冻结 {}）",
                                mem, f.process_count, f.frozen_count
                            )
                        } else {
                            format!("物理内存 {} · {} 个进程（已暂停）", mem, f.process_count)
                        }
                    } else {
                        format!("物理内存 {} · {} 个进程", mem, f.process_count)
                    }
                }
                Locale::En => {
                    let proc_word = if f.process_count == 1 {
                        "process"
                    } else {
                        "processes"
                    };
                    if want_frozen {
                        format!(
                            "Memory {} · {} {} (paused)",
                            mem, f.process_count, proc_word
                        )
                    } else {
                        format!("Memory {} · {} {}", mem, f.process_count, proc_word)
                    }
                }
            };
            PaletteItem {
                title,
                subtitle,
                tag: if want_frozen {
                    pick_for(loc, "解冻", "Resume")
                } else {
                    pick_for(loc, "冻结", "Freeze")
                },
                icon: Some((f.icon_png_path.clone(), f.icon_text.clone(), f.icon_color)),
                action: PaletteAction::ToggleFreezeFamily {
                    family_key: f.family_key.clone(),
                },
            }
        })
        .collect();

    if items.is_empty() && want_frozen {
        let title = if n.is_empty() {
            pick_for(
                loc,
                "当前没有已冻结的应用进程家族",
                "No frozen app process families right now",
            )
            .to_string()
        } else {
            match loc {
                Locale::ZhHans => format!("未找到匹配“{}”的已冻结进程家族", needle.trim()),
                Locale::En => format!("No frozen process family matching \"{}\"", needle.trim()),
            }
        };
        items.push(PaletteItem {
            title,
            subtitle: pick_for(
                loc,
                "回车前往「运行监控」查看全部运行中与已冻结进程",
                "Press Enter to inspect running and frozen processes in Runtime",
            )
            .to_string(),
            tag: pick_for(loc, "运行监控", "Runtime"),
            icon: None,
            action: PaletteAction::Navigate(NavSection::Runtime),
        });
    }

    items
}

pub(crate) fn build_reveal_app_items(
    apps: &[AppEntry],
    needle: &str,
    loc: Locale,
) -> Vec<PaletteItem> {
    let n = needle.trim().to_lowercase();
    apps.iter()
        .filter(|app| {
            n.is_empty()
                || app.name.to_lowercase().contains(&n)
                || app.bundle_id.to_lowercase().contains(&n)
        })
        .take(6)
        .map(|app| {
            let title = match loc {
                Locale::ZhHans => format!("在 Finder 中定位 {}", app.name),
                Locale::En => format!("Reveal {} in Finder", app.name),
            };
            let short_path = shorten_home(Path::new(&app.path));
            let subtitle = if app.version.trim().is_empty() {
                short_path
            } else {
                format!("v{} · {}", app.version, short_path)
            };
            PaletteItem {
                title,
                subtitle,
                tag: pick_for(loc, "Finder 定位", "Finder"),
                icon: Some((
                    app.icon_png_path.clone(),
                    app.icon_text.clone(),
                    app.icon_color,
                )),
                action: PaletteAction::RevealAppInFinder {
                    path: app.path.clone(),
                    name: app.name.clone(),
                },
            }
        })
        .collect()
}

struct PowerCmdSpec {
    zh_title: &'static str,
    en_title: &'static str,
    zh_sub: &'static str,
    en_sub: &'static str,
    zh_tag: &'static str,
    en_tag: &'static str,
    keywords: &'static str,
}

impl PowerCmdSpec {
    fn matches_query(&self, q_lower: &str) -> bool {
        if q_lower.is_empty() {
            return true;
        }
        self.zh_title.to_lowercase().contains(q_lower)
            || self.en_title.to_lowercase().contains(q_lower)
            || self.zh_sub.to_lowercase().contains(q_lower)
            || self.en_sub.to_lowercase().contains(q_lower)
            || self.keywords.contains(q_lower)
    }
}

const POWER_CMD_SPECS: [PowerCmdSpec; 5] = [
    PowerCmdSpec {
        zh_title: "运行全机健康体检并复制报告",
        en_title: "Run System Doctor & Copy Report",
        zh_sub: "后台扫描磁盘、APFS 快照、内存与安全项并复制 Markdown 报告",
        en_sub: "Audit disk, APFS snapshots, memory, and security, then copy Markdown",
        zh_tag: "体检",
        en_tag: "Doctor",
        keywords: "doctor health report markdown 体检 健康检查 诊断 报告",
    },
    PowerCmdSpec {
        zh_title: "立即检查全部软件更新",
        en_title: "Check All Software Updates Now",
        zh_sub: "跳转到软件更新页并并发检测 Homebrew / App Store / Sparkle / 工具链",
        en_sub: "Open Updates and check Homebrew, App Store, Sparkle, and toolchains",
        zh_tag: "更新",
        en_tag: "Update",
        keywords: "check updates update upgrade brew mas sparkle toolchain 检查更新 更新 升级",
    },
    PowerCmdSpec {
        zh_title: "Universal 二进制批量瘦身",
        en_title: "Universal Binary Slimmer",
        zh_sub: "跳转到深度清理 → Universal 瘦身，剥离冗余架构切片释放磁盘",
        en_sub: "Open Cleanup -> Universal Slim to strip redundant binary slices",
        zh_tag: "瘦身",
        en_tag: "Slim",
        keywords: "slim universal macho arm64 x86_64 瘦身 二进制",
    },
    PowerCmdSpec {
        zh_title: "休眠拦截雷达",
        en_title: "Sleep Blockers Radar",
        zh_sub: "跳转到运行监控 → 休眠拦截，查看阻止系统休眠的进程断言",
        en_sub: "Open Runtime -> Sleep Blockers to inspect active sleep assertions",
        zh_tag: "休眠",
        en_tag: "Sleep",
        keywords: "sleep pmset caffeinate assertion blocker 休眠 拦截 唤醒",
    },
    PowerCmdSpec {
        zh_title: "全机健康体检工作台",
        en_title: "System Doctor Dashboard",
        zh_sub: "跳转到设置 → 健康体检，交互式诊断磁盘、内存、启动项与安全项",
        en_sub: "Open Settings -> System Doctor for interactive health diagnostics",
        zh_tag: "体检",
        en_tag: "Doctor",
        keywords: "doctor health audit checkup 体检 健康 诊断",
    },
];

pub(crate) fn build_port_items(
    ports: &[ListeningPortItem],
    q_raw: &str,
    loc: Locale,
) -> Vec<PaletteItem> {
    let q = q_raw.to_lowercase();
    let port_needle = q
        .strip_prefix(':')
        .or_else(|| q.strip_prefix("port "))
        .or_else(|| q.strip_prefix("端口 "))
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .or_else(|| {
            (q.len() >= 2 && q.len() <= 5 && q.chars().all(|c| c.is_ascii_digit()))
                .then_some(q.as_str())
        });
    let Some(p_digits) = port_needle else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for pt in ports
        .iter()
        .filter(|pt| pt.port.to_string().contains(p_digits))
        .take(6)
    {
        let addr_loc = pt
            .project_cwd
            .clone()
            .unwrap_or_else(|| pt.bind_addr.clone());
        if !pt.is_protected {
            items.push(PaletteItem {
                title: i18n_rt::palette_release_port_title(loc, pt.port, &pt.process_name, pt.pid),
                subtitle: format!("{} {} · {}", pt.protocol.label(), pt.bind_addr, addr_loc),
                tag: pick_for(loc, "端口查杀", "Kill Port"),
                icon: None,
                action: PaletteAction::ReleasePort {
                    port: pt.port,
                    pid: pt.pid,
                    start_tvsec: pt.start_tvsec,
                    exe_path: pt.exe_path.clone(),
                    proc_name: pt.process_name.clone(),
                    force: false,
                },
            });
        }
        items.push(PaletteItem {
            title: i18n_rt::palette_inspect_port_title(loc, pt.port, &pt.process_name),
            subtitle: i18n_rt::palette_inspect_port_sub(loc, pt.port),
            tag: pick_for(loc, "端口", "Port"),
            icon: None,
            action: PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, Some(pt.port.to_string())),
        });
    }
    if items.is_empty() && q_raw.starts_with(':') {
        items.push(PaletteItem {
            title: i18n_rt::palette_port_idle_title(loc, p_digits),
            subtitle: pick_for(
                loc,
                "回车前往「运行监控 -> 本地端口雷达」查看本机全部活跃端口",
                "Press Enter to view all active ports in Runtime -> Port Inspector",
            )
            .into(),
            tag: pick_for(loc, "空闲", "Idle"),
            icon: None,
            action: PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, None),
        });
    }
    items
}

pub(crate) fn match_power_global_commands(loc: Locale, query: &str) -> Vec<PaletteItem> {
    let q = query.trim().to_lowercase();
    let actions = [
        PaletteAction::RunDoctorCopyReport,
        PaletteAction::CheckUpdatesNow,
        PaletteAction::OpenUniversalSlim,
        PaletteAction::OpenRuntimeTab(RuntimeSubTab::SleepBlockers, None),
        PaletteAction::OpenSystemDoctor,
    ];
    POWER_CMD_SPECS
        .iter()
        .zip(actions)
        .filter(|(spec, _)| spec.matches_query(&q))
        .map(|(spec, action)| PaletteItem {
            title: pick_for(loc, spec.zh_title, spec.en_title).to_string(),
            subtitle: pick_for(loc, spec.zh_sub, spec.en_sub).to_string(),
            tag: pick_for(loc, spec.zh_tag, spec.en_tag),
            icon: None,
            action,
        })
        .collect()
}

fn global_command_actions() -> [PaletteAction; 20] {
    [
        PaletteAction::Rescan,
        PaletteAction::Navigate(NavSection::Discover),
        PaletteAction::Navigate(NavSection::Updates),
        PaletteAction::Navigate(NavSection::Cleanup),
        PaletteAction::Navigate(NavSection::Startup),
        PaletteAction::Navigate(NavSection::Runtime),
        PaletteAction::OpenRuntimeTab(RuntimeSubTab::Ports, None),
        PaletteAction::OpenRuntimeTab(RuntimeSubTab::Orphans, None),
        PaletteAction::OpenTrayPopover,
        PaletteAction::Navigate(NavSection::History),
        PaletteAction::Navigate(NavSection::Settings),
        PaletteAction::ToggleTheme,
        PaletteAction::OpenMigration,
        PaletteAction::OpenBrewHub,
        PaletteAction::OpenPurge,
        PaletteAction::OpenSpaceLens,
        PaletteAction::OpenExtensions,
        PaletteAction::OpenDefaultApps,
        PaletteAction::ToggleConsole,
        PaletteAction::OpenShortcuts,
    ]
}

fn evolution_command_actions() -> [PaletteAction; 4] {
    [
        PaletteAction::OpenLargeFiles,
        PaletteAction::OpenApfsSnapshots,
        PaletteAction::OpenStorageTrend,
        PaletteAction::OpenSecurityAudit,
    ]
}

/// 纯函数：按中英双语关键词检索内置全局命令，并依据 `loc` 渲染标题、副标题与分类标签。
pub(crate) fn match_global_commands(loc: Locale, query: &str) -> Vec<PaletteItem> {
    let q = query.trim().to_lowercase();
    i18n_rt::GLOBAL_CMD_TEXTS
        .iter()
        .zip(global_command_actions())
        .chain(
            crate::i18n::storage_trend::EVOLUTION_CMD_TEXTS
                .iter()
                .zip(evolution_command_actions()),
        )
        .filter(|(spec, _)| spec.matches_query(&q))
        .map(|(spec, action)| PaletteItem {
            title: spec.title(loc).to_string(),
            subtitle: spec.subtitle(loc).to_string(),
            tag: spec.tag(loc),
            icon: None,
            action,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_cjk(s: &str) -> bool {
        s.chars().any(|c| {
            ('\u{4E00}'..='\u{9FFF}').contains(&c) || ('\u{3400}'..='\u{4DBF}').contains(&c)
        })
    }

    fn make_family(
        key: &str,
        name: &str,
        bundle_id: Option<&str>,
        footprint_mb: u64,
        proc_count: usize,
        frozen_count: usize,
        is_protected: bool,
    ) -> AppFamilyUsage {
        AppFamilyUsage {
            family_key: key.to_string(),
            display_name: name.to_string(),
            app_id: Some(1),
            bundle_id: bundle_id.map(str::to_string),
            app_path: Some(format!("/Applications/{name}.app")),
            icon_png_path: None,
            icon_text: "AP".to_string(),
            icon_color: 0x3b82f6,
            lead_pid: 1000,
            total_footprint_bytes: footprint_mb * 1024 * 1024,
            total_cpu_pct: 12.5,
            process_count: proc_count,
            frozen_count,
            has_rosetta: false,
            is_protected,
            is_user_owned: true,
            members: Vec::new(),
        }
    }

    fn make_app(id: usize, name: &str, bundle_id: &str, path: &str, version: &str) -> AppEntry {
        AppEntry {
            id,
            name: name.to_string(),
            icon_text: "AP".to_string(),
            icon_color: 0x3b82f6,
            icon_png_path: None,
            bundle_id: bundle_id.to_string(),
            version: version.to_string(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: appcycle_core::AppSource::Manual,
            arch: appcycle_core::Arch::Arm64,
            signed_by: String::new(),
            path: path.to_string(),
            binary_size_bytes: 0,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    #[test]
    fn parse_prefix_intent_handles_bilingual_prefixes_case_and_whitespace() {
        assert_eq!(
            parse_prefix_intent("freeze"),
            Some(PalettePrefixIntent::Freeze(String::new()))
        );
        assert_eq!(
            parse_prefix_intent("  FREEZE   chrome  "),
            Some(PalettePrefixIntent::Freeze("chrome".to_string()))
        );
        assert_eq!(
            parse_prefix_intent("冻结"),
            Some(PalettePrefixIntent::Freeze(String::new()))
        );
        assert_eq!(
            parse_prefix_intent("冻结 微信 "),
            Some(PalettePrefixIntent::Freeze("微信".to_string()))
        );

        assert_eq!(
            parse_prefix_intent("resume"),
            Some(PalettePrefixIntent::Resume(String::new()))
        );
        assert_eq!(
            parse_prefix_intent("Thaw  Docker"),
            Some(PalettePrefixIntent::Resume("Docker".to_string()))
        );
        assert_eq!(
            parse_prefix_intent("解冻 "),
            Some(PalettePrefixIntent::Resume(String::new()))
        );
        assert_eq!(
            parse_prefix_intent("恢复 vscode"),
            Some(PalettePrefixIntent::Resume("vscode".to_string()))
        );

        assert_eq!(
            parse_prefix_intent("reveal Safari"),
            Some(PalettePrefixIntent::RevealApp("Safari".to_string()))
        );
        assert_eq!(
            parse_prefix_intent("  Finder   com.apple.Safari "),
            Some(PalettePrefixIntent::RevealApp(
                "com.apple.Safari".to_string()
            ))
        );
        assert_eq!(
            parse_prefix_intent("定位"),
            Some(PalettePrefixIntent::RevealApp(String::new()))
        );

        assert_eq!(parse_prefix_intent(""), None);
        assert_eq!(parse_prefix_intent("   "), None);
        assert_eq!(parse_prefix_intent("freezer"), None);
        assert_eq!(parse_prefix_intent(":3000"), None);
    }

    #[test]
    fn build_freeze_or_resume_items_skips_protected_filters_state_and_limits_top6() {
        let mut families = vec![
            make_family(
                "sys-finder",
                "Finder",
                Some("com.apple.finder"),
                9999,
                3,
                0,
                true,
            ),
            make_family(
                "sys-frozen",
                "WindowServer",
                Some("com.apple.WindowServer"),
                8888,
                2,
                2,
                true,
            ),
            make_family(
                "frozen-slack",
                "Slack",
                Some("com.tinyspeck.slackmacgap"),
                450,
                5,
                5,
                false,
            ),
        ];
        for i in 1..=8 {
            families.push(make_family(
                &format!("app-{i}"),
                &format!("WorkerApp{i}"),
                Some(&format!("dev.worker.app{i}")),
                i as u64 * 100,
                i,
                0,
                false,
            ));
        }

        // 无参数 freeze：跳过 protected 与已冻结项，按内存降序返回 Top 6
        let freeze_top6 = build_freeze_or_resume_items(&families, "", false, Locale::En);
        assert_eq!(freeze_top6.len(), 6);
        assert!(freeze_top6.iter().all(|it| !it.title.contains("Finder")));
        assert!(freeze_top6.iter().all(|it| !it.title.contains("Slack")));
        assert!(freeze_top6[0].title.contains("WorkerApp8"));
        assert!(freeze_top6[5].title.contains("WorkerApp3"));
        assert!(!has_cjk(&freeze_top6[0].title));
        assert!(!has_cjk(&freeze_top6[0].subtitle));
        assert!(!has_cjk(freeze_top6[0].tag));

        // 关键词匹配受保护家族也不应出现在结果中
        let protected_attempt =
            build_freeze_or_resume_items(&families, "finder", false, Locale::ZhHans);
        assert!(protected_attempt.is_empty());

        // bundle_id 模糊匹配
        let by_bundle =
            build_freeze_or_resume_items(&families, "worker.app4", false, Locale::ZhHans);
        assert_eq!(by_bundle.len(), 1);
        assert!(matches!(
            &by_bundle[0].action,
            PaletteAction::ToggleFreezeFamily { family_key } if family_key == "app-4"
        ));

        // resume 仅列未受保护的已冻结家族
        let resume_all = build_freeze_or_resume_items(&families, "", true, Locale::ZhHans);
        assert_eq!(resume_all.len(), 1);
        assert!(resume_all[0].title.contains("Slack"));
        assert!(matches!(
            &resume_all[0].action,
            PaletteAction::ToggleFreezeFamily { family_key } if family_key == "frozen-slack"
        ));

        // resume 无匹配时给出清晰空状态提示项，回车跳转 Runtime
        let resume_empty = build_freeze_or_resume_items(&families, "nonexistent", true, Locale::En);
        assert_eq!(resume_empty.len(), 1);
        assert!(!has_cjk(&resume_empty[0].title));
        assert!(!has_cjk(&resume_empty[0].subtitle));
        assert!(matches!(
            resume_empty[0].action,
            PaletteAction::Navigate(NavSection::Runtime)
        ));
    }

    #[test]
    fn build_reveal_app_items_matches_name_or_bundle_and_caps_at_six() {
        let apps: Vec<AppEntry> = (1..=8)
            .map(|i| {
                make_app(
                    i,
                    &format!("DevTool {i}"),
                    &format!("io.dev.tool{i}"),
                    &format!("/Applications/DevTool {i}.app"),
                    &format!("1.{i}.0"),
                )
            })
            .collect();

        let all = build_reveal_app_items(&apps, "", Locale::En);
        assert_eq!(all.len(), 6);
        assert!(!has_cjk(&all[0].title));
        assert!(!has_cjk(&all[0].subtitle));
        assert!(all[0].subtitle.contains("v1.1.0"));
        assert!(all[0].subtitle.contains("/Applications/DevTool 1.app"));
        assert!(matches!(
            &all[0].action,
            PaletteAction::RevealAppInFinder { path, name }
                if path == "/Applications/DevTool 1.app" && name == "DevTool 1"
        ));

        let by_bundle = build_reveal_app_items(&apps, "io.dev.tool7", Locale::ZhHans);
        assert_eq!(by_bundle.len(), 1);
        assert!(by_bundle[0].title.contains("DevTool 7"));
    }

    #[test]
    fn match_power_global_commands_supports_bilingual_keywords_and_clean_english() {
        for loc in [Locale::ZhHans, Locale::En] {
            for kw in ["doctor", "health", "体检", "健康检查", "诊断"] {
                let hits = match_power_global_commands(loc, kw);
                assert!(
                    hits.iter()
                        .any(|i| matches!(i.action, PaletteAction::RunDoctorCopyReport)),
                    "keyword `{kw}` should match RunDoctorCopyReport in {loc:?}"
                );
            }
            for kw in ["check updates", "update", "检查更新", "升级"] {
                let hits = match_power_global_commands(loc, kw);
                assert!(
                    hits.iter()
                        .any(|i| matches!(i.action, PaletteAction::CheckUpdatesNow)),
                    "keyword `{kw}` should match CheckUpdatesNow in {loc:?}"
                );
            }
            for kw in ["slim", "universal", "arm64", "瘦身", "二进制"] {
                let hits = match_power_global_commands(loc, kw);
                assert!(
                    hits.iter()
                        .any(|i| matches!(i.action, PaletteAction::OpenUniversalSlim)),
                    "keyword `{kw}` should match OpenUniversalSlim in {loc:?}"
                );
            }
            for kw in ["sleep", "pmset", "caffeinate", "休眠", "拦截"] {
                let hits = match_power_global_commands(loc, kw);
                assert!(
                    hits.iter().any(|i| matches!(
                        i.action,
                        PaletteAction::OpenRuntimeTab(RuntimeSubTab::SleepBlockers, None)
                    )),
                    "keyword `{kw}` should match SleepBlockers in {loc:?}"
                );
            }
            for kw in ["doctor", "audit", "checkup", "体检", "诊断"] {
                let hits = match_power_global_commands(loc, kw);
                assert!(
                    hits.iter()
                        .any(|i| matches!(i.action, PaletteAction::OpenSystemDoctor)),
                    "keyword `{kw}` should match OpenSystemDoctor in {loc:?}"
                );
            }
        }

        let en_all = match_power_global_commands(Locale::En, "");
        assert_eq!(en_all.len(), 5);
        for item in en_all {
            assert!(!has_cjk(&item.title), "CJK in EN title: {}", item.title);
            assert!(
                !has_cjk(&item.subtitle),
                "CJK in EN subtitle: {}",
                item.subtitle
            );
            assert!(!has_cjk(item.tag), "CJK in EN tag: {}", item.tag);
        }
    }

    #[test]
    fn empty_runtime_snapshot_item_handles_sampling_and_locales() {
        for sampling in [false, true] {
            for want_frozen in [false, true] {
                let en = empty_runtime_snapshot_item(Locale::En, sampling, want_frozen);
                assert!(!has_cjk(&en.title));
                assert!(!has_cjk(&en.subtitle));
                assert!(!has_cjk(en.tag));
                assert!(matches!(
                    en.action,
                    PaletteAction::Navigate(NavSection::Runtime)
                ));

                let zh = empty_runtime_snapshot_item(Locale::ZhHans, sampling, want_frozen);
                assert!(!zh.title.is_empty());
                assert!(matches!(
                    zh.action,
                    PaletteAction::Navigate(NavSection::Runtime)
                ));
            }
        }
    }
}
