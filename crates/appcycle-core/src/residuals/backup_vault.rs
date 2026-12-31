use std::cmp::Reverse;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::fs_utils::{dir_size_bounded, expand_home};
use crate::i18n::pick;
use crate::i18n_err::err_cn_colon;
use crate::process::quit_app;
use crate::residuals::reset::{
    ResetBackupManifest, ResetBackupManifestItem, ResetCategory, default_reset_backups_root,
};

const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_RESTORE_DEPTH: usize = 64;
const COPY_BUF_SIZE: usize = 64 * 1024;
static RESTORE_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(not(target_os = "macos"))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResetBackupSnapshot {
    pub id: String,
    pub backup_dir: String,
    pub app_name: String,
    pub bundle_id: String,
    pub created_at: String,
    pub created_ts: u64,
    pub total_bytes: u64,
    pub skipped_large_count: usize,
    pub categories: Vec<ResetCategory>,
    pub items: Vec<ResetBackupManifestItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ResetBackupVaultSummary {
    pub total_count: usize,
    pub total_bytes: u64,
    pub unique_apps: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResetRestoreReport {
    pub restored_count: usize,
    pub restored_bytes: u64,
    pub failed_count: usize,
    pub last_error: Option<String>,
    pub quit_attempted: bool,
}

pub fn reset_backups_root_dir() -> Option<PathBuf> {
    default_reset_backups_root()
}

fn read_manifest_nofollow_bounded(path: &Path) -> Option<ResetBackupManifest> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    let mut buf = Vec::new();
    file.take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut buf)
        .ok()?;
    (buf.len() as u64 <= MAX_MANIFEST_BYTES)
        .then(|| serde_json::from_slice(&buf).ok())
        .flatten()
}

fn dedup_categories_in_order(items: &[ResetBackupManifestItem]) -> Vec<ResetCategory> {
    let present: HashSet<ResetCategory> = items.iter().map(|i| i.category).collect();
    ResetCategory::all()
        .into_iter()
        .filter(|c| present.contains(c))
        .collect()
}

pub fn list_reset_backups() -> Vec<ResetBackupSnapshot> {
    reset_backups_root_dir()
        .map(|root| list_reset_backups_in(&root))
        .unwrap_or_default()
}

pub fn list_reset_backups_in(root: &Path) -> Vec<ResetBackupSnapshot> {
    if !std::fs::symlink_metadata(root).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir()) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&dir) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let Some(m) = read_manifest_nofollow_bounded(&dir.join("manifest.json")) else {
            continue;
        };
        let ts = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        out.push(ResetBackupSnapshot {
            id: entry.file_name().to_string_lossy().into(),
            backup_dir: dir.to_string_lossy().into(),
            app_name: m.app_name,
            bundle_id: m.bundle_id,
            created_at: m.created_at,
            created_ts: ts,
            total_bytes: m.total_bytes,
            skipped_large_count: m.skipped_large_count,
            categories: dedup_categories_in_order(&m.items),
            items: m.items,
        });
    }
    out.sort_by(|a, b| {
        Reverse(a.created_ts)
            .cmp(&Reverse(b.created_ts))
            .then_with(|| b.id.cmp(&a.id))
    });
    out
}

pub fn summarize_reset_backup_vault(snaps: &[ResetBackupSnapshot]) -> ResetBackupVaultSummary {
    let mut apps = HashSet::new();
    let mut total_bytes = 0u64;
    for s in snaps {
        total_bytes = total_bytes.saturating_add(s.total_bytes);
        let key = if !s.bundle_id.trim().is_empty() {
            s.bundle_id.trim().to_ascii_lowercase()
        } else {
            s.app_name.trim().to_ascii_lowercase()
        };
        if !key.is_empty() {
            apps.insert(key);
        }
    }
    ResetBackupVaultSummary {
        total_count: snaps.len(),
        total_bytes,
        unique_apps: apps.len(),
    }
}

pub fn restore_reset_backup(
    snap: &ResetBackupSnapshot,
    quit_running: bool,
) -> Result<ResetRestoreReport, String> {
    restore_reset_backup_with_validator(snap, quit_running, crate::cleanup::is_safe_residual_target)
}

