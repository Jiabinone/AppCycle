use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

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
    pub(crate) marked_range: Option<Range<usize>>,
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

#[derive(Clone, Debug, Default)]
pub(crate) struct PurgeUiState {
    pub(crate) loading: bool,
    pub(crate) cleaning: bool,
    pub(crate) min_inactive_days: u32,
    pub(crate) kind_filter: Option<PurgeArtifactKind>,
    pub(crate) items: Vec<PurgeArtifact>,
    pub(crate) scanned_once: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SpaceLensUiState {
    pub(crate) loading: bool,
    pub(crate) current_root: String,
    pub(crate) snapshot: Option<SpaceSnapshot>,
    pub(crate) error: Option<String>,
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

#[derive(Clone, Debug)]
pub(crate) enum PendingRoadmapConfirm {
    PurgeClean {
        count: usize,
        total_bytes: u64,
    },
    SpaceDelete {
        path: String,
        size_bytes: u64,
    },
    LargeFilesRemove {
        count: usize,
        total_bytes: u64,
    },
    ApfsThin {
        gb: u64,
    },
    ApfsDelete {
        date_token: String,
        display_time: String,
    },
    ClearStorageBaselines {
        count: usize,
    },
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
    StartupBatchRemove {
        total: usize,
        sys_count: usize,
    },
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
    pub(crate) startup_selected_ids: HashSet<usize>,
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
