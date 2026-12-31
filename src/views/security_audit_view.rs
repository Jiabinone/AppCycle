#[path = "security_audit_view/triage_ui.rs"]
mod triage_ui;

use std::collections::HashMap;
use std::path::PathBuf;

use appcycle_core::models::format_size;
use appcycle_core::security_audit::triage::pick_recommended_keep_app_id;
use appcycle_core::security_audit::{
    AuditRiskLevel, CapabilityBucket, DuplicateAppCopy, DuplicateAppGroup, SecurityAuditFilter,
    SecurityAuditItem, SecurityAuditReport, detect_duplicate_apps, filter_audit_items,
    run_security_audit,
};
use appcycle_core::trash::reveal_in_finder;
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Rgba, Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::security_audit as i18n_sa;
use crate::i18n::{Locale, current_locale};
use crate::theme::Palette;
use crate::ui::{app_icon, badge, card};

type AppIconInfo = (Option<PathBuf>, String, u32);

const ALL_FILTERS: [SecurityAuditFilter; 7] = [
    SecurityAuditFilter::All,
    SecurityAuditFilter::Risky,
    SecurityAuditFilter::NotNotarized,
    SecurityAuditFilter::SystemExt,
    SecurityAuditFilter::NonSandboxed,
    SecurityAuditFilter::SensitivePerms,
    SecurityAuditFilter::Duplicates,
];