fn has_bad_chars_or_parent(raw: &str) -> bool {
    raw.trim().is_empty()
        || raw.contains("..")
        || raw.chars().any(|c| matches!(c, '\0' | '\r' | '\n'))
        || Path::new(raw)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
}

fn io_err(zh: &'static str, en: &'static str) -> impl FnOnce(std::io::Error) -> String {
    move |e| err_cn_colon(zh, en, e)
}

fn validate_backup_source(canon_backup_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.trim().is_empty() || rel.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err(pick(
            "备份相对路径为空或非法",
            "Backup relative path is empty or invalid",
        )
        .into());
    }
    let mut cur = canon_backup_dir.to_path_buf();
    let mut segs = 0usize;
    for comp in Path::new(rel).components() {
        let Component::Normal(seg) = comp else {
            return Err(pick(
                "备份相对路径存在越界或绝对路径段",
                "Backup path has traversal or root segment",
            )
            .into());
        };
        segs += 1;
        cur.push(seg);
        let meta = std::fs::symlink_metadata(&cur).map_err(io_err(
            "无法访问备份源路径",
            "Unable to access backup source",
        ))?;
        if meta.file_type().is_symlink() {
            return Err(pick(
                "备份源路径包含符号链接，已拒绝还原",
                "Backup source contains symlink; denied",
            )
            .into());
        }
    }
    if segs == 0 {
        return Err(pick("备份相对路径无效", "Invalid backup relative path").into());
    }
    let canon = cur.canonicalize().map_err(io_err(
        "规范化备份源路径失败",
        "Failed to canonicalize source",
    ))?;
    if !canon.starts_with(canon_backup_dir) {
        return Err(pick(
            "备份源路径超出备份目录边界",
            "Backup source escapes backup root",
        )
        .into());
    }
    Ok(canon)
}

fn validate_restore_target<F>(original_path: &str, is_safe_target: &F) -> Result<PathBuf, String>
where
    F: Fn(&str) -> bool,
{
    if has_bad_chars_or_parent(original_path) {
        return Err(pick(
            "还原目标路径包含非法段",
            "Target path contains invalid segments",
        )
        .into());
    }
    let target = expand_home(original_path);
    if !target.is_absolute()
        || target.parent().is_none()
        || target
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(pick(
            "还原目标必须为合法绝对路径",
            "Restore target must be an absolute path",
        )
        .into());
    }
    if !is_safe_target(target.to_string_lossy().as_ref()) {
        return Err(pick(
            "目标还原路径不在安全白名单内",
            "Target path is outside safe boundary",
        )
        .into());
    }
    if std::fs::symlink_metadata(&target).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(pick(
            "目标位置为符号链接，已拒绝覆盖",
            "Target is a symlink; overwrite denied",
        )
        .into());
    }
    Ok(target)
}

fn unique_sibling_path(parent: &Path, prefix: &str) -> PathBuf {
    let pid = std::process::id();
    for _ in 0..32 {
        let seq = RESTORE_SEQ.fetch_add(1, Ordering::Relaxed);
        let p = parent.join(format!(".{prefix}.{pid}.{seq}"));
        if std::fs::symlink_metadata(&p).is_err() {
            return p;
        }
    }
    parent.join(format!(".{prefix}.{pid}.fallback"))
}

fn cleanup_non_symlink(path: &Path) {
    let Ok(m) = std::fs::symlink_metadata(path) else {
        return;
    };
    if !m.file_type().is_symlink() && m.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    } else {
        let _ = std::fs::remove_file(path);
    }
}

fn copy_regular_file_restore(src: &Path, dst: &Path) -> Result<u64, String> {
    let mut reader = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .open(src)
        .map_err(io_err("打开备份文件失败", "Failed to open backup file"))?;
    let meta = reader
        .metadata()
        .map_err(io_err("读取备份元数据失败", "Failed to stat backup file"))?;
    if !meta.is_file() {
        return Ok(0);
    }
    let mode = meta.permissions().mode() & 0o777;
    let mut writer = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .mode(0o600)
        .open(dst)
        .map_err(io_err(
            "创建还原暂存文件失败",
            "Failed to create staging file",
        ))?;
    let mut buf = [0u8; COPY_BUF_SIZE];
    let mut copied = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(io_err("读取备份数据失败", "Failed to read backup data"))?;
        if n == 0 {
            break;
        }
        writer
            .write_all(&buf[..n])
            .map_err(io_err("写入还原数据失败", "Failed to write restore data"))?;
        copied = copied.saturating_add(n as u64);
    }
    let _ = writer.sync_all();
    drop(writer);
    let _ = std::fs::set_permissions(dst, std::fs::Permissions::from_mode(mode));
    Ok(copied)
}

