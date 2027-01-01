use std::cell::RefCell;
use std::sync::Arc;

use appcycle_core::batch_uninstall::{
    BulkAppSelection, BulkUninstallPlan, BulkUninstallPlanItem, build_bulk_uninstall_plan,
    collect_uninstallable_ids, execute_bulk_uninstall_plan, format_bulk_history_entry,
    format_bulk_modal_copy, format_bulk_plan_summary, format_bulk_result_toast,
    format_bulk_selection_markdown,
};
use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::fs_utils::{root_volume_space, shorten_home};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::{AppEntry, HistoryKind, SystemSnapshot, format_size, mark_shared_residuals};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, modals as tm, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

#[derive(Default)]
struct BulkSelectUiState {
    active: bool,
    selected: BulkAppSelection,
    confirmation: Option<Arc<BulkConfirmation>>,
    running: bool,
}

impl BulkSelectUiState {
    fn plan(&self, apps: &[AppEntry]) -> BulkUninstallPlan {
        build_bulk_uninstall_plan(apps, &self.selected.current_ids(apps))
    }
}

struct BulkConfirmation {
    plan: BulkUninstallPlan,
    use_trash: bool,
}

impl BulkConfirmation {
    fn matches(&self, state: &BulkSelectUiState, apps: &[AppEntry], use_trash: bool) -> bool {
        !self.plan.is_empty()
            && self.use_trash == use_trash
            && self.plan.same_targets(&state.plan(apps))
    }
}

thread_local! {
    static BULK_STATE: RefCell<BulkSelectUiState> = RefCell::new(BulkSelectUiState::default());
}

pub(crate) fn is_bulk_select_active() -> bool {
    BULK_STATE.with(|s| s.borrow().active)
}

pub(crate) fn is_bulk_confirm_open() -> bool {
    BULK_STATE.with(|s| s.borrow().confirmation.is_some())
}

/// 若批量卸载确认弹窗处于打开且非运行态，则关闭它并返回 `true`。
pub(crate) fn dismiss_bulk_confirm_if_idle() -> bool {
    BULK_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.confirmation.is_none() || st.running {
            return false;
        }
        st.confirmation = None;
        true
    })
}

pub(crate) fn is_app_bulk_selected(app: &AppEntry) -> bool {
    BULK_STATE.with(|s| s.borrow().selected.contains(app))
}

pub(crate) fn toggle_app_bulk_selected(app: &AppEntry) -> bool {
    BULK_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.running || st.confirmation.is_some() {
            st.selected.contains(app)
        } else {
            st.selected.toggle(app)
        }
    })
}

fn prune_bulk_selection(apps: &[AppEntry]) {
    BULK_STATE.with(|s| s.borrow_mut().selected.retain_apps(apps));
}

fn bar_btn(enabled: bool, bg: Rgba, border: Rgba, fg: Rgba, p: Palette) -> Div {
    let base = div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(7.0));
    base.bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(12.0))
        .text_color(fg)
        .when(enabled, |d| {
            d.cursor_pointer().hover(move |s| s.bg(p.surface_hover))
        })
        .when(!enabled, |d| d.opacity(0.55))
}

fn danger_btn(enabled: bool, disabled_opacity: f32, p: Palette) -> Div {
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .rounded(px(7.0))
        .bg(p.danger)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(0xffffff))
        .when(enabled, |d| d.cursor_pointer().hover(|s| s.opacity(0.9)))
        .when(!enabled, |d| d.opacity(disabled_opacity))
}

