#[path = "purge_view/extra.rs"]
mod extra;
#[path = "purge_view/scan.rs"]
mod scan;

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::project_purge::{
    PurgeArtifact, PurgeArtifactKind, clean_purge_artifacts, default_purge_roots,
    filter_purge_artifacts, group_purge_artifacts, pick_directory_path, summarize_purge_by_kind,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{cleanup as i18n, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card, checkbox};
use crate::views::roadmap_state::{CleanupSubTab, PendingRoadmapConfirm, PurgeCleanPlan};

fn pill_shell(id: impl Into<ElementId>, active: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(9.0))
        .py(px(4.0))
        .rounded_full()
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .bg(if active { p.accent_soft } else { p.surface })
        .text_size(px(11.0))
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active { p.accent_text } else { p.text_muted })
}

fn reconcile_purge_kind_filter(
    kind_filter: &mut Option<PurgeArtifactKind>,
    items: &[PurgeArtifact],
) {
    if let Some(kind) = *kind_filter
        && !items.iter().any(|item| item.kind == kind)
    {
        *kind_filter = None;
    }
}

fn set_visible_purge_selected(
    items: &mut [PurgeArtifact],
    kind_filter: Option<PurgeArtifactKind>,
    selected: bool,
) {
    for item in items {
        if kind_filter.is_none_or(|kind| item.kind == kind) {
            item.selected = selected;
        }
    }
}

impl AppCycleView {
    pub(crate) fn select_visible_cleanup_non_special(
        &mut self,
        visible_ids: &[usize],
        cx: &mut Context<Self>,
    ) {
        let mut skipped_special = 0usize;
        for item in &mut self.cleanup_items {
            if visible_ids.contains(&item.id) {
                if matches!(
                    item.kind,
                    appcycle_core::CleanupKind::AiModel
                        | appcycle_core::CleanupKind::Xcode
                        | appcycle_core::CleanupKind::Container
                ) {
                    skipped_special += 1;
                } else {
                    item.selected = true;
                }
            }
        }
        if skipped_special > 0 {
            self.set_toast(
                i18n::toast_skipped_special(current_locale(), skipped_special),
                cx,
            );
        } else {
            cx.notify();
        }
    }

