use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::scanner::bundle_anatomy::{
    BundleAnatomyReport, BundleFramework, format_bundle_anatomy_markdown,
    inspect_app_bundle_anatomy,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{AppEntry, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::current_locale;
use crate::theme::Palette;
use crate::ui::badge;

#[derive(Default)]
struct BundleAnatomyUiState {
    expanded_paths: HashSet<String>,
    loading_paths: HashSet<String>,
    reports: HashMap<String, Result<BundleAnatomyReport, String>>,
}

static ANATOMY_UI_STATE: OnceLock<Mutex<BundleAnatomyUiState>> = OnceLock::new();

fn with_ui_state<R>(f: impl FnOnce(&mut BundleAnatomyUiState) -> R) -> R {
    let lock = ANATOMY_UI_STATE.get_or_init(|| Mutex::new(BundleAnatomyUiState::default()));
    let mut guard = match lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

#[derive(Clone)]
struct AnatomyCardSnapshot {
    expanded: bool,
    loading: bool,
    report: Option<Result<BundleAnatomyReport, String>>,
}

fn read_card_snapshot(app_path: &str) -> AnatomyCardSnapshot {
    with_ui_state(|st| AnatomyCardSnapshot {
        expanded: st.expanded_paths.contains(app_path),
        loading: st.loading_paths.contains(app_path),
        report: st.reports.get(app_path).cloned(),
    })
}

fn section_color(idx: usize, p: Palette) -> Rgba {
    match idx % 6 {
        0 => p.accent,
        1 => p.success,
        2 => p.warning,
        3 => p.accent_text,
        4 => p.text_muted,
        _ => p.text_subtle,
    }
}

fn framework_badge_colors(fw: &BundleFramework, p: Palette) -> (Rgba, Rgba) {
    match fw {
        BundleFramework::Electron { .. } => (p.warning_soft, p.warning),
        BundleFramework::Native => (p.success_soft, p.success),
        _ => (p.accent_soft, p.accent_text),
    }
}

fn resolve_contents_reveal_path(app_path: &str) -> String {
    let contents = PathBuf::from(app_path).join("Contents");
    if contents.exists() {
        contents.to_string_lossy().to_string()
    } else {
        app_path.to_string()
    }
}

fn toggle_btn_label(loc: Locale, snap: &AnatomyCardSnapshot) -> &'static str {
    if snap.loading {
        pick_for(loc, "分析中…", "Inspecting…")
    } else if snap.expanded {
        pick_for(loc, "收起", "Collapse")
    } else if snap.report.is_some() {
        pick_for(loc, "展开", "Expand")
    } else {
        pick_for(loc, "透视分析", "Inspect")
    }
}

impl AppCycleView {
    pub(crate) fn toggle_or_inspect_bundle_anatomy(
        &mut self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) {
        let key = app.path.clone();
        let (should_fetch, is_loading) = with_ui_state(|st| {
            if st.expanded_paths.contains(&key) {
                st.expanded_paths.remove(&key);
                (false, st.loading_paths.contains(&key))
            } else {
                st.expanded_paths.insert(key.clone());
                let missing = !st.reports.contains_key(&key);
                let loading = st.loading_paths.contains(&key);
                (missing && !loading, loading)
            }
        });
        if should_fetch && !is_loading {
            self.trigger_inspect_bundle_anatomy(app, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn trigger_inspect_bundle_anatomy(
        &mut self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) {
        let key = app.path.clone();
        if key.trim().is_empty() {
            return;
        }
        let already_loading = with_ui_state(|st| {
            st.expanded_paths.insert(key.clone());
            if st.loading_paths.contains(&key) {
                true
            } else {
                st.loading_paths.insert(key.clone());
                false
            }
        });
        if already_loading {
            return;
        }
        cx.notify();

        let scan_path = PathBuf::from(&key);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { inspect_app_bundle_anatomy(&scan_path) })
                .await;
            with_ui_state(|st| {
                st.loading_paths.remove(&key);
                st.reports.insert(key, res);
            });
            let _ = this.update(cx, |_, cx| {
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn copy_bundle_anatomy_markdown(
        &mut self,
        app: &AppEntry,
        report: &BundleAnatomyReport,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        let md = format_bundle_anatomy_markdown(&app.name, &app.bundle_id, report, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("已复制「{}」应用包结构报告", app.name),
                    Locale::En => format!("Copied bundle anatomy report for {}", app.name),
                },
                cx,
            ),
            Err(e) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制失败：{}", e),
                    Locale::En => format!("Copy failed: {}", e),
                },
                cx,
            ),
        }
    }

    pub(crate) fn render_bundle_anatomy_card(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let snap = read_card_snapshot(&app.path);
        let app_for_toggle = app.clone();
        let app_for_rescan = app.clone();
        let app_for_copy = app.clone();
        let reveal_target = resolve_contents_reveal_path(&app.path);

        let cached_fw_badge = match &snap.report {
            Some(Ok(rep)) if !snap.expanded => {
                let (bg, fg) = framework_badge_colors(&rep.framework, p);
                Some((rep.framework.label_for(loc), bg, fg))
            }
            _ => None,
        };

        let mut card = div()
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(pick_for(
                                                loc,
                                                "应用包深度透视",
                                                "Bundle Anatomy",
                                            )),
                                    )
                                    .children(
                                        cached_fw_badge.map(|(lbl, bg, fg)| badge(lbl, bg, fg)),
                                    ),
                            )
                            .children((!snap.expanded).then(|| {
                                div()
                                    .text_size(px(10.0))
                                    .text_color(p.text_subtle)
                                    .child(pick_for(
                                        loc,
                                        "按需透视 .app 分区占用、运行框架与多语言包",
                                        "Inspect .app sections, runtime stack & localizations",
                                    ))
                            })),
                    )
                    .child(
                        div()
                            .id("btn-toggle-bundle-anatomy")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(7.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(11.0))
                            .text_color(p.text)
                            .whitespace_nowrap()
                            .hover(|s| s.bg(p.surface_hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_or_inspect_bundle_anatomy(&app_for_toggle, cx);
                            }))
                            .child(toggle_btn_label(loc, &snap)),
                    ),
            );

        if !snap.expanded {
            return card;
        }

        if snap.loading && snap.report.is_none() {
            return card.child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .child(pick_for(
                        loc,
                        "正在只读扫描应用包内部结构…",
                        "Scanning app bundle structure (read-only)…",
                    )),
            );
        }

        match snap.report {
            None => card,
            Some(Err(err_msg)) => card.child(
                div()
                    .p(px(9.0))
                    .rounded(px(8.0))
                    .bg(p.warning_soft)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.0))
                            .text_color(p.warning)
                            .child(err_msg),
                    )
                    .child(
                        div()
                            .id("btn-retry-bundle-anatomy")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(6.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(11.0))
                            .text_color(p.text)
                            .whitespace_nowrap()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_inspect_bundle_anatomy(&app_for_rescan, cx);
                            }))
                            .child(pick_for(loc, "重试", "Retry")),
                    ),
            ),
            Some(Ok(report)) => {
                let (fw_bg, fw_fg) = framework_badge_colors(&report.framework, p);
                let lproj_badge_text = if report.lproj_summary.total_count > 0 {
                    match loc {
                        Locale::ZhHans => format!(
                            "{} 个语言包 · {}",
                            report.lproj_summary.total_count,
                            format_size(report.lproj_summary.total_bytes)
                        ),
                        Locale::En => format!(
                            "{} locales · {}",
                            report.lproj_summary.total_count,
                            format_size(report.lproj_summary.total_bytes)
                        ),
                    }
                } else {
                    pick_for(loc, "无 .lproj 语言包", "No .lproj packs").to_string()
                };

                let report_for_copy = report.clone();
                let mut header_badges = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(badge(report.framework.label_for(loc), fw_bg, fw_fg))
                    .child(badge(
                        match loc {
                            Locale::ZhHans => {
                                format!(
                                    "{} · {} 个文件",
                                    format_size(report.total_bytes),
                                    report.total_files
                                )
                            }
                            Locale::En => {
                                format!(
                                    "{} · {} files",
                                    format_size(report.total_bytes),
                                    report.total_files
                                )
                            }
                        },
                        p.surface,
                        p.text_muted,
                    ))
                    .child(badge(lproj_badge_text, p.surface, p.text_muted));

                if report.truncated {
                    header_badges = header_badges.child(badge(
                        pick_for(loc, "已达安全遍历上限", "Scan limit reached"),
                        p.warning_soft,
                        p.warning,
                    ));
                }

                card = card.child(header_badges);

                if !report.sections.is_empty() {
                    let bar = div()
                        .w_full()
                        .h(px(8.0))
                        .rounded_full()
                        .bg(p.track)
                        .overflow_hidden()
                        .flex()
                        .children(
                            report
                                .sections
                                .iter()
                                .enumerate()
                                .filter(|(_, s)| s.ratio > 0.002)
                                .map(|(idx, sec)| {
                                    div()
                                        .h_full()
                                        .w(gpui::relative(sec.ratio.clamp(0.005, 1.0)))
                                        .bg(section_color(idx, p))
                                }),
                        );

                    let legend = div()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(10.0))
                        .gap_y(px(4.0))
                        .children(report.sections.iter().enumerate().map(|(idx, sec)| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .w(px(7.0))
                                        .h(px(7.0))
                                        .rounded_full()
                                        .bg(section_color(idx, p)),
                                )
                                .child(div().text_size(px(11.0)).text_color(p.text_muted).child(
                                    format!(
                                        "{} {} ({:.1}%)",
                                        sec.name,
                                        format_size(sec.bytes),
                                        sec.ratio * 100.0
                                    ),
                                ))
                        }));

                    card = card.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(bar)
                            .child(legend),
                    );
                }

                if !report.top_entries.is_empty() {
                    card = card.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_muted)
                                    .child(pick_for(
                                        loc,
                                        "Top 最大内部组件",
                                        "Top Largest Components",
                                    )),
                            )
                            .children(report.top_entries.iter().take(5).enumerate().map(
                                |(i, item)| {
                                    div()
                                        .id(("anatomy-heavy-item", i))
                                        .px(px(8.0))
                                        .py(px(5.0))
                                        .rounded(px(6.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .truncate()
                                                .text_size(px(11.0))
                                                .text_color(p.text)
                                                .child(item.relative_path.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(11.0))
                                                .text_color(p.text_muted)
                                                .child(format_size(item.bytes)),
                                        )
                                },
                            )),
                    );
                }

                if report.lproj_summary.non_en_zh_count > 0 {
                    card = card.child(
                        div()
                            .text_size(px(10.0))
                            .text_color(p.text_subtle)
                            .child(match loc {
                                Locale::ZhHans => format!(
                                    "含 {} 个非中/英文 .lproj 语言包（占 {}，仅只读统计以保护签名）",
                                    report.lproj_summary.non_en_zh_count,
                                    format_size(report.lproj_summary.non_en_zh_bytes)
                                ),
                                Locale::En => format!(
                                    "Includes {} non-EN/ZH .lproj packs ({}, read-only to preserve code signature)",
                                    report.lproj_summary.non_en_zh_count,
                                    format_size(report.lproj_summary.non_en_zh_bytes)
                                ),
                            }),
                    );
                }

                card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("btn-copy-bundle-anatomy")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .whitespace_nowrap()
                                .hover(|s| {
                                    s.bg(p.surface_hover)
                                        .border_color(p.accent)
                                        .text_color(p.text)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_bundle_anatomy_markdown(
                                        &app_for_copy,
                                        &report_for_copy,
                                        cx,
                                    );
                                }))
                                .child(pick_for(loc, "复制结构报告", "Copy Anatomy")),
                        )
                        .child(
                            div()
                                .id("btn-reveal-bundle-contents")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .whitespace_nowrap()
                                .hover(|s| {
                                    s.bg(p.surface_hover)
                                        .border_color(p.border_strong)
                                        .text_color(p.text)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Err(e) = reveal_in_finder(&reveal_target) {
                                        this.set_toast(e, cx);
                                    }
                                }))
                                .child(pick_for(loc, "在 Finder 显示 Contents", "Reveal Contents")),
                        )
                        .child(
                            div()
                                .id("btn-rescan-bundle-anatomy")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .whitespace_nowrap()
                                .hover(|s| {
                                    s.bg(p.surface_hover)
                                        .border_color(p.border_strong)
                                        .text_color(p.text)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.trigger_inspect_bundle_anatomy(&app_for_rescan, cx);
                                }))
                                .child(pick_for(loc, "重新扫描", "Rescan")),
                        ),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_btn_labels_cover_all_states_in_zh_and_en() {
        let idle = AnatomyCardSnapshot {
            expanded: false,
            loading: false,
            report: None,
        };
        assert_eq!(toggle_btn_label(Locale::ZhHans, &idle), "透视分析");
        assert_eq!(toggle_btn_label(Locale::En, &idle), "Inspect");

        let loading = AnatomyCardSnapshot {
            expanded: true,
            loading: true,
            report: None,
        };
        assert_eq!(toggle_btn_label(Locale::ZhHans, &loading), "分析中…");
        assert_eq!(toggle_btn_label(Locale::En, &loading), "Inspecting…");

        let expanded = AnatomyCardSnapshot {
            expanded: true,
            loading: false,
            report: Some(Err("err".to_string())),
        };
        assert_eq!(toggle_btn_label(Locale::ZhHans, &expanded), "收起");
        assert_eq!(toggle_btn_label(Locale::En, &expanded), "Collapse");

        let collapsed_cached = AnatomyCardSnapshot {
            expanded: false,
            loading: false,
            report: Some(Err("err".to_string())),
        };
        assert_eq!(toggle_btn_label(Locale::ZhHans, &collapsed_cached), "展开");
        assert_eq!(toggle_btn_label(Locale::En, &collapsed_cached), "Expand");
    }

    #[test]
    fn resolve_contents_reveal_path_prefers_existing_contents() {
        let dir = std::env::temp_dir().join(format!(
            "appcycle_anatomy_ui_reveal_{}.app",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Contents")).expect("create Contents");
        let resolved = resolve_contents_reveal_path(&dir.to_string_lossy());
        assert!(resolved.ends_with("Contents"));
        let _ = std::fs::remove_dir_all(&dir);

        let missing = "/tmp/nonexistent_appcycle_anatomy_999.app";
        assert_eq!(resolve_contents_reveal_path(missing), missing);
    }
}
