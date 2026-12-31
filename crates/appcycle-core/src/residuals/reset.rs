use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cleanup::is_safe_residual_target;
use crate::fs_utils::{
    compact_local_timestamp_now, expand_home, home_dir, now_timestamp_label,
    write_file_atomic_nofollow,
};
use crate::i18n::{Locale, pick, pick_for};
use crate::models::ResidualFile;
use crate::process::quit_app;
use crate::trash::remove_item;

pub const DEFAULT_BACKUP_MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
pub const DEFAULT_CACHE_ITEM_MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_BACKUP_COPY_DEPTH: usize = 64;
const COPY_BUF_SIZE: usize = 64 * 1024;

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(not(target_os = "macos"))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResetCategory {
    CachesAndLogs,
    Preferences,
    AppSupportAndData,
    ContainersAndState,
}

impl ResetCategory {
    pub const fn all() -> [ResetCategory; 4] {
        [
            Self::CachesAndLogs,
            Self::Preferences,
            Self::AppSupportAndData,
            Self::ContainersAndState,
        ]
    }

    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::CachesAndLogs => pick_for(loc, "缓存与日志", "Caches & Logs"),
            Self::Preferences => pick_for(loc, "偏好设置", "Preferences"),
            Self::AppSupportAndData => pick_for(loc, "应用支持与数据", "App Support & Data"),
            Self::ContainersAndState => pick_for(loc, "容器与窗口状态", "Containers & Saved State"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResetCategorySummary {
    pub category: ResetCategory,
    pub item_count: usize,
    pub total_bytes: u64,
    pub sample_paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResetBackupResult {
    pub backup_dir: String,
    pub backed_up_count: usize,
    pub backed_up_bytes: u64,
    pub skipped_large_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResetBackupManifestItem {
    pub category: ResetCategory,
    pub original_path: String,
    pub backup_rel_path: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResetBackupManifest {
    pub app_name: String,
    pub bundle_id: String,
    pub created_at: String,
    pub total_bytes: u64,
    pub skipped_large_count: usize,
    pub items: Vec<ResetBackupManifestItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResetExecutionOutcome {
    pub quit_attempted: bool,
    pub backup: Option<ResetBackupResult>,
    pub backup_error: Option<String>,
    pub removed_count: usize,
    pub freed_bytes: u64,
    pub removed_paths: Vec<String>,
    pub failed_count: usize,
    pub last_error: Option<String>,
}

fn err_ctx(zh: &'static str, en: &'static str, err: impl std::fmt::Display) -> String {
    format!("{}: {}", pick(zh, en), err)
}

/// 按 `ResidualFile.category`、路径片段与 `is_cache` 稳定归类至 4 个精确重置类别。
pub fn classify_residual_category(category: &str, path: &str, is_cache: bool) -> ResetCategory {
    let cat_low = category.trim().to_ascii_lowercase();
    let path_low = path.trim().to_ascii_lowercase();

    if matches!(
        cat_low.as_str(),
        "containers" | "group containers" | "saved application state" | "application scripts"
    ) || [
        "/containers/",
        "/group containers/",
        "/saved application state/",
        "/application scripts/",
    ]
    .iter()
    .any(|frag| path_low.contains(frag))
    {
        return ResetCategory::ContainersAndState;
    }
    if matches!(cat_low.as_str(), "crashreporter" | "diagnosticreports")
        || path_low.contains("/crashreporter/")
        || path_low.contains("/diagnosticreports/")
    {
        return ResetCategory::CachesAndLogs;
    }
    if cat_low.contains("preferences")
        || cat_low.contains("launchagent")
        || path_low.contains("/preferences/")
        || path_low.contains("/launchagents/")
    {
        return ResetCategory::Preferences;
    }
    if ["cache", "log", "httpstorages", "webkit", "cookies"]
        .iter()
        .any(|kw| cat_low.contains(kw))
        || [
            "/caches/",
            "/logs/",
            "/httpstorages/",
            "/webkit/",
            "/cookies/",
        ]
        .iter()
        .any(|frag| path_low.contains(frag))
    {
        return ResetCategory::CachesAndLogs;
    }
    if cat_low.contains("application support")
        || cat_low.contains("system support")
        || path_low.contains("/application support/")
    {
        return ResetCategory::AppSupportAndData;
    }
    if is_cache {
        ResetCategory::CachesAndLogs
    } else {
        ResetCategory::AppSupportAndData
    }
}

fn is_resettable_residual(item: &ResidualFile) -> bool {
    item.shared_with.is_empty() && is_safe_residual_target(&item.path)
}

/// 汇总应用所有可安全重置（非共享且通过安全边界校验）的残留文件分类。
pub fn summarize_reset_categories(residuals: &[ResidualFile]) -> Vec<ResetCategorySummary> {
    let mut grouped: HashMap<ResetCategory, (usize, u64, Vec<String>)> = HashMap::new();
    for item in residuals.iter().filter(|r| is_resettable_residual(r)) {
        let cat = classify_residual_category(&item.category, &item.path, item.is_cache);
        let entry = grouped.entry(cat).or_insert_with(|| (0, 0, Vec::new()));
        entry.0 += 1;
        entry.1 = entry.1.saturating_add(item.size_bytes);
        if entry.2.len() < 3 && !entry.2.iter().any(|p| p == &item.path) {
            entry.2.push(item.path.clone());
        }
    }
    ResetCategory::all()
        .into_iter()
        .filter_map(|category| {
            let (item_count, total_bytes, sample_paths) = grouped.remove(&category)?;
            (item_count > 0).then_some(ResetCategorySummary {
                category,
                item_count,
                total_bytes,
                sample_paths,
            })
        })
        .collect()
}

/// 按所选分类提取本次将被重置的安全目标清单（过滤共享与不安全路径）。
pub fn select_reset_targets(
    residuals: &[ResidualFile],
    selected: &[ResetCategory],
) -> Vec<ResidualFile> {
    residuals
        .iter()
        .filter(|item| {
            is_resettable_residual(item)
                && selected.contains(&classify_residual_category(
                    &item.category,
                    &item.path,
                    item.is_cache,
                ))
        })
        .cloned()
        .collect()
}

pub fn default_reset_backups_root() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/AppCycle/reset-backups"))
}

fn sanitize_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "app".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn create_private_dir(dir: &Path, recursive: bool) -> Result<(), String> {
    std::fs::DirBuilder::new()
        .recursive(recursive)
        .mode(0o700)
        .create(dir)
        .map_err(|e| err_ctx("创建备份目录失败", "Failed to create backup dir", e))?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| err_ctx("设置备份目录权限失败", "Failed to set backup dir mode", e))
}

fn ensure_private_root(dir: &Path) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(err_ctx(
                "备份根目录无效或为符号链接",
                "Backup root is invalid or a symlink",
                dir.display(),
            ));
        }
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        return Ok(());
    }
    create_private_dir(dir, true)
}

fn create_unique_session_dir(root: &Path, base_name: &str) -> Result<PathBuf, String> {
    for suffix in 0..=99u32 {
        let name = if suffix == 0 {
            base_name.to_string()
        } else {
            format!("{}-{}", base_name, suffix)
        };
        let candidate = root.join(name);
        match std::fs::DirBuilder::new().mode(0o700).create(&candidate) {
            Ok(()) => {
                std::fs::set_permissions(&candidate, std::fs::Permissions::from_mode(0o700))
                    .map_err(|e| {
                        err_ctx("设置备份目录权限失败", "Failed to set backup dir mode", e)
                    })?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(err_ctx(
                    "创建备份会话目录失败",
                    "Failed to create backup session dir",
                    e,
                ));
            }
        }
    }
    Err(pick(
        "同一秒内备份目录数量达到上限，请稍后再试",
        "Too many backup sessions in the same second; please retry shortly",
    )
    .to_string())
}

enum CopyOutcome {
    Copied(u64),
    BudgetExceeded,
}

fn copy_regular_file_nofollow(
    src: &Path,
    dst: &Path,
    remaining_budget: u64,
) -> Result<CopyOutcome, String> {
    let mut reader = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .open(src)
        .map_err(|e| err_ctx("读取源文件失败", "Failed to open source file", e))?;
    let meta = reader
        .metadata()
        .map_err(|e| err_ctx("读取源文件元数据失败", "Failed to stat source file", e))?;
    if !meta.is_file() {
        return Ok(CopyOutcome::Copied(0));
    }
    if meta.len() > remaining_budget {
        return Ok(CopyOutcome::BudgetExceeded);
    }
    let mut writer = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dst)
        .map_err(|e| err_ctx("创建备份文件失败", "Failed to create backup file", e))?;

