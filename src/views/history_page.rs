use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::history::query::filter_history_entries;
use appcycle_core::history::{
    export_history_report_to_downloads, format_history_entry_summary_for, format_history_markdown,
    load_history_checked, summarize_history,
};
use appcycle_core::i18n_refresh::relocalize_timestamp_label;
use appcycle_core::{HistoryEntry, HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card, section_header};
use crate::views::roadmap_state::HistorySubTab;

#[path = "history_page/query_bar.rs"]
mod query_bar;

fn history_header_btn(id: &'static str, label: &'static str, p: Palette) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(12.0))
        .text_color(p.text_muted)
        .hover(|s| s.bg(p.surface_hover))
        .child(label)
}

fn compact_row_btn(
    id: (&'static str, usize),
    label: &'static str,
    p: Palette,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .cursor_pointer()
        .whitespace_nowrap()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(11.0))
        .text_color(p.text_muted)
        .hover(|s| s.border_color(p.accent).text_color(p.text))
        .child(label)
}

fn format_copy_error(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("复制失败：{err}"),
        Locale::En => format!("Copy failed: {err}"),
    }
}

fn history_status(loc: Locale, limited: bool, empty: bool) -> &'static str {
    if !limited {
        pick_for(
            loc,
            "记录升级、卸载和清理等操作，不含常规扫描",
            "Updates, uninstalls and cleanups are recorded. Routine scans are excluded.",
        )
    } else if empty {
        pick_for(
            loc,
            "无法读取已有记录，原文件已保留",
            "Saved history is unavailable. The original file is unchanged.",
        )
    } else {
        pick_for(
            loc,
            "新增记录仅保存在本窗口，关闭前请先导出",
            "New changes are only in this window. Export them before closing.",
        )
    }
}

impl AppCycleView {
    pub(crate) fn load_window_history() -> (Vec<HistoryEntry>, bool) {
        match load_history_checked() {
            Ok(mut entries) => {
                entries.retain(|e| {
                    !e.title.starts_with("刷新本机快照") && e.title != "AppCycle Core 已启动"
                });
                (entries, false)
            }
            Err(_) => {
                let message = history_status(current_locale(), true, true);
                appcycle_core::console_log::append_console_log("History", message, true);
                (Vec::new(), true)
            }
        }
    }

