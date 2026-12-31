//! 「运行监控 -> 应用家族」单行可展开家族卡片与子进程明细列表渲染。

use appcycle_core::format_size;
use appcycle_core::runtime::AppFamilyUsage;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, runtime as i18n_rt};
use crate::runtime_actions::{SingleKillFollowUp, SingleProcTarget};
use crate::ui::{app_icon, badge};

/// 基于业务唯一键生成稳定的 GPUI Element ID，防止 2.5s 动态重排导致按钮悬停与点击错位。
pub(crate) fn stable_elem_id(key: &str) -> usize {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in key.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h as usize) | 1
}

impl AppCycleView {
    pub(crate) fn render_family_card(
        &self,
        _idx: usize,
        fam: &AppFamilyUsage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let fid = stable_elem_id(&fam.family_key);
        let is_multi_proc = fam.process_count > 1;
        let expanded = is_multi_proc && self.runtime.expanded_families.contains(&fam.family_key);
        let single_member = if fam.process_count == 1 {
            fam.members.first()
        } else {
            None
        };
        let single_inspected = single_member
            .is_some_and(|m| crate::views::runtime_page::focus_freeze::is_process_inspected(m.pid));
        let card_active = expanded || single_inspected;
        let frozen = fam.is_frozen();
        let partial_frozen = fam.is_partially_frozen();
        let kill_token = format!("fam:{}", fam.family_key);
        let confirm_armed = self.runtime.confirm_kill_token.as_deref() == Some(kill_token.as_str());
        let fkey_toggle = fam.family_key.clone();
        let fkey_freeze = fam.family_key.clone();
        let fkey_restart = fam.family_key.clone();
        let fkey_quit = fam.family_key.clone();
        let fkey_kill = fam.family_key.clone();
        let linked_app_id = fam.app_id;

        let cpu_color = if fam.total_cpu_pct >= 100.0 {
            p.danger
        } else if fam.total_cpu_pct >= 30.0 {
            p.warning
        } else {
            p.text_subtle
        };

        let mut wrap = div()
            .rounded(px(9.0))
            .bg(if card_active {
                p.surface_elevated
            } else {
                p.bg
            })
            .border_1()
            .border_color(if frozen {
                p.warning
            } else if card_active {
                p.border_strong
            } else {
                p.border
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .id(("rt-fam-hdr", fid))
                    .when(is_multi_proc, |d| {
                        d.cursor_pointer().hover(|s| s.bg(p.surface_hover))
                    })
                    .px(px(12.0))
                    .py(px(9.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_multi_proc {
                            if !this.runtime.expanded_families.remove(&fkey_toggle) {
                                this.runtime.expanded_families.insert(fkey_toggle.clone());
                            }
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(
                                div()
                                    .w(px(12.0))
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .child(if fam.process_count <= 1 {
                                        "·"
                                    } else if expanded {
                                        "▾"
                                    } else {
                                        "▸"
                                    }),
                            )
                            .child(app_icon(
                                fam.icon_png_path.clone(),
                                fam.icon_text.clone(),
                                fam.icon_color,
                                32.0,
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
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .child(fam.display_name.clone()),
                                            )
                                            .when(fam.process_count > 1, |d| {
                                                d.child(badge(
                                                    i18n_rt::badge_proc_count(
                                                        loc,
                                                        fam.process_count,
                                                    ),
                                                    p.track,
                                                    p.text_muted,
                                                ))
                                            })
                                            .when(frozen, |d| {
                                                d.child(badge(
                                                    if partial_frozen {
                                                        pick_for(
                                                            loc,
                                                            "部分冻结",
                                                            "Partially Frozen",
                                                        )
                                                    } else {
                                                        pick_for(loc, "已冻结", "Frozen")
                                                    },
                                                    p.warning_soft,
                                                    p.warning,
                                                ))
                                            })
                                            .when(fam.has_rosetta, |d| {
                                                d.child(badge(
                                                    pick_for(loc, "Intel 转译", "Rosetta"),
                                                    p.warning_soft,
                                                    p.warning,
                                                ))
                                            })
                                            .when(fam.is_protected, |d| {
                                                d.child(badge(
                                                    pick_for(loc, "系统保护", "Protected"),
                                                    p.track,
                                                    p.text_subtle,
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child(i18n_rt::lead_pid_line(
                                                loc,
                                                fam.lead_pid,
                                                fam.bundle_id
                                                    .as_deref()
                                                    .or(fam.app_path.as_deref()),
                                            ))
                                            .when_some(linked_app_id, |d, aid| {
                                                d.child(
                                                    div()
                                                        .id(("rt-goto-app", fid))
                                                        .cursor_pointer()
                                                        .text_color(p.accent_text)
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.focus_app_in_list(
                                                                    aid, false, cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(pick_for(
                                                            loc,
                                                            "应用详情 →",
                                                            "App Details →",
                                                        )),
                                                )
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .w(px(84.0))
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(format_size(fam.total_footprint_bytes)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(cpu_color)
                                            .child(format!("CPU {:.1}%", fam.total_cpu_pct)),
                                    ),
                            )
                            .when(single_member.is_some() || !fam.is_protected, |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .when_some(single_member.cloned(), |btns, mem| {
                                            let m_pid = mem.pid;
                                            let m_exe = mem.exe_path.clone();
                                            btns.child(
                                                div()
                                                    .id(("rt-fam-inspect", fid))
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(4.0))
                                                    .rounded(px(6.0))
                                                    .bg(if single_inspected {
                                                        p.accent_soft
                                                    } else {
                                                        p.surface
                                                    })
                                                    .border_1()
                                                    .border_color(if single_inspected {
                                                        p.accent
                                                    } else {
                                                        p.border_strong
                                                    })
                                                    .hover(|s| {
                                                        s.bg(p.surface_hover).border_color(p.accent)
                                                    })
                                                    .text_size(px(11.0))
                                                    .text_color(if single_inspected {
                                                        p.accent_text
                                                    } else {
                                                        p.text_muted
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.trigger_inspect_process_pid(
                                                            m_pid,
                                                            m_exe.clone(),
                                                            cx,
                                                        );
                                                    }))
                                                    .child(pick_for(loc, "检视", "Inspect")),
                                            )
                                        })
                                        .when(!fam.is_protected, |btns| {
                                            btns.child(
                                                div()
                                                    .id(("rt-btn-freeze", fid))
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(4.0))
                                                    .rounded(px(6.0))
                                                    .bg(if frozen {
                                                        p.warning_soft
                                                    } else {
                                                        p.surface
                                                    })
                                                    .border_1()
                                                    .border_color(if frozen {
                                                        p.warning
                                                    } else {
                                                        p.border_strong
                                                    })
                                                    .hover(|s| s.bg(p.surface_hover))
                                                    .text_size(px(11.0))
                                                    .text_color(if frozen {
                                                        p.warning
                                                    } else {
                                                        p.text_muted
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.action_toggle_freeze_family(
                                                            fkey_freeze.clone(),
                                                            cx,
                                                        );
                                                    }))
                                                    .child(if frozen {
                                                        pick_for(loc, "恢复", "Resume")
                                                    } else {
                                                        pick_for(loc, "冻结", "Freeze")
                                                    }),
                                            )
                                            .when(fam.app_path.is_some(), |btns| {
                                                btns.child(
                                                    div()
                                                        .id(("rt-btn-restart", fid))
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
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.action_quit_family(
                                                                    fkey_restart.clone(),
                                                                    true,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(pick_for(
                                                            loc,
                                                            "重启释放",
                                                            "Relaunch",
                                                        )),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id(("rt-btn-quit", fid))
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
                                                        cx.stop_propagation();
                                                        this.action_quit_family(
                                                            fkey_quit.clone(),
                                                            false,
                                                            cx,
                                                        );
                                                    }))
                                                    .child(pick_for(loc, "退出", "Quit")),
                                            )
                                            .child(
                                                div()
                                                    .id(("rt-btn-kill", fid))
                                                    .cursor_pointer()
                                                    .px(px(8.0))
                                                    .py(px(4.0))
                                                    .rounded(px(6.0))
                                                    .bg(if confirm_armed {
                                                        p.danger
                                                    } else {
                                                        p.surface
                                                    })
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
                                                        gpui::rgb(0xffffff)
                                                    } else {
                                                        p.danger
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        if this.arm_or_confirm_force_kill(
                                                            kill_token.clone(),
                                                            cx,
                                                        ) {
                                                            this.action_force_kill_family(
                                                                fkey_kill.clone(),
                                                                cx,
                                                            );
                                                        }
                                                    }))
                                                    .child(if confirm_armed {
                                                        pick_for(loc, "确认强退?", "Confirm?")
                                                    } else {
                                                        pick_for(loc, "强退", "Force Quit")
                                                    }),
                                            )
                                        }),
                                )
                            }),
                    ),
            );

        if expanded {
            let cap = 24usize;
            let extra = fam.members.len().saturating_sub(cap);
            let is_prot = fam.is_protected;
            wrap = wrap.child(
                div()
                    .px(px(14.0))
                    .pb(px(9.0))
                    .pt(px(4.0))
                    .border_t_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .children(fam.members.iter().take(cap).map(|mem| {
                        let m_pid_id = mem.pid as usize;
                        let sub_can_kill = !is_prot
                            && !appcycle_core::proc_ffi::is_critical_protected_process(
                                mem.pid,
                                &mem.exe_path,
                                &mem.name,
                            );
                        let m_target = SingleProcTarget {
                            pid: mem.pid,
                            start_tvsec: mem.start_tvsec,
                            exe_path: mem.exe_path.clone(),
                            proc_name: mem.name.clone(),
                        };
                        let insp_pid = mem.pid;
                        let insp_exe = mem.exe_path.clone();
                        let insp_active =
                            crate::views::runtime_page::focus_freeze::is_process_inspected(mem.pid);
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .text_size(px(11.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(7.0))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .w(px(62.0))
                                                    .flex_shrink_0()
                                                    .text_color(p.text_subtle)
                                                    .child(format!("PID {}", mem.pid)),
                                            )
                                            .child(
                                                div()
                                                    .text_color(p.text_muted)
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .child(mem.name.clone()),
                                            )
                                            .when(mem.is_rosetta, |d| {
                                                d.child(badge("Intel", p.warning_soft, p.warning))
                                            })
                                            .when(mem.is_frozen, |d| {
                                                d.child(badge(
                                                    pick_for(loc, "冻结", "Frozen"),
                                                    p.warning_soft,
                                                    p.warning,
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_color(p.text_subtle)
                                                    .child(format!("CPU {:.1}%", mem.cpu_pct)),
                                            )
                                            .child(
                                                div()
                                                    .w(px(64.0))
                                                    .flex()
                                                    .justify_end()
                                                    .text_color(p.text_muted)
                                                    .child(format_size(mem.footprint_bytes)),
                                            )
                                            .child(
                                                div()
                                                    .id(("rt-sub-inspect", m_pid_id))
                                                    .cursor_pointer()
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(4.0))
                                                    .bg(if insp_active {
                                                        p.accent_soft
                                                    } else {
                                                        p.surface
                                                    })
                                                    .border_1()
                                                    .border_color(if insp_active {
                                                        p.accent
                                                    } else {
                                                        p.border
                                                    })
                                                    .hover(|s| {
                                                        s.bg(p.surface_hover).border_color(p.accent)
                                                    })
                                                    .text_size(px(10.0))
                                                    .text_color(if insp_active {
                                                        p.accent_text
                                                    } else {
                                                        p.text_subtle
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.trigger_inspect_process_pid(
                                                            insp_pid,
                                                            insp_exe.clone(),
                                                            cx,
                                                        );
                                                    }))
                                                    .child(pick_for(loc, "参数", "Inspect")),
                                            )
                                            .when(sub_can_kill, |d| {
                                                d.child(
                                                    div()
                                                        .id(("rt-sub-kill", m_pid_id))
                                                        .cursor_pointer()
                                                        .px(px(6.0))
                                                        .py(px(1.5))
                                                        .rounded(px(4.0))
                                                        .bg(p.surface)
                                                        .border_1()
                                                        .border_color(p.border)
                                                        .hover(|s| {
                                                            s.bg(p.danger_soft)
                                                                .border_color(p.danger)
                                                        })
                                                        .text_size(px(10.0))
                                                        .text_color(p.text_subtle)
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.action_terminate_single_pid(
                                                                    m_target.clone(),
                                                                    false,
                                                                    SingleKillFollowUp::None,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(pick_for(loc, "结束", "End")),
                                                )
                                            }),
                                    ),
                            )
                            .when_some(
                                self.render_inline_process_inspector(mem.pid, cx),
                                |d, panel| d.child(panel),
                            )
                    }))
                    .when(extra > 0, |d| {
                        d.child(
                            div()
                                .px(px(8.0))
                                .pt(px(2.0))
                                .text_size(px(10.0))
                                .text_color(p.text_subtle)
                                .child(i18n_rt::extra_sub_procs(loc, extra)),
                        )
                    }),
            );
        }

        if let Some(mem) = single_member
            && let Some(panel) = self.render_process_inspector_drawer(mem.pid, cx)
        {
            wrap = wrap.child(
                div()
                    .px(px(12.0))
                    .pb(px(10.0))
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(p.border)
                    .child(panel),
            );
        }

        wrap.into_any_element()
    }
}
