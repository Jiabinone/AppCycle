use std::sync::atomic::Ordering;

use appcycle_core::format_size;
use appcycle_core::slimmer::inspect::SlimFilterMode;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

mod actions;
mod inspect_drawer;
mod list;

use actions::{default_selected_paths, selected_stats};
use inspect_drawer::{clear_inspect_cache, current_slim_filter, set_slim_filter};
use list::{action_btn, metric_tile, render_last_summary_banner, render_progress_banner};

impl AppCycleView {
    pub(crate) fn render_universal_slim_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let st = &self.roadmap.universal_slim;
        let is_arm64 = cfg!(target_arch = "aarch64");
        let report = st.report.as_ref();

        let (sel_count, sel_bytes) = report
            .map(|r| selected_stats(r, &st.selected_paths, is_arm64))
            .unwrap_or((0, 0));
        let scanned_text = report
            .map(|r| r.scanned_apps.to_string())
            .unwrap_or_else(|| "—".to_string());
        let eligible_text = report
            .map(|r| r.eligible_count.to_string())
            .unwrap_or_else(|| "—".to_string());
        let reclaim_text = report
            .map(|r| {
                format!(
                    "{} / {}",
                    format_size(sel_bytes),
                    format_size(r.total_reclaim_bytes)
                )
            })
            .unwrap_or_else(|| "—".to_string());
        let blocked_text = report
            .map(|r| {
                let running_cnt = r.candidates.iter().filter(|c| c.running).count();
                if running_cnt > 0 {
                    format!(
                        "{} (+{} {})",
                        r.blocked_count,
                        running_cnt,
                        pick_for(loc, "运行中", "running")
                    )
                } else {
                    r.blocked_count.to_string()
                }
            })
            .unwrap_or_else(|| "—".to_string());

        let metrics = div().flex().gap(px(10.0)).children([
            metric_tile(
                p,
                pick_for(loc, "已扫描应用", "Scanned Apps"),
                scanned_text,
                p.text,
            ),
            metric_tile(
                p,
                pick_for(loc, "可瘦身应用", "Eligible Apps"),
                eligible_text,
                p.text,
            ),
            metric_tile(
                p,
                pick_for(loc, "已选释放 / 总可释放", "Selected / Total Reclaim"),
                reclaim_text,
                p.success,
            ),
            metric_tile(
                p,
                pick_for(loc, "受阻跳过", "Blocked"),
                blocked_text,
                p.warning,
            ),
        ]);