    let mut buf = [0u8; COPY_BUF_SIZE];
    let mut copied = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| err_ctx("读取备份文件内容失败", "Failed reading backup source", e))?;
        if n == 0 {
            break;
        }
        let next = copied.saturating_add(n as u64);
        if next > remaining_budget {
            drop(writer);
            let _ = std::fs::remove_file(dst);
            return Ok(CopyOutcome::BudgetExceeded);
        }
        writer
            .write_all(&buf[..n])
            .map_err(|e| err_ctx("写入备份文件失败", "Failed writing backup file", e))?;
        copied = next;
    }
    let _ = std::fs::set_permissions(dst, std::fs::Permissions::from_mode(0o600));
    Ok(CopyOutcome::Copied(copied))
}

fn copy_path_no_symlinks(
    src: &Path,
    dst: &Path,
    remaining_budget: u64,
    depth: usize,
) -> Result<CopyOutcome, String> {
    if depth > MAX_BACKUP_COPY_DEPTH {
        return Ok(CopyOutcome::Copied(0));
    }
    let Ok(meta) = std::fs::symlink_metadata(src) else {
        return Ok(CopyOutcome::Copied(0));
    };
    if meta.file_type().is_symlink() {
        return Ok(CopyOutcome::Copied(0));
    }
    if meta.is_file() {
        return copy_regular_file_nofollow(src, dst, remaining_budget);
    }
    if !meta.is_dir() {
        return Ok(CopyOutcome::Copied(0));
    }

    create_private_dir(dst, false)?;
    let entries = std::fs::read_dir(src)
        .map_err(|e| err_ctx("读取源目录失败", "Failed to read source dir", e))?;
    let mut total_copied = 0u64;
    for entry in entries.flatten() {
        let child_src = entry.path();
        let Ok(cmeta) = std::fs::symlink_metadata(&child_src) else {
            continue;
        };
        if cmeta.file_type().is_symlink() {
            continue;
        }
        let Some(name) = child_src.file_name() else {
            continue;
        };
        match copy_path_no_symlinks(
            &child_src,
            &dst.join(name),
            remaining_budget.saturating_sub(total_copied),
            depth + 1,
        )? {
            CopyOutcome::BudgetExceeded => return Ok(CopyOutcome::BudgetExceeded),
            CopyOutcome::Copied(n) => total_copied = total_copied.saturating_add(n),
        }
    }
    Ok(CopyOutcome::Copied(total_copied))
}