    pub(crate) fn render_cleanup_sub_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use CleanupSubTab::*;
        let loc = current_locale();
        let p = self.p();
        let tabs = [
            ("clean-tab-sys", System, i18n::subtab_system(loc)),
            ("clean-tab-purge", ProjectPurge, i18n::subtab_purge(loc)),
            ("clean-tab-space", SpaceLens, i18n::subtab_space_lens(loc)),
            ("clean-tab-large", LargeFiles, i18n::subtab_large_files(loc)),
            (
                "clean-tab-apfs",
                ApfsSnapshots,
                i18n::subtab_apfs_snapshots(loc),
            ),
            (
                "clean-tab-universal-slim",
                UniversalSlim,
                pick_for(loc, "二进制瘦身", "Binary Slimmer"),
            ),
        ];
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .children(tabs.into_iter().map(|(id, target, label)| {
                let active = self.roadmap.cleanup_tab == target;
                div()
                    .id(id)
                    .cursor_pointer()
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(if active { p.accent_soft } else { p.surface })
                    .border_1()
                    .border_color(if active { p.accent } else { p.border })
                    .text_size(px(12.0))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active { p.accent_text } else { p.text_muted })
                    .whitespace_nowrap()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.roadmap.cleanup_tab = target;
                        match target {
                            ProjectPurge if !this.roadmap.purge.scanned_once => {
                                this.trigger_purge_scan(cx)
                            }
                            SpaceLens if this.roadmap.space.snapshot.is_none() => {
                                this.trigger_space_scan("~".into(), cx)
                            }
                            LargeFiles if !this.roadmap.large_files.scanned_once => {
                                this.trigger_large_files_scan(cx)
                            }
                            ApfsSnapshots if !this.roadmap.apfs_snapshots.scanned_once => {
                                this.trigger_apfs_snapshots_scan(cx)
                            }
                            UniversalSlim if !this.roadmap.universal_slim.scanned_once => {
                                this.trigger_universal_slim_scan(cx)
                            }
                            _ => {}
                        }
                        cx.notify();
                    }))
                    .child(label)
            }))
    }

    pub(crate) fn effective_purge_roots(&self) -> Vec<String> {
        if self.settings.purge_roots.is_empty() {
            default_purge_roots()
        } else {
            self.settings.purge_roots.clone()
        }
    }

    pub(crate) fn add_purge_root_action(&mut self, cx: &mut Context<Self>) {
        let prompt = i18n::purge_pick_dir_prompt(current_locale());
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move { pick_directory_path(prompt) })
                .await;
            let Some(dir) = picked else {
                return;
            };
            let short = shorten_home(&dir);
            let _ = this.update(cx, |view, cx| {
                if view.settings.purge_roots.is_empty() {
                    view.settings.purge_roots = default_purge_roots();
                }
                if !view.settings.purge_roots.iter().any(|r| r == &short) {
                    view.settings.purge_roots.push(short.clone());
                    view.save_settings(cx);
                    view.set_toast(i18n::purge_toast_added_root(current_locale(), &short), cx);
                    view.trigger_purge_scan(cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn execute_purge_clean(
        &mut self,
        plan: std::sync::Arc<PurgeCleanPlan>,
        cx: &mut Context<Self>,
    ) {
        let Some(roots) = self.current_purge_roots(cx) else {
            return;
        };
        if !plan.matches(&self.roadmap.purge, self.settings.use_trash) {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "清理项目或设置已变，请重新确认",
                    "Items or settings changed. Review the selection again.",
                ),
                cx,
            );
            return;
        }
        let use_trash = plan.use_trash;
        self.roadmap.purge.cleaning = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (cleaned, reclaimed, errors) = cx
                .background_executor()
                .spawn(async move { clean_purge_artifacts(&plan.targets, &roots, use_trash) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.purge.cleaning = false;
                let size_str = format_size(reclaimed);
                if cleaned > 0 {
                    view.reclaimed_total_bytes =
                        view.reclaimed_total_bytes.saturating_add(reclaimed);
                    view.volume_space = appcycle_core::fs_utils::root_volume_space();
                    view.push_history(
                        HistoryKind::Clean,
                        i18n::purge_history_title(loc, cleaned),
                        i18n::purge_history_detail(loc, use_trash, &size_str),
                        Some(format!("-{}", size_str)),
                    );
                }
                if errors.is_empty() {
                    view.set_toast(i18n::purge_toast_cleaned(loc, cleaned, &size_str), cx);
                } else {
                    view.set_toast(
                        i18n::purge_toast_partial(
                            loc,
                            cleaned,
                            &size_str,
                            errors.len(),
                            &errors[0],
                        ),
                        cx,
                    );
                }
                view.trigger_purge_scan(cx);
            });
        })
        .detach();
    }

    pub(crate) fn render_purge_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let st = &self.roadmap.purge;
        let roots = self.effective_purge_roots();
        let ready = st.ready_for(&roots);
        if st.scanned_once && !st.loading && !st.cleaning && !ready {
            self.refresh_changed_purge_scope(cx);
        }
        let items = if ready { st.items.as_slice() } else { &[] };
        let filtered_items = filter_purge_artifacts(items, st.kind_filter);
        let mut groups = group_purge_artifacts(&filtered_items);
        extra::apply_purge_sort(&mut groups);
        let kind_summaries = summarize_purge_by_kind(items);
        let selected_count = items.iter().filter(|i| i.selected).count();
        let selected_bytes = items
            .iter()
            .filter(|i| i.selected)
            .fold(0u64, |sum, item| sum.saturating_add(item.size_bytes));
        let total_bytes = items
            .iter()
            .fold(0u64, |sum, item| sum.saturating_add(item.size_bytes));
        let title = if ready {
            i18n::purge_header_title(loc, items.len(), &format_size(total_bytes))
        } else {
            i18n::subtab_purge(loc).to_string()
        };
        let extra_toolbar = ready.then(|| self.render_purge_extra_toolbar(cx));

        let day_pill = |days: u32, label: &'static str| {
            pill_shell(
                ("purge-days", days as usize),
                st.min_inactive_days == days,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.roadmap.purge.min_inactive_days = days;
                this.trigger_purge_scan(cx);
            }))
            .child(label)
        };

        let batch_btn = |id: &'static str, label: &'static str, selected: bool| {
            div()
                .id(id)
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border_strong)
                .text_size(px(11.0))
                .text_color(p.text)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.current_purge_roots(cx).is_none() {
                        return;
                    }
                    set_visible_purge_selected(
                        &mut this.roadmap.purge.items,
                        this.roadmap.purge.kind_filter,
                        selected,
                    );
                    cx.notify();
                }))
                .child(label)
        };

        let mut control_card = card(p).p(px(14.0)).flex().flex_col().gap(px(10.0));
        control_card = control_card
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(i18n::purge_header_desc(loc)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-purge-rescan")
                                    .cursor_pointer()
                                    .px(px(11.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_purge_scan(cx);
                                    }))
                                    .child(i18n::purge_btn_scan(loc, st.loading)),
                            )
                            .child(
                                div()
                                    .id("btn-purge-clean")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if selected_count == 0 || st.cleaning {
                                        p.track
                                    } else if self.settings.use_trash {
                                        p.accent
                                    } else {
                                        p.danger
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if selected_count == 0 || st.cleaning {
                                        p.text_subtle
                                    } else {
                                        rgb(0xffffff)
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.current_purge_roots(cx).is_none() {
                                            return;
                                        }
                                        let plan = PurgeCleanPlan::capture(
                                            &this.roadmap.purge,
                                            this.settings.use_trash,
                                        );
                                        if plan.targets.is_empty() {
                                            this.set_toast(
                                                i18n::purge_toast_select_first(current_locale()),
                                                cx,
                                            );
                                            return;
                                        }
                                        this.roadmap.pending_confirm =
                                            Some(PendingRoadmapConfirm::PurgeClean { plan });
                                        cx.notify();
                                    }))
                                    .child(i18n::purge_btn_clean(
                                        loc,
                                        st.cleaning,
                                        self.settings.use_trash,
                                        selected_count,
                                        &format_size(selected_bytes),
                                    )),
                            ),
                    ),
            )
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
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_subtle)
                                    .child(i18n::purge_roots_label(loc)),
                            )
                            .children(roots.into_iter().enumerate().map(|(i, r)| {
                                let r_rm = r.clone();
                                div()
                                    .id(("purge-root", i))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(r)
                                    .child(
                                        div()
                                            .id(("purge-root-x", i))
                                            .cursor_pointer()
                                            .text_color(p.text_subtle)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.settings.purge_roots.is_empty() {
                                                    this.settings.purge_roots =
                                                        default_purge_roots();
                                                }
                                                this.settings.purge_roots.retain(|x| x != &r_rm);
                                                if this.settings.purge_roots.is_empty() {
                                                    this.set_toast(
                                                        pick_for(
                                                            current_locale(),
                                                            "已恢复自动查找项目目录",
                                                            "Project folders will be detected automatically.",
                                                        ),
                                                        cx,
                                                    );
                                                }
                                                this.save_settings(cx);
                                                this.trigger_purge_scan(cx);
                                            }))
                                            .child("×"),
                                    )
                            }))
                            .child(
                                div()
                                    .id("btn-purge-add-root")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(p.accent_soft)
                                    .text_size(px(11.0))
                                    .text_color(p.accent_text)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.add_purge_root_action(cx);
                                    }))
                                    .child(i18n::purge_btn_add_root(loc)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(day_pill(0, i18n::purge_day_pill(loc, 0)))
                            .child(day_pill(7, i18n::purge_day_pill(loc, 7)))
                            .child(day_pill(14, i18n::purge_day_pill(loc, 14)))
                            .child(day_pill(30, i18n::purge_day_pill(loc, 30))),
                    ),
            )
            .children(extra_toolbar);

        if !items.is_empty() {
            let all_label = format!("{} ({})", pick_for(loc, "全部", "All"), items.len());
            control_card = control_card.child(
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
                            .child(
                                pill_shell("purge-filter-all", st.kind_filter.is_none(), p)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.roadmap.purge.kind_filter = None;
                                        cx.notify();
                                    }))
                                    .child(all_label),
                            )
                            .children(kind_summaries.into_iter().enumerate().map(|(idx, s)| {
                                let k = s.kind;
                                pill_shell(("purge-filter-kind", idx), st.kind_filter == Some(k), p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.roadmap.purge.kind_filter = Some(k);
                                        cx.notify();
                                    }))
                                    .child(format!(
                                        "{} · {}",
                                        k.label(),
                                        format_size(s.total_bytes)
                                    ))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(batch_btn(
                                "btn-purge-select-visible",
                                pick_for(loc, "全选当前", "Select Visible"),
                                true,
                            ))
                            .child(batch_btn(
                                "btn-purge-clear-visible",
                                pick_for(loc, "清空勾选", "Clear Selection"),
                                false,
                            )),
                    ),
            );
        }

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(control_card)
            .child(
                div()
                    .id("purge-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(if st.loading || groups.is_empty() {
                        let msg = if st.cleaning {
                            pick_for(loc, "正在清理项目产物…", "Cleaning build artifacts…")
                        } else if st.loading || (st.scanned_once && !ready) {
                            i18n::purge_loading(loc)
                        } else {
                            i18n::purge_empty(loc, ready)
                        };
                        vec![
                            card(p)
                                .p(px(28.0))
                                .flex()
                                .justify_center()
                                .child(div().text_size(px(13.0)).text_color(p.text_muted).child(msg))
                                .into_any_element(),
                        ]
                    } else {
                        groups
                            .into_iter()
                            .enumerate()
                            .map(|(gi, grp)| {
                                card(p)
                                    .id(("purge-grp", gi))
                                    .p(px(12.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(grp.project_name),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .child(grp.project_dir),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.accent_text)
                                                    .child(format_size(grp.total_bytes)),
                                            ),
                                    )
                                    .children(grp.items.into_iter().map(|item| {
                                        let id = item.id;
                                        let path_rev = item.artifact_path.clone();
                                        let path_select = item.artifact_path.clone();
                                        div()
                                            .id(("purge-item", id))
                                            .cursor_pointer()
                                            .px(px(10.0))
                                            .py(px(7.0))
                                            .rounded(px(8.0))
                                            .bg(p.surface_elevated)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.current_purge_roots(cx).is_none() {
                                                    return;
                                                }
                                                if let Some(slot) = this
                                                    .roadmap
                                                    .purge
                                                    .items
                                                    .iter_mut()
                                                    .find(|x| x.artifact_path == path_select)
                                                {
                                                    slot.selected = !slot.selected;
                                                    cx.notify();
                                                }
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(checkbox(item.selected, p))
                                                    .child(badge(
                                                        item.kind.label(),
                                                        p.accent_soft,
                                                        p.accent_text,
                                                    ))
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_muted)
                                                            .child(item.artifact_path),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .text_color(p.text_subtle)
                                                            .child(item.age_label),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(format_size(item.size_bytes)),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("purge-finder", id))
                                                            .cursor_pointer()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            .rounded(px(5.0))
                                                            .bg(p.surface)
                                                            .border_1()
                                                            .border_color(p.border)
                                                            .text_size(px(10.0))
                                                            .text_color(p.text_muted)
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    let _ = reveal_in_finder(
                                                                        &path_rev,
                                                                    );
                                                                    this.set_toast(
                                                                        i18n::toast_revealed_in_finder(
                                                                            current_locale(),
                                                                        ),
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child("Finder"),
                                                    ),
                                            )
                                    }))
                                    .into_any_element()
                            })
                            .collect()
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{reconcile_purge_kind_filter, set_visible_purge_selected};
    use appcycle_core::project_purge::{PurgeArtifact, PurgeArtifactKind};

    fn dummy(id: usize, kind: PurgeArtifactKind, selected: bool) -> PurgeArtifact {
        PurgeArtifact {
            id,
            project_name: format!("p{id}"),
            project_dir: format!("~/code/p{id}"),
            artifact_path: format!("~/code/p{id}/{}", kind.dir_name()),
            kind,
            size_bytes: 2_000_000,
            inactive_days: 20,
            age_label: "20 days ago".into(),
            selected,
        }
    }

    #[test]
    fn visible_batch_selection_and_filter_reconcile() {
        let mut items = vec![
            dummy(1, PurgeArtifactKind::SwiftBuild, false),
            dummy(2, PurgeArtifactKind::PythonVenv, true),
            dummy(3, PurgeArtifactKind::SwiftBuild, false),
        ];
        set_visible_purge_selected(&mut items, Some(PurgeArtifactKind::SwiftBuild), true);
        assert!(items[0].selected && items[1].selected && items[2].selected);
        set_visible_purge_selected(&mut items, Some(PurgeArtifactKind::SwiftBuild), false);
        assert!(!items[0].selected && items[1].selected && !items[2].selected);
        set_visible_purge_selected(&mut items, None, false);
        assert!(items.iter().all(|i| !i.selected));

        let mut filter = Some(PurgeArtifactKind::ZigBuild);
        reconcile_purge_kind_filter(&mut filter, &items);
        assert_eq!(filter, None);
        let mut keep = Some(PurgeArtifactKind::SwiftBuild);
        reconcile_purge_kind_filter(&mut keep, &items);
        assert_eq!(keep, Some(PurgeArtifactKind::SwiftBuild));
    }
}
