use appcycle_core::history::clear_history;
use appcycle_core::{HistoryEntry, HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::ui::{badge, card, section_header};
use crate::views::roadmap_state::HistorySubTab;

impl AppCycleView {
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

        let update_cnt = self
            .history
            .iter()
            .filter(|e| e.kind == HistoryKind::Update)
            .count();
        let uninstall_cnt = self
            .history
            .iter()
            .filter(|e| e.kind == HistoryKind::Uninstall)
            .count();
        let clean_cnt = self
            .history
            .iter()
            .filter(|e| e.kind == HistoryKind::Clean)
            .count();

        let filtered: Vec<&HistoryEntry> = self
            .history
            .iter()
            .filter(|e| match self.history_filter {
                None => true,
                Some(HistoryKind::Config) => {
                    matches!(e.kind, HistoryKind::Config | HistoryKind::Install)
                }
                Some(k) => e.kind == k,
            })
            .collect();

        let other_cnt = self
            .history
            .iter()
            .filter(|e| matches!(e.kind, HistoryKind::Config | HistoryKind::Install))
            .count();
        let tab_label = |zh: &str, en: &str, cnt: usize| match loc {
            Locale::ZhHans => format!("{zh} ({cnt})"),
            Locale::En => format!("{en} ({cnt})"),
        };
        let tabs = [
            (None, tab_label("全部", "All", self.history.len())),
            (
                Some(HistoryKind::Update),
                tab_label("升级", "Updates", update_cnt),
            ),
            (
                Some(HistoryKind::Uninstall),
                tab_label("卸载", "Uninstalls", uninstall_cnt),
            ),
            (
                Some(HistoryKind::Clean),
                tab_label("清理", "Cleanups", clean_cnt),
            ),
            (
                Some(HistoryKind::Config),
                tab_label("其他", "Other", other_cnt),
            ),
        ];

        let clear_action = (!self.history.is_empty()).then(|| {
            div()
                .id("clear-history")
                .cursor_pointer()
                .px(px(12.0))
                .py(px(7.0))
                .rounded(px(8.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border_strong)
                .text_size(px(12.0))
                .text_color(p.text_muted)
                .hover(|s| s.bg(p.surface_hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.history.clear();
                    let _ = clear_history();
                    this.set_toast(
                        pick_for(
                            current_locale(),
                            "已清空操作记录",
                            "Activity history cleared",
                        ),
                        cx,
                    );
                }))
                .child(pick_for(loc, "清空记录", "Clear History"))
                .into_any_element()
        });

        let stat_tile = |label: &'static str, val: String, color: gpui::Rgba| {
            card(p)
                .flex_1()
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_subtle)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(color)
                        .child(val),
                )
        };

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(section_header(
                pick_for(loc, "操作记录", "Activity History"),
                pick_for(
                    loc,
                    "仅记录升级、卸载、清理等真实变更，自动过滤常规扫描噪音",
                    "Records real changes such as updates, uninstalls, and cleanups — routine scans are excluded",
                )
                .into(),
                clear_action,
                p,
            ))
            .child(self.render_history_sub_tabs(cx))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(stat_tile(
                        pick_for(loc, "升级次数", "Updates"),
                        update_cnt.to_string(),
                        p.success,
                    ))
                    .child(stat_tile(
                        pick_for(loc, "卸载次数", "Uninstalls"),
                        uninstall_cnt.to_string(),
                        p.danger,
                    ))
                    .child(stat_tile(
                        pick_for(loc, "清理次数", "Cleanups"),
                        clean_cnt.to_string(),
                        p.warning,
                    ))
                    .child(stat_tile(
                        pick_for(loc, "本次已释放", "Reclaimed (Session)"),
                        format_size(self.reclaimed_total_bytes),
                        p.accent_text,
                    )),
            )
            .child(div().flex().items_center().gap(px(6.0)).children(
                tabs.into_iter().enumerate().map(|(i, (k, label))| {
                    let active = self.history_filter == k;
                    div()
                        .id(("hist-tab", i))
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(999.0))
                        .bg(if active { p.accent_soft } else { p.surface })
                        .border_1()
                        .border_color(if active { p.accent } else { p.border })
                        .text_size(px(12.0))
                        .text_color(if active { p.accent_text } else { p.text_muted })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.history_filter = k;
                            cx.notify();
                        }))
                        .child(label)
                }),
            ))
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
                                d.child(
                                    div()
                                        .py(px(48.0))
                                        .flex()
                                        .justify_center()
                                        .text_size(px(13.0))
                                        .text_color(p.text_subtle)
                                        .child(pick_for(
                                            loc,
                                            "暂无真实变更记录 · 升级、卸载或清理后会自动记入",
                                            "No recorded changes yet · Updates, uninstalls, and cleanups appear here",
                                        )),
                                )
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
                                div()
                                    .p(px(12.0))
                                    .rounded(px(9.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(badge(entry.kind.label(), bg, fg))
                                            .child(
                                                div()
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
                                                            .text_color(p.text_subtle)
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
                                                    div()
                                                        .id(("hist-trash", idx))
                                                        .cursor_pointer()
                                                        .px(px(8.0))
                                                        .py(px(3.0))
                                                        .rounded(px(6.0))
                                                        .bg(p.surface)
                                                        .border_1()
                                                        .border_color(p.border)
                                                        .text_size(px(11.0))
                                                        .text_color(p.text_muted)
                                                        .hover(|s| s.border_color(p.accent))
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
                                                        }))
                                                        .child(pick_for(loc, "废纸篓", "Trash")),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(p.text_subtle)
                                                    .child(entry.timestamp.clone()),
                                            ),
                                    )
                            })),
                    ),
            )
            .into_any_element()
    }
}
