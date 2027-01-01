use crate::app_replace::{PreviousApp, install_staged};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::console_log::append_console_log;
use crate::fs_utils::{
    dir_size_bounded, home_dir, now_timestamp_label, write_file_atomic_nofollow,
};

mod binding;
#[path = "rollback/vault.rs"]
mod vault;
pub use vault::{
    RollbackPruneReport, RollbackVaultSummary, format_rollbacks_markdown, is_orphan_rollback,
    prune_rollback_snapshots, query_rollbacks, select_prunable_rollbacks, summarize_rollback_vault,
};

const MAX_SNAPSHOTS_PER_APP: usize = 3;
const MAX_META_JSON_BYTES: u64 = 256 * 1024;
static SNAP_SEQ: AtomicU64 = AtomicU64::new(1);

fn read_text_nofollow_bounded(path: &Path, max_bytes: u64) -> Option<String> {
    use rustix::fs::{Mode, OFlags, open};

    if !std::fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW;
    let file = std::fs::File::from(open(path, flags, Mode::empty()).ok()?);
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > max_bytes {
        return None;
    }
    let mut buf = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 > max_bytes {
        return None;
    }
    String::from_utf8(buf).ok()
}

fn read_bundle_id_from_app(app_path: &Path) -> Option<String> {
    let dict = crate::plist_safe::read_plist_dict_safe(&app_path.join("Contents/Info.plist"))?;
    let bid = dict.get("CFBundleIdentifier")?.as_string()?.trim();
    if bid.is_empty() {
        None
    } else {
        Some(bid.to_string())
    }
}

