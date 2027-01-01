use appcycle_core::HistoryKind;
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::doctor::{
    DoctorFinding, DoctorFixTarget, DoctorGrade, DoctorReport, DoctorSeverity,
    DoctorSeverityFilter, count_doctor_findings, export_doctor_json_to_downloads,
    filter_doctor_findings, fix_target_for_finding, memory_pressure_label_for,
    render_doctor_markdown, run_system_doctor,
};
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::models::format_size;
use appcycle_core::proc_ffi::MemoryPressure;
use appcycle_core::security_audit::SecurityAuditFilter;
use appcycle_core::security_profile::open_privacy_settings_pane;
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Rgba, Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::{AppCycleView, NavSection, StartupFilter};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::runtime_actions::RuntimeSubTab;
use crate::theme::Palette;
use crate::ui::{badge, card, progress_bar};
use crate::views::roadmap_state::{CleanupSubTab, SettingsSubTab, StartupSubTab};

#[path = "doctor_view/history_strip.rs"]
mod history_strip;

const METRIC_LABELS: [(&str, &str); 5] = [
    ("系统卷可用空间", "Disk Available"),
    ("快照与可清缓存", "Snapshots & Caches"),
    ("内存压力与孤儿", "Memory & Orphans"),
    ("重复应用与启动项", "Dupes & Startup"),
    ("完全磁盘访问 (FDA)", "Full Disk Access"),
];

impl AppCycleView {
    pub(crate) fn trigger_system_doctor(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.doctor.loading {
            return;
        }
        self.roadmap.doctor.loading = true;
        let settings = self.settings.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move {
                    let report = run_system_doctor(&settings);
                    history_strip::record_and_cache_doctor_run(&report);
                    report
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                let grade = report.score_label(loc);
                let toast = match loc {
                    Locale::ZhHans => format!("体检评分 {}/100（{grade}）", report.score),
                    Locale::En => format!("Health score {}/100 ({grade})", report.score),
                };
                view.roadmap.doctor.report = Some(report);
                view.roadmap.doctor.loading = false;
                view.roadmap.doctor.scanned_once = true;
                view.set_toast(toast, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn jump_to_doctor_fix(&mut self, target: DoctorFixTarget, cx: &mut Context<Self>) {
        let loc = current_locale();
        match target {
            DoctorFixTarget::LargeFiles => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::LargeFiles;
                if !self.roadmap.large_files.scanned_once {
                    self.trigger_large_files_scan(cx);
                }
            }
            DoctorFixTarget::ApfsSnapshots => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::ApfsSnapshots;
                if !self.roadmap.apfs_snapshots.scanned_once {
                    self.trigger_apfs_snapshots_scan(cx);
                }
            }
            DoctorFixTarget::ProjectPurge => {
                self.nav = NavSection::Cleanup;
                self.roadmap.cleanup_tab = CleanupSubTab::ProjectPurge;
                if !self.roadmap.purge.scanned_once {
                    self.trigger_purge_scan(cx);
                }
            }
            DoctorFixTarget::SecurityAuditDuplicates => {
                self.nav = NavSection::Settings;
                self.roadmap.settings_tab = SettingsSubTab::SecurityAudit;
                self.roadmap.security_audit.filter = SecurityAuditFilter::Duplicates;
            }
            DoctorFixTarget::RuntimeFamilies => {
                self.nav = NavSection::Runtime;
                self.runtime.tab = RuntimeSubTab::Families;
                self.refresh_runtime_now(false, cx);
            }
            DoctorFixTarget::RuntimeOrphans => {
                self.nav = NavSection::Runtime;
                self.runtime.tab = RuntimeSubTab::Orphans;
                self.refresh_runtime_now(false, cx);
            }
            DoctorFixTarget::StartupLaunchd => {
                self.nav = NavSection::Startup;
                self.roadmap.startup_tab = StartupSubTab::Launchd;
                self.startup_filter = if self.startup_items.iter().any(|i| i.missing_binary) {
                    StartupFilter::Missing
                } else {
                    StartupFilter::All
                };
            }
            DoctorFixTarget::SystemSettingsFda => match open_privacy_settings_pane("fda") {
                Ok(()) => self.set_toast(
                    pick_for(
                        loc,
                        "已打开系统设置中的完全磁盘访问权限，授权后可重新体检",
                        "Opened Full Disk Access in System Settings; re-run checkup after granting",
                    ),
                    cx,
                ),
                Err(e) => self.set_toast(e, cx),
            },
        }
        cx.notify();
    }

    pub(crate) fn render_doctor_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (loc, p) = (current_locale(), self.p());
        let st = &self.roadmap.doctor;
        let rep = st.report.as_ref();

        vstack(10.0)
            .flex_1()
            .min_h(px(0.0))
            .child(self.render_doctor_summary(rep, st.loading, st.scanned_once, loc, p, cx))
            .child(render_doctor_metrics_strip(rep, loc, p))
            .child(self.render_doctor_history_strip(loc, p, cx))
            .child(self.render_doctor_filter_bar(rep, loc, p, cx))
            .child(self.render_doctor_findings(rep, st.loading, loc, p, cx))
    }

