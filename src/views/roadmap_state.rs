use std::collections::{HashMap, HashSet};
use std::mem;
use std::sync::{Arc, atomic::AtomicBool};

use appcycle_core::StartupItem;
use appcycle_core::apfs_snapshots::ApfsSnapshotsReport;
use appcycle_core::brew_manage::BrewInventory;
use appcycle_core::default_apps::DefaultAppSlot;
use appcycle_core::discover::queue::DiscoverQueueEntry;
use appcycle_core::doctor::{DoctorReport, DoctorSeverityFilter};
use appcycle_core::extensions::{ExtensionItem, ExtensionKind};
use appcycle_core::large_files::{LargeFileKind, LargeFilesReport};
use appcycle_core::migration::{BrewfileEntry, MigrationPreview};
use appcycle_core::project_purge::{PurgeArtifact, PurgeArtifactKind};
use appcycle_core::residuals::reset::ResetCategory;
use appcycle_core::rollback::{RollbackSnapshot, select_prunable_rollbacks};
use appcycle_core::security_audit::{SecurityAuditFilter, SecurityAuditReport};
use appcycle_core::security_profile::{AppSecurityProfile, BtmEntry};
use appcycle_core::slimmer::batch::{BatchSlimSummary, UniversalSlimReport};
use appcycle_core::space_lens::SpaceSnapshot;
use appcycle_core::storage_trend::StorageBaseline;

