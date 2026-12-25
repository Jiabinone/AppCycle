use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use appcycle_core::brew_manage::BrewInventory;
use appcycle_core::default_apps::DefaultAppSlot;
use appcycle_core::extensions::{ExtensionItem, ExtensionKind};
use appcycle_core::migration::{BrewfileEntry, MigrationPreview};
use appcycle_core::project_purge::PurgeArtifact;
use appcycle_core::rollback::RollbackSnapshot;
use appcycle_core::security_profile::{AppSecurityProfile, BtmEntry};
use appcycle_core::space_lens::SpaceSnapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum CleanupSubTab {
    #[default]
    System,
    ProjectPurge,
    SpaceLens,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub(crate) fn move_left(&mut self) -> bool {
        let cur = clamp_char_boundary(&self.query, self.cursor);
        if cur == 0 {
            return false;
        }
        let prev = self.query[..cur]
            .chars()
            .last()
            .map(|c| c.len_utf8())
            .unwrap_or(0);
        self.cursor = cur.saturating_sub(prev);
        true
    }

    pub(crate) fn move_right(&mut self) -> bool {
        let cur = clamp_char_boundary(&self.query, self.cursor);
        if cur >= self.query.len() {
            return false;
        }
        let next = self.query[cur..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(0);
        self.cursor = cur + next;
        true
    }

    pub(crate) fn backspace(&mut self) -> bool {
        let cur = clamp_char_boundary(&self.query, self.cursor);
        if cur == 0 {
            return false;
        }
        let prev = self.query[..cur]
            .chars()
            .last()
            .map(|c| c.len_utf8())
            .unwrap_or(0);
        let start = cur.saturating_sub(prev);
        self.query.replace_range(start..cur, "");
        self.cursor = start;
        true
    }

    pub(crate) fn delete_forward(&mut self) -> bool {
        let cur = clamp_char_boundary(&self.query, self.cursor);
        if cur >= self.query.len() {
            return false;
        }
        let next = self.query[cur..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(0);
        self.query.replace_range(cur..cur + next, "");
        self.cursor = cur;
        true
    }

    pub(crate) fn move_home(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = 0;
        true
    }

    pub(crate) fn move_end(&mut self) -> bool {
        let len = self.query.len();
        if self.cursor == len {
            return false;
        }
        self.cursor = len;
        true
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
    BrewUninstall {
        name: String,
        is_cask: bool,
    },
    BrewUntap {
        tap: String,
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
    pub(crate) startup_tab: StartupSubTab,
    pub(crate) discover_tab: DiscoverSubTab,
    pub(crate) settings_tab: SettingsSubTab,
    pub(crate) console_open: bool,

    pub(crate) migration: MigrationUiState,
    pub(crate) brew_hub: BrewHubUiState,

    pub(crate) rollbacks: HashMap<String, Vec<RollbackSnapshot>>,
    pub(crate) rollback_busy: Option<String>,

    pub(crate) purge: PurgeUiState,
    pub(crate) space: SpaceLensUiState,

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
    pub(crate) pending_confirm: Option<PendingRoadmapConfirm>,
}

impl RoadmapUiState {
    pub(crate) fn new() -> Self {
        Self {
            purge: PurgeUiState {
                min_inactive_days: 14,
                ..Default::default()
            },
            btm_grouped: true,
            extensions_grouped: true,
            ..Default::default()
        }
    }
}