fn copy_restore_tree_no_symlinks(src: &Path, dst: &Path, depth: usize) -> Result<u64, String> {
    if depth > MAX_RESTORE_DEPTH {
        return Ok(0);
    }
    let meta = std::fs::symlink_metadata(src)
        .map_err(io_err("读取备份节点失败", "Failed to stat backup entry"))?;
    if meta.file_type().is_symlink() {
        return Ok(0);
    }
    if meta.is_file() {
        return copy_regular_file_restore(src, dst);
    }
    if !meta.is_dir() {
        return Ok(0);
    }
    let dir_mode = meta.permissions().mode() & 0o777;
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(dst)
        .map_err(io_err("创建还原目录失败", "Failed to create restore dir"))?;
    let entries =
        std::fs::read_dir(src).map_err(io_err("读取备份目录失败", "Failed to read backup dir"))?;
    let mut total = 0u64;
    for entry in entries.flatten() {
        let child = entry.path();
        if std::fs::symlink_metadata(&child).is_ok_and(|m| !m.file_type().is_symlink())
            && let Some(name) = child.file_name()
        {
            total = total.saturating_add(copy_restore_tree_no_symlinks(
                &child,
                &dst.join(name),
                depth + 1,
            )?);
        }
    }
    let _ = std::fs::set_permissions(dst, std::fs::Permissions::from_mode(dir_mode));
    Ok(total)
}

fn restore_single_item<F>(
    canon_backup_dir: &Path,
    item: &ResetBackupManifestItem,
    is_safe_target: &F,
) -> Result<u64, String>
where
    F: Fn(&str) -> bool,
{
    let src = validate_backup_source(canon_backup_dir, &item.backup_rel_path)?;
    let target = validate_restore_target(&item.original_path, is_safe_target)?;
    let parent = target
        .parent()
        .ok_or_else(|| pick("目标路径缺少父目录", "Target has no parent directory").to_string())?;
    std::fs::create_dir_all(parent)
        .map_err(io_err("创建目标父目录失败", "Failed to create parent dir"))?;
    let stage = unique_sibling_path(parent, "appcycle_rb_restore");
    let copied = copy_restore_tree_no_symlinks(&src, &stage, 0)
        .inspect_err(|_| cleanup_non_symlink(&stage))?;
    if let Ok(meta) = std::fs::symlink_metadata(&target) {
        if meta.file_type().is_symlink() {
            cleanup_non_symlink(&stage);
            return Err(pick(
                "目标位置被替换为符号链接，已中止",
                "Target became symlink; aborted",
            )
            .into());
        }
        let old_tmp = unique_sibling_path(parent, "appcycle_rb_old");
        std::fs::rename(&target, &old_tmp).map_err(|e| {
            cleanup_non_symlink(&stage);
            err_cn_colon("暂存旧配置失败", "Failed to stage existing config", e)
        })?;
        if let Err(e) = std::fs::rename(&stage, &target) {
            let _ = std::fs::rename(&old_tmp, &target);
            cleanup_non_symlink(&stage);
            return Err(err_cn_colon(
                "原子替换配置失败",
                "Failed to replace config",
                e,
            ));
        }
        cleanup_non_symlink(&old_tmp);
    } else if let Err(e) = std::fs::rename(&stage, &target) {
        cleanup_non_symlink(&stage);
        return Err(err_cn_colon(
            "落盘还原配置失败",
            "Failed to commit config",
            e,
        ));
    }
    Ok(copied)
}

