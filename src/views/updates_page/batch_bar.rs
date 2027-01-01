use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::homebrew::upgrade_homebrew_package_checked_with_progress;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::updates_report::plan::{
    build_selective_upgrade_plan, collect_safe_selectable_keys, filter_running_updates,
    format_batch_bar_summary, format_batch_history_detail, format_batch_summary_toast,
    format_selective_start_toast, format_skip_running_pill_label, format_skipped_notice,
    update_selection_key,
};
use appcycle_core::{AppEntry, HistoryKind, UpdateItem, UpdateSource};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::current_locale;
use crate::theme::Palette;
use crate::ui::{badge, card, checkbox};

#[derive(Default)]
struct BatchSelectState {
    select_mode: bool,
    skip_running: bool,
    selected_keys: HashSet<String>,
}

thread_local! {
    static BATCH_SELECT_STATE: RefCell<BatchSelectState> = RefCell::new(BatchSelectState::default());
}

fn with_state<R>(f: impl FnOnce(&mut BatchSelectState) -> R) -> R {
    BATCH_SELECT_STATE.with(|s| f(&mut s.borrow_mut()))
}

pub(super) fn is_select_mode() -> bool {
    BATCH_SELECT_STATE.with(|s| s.borrow().select_mode)
}

pub(super) fn is_skip_running() -> bool {
    BATCH_SELECT_STATE.with(|s| s.borrow().skip_running)
}

/// 若启用「跳过运行中应用」，过滤运行中桌面应用并返回被隐藏的数量。
pub(super) fn filter_visible_items(
    source_items: &[UpdateItem],
    apps: &[AppEntry],
) -> (Vec<UpdateItem>, usize) {
    filter_running_updates(source_items, apps, is_skip_running())
}

fn filter_pill(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    active_bg: Rgba,
    active_border: Rgba,
    active_fg: Rgba,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(999.0))
        .bg(if active { active_bg } else { p.surface })
        .border_1()
        .border_color(if active { active_border } else { p.border })
        .text_size(px(12.0))
        .whitespace_nowrap()
        .text_color(if active { active_fg } else { p.text_muted })
        .hover(move |s| if active { s } else { s.bg(p.surface_hover) })
        .child(label.into())
}

fn batch_secondary_btn(
    id: &'static str,
    label: impl Into<SharedString>,
    disabled: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(if disabled { p.track } else { p.surface })
        .border_1()
        .border_color(p.border)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(if disabled {
            p.text_subtle
        } else {
            p.text_muted
        })
        .child(label.into())
}

async fn run_single_selective_item(
    item: UpdateItem,
    idx: usize,
    total: usize,
    this: gpui::WeakEntity<AppCycleView>,
    cx: &mut gpui::AsyncApp,
) -> Result<(), String> {
    let ukey = item.stable_key();
    let pkg_label = item.name.clone();
    if item.source == UpdateSource::Homebrew {
        let pkg_name = item.package_name.unwrap_or_else(|| item.name.clone());
        let (is_cask, to_ver) = (item.is_cask, item.to_version);
        let prep = pick_for(
            current_locale(),
            "准备 Homebrew 升级…",
            "Preparing Homebrew upgrade…",
        );
        let shared = Arc::new(Mutex::new((0.05f32, prep.to_string())));
        let done_flag = Arc::new(AtomicBool::new(false));
        let app_path = this
            .update(cx, |v, _| {
                item.app_id
                    .and_then(|id| v.apps.iter().find(|a| a.id == id))
                    .map(|a| a.path.clone())
            })
            .ok()
            .flatten();
        let (s_poll, d_poll, ukey_poll, label_poll, this_poll) =
            (shared.clone(), done_flag.clone(), ukey, pkg_label, this);
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if d_poll.load(Ordering::Relaxed) {
                    break;
                }
                let snap = s_poll.lock().ok().map(|g| g.clone());
                let alive = this_poll
                    .update(cx, |view, cx| {
                        if !view.upgrading_all {
                            return false;
                        }
                        if let Some((ratio, msg)) = snap {
                            let overall = ((idx as f32 + ratio.clamp(0.0, 0.99)) / total as f32)
                                .clamp(0.02, 0.99);
                            view.active_updates
                                .insert(ukey_poll.clone(), (ratio, msg.clone()));
                            view.batch_upgrade_progress = Some((
                                idx + 1,
                                total,
                                overall,
                                format!("{label_poll} ({}/{total}) · {msg}", idx + 1),
                            ));
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        })
        .detach();

        let s_writer = shared;
        let res = cx
            .background_executor()
            .spawn(async move {
                upgrade_homebrew_package_checked_with_progress(
                    &pkg_name,
                    is_cask,
                    app_path.as_deref().map(Path::new),
                    Some(&to_ver),
                    |ratio, msg| {
                        if let Ok(mut g) = s_writer.lock() {
                            *g = (ratio, msg.to_string());
                        }
                    },
                )
            })
            .await;
        done_flag.store(true, Ordering::Relaxed);
        return res.map(|_| ());
    }

    let pkg_spec = item.package_name.unwrap_or_default().trim().to_string();
    if pkg_spec.is_empty() {
        return Err(pick_for(
            current_locale(),
            "缺少工具链包标识，无法执行升级",
            "Missing toolchain package spec",
        )
        .to_string());
    }
    let _ = this.update(cx, |view, cx| {
        let ratio = ((idx as f32 + 0.25) / total as f32).clamp(0.05, 0.99);
        let msg = match current_locale() {
            Locale::ZhHans => format!("正在升级 {pkg_label} ({}/{total})…", idx + 1),
            Locale::En => format!("Upgrading {pkg_label} ({}/{total})…", idx + 1),
        };
        view.active_updates
            .insert(ukey.clone(), (0.25, msg.clone()));
        view.batch_upgrade_progress = Some((idx + 1, total, ratio, msg));
        cx.notify();
    });
    cx.background_executor()
        .spawn(async move { appcycle_core::toolchain::upgrade_toolchain_item(&pkg_spec) })
        .await
        .map(|_| ())
}

struct BatchStep<'a> {
    ukey: &'a str,
    sel_key: &'a str,
    label: &'a str,
    app_id: Option<usize>,
    idx: usize,
    total: usize,
}

