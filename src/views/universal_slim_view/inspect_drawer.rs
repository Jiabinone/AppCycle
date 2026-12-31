use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::format_size;
use appcycle_core::process::quit_app;
use appcycle_core::slimmer::batch::{UniversalSlimCandidate, UniversalSlimReport};
use appcycle_core::slimmer::inspect::{
    SlimFilterMode, SlimSortMode, UniversalBinaryBreakdown, count_slim_filter_buckets,
    format_app_fat_breakdown_markdown, inspect_app_universal_binaries,
};
use appcycle_core::trash::reveal_in_finder;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, progress_bar};

const DEFAULT_DRAWER_ROWS: usize = 12;

#[derive(Default)]
struct SlimInspectUiState {
    filter: SlimFilterMode,
    sort: SlimSortMode,
    expanded_app_path: Option<String>,
    show_all_entries: bool,
    loading_path: Option<String>,
    cache: HashMap<String, Result<UniversalBinaryBreakdown, String>>,
    quitting_app_path: Option<String>,
}

static SLIM_INSPECT_STATE: OnceLock<Mutex<SlimInspectUiState>> = OnceLock::new();

fn with_state<R>(f: impl FnOnce(&mut SlimInspectUiState) -> R) -> R {
    let mut guard = SLIM_INSPECT_STATE
        .get_or_init(|| Mutex::new(SlimInspectUiState::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

pub(super) fn current_slim_filter() -> SlimFilterMode {
    with_state(|s| s.filter)
}

pub(super) fn set_slim_filter(mode: SlimFilterMode) {
    with_state(|s| s.filter = mode);
}

pub(super) fn current_slim_sort() -> SlimSortMode {
    with_state(|s| s.sort)
}

pub(super) fn set_slim_sort(mode: SlimSortMode) {
    with_state(|s| s.sort = mode);
}

pub(super) fn is_inspect_expanded(path: &str) -> bool {
    with_state(|s| s.expanded_app_path.as_deref() == Some(path))
}

pub(super) fn is_inspect_loading(path: &str) -> bool {
    with_state(|s| s.loading_path.as_deref() == Some(path))
}

pub(super) fn is_quitting_app(path: &str) -> bool {
    with_state(|s| s.quitting_app_path.as_deref() == Some(path))
}

pub(super) fn clear_inspect_cache() {
    with_state(|s| {
        s.cache.clear();
        s.expanded_app_path = None;
        s.show_all_entries = false;
        s.loading_path = None;
    });
}

pub(super) fn compute_reclaim_share_ratio(entry_reclaim: u64, total_reclaim: u64) -> f32 {
    if total_reclaim == 0 {
        return 0.0;
    }
    ((entry_reclaim as f64) / (total_reclaim as f64)).clamp(0.0, 1.0) as f32
}

pub(super) fn empty_filter_message(
    filter: SlimFilterMode,
    has_any_candidates: bool,
    loc: Locale,
) -> &'static str {
    if !has_any_candidates {
        return pick_for(
            loc,
            "未发现预计可释放 >= 1 MB 的 Universal (arm64 + x86_64) 应用。",
            "No Universal (arm64 + x86_64) apps found with >= 1 MB reclaimable.",
        );
    }
    match filter {
        SlimFilterMode::All => pick_for(
            loc,
            "未发现预计可释放 >= 1 MB 的 Universal (arm64 + x86_64) 应用。",
            "No Universal (arm64 + x86_64) apps found with >= 1 MB reclaimable.",
        ),
        SlimFilterMode::Eligible => pick_for(
            loc,
            "当前筛选下暂无立即可瘦身应用，可切换「全部」或先退出运行中的应用。",
            "No immediately eligible apps under this filter. Switch to All or quit running apps.",
        ),
        SlimFilterMode::Running => pick_for(
            loc,
            "当前没有正在运行的 Universal 候选应用。",
            "No running Universal candidate apps right now.",
        ),
        SlimFilterMode::Blocked => pick_for(
            loc,
            "当前没有受商店收据或沙盒限制的候选应用。",
            "No Mac App Store or sandbox-blocked candidate apps.",
        ),
    }
}

fn pill_btn(id: SharedString, label: String, active: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(9.0))
        .py(px(4.0))
        .rounded_full()
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .bg(if active { p.accent_soft } else { p.surface })
        .text_size(px(11.0))
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active { p.accent_text } else { p.text_muted })
        .child(label)
}