pub fn restore_reset_backup_with_validator<F>(
    snap: &ResetBackupSnapshot,
    quit_running: bool,
    is_safe_target: F,
) -> Result<ResetRestoreReport, String>
where
    F: Fn(&str) -> bool,
{
    let canon_backup_dir = require_real_dir(
        Path::new(&snap.backup_dir),
        "无法访问备份目录",
        "Unable to access backup dir",
    )?;
    let mut report = ResetRestoreReport::default();
    if quit_running && !snap.bundle_id.trim().is_empty() {
        report.quit_attempted = true;
        let _ = quit_app(&snap.bundle_id, &snap.app_name);
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    for item in &snap.items {
        match restore_single_item(&canon_backup_dir, item, &is_safe_target) {
            Ok(bytes) => {
                report.restored_count += 1;
                report.restored_bytes = report.restored_bytes.saturating_add(bytes);
            }
            Err(err) => {
                report.failed_count += 1;
                report.last_error = Some(err);
            }
        }
    }
    Ok(report)
}

pub fn delete_reset_backup(snap: &ResetBackupSnapshot) -> Result<u64, String> {
    let root = reset_backups_root_dir().ok_or_else(|| {
        pick("无法定位重置备份根目录", "Unable to locate backup root").to_string()
    })?;
    delete_reset_backup_in(&root, &snap.id)
}

fn require_real_dir(path: &Path, zh: &'static str, en: &'static str) -> Result<PathBuf, String> {
    let meta = std::fs::symlink_metadata(path).map_err(io_err(zh, en))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick("目录无效或为符号链接", "Directory is invalid or a symlink").into());
    }
    path.canonicalize().map_err(io_err(zh, en))
}