fn cleanup_partial_dst(dst: &Path) {
    if let Ok(meta) = std::fs::symlink_metadata(dst) {
        if meta.is_dir() {
            let _ = std::fs::remove_dir_all(dst);
        } else {
            let _ = std::fs::remove_file(dst);
        }
    }
}

pub(crate) fn backup_residuals_before_reset_with_limit(
    app_name: &str,
    bundle_id: &str,
    targets: &[ResidualFile],
    backup_root_override: Option<&Path>,
    max_total_bytes: u64,
    max_cache_item_bytes: u64,
) -> Result<ResetBackupResult, String> {
    let root = match backup_root_override {
        Some(p) => p.to_path_buf(),
        None => default_reset_backups_root().ok_or_else(|| {
            pick(
                "无法定位重置备份根目录",
                "Unable to locate reset backup root directory",
            )
            .to_string()
        })?,
    };
    ensure_private_root(&root)?;

    let id_src = if !bundle_id.trim().is_empty() {
        bundle_id.trim()
    } else {
        app_name.trim()
    };
    let base_name = format!(
        "{}-{}",
        sanitize_segment(id_src),
        compact_local_timestamp_now()
    );
    let session_dir = create_unique_session_dir(&root, &base_name)?;
    let items_dir = session_dir.join("items");
    create_private_dir(&items_dir, false)?;

    let (mut count, mut bytes, mut skipped_large) = (0usize, 0u64, 0usize);
    let mut manifest_items = Vec::new();

    for (idx, target) in targets.iter().enumerate() {
        let src = expand_home(&target.path);
        let Ok(meta) = std::fs::symlink_metadata(&src) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let category = classify_residual_category(&target.category, &target.path, target.is_cache);
        let remaining = max_total_bytes.saturating_sub(bytes);
        if (category == ResetCategory::CachesAndLogs && target.size_bytes > max_cache_item_bytes)
            || target.size_bytes > remaining
        {
            skipped_large += 1;
            continue;
        }

        let leaf = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("residual");
        let slot_name = format!("{:03}_{}", idx + 1, sanitize_segment(leaf));
        let dst = items_dir.join(&slot_name);
        let copied_bytes = match copy_path_no_symlinks(&src, &dst, remaining, 0)? {
            CopyOutcome::BudgetExceeded => {
                cleanup_partial_dst(&dst);
                skipped_large += 1;
                continue;
            }
            CopyOutcome::Copied(n) => n,
        };
        count += 1;
        bytes = bytes.saturating_add(copied_bytes);
        manifest_items.push(ResetBackupManifestItem {
            category,
            original_path: target.path.clone(),
            backup_rel_path: format!("items/{}", slot_name),
            bytes: copied_bytes,
        });
    }

    let manifest = ResetBackupManifest {
        app_name: app_name.to_string(),
        bundle_id: bundle_id.to_string(),
        created_at: now_timestamp_label(),
        total_bytes: bytes,
        skipped_large_count: skipped_large,
        items: manifest_items,
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| {
        err_ctx(
            "序列化备份清单失败",
            "Failed to serialize backup manifest",
            e,
        )
    })?;
    write_file_atomic_nofollow(&session_dir.join("manifest.json"), json.as_bytes(), 0o600)?;

    Ok(ResetBackupResult {
        backup_dir: session_dir.to_string_lossy().to_string(),
        backed_up_count: count,
        backed_up_bytes: bytes,
        skipped_large_count: skipped_large,
    })
}