fn preview_row(item: &BulkUninstallPlanItem, loc: Locale, p: Palette) -> Div {
    let total = format_size(item.binary_size_bytes.saturating_add(item.residual_bytes));
    let detail = match loc {
        Locale::ZhHans => format!(
            "本体 {} · {} 项关联残留 ({})",
            format_size(item.binary_size_bytes),
            item.exclusive_residuals.len(),
            format_size(item.residual_bytes)
        ),
        Locale::En => format!(
            "App {} · {} residuals ({})",
            format_size(item.binary_size_bytes),
            item.exclusive_residuals.len(),
            format_size(item.residual_bytes)
        ),
    };
    let left_title = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text)
                .child(item.name.clone()),
        )
        .when(item.running, |d| {
            d.child(badge(
                pick_for(loc, "运行中", "Running"),
                p.warning_soft,
                p.warning,
            ))
        });
    let left = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(left_title)
        .child(
            div()
                .text_size(px(11.0))
                .text_color(p.text_muted)
                .truncate()
                .child(shorten_home(std::path::Path::new(&item.path))),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(p.text_subtle)
                .child(detail),
        );
    div()
        .px(px(8.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(left)
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text)
                .child(total),
        )
}

impl AppCycleView {
    pub(crate) fn render_bulk_select_toggle_btn(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (p, loc) = (self.p(), current_locale());
        let (active, running) = BULK_STATE.with(|s| {
            let st = s.borrow();
            (st.active, st.running)
        });
        let label = if active {
            pick_for(loc, "退出多选", "Done")
        } else {
            pick_for(loc, "多选", "Select")
        };
        bar_btn(
            !self.loading && !running,
            if active { p.accent_soft } else { p.surface },
            if active { p.accent } else { p.border },
            if active { p.accent_text } else { p.text_muted },
            p,
        )
        .id("apps-bulk-select-toggle")
        .rounded(px(8.0))
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .on_click(cx.listener(|this, _, _, cx| {
            if !this.loading {
                BULK_STATE.with(|s| {
                    let mut st = s.borrow_mut();
                    if !st.running {
                        st.active = !st.active;
                        if !st.active {
                            st.selected.clear();
                            st.confirmation = None;
                        }
                    }
                });
                cx.notify();
            }
        }))
        .child(label)
    }

