use std::cell::RefCell;

use appcycle_core::fs_utils::root_volume_space;
use appcycle_core::i18n::pick_for;
use appcycle_core::models::{HistoryKind, format_size};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::security_audit::triage::{
    DuplicatePruneResult, describe_entitlement_risk, format_single_app_audit_summary,
    prune_duplicate_app_copy, sync_report_after_prune,
};
use appcycle_core::security_audit::{DuplicateAppCopy, SecurityAuditItem};
use appcycle_core::trash::reveal_in_finder;
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Rgba, Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale};
use crate::theme::Palette;
use crate::ui::badge;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct TriageUiState {
    pub expanded_app_id: Option<usize>,
    pub pending_prune_copy: Option<(usize, String)>,
    pub pruning_copy_path: Option<String>,
}

impl TriageUiState {
    pub(super) fn toggle_expanded(&mut self, app_id: usize) -> bool {
        if self.expanded_app_id == Some(app_id) {
            self.expanded_app_id = None;
            false
        } else {
            self.expanded_app_id = Some(app_id);
            true
        }
    }

    pub(super) fn is_pending_prune(&self, app_id: usize, path: &str) -> bool {
        self.pending_prune_copy
            .as_ref()
            .is_some_and(|(id, p)| *id == app_id && p == path)
    }

    pub(super) fn request_prune_confirm(&mut self, app_id: usize, path: &str) {
        if self.pruning_copy_path.is_some() {
            return;
        }
        self.pending_prune_copy = Some((app_id, path.to_string()));
    }

    pub(super) fn cancel_prune_confirm(&mut self) {
        self.pending_prune_copy = None;
    }

    pub(super) fn begin_prune(&mut self, path: &str) -> bool {
        if self.pruning_copy_path.is_some() {
            return false;
        }
        self.pending_prune_copy = None;
        self.pruning_copy_path = Some(path.to_string());
        true
    }

    pub(super) fn finish_prune(&mut self, path: &str, removed_app_id: Option<usize>) {
        if self.pruning_copy_path.as_deref() == Some(path) {
            self.pruning_copy_path = None;
        }
        if self
            .pending_prune_copy
            .as_ref()
            .is_some_and(|(_, p)| p == path)
        {
            self.pending_prune_copy = None;
        }
        if let Some(id) = removed_app_id
            && self.expanded_app_id == Some(id)
        {
            self.expanded_app_id = None;
        }
    }
}

thread_local! {
    static TRIAGE_UI: RefCell<TriageUiState> = RefCell::new(TriageUiState::default());
}

pub(super) fn is_expanded(app_id: usize) -> bool {
    TRIAGE_UI.with(|s| s.borrow().expanded_app_id == Some(app_id))
}

pub(super) fn toggle_expanded_app(app_id: usize) {
    TRIAGE_UI.with(|s| {
        s.borrow_mut().toggle_expanded(app_id);
    });
}

pub(super) fn btn_drawer_toggle_label(loc: Locale, expanded: bool) -> &'static str {
    if expanded {
        pick_for(loc, "收起详情", "Hide")
    } else {
        pick_for(loc, "详情", "Inspect")
    }
}

pub(super) fn recommended_keep_badge(loc: Locale, p: Palette) -> Div {
    badge(pick_for(loc, "推荐保留", "Keep"), p.success_soft, p.success)
}