pub(super) fn drawer_chip_btn(
    id: SharedString,
    label: &str,
    enabled: bool,
    highlight: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(if !enabled {
            p.border
        } else if highlight {
            p.accent
        } else {
            p.border_strong
        })
        .bg(if !enabled {
            p.surface
        } else if highlight {
            p.accent_soft
        } else {
            p.surface_elevated
        })
        .text_size(px(11.0))
        .font_weight(if highlight {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if !enabled {
            p.text_subtle
        } else if highlight {
            p.accent_text
        } else {
            p.text
        })
        .when(enabled, |el| {
            el.cursor_pointer().hover(|s| s.bg(p.surface_hover))
        })
        .child(label.to_string())
}

impl AppCycleView {
    pub(super) fn trigger_inspect_slim_app(&mut self, app_path: String, cx: &mut Context<Self>) {
        let should_fetch = with_state(|s| {
            if s.expanded_app_path.as_deref() == Some(app_path.as_str()) {
                s.expanded_app_path = None;
                s.show_all_entries = false;
                return false;
            }
            s.expanded_app_path = Some(app_path.clone());
            s.show_all_entries = false;
            if s.cache.contains_key(&app_path)
                || s.loading_path.as_deref() == Some(app_path.as_str())
            {
                return false;
            }
            s.loading_path = Some(app_path.clone());
            true
        });
        cx.notify();
        if !should_fetch {
            return;
        }

        cx.spawn(async move |this, cx| {
            let path_bg = app_path.clone();
            let res = cx
                .background_executor()
                .spawn(async move { inspect_app_universal_binaries(&PathBuf::from(&path_bg)) })
                .await;
            let _ = this.update(cx, |_, cx| {
                with_state(|s| {
                    if s.loading_path.as_deref() == Some(app_path.as_str()) {
                        s.loading_path = None;
                    }
                    s.cache.insert(app_path, res);
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn trigger_quit_running_slim_app(
        &mut self,
        app_path: String,
        bundle_id: String,
        app_name: String,
        cx: &mut Context<Self>,
    ) {
        let already_busy = with_state(|s| {
            if s.quitting_app_path.is_some() {
                true
            } else {
                s.quitting_app_path = Some(app_path.clone());
                false
            }
        });
        if already_busy {
            return;
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            let bid_bg = bundle_id.clone();
            let name_bg = app_name.clone();
            let res = cx
                .background_executor()
                .spawn(async move { quit_app(&bid_bg, &name_bg) })
                .await;
            let _ = this.update(cx, |view, cx| {
                with_state(|s| s.quitting_app_path = None);
                let loc = current_locale();
                match res {
                    Ok(()) => {
                        for app in &mut view.apps {
                            if app.path == app_path
                                || (!bundle_id.is_empty() && app.bundle_id == bundle_id)
                            {
                                app.running = false;
                            }
                        }
                        let msg = match loc {
                            Locale::ZhHans => {
                                format!("已发送退出请求：{}，正在刷新列表…", app_name)
                            }
                            Locale::En => format!("Quit {}; refreshing Universal list…", app_name),
                        };
                        view.set_toast(msg, cx);
                        view.trigger_universal_slim_scan(cx);
                    }
                    Err(err) => {
                        view.set_toast(err, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(super) fn render_slim_filter_sort_bar(
        &self,
        report: Option<&UniversalSlimReport>,
        is_arm64: bool,
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let counts = report
            .map(|r| count_slim_filter_buckets(&r.candidates, is_arm64))
            .unwrap_or_default();
        let active_filter = current_slim_filter();
        let active_sort = current_slim_sort();

        let filters = [
            (
                SlimFilterMode::All,
                "all",
                pick_for(loc, "全部", "All"),
                counts.all,
            ),
            (
                SlimFilterMode::Eligible,
                "eligible",
                pick_for(loc, "可瘦身", "Eligible"),
                counts.eligible,
            ),
            (
                SlimFilterMode::Running,
                "running",
                pick_for(loc, "运行中", "Running"),
                counts.running,
            ),
            (
                SlimFilterMode::Blocked,
                "blocked",
                pick_for(loc, "受限", "Blocked"),
                counts.blocked,
            ),
        ];

        let sorts = [
            (
                SlimSortMode::ReclaimDesc,
                "reclaim",
                pick_for(loc, "可释放 ↓", "Reclaim ↓"),
            ),
            (
                SlimSortMode::TotalDesc,
                "total",
                pick_for(loc, "胖体积 ↓", "Size ↓"),
            ),
            (
                SlimSortMode::BinariesDesc,
                "bins",
                pick_for(loc, "文件数 ↓", "Files ↓"),
            ),
            (
                SlimSortMode::NameAsc,
                "name",
                pick_for(loc, "名称 A-Z", "Name A-Z"),
            ),
        ];

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .children(filters.into_iter().map(|(mode, key, label, cnt)| {
                        pill_btn(
                            SharedString::from(format!("uslim-filter-{key}")),
                            format!("{label} ({cnt})"),
                            active_filter == mode,
                            p,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            set_slim_filter(mode);
                            this.roadmap.universal_slim.only_eligible =
                                mode == SlimFilterMode::Eligible;
                            cx.notify();
                        }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(pick_for(loc, "排序：", "Sort:")),
                    )
                    .children(sorts.into_iter().map(|(mode, key, label)| {
                        pill_btn(
                            SharedString::from(format!("uslim-sort-{key}")),
                            label.to_string(),
                            active_sort == mode,
                            p,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            set_slim_sort(mode);
                            cx.notify();
                        }))
                    })),
            )
            .into_any_element()
    }

    pub(super) fn render_slim_inspect_drawer(
        &self,
        cand: &UniversalSlimCandidate,
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let app_path = cand.app_path.clone();
        let app_name = cand.app_name.clone();
        let (loading, cached, show_all) = with_state(|s| {
            (
                s.loading_path.as_deref() == Some(app_path.as_str()),
                s.cache.get(&app_path).cloned(),
                s.show_all_entries,
            )
        });

        let ok_breakdown = cached.as_ref().and_then(|r| r.as_ref().ok()).cloned();
        let summary_text = ok_breakdown.as_ref().map(|b| match loc {
            Locale::ZhHans => format!(
                "{} 个 Fat 文件 · 总胖体积 {} · 可释放 {}",
                b.total_fat_files,
                format_size(b.total_universal_bytes),
                format_size(b.total_reclaim_bytes)
            ),
            Locale::En => format!(
                "{} Fat files · {} total · {} reclaimable",
                b.total_fat_files,
                format_size(b.total_universal_bytes),
                format_size(b.total_reclaim_bytes)
            ),
        });

        let copy_bd = ok_breakdown.clone();
        let copy_name = app_name.clone();
        let copy_btn = drawer_chip_btn(
            SharedString::from(format!("uslim-drawer-copy-{app_path}")),
            pick_for(loc, "复制明细", "Copy"),
            copy_bd.is_some(),
            false,
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            let Some(ref b) = copy_bd else { return };
            let cur_loc = current_locale();
            let md = format_app_fat_breakdown_markdown(&copy_name, b, cur_loc);
            match copy_text_to_clipboard(&md) {
                Ok(()) => this.set_toast(
                    match cur_loc {
                        Locale::ZhHans => format!("已复制 {} 的 Mach-O 分片明细", copy_name),
                        Locale::En => format!("Copied Mach-O breakdown for {}", copy_name),
                    },
                    cx,
                ),
                Err(err) => this.set_toast(err, cx),
            }
        }));

        let reveal_target = app_path.clone();
        let reveal_btn = drawer_chip_btn(
            SharedString::from(format!("uslim-drawer-reveal-{app_path}")),
            pick_for(loc, "Finder 定位", "Reveal"),
            true,
            false,
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            if let Err(err) = reveal_in_finder(&reveal_target) {
                this.set_toast(err, cx);
            }
        }));

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .whitespace_nowrap()
                            .child(pick_for(loc, "Mach-O 分片明细", "Mach-O Breakdown")),
                    )
                    .children(summary_text.map(|txt| {
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(txt)
                    }))
                    .when(ok_breakdown.as_ref().is_some_and(|b| b.truncated), |d| {
                        d.child(badge(
                            pick_for(loc, "已截断 Top 40", "Top 40"),
                            p.warning_soft,
                            p.warning,
                        ))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(copy_btn)
                    .child(reveal_btn),
            );

        let mut drawer = div()
            .w_full()
            .rounded(px(9.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .p(px(10.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(header);

        if loading && cached.is_none() {
            return drawer
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.text_muted)
                        .child(pick_for(
                            loc,
                            "正在扫描 .app/Contents 内的 Mach-O 分片…",
                            "Inspecting Mach-O slices inside .app/Contents…",
                        )),
                )
                .into_any_element();
        }

        match cached {
            Some(Err(err)) => {
                drawer = drawer.child(div().text_size(px(11.5)).text_color(p.danger).child(err));
            }
            Some(Ok(breakdown)) if breakdown.entries.is_empty() => {
                drawer = drawer.child(div().text_size(px(11.5)).text_color(p.text_muted).child(
                    pick_for(
                        loc,
                        "未检测到 >= 32 KB 的 Universal Fat Mach-O 文件。",
                        "No Universal Fat Mach-O binaries >= 32 KB found.",
                    ),
                ));
            }
            Some(Ok(breakdown)) => {
                let total_entries = breakdown.entries.len();
                let limit = if show_all {
                    total_entries
                } else {
                    DEFAULT_DRAWER_ROWS.min(total_entries)
                };
                let rows = breakdown.entries.iter().take(limit).map(|entry| {
                    let ratio = compute_reclaim_share_ratio(
                        entry.reclaim_bytes,
                        breakdown.total_reclaim_bytes,
                    );
                    let pct = format!("{:.0}%", ratio * 100.0);
                    div()
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(p.surface_elevated)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(11.0))
                                .text_color(p.text)
                                .truncate()
                                .child(entry.relative_path.clone()),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .child(progress_bar(ratio, p.accent, p, 5.0)),
                                )
                                .child(
                                    div()
                                        .w(px(32.0))
                                        .text_right()
                                        .text_size(px(10.5))
                                        .text_color(p.text_subtle)
                                        .child(pct),
                                )
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .text_right()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.success)
                                        .child(format!("-{}", format_size(entry.reclaim_bytes))),
                                )
                                .child(
                                    div()
                                        .w(px(58.0))
                                        .text_right()
                                        .text_size(px(10.5))
                                        .text_color(p.text_subtle)
                                        .child(format_size(entry.file_bytes)),
                                ),
                        )
                });
                drawer = drawer.child(div().flex().flex_col().gap(px(4.0)).children(rows));
                if total_entries > DEFAULT_DRAWER_ROWS {
                    let toggle_lbl = if show_all {
                        pick_for(loc, "收起至前 12 条", "Show Top 12").to_string()
                    } else {
                        match loc {
                            Locale::ZhHans => format!("展开全部 {total_entries} 条"),
                            Locale::En => format!("Show All {total_entries}"),
                        }
                    };
                    drawer = drawer.child(
                        div().flex().justify_end().child(
                            drawer_chip_btn(
                                SharedString::from(format!("uslim-drawer-toggle-{app_path}")),
                                &toggle_lbl,
                                true,
                                false,
                                p,
                            )
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.stop_propagation();
                                with_state(|s| s.show_all_entries = !s.show_all_entries);
                                cx.notify();
                            })),
                        ),
                    );
                }
            }
            None => {}
        }

        drawer.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slim_inspect_state_toggles_filter_sort_and_clears_cache() {
        set_slim_filter(SlimFilterMode::Running);
        set_slim_sort(SlimSortMode::NameAsc);
        assert_eq!(current_slim_filter(), SlimFilterMode::Running);
        assert_eq!(current_slim_sort(), SlimSortMode::NameAsc);

        with_state(|s| {
            s.expanded_app_path = Some("/Applications/Demo.app".into());
            s.loading_path = Some("/Applications/Demo.app".into());
            s.cache
                .insert("/Applications/Demo.app".into(), Err("sample".into()));
        });
        assert!(is_inspect_expanded("/Applications/Demo.app"));
        assert!(is_inspect_loading("/Applications/Demo.app"));

        clear_inspect_cache();
        assert!(!is_inspect_expanded("/Applications/Demo.app"));
        assert!(!is_inspect_loading("/Applications/Demo.app"));
        assert_eq!(current_slim_filter(), SlimFilterMode::Running);
        set_slim_filter(SlimFilterMode::All);
        set_slim_sort(SlimSortMode::ReclaimDesc);
    }

    #[test]
    fn compute_reclaim_share_ratio_clamps_and_handles_zero() {
        assert_eq!(compute_reclaim_share_ratio(100, 0), 0.0);
        assert!((compute_reclaim_share_ratio(25, 100) - 0.25).abs() < 1e-6);
        assert_eq!(compute_reclaim_share_ratio(200, 100), 1.0);
    }

    #[test]
    fn empty_filter_message_is_bilingual_for_all_modes() {
        assert!(empty_filter_message(SlimFilterMode::All, false, Locale::ZhHans).contains("1 MB"));
        assert!(
            empty_filter_message(SlimFilterMode::Running, true, Locale::En).contains("running")
        );
        assert!(empty_filter_message(SlimFilterMode::Eligible, true, Locale::En).contains("All"));
        assert!(empty_filter_message(SlimFilterMode::Blocked, true, Locale::ZhHans).contains("受"));
    }
}