    fn render_doctor_summary(
        &self,
        report: Option<&DoctorReport>,
        loading: bool,
        scanned_once: bool,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let run_label = if loading {
            pick_for(loc, "体检中…", "Checking…")
        } else if scanned_once {
            pick_for(loc, "重新体检", "Re-run")
        } else {
            pick_for(loc, "立即体检", "Run Checkup")
        };
        let run_colors = if loading {
            (p.surface_elevated, p.border, p.text_subtle)
        } else {
            (p.accent, p.accent, rgb(0xffffff))
        };
        let mut run_btn = action_btn("btn-doctor-run", run_colors, run_label);
        if !loading {
            run_btn = run_btn
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.trigger_system_doctor(cx)));
        }

        let mut actions = hstack(8.0).flex_shrink_0();
        if let Some(rep) = report {
            let (rep_md, rep_json) = (rep.clone(), rep.clone());
            let neutral = (p.surface_elevated, p.border_strong, p.text);
            let copy_btn = action_btn(
                "btn-doctor-copy-md",
                neutral,
                pick_for(loc, "复制 Markdown", "Copy Report"),
            )
            .cursor_pointer()
            .hover(move |s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                let cur = current_locale();
                match copy_text_to_clipboard(&render_doctor_markdown(&rep_md, cur)) {
                    Ok(()) => this.set_toast(
                        pick_for(
                            cur,
                            "已复制全机健康体检报告 (Markdown)",
                            "Copied system health report (Markdown)",
                        ),
                        cx,
                    ),
                    Err(e) => this.set_toast(e, cx),
                }
            }));
            let export_btn = action_btn(
                "btn-doctor-export-json",
                neutral,
                pick_for(loc, "导出 JSON", "Export JSON"),
            )
            .cursor_pointer()
            .hover(move |s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                let cur = current_locale();
                match export_doctor_json_to_downloads(&rep_json) {
                    Ok(path) => {
                        let short = shorten_home(&path);
                        let title =
                            pick_for(cur, "导出全机健康体检报告", "Exported system health report");
                        this.push_history(HistoryKind::Config, title.into(), short.clone(), None);
                        let msg = match cur {
                            Locale::ZhHans => format!("已导出体检 JSON 至 {short}"),
                            Locale::En => format!("Exported checkup JSON to {short}"),
                        };
                        this.set_toast(msg, cx);
                    }
                    Err(e) => this.set_toast(e, cx),
                }
            }));
            actions = actions.child(copy_btn).child(export_btn);
        }
        actions = actions.child(run_btn);

        let (score_str, grade_badge, meta_line, ratio, tone) = summary_presentation(report, loc, p);
        let score_block = div()
            .flex()
            .items_baseline()
            .gap(px(3.0))
            .child(
                div()
                    .text_size(px(26.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if report.is_some() { tone } else { p.text })
                    .child(score_str),
            )
            .child(txt(12.0, p.text_subtle, "/ 100"));

        card(p)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        vstack(4.0)
                            .flex_1()
                            .min_w(px(0.0))
                            .child(hstack(8.0).child(score_block).child(grade_badge))
                            .child(txt(11.0, p.text_muted, meta_line).truncate()),
                    )
                    .child(actions),
            )
            .child(progress_bar(ratio, tone, p, 6.0))
            .into_any_element()
    }

    fn render_doctor_filter_bar(
        &self,
        report: Option<&DoctorReport>,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.roadmap.doctor.filter;
        hstack(6.0)
            .flex_wrap()
            .children(
                DoctorSeverityFilter::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, f)| {
                        let active = current == f;
                        let label = match report {
                            Some(r) => format!(
                                "{} · {}",
                                f.label_for(loc),
                                count_doctor_findings(&r.findings, f)
                            ),
                            None => f.label_for(loc).to_string(),
                        };
                        div()
                            .id(("doctor-filter", i))
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .bg(if active {
                                p.accent_soft
                            } else {
                                p.surface_elevated
                            })
                            .text_size(px(11.0))
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active { p.accent_text } else { p.text_muted })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.roadmap.doctor.filter = f;
                                cx.notify();
                            }))
                            .child(label)
                    }),
            )
            .into_any_element()
    }

    fn render_doctor_findings(
        &self,
        report: Option<&DoctorReport>,
        loading: bool,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if loading && report.is_none() {
            return doctor_empty_card(
                pick_for(loc, "正在进行全机健康体检…", "Running system health checkup…"),
                Some(pick_for(
                    loc,
                    "正在检测磁盘可用空间、APFS 快照、开发缓存、内存压力、孤儿进程与启动项…",
                    "Checking disk space, APFS snapshots, caches, memory pressure, orphans, and startup items…",
                )),
                p,
            )
            .into_any_element();
        }
        let Some(rep) = report else {
            let cta = action_btn(
                "btn-doctor-empty-cta",
                (p.accent, p.accent, rgb(0xffffff)),
                pick_for(loc, "开始全机体检", "Run System Checkup"),
            )
            .mt(px(4.0))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| this.trigger_system_doctor(cx)));
            return doctor_empty_card(
                pick_for(loc, "尚未执行全机健康体检", "No system checkup run yet"),
                Some(pick_for(
                    loc,
                    "全面评估本机存储健康度、重复应用、内存与孤儿进程以及系统授权状态，并支持一键跳转治理。",
                    "Evaluate storage health, duplicate apps, memory & orphans, and permissions with one-click navigation.",
                )),
                p,
            )
            .child(cta)
            .into_any_element();
        };
        if rep.findings.is_empty() {
            let hint = (rep.metrics.volume_total_bytes == 0).then_some(pick_for(
                loc,
                "可稍后重新体检",
                "Run the checkup again later.",
            ));
            return doctor_empty_card(rep.metrics.no_findings_summary(loc), hint, p)
                .into_any_element();
        }
        let visible = filter_doctor_findings(&rep.findings, self.roadmap.doctor.filter);
        if visible.is_empty() {
            return doctor_empty_card(
                pick_for(
                    loc,
                    "当前严重度筛选下暂无诊断项",
                    "No findings match the selected severity filter",
                ),
                None,
                p,
            )
            .into_any_element();
        }
        card(p)
            .flex_1()
            .min_h(px(0.0))
            .p(px(12.0))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("doctor-findings-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(
                        visible
                            .into_iter()
                            .enumerate()
                            .map(|(i, f)| self.render_doctor_finding_row(i, f, loc, p, cx)),
                    ),
            )
            .into_any_element()
    }

    fn render_doctor_finding_row(
        &self,
        idx: usize,
        finding: &DoctorFinding,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (sev_bg, sev_fg) = severity_colors(finding.severity, p);
        let mut header = hstack(6.0)
            .flex_wrap()
            .child(badge(
                finding.category.label_for(loc),
                p.surface,
                p.text_muted,
            ))
            .child(badge(finding.severity.label_for(loc), sev_bg, sev_fg));
        if finding.deduction > 0 {
            let ded = match loc {
                Locale::ZhHans => format!("-{} 分", finding.deduction),
                Locale::En => format!("-{} pts", finding.deduction),
            };
            header = header.child(badge(ded, sev_bg, sev_fg));
        }
        header = header
            .child(txt(13.0, p.text, finding.title.clone()).font_weight(FontWeight::SEMIBOLD));

        let mut actions = hstack(6.0).flex_shrink_0();
        if let Some(cmd) = &finding.suggested_command {
            let cmd_copy = cmd.clone();
            let cli_pill = txt(10.5, p.text_muted, cmd.clone())
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(6.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border);
            let copy_cli = action_btn(
                ("doctor-copy-cmd", idx),
                (p.surface, p.border_strong, p.text),
                pick_for(loc, "复制命令", "Copy CLI"),
            )
            .cursor_pointer()
            .hover(move |s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                let cur = current_locale();
                match copy_text_to_clipboard(&cmd_copy) {
                    Ok(()) => this.set_toast(
                        pick_for(
                            cur,
                            "已复制建议命令到剪贴板",
                            "Copied suggested command to clipboard",
                        ),
                        cx,
                    ),
                    Err(e) => this.set_toast(e, cx),
                }
            }));
            actions = actions.child(cli_pill).child(copy_cli);
        }
        if let Some(target) = fix_target_for_finding(&finding.id) {
            let label = if target == DoctorFixTarget::SystemSettingsFda {
                pick_for(loc, "前往授权", "Go Fix")
            } else {
                pick_for(loc, "前往处理", "Go Fix")
            };
            let fix_btn = action_btn(
                ("doctor-fix", idx),
                (p.accent_soft, p.accent, p.accent_text),
                label,
            )
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.jump_to_doctor_fix(target, cx)));
            actions = actions.child(fix_btn);
        }

        div()
            .id(("doctor-finding", idx))
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.0))
            .child(vstack(4.0).flex_1().min_w(px(0.0)).child(header).child(txt(
                11.5,
                p.text_muted,
                finding.detail.clone(),
            )))
            .child(actions)
            .into_any_element()
    }
}