fn has_app_ancestor(parent: &Path) -> bool {
    parent.components().any(|c| {
        Path::new(c.as_os_str())
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackSnapshot {
    pub id: String,
    pub app_name: String,
    pub bundle_id: String,
    pub version: String,
    pub original_path: String,
    pub snapshot_app_path: String,
    pub created_ts: u64,
    pub created_label: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub cdhash: Option<String>,
}

/// 从 `codesign -dvvv` 输出中提取真实签名证书 `Authority`（显式排除 `Signature=adhoc`）与 `CDHash`。
fn parse_authority_and_cdhash(output: &str) -> (Option<String>, Option<String>) {
    let mut authority: Option<String> = None;
    let mut cdhash: Option<String> = None;
    for line in output.lines() {
        let trimmed = line.trim();
        if authority.is_none()
            && let Some(rest) = trimmed.strip_prefix("Authority=")
        {
            let val = rest.trim();
            if !val.is_empty() {
                authority = Some(val.to_string());
            }
        } else if cdhash.is_none()
            && let Some(rest) = trimmed.strip_prefix("CDHash=")
        {
            let val = rest.trim();
            if !val.is_empty() && val.bytes().all(|b| b.is_ascii_hexdigit()) {
                cdhash = Some(val.to_ascii_lowercase());
            }
        }
    }
    (authority, cdhash)
}

fn extract_signing_authority_and_cdhash(app_path: &Path) -> (Option<String>, Option<String>) {
    let Ok(out) = Command::new("/usr/bin/codesign")
        .args(["-dvvv", "--"])
        .arg(app_path)
        .output()
    else {
        return (None, None);
    };
    if !out.status.success() {
        return (None, None);
    }
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    parse_authority_and_cdhash(&combined)
}

/// 核验回滚开发者身份：
/// 1. 任一侧存在 Team ID：要求双侧均非空且严格一致；
/// 2. 两侧均无 Team ID：若两侧均有真实证书 `Authority` 且严格一致，允许回滚；
/// 3. 无真实证书（含 Ad-hoc）：绝不允许仅凭相同 Bundle ID 放行，必须 `stage` 的 `CDHash` 与快照记录一致。
fn verify_rollback_identity(
    target_team: Option<&str>,
    stage_team: Option<&str>,
    target_authority: Option<&str>,
    stage_authority: Option<&str>,
    expected_cdhash: Option<&str>,
    stage_cdhash: Option<&str>,
) -> Result<(), String> {
    if target_team.is_some() || stage_team.is_some() {
        return crate::update_verify::verify_team_id_match_values(target_team, stage_team).map_err(
            |e| {
                crate::i18n_err::err_cn_colon(
                    "回滚开发者身份校验失败",
                    "Rollback developer identity check failed",
                    e,
                )
            },
        );
    }
    if let (Some(ta), Some(sa)) = (target_authority, stage_authority)
        && ta == sa
    {
        return Ok(());
    }
    if let (Some(exp), Some(actual)) = (expected_cdhash, stage_cdhash)
        && !exp.is_empty()
        && exp.eq_ignore_ascii_case(actual)
    {
        return Ok(());
    }
    Err(crate::i18n::pick(
        "无 Team ID 且缺少一致的真实证书 Authority 或快照 CDHash，已拒绝 Ad-hoc 泛匹配回滚",
        "Missing Team ID and matching certificate authority or snapshot CDHash; ad-hoc rollback denied",
    )
    .into())
}

pub fn rollbacks_root_dir() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/com.appcycle.desktop/rollbacks"))
}

fn sanitize_segment(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "unknown".to_string()
    } else {
        cleaned.chars().take(96).collect()
    }
}

/// 严格校验目标 `.app` 路径：父目录规范化后必须仍位于 `/Applications` 或 `~/Applications`，防中间符号链接绕过。
pub(crate) fn is_valid_app_target(path: &Path) -> bool {
    if !path.is_absolute()
        || path.extension().and_then(|e| e.to_str()) != Some("app")
        || crate::trash::is_protected_path(path)
    {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    let Ok(canon_parent) = parent.canonicalize() else {
        return false;
    };
    if has_app_ancestor(&canon_parent) {
        return false;
    }
    let mut allowed_roots = Vec::new();
    if let Ok(sys_apps) = Path::new("/Applications").canonicalize() {
        allowed_roots.push(sys_apps);
    }
    if let Some(home) = home_dir()
        && let Ok(user_apps) = home.join("Applications").canonicalize()
    {
        allowed_roots.push(user_apps);
    }
    allowed_roots.iter().any(|r| canon_parent.starts_with(r))
}

/// 统一校验快照 `.app` 与其快照目录均非软链且严格位于 `rollbacks_root_dir()` 之内。
fn canonical_snapshot_paths_in_root(
    root: &Path,
    snapshot_app_path: &Path,
) -> Result<(PathBuf, PathBuf), String> {
    let canon_root = root.canonicalize().map_err(|e| {
        crate::i18n_err::err_cn_colon(
            "校验快照根目录失败",
            "Failed to verify snapshot root directory",
            e,
        )
    })?;
    let app_meta = std::fs::symlink_metadata(snapshot_app_path).map_err(|e| {
        crate::i18n_err::err_cn_colon(
            "无法访问快照应用包",
            "Unable to access snapshot app bundle",
            e,
        )
    })?;
    if app_meta.file_type().is_symlink() || !app_meta.is_dir() {
        return Err(crate::i18n::pick(
            "快照应用包无效或为符号链接",
            "Snapshot app bundle is invalid or a symlink",
        )
        .into());
    }
    let snap_dir = snapshot_app_path.parent().ok_or_else(|| {
        crate::i18n::pick("无效快照目录", "Invalid snapshot directory").to_string()
    })?;
    let dir_meta = std::fs::symlink_metadata(snap_dir).map_err(|e| {
        crate::i18n_err::err_cn_colon("无法访问快照目录", "Unable to access snapshot directory", e)
    })?;
    if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
        return Err(crate::i18n::pick(
            "快照目录无效或为符号链接",
            "Snapshot directory is invalid or a symlink",
        )
        .into());
    }
    let canon_app = snapshot_app_path.canonicalize().map_err(|e| {
        crate::i18n_err::err_cn_colon(
            "规范化快照应用路径失败",
            "Failed to canonicalize snapshot app path",
            e,
        )
    })?;
    let canon_dir = snap_dir.canonicalize().map_err(|e| {
        crate::i18n_err::err_cn_colon(
            "规范化快照目录失败",
            "Failed to canonicalize snapshot directory",
            e,
        )
    })?;
    if canon_dir.parent().and_then(Path::parent) != Some(canon_root.as_path())
        || canon_app.parent() != Some(canon_dir.as_path())
    {
        return Err(crate::i18n::pick(
            "快照路径越界，已拒绝操作",
            "Snapshot path is out of bounds; operation denied",
        )
        .into());
    }
    Ok((canon_dir, canon_app))
}

fn verify_snapshot_bundle(app: &Path, expected_id: &str) -> Result<String, String> {
    let bid = read_bundle_id_from_app(app).ok_or_else(|| {
        crate::i18n::pick("快照缺少应用标识", "Snapshot is missing bundle identifier")
    })?;
    if !bid.eq_ignore_ascii_case(expected_id.trim()) {
        return Err(crate::i18n_err::rollback_bundle_id_mismatch(
            &bid,
            expected_id,
        ));
    }
    // 对已安装的旧包使用主体浅层校验（不加 Apple 已弃用的 --deep），避免 OBS 等含第三方插件/复杂子框架的应用被误判失败；
    // 回滚恢复时仍会强制校验 Bundle ID、CDHash 与开发者 Team ID / Authority 一致。
    let result = Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "--"])
        .arg(app)
        .output()
        .map_err(|e| {
            crate::i18n_err::err_cn_colon(
                "无法校验快照签名",
                "Unable to verify snapshot signature",
                e,
            )
        })?;
    if !result.status.success() {
        let detail = String::from_utf8_lossy(&result.stderr)
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .chars()
            .take(120)
            .collect::<String>();
        return Err(crate::i18n_err::rollback_codesign_failed(&detail));
    }
    Ok(bid)
}

