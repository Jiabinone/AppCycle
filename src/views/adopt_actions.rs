use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appcycle_core::adopt::{
    AdoptCandidate, AdoptOutcome, adopt_app_to_homebrew_with_progress, find_adoptable_casks,
};
use appcycle_core::cache::save_snapshot_cache;
use appcycle_core::{AppEntry, AppSource, HistoryKind};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};

#[derive(Default)]
pub(crate) struct AdoptUiState {
    pub(crate) candidates: HashMap<usize, AdoptCandidate>,
    pub(crate) modal_app_id: Option<usize>,
    pub(crate) batch_modal_open: bool,
    pub(crate) batch_selected: HashSet<usize>,
    pub(crate) active: HashMap<usize, (f32, String)>,
    pub(crate) batch_progress: Option<(usize, usize, f32, String)>,
    pub(crate) batch_cancel_requested: bool,
}

impl AdoptUiState {
    /// 关闭批量接管弹窗并同步重置策略筛选器与取消标记。
    pub(crate) fn close_batch_modal(&mut self) {
        self.batch_modal_open = false;
        crate::views::adopt_modal::reset_adopt_strategy_filter();
    }

    /// 关闭当前打开的 Homebrew 接管弹窗（单应用或批量）；关闭批量弹窗时同步重置策略筛选器。
    pub(crate) fn dismiss_modal(&mut self) -> bool {
        if self.modal_app_id.take().is_some() {
            return true;
        }
        if self.batch_modal_open {
            self.close_batch_modal();
            return true;
        }
        false
    }
}