fn summary_presentation(
    report: Option<&DoctorReport>,
    loc: Locale,
    p: Palette,
) -> (String, AnyElement, String, f32, Rgba) {
    let Some(rep) = report else {
        return (
            "--".into(),
            badge(pick_for(loc, "待体检", "Pending"), p.surface_elevated, p.text_muted)
                .into_any_element(),
            pick_for(
                loc,
                "点击右侧「立即体检」扫描磁盘、APFS 快照、缓存、运行态与系统权限",
                "Click Run Checkup to inspect disk, APFS snapshots, caches, runtime, and permissions",
            )
            .into(),
            0.0,
            p.accent,
        );
    };
    let partial = rep.has_partial_results();
    let (g_bg, g_fg) = if partial && rep.grade != DoctorGrade::Attention {
        (p.warning_soft, p.warning)
    } else {
        grade_colors(rep.grade, p)
    };
    let summary = if partial {
        pick_for(
            loc,
            "仅按已完成的检查评分",
            "Score based on completed checks",
        )
        .into()
    } else if rep.findings.is_empty() {
        pick_for(loc, "未发现异常项", "No issues detected").into()
    } else {
        match loc {
            Locale::ZhHans => format!("共 {} 项诊断发现", rep.findings.len()),
            Locale::En if rep.findings.len() == 1 => "1 diagnostic finding".into(),
            Locale::En => format!("{} diagnostic findings", rep.findings.len()),
        }
    };
    let meta = match loc {
        Locale::ZhHans => format!("上次体检：{} · {}", rep.generated_at, summary),
        Locale::En => format!("Last checkup: {} · {}", rep.generated_at, summary),
    };
    (
        format!("{}", rep.score),
        badge(rep.score_label(loc), g_bg, g_fg).into_any_element(),
        meta,
        f32::from(rep.score) / 100.0,
        g_fg,
    )
}