    pub(crate) fn render_history_sub_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let tab = |id: &'static str, target: HistorySubTab, label: &'static str| {
            let active = self.roadmap.history_tab == target;
            div()
                .id(id)
                .cursor_pointer()
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .bg(if active { p.accent_soft } else { p.surface })
                .border_1()
                .border_color(if active { p.accent } else { p.border })
                .text_size(px(12.0))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { p.accent_text } else { p.text_muted })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.roadmap.history_tab = target;
                    if target == HistorySubTab::StorageTrend
                        && !this.roadmap.storage_trend.loaded_once
                    {
                        this.trigger_load_storage_trend(cx);
                    } else if target == HistorySubTab::Rollbacks
                        && !this.roadmap.rollback_vault.loaded_once
                    {
                        this.trigger_load_rollback_vault(cx);
                    }
                    cx.notify();
                }))
                .child(label)
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(tab(
                "hist-sub-activity",
                HistorySubTab::Activity,
                pick_for(loc, "操作记录", "Activity"),
            ))
            .child(tab(
                "hist-sub-trend",
                HistorySubTab::StorageTrend,
                pick_for(loc, "空间增长趋势", "Storage Trend"),
            ))
            .child(tab(
                "hist-sub-rollbacks",
                HistorySubTab::Rollbacks,
                pick_for(loc, "回滚快照", "Rollbacks"),
            ))
    }

    pub(crate) fn render_history_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        if self.roadmap.history_tab == HistorySubTab::StorageTrend {
            return div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    pick_for(loc, "操作记录与趋势", "Activity & Trends"),
                    pick_for(
                        loc,
                        "对比历史磁盘基线，定位近期体积极速膨胀的应用与新增/移除变更",
                        "Compare storage baselines over time to pinpoint ballooning apps and disk changes",
                    )
                    .into(),
                    None,
                    p,
                ))
                .child(self.render_history_sub_tabs(cx))
                .child(self.render_storage_trend_view(cx))
                .into_any_element();
        }
        if self.roadmap.history_tab == HistorySubTab::Rollbacks {
            return div()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(section_header(
                    pick_for(loc, "回滚保险箱", "Rollback Vault"),
                    pick_for(
                        loc,
                        "集中总览全机 APFS 更新快照，支持一键恢复旧版本与批量清理过期或孤儿快照",
                        "Inspect all APFS update rollback snapshots, restore prior versions, and prune redundant backups",
                    )
                    .into(),
                    None,
                    p,
                ))
                .child(self.render_history_sub_tabs(cx))
                .child(self.render_rollback_vault_view(cx))
                .into_any_element();
        }

        let summary = summarize_history(&self.history);
        let filter_opts = query_bar::current_history_filter_options(self.history_filter);
        let filtered: Vec<&HistoryEntry> = filter_history_entries(&self.history, &filter_opts);

        let tab_label = |zh: &str, en: &str, cnt: usize| match loc {
            Locale::ZhHans => format!("{zh} ({cnt})"),
            Locale::En => format!("{en} ({cnt})"),
        };
        let tabs = [
            (None, tab_label("全部", "All", summary.total_entries)),
            (
                Some(HistoryKind::Update),
                tab_label("升级", "Updates", summary.update_count),
            ),
            (
                Some(HistoryKind::Uninstall),
                tab_label("卸载", "Uninstalls", summary.uninstall_count),
            ),
            (
                Some(HistoryKind::Clean),
                tab_label("清理", "Cleanups", summary.clean_count),
            ),
            (
                Some(HistoryKind::Config),
                tab_label("其他", "Other", summary.other_count),
            ),
        ];

        let has_filtered = !filtered.is_empty();
        let header_actions = (!self.history.is_empty()).then(|| {
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when(has_filtered, |d| {
                    d.child(
                        history_header_btn(
                            "copy-history-md",
                            pick_for(loc, "复制 Markdown", "Copy Markdown"),
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let loc = current_locale();
                            let entries = query_bar::filtered_history_owned(
                                &this.history,
                                this.history_filter,
                            );
                            let md = format_history_markdown(&entries, loc);
                            match copy_text_to_clipboard(&md) {
                                Ok(()) => this.set_toast(
                                    pick_for(
                                        loc,
                                        "已复制 Markdown 审计报告",
                                        "Copied Markdown audit report",
                                    ),
                                    cx,
                                ),
                                Err(err) => this.set_toast(format_copy_error(loc, &err), cx),
                            }
                        })),
                    )
                    .child(
                        history_header_btn(
                            "export-history-json",
                            pick_for(loc, "导出 JSON", "Export JSON"),
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let loc = current_locale();
                            let entries = query_bar::filtered_history_owned(
                                &this.history,
                                this.history_filter,
                            );
                            match export_history_report_to_downloads(&entries, true, loc) {
                                Ok(path) => {
                                    let short = shorten_home(&path);
                                    this.set_toast(
                                        match loc {
                                            Locale::ZhHans => {
                                                format!("已导出审计 JSON：{short}")
                                            }
                                            Locale::En => {
                                                format!("Exported audit JSON: {short}")
                                            }
                                        },
                                        cx,
                                    );
                                }
                                Err(err) => this.set_toast(
                                    match loc {
                                        Locale::ZhHans => format!("导出失败：{err}"),
                                        Locale::En => format!("Export failed: {err}"),
                                    },
                                    cx,
                                ),
                            }
                        })),
                    )
                })
                .child(query_bar::render_clear_history_button(p, loc, cx))
                .into_any_element()
        });

        let stat_tile =
            |label: &'static str, val: String, sub: Option<String>, color: gpui::Rgba| {
                card(p)
                    .flex_1()
                    .p(px(13.0))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(color))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_muted)
                                    .child(label),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(21.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color)
                            .child(val),
                    )
                    .when_some(sub, |d, note| {
                        d.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_subtle)
                                .child(note),
                        )
                    })
            };

        let total_reclaimed = summary
            .total_reclaimed_bytes
            .max(self.reclaimed_total_bytes);
        let session_sub = (self.reclaimed_total_bytes > 0).then(|| match loc {
            Locale::ZhHans => format!("本次 +{}", format_size(self.reclaimed_total_bytes)),
            Locale::En => format!("Session +{}", format_size(self.reclaimed_total_bytes)),
        });

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                pick_for(loc, "操作记录", "Activity History"),
                history_status(loc, self.history_limited, self.history.is_empty()).into(),
                header_actions,
                p,
            ))
            .child(self.render_history_sub_tabs(cx))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(stat_tile(
                        pick_for(loc, "升级次数", "Updates"),
                        summary.update_count.to_string(),
                        None,
                        p.success,
                    ))
                    .child(stat_tile(
                        pick_for(loc, "卸载次数", "Uninstalls"),
                        summary.uninstall_count.to_string(),
                        None,
                        p.danger,
                    ))
                    .child(stat_tile(
                        pick_for(loc, "清理次数", "Cleanups"),
                        summary.clean_count.to_string(),
                        None,
                        p.warning,
                    ))
                    .child(stat_tile(
                        pick_for(loc, "累计已释放", "Total Reclaimed"),
                        format_size(total_reclaimed),
                        session_sub,
                        p.accent_text,
                    )),
            )
            .child(div().flex().items_center().gap(px(6.0)).children(
                tabs.into_iter().enumerate().map(|(i, (k, label))| {
                    let active = self.history_filter == k;
                    div()
                        .id(("hist-tab", i))
                        .cursor_pointer()
                        .whitespace_nowrap()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(999.0))
                        .bg(if active { p.accent_soft } else { p.surface })
                        .border_1()
                        .border_color(if active { p.accent } else { p.border_strong })
                        .text_size(px(12.0))
                        .text_color(if active { p.accent_text } else { p.text_muted })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.history_filter = k;
                            cx.notify();
                        }))
                        .child(label)
                }),
            ))
            .child(query_bar::render_history_secondary_bar(self, cx))
            .child(
                card(p)
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("history-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .when(filtered.is_empty(), |d| {
                                if self.history.is_empty() {
                                    d.child(
                                        div()
                                            .py(px(48.0))
                                            .flex()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .text_color(if self.history_limited {
                                                p.warning
                                            } else {
                                                p.text_subtle
                                            })
                                            .child(if self.history_limited {
                                                pick_for(
                                                    loc,
                                                    "请检查历史文件的格式、大小和读取权限",
                                                    "Check the history file format, size and read access.",
                                                )
                                            } else {
                                                pick_for(
                                                    loc,
                                                    "暂无操作记录",
                                                    "No recorded changes yet",
                                                )
                                            }),
                                    )
                                } else {
                                    d.child(
                                        div()
                                            .py(px(44.0))
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .text_color(p.text_subtle)
                                                    .child(pick_for(
                                                        loc,
                                                        "当前组合筛选下暂无匹配的操作记录",
                                                        "No activity records match the current filters",
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("hist-empty-reset-btn")
                                                    .cursor_pointer()
                                                    .whitespace_nowrap()
                                                    .px(px(12.0))
                                                    .py(px(6.0))
                                                    .rounded(px(8.0))
                                                    .bg(p.accent_soft)
                                                    .border_1()
                                                    .border_color(p.accent)
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.accent_text)
                                                    .hover(|s| s.bg(p.surface_hover))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        query_bar::reset_all_history_filters(
                                                            this, cx,
                                                        );
                                                    }))
                                                    .child(pick_for(
                                                        loc,
                                                        "重置筛选",
                                                        "Reset Filters",
                                                    )),
                                            ),
                                    )
                                }
                            })
                            .children(filtered.into_iter().enumerate().map(|(idx, entry)| {
                                let (bg, fg) = match entry.kind {
                                    HistoryKind::Install => (p.accent_soft, p.accent_text),
                                    HistoryKind::Update => (p.success_soft, p.success),
                                    HistoryKind::Uninstall => (p.danger_soft, p.danger),
                                    HistoryKind::Clean => (p.warning_soft, p.warning),
                                    HistoryKind::Config => (p.track, p.text_muted),
                                };
                                let detail_lower = entry.detail.to_lowercase();
                                let has_trash = entry.detail.contains("废纸篓")
                                    || detail_lower.contains("trash");
                                let is_perm = entry.detail.contains("永久删除")
                                    || detail_lower.contains("permanently");
                                let can_open_trash = matches!(
                                    entry.kind,
                                    HistoryKind::Clean | HistoryKind::Uninstall
                                ) && has_trash
                                    && !is_perm;
                                let copy_summary = format_history_entry_summary_for(entry, loc);
                                let display_timestamp =
                                    relocalize_timestamp_label(&entry.timestamp, loc);
                                div()
                                    .p(px(12.0))
                                    .rounded(px(9.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(|s| s.border_color(p.border_strong).bg(p.surface_hover))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(badge(entry.kind.label(), bg, fg))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(entry.title.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_muted)
                                                            .child(entry.detail.clone()),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .when_some(entry.delta_label.clone(), |d, delta| {
                                                let is_free = delta.starts_with('-');
                                                d.child(badge(
                                                    delta,
                                                    if is_free { p.success_soft } else { p.track },
                                                    if is_free { p.success } else { p.text_muted },
                                                ))
                                            })
                                            .when(can_open_trash, |d| {
                                                d.child(
                                                    compact_row_btn(
                                                        ("hist-trash", idx),
                                                        pick_for(loc, "废纸篓", "Trash"),
                                                        p,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if let Some(home) =
                                                            appcycle_core::fs_utils::home_dir()
                                                        {
                                                            let _ = std::process::Command::new(
                                                                "/usr/bin/open",
                                                            )
                                                            .arg("--")
                                                            .arg(home.join(".Trash"))
                                                            .status();
                                                        } else {
                                                            this.set_toast(
                                                                pick_for(
                                                                    current_locale(),
                                                                    "无法打开废纸篓",
                                                                    "Unable to open Trash",
                                                                ),
                                                                cx,
                                                            );
                                                        }
                                                    })),
                                                )
                                            })
                                            .child(
                                                compact_row_btn(
                                                    ("hist-copy", idx),
                                                    pick_for(loc, "复制", "Copy"),
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let loc = current_locale();
                                                    match copy_text_to_clipboard(&copy_summary) {
                                                        Ok(()) => this.set_toast(
                                                            pick_for(
                                                                loc,
                                                                "已复制操作摘要",
                                                                "Copied entry summary",
                                                            ),
                                                            cx,
                                                        ),
                                                        Err(err) => this.set_toast(
                                                            format_copy_error(loc, &err),
                                                            cx,
                                                        ),
                                                    }
                                                })),
                                            )
                                            .child(
                                                div()
                                                    .whitespace_nowrap()
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_subtle)
                                                    .child(display_timestamp),
                                            ),
                                    )
                            })),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::history::query::HistoryFilterOptions;

    fn mk_entry(kind: HistoryKind, title: &str) -> HistoryEntry {
        HistoryEntry {
            kind,
            title: title.to_string(),
            detail: "detail".to_string(),
            timestamp: "2026-12-31 12:00".to_string(),
            delta_label: None,
        }
    }

    #[test]
    fn history_status_distinguishes_read_failure_and_session_only_changes() {
        for loc in [Locale::ZhHans, Locale::En] {
            let unavailable = history_status(loc, true, true);
            let memory = history_status(loc, true, false);
            assert_ne!(unavailable, memory);
            assert!(unavailable.contains(pick_for(loc, "无法读取", "unavailable")));
            assert!(memory.contains(pick_for(loc, "本窗口", "this window")));
            assert_eq!(
                history_status(loc, false, true),
                history_status(loc, false, false)
            );
        }
    }

    #[test]
    fn test_history_filter_groups_config_and_install_under_other() {
        let entries = vec![
            mk_entry(HistoryKind::Update, "u"),
            mk_entry(HistoryKind::Uninstall, "x"),
            mk_entry(HistoryKind::Clean, "c"),
            mk_entry(HistoryKind::Config, "cfg"),
            mk_entry(HistoryKind::Install, "ins"),
        ];
        assert_eq!(
            filter_history_entries(&entries, &HistoryFilterOptions::default()).len(),
            5
        );
        assert_eq!(
            filter_history_entries(
                &entries,
                &HistoryFilterOptions {
                    kind: Some(HistoryKind::Clean),
                    ..HistoryFilterOptions::default()
                }
            )
            .into_iter()
            .map(|e| e.title.as_str())
            .collect::<Vec<_>>(),
            vec!["c"]
        );
        assert_eq!(
            filter_history_entries(
                &entries,
                &HistoryFilterOptions {
                    kind: Some(HistoryKind::Config),
                    ..HistoryFilterOptions::default()
                }
            )
            .into_iter()
            .map(|e| e.title.as_str())
            .collect::<Vec<_>>(),
            vec!["cfg", "ins"]
        );
    }
}