pub(super) fn render_audit_detail_drawer(
    item: &SecurityAuditItem,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let app_id = item.app_id;
    let reveal_path = item.path.clone();
    let summary_item = item.clone();

    let authority_text = if item.authority.trim().is_empty() {
        pick_for(loc, "未知签名者 / 未签名", "Unknown / Unsigned")
    } else {
        item.authority.as_str()
    };
    let team_text = if item.team_id.trim().is_empty() {
        pick_for(loc, "未设置", "Not Set")
    } else {
        item.team_id.as_str()
    };

    let header = hrow(8.0)
        .child(txt_b(
            11.5,
            p.text,
            match loc {
                Locale::ZhHans => format!("取证详情 · {}", item.name),
                Locale::En => format!("Forensic Details · {}", item.name),
            },
        ))
        .child(
            hstack(6.0)
                .flex_shrink_0()
                .child(
                    btn_box(
                        ("sa-drawer-focus", app_id),
                        (8.0, 4.0, 11.0),
                        (p.surface, p.border_strong, p.text),
                        crate::i18n::security_audit::btn_inspect_tcc(loc),
                    )
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.surface_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.focus_app_in_list(app_id, true, cx);
                    })),
                )
                .child(
                    btn_box(
                        ("sa-drawer-copy", app_id),
                        (8.0, 4.0, 11.0),
                        (p.accent_soft, p.accent, p.accent_text),
                        pick_for(loc, "复制取证摘要", "Copy Summary"),
                    )
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let cur_loc = current_locale();
                        let summary = format_single_app_audit_summary(&summary_item, cur_loc);
                        match copy_to_clipboard(&summary) {
                            Ok(()) => this.set_toast(
                                pick_for(
                                    cur_loc,
                                    "已复制单应用安全取证摘要到剪贴板",
                                    "Copied forensic audit summary to clipboard",
                                ),
                                cx,
                            ),
                            Err(err) => this.set_toast(err, cx),
                        }
                    })),
                ),
        );

    let path_row = hrow(8.0)
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(7.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(
            vstack(2.0)
                .flex_1()
                .min_w(px(0.0))
                .child(txt(
                    10.0,
                    p.text_subtle,
                    pick_for(loc, "安装路径", "Install Path"),
                ))
                .child(txt(11.0, p.text, &item.path)),
        )
        .child(
            btn_box(
                ("sa-drawer-finder", app_id),
                (8.0, 4.0, 11.0),
                (p.surface_elevated, p.border_strong, p.text),
                pick_for(loc, "在 Finder 中显示", "Reveal in Finder"),
            )
            .flex_shrink_0()
            .cursor_pointer()
            .hover(move |s| s.bg(p.surface_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Err(err) = reveal_in_finder(&reveal_path) {
                    this.set_toast(err, cx);
                }
            })),
        );

    let (notarized_bg, notarized_fg) = if item.notarized_ok {
        (p.success_soft, p.success)
    } else {
        (p.danger_soft, p.danger)
    };
    let (hr_bg, hr_fg) = if item.hardened_runtime {
        (p.success_soft, p.success)
    } else {
        (p.warning_soft, p.warning)
    };
    let (sb_bg, sb_fg) = if item.sandboxed {
        (p.success_soft, p.success)
    } else {
        (p.warning_soft, p.warning)
    };
    let (se_bg, se_fg) = if item.has_system_extension {
        (p.accent_soft, p.accent_text)
    } else {
        (p.surface_elevated, p.text_subtle)
    };

    let meta_grid = div()
        .flex()
        .items_stretch()
        .gap(px(8.0))
        .child(
            vstack(4.0)
                .flex_1()
                .min_w(px(0.0))
                .p(px(8.0))
                .rounded(px(7.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(txt(
                    10.0,
                    p.text_subtle,
                    pick_for(loc, "签名证书与 Team ID", "Signing Authority & Team ID"),
                ))
                .child(txt_b(11.0, p.text, authority_text))
                .child(txt(
                    10.5,
                    p.text_muted,
                    format!("Team ID: {} · {}", team_text, item.source.label_for(loc)),
                )),
        )
        .child(
            vstack(5.0)
                .flex_1()
                .min_w(px(0.0))
                .p(px(8.0))
                .rounded(px(7.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(txt(
                    10.0,
                    p.text_subtle,
                    pick_for(loc, "安全护栏状态", "Security Posture"),
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(5.0))
                        .child(badge(&item.notarized_status, notarized_bg, notarized_fg))
                        .child(badge(
                            if item.hardened_runtime {
                                pick_for(loc, "Hardened Runtime: 已启用", "Hardened Runtime: On")
                            } else {
                                pick_for(loc, "Hardened Runtime: 未启用", "Hardened Runtime: Off")
                            },
                            hr_bg,
                            hr_fg,
                        ))
                        .child(badge(
                            if item.sandboxed {
                                pick_for(loc, "App Sandbox: 已启用", "App Sandbox: On")
                            } else {
                                pick_for(loc, "App Sandbox: 未启用", "App Sandbox: Off")
                            },
                            sb_bg,
                            sb_fg,
                        ))
                        .child(badge(
                            if item.has_system_extension {
                                pick_for(loc, "系统扩展: 包含", "System Extension: Yes")
                            } else {
                                pick_for(loc, "系统扩展: 无", "System Extension: None")
                            },
                            se_bg,
                            se_fg,
                        )),
                ),
        );

    let mut entitlements_section = vstack(5.0).child(txt_b(
        10.5,
        p.text_muted,
        pick_for(loc, "敏感权限语义解读", "Sensitive Entitlements Breakdown"),
    ));

    if item.sensitive_entitlements.is_empty() {
        entitlements_section = entitlements_section.child(
            div()
                .px(px(9.0))
                .py(px(6.0))
                .rounded(px(7.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(txt(
                    11.0,
                    p.text_subtle,
                    pick_for(
                        loc,
                        "未检出高敏感 Entitlements，应用权限声明较为克制。",
                        "No sensitive entitlements detected.",
                    ),
                )),
        );
    } else {
        entitlements_section = entitlements_section.child(vstack(4.0).children(
            item.sensitive_entitlements.iter().map(|ent| {
                hrow(8.0)
                    .px(px(9.0))
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .child(badge(ent, p.accent_soft, p.accent_text))
                    .child(div().flex_1().min_w(px(0.0)).child(txt(
                        11.0,
                        p.text_muted,
                        describe_entitlement_risk(ent, loc),
                    )))
            }),
        ));
    }

    div()
        .mt(px(4.0))
        .pt(px(10.0))
        .border_t_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(header)
        .child(path_row)
        .child(meta_grid)
        .child(entitlements_section)
        .into_any_element()
}

pub(super) fn render_dup_prune_actions(
    use_trash: bool,
    key: usize,
    copy: &DuplicateAppCopy,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> AnyElement {
    let copy_app_id = copy.app_id;
    let copy_path = copy.path.clone();
    let (is_pruning, any_busy, is_pending) = TRIAGE_UI.with(|s| {
        let st = s.borrow();
        (
            st.pruning_copy_path.as_deref() == Some(copy_path.as_str()),
            st.pruning_copy_path.is_some(),
            st.is_pending_prune(copy_app_id, &copy_path),
        )
    });

    if is_pruning {
        return btn_box(
            ("sa-dup-pruning", key),
            (8.0, 4.0, 11.0),
            (p.surface_elevated, p.border, p.text_subtle),
            pick_for(loc, "移除中…", "Removing…"),
        )
        .into_any_element();
    }

    if is_pending {
        let copy_confirm = copy.clone();
        return hstack(5.0)
            .flex_shrink_0()
            .child(
                btn_box(
                    ("sa-dup-confirm", key),
                    (8.0, 4.0, 11.0),
                    (p.danger, p.danger, rgb(0xffffff)),
                    pick_for(loc, "确认移除", "Confirm"),
                )
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    trigger_prune_duplicate_copy(this, copy_confirm.clone(), cx);
                })),
            )
            .child(
                btn_box(
                    ("sa-dup-cancel", key),
                    (8.0, 4.0, 11.0),
                    (p.surface_elevated, p.border_strong, p.text_muted),
                    pick_for(loc, "取消", "Cancel"),
                )
                .cursor_pointer()
                .hover(move |s| s.bg(p.surface_hover))
                .on_click(cx.listener(|_, _, _, cx| {
                    TRIAGE_UI.with(|s| s.borrow_mut().cancel_prune_confirm());
                    cx.notify();
                })),
            )
            .into_any_element();
    }

    let req_path = copy_path;
    let mut btn = btn_box(
        ("sa-dup-prune", key),
        (8.0, 4.0, 11.0),
        (p.danger_soft, p.danger, p.danger),
        if use_trash {
            pick_for(loc, "移入废纸篓", "Move to Trash")
        } else {
            pick_for(loc, "永久移除", "Delete")
        },
    );
    if !any_busy {
        btn = btn
            .cursor_pointer()
            .on_click(cx.listener(move |_, _, _, cx| {
                TRIAGE_UI.with(|s| s.borrow_mut().request_prune_confirm(copy_app_id, &req_path));
                cx.notify();
            }));
    }
    btn.into_any_element()
}

fn trigger_prune_duplicate_copy(
    view: &mut AppCycleView,
    copy: DuplicateAppCopy,
    cx: &mut Context<AppCycleView>,
) {
    let started = TRIAGE_UI.with(|s| s.borrow_mut().begin_prune(&copy.path));
    if !started {
        return;
    }
    let use_trash = view.settings.use_trash;
    let removed_app_id = copy.app_id;
    let removed_path = copy.path.clone();
    cx.notify();

    cx.spawn(async move |this, cx| {
        let outcome = cx
            .background_executor()
            .spawn(async move {
                let res = prune_duplicate_app_copy(&copy, use_trash)?;
                let vol = root_volume_space();
                Ok::<_, String>((res, vol))
            })
            .await;

        let _ = this.update(cx, |view, cx| {
            let loc = current_locale();
            match outcome {
                Ok((res, vol_space)) => {
                    TRIAGE_UI.with(|s| {
                        s.borrow_mut()
                            .finish_prune(&removed_path, Some(removed_app_id));
                    });
                    let norm_removed = norm_path(&res.removed_path);
                    view.apps
                        .retain(|a| a.id != removed_app_id && norm_path(&a.path) != norm_removed);
                    if view.selected_app_id == Some(removed_app_id) {
                        view.selected_app_id = None;
                    }
                    if let Some(report) = view.roadmap.security_audit.report.as_mut() {
                        sync_report_after_prune(
                            report,
                            &view.apps,
                            removed_app_id,
                            &res.removed_path,
                        );
                    }
                    view.reclaimed_total_bytes = view
                        .reclaimed_total_bytes
                        .saturating_add(res.reclaimed_bytes);
                    view.volume_space = vol_space;

                    let (title, detail, delta) = format_prune_history(loc, &res);
                    view.push_history(HistoryKind::Uninstall, title, detail, delta);
                    view.sync_tray_status(cx);
                    view.set_toast(format_prune_toast(loc, &res), cx);
                }
                Err(err) => {
                    TRIAGE_UI.with(|s| s.borrow_mut().finish_prune(&removed_path, None));
                    view.set_toast(err, cx);
                }
            }
            cx.notify();
        });
    })
    .detach();
}

fn norm_path(path: &str) -> String {
    path.trim().trim_end_matches('/').to_lowercase()
}

pub(super) fn format_prune_toast(loc: Locale, res: &DuplicatePruneResult) -> String {
    let size = format_size(res.reclaimed_bytes);
    match (loc, res.used_trash) {
        (Locale::ZhHans, true) => format!(
            "已将重复副本「{}」移入废纸篓（释放 {}），主副本与共享用户数据已完整保留。",
            res.removed_name, size
        ),
        (Locale::ZhHans, false) => format!(
            "已移除重复副本「{}」（释放 {}），主副本与共享用户数据已完整保留。",
            res.removed_name, size
        ),
        (Locale::En, true) => format!(
            "Moved duplicate copy \"{}\" to Trash ({} reclaimed). Primary copy and shared user data preserved.",
            res.removed_name, size
        ),
        (Locale::En, false) => format!(
            "Removed duplicate copy \"{}\" ({} reclaimed). Primary copy and shared user data preserved.",
            res.removed_name, size
        ),
    }
}

pub(super) fn format_prune_history(
    loc: Locale,
    res: &DuplicatePruneResult,
) -> (String, String, Option<String>) {
    let title = match (loc, res.used_trash) {
        (Locale::ZhHans, true) => format!("移入废纸篓重复副本 · {}", res.removed_name),
        (Locale::ZhHans, false) => format!("移除重复副本 · {}", res.removed_name),
        (Locale::En, true) => format!("Trash duplicate copy · {}", res.removed_name),
        (Locale::En, false) => format!("Remove duplicate copy · {}", res.removed_name),
    };
    let detail = format!(
        "{} ({})",
        res.removed_path,
        pick_for(
            loc,
            "仅移除冗余 .app 本体",
            "Removed redundant .app bundle only"
        )
    );
    let delta = (res.reclaimed_bytes > 0).then(|| format!("-{}", format_size(res.reclaimed_bytes)));
    (title, detail, delta)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_expand_toggle_keeps_single_expanded_item_and_toggles_off() {
        let mut st = TriageUiState::default();
        assert_eq!(st.expanded_app_id, None);

        assert!(st.toggle_expanded(10));
        assert_eq!(st.expanded_app_id, Some(10));

        assert!(st.toggle_expanded(22));
        assert_eq!(st.expanded_app_id, Some(22));

        assert!(!st.toggle_expanded(22));
        assert_eq!(st.expanded_app_id, None);
    }

    #[test]
    fn duplicate_prune_confirmation_state_machine_handles_confirm_cancel_and_busy_lock() {
        let mut st = TriageUiState {
            expanded_app_id: Some(7),
            ..Default::default()
        };

        st.request_prune_confirm(7, "/Users/u/Downloads/Demo.app");
        assert!(st.is_pending_prune(7, "/Users/u/Downloads/Demo.app"));
        assert!(!st.is_pending_prune(8, "/Users/u/Downloads/Demo.app"));

        st.cancel_prune_confirm();
        assert_eq!(st.pending_prune_copy, None);

        st.request_prune_confirm(7, "/Users/u/Downloads/Demo.app");
        assert!(st.begin_prune("/Users/u/Downloads/Demo.app"));
        assert_eq!(st.pending_prune_copy, None);
        assert_eq!(
            st.pruning_copy_path.as_deref(),
            Some("/Users/u/Downloads/Demo.app")
        );

        // 移除中不允许再次发起确认或并发移除
        st.request_prune_confirm(9, "/tmp/Other.app");
        assert_eq!(st.pending_prune_copy, None);
        assert!(!st.begin_prune("/tmp/Other.app"));

        st.finish_prune("/Users/u/Downloads/Demo.app", Some(7));
        assert_eq!(st.pruning_copy_path, None);
        assert_eq!(st.expanded_app_id, None);
    }

    #[test]
    fn prune_toast_and_history_explicitly_mention_preserved_data_in_both_locales() {
        let res = DuplicatePruneResult {
            removed_name: "Beta".into(),
            removed_path: "/tmp/Beta.app".into(),
            reclaimed_bytes: 2048,
            used_trash: true,
        };
        let zh = format_prune_toast(Locale::ZhHans, &res);
        assert!(zh.contains("主副本") && zh.contains("共享用户数据"));
        let en = format_prune_toast(Locale::En, &res);
        assert!(en.contains("Primary copy") && en.contains("shared user data"));

        let (title, detail, delta) = format_prune_history(Locale::En, &res);
        assert!(title.contains("Beta"));
        assert!(detail.contains("/tmp/Beta.app"));
        assert!(delta.is_some());
    }
}