use crate::i18n::{current_locale, startup as i18n};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum CleanupSubTab {
    #[default]
    System,
    ProjectPurge,
    SpaceLens,
    LargeFiles,
    ApfsSnapshots,
    UniversalSlim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum HistorySubTab {
    #[default]
    Activity,
    StorageTrend,
    Rollbacks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum StartupSubTab {
    #[default]
    Launchd,
    Btm,
    BrewServices,
    Extensions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum DiscoverSubTab {
    #[default]
    Catalog,
    BrewHub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum SettingsSubTab {
    #[default]
    General,
    DefaultApps,
    SecurityAudit,
    SystemDoctor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum BrewHubFilter {
    #[default]
    Leaves,
    AutoDeps,
    Casks,
    Services,
    Taps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum BtmFilter {
    #[default]
    All,
    Allowed,
    Disabled,
    Zombies,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DiscoverQueueState {
    pub(crate) entries: Vec<DiscoverQueueEntry>,
    pub(crate) running: bool,
    pub(crate) cancel_flag: Option<Arc<AtomicBool>>,
    pub(crate) progress: Option<(usize, usize, String)>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MigrationUiState {
    pub(crate) open: bool,
    pub(super) import: super::migration_actions::MigrationImport,
    pub(crate) loading_preview: bool,
    pub(crate) preview: Option<MigrationPreview>,
    pub(crate) imported_path: Option<String>,
    pub(crate) imported_entries: Vec<BrewfileEntry>,
    pub(crate) selected_indices: HashSet<usize>,
    pub(crate) installing: bool,
    pub(crate) install_progress: Option<(usize, usize, String)>,
    pub(crate) cancel_flag: Option<Arc<AtomicBool>>,
}

use crate::search_input::clamp_char_boundary;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum InlineSearchKind {
    Extensions,
    Btm,
    BrewHub,
    Runtime,
}

/// 统一内联单行文本输入框状态（支持 macOS 原生中文 IME 与 UTF-8 安全光标编辑）。
#[derive(Clone, Debug, Default)]
pub(crate) struct TextInputField {
    pub(crate) query: String,
    pub(crate) cursor: usize,
    pub(crate) marked_range: Option<std::ops::Range<usize>>,
    pub(crate) focused: bool,
}

impl TextInputField {
    pub(crate) fn clear(&mut self) {
        self.query.clear();
        self.cursor = 0;
        self.marked_range = None;
    }

    pub(crate) fn focus_end(&mut self) {
        self.focused = true;
        self.cursor = self.query.len();
    }

    pub(crate) fn paste_clean(&mut self, text: &str) {
        let cleaned = text.replace(['\r', '\n'], " ");
        let cur = clamp_char_boundary(&self.query, self.cursor);
        self.query.insert_str(cur, &cleaned);
        self.cursor = cur + cleaned.len();
        self.marked_range = None;
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct BrewHubUiState {
    pub(crate) loading: bool,
    pub(crate) busy_msg: Option<String>,
    pub(crate) filter: BrewHubFilter,
    pub(crate) inventory: Option<BrewInventory>,
    pub(crate) brew_available: Option<bool>,
    pub(crate) search: TextInputField,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PurgeScanScope {
    pub(crate) roots: Vec<String>,
    pub(crate) days: u32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PurgeUiState {
    pub(crate) loading: bool,
    pub(crate) cleaning: bool,
    pub(crate) min_inactive_days: u32,
    pub(crate) kind_filter: Option<PurgeArtifactKind>,
    pub(crate) items: Vec<PurgeArtifact>,
    pub(crate) completed_scope: PurgeScanScope,
    pub(crate) scanned_once: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SpaceLensUiState {
    pub(crate) request_id: u64,
    pub(crate) loading: bool,
    pub(crate) current_root: String,
    pub(crate) snapshot: Option<SpaceSnapshot>,
    pub(crate) error: Option<String>,
}

impl SpaceLensUiState {
    /// 窗口立即切换到新目录，旧任务退出后再启动最后一次请求。
    pub(super) fn begin_scan(&mut self, root: String) -> Option<u64> {
        let start = !self.loading;
        self.request_id = self.request_id.wrapping_add(1);
        self.current_root = root;
        self.loading = true;
        self.snapshot = None;
        self.error = None;
        start.then_some(self.request_id)
    }

    pub(super) fn finish_scan(
        &mut self,
        id: u64,
        result: Result<SpaceSnapshot, String>,
    ) -> bool {
        self.loading = false;
        if id != self.request_id {
            return false;
        }
        match result {
            Ok(snap) => {
                self.current_root.clone_from(&snap.root_path);
                self.snapshot = Some(snap);
            }
            Err(err) => self.error = Some(err),
        }
        true
    }

    pub(super) fn current_snapshot(&self) -> Option<&SpaceSnapshot> {
        self.snapshot.as_ref().filter(|s| {
            !self.loading && self.error.is_none() && self.current_root == s.root_path
        })
    }

    pub(super) fn may_refresh_after_delete(&self, root: &str) -> bool {
        !root.is_empty() && self.current_root == root
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LargeFilesUiState {
    pub(crate) loading: bool,
    pub(crate) removing: bool,
    pub(crate) scanned_once: bool,
    pub(crate) min_mb: u64,
    pub(crate) custom_root: Option<String>,
    pub(crate) stale_only: bool,
    pub(crate) kind_filter: Option<LargeFileKind>,
    pub(crate) sort_by_age: bool,
    pub(crate) report: Option<LargeFilesReport>,
    pub(crate) identities: appcycle_core::large_files::LargeFileIdentities,
    pub(crate) selected_paths: HashSet<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ApfsSnapshotsUiState {
    pub(crate) loading: bool,
    pub(crate) busy: bool,
    pub(crate) scanned_once: bool,
    pub(crate) report: Option<ApfsSnapshotsReport>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct UniversalSlimUiState {
    pub(crate) scanned_once: bool,
    pub(crate) scanning: bool,
    pub(crate) running: bool,
    pub(crate) only_eligible: bool,
    pub(crate) confirm_armed: bool,
    pub(crate) report: Option<UniversalSlimReport>,
    pub(crate) selected_paths: HashSet<String>,
    pub(crate) cancel_flag: Option<Arc<AtomicBool>>,
    pub(crate) progress: Option<(usize, usize, String)>,
    pub(crate) last_summary: Option<BatchSlimSummary>,
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StorageTrendUiState {
    pub(crate) loading: bool,
    pub(crate) recording: bool,
    pub(crate) loaded_once: bool,
    pub(crate) baselines: Vec<StorageBaseline>,
    pub(crate) selected_baseline_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RollbackVaultUiState {
    pub(crate) loading: bool,
    pub(crate) busy: bool,
    pub(crate) loaded_once: bool,
    pub(crate) snapshots: Vec<RollbackSnapshot>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SecurityAuditUiState {
    pub(crate) loading: bool,
    pub(crate) scanned_once: bool,
    pub(crate) include_system: bool,
    pub(crate) filter: SecurityAuditFilter,
    pub(crate) selected_capability: Option<String>,
    pub(crate) report: Option<SecurityAuditReport>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DoctorUiState {
    pub(crate) loading: bool,
    pub(crate) scanned_once: bool,
    pub(crate) filter: DoctorSeverityFilter,
    pub(crate) report: Option<DoctorReport>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ResetModalUiState {
    pub(crate) app_id: Option<usize>,
    pub(crate) selected_categories: HashSet<ResetCategory>,
    pub(crate) backup_before_reset: bool,
    pub(crate) busy: bool,
}

/// 弹窗渲染只克隆共享引用。重新打开即使内容相同，也属于另一份确认请求。
#[derive(Clone, Debug)]
pub(crate) struct RollbackPruneSelection(Arc<[RollbackSnapshot]>);

impl RollbackPruneSelection {
    pub(super) fn new(
        snapshots: &[RollbackSnapshot],
        installed: &HashSet<String>,
    ) -> Option<Self> {
        let targets = select_prunable_rollbacks(snapshots, installed, 1);
        (!targets.is_empty()).then(|| Self(targets.into()))
    }

    pub(super) fn targets(&self) -> &[RollbackSnapshot] {
        &self.0
    }

    pub(super) fn is_current(&self, pending: Option<&PendingRoadmapConfirm>) -> bool {
        matches!(
            pending,
            Some(PendingRoadmapConfirm::PruneRollbacks(active)) if Arc::ptr_eq(&self.0, &active.0)
        )
    }

    pub(super) fn matches(
        &self,
        snapshots: &[RollbackSnapshot],
        installed: &HashSet<String>,
    ) -> bool {
        // 核心层按创建时间和快照 ID 确定顺序，逐项比较可识别等数量、等体积的替换。
        let current = select_prunable_rollbacks(snapshots, installed, 1);
        self.targets() == current.as_slice()
    }
}

/// 扫描编号只用于行控件。写操作和回写都要认原配置路径和原始 Label。
#[derive(Clone, Debug)]
pub(super) struct StartupTarget {
    pub(super) path: String,
    pub(super) label: String,
}

impl From<&StartupItem> for StartupTarget {
    fn from(item: &StartupItem) -> Self {
        Self {
            path: item.path.clone(),
            label: item.name.clone(),
        }
    }
}

impl StartupTarget {
    pub(super) fn matches(&self, item: &StartupItem) -> bool {
        !item.protected && item.path == self.path && item.name == self.label
    }

    pub(super) fn check_current(&self) -> Result<(), String> {
        if appcycle_core::startup::scan_startup_items()
            .iter()
            .any(|item| self.matches(item))
        {
            Ok(())
        } else {
            Err(i18n::startup_selection_changed(current_locale()).into())
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StartupSelection(HashMap<String, String>);

impl StartupSelection {
    pub(super) fn contains(&self, item: &StartupItem) -> bool {
        !item.protected && self.0.get(&item.path) == Some(&item.name)
    }

    pub(super) fn select(&mut self, item: &StartupItem) {
        if !item.protected {
            self.0.insert(item.path.clone(), item.name.clone());
        }
    }

    pub(super) fn toggle(&mut self, item: &StartupItem) {
        if self.contains(item) {
            self.0.remove(&item.path);
        } else {
            self.select(item);
        }
    }

    pub(super) fn remove(&mut self, target: &StartupTarget) {
        if self.0.get(&target.path) == Some(&target.label) {
            self.0.remove(&target.path);
        }
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn plan(&self, items: &[StartupItem], use_trash: bool) -> StartupRemovalPlan {
        let mut targets: Vec<_> = items
            .iter()
            .filter(|item| self.contains(item))
            .map(|item| (item.path.clone(), item.name.clone()))
            .collect();
        targets.sort_unstable();
        targets.dedup();
        StartupRemovalPlan {
            targets: targets.into(),
            use_trash,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct StartupRemovalPlan {
    pub(crate) targets: Arc<[(String, String)]>,
    pub(crate) use_trash: bool,
}

impl StartupRemovalPlan {
    pub(crate) fn system_count(&self) -> usize {
        self.targets
            .iter()
            .filter(|(path, _)| path.starts_with("/Library/"))
            .count()
    }

    pub(super) fn matches(
        &self,
        selected: &StartupSelection,
        items: &[StartupItem],
        use_trash: bool,
    ) -> bool {
        !self.targets.is_empty()
            && self.use_trash == use_trash
            && self.targets == selected.plan(items, use_trash).targets
    }

    pub(super) fn present_in(&self, items: &[StartupItem]) -> bool {
        let available: HashSet<_> = items
            .iter()
            .filter(|item| !item.protected)
            .map(|item| (&item.path, &item.name))
            .collect();
        self.targets
            .iter()
            .all(|(path, name)| available.contains(&(path, name)))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PurgeCleanPlan {
    pub(crate) targets: Vec<PurgeArtifact>,
    pub(crate) total_bytes: u64,
    pub(crate) use_trash: bool,
    pub(super) scope: PurgeScanScope,
}

impl PurgeCleanPlan {
    pub(super) fn capture(state: &PurgeUiState, use_trash: bool) -> Arc<Self> {
        let targets: Vec<_> = state.items.iter().filter(|i| i.selected).cloned().collect();
        let total_bytes = targets
            .iter()
            .fold(0u64, |sum, item| sum.saturating_add(item.size_bytes));
        Arc::new(Self {
            targets,
            total_bytes,
            use_trash,
            scope: state.completed_scope.clone(),
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) enum PendingRoadmapConfirm {
    PurgeClean {
        plan: Arc<PurgeCleanPlan>,
    },
    SpaceDelete {
        path: String,
        size_bytes: u64,
    },
    LargeFilesRemove(Arc<super::large_files_view::LargeRemovalPlan>),
    ApfsThin {
        gb: u64,
    },
    ApfsDelete {
        date_token: String,
        display_time: String,
    },
    ClearStorageBaselines(Arc<[StorageBaseline]>),
    PruneRollbacks(RollbackPruneSelection),
    RestoreRollbackVault(RollbackSnapshot),
    BrewUninstall {
        name: String,
        is_cask: bool,
    },
    ResetAllTcc {
        app_name: String,
        bundle_id: String,
    },
    StartupBatchRemove(StartupRemovalPlan),
    RemoveExtension {
        name: String,
        path: String,
        is_system: bool,
        is_orphan: bool,
    },
    RemoveBtmLaunchd {
        name: String,
        path: String,
        label: String,
        is_system: bool,
    },
    ResetBtmDatabase,
}

impl PendingRoadmapConfirm {
    pub(super) fn is_current(&self, pending: Option<&Self>) -> bool {
        match self {
            Self::PruneRollbacks(plan) => plan.is_current(pending),
            Self::StartupBatchRemove(plan) => matches!(
                pending,
                Some(Self::StartupBatchRemove(current))
                    if Arc::ptr_eq(&plan.targets, &current.targets)
            ),
            Self::PurgeClean { plan } => matches!(
                pending,
                Some(Self::PurgeClean { plan: active }) if Arc::ptr_eq(plan, active)
            ),
            Self::LargeFilesRemove(plan) => matches!(
                pending,
                Some(Self::LargeFilesRemove(current)) if Arc::ptr_eq(plan, current)
            ),
            Self::SpaceDelete { path, size_bytes } => matches!(
                pending,
                Some(Self::SpaceDelete { path: current, size_bytes: size })
                    if path == current && size_bytes == size
            ),
            Self::ClearStorageBaselines(rows) => matches!(
                pending,
                Some(Self::ClearStorageBaselines(active)) if Arc::ptr_eq(rows, active)
            ),
            _ => pending.is_some_and(|p| mem::discriminant(self) == mem::discriminant(p)),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RoadmapUiState {
    pub(crate) cleanup_tab: CleanupSubTab,
    pub(crate) history_tab: HistorySubTab,
    pub(crate) startup_tab: StartupSubTab,
    pub(crate) discover_tab: DiscoverSubTab,
    pub(crate) settings_tab: SettingsSubTab,
    pub(crate) console_open: bool,

    pub(crate) migration: MigrationUiState,
    pub(crate) discover_queue: DiscoverQueueState,
    pub(crate) brew_hub: BrewHubUiState,

    pub(crate) rollbacks: HashMap<String, Vec<RollbackSnapshot>>,
    pub(crate) rollback_busy: Option<String>,

    pub(crate) purge: PurgeUiState,
    pub(crate) space: SpaceLensUiState,
    pub(crate) large_files: LargeFilesUiState,
    pub(crate) apfs_snapshots: ApfsSnapshotsUiState,
    pub(crate) universal_slim: UniversalSlimUiState,
    pub(crate) storage_trend: StorageTrendUiState,
    pub(crate) rollback_vault: RollbackVaultUiState,
    pub(crate) security_audit: SecurityAuditUiState,
    pub(crate) doctor: DoctorUiState,

    pub(crate) security_profiles: HashMap<String, AppSecurityProfile>,
    pub(crate) security_loading: HashSet<String>,

    pub(crate) btm_entries: Vec<BtmEntry>,
    pub(crate) btm_loading: bool,
    pub(crate) btm_busy: bool,
    pub(crate) btm_scanned_once: bool,
    pub(crate) btm_filter: BtmFilter,
    pub(crate) btm_grouped: bool,
    pub(crate) btm_expanded_groups: HashSet<String>,
    pub(crate) btm_search: TextInputField,

    pub(crate) extensions: Vec<ExtensionItem>,
    pub(crate) extensions_loading: bool,
    pub(crate) extensions_busy: bool,
    pub(crate) extensions_filter: Option<ExtensionKind>,
    pub(crate) extensions_grouped: bool,
    pub(crate) extensions_expanded_groups: HashSet<String>,
    pub(crate) extensions_search: TextInputField,

    pub(crate) default_apps: Vec<DefaultAppSlot>,
    pub(crate) default_apps_loading: bool,
    pub(crate) startup_selection: StartupSelection,
    pub(crate) startup_delete_use_trash: bool,
    pub(crate) startup_batch_busy: bool,
    pub(crate) reset_modal: ResetModalUiState,
    pub(crate) pending_confirm: Option<PendingRoadmapConfirm>,
}

impl RoadmapUiState {
    pub(crate) fn new() -> Self {
        Self {
            purge: PurgeUiState {
                min_inactive_days: 14,
                ..Default::default()
            },
            large_files: LargeFilesUiState {
                min_mb: 100,
                ..Default::default()
            },
            btm_grouped: true,
            extensions_grouped: true,
            ..Default::default()
        }
    }

    pub(crate) fn on_language_change(&mut self, loc: appcycle_core::Locale) {
        self.security_audit.report = None;
        self.security_audit.scanned_once = false;
        self.security_audit.selected_capability = None;
        if let Some(lf) = &mut self.large_files.report {
            for item in &mut lf.items {
                item.age_label =
                    appcycle_core::i18n_refresh::relocalize_age_label(&item.age_label, loc);
            }
        }
        self.apfs_snapshots.report = None;
        self.apfs_snapshots.scanned_once = false;
        self.doctor.report = None;
        self.doctor.scanned_once = false;
    }
}

#[cfg(test)]
mod space_scan_tests {
    use super::*;

    fn snapshot(root: &str) -> SpaceSnapshot {
        SpaceSnapshot {
            root_path: root.into(),
            ..Default::default()
        }
    }

    #[test]
    fn directory_changes_hide_reports_and_discard_late_errors_and_successes() {
        let mut state = SpaceLensUiState::default();
        let first = state.begin_scan("~/Old".into()).expect("initial");
        assert!(state.finish_scan(first, Ok(snapshot("~/Old"))));
        assert!(state.current_snapshot().is_some());
        let a = state.begin_scan("~/A".into()).expect("a");
        assert!(state.current_snapshot().is_none());
        assert!(state.begin_scan("~/B".into()).is_none());
        assert!(state.begin_scan("~/A".into()).is_none());
        assert!(!state.finish_scan(a, Ok(snapshot("~/A"))));
        assert!(state.current_snapshot().is_none());
        let newer = state.begin_scan("~/A".into()).expect("again");
        assert!(state.begin_scan("~/C/".into()).is_none());
        assert!(!state.finish_scan(newer, Err("old error".into())));
        assert!(state.error.is_none());
        assert_eq!(state.current_root, "~/C/");
        let last = state.begin_scan("~/C/".into()).expect("last");
        assert!(state.finish_scan(last, Ok(snapshot("~/C"))));
        assert_eq!(state.current_root, "~/C");
        assert!(state.current_snapshot().is_some());
        assert!(!state.may_refresh_after_delete("~/A"));
        assert!(state.may_refresh_after_delete("~/C"));
        let refresh = state.begin_scan("~/C".into()).expect("refresh");
        assert!(state.snapshot.is_none());
        assert!(state.finish_scan(refresh, Err("denied".into())));
        assert!(state.current_snapshot().is_none());
        assert_eq!(state.error.as_deref(), Some("denied"));
        assert!(!state.loading);
    }
}

#[cfg(test)]
mod startup_selection_tests {
    use super::*;
    use appcycle_core::StartupScope;

    fn agent(id: usize, path: &str) -> StartupItem {
        StartupItem {
            id,
            name: "org.example.sync".into(),
            publisher: String::new(),
            path: path.into(),
            scope: if path.starts_with("/Library/") {
                StartupScope::SystemDaemon
            } else {
                StartupScope::UserAgent
            },
            enabled: true,
            protected: false,
            description: String::new(),
            program_path: None,
            missing_binary: false,
            running_pid: None,
        }
    }

    #[test]
    fn selection_tracks_path_and_raw_label_across_rescans() {
        let mut user = agent(1, "~/Library/LaunchAgents/sync.plist");
        let mut system = agent(2, "/Library/LaunchDaemons/sync.plist");
        let mut selected = StartupSelection::default();
        selected.select(&user);
        std::mem::swap(&mut user.id, &mut system.id);
        assert!(selected.contains(&user));
        assert!(!selected.contains(&system));
        let old = StartupTarget::from(&user);
        user.name = "org.example.replacement".into();
        assert!(!selected.contains(&user));
        selected.select(&user);
        selected.remove(&old);
        assert!(selected.contains(&user));
        selected.toggle(&user);
        assert!(!selected.contains(&user));
        user.protected = true;
        selected.select(&user);
        user.protected = false;
        assert!(!selected.contains(&user));
    }

    #[test]
    fn batch_dialog_uses_the_confirmed_destination_and_system_count() {
        use appcycle_core::Locale;

        let items = [
            agent(1, "~/Library/LaunchAgents/sync.plist"),
            agent(2, "/Library/LaunchDaemons/sync.plist"),
        ];
        let mut selected = StartupSelection::default();
        for item in &items {
            selected.select(item);
        }
        for (loc, trash, permanent) in [
            (Locale::ZhHans, "废纸篓", "永久"),
            (Locale::En, "Trash", "permanently"),
        ] {
            for mode in [true, false] {
                let dialog = PendingRoadmapConfirm::StartupBatchRemove(selected.plan(&items, mode));
                let (title, desc, _, danger) = i18n::confirm_modal_copy(loc, &dialog, !mode, false);
                assert!(danger && title.contains('2') && desc.contains('1'));
                assert!(desc.contains(permanent));
                assert_eq!(desc.contains(trash), mode);
            }
        }
    }

    #[test]
    fn startup_confirmation_rejects_changed_or_reopened_targets() {
        let user = agent(1, "~/Library/LaunchAgents/sync.plist");
        let system = agent(2, "/Library/LaunchDaemons/sync.plist");
        let mut selected = StartupSelection::default();
        selected.select(&user);
        selected.select(&system);
        let mut items = [user, system];
        let plan = selected.plan(&items, true);
        assert_eq!(plan.targets.len(), 2);
        assert_eq!(plan.system_count(), 1);
        let active = PendingRoadmapConfirm::StartupBatchRemove(plan.clone());
        assert!(active.clone().is_current(Some(&active)));
        assert!(!active.is_current(None));
        let other = PendingRoadmapConfirm::StartupBatchRemove(selected.plan(&items, true));
        assert!(!other.is_current(Some(&active)));
        items.reverse();
        items[0].id = 10;
        assert!(plan.matches(&selected, &items, true));
        assert!(!plan.matches(&selected, &items, false));
        assert!(!plan.present_in(&items[..1]));
        assert!(plan.present_in(&items));
        selected.toggle(&items[0]);
        assert!(!plan.matches(&selected, &items, true));
        selected.select(&items[0]);
        items[0].protected = true;
        assert!(!plan.matches(&selected, &items, true));
        assert!(!plan.present_in(&items));
        items[0].protected = false;
        items[0].name.push_str(".new");
        assert!(!plan.present_in(&items));
        assert!(!plan.matches(&selected, &items, true));
        selected.clear();
        assert!(selected.plan(&items, true).targets.is_empty());
    }
}