/// APFS 克隆和恢复共用身份、签名校验。仅在可用快照写入完成后轮换旧备份。
pub fn create_apfs_snapshot(
    app_path: &Path,
    bundle_id: &str,
    app_name: &str,
    version: &str,
) -> Result<RollbackSnapshot, String> {
    if !is_valid_app_target(app_path) {
        return Err(crate::i18n_err::err_cn_colon(
            "拒绝为非标准应用路径创建快照",
            "Refusing to snapshot non-standard app path",
            app_path.display(),
        ));
    }
    let meta = std::fs::symlink_metadata(app_path).map_err(|e| {
        crate::i18n_err::err_cn_colon(
            "无法读取原应用路径",
            "Unable to inspect original app path",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(crate::i18n::pick(
            "原应用路径无效或为符号链接，已跳过快照",
            "Original app path is invalid or a symlink; snapshot skipped",
        )
        .into());
    }
    let root = rollbacks_root_dir().ok_or_else(|| {
        crate::i18n::pick("无法定位快照目录", "Unable to locate snapshot directory").to_string()
    })?;
    let safe_bid = sanitize_segment(bundle_id);
    let bundle_dir = root.join(&safe_bid);
    std::fs::create_dir_all(&root).map_err(|e| {
        crate::i18n_err::err_cn_colon("创建快照目录失败", "Failed to create snapshot directory", e)
    })?;
    if !binding::real_directory(&root) {
        return Err(crate::i18n::pick("快照根目录无效", "Invalid snapshot root").into());
    }
    std::fs::create_dir_all(&bundle_dir).map_err(|e| {
        crate::i18n_err::err_cn_colon("创建快照目录失败", "Failed to create snapshot directory", e)
    })?;
    if !binding::real_directory(&bundle_dir) {
        return Err(crate::i18n::pick("快照目录无效", "Invalid snapshot directory").into());
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let seq = SNAP_SEQ.fetch_add(1, Ordering::Relaxed);
    let id = format!(
        "{}-{}-{}-{}-{}",
        ts,
        nanos,
        std::process::id(),
        seq,
        sanitize_segment(version)
    );
    let snap_dir = bundle_dir.join(&id);
    // 排他创建，杜绝覆盖已有快照或跟随预置软链
    std::fs::create_dir(&snap_dir).map_err(|e| {
        crate::i18n_err::err_cn_colon(
            "创建唯一快照目录失败",
            "Failed to create unique snapshot directory",
            e,
        )
    })?;

    let snap = (|| -> Result<RollbackSnapshot, String> {
        let app_file_name = app_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| {
                crate::i18n::pick("无法提取 .app 目录名", "Unable to extract .app bundle name")
                    .to_string()
            })?;
        let snap_app_path = snap_dir.join(app_file_name);

        let out = Command::new("/bin/cp")
            .args(["-cR", "--"])
            .arg(app_path)
            .arg(&snap_app_path)
            .output()
            .map_err(|e| {
                crate::i18n_err::err_cn_colon(
                    "调用 APFS 克隆失败",
                    "Failed to invoke APFS clone",
                    e,
                )
            })?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                crate::i18n::pick(
                    "APFS CoW 快照失败（可能跨卷或权限不足）",
                    "APFS CoW snapshot failed (possibly cross-volume or insufficient permissions)",
                )
                .into()
            } else {
                crate::i18n_err::err_cn_colon("APFS CoW 快照失败", "APFS CoW snapshot failed", err)
            });
        }

        verify_snapshot_bundle(&snap_app_path, bundle_id)?;
        let size_bytes = dir_size_bounded(&snap_app_path, 40_000);
        let (_, cdhash) = extract_signing_authority_and_cdhash(&snap_app_path);
        if cdhash.is_none() {
            return Err(crate::i18n::pick(
                "无法读取快照签名标识",
                "Unable to read snapshot signature identifier",
            )
            .to_string());
        }
        let snap = RollbackSnapshot {
            id: format!("{}/{}", safe_bid, id),
            app_name: app_name.to_string(),
            bundle_id: bundle_id.to_string(),
            version: version.to_string(),
            original_path: app_path.to_string_lossy().to_string(),
            snapshot_app_path: snap_app_path.to_string_lossy().to_string(),
            created_ts: ts,
            created_label: now_timestamp_label(),
            size_bytes,
            cdhash,
        };

        let meta_json = serde_json::to_string_pretty(&snap).map_err(|e| {
            crate::i18n_err::err_cn_colon(
                "序列化快照元数据失败",
                "Failed to serialize snapshot metadata",
                e,
            )
        })?;
        write_file_atomic_nofollow(&snap_dir.join("meta.json"), meta_json.as_bytes(), 0o600)?;
        // 新记录可按相同规则读回后，才允许轮换旧快照。
        binding::checked_paths(&snap)?;

        Ok(snap)
    })()
    .inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&snap_dir);
    })?;

    prune_old_snapshots(&bundle_dir, &snap);
    append_console_log(
        crate::i18n::pick("回滚快照", "Rollback Snapshot"),
        &crate::i18n_ops::rollback_created_log(app_name, version),
        false,
    );
    Ok(snap)
}