impl AppCycleView {
    pub(crate) fn trigger_security_audit(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.security_audit.loading {
            return;
        }
        self.roadmap.security_audit.loading = true;
        let apps = self.apps.clone();
        let include_system = self.roadmap.security_audit.include_system;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { run_security_audit(&apps, include_system) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                let (audited, dups) = (report.audited_apps, report.duplicates.len());
                let flagged = report
                    .items
                    .iter()
                    .filter(|i| i.risk_level != AuditRiskLevel::Clean)
                    .count();
                view.roadmap.security_audit.report = Some(report);
                view.roadmap.security_audit.loading = false;
                view.roadmap.security_audit.scanned_once = true;
                view.roadmap.security_audit.selected_capability = None;
                view.set_toast(i18n_sa::audit_done_toast(loc, audited, flagged, dups), cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_security_audit_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (loc, p) = (current_locale(), self.p());
        let st = &self.roadmap.security_audit;
        let report_opt = st.report.as_ref();
        let duplicates = match report_opt {
            Some(r) => r.duplicates.clone(),
            None => detect_duplicate_apps(&self.apps),
        };
        let icons: HashMap<usize, AppIconInfo> = self
            .apps
            .iter()
            .map(|a| {
                (
                    a.id,
                    (a.icon_png_path.clone(), a.icon_text.clone(), a.icon_color),
                )
            })
            .collect();

        let mut root = vstack(10.0)
            .flex_1()
            .min_h(px(0.0))
            .child(self.render_sa_summary_card(report_opt, &duplicates, loc, p, cx))
            .child(self.render_sa_filter_bar(report_opt, duplicates.len(), loc, p, cx));

        if let Some(report) = report_opt
            && st.filter != SecurityAuditFilter::Duplicates
            && !report.capability_buckets.is_empty()
        {
            root = root.child(self.render_capability_card(&report.capability_buckets, loc, p, cx));
        }

        root.child(self.render_sa_results_card(report_opt, duplicates, &icons, loc, p, cx))
    }

    fn render_sa_summary_card(
        &self,
        report: Option<&SecurityAuditReport>,
        duplicates: &[DuplicateAppGroup],
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let st = &self.roadmap.security_audit;
        let run_colors = if st.loading {
            (p.surface_elevated, p.border, p.text_subtle)
        } else {
            (p.accent, p.accent, rgb(0xffffff))
        };
        let mut run_btn = btn_box(
            "btn-sa-run-audit",
            (12.0, 6.0, 12.0),
            run_colors,
            i18n_sa::btn_run_audit(loc, st.scanned_once, st.loading),
        );
        if !st.loading {
            run_btn = run_btn
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.trigger_security_audit(cx)));
        }
        let sys_toggle = pill_btn(
            "btn-sa-toggle-system",
            st.include_system,
            i18n_sa::toggle_include_system(loc),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.roadmap.security_audit.include_system =
                !this.roadmap.security_audit.include_system;
            cx.notify();
        }));

        card(p)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                hrow(12.0)
                    .child(
                        vstack(2.0)
                            .min_w(px(0.0))
                            .child(txt_b(13.0, p.text, i18n_sa::card_title(loc)))
                            .child(txt(11.0, p.text_muted, i18n_sa::card_desc(loc))),
                    )
                    .child(hstack(8.0).flex_shrink_0().child(sys_toggle).child(run_btn)),
            )
            .child(
                div()
                    .flex()
                    .items_stretch()
                    .gap(px(8.0))
                    .children(build_summary_tiles(report, duplicates, loc, p)),
            )
            .into_any_element()
    }

    fn render_sa_filter_bar(
        &self,
        report: Option<&SecurityAuditReport>,
        dup_count: usize,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.roadmap.security_audit.filter;
        hstack(6.0)
            .flex_wrap()
            .children(ALL_FILTERS.into_iter().enumerate().map(|(idx, filter)| {
                let label = match filter_count(report, filter, dup_count) {
                    Some(n) => format!("{} · {n}", filter.label_for(loc)),
                    None => filter.label_for(loc).to_string(),
                };
                pill_btn(("sa-filter", idx), current == filter, label, p).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.roadmap.security_audit.filter = filter;
                        cx.notify();
                    },
                ))
            }))
            .into_any_element()
    }

    fn render_sa_results_card(
        &self,
        report: Option<&SecurityAuditReport>,
        duplicates: Vec<DuplicateAppGroup>,
        icons: &HashMap<usize, AppIconInfo>,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let st = &self.roadmap.security_audit;
        if st.filter == SecurityAuditFilter::Duplicates {
            return self.render_sa_duplicates_list(duplicates, icons, loc, p, cx);
        }
        if st.loading {
            return empty_card(
                i18n_sa::loading_title(loc),
                Some(i18n_sa::loading_desc(loc)),
                p,
            )
            .into_any_element();
        }
        let Some(report) = report else {
            return empty_card(
                i18n_sa::empty_cta_title(loc),
                Some(i18n_sa::empty_cta_desc(loc)),
                p,
            )
            .child(
                btn_box(
                    "btn-sa-empty-cta",
                    (14.0, 7.0, 12.0),
                    (p.accent, p.accent, rgb(0xffffff)),
                    i18n_sa::btn_start_cta(loc),
                )
                .mt(px(6.0))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.trigger_security_audit(cx))),
            )
            .into_any_element();
        };

        let cap_query = st.selected_capability.as_deref().unwrap_or("");
        let items = filter_audit_items(report, st.filter, cap_query);
        if items.is_empty() {
            return empty_card(i18n_sa::no_matching_items(loc), None, p).into_any_element();
        }
        scroll_card("sa-results-scroll", 8.0, p)
            .children(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(i, item)| self.render_sa_item_row(i, item, icons, loc, p, cx)),
            )
            .into_any_element()
    }

    fn render_sa_item_row(
        &self,
        idx: usize,
        item: &SecurityAuditItem,
        icons: &HashMap<usize, AppIconInfo>,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let app_id = item.app_id;
        let (r_bg, r_fg) = match item.risk_level {
            AuditRiskLevel::High => (p.danger_soft, p.danger),
            AuditRiskLevel::Attention => (p.warning_soft, p.warning),
            AuditRiskLevel::Clean => (p.success_soft, p.success),
        };
        let meta = i18n_sa::item_meta_line(loc, item);
        let mut content = vstack(4.0)
            .flex_1()
            .min_w(px(0.0))
            .child(
                hstack(6.0)
                    .flex_wrap()
                    .child(txt_b(13.0, p.text, &item.name))
                    .child(txt(
                        11.0,
                        p.text_subtle,
                        format!("v{} · {}", item.version, item.bundle_id),
                    ))
                    .child(badge(item.risk_level.label_for(loc), r_bg, r_fg)),
            )
            .child(txt(11.0, p.text_muted, meta));

        if !item.risk_reasons.is_empty() || !item.sensitive_entitlements.is_empty() {
            content = content.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(5.0))
                    .children(item.risk_reasons.iter().map(|r| badge(r, r_bg, r_fg)))
                    .children(
                        item.sensitive_entitlements
                            .iter()
                            .map(|e| badge(e, p.accent_soft, p.accent_text)),
                    ),
            );
        }

        let expanded = triage_ui::is_expanded(app_id);
        let toggle_colors = if expanded {
            (p.accent_soft, p.accent, p.accent_text)
        } else {
            (p.surface, p.border_strong, p.text)
        };
        let mut inspect_btn = btn_box(
            ("sa-item-inspect", idx),
            (10.0, 4.5, 11.0),
            toggle_colors,
            triage_ui::btn_drawer_toggle_label(loc, expanded),
        )
        .cursor_pointer()
        .on_click(cx.listener(move |_, _, _, cx| {
            triage_ui::toggle_expanded_app(app_id);
            cx.notify();
        }));
        if !expanded {
            inspect_btn = inspect_btn.hover(move |s| s.bg(p.surface_hover));
        }

        let mut card_box = vstack(8.0)
            .id(("sa-item", idx))
            .p(px(10.0))
            .rounded(px(10.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(if expanded { p.accent } else { p.border })
            .child(
                hrow(12.0)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .items_start()
                            .gap(px(10.0))
                            .child(icon_for(icons, app_id, &item.name, 30.0))
                            .child(content),
                    )
                    .child(inspect_btn),
            );

        if expanded {
            card_box = card_box.child(triage_ui::render_audit_detail_drawer(item, loc, p, cx));
        }
        card_box.into_any_element()
    }

    fn render_sa_duplicates_list(
        &self,
        duplicates: Vec<DuplicateAppGroup>,
        icons: &HashMap<usize, AppIconInfo>,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if duplicates.is_empty() {
            return empty_card(i18n_sa::no_duplicates(loc), None, p).into_any_element();
        }
        scroll_card("sa-dup-scroll", 10.0, p)
            .children(duplicates.into_iter().enumerate().map(|(gi, group)| {
                let first_id = group.copies.first().map(|c| c.app_id).unwrap_or(0);
                let keep_app_id = pick_recommended_keep_app_id(&group);
                let reclaim = format_size(group.reclaimable_bytes);
                let header = hrow(8.0)
                    .child(
                        hstack(8.0)
                            .min_w(px(0.0))
                            .child(icon_for(icons, first_id, &group.display_name, 26.0))
                            .child(
                                vstack(1.0)
                                    .child(txt_b(13.0, p.text, group.display_name))
                                    .child(txt(11.0, p.text_subtle, group.bundle_id)),
                            ),
                    )
                    .child(
                        hstack(6.0)
                            .flex_shrink_0()
                            .child(badge(
                                i18n_sa::dup_copies_badge(loc, group.copies.len()),
                                p.warning_soft,
                                p.warning,
                            ))
                            .child(badge(
                                i18n_sa::dup_reclaimable(loc, &reclaim),
                                p.surface,
                                p.text_muted,
                            )),
                    );
                vstack(8.0)
                    .id(("sa-dup-group", gi))
                    .p(px(11.0))
                    .rounded(px(10.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .child(header)
                    .child(
                        vstack(5.0).children(group.copies.into_iter().enumerate().map(
                            |(ci, copy)| {
                                let is_keep = keep_app_id == Some(copy.app_id);
                                self.render_dup_copy_row(gi * 100 + ci, copy, is_keep, loc, p, cx)
                            },
                        )),
                    )
            }))
            .into_any_element()
    }

    fn render_dup_copy_row(
        &self,
        key: usize,
        copy: DuplicateAppCopy,
        is_recommended_keep: bool,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (reveal_path, app_id) = (copy.path.clone(), copy.app_id);
        let mut path_row = hstack(6.0)
            .flex_wrap()
            .child(txt(11.0, p.text, copy.path.clone()));
        if is_recommended_keep {
            path_row = path_row.child(triage_ui::recommended_keep_badge(loc, p));
        }

        let mut actions = hstack(6.0)
            .flex_shrink_0()
            .child(
                btn_box(
                    ("sa-dup-finder", key),
                    (8.0, 4.0, 11.0),
                    (p.surface_elevated, p.border_strong, p.text),
                    i18n_sa::btn_finder(loc),
                )
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Err(err) = reveal_in_finder(&reveal_path) {
                        this.set_toast(err, cx);
                    }
                })),
            )
            .child(
                btn_box(
                    ("sa-dup-focus", key),
                    (8.0, 4.0, 11.0),
                    (p.accent_soft, p.accent, p.accent_text),
                    i18n_sa::btn_inspect_app(loc),
                )
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.focus_app_in_list(app_id, true, cx);
                })),
            );
        if !is_recommended_keep {
            actions = actions.child(triage_ui::render_dup_prune_actions(
                self.settings.use_trash,
                key,
                &copy,
                loc,
                p,
                cx,
            ));
        }

        hrow(10.0)
            .id(("sa-dup-copy", key))
            .px(px(9.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(p.surface)
            .border_1()
            .border_color(if is_recommended_keep {
                p.success
            } else {
                p.border
            })
            .child(
                vstack(2.0)
                    .flex_1()
                    .min_w(px(0.0))
                    .child(path_row)
                    .child(txt(
                        10.0,
                        p.text_subtle,
                        format!("v{} · {}", copy.version, format_size(copy.total_bytes)),
                    )),
            )
            .child(actions)
            .into_any_element()
    }
}

