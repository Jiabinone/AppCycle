use std::collections::HashSet;
use std::path::Path;

use crate::models::ResidualFile;
use crate::residuals::reset::{
    ResetBackupResult, ResetCategory, backup_residuals_before_reset, classify_residual_category,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstallResidualPreset {
    CleanAll,
    KeepConfig,
    AppOnly,
}

impl UninstallResidualPreset {
    pub const fn all() -> [Self; 3] {
        [Self::CleanAll, Self::KeepConfig, Self::AppOnly]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UninstallResidualSummary {
    pub selected_count: usize,
    pub selected_bytes: u64,
    pub shared_skipped_count: usize,
    pub backupable_config_count: usize,
    pub backupable_config_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UninstallBackupOutcome {
    pub backup_dir: String,
    pub backed_up_count: usize,
    pub backed_up_bytes: u64,
    pub skipped_large_count: usize,
}

impl From<ResetBackupResult> for UninstallBackupOutcome {
    fn from(res: ResetBackupResult) -> Self {
        Self {
            backup_dir: res.backup_dir,
            backed_up_count: res.backed_up_count,
            backed_up_bytes: res.backed_up_bytes,
            skipped_large_count: res.skipped_large_count,
        }
    }
}

fn is_shared_residual(item: &ResidualFile, shared_paths: &HashSet<String>) -> bool {
    shared_paths.contains(&item.path)
}

fn is_backupable_config_category(cat: ResetCategory) -> bool {
    matches!(
        cat,
        ResetCategory::Preferences | ResetCategory::AppSupportAndData
    )
}

fn has_valid_path_syntax(path: &str) -> bool {
    !path.trim().is_empty()
        && !path.contains("..")
        && !path.chars().any(|c| matches!(c, '\0' | '\r' | '\n'))
}

fn should_select_for_keep_config(item: &ResidualFile) -> bool {
    match classify_residual_category(&item.category, &item.path, item.is_cache) {
        ResetCategory::CachesAndLogs => true,
        ResetCategory::Preferences | ResetCategory::AppSupportAndData => false,
        ResetCategory::ContainersAndState => {
            let cat_low = item.category.trim().to_ascii_lowercase();
            let path_low = item.path.trim().to_ascii_lowercase();
            item.is_cache
                || cat_low == "saved application state"
                || path_low.contains("/saved application state/")
        }
    }
}

/// 统计当前残留列表的可清理数量、释放体积、共享跳过数及可备份配置数量与体积。
pub fn summarize_uninstall_residuals(
    residuals: &[ResidualFile],
    shared_paths: &HashSet<String>,
) -> UninstallResidualSummary {
    let mut summary = UninstallResidualSummary::default();
    for item in residuals {
        if is_shared_residual(item, shared_paths) {
            summary.shared_skipped_count += 1;
            continue;
        }
        if !item.selected {
            continue;
        }
        summary.selected_count += 1;
        summary.selected_bytes = summary.selected_bytes.saturating_add(item.size_bytes);
        let cat = classify_residual_category(&item.category, &item.path, item.is_cache);
        if is_backupable_config_category(cat) {
            summary.backupable_config_count += 1;
            summary.backupable_config_bytes = summary
                .backupable_config_bytes
                .saturating_add(item.size_bytes);
        }
    }
    summary
}

/// 按卸载预设切换残留勾选状态，共享目录始终强制保持未勾选。
pub fn apply_uninstall_preset(
    residuals: &mut [ResidualFile],
    shared_paths: &HashSet<String>,
    preset: UninstallResidualPreset,
) {
    for item in residuals {
        if is_shared_residual(item, shared_paths) {
            item.selected = false;
            continue;
        }
        item.selected = match preset {
            UninstallResidualPreset::CleanAll => true,
            UninstallResidualPreset::KeepConfig => should_select_for_keep_config(item),
            UninstallResidualPreset::AppOnly => false,
        };
    }
}

/// 收集当前已勾选且非共享、属于 `Preferences` 或 `AppSupportAndData` 的可备份配置条目。
pub fn collect_backupable_config_paths(
    residuals: &[ResidualFile],
    shared_paths: &HashSet<String>,
) -> Vec<(ResetCategory, String, u64)> {
    residuals
        .iter()
        .filter(|item| {
            item.selected
                && !is_shared_residual(item, shared_paths)
                && has_valid_path_syntax(&item.path)
        })
        .filter_map(|item| {
            let cat = classify_residual_category(&item.category, &item.path, item.is_cache);
            is_backupable_config_category(cat).then(|| (cat, item.path.clone(), item.size_bytes))
        })
        .collect()
}

/// 卸载前备份用户配置至默认保险箱目录；无可备份配置时返回 `Ok(None)`。
pub fn backup_config_before_uninstall(
    app_name: &str,
    bundle_id: &str,
    residuals: &[ResidualFile],
    shared_paths: &HashSet<String>,
) -> Result<Option<UninstallBackupOutcome>, String> {
    backup_config_before_uninstall_in(app_name, bundle_id, residuals, shared_paths, None)
}

/// 支持自定义备份根目录的卸载前配置备份实现，复用重置保险箱的符号链接跳过、权限与上限校验。
pub fn backup_config_before_uninstall_in(
    app_name: &str,
    bundle_id: &str,
    residuals: &[ResidualFile],
    shared_paths: &HashSet<String>,
    backup_root_override: Option<&Path>,
) -> Result<Option<UninstallBackupOutcome>, String> {
    let targets: Vec<ResidualFile> = residuals
        .iter()
        .filter(|item| {
            item.selected
                && !is_shared_residual(item, shared_paths)
                && has_valid_path_syntax(&item.path)
                && is_backupable_config_category(classify_residual_category(
                    &item.category,
                    &item.path,
                    item.is_cache,
                ))
        })
        .cloned()
        .collect();
    if targets.is_empty() {
        return Ok(None);
    }
    let result =
        backup_residuals_before_reset(app_name, bundle_id, &targets, backup_root_override)?;
    Ok(Some(result.into()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::residuals::reset::ResetBackupManifest;

    fn mk(
        id: usize,
        cat: &str,
        path: &str,
        sz: u64,
        is_cache: bool,
        selected: bool,
    ) -> ResidualFile {
        ResidualFile {
            id,
            category: cat.to_string(),
            path: path.to_string(),
            size_bytes: sz,
            is_cache,
            selected,
            shared_with: Vec::new(),
        }
    }

    #[test]
    fn summarize_counts_non_shared_selected_and_backupable_configs() {
        let mut shared = mk(
            4,
            "Application Support",
            "~/Library/Application Support/SharedSuite",
            5_000,
            false,
            true,
        );
        shared.shared_with = vec!["Companion".into()];

        let residuals = vec![
            mk(
                1,
                "Caches",
                "~/Library/Caches/com.demo.app",
                1_200,
                true,
                true,
            ),
            mk(
                2,
                "Preferences",
                "~/Library/Preferences/com.demo.app.plist",
                300,
                false,
                true,
            ),
            mk(
                3,
                "Application Support",
                "~/Library/Application Support/Demo",
                2_000,
                false,
                false,
            ),
            shared,
        ];
        let shared_paths = HashSet::from(["~/Library/Application Support/SharedSuite".to_string()]);
        let summary = summarize_uninstall_residuals(&residuals, &shared_paths);

        assert_eq!(summary.selected_count, 2);
        assert_eq!(summary.selected_bytes, 1_500);
        assert_eq!(summary.shared_skipped_count, 1);
        assert_eq!(summary.backupable_config_count, 1);
        assert_eq!(summary.backupable_config_bytes, 300);
    }

    #[test]
    fn apply_presets_respects_categories_and_locks_shared_paths() {
        let mut residuals = vec![
            mk(
                1,
                "Caches",
                "~/Library/Caches/com.demo.app",
                1_000,
                true,
                false,
            ),
            mk(2, "Logs", "~/Library/Logs/Demo", 400, true, false),
            mk(
                3,
                "Saved Application State",
                "~/Library/Saved Application State/com.demo.app.savedState",
                250,
                true,
                false,
            ),
            mk(
                4,
                "Preferences",
                "~/Library/Preferences/com.demo.app.plist",
                200,
                false,
                true,
            ),
            mk(
                5,
                "Application Support",
                "~/Library/Application Support/Demo",
                800,
                false,
                true,
            ),
            mk(
                6,
                "Containers",
                "~/Library/Containers/com.demo.app",
                1_600,
                false,
                true,
            ),
            mk(
                7,
                "Application Support",
                "~/Library/Application Support/SharedSuite",
                9_000,
                false,
                true,
            ),
        ];
        let shared_paths = HashSet::from(["~/Library/Application Support/SharedSuite".to_string()]);

        apply_uninstall_preset(
            &mut residuals,
            &shared_paths,
            UninstallResidualPreset::CleanAll,
        );
        assert!(residuals[0].selected);
        assert!(residuals[1].selected);
        assert!(residuals[2].selected);
        assert!(residuals[3].selected);
        assert!(residuals[4].selected);
        assert!(residuals[5].selected);
        assert!(!residuals[6].selected);

        apply_uninstall_preset(
            &mut residuals,
            &shared_paths,
            UninstallResidualPreset::KeepConfig,
        );
        assert!(residuals[0].selected);
        assert!(residuals[1].selected);
        assert!(residuals[2].selected);
        assert!(!residuals[3].selected);
        assert!(!residuals[4].selected);
        assert!(!residuals[5].selected);
        assert!(!residuals[6].selected);

        apply_uninstall_preset(
            &mut residuals,
            &shared_paths,
            UninstallResidualPreset::AppOnly,
        );
        assert!(residuals.iter().all(|r| !r.selected));
    }

    #[test]
    fn collect_backupable_config_paths_filters_categories_selection_and_shared() {
        let residuals = vec![
            mk(
                1,
                "Caches",
                "~/Library/Caches/com.demo.app",
                1_000,
                true,
                true,
            ),
            mk(
                2,
                "Preferences",
                "~/Library/Preferences/com.demo.app.plist",
                300,
                false,
                true,
            ),
            mk(
                3,
                "Application Support",
                "~/Library/Application Support/Demo",
                2_400,
                false,
                true,
            ),
            mk(
                4,
                "Application Support",
                "~/Library/Application Support/Unselected",
                800,
                false,
                false,
            ),
            mk(
                5,
                "Application Support",
                "~/Library/Application Support/Shared",
                900,
                false,
                true,
            ),
            mk(
                6,
                "Preferences",
                "~/Library/Preferences/../evil.plist",
                100,
                false,
                true,
            ),
        ];
        let shared = HashSet::from(["~/Library/Application Support/Shared".to_string()]);
        let collected = collect_backupable_config_paths(&residuals, &shared);

        assert_eq!(
            collected,
            vec![
                (
                    ResetCategory::Preferences,
                    "~/Library/Preferences/com.demo.app.plist".to_string(),
                    300
                ),
                (
                    ResetCategory::AppSupportAndData,
                    "~/Library/Application Support/Demo".to_string(),
                    2_400
                ),
            ]
        );
    }

    #[test]
    fn backup_config_before_uninstall_returns_none_when_no_configs_and_persists_when_present() {
        let sandbox =
            crate::update_verify::create_secure_temp_dir("appcycle-uninstall-backup-test")
                .expect("create temp sandbox");
        let src = sandbox.join("src");
        let backup_root = sandbox.join("reset-backups");
        std::fs::create_dir_all(src.join("AppSupport")).expect("mkdir src");
        std::fs::create_dir_all(&backup_root).expect("mkdir backup_root");

        let plist = src.join("com.demo.app.plist");
        std::fs::write(&plist, b"demo-plist-content").expect("write plist");
        let cfg_file = src.join("AppSupport/config.json");
        std::fs::write(&cfg_file, b"{\"k\":1}").expect("write cfg");
        let cache_file = src.join("cache.bin");
        std::fs::write(&cache_file, b"cache-bytes").expect("write cache");
        let shared_file = src.join("shared.json");
        std::fs::write(&shared_file, b"shared-data").expect("write shared");

        let ps = |p: &Path| p.to_string_lossy().to_string();
        let shared = HashSet::from([ps(&shared_file)]);

        let cache_only = vec![mk(1, "Caches", &ps(&cache_file), 11, true, true)];
        let none_res = backup_config_before_uninstall_in(
            "Demo",
            "com.demo.app",
            &cache_only,
            &shared,
            Some(&backup_root),
        )
        .expect("no config backup ok");
        assert!(none_res.is_none());

        let mixed = vec![
            mk(1, "Caches", &ps(&cache_file), 11, true, true),
            mk(2, "Preferences", &ps(&plist), 18, false, true),
            mk(
                3,
                "Application Support",
                &ps(&src.join("AppSupport")),
                7,
                false,
                true,
            ),
            mk(4, "Application Support", &ps(&shared_file), 11, false, true),
        ];
        let outcome = backup_config_before_uninstall_in(
            "Demo",
            "com.demo.app",
            &mixed,
            &shared,
            Some(&backup_root),
        )
        .expect("backup succeeds")
        .expect("some outcome");
        assert_eq!(outcome.backed_up_count, 2);
        assert_eq!(outcome.backed_up_bytes, 25);

        let session = PathBuf::from(&outcome.backup_dir);
        let manifest_raw =
            std::fs::read_to_string(session.join("manifest.json")).expect("read manifest");
        let manifest: ResetBackupManifest =
            serde_json::from_str(&manifest_raw).expect("parse manifest");
        assert_eq!(manifest.items.len(), 2);
        assert_eq!(manifest.items[0].category, ResetCategory::Preferences);
        assert_eq!(manifest.items[1].category, ResetCategory::AppSupportAndData);
        assert_eq!(
            std::fs::read(session.join(&manifest.items[0].backup_rel_path)).expect("read plist"),
            b"demo-plist-content"
        );
        assert_eq!(
            std::fs::read(
                session
                    .join(&manifest.items[1].backup_rel_path)
                    .join("config.json")
            )
            .expect("read cfg"),
            b"{\"k\":1}"
        );

        let _ = std::fs::remove_dir_all(&sandbox);
    }
}
