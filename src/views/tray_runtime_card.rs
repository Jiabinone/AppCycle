//! 快捷状态面板「统一内存压力与高占应用快退」紧凑卡片组件。

use std::collections::HashSet;

use appcycle_core::format_size;
use appcycle_core::proc_ffi::{MemoryPressure, PortProtocol, SystemMemorySnapshot};
use appcycle_core::runtime::ListeningPortItem;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::NavSection;
use crate::i18n::{Locale, current_locale, pick_for, runtime as i18n_rt};
use crate::runtime_actions::{PortCategoryFilter, RuntimeSubTab};
use crate::theme::Palette;
use crate::ui::{badge, progress_bar};
use crate::views::tray_popover::TrayPopoverView;

#[derive(Clone)]
pub(crate) struct PopoverTopConsumer {
    pub(crate) family_key: String,
    pub(crate) name: String,
    pub(crate) footprint_bytes: u64,
    pub(crate) process_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PopoverActivePort {
    pub(crate) port: u16,
    pub(crate) process_name: String,
}

fn is_common_dev_port(port: u16) -> bool {
    PortCategoryFilter::WebFrontend.matches(port)
        || PortCategoryFilter::BackendApi.matches(port)
        || PortCategoryFilter::DatabaseCache.matches(port)
}

pub(crate) fn select_popover_active_ports(
    ports: &[ListeningPortItem],
) -> (usize, Vec<PopoverActivePort>) {
    let total = ports.len();
    let mut tcp_ports: Vec<&ListeningPortItem> = ports
        .iter()
        .filter(|pt| pt.protocol == PortProtocol::Tcp && pt.port > 0)
        .collect();
    tcp_ports.sort_by_key(|pt| (!is_common_dev_port(pt.port), pt.port));

    let mut seen = HashSet::new();
    let mut picked = Vec::with_capacity(3);
    for pt in tcp_ports {
        if seen.insert(pt.port) {
            picked.push(PopoverActivePort {
                port: pt.port,
                process_name: pt.process_name.clone(),
            });
            if picked.len() >= 3 {
                break;
            }
        }
    }
    (total, picked)
}

impl TrayPopoverView {
    fn jump_to_ports_radar(&mut self, filter_port: Option<u16>, cx: &mut Context<Self>) {
        self.mark_inactive();
        crate::close_tray_popover();
        cx.defer(move |cx| {
            crate::open_or_focus_main_window(cx, Some(NavSection::Runtime), false);
            if let Some(s) = cx.try_global::<crate::GlobalTrayState>().cloned()
                && let Some(ent) = s.main_entity.borrow().clone()
            {
                ent.update(cx, |view, cx| {
                    view.runtime.tab = RuntimeSubTab::Ports;
                    view.runtime.port_filter = PortCategoryFilter::All;
                    view.runtime.search.clear();
                    if let Some(port) = filter_port {
                        view.runtime.search.paste_clean(&port.to_string());
                    }
                    view.refresh_runtime_now(true, cx);
                    cx.notify();
                });
            }
        });
    }