impl AppCycleView {
    /// 后台异步扫描当前可接管至 Homebrew Cask 的手动安装应用（复用本地 `brew_casks.json` 缓存）。
    pub(crate) fn refresh_adopt_candidates(&mut self, cx: &mut Context<Self>) {
        if self.apps.is_empty() {
            self.adopt.candidates.clear();
            return;
        }
        let mut slim_apps = self.apps.clone();
        for a in &mut slim_apps {
            a.residuals.clear();
            a.residuals.shrink_to_fit();
        }
        cx.spawn(async move |this, cx| {
            let map = cx
                .background_executor()
                .spawn(async move { find_adoptable_casks(&slim_apps) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.adopt.candidates = map;
                view.adopt
                    .batch_selected
                    .retain(|id| view.adopt.candidates.contains_key(id));
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_batch_adopt_modal(&mut self, cx: &mut Context<Self>) {
        if self.adopt.batch_progress.is_some() {
            return;
        }
        // 默认不勾选，避免误操作；用户可自由单选或点击顶部快选按钮
        self.adopt.batch_selected.clear();
        crate::views::adopt_modal::reset_adopt_strategy_filter();
        self.adopt.batch_modal_open = true;
        cx.notify();
    }

    pub(crate) fn select_adopt_lossless(&mut self, cx: &mut Context<Self>) {
        self.adopt.batch_selected = self
            .adopt
            .candidates
            .iter()
            .filter(|(id, c)| c.is_same_version && !self.adopt.active.contains_key(id))
            .map(|(id, _)| *id)
            .collect();
        cx.notify();
    }

    pub(crate) fn select_adopt_recommended(&mut self, cx: &mut Context<Self>) {
        let running_ids: HashSet<usize> = self
            .apps
            .iter()
            .filter(|a| a.running)
            .map(|a| a.id)
            .collect();
        self.adopt.batch_selected = self
            .adopt
            .candidates
            .iter()
            .filter(|(id, c)| {
                !c.is_downgrade && !running_ids.contains(id) && !self.adopt.active.contains_key(id)
            })
            .map(|(id, _)| *id)
            .collect();
        cx.notify();
    }

    pub(crate) fn clear_adopt_selection(&mut self, cx: &mut Context<Self>) {
        self.adopt.batch_selected.clear();
        cx.notify();
    }

    pub(crate) fn request_cancel_batch_adopt(&mut self, cx: &mut Context<Self>) {
        if self.adopt.batch_progress.is_some() && !self.adopt.batch_cancel_requested {
            self.adopt.batch_cancel_requested = true;
            self.set_toast(
                pick_for(
                    current_locale(),
                    "将在当前应用接管完成后安全停止剩余队列",
                    "Will stop remaining queue after the current app finishes",
                ),
                cx,
            );
        }
    }

    pub(crate) fn start_adopt_single(&mut self, app_id: usize, cx: &mut Context<Self>) {
        if self.adopt.active.contains_key(&app_id) {
            return;
        }
        let Some(cand) = self.adopt.candidates.get(&app_id).cloned() else {
            return;
        };
        let Some(app) = self.apps.iter().find(|a| a.id == app_id).cloned() else {
            return;
        };
        let loc = current_locale();
        let prep_msg = i18n::progress_prepare_adopt(loc, &cand.token);
        self.adopt.modal_app_id = None;
        self.adopt.active.insert(app_id, (0.05, prep_msg.clone()));
        self.set_toast(i18n::toast_adopting_single(loc, &app.name, &cand.token), cx);

        let shared = Arc::new(Mutex::new((0.05f32, prep_msg)));
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let s_poll = shared.clone();
        let d_poll = done.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if d_poll.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let snap = s_poll.lock().ok().map(|g| g.clone());
                let alive = this
                    .update(cx, |view, cx| {
                        if !view.adopt.active.contains_key(&app_id) {
                            return false;
                        }
                        if let Some(val) = snap {
                            view.adopt.active.insert(app_id, val);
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

        let s_writer = shared.clone();
        let app_path = app.path.clone();
        let bundle_id = app.bundle_id.clone();
        let app_name = app.name.clone();
        let running = app.running;
        let token = cand.token.clone();
        let try_adopt = cand.is_same_version;

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    adopt_app_to_homebrew_with_progress(
                        &app_path,
                        &bundle_id,
                        &app_name,
                        running,
                        &token,
                        try_adopt,
                        |ratio, msg| {
                            if let Ok(mut g) = s_writer.lock() {
                                *g = (ratio, msg.to_string());
                            }
                        },
                    )
                })
                .await;
            done.store(true, std::sync::atomic::Ordering::Relaxed);

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.adopt.active.remove(&app_id);
                match res {
                    Ok(outcome) => {
                        view.apply_adopt_success(app_id, &outcome, cx);
                        let mode = if outcome.used_adopt {
                            pick_for(loc, "无损接管 (--adopt)", "Lossless (--adopt)")
                        } else {
                            pick_for(loc, "覆盖接管 (--force)", "Overwrite (--force)")
                        };
                        view.push_history(
                            HistoryKind::Config,
                            i18n::history_adopt_single(loc, &app.name),
                            format!("Cask: {} · {}", cand.token, mode),
                            None,
                        );
                        view.set_toast(i18n::toast_adopt_success(loc, &app.name, &cand.token), cx);
                    }
                    Err(err) => {
                        view.set_toast(i18n::toast_adopt_failed(loc, &app.name, &err), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn start_batch_adopt(&mut self, cx: &mut Context<Self>) {
        if self.adopt.batch_progress.is_some() {
            return;
        }
        let mut queue: Vec<(AppEntry, AdoptCandidate)> = self
            .apps
            .iter()
            .filter(|a| {
                self.adopt.batch_selected.contains(&a.id) && !self.adopt.active.contains_key(&a.id)
            })
            .filter_map(|a| {
                self.adopt
                    .candidates
                    .get(&a.id)
                    .cloned()
                    .map(|c| (a.clone(), c))
            })
            .collect();
        // 非运行中应用优先，运行中应用（如代理/通讯软件）排到队尾避免断网影响后续下载
        queue.sort_by_key(|(a, _)| (u8::from(a.running), a.name.to_lowercase()));
        self.adopt.close_batch_modal();
        self.adopt.batch_cancel_requested = false;

        let loc = current_locale();
        if queue.is_empty() {
            self.set_toast(
                pick_for(
                    loc,
                    "请至少勾选 1 款要接管的应用",
                    "Please select at least 1 app to adopt",
                ),
                cx,
            );
            return;
        }

        let total = queue.len();
        let queued_ids: Vec<usize> = queue.iter().map(|(a, _)| a.id).collect();
        for (idx, (app, cand)) in queue.iter().enumerate() {
            let msg = if idx == 0 {
                i18n::progress_prepare_adopt(loc, &cand.token)
            } else {
                i18n::progress_queued(loc, idx + 1, total)
            };
            self.adopt
                .active
                .insert(app.id, (if idx == 0 { 0.05 } else { 0.0 }, msg));
        }
        let first_name = queue[0].0.name.clone();
        self.adopt.batch_progress = Some((
            1,
            total,
            0.02,
            i18n::progress_batch_adopting(loc, &first_name, 1, total, None),
        ));
        self.set_toast(i18n::toast_batch_adopt_start(loc, total), cx);

        cx.spawn(async move |this, cx| {
            let mut ok_names: Vec<String> = Vec::new();
            let mut fail_list: Vec<(String, String)> = Vec::new();
            let mut cancelled_cnt = 0usize;

            for (idx, (app, cand)) in queue.into_iter().enumerate() {
                let should_stop = this
                    .update(cx, |view, _| view.adopt.batch_cancel_requested)
                    .unwrap_or(false);
                if should_stop {
                    cancelled_cnt = total.saturating_sub(idx);
                    break;
                }
                let app_id = app.id;
                let shared = Arc::new(Mutex::new((
                    0.05f32,
                    i18n::progress_prepare_adopt(current_locale(), &cand.token),
                )));
                let done = Arc::new(std::sync::atomic::AtomicBool::new(false));

                let s_poll = shared.clone();
                let d_poll = done.clone();
                let nm_poll = app.name.clone();
                let this_poll = this.clone();
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(120))
                            .await;
                        if d_poll.load(std::sync::atomic::Ordering::Relaxed) {
                            break;
                        }
                        let snap = s_poll.lock().ok().map(|g| g.clone());
                        let alive = this_poll
                            .update(cx, |view, cx| {
                                if view.adopt.batch_progress.is_none() {
                                    return false;
                                }
                                if let Some((r, m)) = snap {
                                    let overall = ((idx as f32 + r.clamp(0.0, 0.99))
                                        / total as f32)
                                        .clamp(0.02, 0.99);
                                    view.adopt.active.insert(app_id, (r, m.clone()));
                                    view.adopt.batch_progress = Some((
                                        idx + 1,
                                        total,
                                        overall,
                                        i18n::progress_batch_adopting(
                                            current_locale(),
                                            &nm_poll,
                                            idx + 1,
                                            total,
                                            Some(&m),
                                        ),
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

                let s_writer = shared.clone();
                let app_path = app.path.clone();
                let bid = app.bundle_id.clone();
                let nm_task = app.name.clone();
                let running = app.running;
                let tok = cand.token.clone();
                let try_adopt = cand.is_same_version;

                let res = cx
                    .background_executor()
                    .spawn(async move {
                        adopt_app_to_homebrew_with_progress(
                            &app_path,
                            &bid,
                            &nm_task,
                            running,
                            &tok,
                            try_adopt,
                            |ratio, msg| {
                                if let Ok(mut g) = s_writer.lock() {
                                    *g = (ratio, msg.to_string());
                                }
                            },
                        )
                    })
                    .await;
                done.store(true, std::sync::atomic::Ordering::Relaxed);

                let _ = this.update(cx, |view, cx| {
                    view.adopt.active.remove(&app_id);
                    match res {
                        Ok(outcome) => {
                            ok_names.push(app.name.clone());
                            view.apply_adopt_success(app_id, &outcome, cx);
                        }
                        Err(err) => {
                            fail_list.push((app.name.clone(), err));
                        }
                    }
                    cx.notify();
                });
            }

            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                for id in queued_ids {
                    view.adopt.active.remove(&id);
                }
                view.adopt.batch_progress = None;
                view.adopt.batch_cancel_requested = false;
                view.adopt.batch_selected.clear();
                let ok_cnt = ok_names.len();
                let fail_cnt = fail_list.len();
                if ok_cnt > 0 {
                    let fnames: Vec<&str> = fail_list.iter().map(|(n, _)| n.as_str()).collect();
                    let detail =
                        i18n::history_batch_adopt_detail(loc, &ok_names, &fnames, cancelled_cnt);
                    view.push_history(
                        HistoryKind::Config,
                        i18n::history_batch_adopt_title(loc, ok_cnt, total),
                        detail,
                        None,
                    );
                }
                let first_fail = fail_list.first().map(|(n, e)| (n.as_str(), e.as_str()));
                let toast = i18n::toast_batch_adopt_result(
                    loc,
                    ok_cnt,
                    fail_cnt,
                    cancelled_cnt,
                    first_fail,
                );
                view.set_toast(toast, cx);
                view.sync_tray_status(cx);
            });
        })
        .detach();
    }

    fn apply_adopt_success(
        &mut self,
        app_id: usize,
        outcome: &AdoptOutcome,
        cx: &mut Context<Self>,
    ) {
        self.adopt.candidates.remove(&app_id);
        self.adopt.batch_selected.remove(&app_id);
        if let Some(a) = self.apps.iter_mut().find(|a| a.id == app_id) {
            a.source = AppSource::Homebrew;
            a.running = false;
            if let Some(ref ver) = outcome.new_version {
                a.version = ver.clone();
            }
            a.new_version = None;
        }
        self.updates.retain(|u| u.app_id != Some(app_id));
        save_snapshot_cache(&appcycle_core::SystemSnapshot {
            apps: self.apps.clone(),
            updates: self.updates.clone(),
            cleanup_items: self.cleanup_items.clone(),
            startup_items: self.startup_items.clone(),
            fda_granted: self.fda_granted,
        });
        self.sync_tray_status(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::adopt_modal::{
        current_adopt_strategy_filter_for_test, lock_adopt_strategy_filter_for_test,
        set_adopt_strategy_filter_for_test,
    };
    use appcycle_core::adopt::plan::AdoptStrategyFilter;

    #[test]
    fn dismiss_modal_handles_single_batch_and_resets_strategy_filter() {
        let _guard = lock_adopt_strategy_filter_for_test();
        let mut state = AdoptUiState::default();
        assert!(!state.dismiss_modal());

        // 单应用弹窗关闭不应影响策略筛选器
        set_adopt_strategy_filter_for_test(AdoptStrategyFilter::Upgrade);
        state.modal_app_id = Some(7);
        assert!(state.dismiss_modal());
        assert_eq!(state.modal_app_id, None);
        assert_eq!(
            current_adopt_strategy_filter_for_test(),
            AdoptStrategyFilter::Upgrade
        );

        // 批量弹窗关闭应同步重置策略筛选器
        state.batch_modal_open = true;
        set_adopt_strategy_filter_for_test(AdoptStrategyFilter::Downgrade);
        assert!(state.dismiss_modal());
        assert!(!state.batch_modal_open);
        assert_eq!(
            current_adopt_strategy_filter_for_test(),
            AdoptStrategyFilter::All
        );

        // close_batch_modal（start_batch_adopt 使用）也同步重置策略筛选器
        state.batch_modal_open = true;
        set_adopt_strategy_filter_for_test(AdoptStrategyFilter::Lossless);
        state.close_batch_modal();
        assert!(!state.batch_modal_open);
        assert_eq!(
            current_adopt_strategy_filter_for_test(),
            AdoptStrategyFilter::All
        );
    }
}
