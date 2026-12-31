use std::sync::atomic::{AtomicU8, Ordering};

use appcycle_core::AppEntry;
use appcycle_core::adopt::AdoptCandidate;
use appcycle_core::adopt::plan::{
    AdoptPlanSummary, AdoptStrategyFilter, format_adopt_brewfile, format_adopt_cli_command,
    format_adopt_plan_markdown, matches_adopt_filter,
};
use appcycle_core::process::copy_to_clipboard;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};

static ADOPT_STRATEGY_FILTER: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
static ADOPT_STRATEGY_FILTER_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(super) fn lock_adopt_strategy_filter_for_test() -> std::sync::MutexGuard<'static, ()> {
    ADOPT_STRATEGY_FILTER_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub(super) fn current_adopt_strategy_filter() -> AdoptStrategyFilter {
    AdoptStrategyFilter::from_u8(ADOPT_STRATEGY_FILTER.load(Ordering::Acquire))
}

pub(super) fn set_adopt_strategy_filter(filter: AdoptStrategyFilter) {
    ADOPT_STRATEGY_FILTER.store(filter.as_u8(), Ordering::Release);
}

pub(super) fn reset_adopt_strategy_filter() {
    set_adopt_strategy_filter(AdoptStrategyFilter::All);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AdoptExportKind {
    Brewfile,
    Cli,
    Markdown,
}

pub(super) fn build_adopt_export_payload(
    kind: AdoptExportKind,
    rows: &[(&AppEntry, &AdoptCandidate)],
    is_selected_scope: bool,
    loc: Locale,
) -> Result<(String, String), String> {
    if rows.is_empty() {
        return Err(pick_for(
            loc,
            "当前范围暂无可导出的可接管应用",
            "No adoptable apps in current export scope",
        )
        .to_string());
    }

    let scope_zh = if is_selected_scope {
        "已勾选"
    } else {
        "当前视图"
    };
    let scope_en = if is_selected_scope {
        "selected"
    } else {
        "filtered"
    };
    let count = rows.len();

    match kind {
        AdoptExportKind::Brewfile => {
            let content = format_adopt_brewfile(rows, loc);
            if !content.lines().any(|l| l.starts_with("cask \"")) {
                return Err(pick_for(
                    loc,
                    "当前范围缺少合法的 Cask Token，无法导出 Brewfile",
                    "No valid Cask tokens in current scope for Brewfile export",
                )
                .to_string());
            }
            let toast = match loc {
                Locale::ZhHans => {
                    format!("已复制 {} 项（{}）的 Brewfile 到剪贴板", count, scope_zh)
                }
                Locale::En => {
                    let noun = if count == 1 { "app" } else { "apps" };
                    format!(
                        "Copied Brewfile for {} {} {} to clipboard",
                        count, scope_en, noun
                    )
                }
            };
            Ok((content, toast))
        }
        AdoptExportKind::Cli => {
            let Some(cmd) = format_adopt_cli_command(rows) else {
                return Err(pick_for(
                    loc,
                    "当前范围缺少合法的 Cask Token，无法生成命令",
                    "No valid Cask tokens in current scope for CLI command",
                )
                .to_string());
            };
            let toast = match loc {
                Locale::ZhHans => {
                    format!("已复制 {} 项（{}）的接管命令到剪贴板", count, scope_zh)
                }
                Locale::En => {
                    let noun = if count == 1 { "app" } else { "apps" };
                    format!(
                        "Copied CLI command for {} {} {} to clipboard",
                        count, scope_en, noun
                    )
                }
            };
            Ok((cmd, toast))
        }
        AdoptExportKind::Markdown => {
            let md = format_adopt_plan_markdown(rows, loc);
            let toast = match loc {
                Locale::ZhHans => format!(
                    "已复制 {} 项（{}）的 Markdown 纳管清单到剪贴板",
                    count, scope_zh
                ),
                Locale::En => {
                    let noun = if count == 1 { "app" } else { "apps" };
                    format!(
                        "Copied Markdown plan for {} {} {} to clipboard",
                        count, scope_en, noun
                    )
                }
            };
            Ok((md, toast))
        }
    }
}

impl AppCycleView {
    pub(super) fn sorted_adopt_rows(&self) -> Vec<(&AppEntry, &AdoptCandidate)> {
        let mut rows: Vec<(&AppEntry, &AdoptCandidate)> = self
            .apps
            .iter()
            .filter_map(|a| self.adopt.candidates.get(&a.id).map(|c| (a, c)))
            .collect();
        rows.sort_by_key(|(a, c)| {
            (
                u8::from(c.is_downgrade),
                u8::from(a.running),
                a.name.to_lowercase(),
            )
        });
        rows
    }

    fn resolve_adopt_export_rows(&self) -> (Vec<(&AppEntry, &AdoptCandidate)>, bool) {
        let rows = self.sorted_adopt_rows();
        if !self.adopt.batch_selected.is_empty() {
            let selected = rows
                .into_iter()
                .filter(|(a, _)| self.adopt.batch_selected.contains(&a.id))
                .collect();
            return (selected, true);
        }
        let filter = current_adopt_strategy_filter();
        let visible = rows
            .into_iter()
            .filter(|(_, c)| matches_adopt_filter(c, filter))
            .collect();
        (visible, false)
    }

    fn copy_adopt_export(&mut self, kind: AdoptExportKind, cx: &mut Context<Self>) {
        let loc = current_locale();
        let (rows, is_selected_scope) = self.resolve_adopt_export_rows();
        match build_adopt_export_payload(kind, &rows, is_selected_scope, loc) {
            Ok((content, ok_toast)) => match copy_to_clipboard(&content) {
                Ok(()) => self.set_toast(ok_toast, cx),
                Err(err) => {
                    let msg = match loc {
                        Locale::ZhHans => format!("写入剪贴板失败：{}", err),
                        Locale::En => format!("Failed to write clipboard: {}", err),
                    };
                    self.set_toast(msg, cx);
                }
            },
            Err(err_toast) => self.set_toast(err_toast, cx),
        }
    }

    /// 渲染 4 枚策略快筛胶囊（全部 / 无损 / 有更新 / 降级预警）与运行中计数透视。
    pub(super) fn render_adopt_plan_filter_bar(
        &self,
        summary: AdoptPlanSummary,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        let active = current_adopt_strategy_filter();

        let pills: [(AdoptStrategyFilter, &'static str, String, usize); 4] = [
            (
                AdoptStrategyFilter::All,
                "adopt-filter-all",
                match loc {
                    Locale::ZhHans => format!("全部 ({})", summary.total),
                    Locale::En => format!("All ({})", summary.total),
                },
                summary.total,
            ),
            (
                AdoptStrategyFilter::Lossless,
                "adopt-filter-lossless",
                match loc {
                    Locale::ZhHans => format!("无损 ({})", summary.lossless),
                    Locale::En => format!("Lossless ({})", summary.lossless),
                },
                summary.lossless,
            ),
            (
                AdoptStrategyFilter::Upgrade,
                "adopt-filter-upgrade",
                match loc {
                    Locale::ZhHans => format!("有更新 ({})", summary.upgrade),
                    Locale::En => format!("Upgrade ({})", summary.upgrade),
                },
                summary.upgrade,
            ),
            (
                AdoptStrategyFilter::Downgrade,
                "adopt-filter-downgrade",
                match loc {
                    Locale::ZhHans => format!("降级预警 ({})", summary.downgrade),
                    Locale::En => format!("Downgrade ({})", summary.downgrade),
                },
                summary.downgrade,
            ),
        ];

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .children(pills.into_iter().map(|(filter, elem_id, label, _cnt)| {
                        let is_active = active == filter;
                        let (bg, border, fg) = match (filter, is_active) {
                            (AdoptStrategyFilter::All, true) => (p.accent, p.accent, rgb(0xffffff)),
                            (AdoptStrategyFilter::All, false) => {
                                (p.surface_elevated, p.border_strong, p.text_muted)
                            }
                            (AdoptStrategyFilter::Lossless, true) => {
                                (p.success, p.success, rgb(0xffffff))
                            }
                            (AdoptStrategyFilter::Lossless, false) => {
                                (p.success_soft, p.success, p.success)
                            }
                            (AdoptStrategyFilter::Upgrade, true) => {
                                (p.accent, p.accent, rgb(0xffffff))
                            }
                            (AdoptStrategyFilter::Upgrade, false) => {
                                (p.accent_soft, p.accent, p.accent_text)
                            }
                            (AdoptStrategyFilter::Downgrade, true) => {
                                (p.warning, p.warning, rgb(0x111216))
                            }
                            (AdoptStrategyFilter::Downgrade, false) => {
                                (p.warning_soft, p.warning, p.warning)
                            }
                        };
                        div()
                            .id(elem_id)
                            .cursor_pointer()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded_full()
                            .bg(bg)
                            .border_1()
                            .border_color(border)
                            .text_size(px(11.0))
                            .font_weight(if is_active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(fg)
                            .hover(|s| s.opacity(0.9))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                set_adopt_strategy_filter(filter);
                                cx.notify();
                            }))
                            .child(label)
                    })),
            )
            .when(summary.running > 0, |d| {
                let running_label = match loc {
                    Locale::ZhHans => format!("运行中 {}", summary.running),
                    Locale::En => format!("{} running", summary.running),
                };
                d.child(
                    div()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .bg(p.warning_soft)
                        .text_size(px(10.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.warning)
                        .child(running_label),
                )
            })
            .into_any_element()
    }

    /// 渲染策略筛选命中为空时的友好空态与「查看全部」重置按钮。
    pub(super) fn render_adopt_filter_empty_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        div()
            .py(px(22.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(p.text_muted)
                    .child(pick_for(
                        loc,
                        "当前策略筛选下暂无匹配应用",
                        "No apps match the selected strategy filter",
                    )),
            )
            .child(
                div()
                    .id("batch-adopt-reset-filter")
                    .cursor_pointer()
                    .whitespace_nowrap()
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .text_size(px(11.0))
                    .text_color(p.accent_text)
                    .on_click(cx.listener(|_, _, _, cx| {
                        reset_adopt_strategy_filter();
                        cx.notify();
                    }))
                    .child(pick_for(loc, "查看全部", "Show All")),
            )
            .into_any_element()
    }

    /// 渲染 Brewfile / CLI 命令 / Markdown 清单导出栏。
    pub(super) fn render_adopt_export_actions(
        &self,
        target_rows: &[(&AppEntry, &AdoptCandidate)],
        is_selected_scope: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        let count = target_rows.len();
        let has_targets = count > 0;

        let scope_label = match (loc, is_selected_scope) {
            (Locale::ZhHans, true) => format!("导出已选 ({})", count),
            (Locale::ZhHans, false) => format!("导出当前视图 ({})", count),
            (Locale::En, true) => format!("Export Selected ({})", count),
            (Locale::En, false) => format!("Export View ({})", count),
        };

        let buttons: [(&'static str, &'static str, AdoptExportKind); 3] = [
            (
                "batch-adopt-export-brewfile",
                pick_for(loc, "复制 Brewfile", "Copy Brewfile"),
                AdoptExportKind::Brewfile,
            ),
            (
                "batch-adopt-export-cli",
                pick_for(loc, "复制命令", "Copy CLI"),
                AdoptExportKind::Cli,
            ),
            (
                "batch-adopt-export-md",
                pick_for(loc, "复制清单", "Copy MD"),
                AdoptExportKind::Markdown,
            ),
        ];

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .px(px(10.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .text_size(px(11.0))
                    .text_color(if is_selected_scope {
                        p.accent_text
                    } else {
                        p.text_muted
                    })
                    .child(scope_label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .children(buttons.into_iter().map(|(id, label, kind)| {
                        div()
                            .id(id)
                            .cursor_pointer()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(if has_targets {
                                p.border_strong
                            } else {
                                p.border
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if has_targets { p.text } else { p.text_subtle })
                            .when(!has_targets, |d| d.opacity(0.6))
                            .hover(|s| s.border_color(p.accent).text_color(p.accent_text))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_adopt_export(kind, cx);
                            }))
                            .child(label)
                    })),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::{AppSource, Arch};

    fn sample_app(id: usize, name: &str, version: &str) -> AppEntry {
        AppEntry {
            id,
            name: name.into(),
            icon_text: "AP".into(),
            icon_color: 0x3b82f6,
            icon_png_path: None,
            bundle_id: format!("com.test.app{}", id),
            version: version.into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: "Developer ID".into(),
            path: format!("/Applications/{}.app", name),
            binary_size_bytes: 1024,
            last_opened_days: 0,
            last_opened_label: "Today".into(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    fn sample_cand(token: &str, ver: &str) -> AdoptCandidate {
        AdoptCandidate {
            token: token.into(),
            cask_name: token.into(),
            cask_version: ver.into(),
            homepage: None,
            expected_app_name: "App.app".into(),
            is_upgrade: false,
            is_downgrade: false,
            is_same_version: true,
        }
    }

    #[test]
    fn filter_atomic_state_transitions_and_resets() {
        let _guard = lock_adopt_strategy_filter_for_test();
        reset_adopt_strategy_filter();
        assert_eq!(current_adopt_strategy_filter(), AdoptStrategyFilter::All);

        set_adopt_strategy_filter(AdoptStrategyFilter::Upgrade);
        assert_eq!(
            current_adopt_strategy_filter(),
            AdoptStrategyFilter::Upgrade
        );

        reset_adopt_strategy_filter();
        assert_eq!(current_adopt_strategy_filter(), AdoptStrategyFilter::All);
    }

    #[test]
    fn export_payload_handles_empty_invalid_and_selected_vs_filtered_scope() {
        let empty_err =
            build_adopt_export_payload(AdoptExportKind::Brewfile, &[], false, Locale::En)
                .unwrap_err();
        assert!(empty_err.contains("No adoptable apps"));

        let a1 = sample_app(1, "Raycast", "1.85.0");
        let c1 = sample_cand("raycast", "1.85.0");
        let rows = vec![(&a1, &c1)];

        let (bf, bf_toast) =
            build_adopt_export_payload(AdoptExportKind::Brewfile, &rows, true, Locale::ZhHans)
                .unwrap();
        assert!(bf.contains("cask \"raycast\""));
        assert!(bf_toast.contains("1 项（已勾选）"));

        let (cli, cli_toast) =
            build_adopt_export_payload(AdoptExportKind::Cli, &rows, false, Locale::En).unwrap();
        assert_eq!(cli, "brew install --cask --adopt raycast");
        assert!(cli_toast.contains("1 filtered app"));

        let (md, md_toast) =
            build_adopt_export_payload(AdoptExportKind::Markdown, &rows, false, Locale::ZhHans)
                .unwrap();
        assert!(md.contains("| Raycast | `raycast` |"));
        assert!(md_toast.contains("1 项（当前视图）"));

        let bad_cand = sample_cand("--invalid", "1.0");
        let bad_rows = vec![(&a1, &bad_cand)];
        assert!(
            build_adopt_export_payload(AdoptExportKind::Cli, &bad_rows, true, Locale::ZhHans)
                .is_err()
        );
        assert!(
            build_adopt_export_payload(AdoptExportKind::Brewfile, &bad_rows, true, Locale::En)
                .is_err()
        );
    }
}
