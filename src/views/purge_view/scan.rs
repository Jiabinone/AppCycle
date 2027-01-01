use appcycle_core::project_purge::{PurgeArtifact, scan_project_artifacts};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::views::roadmap_state::{PendingRoadmapConfirm, PurgeScanScope, PurgeUiState};

use super::reconcile_purge_kind_filter;

impl PurgeScanScope {
    fn matches(&self, roots: &[String], days: u32) -> bool {
        self.days == days && self.roots.as_slice() == roots
    }
}

impl PurgeUiState {
    pub(super) fn ready_for(&self, roots: &[String]) -> bool {
        self.scanned_once
            && !self.loading
            && !self.cleaning
            && self.completed_scope.matches(roots, self.min_inactive_days)
    }

    fn begin_scan(&mut self, roots: Vec<String>) -> Option<PurgeScanScope> {
        if self.loading || self.cleaning {
            return None;
        }
        self.items.clear();
        self.scanned_once = false;
        self.loading = true;
        Some(PurgeScanScope {
            roots,
            days: self.min_inactive_days,
        })
    }

    fn publish_scan(
        &mut self,
        scope: PurgeScanScope,
        current_roots: &[String],
        items: Vec<PurgeArtifact>,
    ) -> bool {
        self.loading = false;
        if !scope.matches(current_roots, self.min_inactive_days) {
            return false;
        }
        reconcile_purge_kind_filter(&mut self.kind_filter, &items);
        self.completed_scope = scope;
        self.items = items;
        self.scanned_once = true;
        true
    }
}

impl AppCycleView {
    pub(crate) fn trigger_purge_scan(&mut self, cx: &mut Context<Self>) {
        let roots = self.effective_purge_roots();
        let Some(scope) = self.roadmap.purge.begin_scan(roots) else {
            cx.notify();
            return;
        };
        if matches!(
            self.roadmap.pending_confirm,
            Some(PendingRoadmapConfirm::PurgeClean { .. })
        ) {
            self.roadmap.pending_confirm = None;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (scope, items) = cx
                .background_executor()
                .spawn(async move {
                    let items = scan_project_artifacts(&scope.roots, scope.days);
                    (scope, items)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let roots = view.effective_purge_roots();
                if view.roadmap.purge.publish_scan(scope, &roots, items) {
                    cx.notify();
                } else {
                    // 扫描期间可以反复切换条件，只为最后生效的范围补扫一次。
                    view.trigger_purge_scan(cx);
                }
            });
        })
        .detach();
    }

    /// 导入设置或自动发现的目录变化也会使结果失效，操作前再次核对。
    pub(super) fn current_purge_roots(&mut self, cx: &mut Context<Self>) -> Option<Vec<String>> {
        let roots = self.effective_purge_roots();
        if self.roadmap.purge.ready_for(&roots) {
            Some(roots)
        } else {
            self.trigger_purge_scan(cx);
            None
        }
    }

    pub(super) fn refresh_changed_purge_scope(&self, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |view, cx| {
                if !view.roadmap.purge.ready_for(&view.effective_purge_roots()) {
                    view.trigger_purge_scan(cx);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::project_purge::PurgeArtifactKind;

    fn selected(path: &str) -> PurgeArtifact {
        PurgeArtifact {
            id: 1,
            project_name: "Demo".into(),
            project_dir: path.into(),
            artifact_path: format!("{path}/target"),
            kind: PurgeArtifactKind::RustTarget,
            size_bytes: 1024,
            inactive_days: 40,
            age_label: String::new(),
            selected: true,
        }
    }

    #[test]
    fn changing_days_drops_old_selection_and_coalesces_requests() {
        let mut state = PurgeUiState::default();
        let roots = vec!["~/Code".to_string()];
        let first = state.begin_scan(roots.clone()).expect("first scan");
        assert!(state.publish_scan(first, &roots, vec![selected("~/Code/a")]));
        assert!(state.ready_for(&roots));

        let old = state.begin_scan(roots.clone()).expect("refresh");
        assert!(state.items.is_empty());
        assert!(!state.ready_for(&roots));
        for days in [7, 14, 30] {
            state.min_inactive_days = days;
            assert!(state.begin_scan(roots.clone()).is_none());
        }
        assert!(!state.publish_scan(old, &roots, vec![selected("~/Code/a")]));
        assert!(!state.loading && !state.scanned_once && state.items.is_empty());
        let latest = state.begin_scan(roots.clone()).expect("latest");
        assert_eq!(latest.days, 30);
        state.kind_filter = Some(PurgeArtifactKind::SwiftBuild);
        assert!(state.publish_scan(latest, &roots, vec![selected("~/Code/b")]));
        assert_eq!(state.kind_filter, None);
        assert!(state.ready_for(&roots));
        assert_eq!(state.items[0].project_dir, "~/Code/b");
    }

    #[test]
    fn changing_roots_rejects_stale_results_even_if_count_is_unchanged() {
        let mut state = PurgeUiState::default();
        let old = vec!["~/Code".to_string()];
        let new = vec!["~/Projects".to_string()];
        let scan = state.begin_scan(old.clone()).expect("first");
        assert!(!state.publish_scan(scan, &new, vec![selected("~/Code/a")]));
        let scan = state.begin_scan(new.clone()).expect("second");
        assert!(!state.publish_scan(scan, &[], vec![selected("~/Projects/b")]));
        let empty = state.begin_scan(Vec::new()).expect("empty");
        assert!(state.publish_scan(empty, &[], Vec::new()));
        assert!(state.ready_for(&[]));
        assert!(!state.ready_for(&old));
        let scan = state.begin_scan(old.clone()).expect("restored");
        assert!(state.begin_scan(new.clone()).is_none());
        assert!(state.publish_scan(scan, &old, vec![selected("~/Code/a")]));
        assert!(state.ready_for(&old));
        assert!(!state.ready_for(&new));
        state.cleaning = true;
        assert!(!state.ready_for(&old));
        assert!(state.begin_scan(new).is_none());
    }
}