pub(crate) fn build_doctor_metric_tiles(
    report: Option<&DoctorReport>,
    loc: Locale,
    p: Palette,
) -> [(&'static str, String, Rgba); 5] {
    let lbl = |i: usize| pick_for(loc, METRIC_LABELS[i].0, METRIC_LABELS[i].1);
    let Some(rep) = report else {
        return [
            (lbl(0), "--".into(), p.text_subtle),
            (lbl(1), "--".into(), p.text_subtle),
            (lbl(2), "--".into(), p.text_subtle),
            (lbl(3), "--".into(), p.text_subtle),
            (lbl(4), "--".into(), p.text_subtle),
        ];
    };
    let m = &rep.metrics;
    let disk_val = m.volume_text(loc, false);
    let disk_color = if m.volume_total_bytes == 0 {
        p.text_muted
    } else if m.volume_free_ratio < 0.10 {
        p.danger
    } else if m.volume_free_ratio < 0.20 {
        p.warning
    } else {
        p.text
    };
    let snaps = match (rep.snapshot_count(), loc) {
        (None, _) => pick_for(loc, "快照未知", "Unknown").to_string(),
        (Some(n), Locale::ZhHans) => format!("{n} 快照"),
        (Some(1), Locale::En) => "1 snap".into(),
        (Some(n), Locale::En) => format!("{n} snaps"),
    };
    let snap_cache = format!("{snaps} · {}", format_size(m.cleanable_bytes));
    let mem_label = memory_pressure_label_for(m.memory_pressure, loc);
    let mem_orphan = match loc {
        Locale::ZhHans => format!("{mem_label} · {} 孤儿", m.orphan_process_count),
        Locale::En => format!("{mem_label} · {} orphans", m.orphan_process_count),
    };
    let mem_color = match m.memory_pressure {
        MemoryPressure::Critical => p.danger,
        MemoryPressure::Warning => p.warning,
        MemoryPressure::Normal if m.orphan_process_count > 0 => p.warning,
        MemoryPressure::Normal => p.text,
    };
    let dup_startup = match loc {
        Locale::ZhHans => format!(
            "{} 重复 · {} 失效",
            m.duplicate_app_groups, m.broken_startup_count
        ),
        Locale::En => format!(
            "{} dupes · {} broken",
            m.duplicate_app_groups, m.broken_startup_count
        ),
    };
    let fda_val = if m.fda_granted {
        pick_for(loc, "已授权", "Granted")
    } else {
        pick_for(loc, "未授权", "Not Granted")
    };
    [
        (lbl(0), disk_val, disk_color),
        (lbl(1), snap_cache, p.text),
        (lbl(2), mem_orphan, mem_color),
        (lbl(3), dup_startup, p.text),
        (
            lbl(4),
            fda_val.into(),
            if m.fda_granted { p.success } else { p.warning },
        ),
    ]
}

fn render_doctor_metrics_strip(
    report: Option<&DoctorReport>,
    loc: Locale,
    p: Palette,
) -> AnyElement {
    let tiles = build_doctor_metric_tiles(report, loc, p);
    hstack(8.0)
        .items_stretch()
        .children(tiles.into_iter().map(|(label, val, color)| {
            vstack(3.0)
                .flex_1()
                .min_w(px(0.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(9.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(txt(10.0, p.text_subtle, label).truncate())
                .child(
                    txt(12.0, color, val)
                        .font_weight(FontWeight::MEDIUM)
                        .truncate(),
                )
        }))
        .into_any_element()
}

fn grade_colors(grade: DoctorGrade, p: Palette) -> (Rgba, Rgba) {
    match grade {
        DoctorGrade::Excellent => (p.success_soft, p.success),
        DoctorGrade::Good => (p.accent_soft, p.accent_text),
        DoctorGrade::Fair => (p.warning_soft, p.warning),
        DoctorGrade::Attention => (p.danger_soft, p.danger),
    }
}

fn severity_colors(severity: DoctorSeverity, p: Palette) -> (Rgba, Rgba) {
    match severity {
        DoctorSeverity::Critical => (p.danger_soft, p.danger),
        DoctorSeverity::Warning => (p.warning_soft, p.warning),
        DoctorSeverity::Info => (p.accent_soft, p.accent_text),
    }
}

fn vstack(gap_px: f32) -> Div {
    div().flex().flex_col().gap(px(gap_px))
}

fn hstack(gap_px: f32) -> Div {
    div().flex().items_center().gap(px(gap_px))
}

fn txt(size: f32, color: Rgba, text: impl Into<String>) -> Div {
    div()
        .text_size(px(size))
        .text_color(color)
        .child(text.into())
}

fn action_btn(
    id: impl Into<ElementId>,
    colors: (Rgba, Rgba, Rgba),
    label: impl Into<String>,
) -> Stateful<Div> {
    div()
        .id(id)
        .whitespace_nowrap()
        .flex_shrink_0()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(7.0))
        .bg(colors.0)
        .border_1()
        .border_color(colors.1)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.2)
        .child(label.into())
}

fn doctor_empty_card(title: &'static str, desc: Option<&'static str>, p: Palette) -> Div {
    let mut box_div = card(p)
        .flex_1()
        .min_h(px(0.0))
        .p(px(28.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .child(txt(13.0, p.text, title).font_weight(FontWeight::SEMIBOLD));
    if let Some(d) = desc {
        box_div = box_div.child(txt(11.5, p.text_muted, d));
    }
    box_div
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;
    use appcycle_core::doctor::DoctorMetrics;

    #[test]
    fn build_doctor_metric_tiles_handles_empty_and_populated_reports() {
        let p = Palette::for_mode(ThemeMode::Dark);
        let empty = build_doctor_metric_tiles(None, Locale::En, p);
        assert!(empty.iter().all(|(_, v, _)| v == "--"));

        let rep = DoctorReport {
            score: 85,
            grade: DoctorGrade::Good,
            generated_at: "2026-12-31 23:20:00".into(),
            metrics: DoctorMetrics {
                volume_available_bytes: 50 * 1024 * 1024 * 1024,
                volume_total_bytes: 500 * 1024 * 1024 * 1024,
                volume_free_ratio: 0.1,
                apfs_snapshot_count: 3,
                cleanable_bytes: 2 * 1024 * 1024 * 1024,
                app_count: 50,
                duplicate_app_groups: 1,
                orphan_process_count: 2,
                memory_pressure: MemoryPressure::Warning,
                broken_startup_count: 1,
                fda_granted: false,
            },
            findings: vec![],
        };
        let zh = build_doctor_metric_tiles(Some(&rep), Locale::ZhHans, p);
        assert!(zh[1].1.contains("3 快照"));
        assert!(zh[2].1.contains("2 孤儿"));
        assert!(zh[3].1.contains("1 重复"));
        assert_eq!(zh[4].1, "未授权");

        let en = build_doctor_metric_tiles(Some(&rep), Locale::En, p);
        assert!(en[1].1.contains("3 snaps"));
        assert!(en[2].1.contains("2 orphans"));
        assert!(en[3].1.contains("1 dupes"));
        assert_eq!(en[4].1, "Not Granted");
        assert_eq!(en[0].1, "50.00 GB (10.0%)");
        let mut missing = rep;
        missing.metrics.volume_total_bytes = 0;
        for (loc, label) in [(Locale::ZhHans, "未知"), (Locale::En, "Unavailable")] {
            let tiles = build_doctor_metric_tiles(Some(&missing), loc, p);
            assert_eq!(tiles[0].1, label);
        }
    }
}