fn prune_old_snapshots(bundle_dir: &Path, current: &RollbackSnapshot) {
    // 多份快照可能有相同的秒级时间戳，明确保留本次刚写入的快照。
    for old in read_snapshots_in_bundle_dir(bundle_dir)
        .into_iter()
        .filter(|snap| snap.id != current.id && snap.bundle_id == current.bundle_id)
        .skip(MAX_SNAPSHOTS_PER_APP - 1)
    {
        let _ = delete_rollback_snapshot(&old);
    }
}

fn read_snapshots_in_bundle_dir(bundle_dir: &Path) -> Vec<RollbackSnapshot> {
    let Some(root) = rollbacks_root_dir() else {
        return Vec::new();
    };
    if !binding::real_directory(&root) || !binding::real_directory(bundle_dir) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(bundle_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        if let Ok((snap, _, _)) = binding::load_record(&root, &entry.path()) {
            out.push(snap);
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.created_ts));
    out
}

pub fn list_rollbacks_for_bundle(bundle_id: &str) -> Vec<RollbackSnapshot> {
    let Some(root) = rollbacks_root_dir() else {
        return Vec::new();
    };
    let dir = root.join(sanitize_segment(bundle_id));
    read_snapshots_in_bundle_dir(&dir)
        .into_iter()
        .filter(|snap| snap.bundle_id.eq_ignore_ascii_case(bundle_id))
        .collect()
}

pub fn list_all_rollbacks() -> Vec<RollbackSnapshot> {
    let Some(root) = rollbacks_root_dir() else {
        return Vec::new();
    };
    if !binding::real_directory(&root) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if binding::real_directory(&p) {
            all.extend(read_snapshots_in_bundle_dir(&p));
        }
    }
    all.sort_by_key(|s| std::cmp::Reverse(s.created_ts));
    all
}