fn build_summary_tiles(
    report: Option<&SecurityAuditReport>,
    duplicates: &[DuplicateAppGroup],
    loc: Locale,
    p: Palette,
) -> [AnyElement; 4] {
    let reclaim = duplicates
        .iter()
        .fold(0u64, |acc, g| acc.saturating_add(g.reclaimable_bytes));
    i18n_sa::summary_metric_rows(loc, report, duplicates.len(), reclaim).map(
        |(lbl, val, sub, tone)| {
            let col = match tone {
                i18n_sa::MetricTone::Muted => p.text_subtle,
                i18n_sa::MetricTone::Text => p.text,
                i18n_sa::MetricTone::Accent => p.accent_text,
                i18n_sa::MetricTone::Success => p.success,
                i18n_sa::MetricTone::Warning => p.warning,
                i18n_sa::MetricTone::Danger => p.danger,
            };
            vstack(2.0)
                .flex_1()
                .min_w(px(0.0))
                .p(px(10.0))
                .rounded(px(9.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border)
                .child(txt(10.0, p.text_subtle, lbl))
                .child(txt_b(16.0, col, val))
                .child(txt(10.0, p.text_muted, sub))
                .into_any_element()
        },
    )
}

fn hstack(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap))
}
fn vstack(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap))
}
fn hrow(gap: f32) -> Div {
    div().flex().items_center().justify_between().gap(px(gap))
}
fn txt(size: f32, color: Rgba, text: impl Into<String>) -> Div {
    div()
        .text_size(px(size))
        .text_color(color)
        .child(text.into())
}
fn txt_b(size: f32, color: Rgba, text: impl Into<String>) -> Div {
    txt(size, color, text).font_weight(FontWeight::SEMIBOLD)
}

