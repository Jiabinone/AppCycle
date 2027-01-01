//! 「运行监控」子视图：孤儿与后台暗桩进程溯源闭环（联动自启动与深度清理）+ 零 `lsof` 本地端口雷达。

#[path = "runtime_orphans_extra.rs"]
mod runtime_orphans_extra;
#[path = "runtime_ports_extra.rs"]
mod runtime_ports_extra;

use std::path::Path;

use appcycle_core::fs_utils::{home_dir, shorten_home};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::runtime::orphans_audit::filter_orphan_processes;
use appcycle_core::runtime::ports_exposure::plan_batch_release;
use appcycle_core::runtime::{
    ListeningPortItem, OrphanProcessItem, OrphanProcessKind, format_port_endpoint,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{CleanupKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{current_locale, pick_for, runtime as i18n_rt};
use crate::runtime_actions::{PortCategoryFilter, SingleKillFollowUp, SingleProcTarget};
use crate::ui::{app_icon, badge, card};
use crate::views::roadmap_state::CleanupSubTab;

impl AppCycleView {
    pub(crate) fn render_runtime_orphans_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let kind_filter = runtime_orphans_extra::current_kind_filter();
        let mut list = filter_orphan_processes(
            &self.runtime.snapshot.orphans,
            kind_filter,
            &self.runtime.search.query,
        );

        if self.runtime.sort_by_cpu {
            list.sort_by(|a, b| {
                b.cpu_pct
                    .total_cmp(&a.cpu_pct)
                    .then_with(|| b.footprint_bytes.cmp(&a.footprint_bytes))
            });
        }

        card(p)
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(self.render_orphans_toolbar(cx))
            .child(
                div()
                    .px(px(14.0))
                    .py(px(9.0))
                    .border_b_1()
                    .border_color(p.border)
                    .bg(p.surface_elevated)
                    .text_size(px(11.0))
                    .text_color(p.text_subtle)
                    .child(i18n_rt::orphans_banner(loc)),
            )
            .child(
                div()
                    .id("runtime-orphans-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .when(list.is_empty(), |d| {
                        d.child(
                            div()
                                .py(px(44.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.success)
                                        .child(i18n_rt::orphans_empty_title(loc)),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_subtle)
                                        .child(i18n_rt::orphans_empty_desc(loc)),
                                ),
                        )
                    })
                    .children(
                        list.into_iter()
                            .enumerate()
                            .map(|(idx, item)| self.render_orphan_row(idx, item, cx)),
                    ),
            )
            .into_any_element()
    }

    fn render_orphan_row(
        &self,
        _idx: usize,
        item: &OrphanProcessItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let oid = item.pid as usize;
        let is_uninstalled = item.kind == OrphanProcessKind::UninstalledResidual;
        let (k_bg, k_fg) = if is_uninstalled {
            (p.danger_soft, p.danger)
        } else {
            (p.warning_soft, p.warning)
        };
        let exe_reveal = item.exe_path.clone();
        let target_startup = SingleProcTarget {
            pid: item.pid,
            start_tvsec: item.start_tvsec,
            exe_path: item.exe_path.clone(),
            proc_name: item.name.clone(),
        };
        let target_term = target_startup.clone();
        let target_force = target_startup.clone();
        let startup_label = item.matched_startup_label.clone();
        let kill_tok = format!("orphan:{}:{}", item.pid, item.start_tvsec);
        let confirm_armed = self.runtime.confirm_kill_token.as_deref() == Some(kill_tok.as_str());

        div()
            .p(px(11.0))
            .rounded(px(9.0))
            .bg(p.bg)
            .border_1()
            .border_color(if is_uninstalled { p.danger } else { p.border })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(app_icon(
                        item.icon_png_path.clone(),
                        item.icon_text.clone(),
                        item.icon_color,
                        32.0,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(badge(
                                        i18n_rt::orphan_kind_label(loc, item.kind),
                                        k_bg,
                                        k_fg,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(item.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(format!("PID {}", item.pid)),
                                    )
                                    .when_some(item.matched_startup_label.clone(), |d, lbl| {
                                        d.child(badge(
                                            i18n_rt::badge_startup(loc, &lbl),
                                            p.accent_soft,
                                            p.accent_text,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(shorten_home(Path::new(&item.exe_path))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(76.0))
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format_size(item.footprint_bytes)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(p.text_subtle)
                                    .child(format!("CPU {:.1}%", item.cpu_pct)),
                            ),
                    )
                    .child(
                        div()
                            .id(("orphan-reveal", oid))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border_strong)
                            .hover(|s| s.bg(p.surface_hover))
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .on_click(move |_, _, _| {
                                let _ = reveal_in_finder(&exe_reveal);
                            })
                            .child(i18n_rt::btn_reveal(loc)),
                    )
                    .when_some(
                        (!item.is_protected).then_some(startup_label).flatten(),
                        |d, lbl| {
                            d.child(
                                div()
                                    .id(("orphan-kill-startup", oid))
                                    .cursor_pointer()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(p.accent_soft)
                                    .border_1()
                                    .border_color(p.accent)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.accent_text)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.action_terminate_single_pid(
                                            target_startup.clone(),
                                            false,
                                            SingleKillFollowUp::GotoStartup(lbl.clone()),
                                            cx,
                                        );
                                    }))
                                    .child(i18n_rt::btn_kill_and_startup(loc)),
                            )
                        },
                    )
                    .when(is_uninstalled, |d| {
                        d.child(
                            div()
                                .id(("orphan-goto-clean", oid))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.surface_hover))
                                .text_size(px(11.0))
                                .text_color(p.accent_text)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.nav = NavSection::Cleanup;
                                    this.roadmap.cleanup_tab = CleanupSubTab::System;
                                    this.cleanup_filter = Some(CleanupKind::Orphan);
                                    cx.notify();
                                }))
                                .child(i18n_rt::btn_check_orphan_residuals(loc)),
                        )
                    })
                    .when(!item.is_protected, |d| {
                        d.child(
                            div()
                                .id(("orphan-term-btn", oid))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.surface_hover))
                                .text_size(px(11.0))
                                .text_color(p.text)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.action_terminate_single_pid(
                                        target_term.clone(),
                                        false,
                                        SingleKillFollowUp::None,
                                        cx,
                                    );
                                }))
                                .child(i18n_rt::btn_end_proc(loc)),
                        )
                        .child(
                            div()
                                .id(("orphan-kill-btn", oid))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(if confirm_armed { p.danger } else { p.surface })
                                .border_1()
                                .border_color(p.danger)
                                .hover(|s| {
                                    s.bg(if confirm_armed {
                                        p.danger
                                    } else {
                                        p.danger_soft
                                    })
                                })
                                .text_size(px(11.0))
                                .text_color(if confirm_armed {
                                    rgb(0xffffff)
                                } else {
                                    p.danger
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.arm_or_confirm_force_kill(kill_tok.clone(), cx) {
                                        this.action_terminate_single_pid(
                                            target_force.clone(),
                                            true,
                                            SingleKillFollowUp::None,
                                            cx,
                                        );
                                    }
                                }))
                                .child(i18n_rt::btn_force_kill_short(loc, confirm_armed)),
                        )
                    }),
            )
            .into_any_element()
    }

    pub(crate) fn render_runtime_ports_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let cat = self.runtime.port_filter;
        let list = self.filtered_listening_port_refs();
        let plan = plan_batch_release(&list);

        let chips = [
            PortCategoryFilter::All,
            PortCategoryFilter::WebFrontend,
            PortCategoryFilter::BackendApi,
            PortCategoryFilter::DatabaseCache,
        ];

        card(p)
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(p.border)
                    .bg(p.surface_elevated)
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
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
                                    .children(chips.into_iter().enumerate().map(|(i, f)| {
                                        let active = cat == f;
                                        div()
                                            .id(("port-cat-chip", i))
                                            .cursor_pointer()
                                            .whitespace_nowrap()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(999.0))
                                            .bg(if active { p.accent_soft } else { p.surface })
                                            .border_1()
                                            .border_color(if active { p.accent } else { p.border })
                                            .text_size(px(11.0))
                                            .text_color(if active {
                                                p.accent_text
                                            } else {
                                                p.text_muted
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.runtime.port_filter = f;
                                                cx.notify();
                                            }))
                                            .child(i18n_rt::port_chip_label(loc, f))
                                    })),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(self.render_ports_export_actions(!list.is_empty(), cx))
                                    .child(
                                        self.render_ports_batch_release_button(&plan.targets, cx),
                                    ),
                            ),
                    )
                    .child(self.render_ports_exposure_filter_bar(cx)),
            )
            .child(
                div()
                    .id("runtime-ports-scroll")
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
                                .child(i18n_rt::ports_empty(loc)),
                        )
                    })
                    .children(
                        list.into_iter()
                            .map(|pt| self.render_port_row(pt, plan.permits(pt), cx)),
                    ),
            )
            .child(
                div()
                    .px(px(12.0))
                    .py(px(6.0))
                    .border_t_1()
                    .border_color(p.border)
                    .bg(p.surface_elevated)
                    .text_size(px(11.0))
                    .text_color(p.text_subtle)
                    .child(i18n_rt::ports_hint(loc)),
            )
            .into_any_element()
    }

    fn render_port_row(
        &self,
        pt: &ListeningPortItem,
        can_release: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let port = pt.port;
        let pid_port_id =
            ((pt.port as usize) << 20) ^ ((pt.protocol as usize) << 18) ^ (pt.pid as usize);
        let endpoint_to_copy = format_port_endpoint(&pt.bind_addr, port);
        let target_term = SingleProcTarget {
            pid: pt.pid,
            start_tvsec: pt.start_tvsec,
            exe_path: pt.exe_path.clone(),
            proc_name: pt.process_name.clone(),
        };
        let target_kill = target_term.clone();
        let cwd_for_open = pt.project_cwd.clone();
        let port_kill_tok = format!("port:{}:{}:{}", pt.port, pt.pid, pt.start_tvsec);
        let confirm_armed =
            self.runtime.confirm_kill_token.as_deref() == Some(port_kill_tok.as_str());

        div()
            .p(px(10.0))
            .rounded(px(9.0))
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(86.0))
                            .flex_shrink_0()
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(7.0))
                            .bg(p.accent_soft)
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.accent_text)
                                    .child(format!(":{}", pt.port)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(p.text_subtle)
                                    .child(pt.protocol.label()),
                            ),
                    )
                    .child(app_icon(
                        pt.icon_png_path.clone(),
                        pt.icon_text.clone(),
                        pt.icon_color,
                        30.0,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(pt.process_name.clone()),
                                    )
                                    .child(badge(format!("PID {}", pt.pid), p.track, p.text_muted))
                                    .child(self.render_port_exposure_badge(pt))
                                    .when_some(pt.host_family_name.clone(), |d, host| {
                                        if host != pt.process_name {
                                            d.child(badge(
                                                i18n_rt::badge_host(loc, &host),
                                                p.track,
                                                p.text_muted,
                                            ))
                                        } else {
                                            d
                                        }
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(if let Some(ref cwd) = pt.project_cwd {
                                        i18n_rt::port_cwd_line(loc, cwd)
                                    } else {
                                        shorten_home(Path::new(&pt.exe_path))
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .mr(px(4.0))
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .child(format_size(pt.footprint_bytes)),
                    )
                    .child(
                        div()
                            .id(("port-copy", pid_port_id))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border_strong)
                            .hover(|s| s.bg(p.surface_hover))
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if copy_to_clipboard(&endpoint_to_copy).is_ok() {
                                    let loc = current_locale();
                                    this.set_toast(
                                        i18n_rt::toast_copied_endpoint(loc, &endpoint_to_copy),
                                        cx,
                                    );
                                }
                            }))
                            .child(i18n_rt::btn_copy_addr(loc)),
                    )
                    .child(self.render_port_lsof_button(pid_port_id, pt, cx))
                    .when_some(
                        self.render_port_open_button(pid_port_id, pt, cx),
                        |d, btn| d.child(btn),
                    )
                    .when_some(cwd_for_open, |d, cwd| {
                        d.child(
                            div()
                                .id(("port-open-cwd", pid_port_id))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.surface_hover))
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .on_click(move |_, _, _| {
                                    let full = if let Some(rest) = cwd.strip_prefix("~/")
                                        && let Some(h) = home_dir()
                                    {
                                        h.join(rest).to_string_lossy().to_string()
                                    } else {
                                        cwd.clone()
                                    };
                                    let _ = reveal_in_finder(&full);
                                })
                                .child(i18n_rt::btn_open_dir(loc)),
                        )
                    })
                    .when(!can_release, |d| {
                        let label = if pt.is_protected {
                            pick_for(loc, "受保护", "Protected")
                        } else {
                            pick_for(loc, "身份未核实", "Unverified")
                        };
                        d.child(badge(label, p.track, p.text_muted))
                    })
                    .when(can_release, |d| {
                        d.child(
                            div()
                                .id(("port-release", pid_port_id))
                                .cursor_pointer()
                                .px(px(9.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.surface_hover))
                                .text_size(px(11.0))
                                .text_color(p.text)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.action_terminate_single_pid(
                                        target_term.clone(),
                                        false,
                                        SingleKillFollowUp::ReleasePort(port),
                                        cx,
                                    );
                                }))
                                .child(i18n_rt::btn_release_port(loc)),
                        )
                        .child(
                            div()
                                .id(("port-force-kill", pid_port_id))
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(if confirm_armed { p.danger } else { p.surface })
                                .border_1()
                                .border_color(p.danger)
                                .hover(|s| {
                                    s.bg(if confirm_armed {
                                        p.danger
                                    } else {
                                        p.danger_soft
                                    })
                                })
                                .text_size(px(11.0))
                                .text_color(if confirm_armed {
                                    rgb(0xffffff)
                                } else {
                                    p.danger
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.arm_or_confirm_force_kill(port_kill_tok.clone(), cx) {
                                        this.action_terminate_single_pid(
                                            target_kill.clone(),
                                            true,
                                            SingleKillFollowUp::ReleasePort(port),
                                            cx,
                                        );
                                    }
                                }))
                                .child(i18n_rt::btn_force_kill_short(loc, confirm_armed)),
                        )
                    }),
            )
            .into_any_element()
    }
}