fn record_selective_step(
    view: &mut AppCycleView,
    cx: &mut Context<AppCycleView>,
    step: BatchStep<'_>,
    res: Result<(), String>,
    succeeded: &mut Vec<String>,
    failed: &mut Vec<(String, String)>,
) {
    view.active_updates.remove(step.ukey);
    match res {
        Ok(()) => {
            succeeded.push(step.label.to_string());
            with_state(|st| st.selected_keys.remove(step.sel_key));
            view.updates.retain(|u| u.stable_key() != step.ukey);
            if let Some(aid) = step.app_id
                && let Some(a) = view.apps.iter_mut().find(|a| a.id == aid)
            {
                if let Some((v, bv)) =
                    appcycle_core::update_verify::read_app_version_info(Path::new(&a.path))
                {
                    a.version = v;
                    a.build_version = bv;
                }
                a.new_version = None;
            }
            view.persist_snapshot_cache();
            view.sync_tray_status(cx);
        }
        Err(err) => failed.push((step.label.to_string(), err)),
    }
    let done_ratio = ((step.idx + 1) as f32 / step.total as f32).clamp(0.05, 1.0);
    let step_msg = match current_locale() {
        Locale::ZhHans => format!(
            "已完成 {} ({}/{})",
            step.label,
            (step.idx + 1).min(step.total),
            step.total
        ),
        Locale::En => format!(
            "Finished {} ({}/{})",
            step.label,
            (step.idx + 1).min(step.total),
            step.total
        ),
    };
    view.batch_upgrade_progress = Some((
        (step.idx + 1).min(step.total),
        step.total,
        done_ratio,
        step_msg,
    ));
    cx.notify();
}