pub fn delete_rollback_snapshot(snapshot: &RollbackSnapshot) -> Result<(), String> {
    let (canon_dir, _) = binding::checked_paths(snapshot)?;
    std::fs::remove_dir_all(&canon_dir)
        .map_err(|e| crate::i18n_err::err_colon("删除快照失败", "Failed to delete snapshot", e))
}

/// 使用同级暂存包原子替换将应用回滚到指定 APFS 快照；
/// 先复制到独立 staging 目录再对 staging 执行 Bundle ID 与严格签名校验，消除 TOCTOU 窗口。
pub fn restore_rollback_snapshot(snapshot: &RollbackSnapshot) -> Result<String, String> {
    let (_, canon_snap_app) = binding::checked_paths(snapshot)?;
    let target_app = PathBuf::from(&snapshot.original_path);

    if !is_valid_app_target(&target_app) {
        return Err(crate::i18n::pick(
            "目标应用路径不在受信任的 Applications 目录下",
            "Target app path is not inside a trusted Applications directory",
        )
        .into());
    }
    if let Ok(tmeta) = std::fs::symlink_metadata(&target_app)
        && tmeta.file_type().is_symlink()
    {
        return Err(crate::i18n::pick(
            "目标应用路径为符号链接，已拒绝覆盖",
            "Target app path is a symlink; overwrite denied",
        )
        .into());
    }

    let stage = crate::update_verify::unique_sibling_path(&target_app, "appcycle_rb_stage")?;

    let cp_out = Command::new("/bin/cp")
        .args(["-cR", "--"])
        .arg(&canon_snap_app)
        .arg(&stage)
        .output()
        .map_err(|e| {
            crate::i18n_err::err_cn_colon(
                "准备回滚暂存包失败",
                "Failed to prepare rollback staging bundle",
                e,
            )
        })?;
    if !cp_out.status.success() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(crate::i18n::pick(
            "无法复制快照到目标目录（请确认权限或是否跨卷）",
            "Failed to copy snapshot to target directory (check permissions or volume)",
        )
        .into());
    }

    let snap_bid = verify_snapshot_bundle(&stage, &snapshot.bundle_id).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&stage);
    })?;
    let (stage_auth, stage_cdhash) = extract_signing_authority_and_cdhash(&stage);
    if let Some(recorded) = &snapshot.cdhash
        && !stage_cdhash
            .as_ref()
            .is_some_and(|actual| recorded.eq_ignore_ascii_case(actual))
    {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(crate::i18n::pick(
            "快照签名标识与记录不一致，已中止回滚",
            "Snapshot signature identifier does not match record; rollback aborted",
        )
        .into());
    }

    let had_existing = target_app.exists();
    if had_existing {
        let Some(target_bid) = read_bundle_id_from_app(&target_app) else {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(crate::i18n::pick(
                "无法读取当前应用的 CFBundleIdentifier，已中止覆盖",
                "Unable to read current app's CFBundleIdentifier; overwrite aborted",
            )
            .into());
        };
        if !target_bid.eq_ignore_ascii_case(&snap_bid) {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(crate::i18n_err::rollback_target_bid_mismatch(
                &target_bid,
                &snap_bid,
            ));
        }
        let target_team = crate::update_verify::extract_team_id(&target_app);
        let stage_team = crate::update_verify::extract_team_id(&stage);
        let (target_auth, _) = extract_signing_authority_and_cdhash(&target_app);
        if let Err(e) = verify_rollback_identity(
            target_team.as_deref(),
            stage_team.as_deref(),
            target_auth.as_deref(),
            stage_auth.as_deref(),
            snapshot.cdhash.as_deref(),
            stage_cdhash.as_deref(),
        ) {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(e);
        }
    }

    let previous = if had_existing {
        PreviousApp::Remove
    } else {
        PreviousApp::Absent
    };
    install_staged(&stage, &target_app, previous)?;

    append_console_log(
        crate::i18n::pick("回滚快照", "Rollback Snapshot"),
        &crate::i18n_ops::rollback_restored_log(&snapshot.app_name, &snapshot.version),
        false,
    );
    Ok(crate::i18n_ops::rollback_restored_ok(
        &snapshot.app_name,
        &snapshot.version,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_app_target_rejects_nested_app_and_system_dirs() {
        assert!(!is_valid_app_target(Path::new(
            "/System/Applications/Safari.app"
        )));
        assert!(!is_valid_app_target(Path::new("/tmp/Evil.app")));
        assert!(!is_valid_app_target(Path::new(
            "/Applications/AppCycle.app/Contents/Helpers/Nested.app"
        )));
        assert!(has_app_ancestor(Path::new(
            "/Applications/Demo.app/Contents/Library/LoginItems"
        )));
        assert!(!has_app_ancestor(Path::new("/Applications/Utilities")));
    }

    #[test]
    fn meta_json_reader_rejects_symlink_and_oversized_file() {
        let tmp = crate::update_verify::create_secure_temp_dir("appcycle-rb-test")
            .expect("create temp dir");
        let real_file = tmp.join("real.json");
        std::fs::write(&real_file, br#"{"ok":true}"#).expect("write real");
        assert!(read_text_nofollow_bounded(&real_file, 1024).is_some());

        let sym = tmp.join("meta.json");
        std::os::unix::fs::symlink(&real_file, &sym).expect("symlink");
        assert!(read_text_nofollow_bounded(&sym, 1024).is_none());

        let big = tmp.join("big.json");
        std::fs::write(&big, vec![b'a'; 2048]).expect("write big");
        assert!(read_text_nofollow_bounded(&big, 1024).is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn canonical_snapshot_paths_rejects_outside_root() {
        let tmp = crate::update_verify::create_secure_temp_dir("appcycle-rb-out")
            .expect("create temp dir");
        let fake_app = tmp.join("Fake.app");
        std::fs::create_dir_all(&fake_app).expect("mkdir");
        let root = tmp.join("rollbacks");
        std::fs::create_dir(&root).expect("create root");
        assert!(canonical_snapshot_paths_in_root(&root, &fake_app).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn sanitize_segment_blocks_traversal_and_special_chars() {
        assert_eq!(sanitize_segment(".."), "unknown");
        assert_eq!(sanitize_segment("."), "unknown");
        assert_eq!(sanitize_segment(""), "unknown");
        assert_eq!(sanitize_segment("com.foo/../../bar"), "com.foo_.._.._bar");
    }

    #[test]
    fn rollback_identity_blocks_adhoc_wildcard_and_verifies_cert_or_cdhash() {
        let (auth, cdhash) =
            parse_authority_and_cdhash("Signature=adhoc\nCDHash=deadbeef0123456789abcdef\n");
        assert!(auth.is_none());
        assert_eq!(cdhash.as_deref(), Some("deadbeef0123456789abcdef"));

        // 两个 Ad-hoc 应用缺少一致快照 CDHash 时必须拒绝
        assert!(verify_rollback_identity(None, None, None, None, None, Some("aaaa")).is_err());
        assert!(
            verify_rollback_identity(None, None, None, None, Some("bbbb"), Some("aaaa")).is_err()
        );
        // 快照记录的 CDHash 与 stage 实测一致时放行
        assert!(
            verify_rollback_identity(None, None, None, None, Some("aaaa"), Some("AAAA")).is_ok()
        );
        // 本地自签真实证书一致时放行，不一致时拒绝
        assert!(
            verify_rollback_identity(
                None,
                None,
                Some("AppCycle Local Dev"),
                Some("AppCycle Local Dev"),
                None,
                None
            )
            .is_ok()
        );
        assert!(
            verify_rollback_identity(
                None,
                None,
                Some("AppCycle Local Dev"),
                Some("Other Cert"),
                None,
                None
            )
            .is_err()
        );
        // Team ID 不一致或单侧缺失必须拒绝
        assert!(
            verify_rollback_identity(Some("TEAM1"), Some("TEAM2"), None, None, None, None).is_err()
        );
        assert!(verify_rollback_identity(Some("TEAM1"), None, None, None, None, None).is_err());
        assert!(
            verify_rollback_identity(Some("TEAM1"), Some("TEAM1"), None, None, None, None).is_ok()
        );
    }
}