/// 在重置前备份即将删除的配置与数据目录：
/// 默认存放在 `~/Library/Application Support/AppCycle/reset-backups/<bundle_id>-<YYYYMMDD-HHMMSS>/`，
/// 目录 `0o700`、`manifest.json` `0o600`，跳过符号链接并执行 512 MiB 上限与超大缓存跳过保护。
pub fn backup_residuals_before_reset(
    app_name: &str,
    bundle_id: &str,
    targets: &[ResidualFile],
    backup_root_override: Option<&Path>,
) -> Result<ResetBackupResult, String> {
    backup_residuals_before_reset_with_limit(
        app_name,
        bundle_id,
        targets,
        backup_root_override,
        DEFAULT_BACKUP_MAX_TOTAL_BYTES,
        DEFAULT_CACHE_ITEM_MAX_BYTES,
    )
}

/// 执行精准分类重置（设计为在后台线程运行）：退出应用（若在运行）→ 可选重置前备份 → 安全移除已选非共享目标。
pub fn execute_selective_reset(
    app_name: &str,
    bundle_id: &str,
    running: bool,
    targets: &[ResidualFile],
    use_trash: bool,
    backup_before_reset: bool,
) -> ResetExecutionOutcome {
    let mut outcome = ResetExecutionOutcome::default();
    if running {
        outcome.quit_attempted = true;
        let _ = quit_app(bundle_id, app_name);
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    if backup_before_reset && !targets.is_empty() {
        match backup_residuals_before_reset(app_name, bundle_id, targets, None) {
            Ok(res) => outcome.backup = Some(res),
            Err(err) => {
                outcome.backup_error = Some(err);
                return outcome;
            }
        }
    }
    for target in targets.iter().filter(|t| is_resettable_residual(t)) {
        match remove_item(&target.path, use_trash) {
            Ok(()) => {
                outcome.removed_count += 1;
                outcome.freed_bytes = outcome.freed_bytes.saturating_add(target.size_bytes);
                outcome.removed_paths.push(target.path.clone());
            }
            Err(err) => {
                outcome.failed_count += 1;
                outcome.last_error = Some(err);
            }
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(id: usize, cat: &str, path: &str, sz: u64, cache: bool) -> ResidualFile {
        ResidualFile {
            id,
            category: cat.to_string(),
            path: path.to_string(),
            size_bytes: sz,
            is_cache: cache,
            selected: true,
            shared_with: Vec::new(),
        }
    }

    fn mode_of(p: &Path) -> u32 {
        std::fs::symlink_metadata(p)
            .expect("m")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn classifies_all_reset_categories_accurately() {
        use ResetCategory::*;
        let c =
            |cat, sub, cache| classify_residual_category(cat, &format!("~/Library/{sub}"), cache);
        assert_eq!(c("Caches", "Caches/com.demo.app", true), CachesAndLogs);
        assert_eq!(c("Logs", "Logs/Demo", true), CachesAndLogs);
        assert_eq!(
            c("HTTPStorages", "HTTPStorages/com.demo", true),
            CachesAndLogs
        );
        assert_eq!(c("WebKit", "WebKit/com.demo", true), CachesAndLogs);
        assert_eq!(
            c("Cookies", "Cookies/com.demo.binarycookies", true),
            CachesAndLogs
        );
        assert_eq!(
            c(
                "CrashReporter",
                "Application Support/CrashReporter/Demo.plist",
                true
            ),
            CachesAndLogs
        );
        assert_eq!(
            c("Preferences", "Preferences/com.demo.app.plist", false),
            Preferences
        );
        assert_eq!(
            c("LaunchAgents", "LaunchAgents/com.demo.agent.plist", false),
            Preferences
        );
        assert_eq!(
            c("Application Support", "Application Support/Demo", false),
            AppSupportAndData
        );
        assert_eq!(
            c("Containers", "Containers/com.demo.app", false),
            ContainersAndState
        );
        assert_eq!(
            c("Group Containers", "Group Containers/group.com.demo", false),
            ContainersAndState
        );
        assert_eq!(
            c(
                "Saved Application State",
                "Saved Application State/com.demo.app.savedState",
                true
            ),
            ContainersAndState
        );
    }

    #[test]
    fn summarize_and_select_exclude_shared_and_unsafe_targets() {
        let mut shared = mk(
            4,
            "Application Support",
            "~/Library/Application Support/SharedSuite",
            9_999,
            false,
        );
        shared.shared_with = vec!["CompanionApp".into()];
        let residuals = vec![
            mk(1, "Caches", "~/Library/Caches/com.demo.app", 1_000, true),
            mk(2, "Logs", "~/Library/Logs/com.demo.app", 500, true),
            mk(
                3,
                "Preferences",
                "~/Library/Preferences/com.demo.app.plist",
                200,
                false,
            ),
            shared,
            mk(
                5,
                "Preferences",
                "~/Library/Preferences/com.apple.Safari.plist",
                888,
                false,
            ),
            mk(
                6,
                "Application Support",
                "~/Library/Application Support/../evil",
                777,
                false,
            ),
            mk(
                7,
                "Saved Application State",
                "~/Library/Saved Application State/com.demo.app.savedState",
                300,
                true,
            ),
        ];
        let summaries = summarize_reset_categories(&residuals);
        assert_eq!(summaries.len(), 3);
        assert_eq!(summaries[0].category, ResetCategory::CachesAndLogs);
        assert_eq!(summaries[0].item_count, 2);
        assert_eq!(summaries[0].total_bytes, 1_500);
        assert_eq!(summaries[1].category, ResetCategory::Preferences);
        assert_eq!(summaries[1].total_bytes, 200);
        assert_eq!(summaries[2].category, ResetCategory::ContainersAndState);
        assert_eq!(summaries[2].total_bytes, 300);

        let selected = select_reset_targets(&residuals, &[ResetCategory::Preferences]);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].id, 3);
    }

    #[test]
    fn backup_copies_files_and_nested_dirs_skips_symlinks_and_enforces_perms_and_limits() {
        let sandbox = crate::update_verify::create_secure_temp_dir("appcycle-reset-backup-test")
            .expect("create temp sandbox");
        let src = sandbox.join("src");
        let b_root = sandbox.join("backups");
        std::fs::create_dir_all(src.join("AppSupport/nested")).expect("mkdir src");
        std::fs::create_dir_all(&b_root).expect("mkdir backup_root");

        let plist = src.join("com.demo.app.plist");
        std::fs::write(&plist, b"plist-data-123").expect("write plist");
        std::fs::write(
            src.join("AppSupport/nested/settings.json"),
            b"{\"theme\":\"dark\"}",
        )
        .expect("write nested");

        let outside = sandbox.join("outside_secret.txt");
        std::fs::write(&outside, b"do-not-follow").expect("write outside");
        std::os::unix::fs::symlink(&outside, src.join("AppSupport/nested/escape_link"))
            .expect("nested link");
        let direct_link = src.join("direct_symlink");
        std::os::unix::fs::symlink(&outside, &direct_link).expect("direct link");
        let huge = src.join("huge_cache.bin");
        std::fs::write(&huge, b"small-placeholder-on-disk").expect("write huge");

        let ps = |p: &Path| p.to_string_lossy().to_string();
        let targets = vec![
            mk(1, "Preferences", &ps(&plist), 14, false),
            mk(
                2,
                "Application Support",
                &ps(&src.join("AppSupport")),
                16,
                false,
            ),
            mk(3, "Application Support", &ps(&direct_link), 13, false),
            mk(4, "Caches", &ps(&huge), 128 * 1024 * 1024, true),
        ];

        let res =
            backup_residuals_before_reset("Demo App", "com.demo.app", &targets, Some(&b_root))
                .expect("backup succeeds");
        assert_eq!(res.backed_up_count, 2);
        assert_eq!(res.backed_up_bytes, 30);
        assert_eq!(res.skipped_large_count, 1);

        let session = PathBuf::from(&res.backup_dir);
        assert_eq!(mode_of(&session), 0o700);
        let m_path = session.join("manifest.json");
        assert_eq!(mode_of(&m_path), 0o600);

        let manifest: ResetBackupManifest =
            serde_json::from_str(&std::fs::read_to_string(&m_path).expect("read")).expect("parse");
        assert_eq!(manifest.app_name, "Demo App");
        assert_eq!(manifest.bundle_id, "com.demo.app");
        assert_eq!(manifest.items.len(), 2);
        assert_eq!(
            std::fs::read(session.join(&manifest.items[0].backup_rel_path)).expect("r"),
            b"plist-data-123"
        );
        let item2_dir = session.join(&manifest.items[1].backup_rel_path);
        assert_eq!(
            std::fs::read(item2_dir.join("nested/settings.json")).expect("r"),
            b"{\"theme\":\"dark\"}"
        );
        assert!(std::fs::symlink_metadata(item2_dir.join("nested/escape_link")).is_err());

        let res2 =
            backup_residuals_before_reset("Demo App", "com.demo.app", &targets[..1], Some(&b_root))
                .expect("second backup succeeds");
        assert_ne!(res.backup_dir, res2.backup_dir);

        let big_real = src.join("oversized_real.dat");
        std::fs::write(&big_real, vec![b'x'; 2048]).expect("write 2KB");
        let tight = mk(10, "Preferences", &ps(&big_real), 0, false);
        let res_tight = backup_residuals_before_reset_with_limit(
            "Demo App",
            "com.demo.app",
            &[tight],
            Some(&b_root),
            512,
            256,
        )
        .expect("tight backup");
        assert_eq!(res_tight.backed_up_count, 0);
        assert_eq!(res_tight.skipped_large_count, 1);

        let _ = std::fs::remove_dir_all(&sandbox);
    }
}
