//! 一级导航「运行监控」主页面：统一内存三联态势卡、假死无响应强退横幅与应用家族进程树治理。

use appcycle_core::format_size;
use appcycle_core::proc_ffi::MemoryPressure;
use appcycle_core::runtime::AppFamilyUsage;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::runtime_actions::RuntimeSubTab;
use crate::ui::{badge, card, progress_bar, section_header};

impl AppCycleView {
    pub(crate) fn render_runtime_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let snap = &self.runtime.snapshot;
        let mem = snap.memory;
        let tab = self.runtime.tab;

        let actions = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(self.render_runtime_search_box(cx))
            .child(
                div()
                    .id("runtime-refresh-btn")
                    .cursor_pointer()
                    .h(px(28.0))
                    .px(px(11.0))
                    .rounded(px(8.0))
                    .bg(if self.runtime.sampling {
                        p.accent_soft
                    } else {
                        p.surface
                    })
                    .border_1()
                    .border_color(if self.runtime.sampling {
                        p.accent
                    } else {
                        p.border
                    })
                    .hover(|s| s.bg(p.surface_hover))
                    .flex()
                    .items_center()
                    .text_size(px(12.0))
                    .text_color(if self.runtime.sampling {
                        p.accent_text
                    } else {
                        p.text_muted
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let need_ports = this.runtime.tab == RuntimeSubTab::Ports;
                        this.refresh_runtime_now(need_ports, cx);
                    }))
                    .child(if self.runtime.sampling {
                        "采样中…"
                    } else {
                        "↻ 立即采样"
                    }),
            )
            .into_any_element();

        let body: AnyElement = match tab {
            RuntimeSubTab::Families => self.render_runtime_families_list(cx),
            RuntimeSubTab::Orphans => self.render_runtime_orphans_list(cx),
            RuntimeSubTab::Ports => self.render_runtime_ports_list(cx),
        };

        div()
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(section_header(
                "运行监控",
                "按应用家族聚合真实物理内存足迹，治理孤儿后台暗桩、临时冻结大户与释放开发端口".into(),
                Some(actions),
                p,
            ))
            .when_some(self.runtime.pending_unresponsive.clone(), |d, (fkey, nm)| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .px(px(14.0))
                        .py(px(9.0))
                        .rounded(px(10.0))
                        .bg(p.danger_soft)
                        .border_1()
                        .border_color(p.danger)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div().text_size(px(12.0)).text_color(p.text).child(format!(
                                "{} 未响应优雅退出请求，可能已无响应或存在未保存对话框，是否强制终止整个进程家族？",
                                nm
                            )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("btn-force-unresponsive")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(p.danger)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(0xffffff))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.action_force_kill_family(fkey.clone(), cx);
                                        }))
                                        .child("强制终止"),
                                )
                                .child(
                                    div()
                                        .id("btn-dismiss-unresponsive")
                                        .cursor_pointer()
                                        .text_size(px(11.0))
                                        .text_color(p.text_muted)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.runtime.pending_unresponsive = None;
                                            cx.notify();
                                        }))
                                        .child("忽略"),
                                ),
                        ),
                )
            })
            // 顶部三联实时态势卡
            .child(self.render_runtime_overview_cards(mem, cx))
            // 二级 Tab 栏 + 排序切换
            .child(self.render_runtime_sub_toolbar(cx))
            // 内容主列表
            .child(body)
    }

    fn render_runtime_overview_cards(
        &self,
        mem: appcycle_core::proc_ffi::SystemMemorySnapshot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let snap = &self.runtime.snapshot;
        let (p_bg, p_fg, bar_c) = match mem.pressure {
            MemoryPressure::Normal => (p.success_soft, p.success, p.success),
            MemoryPressure::Warning => (p.warning_soft, p.warning, p.warning),
            MemoryPressure::Critical => (p.danger_soft, p.danger, p.danger),
        };

        let card_mem = card(p)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child("统一内存压力"),
                            )
                            .child(badge(mem.pressure.label(), p_bg, p_fg)),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(format!(
                                "{} / {}",
                                format_size(mem.used_bytes),
                                format_size(mem.total_bytes)
                            )),
                    ),
            )
            .child(progress_bar(mem.used_ratio(), bar_c, p, 5.0))
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(p.text_subtle)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(format!(
                        "App {} · 联动 {} · 压缩 {}",
                        format_size(mem.app_bytes),
                        format_size(mem.wired_bytes),
                        format_size(mem.compressed_bytes)
                    )),
            );

        let swap_color = if mem.swap_used_bytes >= 4 * 1024 * 1024 * 1024 {
            p.danger
        } else if mem.swap_used_bytes >= 512 * 1024 * 1024 {
            p.warning
        } else {
            p.accent
        };
        let card_swap = card(p)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child("交换内存 (Swap)"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(if mem.swap_used_bytes == 0 {
                                "0 B · 零交换".into()
                            } else {
                                format!(
                                    "{} / {}",
                                    format_size(mem.swap_used_bytes),
                                    format_size(mem.swap_total_bytes)
                                )
                            }),
                    ),
            )
            .child(progress_bar(mem.swap_ratio(), swap_color, p, 5.0))
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(p.text_subtle)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(format!(
                        "缓存文件 {} · 退出高脏页家族可真回收内存",
                        format_size(mem.cached_files_bytes)
                    )),
            );

        let reg_frozen = appcycle_core::runtime::registered_frozen_count();
        let frozen_cnt = snap.frozen_family_count.max(usize::from(reg_frozen > 0));
        let ports_summary = if self.runtime.ports_scanned {
            format!("监听端口 {} 个", snap.ports.len())
        } else {
            "端口按需扫描".to_string()
        };
        let card_topo = card(p)
            .p(px(12.0))
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child("活跃负载拓扑"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(format!(
                                "{} 款家族 · {} 进程",
                                snap.families.len(),
                                snap.total_processes
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(format!(
                                "孤儿/暗桩 {} 项 · {}",
                                snap.orphans.len(),
                                ports_summary
                            )),
                    )
                    .when(frozen_cnt > 0, |d| {
                        d.child(
                            div()
                                .id("btn-thaw-all-runtime")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(6.0))
                                .bg(p.warning_soft)
                                .border_1()
                                .border_color(p.warning)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.warning)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.action_thaw_all_families(cx);
                                }))
                                .child(format!("恢复全部冻结 ({})", frozen_cnt)),
                        )
                    }),
            );

        div()
            .grid()
            .grid_cols(3)
            .gap(px(10.0))
            .child(card_mem)
            .child(card_swap)
            .child(card_topo)
            .into_any_element()
    }

    fn render_runtime_sub_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let snap = &self.runtime.snapshot;
        let cur = self.runtime.tab;
        let tabs = [
            (
                RuntimeSubTab::Families,
                format!("应用家族 ({})", snap.families.len()),
            ),
            (
                RuntimeSubTab::Orphans,
                format!("孤儿与后台暗桩 ({})", snap.orphans.len()),
            ),
            (
                RuntimeSubTab::Ports,
                if !self.runtime.ports_scanned && cur != RuntimeSubTab::Ports {
                    "本地端口雷达".into()
                } else {
                    format!("本地端口雷达 ({})", snap.ports.len())
                },
            ),
        ];

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(div().flex().items_center().gap(px(6.0)).children(
                tabs.into_iter().enumerate().map(|(i, (t, label))| {
                    let active = cur == t;
                    div()
                        .id(("runtime-sub-tab", i))
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(if active { p.accent_soft } else { p.surface })
                        .border_1()
                        .border_color(if active { p.accent } else { p.border })
                        .hover(|s| s.bg(p.surface_hover))
                        .text_size(px(12.0))
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if active { p.accent_text } else { p.text_muted })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.runtime.tab = t;
                            if t == RuntimeSubTab::Ports {
                                this.refresh_runtime_now(true, cx);
                            }
                            cx.notify();
                        }))
                        .child(label)
                }),
            ))
            .when(cur != RuntimeSubTab::Ports, |d| {
                d.child(
                    div()
                        .id("runtime-sort-toggle")
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(8.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .hover(|s| s.bg(p.surface_hover))
                        .text_size(px(12.0))
                        .text_color(p.text_muted)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.runtime.sort_by_cpu = !this.runtime.sort_by_cpu;
                            cx.notify();
                        }))
                        .child(if self.runtime.sort_by_cpu {
                            "排序：CPU 占用 ↓"
                        } else {
                            "排序：物理内存 ↓"
                        }),
                )
            })
            .into_any_element()
    }

    fn render_runtime_families_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let q = self
            .runtime
            .search
            .query
            .trim()
            .trim_start_matches(':')
            .to_lowercase();
        let mut list: Vec<&AppFamilyUsage> = self
            .runtime
            .snapshot
            .families
            .iter()
            .filter(|f| {
                if q.is_empty() {
                    return true;
                }
                f.display_name.to_lowercase().contains(&q)
                    || f.bundle_id
                        .as_deref()
                        .is_some_and(|b| b.to_lowercase().contains(&q))
                    || f.members.iter().any(|m| {
                        m.name.to_lowercase().contains(&q) || m.pid.to_string().contains(&q)
                    })
            })
            .collect();

        if self.runtime.sort_by_cpu {
            list.sort_by(|a, b| {
                b.total_cpu_pct
                    .total_cmp(&a.total_cpu_pct)
                    .then_with(|| b.total_footprint_bytes.cmp(&a.total_footprint_bytes))
            });
        } else {
            list.sort_by_key(|f| std::cmp::Reverse(f.total_footprint_bytes));
        }

        card(p)
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("runtime-families-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .when(list.is_empty(), |d| {
                        d.child(
                            div()
                                .py(px(40.0))
                                .flex()
                                .justify_center()
                                .text_size(px(12.0))
                                .text_color(p.text_subtle)
                                .child("没有匹配的应用进程家族"),
                        )
                    })
                    .children(
                        list.into_iter()
                            .enumerate()
                            .map(|(idx, fam)| self.render_family_card(idx, fam, cx)),
                    ),
            )
            .into_any_element()
    }
}
