//! 「运行监控」子视图：孤儿与后台暗桩进程溯源闭环（联动自启动与深度清理）+ 零 `lsof` 本地端口雷达。

use std::path::Path;

use appcycle_core::fs_utils::{home_dir, shorten_home};
use appcycle_core::process::copy_to_clipboard;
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
use crate::runtime_actions::{PortCategoryFilter, SingleKillFollowUp, SingleProcTarget};
use crate::ui::{app_icon, badge, card};
use crate::views::roadmap_state::CleanupSubTab;

impl AppCycleView {
    pub(crate) fn render_runtime_orphans_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let q = self.runtime.search.query.trim().to_lowercase();
        let mut list: Vec<&OrphanProcessItem> = self
            .runtime
            .snapshot
            .orphans
            .iter()
            .filter(|o| {
                if q.is_empty() {
                    return true;
                }
                o.name.to_lowercase().contains(&q)
                    || o.exe_path.to_lowercase().contains(&q)
                    || o.pid.to_string().contains(&q)
            })
            .collect();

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
            .child(
                div()
                    .px(px(14.0))
                    .py(px(9.0))
                    .border_b_1()
                    .border_color(p.border)
                    .bg(p.surface_elevated)
                    .text_size(px(11.0))
                    .text_color(p.text_subtle)
                    .child("交叉比对运行进程 × 已安装应用 × launchd 自启动项：识别主软件未打开仍常驻后台或卸载后遗留的暗桩进程，支持一键终止并跳转禁用自启"),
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
                                        .child("当前未检测到孤儿残余进程或异常后台暗桩"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.text_subtle)
                                        .child("所有活跃后台组件均与当前正在运行的主应用正常对应"),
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
                                    .child(badge(item.kind.label(), k_bg, k_fg))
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
                                            format!("自启动：{}", lbl),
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
                            .child("定位"),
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
                                    .child("终止并管自启 →"),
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
                                .child("查孤儿残留 →"),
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
                                .child("结束"),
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
                                .child(if confirm_armed { "确认?" } else { "强杀" }),
                        )
                    }),
            )
            .into_any_element()
    }

    pub(crate) fn render_runtime_ports_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let q = self
            .runtime
            .search
            .query
            .trim()
            .trim_start_matches(':')
            .to_lowercase();
        let cat = self.runtime.port_filter;
        let list: Vec<&ListeningPortItem> = self
            .runtime
            .snapshot
            .ports
            .iter()
            .filter(|pt| {
                if !cat.matches(pt.port) {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                pt.port.to_string().contains(&q)
                    || pt.process_name.to_lowercase().contains(&q)
                    || pt.pid.to_string().contains(&q)
                    || pt
                        .project_cwd
                        .as_deref()
                        .is_some_and(|c| c.to_lowercase().contains(&q))
                    || pt
                        .host_family_name
                        .as_deref()
                        .is_some_and(|h| h.to_lowercase().contains(&q))
            })
            .collect();

        let chips = [
            (PortCategoryFilter::All, "全部端口"),
            (PortCategoryFilter::WebFrontend, "Web 前端 (3000/5173/8080)"),
            (PortCategoryFilter::BackendApi, "后端服务 (4000-9090)"),
            (PortCategoryFilter::DatabaseCache, "数据库与缓存"),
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
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(div().flex().items_center().gap(px(6.0)).children(
                        chips.into_iter().enumerate().map(|(i, (f, label))| {
                            let active = cat == f;
                            div()
                                .id(("port-cat-chip", i))
                                .cursor_pointer()
                                .px(px(9.0))
                                .py(px(4.0))
                                .rounded(px(999.0))
                                .bg(if active { p.accent_soft } else { p.surface })
                                .border_1()
                                .border_color(if active { p.accent } else { p.border })
                                .text_size(px(11.0))
                                .text_color(if active { p.accent_text } else { p.text_muted })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.runtime.port_filter = f;
                                    cx.notify();
                                }))
                                .child(label)
                        }),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child("支持按 ⌘K 输入 :3000 全局秒查杀"),
                    ),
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
                                .child("当前筛选条件下没有检测到监听中的本地端口"),
                        )
                    })
                    .children(
                        list.into_iter()
                            .enumerate()
                            .map(|(idx, pt)| self.render_port_row(idx, pt, cx)),
                    ),
            )
            .into_any_element()
    }

    fn render_port_row(
        &self,
        _idx: usize,
        pt: &ListeningPortItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                                    .child(badge(
                                        pt.bind_addr.clone(),
                                        p.surface_elevated,
                                        p.text_subtle,
                                    ))
                                    .when_some(pt.host_family_name.clone(), |d, host| {
                                        if host != pt.process_name {
                                            d.child(badge(
                                                format!("宿主：{}", host),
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
                                        format!("工作目录：{}", cwd)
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
                                    this.set_toast(format!("已复制 {}", endpoint_to_copy), cx);
                                }
                            }))
                            .child("复制地址"),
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
                                .child("目录"),
                        )
                    })
                    .when(!pt.is_protected, |d| {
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
                                .child("释放端口"),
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
                                .child(if confirm_armed { "确认?" } else { "强杀" }),
                        )
                    }),
            )
            .into_any_element()
    }
}