impl AppCycleView {
    /// 渲染筛选胶囊栏右侧的「跳过运行中」与「多选」切换胶囊。
    pub(super) fn render_batch_filter_pills(
        &self,
        hidden_running: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let (skip_on, select_on) = (is_skip_running(), is_select_mode());
        let select_label = pick_for(
            loc,
            if select_on { "退出多选" } else { "多选" },
            if select_on { "Done" } else { "Select" },
        );

        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                filter_pill(
                    "upd-skip-running-pill",
                    format_skip_running_pill_label(loc, skip_on, hidden_running),
                    skip_on,
                    p.warning_soft,
                    p.warning,
                    p.warning,
                    p,
                )
                .on_click(cx.listener(|_, _, _, cx| {
                    with_state(|st| st.skip_running = !st.skip_running);
                    cx.notify();
                })),
            )
            .child(
                filter_pill(
                    "upd-select-mode-pill",
                    select_label,
                    select_on,
                    p.accent_soft,
                    p.accent,
                    p.accent_text,
                    p,
                )
                .when(select_on, |d| d.font_weight(FontWeight::MEDIUM))
                .on_click(cx.listener(|_, _, _, cx| {
                    with_state(|st| st.select_mode = !st.select_mode);
                    cx.notify();
                })),
            )
    }

    /// 渲染更新卡片左侧的复选框。
    pub(super) fn render_item_checkbox(
        &self,
        item: &UpdateItem,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let key = update_selection_key(item);
        let checked = BATCH_SELECT_STATE.with(|s| s.borrow().selected_keys.contains(&key));
        div()
            .id(("upd-select-chk", item.id))
            .cursor_pointer()
            .flex_shrink_0()
            .p(px(2.0))
            .on_click(cx.listener(move |_, _, _, cx| {
                with_state(|st| {
                    if !st.selected_keys.remove(&key) {
                        st.selected_keys.insert(key.clone());
                    }
                });
                cx.notify();
            }))
            .child(checkbox(checked, p))
    }

    /// 渲染运行中应用状态徽标。
    pub(super) fn render_running_badge(&self, highlight: bool) -> impl IntoElement {
        let p = self.p();
        badge(
            pick_for(current_locale(), "运行中", "Running"),
            if highlight { p.warning_soft } else { p.track },
            if highlight { p.warning } else { p.text_muted },
        )
    }

    /// 多选模式下顶部展示的紧凑批量操作工具条。
    pub(super) fn render_batch_action_bar(
        &self,
        source_items: &[UpdateItem],
        visible_items: &[UpdateItem],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let selected_keys = BATCH_SELECT_STATE.with(|s| s.borrow().selected_keys.clone());
        let selected_count = source_items
            .iter()
            .filter(|i| selected_keys.contains(&update_selection_key(i)))
            .count();
        let plan = build_selective_upgrade_plan(
            source_items,
            &selected_keys,
            &self.apps,
            is_skip_running(),
        );
        let upgrade_disabled =
            selected_count == 0 || self.settings.offline_mode || self.upgrading_all;
        let ignore_disabled = selected_count == 0 || self.upgrading_all;
        let clear_disabled = selected_count == 0;
        let (vis_safe, src_upg, src_ign) = (
            visible_items.to_vec(),
            source_items.to_vec(),
            source_items.to_vec(),
        );
        let summary_text = format_batch_bar_summary(loc, selected_count, &plan);

        card(p)
            .px(px(14.0))
            .py(px(10.0))
            .bg(p.surface_elevated)
            .border_color(p.border_strong)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(badge(
                        pick_for(loc, "批量操作", "Batch"),
                        p.accent_soft,
                        p.accent_text,
                    ))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .overflow_hidden()
                            .child(summary_text),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        batch_secondary_btn(
                            "btn-batch-select-safe",
                            pick_for(loc, "勾选安全可升级", "Select Safe"),
                            false,
                            p,
                        )
                        .cursor_pointer()
                        .hover(|s| s.bg(p.surface_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let safe = collect_safe_selectable_keys(&vis_safe, &this.apps, true);
                            let count = safe.len();
                            with_state(|st| st.selected_keys = safe);
                            if count == 0 {
                                this.set_toast(
                                    pick_for(
                                        current_locale(),
                                        "当前列表暂无安全可批量升级项",
                                        "No safe batch-upgradable updates in current view",
                                    ),
                                    cx,
                                );
                            } else {
                                cx.notify();
                            }
                        })),
                    )
                    .child(
                        div()
                            .id("btn-batch-upgrade-selected")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(if upgrade_disabled { p.track } else { p.accent })
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_nowrap()
                            .text_color(if upgrade_disabled {
                                p.text_subtle
                            } else {
                                rgb(0xffffff)
                            })
                            .when(!upgrade_disabled, |d| {
                                d.cursor_pointer()
                                    .hover(|s| s.opacity(0.92))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.start_selective_batch_upgrade(&src_upg, cx);
                                    }))
                            })
                            .child(match loc {
                                Locale::ZhHans => format!("升级选中 ({selected_count})"),
                                Locale::En => format!("Upgrade Selected ({selected_count})"),
                            }),
                    )
                    .child(
                        batch_secondary_btn(
                            "btn-batch-ignore-selected",
                            match loc {
                                Locale::ZhHans => format!("忽略选中 ({selected_count})"),
                                Locale::En => format!("Ignore Selected ({selected_count})"),
                            },
                            ignore_disabled,
                            p,
                        )
                        .when(!ignore_disabled, |d| {
                            d.cursor_pointer()
                                .hover(|s| s.bg(p.warning_soft).text_color(p.warning))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.batch_ignore_selected_updates(&src_ign, cx);
                                }))
                        }),
                    )
                    .child(
                        batch_secondary_btn(
                            "btn-batch-clear-selection",
                            pick_for(loc, "清空", "Clear"),
                            clear_disabled,
                            p,
                        )
                        .when(!clear_disabled, |d| {
                            d.cursor_pointer()
                                .hover(|s| s.bg(p.surface_hover))
                                .on_click(cx.listener(|_, _, _, cx| {
                                    with_state(|st| st.selected_keys.clear());
                                    cx.notify();
                                }))
                        }),
                    ),
            )
    }

    fn batch_ignore_selected_updates(
        &mut self,
        source_items: &[UpdateItem],
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        let selected_keys = BATCH_SELECT_STATE.with(|s| s.borrow().selected_keys.clone());
        let targets: Vec<UpdateItem> = source_items
            .iter()
            .filter(|item| selected_keys.contains(&update_selection_key(item)))
            .cloned()
            .collect();
        if targets.is_empty() {
            return;
        }
        let mut names = Vec::with_capacity(targets.len());
        for item in &targets {
            let ik = self.update_ignore_key(item);
            self.settings.ignore_app(&ik);
            let sel = update_selection_key(item);
            with_state(|st| st.selected_keys.remove(&sel));
            names.push(item.name.clone());
        }
        self.save_settings(cx);
        let count = names.len();
        let title = match loc {
            Locale::ZhHans => format!("批量忽略 {count} 项更新"),
            Locale::En => format!("Batch Ignored {count} Updates"),
        };
        self.push_history(
            HistoryKind::Config,
            title,
            names.join(pick_for(loc, "、", ", ")),
            None,
        );
        self.set_toast(
            match loc {
                Locale::ZhHans => format!("已忽略选中的 {count} 项更新"),
                Locale::En => format!("Ignored {count} selected updates"),
            },
            cx,
        );
        self.sync_tray_status(cx);
    }

    fn start_selective_batch_upgrade(
        &mut self,
        source_items: &[UpdateItem],
        cx: &mut Context<Self>,
    ) {
        if self.upgrading_all {
            return;
        }
        let loc = current_locale();
        if self.settings.offline_mode {
            self.set_toast(
                pick_for(
                    loc,
                    "离线模式已开启，无法批量升级",
                    "Offline mode enabled; cannot run batch upgrade",
                ),
                cx,
            );
            return;
        }

        let selected_keys = BATCH_SELECT_STATE.with(|s| s.borrow().selected_keys.clone());
        let plan = build_selective_upgrade_plan(
            source_items,
            &selected_keys,
            &self.apps,
            is_skip_running(),
        );
        let skipped_notice = format_skipped_notice(loc, &plan);

        let queue: Vec<UpdateItem> = plan
            .brew_items
            .into_iter()
            .chain(plan.toolchain_items)
            .filter(|item| !self.active_updates.contains_key(&item.stable_key()))
            .collect();
        if queue.is_empty() {
            self.set_toast(
                skipped_notice.unwrap_or_else(|| {
                    pick_for(loc, "未选中可升级项", "No upgradable items selected").to_string()
                }),
                cx,
            );
            return;
        }

        let total = queue.len();
        self.upgrading_all = true;
        for (idx, item) in queue.iter().enumerate() {
            let msg = match (idx == 0, loc) {
                (true, Locale::ZhHans) => format!("准备升级 {} (1/{total})…", item.name),
                (true, Locale::En) => format!("Preparing {} (1/{total})…", item.name),
                (false, Locale::ZhHans) => format!("排队中（{}/{total}）…", idx + 1),
                (false, Locale::En) => format!("Queued ({}/{total})…", idx + 1),
            };
            self.active_updates
                .insert(item.stable_key(), (if idx == 0 { 0.05 } else { 0.0 }, msg));
        }
        self.batch_upgrade_progress = Some((
            1,
            total,
            0.02,
            match loc {
                Locale::ZhHans => format!("正在批量升级 {} (1/{total})…", queue[0].name),
                Locale::En => format!("Batch upgrading {} (1/{total})…", queue[0].name),
            },
        ));
        self.set_toast(
            format_selective_start_toast(loc, total, skipped_notice.as_deref()),
            cx,
        );

        cx.spawn(async move |this, cx| {
            let mut succeeded: Vec<String> = Vec::new();
            let mut failed: Vec<(String, String)> = Vec::new();
            for (idx, item) in queue.into_iter().enumerate() {
                let (ukey, sel_key, pkg_label, app_id) = (
                    item.stable_key(),
                    update_selection_key(&item),
                    item.name.clone(),
                    item.app_id,
                );
                let res = run_single_selective_item(item, idx, total, this.clone(), cx).await;
                let _ = this.update(cx, |view, cx| {
                    record_selective_step(
                        view,
                        cx,
                        BatchStep {
                            ukey: &ukey,
                            sel_key: &sel_key,
                            label: &pkg_label,
                            app_id,
                            idx,
                            total,
                        },
                        res,
                        &mut succeeded,
                        &mut failed,
                    );
                });
            }
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.upgrading_all = false;
                view.batch_upgrade_progress = None;
                let ok_cnt = succeeded.len();
                if ok_cnt > 0 {
                    let title = match loc {
                        Locale::ZhHans => format!("定向批量升级 ({ok_cnt}/{total})"),
                        Locale::En => format!("Selective Batch Upgrade ({ok_cnt}/{total})"),
                    };
                    let detail = format_batch_history_detail(
                        loc,
                        &succeeded,
                        &failed,
                        skipped_notice.as_deref(),
                    );
                    view.push_history(HistoryKind::Update, title, detail, None);
                }
                view.set_toast(
                    format_batch_summary_toast(loc, ok_cnt, &failed, skipped_notice.as_deref()),
                    cx,
                );
                view.sync_tray_status(cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::{AppSource, Arch};

    fn test_app(id: usize, name: &str, bundle_id: &str, running: bool) -> AppEntry {
        AppEntry {
            id,
            name: name.into(),
            icon_text: "A".into(),
            icon_color: 0x3b82f6,
            icon_png_path: None,
            bundle_id: bundle_id.into(),
            version: "1.0.0".into(),
            build_version: None,
            new_version: Some("1.1.0".into()),
            sparkle_feed: None,
            source: AppSource::Homebrew,
            arch: Arch::Arm64,
            signed_by: "Dev".into(),
            path: format!("/Applications/{name}.app"),
            binary_size_bytes: 100,
            last_opened_days: 0,
            last_opened_label: "Today".into(),
            running,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    fn test_update(id: usize, app_id: Option<usize>, name: &str, pkg: &str) -> UpdateItem {
        UpdateItem {
            id,
            app_id,
            name: name.into(),
            package_name: Some(pkg.into()),
            icon_text: "U".into(),
            icon_color: 0x3b82f6,
            from_version: "1.0.0".into(),
            to_version: "1.1.0".into(),
            source: UpdateSource::Homebrew,
            is_cask: true,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            published_at: None,
            manual_download_only: false,
            notes: String::new(),
        }
    }

    #[test]
    fn batch_bar_filter_and_selection_state_roundtrip() {
        use crate::views::updates_page::brew_batch_candidate;
        with_state(|st| *st = BatchSelectState::default());
        let apps = vec![
            test_app(1, "Ghostty", "com.mitchellh.ghostty", true),
            test_app(2, "iTerm2", "com.googlecode.iterm2", false),
        ];
        let items = vec![
            test_update(1, Some(1), "Ghostty", "ghostty"),
            test_update(2, Some(2), "iTerm2", "iterm2"),
        ];

        with_state(|st| {
            st.select_mode = true;
            st.skip_running = true;
        });
        assert!(is_select_mode());
        assert!(is_skip_running());
        let (filtered, hidden) = filter_visible_items(&items, &apps);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "iTerm2");
        assert_eq!(hidden, 1);
        assert!(!brew_batch_candidate(&items[0], &apps, false));
        assert!(brew_batch_candidate(&items[1], &apps, false));
        assert!(!brew_batch_candidate(&items[1], &apps, true));
        with_state(|st| {
            st.select_mode = false;
            st.skip_running = false;
            st.selected_keys.insert(update_selection_key(&items[1]));
        });
        assert!(BATCH_SELECT_STATE.with(|s| {
            s.borrow()
                .selected_keys
                .contains(&update_selection_key(&items[1]))
        }));
        assert!(brew_batch_candidate(&items[0], &apps, false));
        with_state(|st| *st = BatchSelectState::default());
    }
}
