use std::sync::{Mutex, MutexGuard, OnceLock};

use appcycle_core::HistoryKind;
use appcycle_core::brew_manage::doctor::{
    BrewDoctorCategory, BrewDoctorReport, format_brew_doctor_markdown, run_brew_doctor,
};
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::i18n::Locale;
use appcycle_core::plist_safe::sanitize_terminal_text;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

const MAX_DETAIL_LINES: usize = 6;
const MAX_DETAIL_CHARS: usize = 360;

#[derive(Default)]
struct BrewDoctorUiState {
    running: bool,
    expanded: bool,
    report: Option<BrewDoctorReport>,
    error: Option<String>,
}

static BREW_DOCTOR_UI: OnceLock<Mutex<BrewDoctorUiState>> = OnceLock::new();

fn lock_doctor_state() -> MutexGuard<'static, BrewDoctorUiState> {
    let mtx = BREW_DOCTOR_UI.get_or_init(|| Mutex::new(BrewDoctorUiState::default()));
    mtx.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn doctor_summary_text(report: &BrewDoctorReport, loc: Locale) -> String {
    if report.healthy {
        pick_for(loc, "环境健康 · Ready to brew", "Healthy · Ready to brew").to_string()
    } else if !report.warnings.is_empty() {
        match loc {
            Locale::ZhHans => format!("发现 {} 项 Homebrew 环境告警", report.warnings.len()),
            Locale::En => {
                let noun = if report.warnings.len() == 1 {
                    "warning"
                } else {
                    "warnings"
                };
                format!("Found {} Homebrew {}", report.warnings.len(), noun)
            }
        }
    } else {
        pick_for(
            loc,
            "brew doctor 返回非零状态，请查看诊断输出",
            "brew doctor exited with non-zero status; check output",
        )
        .to_string()
    }
}

pub(super) fn warning_count_badge(count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("{} 项告警", count),
        Locale::En => {
            let noun = if count == 1 { "Warning" } else { "Warnings" };
            format!("{} {}", count, noun)
        }
    }
}

pub(super) fn doctor_error_toast(err: &str, loc: Locale) -> String {
    let clean = sanitize_terminal_text(err);
    match loc {
        Locale::ZhHans => format!("环境诊断失败：{}", clean),
        Locale::En => format!("Brew Doctor failed: {}", clean),
    }
}

pub(super) fn doctor_copy_report_toast(res: &Result<(), String>, loc: Locale) -> String {
    match res {
        Ok(()) => pick_for(
            loc,
            "已复制环境诊断报告到剪贴板（Markdown）",
            "Copied Brew Doctor report to clipboard (Markdown)",
        )
        .to_string(),
        Err(e) => match loc {
            Locale::ZhHans => format!("复制诊断报告失败：{}", sanitize_terminal_text(e)),
            Locale::En => format!("Failed to copy report: {}", sanitize_terminal_text(e)),
        },
    }
}

pub(super) fn doctor_copy_cmd_toast(cmd: &str, res: &Result<(), String>, loc: Locale) -> String {
    let clean = sanitize_terminal_text(cmd);
    match res {
        Ok(()) => match loc {
            Locale::ZhHans => format!("已复制建议命令：{}", clean),
            Locale::En => format!("Copied command: {}", clean),
        },
        Err(e) => match loc {
            Locale::ZhHans => format!("复制命令失败：{}", sanitize_terminal_text(e)),
            Locale::En => format!("Failed to copy command: {}", sanitize_terminal_text(e)),
        },
    }
}

pub(super) fn compact_detail(detail: &str) -> String {
    let mut lines: Vec<String> = detail
        .lines()
        .map(|l| sanitize_terminal_text(l.trim_end()))
        .filter(|l| !l.trim().is_empty())
        .collect();
    let truncated_lines = lines.len() > MAX_DETAIL_LINES;
    if truncated_lines {
        lines.truncate(MAX_DETAIL_LINES);
    }
    let mut joined = lines.join("\n");
    if joined.chars().count() > MAX_DETAIL_CHARS {
        joined = joined.chars().take(MAX_DETAIL_CHARS).collect::<String>();
        joined.push('…');
    } else if truncated_lines {
        joined.push_str("\n…");
    }
    joined
}

fn category_colors(cat: BrewDoctorCategory, p: Palette) -> (Rgba, Rgba) {
    match cat {
        BrewDoctorCategory::BrokenSymlink => (p.danger_soft, p.danger),
        BrewDoctorCategory::UnlinkedKeg
        | BrewDoctorCategory::PathOrder
        | BrewDoctorCategory::XcodeClt => (p.warning_soft, p.warning),
        BrewDoctorCategory::StaleCacheOrDep => (p.accent_soft, p.accent_text),
        BrewDoctorCategory::General => (p.surface, p.text_muted),
    }
}