    pub(crate) fn render_tray_runtime_card(
        &self,
        mem: SystemMemorySnapshot,
        top_consumers: Vec<PopoverTopConsumer>,
        active_port_count: usize,
        active_ports: Vec<PopoverActivePort>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let (pill_bg, pill_fg) = match mem.pressure {
            MemoryPressure::Normal => (p.success_soft, p.success),
            MemoryPressure::Warning => (p.warning_soft, p.warning),
            MemoryPressure::Critical => (p.danger_soft, p.danger),
        };
        let bar_color = match mem.pressure {
            MemoryPressure::Normal => p.success,
            MemoryPressure::Warning => p.warning,
            MemoryPressure::Critical => p.danger,
        };
        let mem_summary = if mem.total_bytes > 0 {
            format!(
                "{} / {}",
                format_size(mem.used_bytes),
                format_size(mem.total_bytes)
            )
        } else {
            pick_for(loc, "采集中…", "Sampling…").into()
        };
        let swap_summary = if mem.swap_used_bytes > 0 {
            i18n_rt::tray_swap_summary(
                loc,
                &format_size(mem.compressed_bytes),
                &format_size(mem.swap_used_bytes),
            )
        } else {
            i18n_rt::tray_app_summary(
                loc,
                &format_size(mem.app_bytes),
                &format_size(mem.compressed_bytes),
            )
        };

        div()
            .p(px(10.0))
            .rounded(px(10.0))
            .bg(p.bg)
            .border_1()
            .border_color(if mem.pressure == MemoryPressure::Critical {
                p.danger
            } else {
                p.border
            })
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(loc, "统一内存", "Memory")),
                            )
                            .child(badge(
                                i18n_rt::tray_pressure_badge(loc, mem.pressure),
                                pill_bg,
                                pill_fg,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(mem_summary),
                    ),
            )
            .child(progress_bar(mem.used_ratio(), bar_color, p, 5.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(10.0))
                    .child(div().text_color(p.text_subtle).child(swap_summary))
                    .child(
                        div()
                            .id("pop-open-runtime")
                            .cursor_pointer()
                            .text_color(p.accent_text)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.mark_inactive();
                                crate::close_tray_popover();
                                cx.defer(|cx| {
                                    crate::open_or_focus_main_window(
                                        cx,
                                        Some(NavSection::Runtime),
                                        false,
                                    );
                                    if let Some(s) =
                                        cx.try_global::<crate::GlobalTrayState>().cloned()
                                        && let Some(ent) = s.main_entity.borrow().clone()
                                    {
                                        ent.update(cx, |view, cx| {
                                            view.runtime.tab = RuntimeSubTab::Families;
                                            view.refresh_runtime_now(false, cx);
                                        });
                                    }
                                });
                            }))
                            .child(pick_for(loc, "运行监控 →", "Runtime →")),
                    ),
            )
            .when(!top_consumers.is_empty(), |d| {
                d.child(
                    div()
                        .pt(px(4.0))
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .children(top_consumers.into_iter().map(|item| {
                            let fkey = item.family_key;
                            let fid = crate::views::runtime_family_row::stable_elem_id(&fkey);
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .text_size(px(11.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .text_color(p.text)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(item.name),
                                        )
                                        .when(item.process_count > 1, |row| {
                                            row.child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(10.0))
                                                    .text_color(p.text_subtle)
                                                    .child(format!("×{}", item.process_count)),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_color(p.text_muted)
                                                .child(format_size(item.footprint_bytes)),
                                        )
                                        .child(
                                            div()
                                                .id(("pop-quit-top", fid))
                                                .cursor_pointer()
                                                .px(px(6.0))
                                                .py(px(1.5))
                                                .rounded(px(5.0))
                                                .bg(p.surface_elevated)
                                                .border_1()
                                                .border_color(p.border_strong)
                                                .hover(|s| {
                                                    s.bg(p.danger_soft).border_color(p.danger)
                                                })
                                                .text_size(px(10.0))
                                                .text_color(p.text_muted)
                                                .on_click(move |_, _, cx| {
                                                    if let Some(s) = cx
                                                        .try_global::<crate::GlobalTrayState>()
                                                        .cloned()
                                                        && let Some(ent) =
                                                            s.main_entity.borrow().clone()
                                                    {
                                                        let k = fkey.clone();
                                                        ent.update(cx, |view, cx| {
                                                            view.action_quit_family(k, false, cx);
                                                        });
                                                    }
                                                })
                                                .child(pick_for(loc, "退出", "Quit")),
                                        ),
                                )
                        })),
                )
            })
            .when(active_port_count > 0, |d| {
                d.child(
                    div()
                        .pt(px(5.0))
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(10.0))
                                .text_color(p.text_subtle)
                                .child(match loc {
                                    Locale::ZhHans => format!("监听端口 ({})", active_port_count),
                                    Locale::En => format!("Listening ({})", active_port_count),
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .overflow_hidden()
                                .children(active_ports.into_iter().map(|item| {
                                    let port = item.port;
                                    div()
                                        .id(("pop-active-port", port as usize))
                                        .cursor_pointer()
                                        .min_w(px(0.0))
                                        .max_w(px(72.0))
                                        .px(px(5.0))
                                        .py(px(1.5))
                                        .rounded(px(5.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .hover(|s| s.bg(p.accent_soft).border_color(p.accent))
                                        .flex()
                                        .items_center()
                                        .gap(px(3.0))
                                        .overflow_hidden()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.jump_to_ports_radar(Some(port), cx);
                                        }))
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.accent_text)
                                                .child(format!(":{}", port)),
                                        )
                                        .child(
                                            div()
                                                .min_w(px(0.0))
                                                .text_size(px(10.0))
                                                .text_color(p.text_subtle)
                                                .truncate()
                                                .child(item.process_name),
                                        )
                                })),
                        )
                        .child(
                            div()
                                .id("pop-open-ports-radar")
                                .flex_shrink_0()
                                .cursor_pointer()
                                .text_size(px(10.0))
                                .text_color(p.accent_text)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.jump_to_ports_radar(None, cx);
                                }))
                                .child(pick_for(loc, "端口雷达 →", "Ports →")),
                        ),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_port(port: u16, protocol: PortProtocol, name: &str) -> ListeningPortItem {
        ListeningPortItem {
            port,
            protocol,
            bind_addr: "127.0.0.1".into(),
            pid: 1000 + u32::from(port),
            start_tvsec: 100,
            process_name: name.into(),
            exe_path: format!("/usr/local/bin/{name}"),
            icon_png_path: None,
            icon_text: "PT".into(),
            icon_color: 0x2563eb,
            project_cwd: None,
            host_family_name: None,
            host_app_id: None,
            footprint_bytes: 1024,
            is_protected: false,
        }
    }

    #[test]
    fn select_popover_active_ports_prioritizes_dev_ports_dedupes_and_caps_at_three() {
        let (n0, p0) = select_popover_active_ports(&[]);
        assert_eq!(n0, 0);
        assert!(p0.is_empty());

        let udp_only = vec![mk_port(5353, PortProtocol::Udp, "mDNSResponder")];
        let (n1, p1) = select_popover_active_ports(&udp_only);
        assert_eq!(n1, 1);
        assert!(p1.is_empty());

        let mixed = vec![
            mk_port(22, PortProtocol::Tcp, "sshd"),
            mk_port(5353, PortProtocol::Udp, "mDNSResponder"),
            mk_port(8080, PortProtocol::Tcp, "java"),
            mk_port(3000, PortProtocol::Tcp, "node"),
            mk_port(3000, PortProtocol::Tcp, "node-worker"),
            mk_port(5432, PortProtocol::Tcp, "postgres"),
            mk_port(5173, PortProtocol::Tcp, "vite"),
        ];
        let (n2, p2) = select_popover_active_ports(&mixed);
        assert_eq!(n2, 7);
        assert_eq!(
            p2,
            vec![
                PopoverActivePort {
                    port: 3000,
                    process_name: "node".into(),
                },
                PopoverActivePort {
                    port: 5173,
                    process_name: "vite".into(),
                },
                PopoverActivePort {
                    port: 5432,
                    process_name: "postgres".into(),
                },
            ]
        );
    }
}