fn icon_for(
    icons: &HashMap<usize, AppIconInfo>,
    app_id: usize,
    name: &str,
    size: f32,
) -> AnyElement {
    let (png, text, color) = icons.get(&app_id).cloned().unwrap_or_else(|| {
        (
            None,
            name.chars().next().unwrap_or('A').to_string(),
            0x3b82f6,
        )
    });
    app_icon(png, text, color, size)
}

fn btn_box(
    id: impl Into<ElementId>,
    dims: (f32, f32, f32),
    colors: (Rgba, Rgba, Rgba),
    label: impl Into<String>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .px(px(dims.0))
        .py(px(dims.1))
        .rounded(px(7.5))
        .bg(colors.0)
        .border_1()
        .border_color(colors.1)
        .text_size(px(dims.2))
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.2)
        .child(label.into())
}

fn pill_btn(
    id: impl Into<ElementId>,
    active: bool,
    label: impl Into<String>,
    p: Palette,
) -> Stateful<Div> {
    let colors = if active {
        (p.accent_soft, p.accent, p.accent_text)
    } else {
        (p.surface, p.border, p.text_muted)
    };
    let mut el = btn_box(id, (10.0, 5.0, 11.0), colors, label).cursor_pointer();
    if !active {
        el = el.font_weight(FontWeight::NORMAL);
    }
    el
}