fn action_pill_btn(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .text_size(px(11.0))
        .text_color(p.text_muted)
        .hover(move |s| s.border_color(p.accent).text_color(p.text))
        .child(label.into())
}

impl AppCycleView {
    pub(super) fn trigger_brew_doctor(&mut self, cx: &mut Context<Self>) {
        {
            let mut st = lock_doctor_state();
            if st.running {
                return;
            }
            st.running = true;
            st.error = None;
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_brew_doctor() })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                let mut st = lock_doctor_state();
                st.running = false;
                st.expanded = true;
                match res {
                    Ok(report) => {
                        let summary = doctor_summary_text(&report, loc);
                        st.report = Some(report);
                        st.error = None;
                        drop(st);
                        view.push_history(
                            HistoryKind::Config,
                            pick_for(loc, "Homebrew 环境诊断", "Homebrew Doctor").into(),
                            summary.clone(),
                            None,
                        );
                        view.set_toast(summary, cx);
                    }
                    Err(err) => {
                        let clean_err = sanitize_terminal_text(&err);
                        st.error = Some(clean_err.clone());
                        drop(st);
                        view.set_toast(doctor_error_toast(&clean_err, loc), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(super) fn render_brew_doctor_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let (p, loc) = (self.p(), current_locale());
        let (running, has_report, healthy, warn_count, expanded) = {
            let st = lock_doctor_state();
            (
                st.running,
                st.report.is_some(),
                st.report.as_ref().is_some_and(|r| r.healthy),
                st.report.as_ref().map_or(0, |r| r.warnings.len()),
                st.expanded,
            )
        };

        let label = if running {
            pick_for(loc, "诊断中…", "Checking…").to_string()
        } else if has_report && !expanded && !healthy && warn_count > 0 {
            match loc {
                Locale::ZhHans => format!("环境诊断 ({})", warn_count),
                Locale::En => format!("Brew Doctor ({})", warn_count),
            }
        } else {
            pick_for(loc, "环境诊断", "Brew Doctor").to_string()
        };

        let (bg, border, fg) = if running {
            (p.accent_soft, p.accent, p.accent_text)
        } else if has_report && !healthy {
            (p.warning_soft, p.warning, p.warning)
        } else if has_report && healthy {
            (p.success_soft, p.success, p.success)
        } else {
            (p.surface_elevated, p.border_strong, p.text)
        };

        div()
            .id("btn-brew-doctor")
            .cursor_pointer()
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(11.0))
            .text_color(fg)
            .hover(move |s| s.border_color(p.accent))
            .on_click(cx.listener(|this, _, _, cx| {
                this.trigger_brew_doctor(cx);
            }))
            .child(label)
            .into_any_element()
    }

    pub(super) fn render_brew_doctor_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (expanded, report, error) = {
            let st = lock_doctor_state();
            (st.expanded, st.report.clone(), st.error.clone())
        };
        if !expanded || (report.is_none() && error.is_none()) {
            return None;
        }

        let (p, loc) = (self.p(), current_locale());
        let status_badge = if error.is_some() {
            badge(
                pick_for(loc, "诊断失败", "Check Failed"),
                p.danger_soft,
                p.danger,
            )
        } else if let Some(ref r) = report {
            if r.healthy {
                badge(
                    pick_for(loc, "环境健康 · Ready to brew", "Healthy · Ready to brew"),
                    p.success_soft,
                    p.success,
                )
            } else if !r.warnings.is_empty() {
                badge(
                    warning_count_badge(r.warnings.len(), loc),
                    p.warning_soft,
                    p.warning,
                )
            } else {
                badge(
                    pick_for(loc, "异常状态", "Non-zero Exit"),
                    p.warning_soft,
                    p.warning,
                )
            }
        } else {
            return None;
        };

        let report_for_copy = report.clone();
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(pick_for(loc, "Homebrew 环境健康诊断", "Homebrew Doctor")),
                    )
                    .child(status_badge),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(6.0))
                    .when_some(report_for_copy, |d, rep| {
                        d.child(
                            action_pill_btn(
                                "btn-brew-doctor-copy-report",
                                pick_for(loc, "复制报告", "Copy Report"),
                                p,
                            )
                            .text_color(p.text)
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let loc = current_locale();
                                    let md = format_brew_doctor_markdown(&rep, loc);
                                    let res = copy_text_to_clipboard(&md);
                                    this.set_toast(doctor_copy_report_toast(&res, loc), cx);
                                },
                            )),
                        )
                    })
                    .child(
                        action_pill_btn(
                            "btn-brew-doctor-collapse",
                            pick_for(loc, "收起", "Collapse"),
                            p,
                        )
                        .on_click(cx.listener(|_this, _, _, cx| {
                            lock_doctor_state().expanded = false;
                            cx.notify();
                        })),
                    ),
            );

        let body: AnyElement = if let Some(err_msg) = error {
            div()
                .rounded(px(8.0))
                .bg(p.danger_soft)
                .border_1()
                .border_color(p.danger)
                .p(px(10.0))
                .text_size(px(12.0))
                .text_color(p.danger)
                .child(err_msg)
                .into_any_element()
        } else {
            let r = report?;
            if r.healthy && r.warnings.is_empty() {
                div()
                    .text_size(px(12.0))
                    .text_color(p.text_muted)
                    .child(pick_for(
                        loc,
                        "系统 Homebrew 环境状态正常，未发现未链接 Keg、失效符号链接或路径配置问题。",
                        "Your system is ready to brew. No unlinked kegs, broken symlinks, or PATH issues found.",
                    ))
                    .into_any_element()
            } else if !r.warnings.is_empty() {
                let items = r.warnings.iter().enumerate().map(|(idx, w)| {
                    let (cbg, cfg) = category_colors(w.category, p);
                    let detail_txt = compact_detail(&w.detail);
                    let cmd_opt = w.suggested_cmd.clone();

                    div()
                        .id(("brew-doctor-warn", idx))
                        .flex_shrink_0()
                        .rounded(px(8.0))
                        .bg(p.surface_elevated)
                        .border_1()
                        .border_color(p.border)
                        .p(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.0))
                                .child(badge(w.category.label(loc), cbg, cfg))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child(sanitize_terminal_text(&w.title)),
                                ),
                        )
                        .when(!detail_txt.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(detail_txt),
                            )
                        })
                        .when_some(cmd_opt, |d, cmd| {
                            let cmd_copy = cmd.clone();
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .child(sanitize_terminal_text(&cmd)),
                                    )
                                    .child(
                                        action_pill_btn(
                                            format!("btn-brew-doctor-copy-cmd-{idx}"),
                                            pick_for(loc, "复制命令", "Copy Cmd"),
                                            p,
                                        )
                                        .text_color(p.accent_text)
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                let loc = current_locale();
                                                let res = copy_text_to_clipboard(&cmd_copy);
                                                this.set_toast(
                                                    doctor_copy_cmd_toast(&cmd_copy, &res, loc),
                                                    cx,
                                                );
                                            }),
                                        ),
                                    ),
                            )
                        })
                });
                div()
                    .id("brew-doctor-warnings-scroll")
                    .max_h(px(240.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(items)
                    .into_any_element()
            } else {
                div()
                    .rounded(px(8.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .p(px(10.0))
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .child(compact_detail(&r.raw_output))
                    .into_any_element()
            }
        };

        Some(
            card(p)
                .flex_shrink_0()
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(header)
                .child(body)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::brew_manage::doctor::BrewDoctorWarning;

    #[test]
    fn doctor_toast_and_summary_helpers_localize_cleanly() {
        let healthy = BrewDoctorReport {
            healthy: true,
            warnings: vec![],
            raw_output: "Your system is ready to brew.".into(),
        };
        assert_eq!(
            doctor_summary_text(&healthy, Locale::ZhHans),
            "环境健康 · Ready to brew"
        );
        assert_eq!(
            doctor_summary_text(&healthy, Locale::En),
            "Healthy · Ready to brew"
        );

        let warn_report = BrewDoctorReport {
            healthy: false,
            warnings: vec![BrewDoctorWarning {
                category: BrewDoctorCategory::UnlinkedKeg,
                title: "Unlinked keg".into(),
                detail: String::new(),
                suggested_cmd: Some("brew link node".into()),
            }],
            raw_output: String::new(),
        };
        assert!(doctor_summary_text(&warn_report, Locale::ZhHans).contains("1 项"));
        assert!(doctor_summary_text(&warn_report, Locale::En).contains("1 Homebrew warning"));
        assert_eq!(warning_count_badge(2, Locale::En), "2 Warnings");
        assert_eq!(warning_count_badge(2, Locale::ZhHans), "2 项告警");

        let copy_cmd_ok = doctor_copy_cmd_toast("brew cleanup", &Ok(()), Locale::En);
        assert!(copy_cmd_ok.contains("brew cleanup"));
        let copy_rep_err = doctor_copy_report_toast(&Err("pbcopy fail".into()), Locale::ZhHans);
        assert!(copy_rep_err.contains("失败"));
    }

    #[test]
    fn compact_detail_bounds_lines_and_strips_ansi() {
        let input = "line1\x1b[31m\nline2\nline3\nline4\nline5\nline6\nline7\nline8";
        let out = compact_detail(input);
        assert!(!out.contains('\x1b'));
        assert!(out.contains("line6"));
        assert!(!out.contains("line7"));
        assert!(out.ends_with('…'));
    }
}