        let toolbar = self.render_slim_toolbar(p, loc, is_arm64, sel_count, sel_bytes, cx);
        let hero = card(p)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "Universal 二进制批量瘦身",
                                        "Universal Binary Batch Slimmer",
                                    )),
                            )
                            .child(badge(
                                pick_for(
                                    loc,
                                    "安全备份回滚 · Ad-hoc 重签",
                                    "Backup & Rollback · Ad-hoc Re-sign",
                                ),
                                p.success_soft,
                                p.success,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(pick_for(
                                loc,
                                "剥离 Universal (arm64 + x86_64) 应用中冗余的 x86_64 分片，自动跳过系统、商店、沙盒与运行中的应用。",
                                "Strip redundant x86_64 slices from Universal (arm64 + x86_64) apps while safely skipping system, App Store, sandboxed, and running apps.",
                            )),
                    ),
            )
            .child(metrics)
            .child(toolbar);

        let arch_banner = (!is_arm64).then(|| {
            div()
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(10.0))
                .bg(p.warning_soft)
                .border_1()
                .border_color(p.warning)
                .text_size(px(12.0))
                .text_color(p.warning)
                .child(pick_for(
                    loc,
                    "当前主机非 Apple Silicon (arm64) 架构，已禁用二进制瘦身以防移除当前必需架构。",
                    "This Mac is not running on Apple Silicon (arm64). Binary thinning is disabled to protect required slices.",
                ))
        });

        let progress_banner = st
            .progress
            .as_ref()
            .filter(|_| st.running)
            .map(|(cur, total, name)| render_progress_banner(*cur, *total, name, p, loc));

        let summary_banner = st
            .last_summary
            .as_ref()
            .filter(|_| !st.running)
            .map(|sum| render_last_summary_banner(sum, p, loc, cx));

        let list_card = self.render_slim_list_card(p, loc, is_arm64, cx);

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(hero)
            .children(arch_banner)
            .children(progress_banner)
            .children(summary_banner)
            .child(list_card)
    }

    fn render_slim_toolbar(
        &self,
        p: Palette,
        loc: Locale,
        is_arm64: bool,
        sel_count: usize,
        sel_bytes: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let st = &self.roadmap.universal_slim;
        let busy = st.scanning || st.running;
        let has_report = st.report.is_some();

        let eligible_active = st.only_eligible && current_slim_filter() == SlimFilterMode::Eligible;
        let eligible_pill = div()
            .id("btn-uslim-eligible-only")
            .cursor_pointer()
            .px(px(10.0))
            .py(px(5.0))
            .rounded_full()
            .bg(if eligible_active {
                p.accent_soft
            } else {
                p.surface
            })
            .border_1()
            .border_color(if eligible_active { p.accent } else { p.border })
            .text_size(px(11.0))
            .font_weight(if eligible_active {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(if eligible_active {
                p.accent_text
            } else {
                p.text_muted
            })
            .whitespace_nowrap()
            .on_click(cx.listener(|this, _, _, cx| {
                let next = current_slim_filter() != SlimFilterMode::Eligible;
                this.roadmap.universal_slim.only_eligible = next;
                set_slim_filter(if next {
                    SlimFilterMode::Eligible
                } else {
                    SlimFilterMode::All
                });
                cx.notify();
            }))
            .child(pick_for(loc, "仅看可瘦身", "Eligible Only"));

        let btn_select_all = action_btn(
            "btn-uslim-select-eligible",
            pick_for(loc, "全选可瘦身", "Select Eligible").to_string(),
            !busy && has_report && is_arm64,
            (p.surface_elevated, p.border_strong, p.text),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(report) = this.roadmap.universal_slim.report.as_ref() {
                this.roadmap.universal_slim.selected_paths =
                    default_selected_paths(report, cfg!(target_arch = "aarch64"));
                this.roadmap.universal_slim.confirm_armed = false;
                cx.notify();
            }
        }));

        let btn_clear = action_btn(
            "btn-uslim-clear",
            pick_for(loc, "清空选择", "Clear").to_string(),
            !busy && !st.selected_paths.is_empty(),
            (p.surface_elevated, p.border, p.text_muted),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.roadmap.universal_slim.selected_paths.clear();
            this.roadmap.universal_slim.confirm_armed = false;
            cx.notify();
        }));

        let btn_copy = action_btn(
            "btn-uslim-copy-md",
            pick_for(loc, "复制报告", "Copy Markdown").to_string(),
            has_report,
            (p.surface_elevated, p.border_strong, p.text),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.copy_universal_slim_markdown(cx);
        }));

        let btn_export = action_btn(
            "btn-uslim-export-md",
            pick_for(loc, "导出报告", "Export .md").to_string(),
            has_report,
            (p.surface_elevated, p.border_strong, p.text),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.export_universal_slim_markdown(cx);
        }));

        let rescan_label = if st.scanning {
            pick_for(loc, "扫描中…", "Scanning…")
        } else {
            pick_for(loc, "重新扫描", "Rescan")
        };
        let btn_rescan = action_btn(
            "btn-uslim-rescan",
            rescan_label.to_string(),
            !busy,
            (p.surface_elevated, p.border_strong, p.text),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            clear_inspect_cache();
            this.trigger_universal_slim_scan(cx);
        }));

        let primary_area = self.render_slim_primary_cta(p, loc, is_arm64, sel_count, sel_bytes, cx);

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
                    .gap(px(8.0))
                    .child(eligible_pill)
                    .child(btn_select_all)
                    .child(btn_clear)
                    .child(btn_copy)
                    .child(btn_export)
                    .child(btn_rescan),
            )
            .child(primary_area)
            .into_any_element()
    }

    fn render_slim_primary_cta(
        &self,
        p: Palette,
        loc: Locale,
        is_arm64: bool,
        sel_count: usize,
        sel_bytes: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let st = &self.roadmap.universal_slim;
        let busy = st.scanning || st.running;
        if st.running {
            return action_btn(
                "btn-uslim-stop",
                pick_for(loc, "停止", "Stop").to_string(),
                true,
                (p.danger_soft, p.danger, p.danger),
                p,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(flag) = &this.roadmap.universal_slim.cancel_flag {
                    flag.store(true, Ordering::Relaxed);
                }
                this.set_toast(
                    pick_for(
                        current_locale(),
                        "正在当前应用完成后停止…",
                        "Stopping after current app finishes…",
                    ),
                    cx,
                );
            }))
            .into_any_element();
        }
        if st.confirm_armed {
            return div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    action_btn(
                        "btn-uslim-confirm",
                        pick_for(loc, "确认移除冗余架构", "Confirm Slim").to_string(),
                        sel_count > 0 && is_arm64 && !busy,
                        (p.danger, p.danger, rgb(0xffffff)),
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        clear_inspect_cache();
                        this.start_universal_batch_slim(cx);
                    })),
                )
                .child(
                    action_btn(
                        "btn-uslim-cancel",
                        pick_for(loc, "取消", "Cancel").to_string(),
                        true,
                        (p.surface_elevated, p.border_strong, p.text_muted),
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.roadmap.universal_slim.confirm_armed = false;
                        cx.notify();
                    })),
                )
                .into_any_element();
        }
        let slim_label = match loc {
            Locale::ZhHans => format!("批量瘦身 ({} · {})", sel_count, format_size(sel_bytes)),
            Locale::En => format!("Slim Selected ({} · {})", sel_count, format_size(sel_bytes)),
        };
        let can_arm = sel_count > 0 && is_arm64 && !busy;
        action_btn(
            "btn-uslim-arm",
            slim_label,
            can_arm,
            (p.accent, p.accent, rgb(0xffffff)),
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if can_arm {
                this.roadmap.universal_slim.confirm_armed = true;
                cx.notify();
            }
        }))
        .into_any_element()
    }
}