fn empty_card(title: &'static str, desc: Option<&'static str>, p: Palette) -> Div {
    let mut el = card(p)
        .flex_1()
        .min_h(px(0.0))
        .p(px(26.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .child(txt_b(13.0, p.text, title));
    if let Some(d) = desc {
        el = el.child(txt(11.0, p.text_muted, d).max_w(px(520.0)));
    }
    el
}

fn scroll_card(id: &'static str, gap: f32, p: Palette) -> Stateful<Div> {
    card(p)
        .id(id)
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(gap))
}

impl AppCycleView {
    fn render_capability_card(
        &self,
        buckets: &[CapabilityBucket],
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.roadmap.security_audit.selected_capability.as_deref();
        card(p)
            .px(px(12.0))
            .py(px(10.0))
            .flex()
            .flex_col()
            .gap(px(7.0))
            .child(
                txt(11.0, p.text_muted, i18n_sa::capability_title(loc))
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(buckets.iter().enumerate().map(|(i, b)| {
                        let active = selected == Some(b.capability.as_str());
                        let cap_name = b.capability.clone();
                        div()
                            .id(("sa-cap-chip", i))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(6.0))
                            .bg(if active {
                                p.accent_soft
                            } else {
                                p.surface_elevated
                            })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if active { p.accent_text } else { p.text })
                            .hover(move |s| if active { s } else { s.bg(p.surface_hover) })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.roadmap.security_audit.selected_capability.as_deref()
                                    == Some(cap_name.as_str())
                                {
                                    this.roadmap.security_audit.selected_capability = None;
                                } else {
                                    this.roadmap.security_audit.selected_capability =
                                        Some(cap_name.clone());
                                }
                                cx.notify();
                            }))
                            .child(format!("{} · {}", b.capability, b.app_count))
                    })),
            )
            .into_any_element()
    }
}

fn filter_count(
    report: Option<&SecurityAuditReport>,
    filter: SecurityAuditFilter,
    dup_count: usize,
) -> Option<usize> {
    if filter == SecurityAuditFilter::Duplicates {
        return Some(dup_count);
    }
    let r = report?;
    Some(match filter {
        SecurityAuditFilter::All => r.items.len(),
        SecurityAuditFilter::Risky => r
            .items
            .iter()
            .filter(|i| {
                matches!(
                    i.risk_level,
                    AuditRiskLevel::High | AuditRiskLevel::Attention
                )
            })
            .count(),
        SecurityAuditFilter::NotNotarized => r.not_notarized_count,
        SecurityAuditFilter::SystemExt => r.system_extension_count,
        SecurityAuditFilter::NonSandboxed => r.non_sandboxed_count,
        SecurityAuditFilter::SensitivePerms => r.sensitive_apps_count,
        SecurityAuditFilter::Duplicates => dup_count,
    })
}