    pub(crate) fn render_bulk_action_bar(
        &self,
        filtered: &[AppEntry],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (active, running) = BULK_STATE.with(|s| {
            let st = s.borrow();
            (st.active, st.running)
        });
        if !active {
            return None;
        }
        let (p, loc) = (self.p(), current_locale());
        let plan = BULK_STATE.with(|s| s.borrow().plan(&self.apps));
        let cnt = plan.items.len();
        let vis_cnt = collect_uninstallable_ids(filtered).len();
        let badge_txt = match loc {
            Locale::ZhHans => format!("已选 {cnt} 款"),
            Locale::En => format!("{cnt} selected"),
        };
        let uninst_txt = match loc {
            Locale::ZhHans => format!("批量卸载 ({cnt})"),
            Locale::En => format!("Uninstall ({cnt})"),
        };

        let btn_sel = bar_btn(
            vis_cnt > 0 && !running,
            p.surface_elevated,
            p.border_strong,
            if vis_cnt > 0 { p.text } else { p.text_subtle },
            p,
        )
        .id("bulk-select-visible-btn")
        .child(pick_for(loc, "全选可卸载", "Select Visible"))
        .on_click(cx.listener(move |this, _, _, cx| {
            if running {
                return;
            }
            let apps = this.filtered_apps();
            if collect_uninstallable_ids(&apps).is_empty() {
                this.set_toast(
                    pick_for(
                        current_locale(),
                        "当前筛选列表内没有可批量卸载的应用",
                        "No uninstallable apps in current filter",
                    ),
                    cx,
                );
                return;
            }
            BULK_STATE.with(|s| {
                let mut st = s.borrow_mut();
                if !st.running {
                    st.selected.select_all(&apps);
                }
            });
            cx.notify();
        }));
        let btn_clr = bar_btn(
            cnt > 0 && !running,
            p.surface_elevated,
            p.border,
            if cnt > 0 { p.text_muted } else { p.text_subtle },
            p,
        )
        .id("bulk-clear-btn")
        .child(pick_for(loc, "清空", "Clear"))
        .on_click(cx.listener(|_, _, _, cx| {
            BULK_STATE.with(|s| {
                let mut st = s.borrow_mut();
                if !st.running {
                    st.selected.clear();
                }
            });
            cx.notify();
        }));
        let btn_cpy = bar_btn(
            cnt > 0,
            p.surface_elevated,
            p.border,
            if cnt > 0 { p.text } else { p.text_subtle },
            p,
        )
        .id("bulk-copy-list-btn")
        .child(pick_for(loc, "复制清单", "Copy List"))
        .on_click(cx.listener(|this, _, _, cx| this.copy_bulk_selection_markdown_action(cx)));
        let btn_del = danger_btn(cnt > 0 && !running, 0.45, p)
            .id("bulk-uninstall-open-btn")
            .px(px(12.0))
            .py(px(5.0))
            .child(uninst_txt)
            .on_click(cx.listener(|this, _, _, cx| {
                if is_bulk_confirm_open() {
                    return;
                }
                let plan = BULK_STATE.with(|s| s.borrow().plan(&this.apps));
                if plan.is_empty() {
                    this.set_toast(
                        pick_for(
                            current_locale(),
                            "请先勾选至少 1 款可卸载应用",
                            "Select at least 1 uninstallable app first",
                        ),
                        cx,
                    );
                    return;
                }
                let confirmation = BulkConfirmation {
                    plan,
                    use_trash: this.settings.use_trash,
                };
                BULK_STATE.with(|s| s.borrow_mut().confirmation = Some(Arc::new(confirmation)));
                cx.notify();
            }));

        let left = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .min_w(px(0.0))
            .child(badge(
                badge_txt,
                if cnt > 0 { p.accent_soft } else { p.track },
                if cnt > 0 { p.accent_text } else { p.text_muted },
            ))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(p.text_muted)
                    .child(format_bulk_plan_summary(&plan, loc)),
            );
        let right = div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .child(btn_sel)
            .child(btn_clr)
            .child(btn_cpy)
            .child(btn_del);
        Some(
            card(p)
                .px(px(12.0))
                .py(px(9.0))
                .border_color(p.accent)
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(left)
                .child(right)
                .into_any_element(),
        )
    }

    fn copy_bulk_selection_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let ids = BULK_STATE.with(|s| s.borrow().selected.current_ids(&self.apps));
        let refs: Vec<&AppEntry> = self.apps.iter().filter(|a| ids.contains(&a.id)).collect();
        if refs.is_empty() {
            self.set_toast(
                pick_for(loc, "请先勾选至少 1 款应用", "Select at least 1 app first"),
                cx,
            );
            return;
        }
        let md = format_bulk_selection_markdown(&refs, loc);
        let msg = match copy_to_clipboard(&md) {
            Ok(()) => match loc {
                Locale::ZhHans => format!("已复制 {} 款已选应用的 Markdown 清单", refs.len()),
                Locale::En => format!("Copied Markdown list for {} selected apps", refs.len()),
            },
            Err(err) => match loc {
                Locale::ZhHans => format!("复制清单失败：{err}"),
                Locale::En => format!("Failed to copy list: {err}"),
            },
        };
        self.set_toast(msg, cx);
    }

    pub(crate) fn render_bulk_uninstall_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (request, running) = BULK_STATE.with(|s| {
            let st = s.borrow();
            (st.confirmation.clone(), st.running)
        });
        let request = request?;
        let (p, loc) = (self.p(), current_locale());
        let plan = &request.plan;
        let item_count = plan.items.len();
        let (title, mode_desc, confirm_label) =
            format_bulk_modal_copy(plan, request.use_trash, running, loc);
        let (running_cnt, shared_cnt) =
            (plan.running_count(), plan.preserved_shared_residual_count);

        let notices = div()
            .p(px(10.0)).rounded(px(8.0)).bg(p.surface_elevated).border_1().border_color(p.border).flex().flex_col().gap(px(4.0))
            .when(running_cnt > 0, |col| col.child(div().text_size(px(11.0)).text_color(p.warning).child(match loc {
                Locale::ZhHans => format!("• 其中 {running_cnt} 款应用正在运行，卸载前将先尝试温和退出"),
                Locale::En => format!("• {running_cnt} running apps will be quit gently before removal"),
            })))
            .when(shared_cnt > 0, |col| col.child(div().text_size(px(11.0)).text_color(p.text_subtle).child(match loc {
                Locale::ZhHans => format!("• 已自动保留 {shared_cnt} 项仍被其他应用共享的残留目录以防误删"),
                Locale::En => format!("• {shared_cnt} shared residual paths used by remaining apps are preserved"),
            })));

        let preview = div()
            .id("bulk-uninstall-preview-scroll")
            .max_h(px(230.0))
            .overflow_y_scroll()
            .rounded(px(8.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .children(plan.items.iter().map(|item| preview_row(item, loc, p)));

        let footer = div()
            .flex()
            .justify_end()
            .gap(px(10.0))
            .child(
                bar_btn(!running, p.surface_elevated, p.border_strong, p.text, p)
                    .id("bulk-uninstall-cancel-btn")
                    .rounded(px(8.0))
                    .px(px(14.0))
                    .py(px(7.0))
                    .child(tm::btn_cancel(loc))
                    .on_click(cx.listener(|_, _, _, cx| {
                        dismiss_bulk_confirm_if_idle();
                        cx.notify();
                    })),
            )
            .child(
                danger_btn(!running && item_count > 0, 0.55, p)
                    .id("bulk-uninstall-confirm-btn")
                    .rounded(px(8.0))
                    .px(px(14.0))
                    .py(px(7.0))
                    .child(confirm_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.execute_bulk_uninstall_action(request.clone(), cx);
                    })),
            );

        let modal_card = div()
            .id("bulk-uninstall-card")
            .occlude()
            .w(px(560.0))
            .max_h(px(560.0))
            .rounded(px(14.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(p.text_muted)
                    .child(mode_desc),
            )
            .when(running_cnt > 0 || shared_cnt > 0, |d| d.child(notices))
            .child(preview)
            .child(footer);

        Some(
            div()
                .id("bulk-uninstall-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .bg(p.overlay)
                .flex()
                .items_center()
                .justify_center()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|_, _, _, cx| {
                    dismiss_bulk_confirm_if_idle();
                    cx.notify();
                }))
                .child(modal_card)
                .into_any_element(),
        )
    }

    fn execute_bulk_uninstall_action(
        &mut self,
        request: Arc<BulkConfirmation>,
        cx: &mut Context<Self>,
    ) {
        let current = BULK_STATE.with(|s| {
            let st = s.borrow();
            !st.running
                && st
                    .confirmation
                    .as_ref()
                    .is_some_and(|p| Arc::ptr_eq(p, &request))
        });
        if !current {
            return;
        }
        if self.loading || self.scanning {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "请等待扫描完成后再确认",
                    "Wait for the scan to finish before confirming.",
                ),
                cx,
            );
            return;
        }
        let valid = BULK_STATE
            .with(|s| request.matches(&s.borrow(), &self.apps, self.settings.use_trash));
        if !valid {
            dismiss_bulk_confirm_if_idle();
            prune_bulk_selection(&self.apps);
            self.set_toast(
                pick_for(
                    current_locale(),
                    "卸载清单或设置已变，请重新确认",
                    "The removal list or settings changed. Review the selection again.",
                ),
                cx,
            );
            return;
        }
        let use_trash = request.use_trash;
        BULK_STATE.with(|s| s.borrow_mut().running = true);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let worker = request.clone();
            let summary = cx
                .background_executor()
                .spawn(async move { execute_bulk_uninstall_plan(&worker.plan, use_trash) })
                .await;
            let removed = request.plan.removed_selection(&summary);
            BULK_STATE.with(|s| {
                let mut st = s.borrow_mut();
                st.running = false;
                st.confirmation = None;
                st.selected.forget(&removed);
            });
            let _ = this.update(cx, |view, cx| {
                let toast_loc = current_locale();
                if !summary.removed_app_ids.is_empty() {
                    let removed_set = removed.current_ids(&view.apps);
                    view.app_snapshot_map
                        .retain(|path, (_, id)| !removed.matches(path, id));
                    for id in &removed_set {
                        view.adopt.candidates.remove(id);
                        view.adopt.batch_selected.remove(id);
                    }
                    view.apps.retain(|a| !removed_set.contains(&a.id));
                    view.updates
                        .retain(|u| u.app_id.is_none_or(|id| !removed_set.contains(&id)));
                    if view
                        .selected_app_id
                        .is_some_and(|sid| removed_set.contains(&sid))
                    {
                        view.selected_app_id = None;
                    }
                    mark_shared_residuals(&mut view.apps);
                    view.reclaimed_total_bytes = view
                        .reclaimed_total_bytes
                        .saturating_add(summary.total_freed_bytes);
                    view.volume_space = root_volume_space();
                    save_snapshot_cache(&SystemSnapshot {
                        apps: view.apps.clone(),
                        updates: view.updates.clone(),
                        cleanup_items: view.cleanup_items.clone(),
                        startup_items: view.startup_items.clone(),
                        fda_granted: view.fda_granted,
                    });
                    let (title, detail, delta) =
                        format_bulk_history_entry(toast_loc, use_trash, &summary);
                    view.push_history(HistoryKind::Uninstall, title, detail, delta);
                    view.sync_tray_status(cx);
                }
                prune_bulk_selection(&view.apps);
                view.set_toast(format_bulk_result_toast(toast_loc, use_trash, &summary), cx);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::{AppSource, Arch};

    #[test]
    fn bulk_state_toggle_and_prune_respects_uninstallable_apps() {
        BULK_STATE.with(|s| *s.borrow_mut() = BulkSelectUiState::default());
        assert!(!is_bulk_select_active());
        let mk = |id: usize, name: &str, path: &str, source: AppSource| AppEntry {
            id,
            name: name.into(),
            icon_text: "A".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: format!("com.{id}"),
            version: "1".into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source,
            arch: Arch::Arm64,
            signed_by: String::new(),
            path: path.into(),
            binary_size_bytes: 1,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: vec![],
        };
        let mut apps = [
            mk(1, "A", "/Applications/A.app", AppSource::Manual),
            mk(2, "Safari", "/Applications/Safari.app", AppSource::System),
        ];
        assert!(toggle_app_bulk_selected(&apps[0]));
        assert!(is_app_bulk_selected(&apps[0]));
        assert!(!toggle_app_bulk_selected(&apps[0]));
        assert!(!is_app_bulk_selected(&apps[0]));
        assert!(toggle_app_bulk_selected(&apps[0]));
        assert!(!toggle_app_bulk_selected(&apps[1]));
        let plan = BULK_STATE.with(|s| s.borrow().plan(&apps));
        let request = BulkConfirmation {
            plan,
            use_trash: true,
        };
        apps[0].id = 3;
        apps[1].id = 1;
        prune_bulk_selection(&apps);
        assert!(is_app_bulk_selected(&apps[0]) && !is_app_bulk_selected(&apps[1]));
        BULK_STATE.with(|s| {
            let st = s.borrow();
            assert!(request.matches(&st, &apps, true));
            assert!(!request.matches(&st, &apps, false));
            apps[0].bundle_id = "org.example.new".into();
            assert!(!request.matches(&st, &apps, true));
        });
        assert!(!is_app_bulk_selected(&apps[0]));
    }

    #[test]
    fn dismiss_bulk_confirm_if_idle_respects_running_state() {
        BULK_STATE.with(|s| *s.borrow_mut() = BulkSelectUiState::default());
        assert!(!is_bulk_confirm_open());
        assert!(!dismiss_bulk_confirm_if_idle());

        BULK_STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.confirmation = Some(Arc::new(BulkConfirmation {
                plan: BulkUninstallPlan::default(),
                use_trash: true,
            }));
            st.running = true;
        });
        assert!(is_bulk_confirm_open());
        assert!(!dismiss_bulk_confirm_if_idle());
        assert!(is_bulk_confirm_open());

        BULK_STATE.with(|s| s.borrow_mut().running = false);
        assert!(dismiss_bulk_confirm_if_idle());
        assert!(!is_bulk_confirm_open());
    }
}