pub fn delete_reset_backup_in(root: &Path, dir_name: &str) -> Result<u64, String> {
    let bad_name = dir_name.is_empty()
        || dir_name == "."
        || dir_name == ".."
        || dir_name.contains(['/', '\\', '\0', '\r', '\n'])
        || dir_name.contains("..");
    let mut comps = Path::new(dir_name).components();
    if bad_name || !matches!(comps.next(), Some(Component::Normal(_))) || comps.next().is_some() {
        return Err(pick(
            "备份目录名非法或非单段目录名",
            "Backup directory name is invalid",
        )
        .into());
    }
    let canon_root = require_real_dir(root, "无法访问备份根目录", "Unable to access backup root")?;
    let canon_target = require_real_dir(
        &root.join(dir_name),
        "无法访问目标备份目录",
        "Unable to access backup target",
    )?;
    if canon_target.parent() != Some(canon_root.as_path()) {
        return Err(pick(
            "目标备份不在备份根目录直接子目录下",
            "Target is not a direct child of root",
        )
        .into());
    }
    let freed = dir_size_bounded(&canon_target, 40_000);
    std::fs::remove_dir_all(&canon_target)
        .map_err(io_err("删除重置备份失败", "Failed to delete reset backup"))?;
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_item(
        category: ResetCategory,
        orig: &Path,
        rel: &str,
        bytes: u64,
    ) -> ResetBackupManifestItem {
        ResetBackupManifestItem {
            category,
            original_path: orig.to_string_lossy().into(),
            backup_rel_path: rel.into(),
            bytes,
        }
    }
    fn mk_snap(
        bdir: &Path,
        app: &str,
        bid: &str,
        items: Vec<ResetBackupManifestItem>,
    ) -> ResetBackupSnapshot {
        let total = items.iter().map(|i| i.bytes).sum();
        let cats = dedup_categories_in_order(&items);
        ResetBackupSnapshot {
            id: format!("{bid}-20261231-210000"),
            backup_dir: bdir.to_string_lossy().into(),
            app_name: app.into(),
            bundle_id: bid.into(),
            created_at: "2026-12-31 21:00".into(),
            created_ts: 1_700_000_000,
            total_bytes: total,
            skipped_large_count: 0,
            categories: cats,
            items,
        }
    }
    fn wr(p: &Path, d: &[u8]) {
        if let Some(par) = p.parent() {
            std::fs::create_dir_all(par).expect("mkdir");
        }
        std::fs::write(p, d).expect("write");
    }
    fn write_manifest(dir: &Path, app: &str, bid: &str, total: u64, cats: &[ResetCategory]) {
        let items = cats
            .iter()
            .enumerate()
            .map(|(i, &c)| ResetBackupManifestItem {
                category: c,
                original_path: format!("~/Library/Application Support/{bid}/item_{i}"),
                backup_rel_path: format!("items/{:03}_item", i + 1),
                bytes: total / (cats.len().max(1) as u64),
            })
            .collect();
        let m = ResetBackupManifest {
            app_name: app.into(),
            bundle_id: bid.into(),
            created_at: "2026-12-31 12:00".into(),
            total_bytes: total,
            skipped_large_count: 1,
            items,
        };
        wr(
            &dir.join("manifest.json"),
            serde_json::to_string(&m).expect("json").as_bytes(),
        );
    }

    #[test]
    fn list_reset_backups_in_sorts_dedups_categories_and_skips_corrupt_and_symlinks() {
        let sb = crate::update_verify::create_secure_temp_dir("appcycle-bv-list").expect("sandbox");
        let root = sb.join("reset-backups");
        std::fs::create_dir_all(&root).expect("mkdir");
        write_manifest(
            &root.join("com.demo.alpha-20261231-100000"),
            "Alpha",
            "com.demo.alpha",
            2048,
            &[
                ResetCategory::ContainersAndState,
                ResetCategory::Preferences,
                ResetCategory::ContainersAndState,
            ],
        );
        write_manifest(
            &root.join("com.demo.beta-20261231-200000"),
            "Beta",
            "COM.DEMO.BETA",
            4096,
            &[ResetCategory::AppSupportAndData],
        );

        wr(
            &root.join("com.demo.broken-20261231-150000/manifest.json"),
            b"{bad",
        );

        let outside = sb.join("outside");
        write_manifest(
            &outside,
            "Outside",
            "com.outside",
            100,
            &[ResetCategory::Preferences],
        );
        std::os::unix::fs::symlink(&outside, root.join("com.evil.symlink-20261231-235959"))
            .expect("sym");
        wr(
            &root.join("com.demo.huge-20261231-180000/manifest.json"),
            &vec![b' '; (4 * 1024 * 1024) + 128],
        );

        let snaps = list_reset_backups_in(&root);
        assert_eq!(
            (snaps.len(), snaps[0].id.as_str(), snaps[1].id.as_str()),
            (
                2,
                "com.demo.beta-20261231-200000",
                "com.demo.alpha-20261231-100000"
            )
        );
        assert_eq!(
            snaps[1].categories,
            vec![
                ResetCategory::Preferences,
                ResetCategory::ContainersAndState
            ]
        );
        assert_eq!(snaps[1].skipped_large_count, 1);
        assert_eq!(
            summarize_reset_backup_vault(&snaps),
            ResetBackupVaultSummary {
                total_count: 2,
                total_bytes: 6144,
                unique_apps: 2
            }
        );
        let _ = std::fs::remove_dir_all(&sb);
    }

    #[test]
    fn restore_reset_backup_restores_files_dirs_overwrites_old_and_blocks_traversal_and_unsafe_targets()
     {
        let sb = crate::update_verify::create_secure_temp_dir("appcycle-bv-restore").expect("sb");
        let (bdir, troot) = (sb.join("backup_session"), sb.join("target_home/Library"));
        let b_plist = bdir.join("items/001_plist");
        wr(&b_plist, b"restored-plist-bytes");
        std::fs::set_permissions(&b_plist, std::fs::Permissions::from_mode(0o640)).expect("chmod");
        let d_plist = troot.join("Preferences/com.demo.app.plist");
        wr(&d_plist, b"stale-plist");

        let b_supp = bdir.join("items/002_support");
        wr(&b_supp.join("nested/state.json"), b"{\"ok\":true}");
        let secret = sb.join("outside_secret.txt");
        wr(&secret, b"secret");
        std::os::unix::fs::symlink(&secret, b_supp.join("nested/escape_link")).expect("sym");
        let d_dir = troot.join("Application Support/DemoApp");
        wr(&d_dir.join("old_only.txt"), b"old");

        let (unsafe_dest, sym_dest) = (
            sb.join("outside_zone/evil.txt"),
            troot.join("Preferences/sym.plist"),
        );
        std::os::unix::fs::symlink(&secret, &sym_dest).expect("sym dest");

        let t_trav = troot.join("Preferences/t.plist");
        let snap = mk_snap(
            &bdir,
            "Demo",
            "com.demo.app",
            vec![
                mk_item(ResetCategory::Preferences, &d_plist, "items/001_plist", 20),
                mk_item(
                    ResetCategory::AppSupportAndData,
                    &d_dir,
                    "items/002_support",
                    11,
                ),
                mk_item(
                    ResetCategory::Preferences,
                    &t_trav,
                    "../outside_secret.txt",
                    6,
                ),
                mk_item(
                    ResetCategory::Preferences,
                    &unsafe_dest,
                    "items/001_plist",
                    20,
                ),
                mk_item(ResetCategory::Preferences, &sym_dest, "items/001_plist", 20),
            ],
        );
        let allowed = troot.to_string_lossy().to_string();
        let rep = restore_reset_backup_with_validator(&snap, false, |p| p.starts_with(&allowed))
            .expect("ok");
        assert_eq!(
            (
                rep.restored_count,
                rep.restored_bytes,
                rep.failed_count,
                rep.quit_attempted
            ),
            (2, 31, 3, false)
        );
        assert!(rep.last_error.is_some());
        assert_eq!(std::fs::read(&d_plist).expect("r"), b"restored-plist-bytes");
        assert_eq!(
            std::fs::symlink_metadata(&d_plist)
                .expect("m")
                .permissions()
                .mode()
                & 0o777,
            0o640
        );
        assert_eq!(
            std::fs::read(d_dir.join("nested/state.json")).expect("r"),
            b"{\"ok\":true}"
        );
        assert!(
            !d_dir.join("old_only.txt").exists()
                && std::fs::symlink_metadata(d_dir.join("nested/escape_link")).is_err()
                && !unsafe_dest.exists()
        );
        assert_eq!(std::fs::read(&secret).expect("s"), b"secret");
        let _ = std::fs::remove_dir_all(&sb);
    }

    #[test]
    fn delete_reset_backup_in_deletes_valid_dir_and_rejects_traversal_and_symlinks() {
        let sb = crate::update_verify::create_secure_temp_dir("appcycle-bv-delete").expect("sb");
        let root = sb.join("reset-backups");
        let valid = root.join("com.demo.app-20261231-100000");
        wr(&valid.join("items/data.bin"), &vec![b'a'; 1024]);
        wr(&valid.join("manifest.json"), b"{}");
        let outside = sb.join("keep_me");
        wr(&outside.join("important.txt"), b"keep");
        std::os::unix::fs::symlink(&outside, root.join("sym_backup")).expect("sym");
        for bad in ["", ".", "..", "../keep_me", "a/b", "sym_backup"] {
            assert!(
                delete_reset_backup_in(&root, bad).is_err(),
                "expected err for {bad}"
            );
        }
        assert!(outside.join("important.txt").exists());
        let freed = delete_reset_backup_in(&root, "com.demo.app-20261231-100000").expect("del");
        assert!(freed >= 1024 && !valid.exists());
        let _ = std::fs::remove_dir_all(&sb);
    }

    #[test]
    fn restore_reset_backup_production_validator_blocks_system_and_apple_paths() {
        let sb = crate::update_verify::create_secure_temp_dir("appcycle-bv-prod").expect("sb");
        let bdir = sb.join("backup_session");
        wr(&bdir.join("items/001_evil"), b"evil");
        let snap = mk_snap(
            &bdir,
            "Evil",
            "com.demo.evil",
            vec![
                mk_item(
                    ResetCategory::Preferences,
                    Path::new("/etc/hosts"),
                    "items/001_evil",
                    4,
                ),
                mk_item(
                    ResetCategory::Preferences,
                    Path::new("~/Library/Preferences/com.apple.Safari.plist"),
                    "items/001_evil",
                    4,
                ),
            ],
        );
        let rep = restore_reset_backup(&snap, false).expect("rep");
        assert_eq!((rep.restored_count, rep.failed_count), (0, 2));
        assert!(rep.last_error.is_some());
        let _ = std::fs::remove_dir_all(&sb);
    }
}
