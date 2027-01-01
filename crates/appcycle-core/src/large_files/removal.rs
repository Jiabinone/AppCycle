use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::duplicates::FileIdentity;
use super::folders::{LargeFileFolderHotspot, item_matches_folder};
use super::{
    LargeFileItem, LargeFileRemoveReport, LargeFilesReport, default_large_file_roots,
    is_inside_opaque_bundle, scan_with_identities, validate_custom_dir,
};
use crate::fs_utils::{allocated_file_bytes, expand_home, shorten_home};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::space_lens::is_space_protected_path;
use crate::trash::move_to_trash;

/// 身份只来自实时扫描。导出的报告不能充当移除依据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LargeFileIdentities(Arc<BTreeMap<String, FileIdentity>>);

pub fn scan_large_files_for_removal(
    dir: Option<&Path>,
    min_mb: u64,
    limit: usize,
) -> Result<(LargeFilesReport, LargeFileIdentities), String> {
    let roots = if let Some(dir) = dir {
        validate_custom_dir(dir)?;
        vec![dir.to_path_buf()]
    } else {
        default_large_file_roots()
    };
    let bytes = min_mb.saturating_mul(1024 * 1024);
    let (report, ids) = scan_with_identities(&roots, bytes, limit, &Default::default());
    let records = report
        .items
        .iter()
        .map(|item| item.abs_path.clone())
        .zip(ids)
        .collect();
    Ok((report, LargeFileIdentities(Arc::new(records))))
}

impl LargeFileIdentities {
    pub fn is_hard_link(&self, path: &str) -> bool {
        self.0.get(path).is_some_and(|id| id.links > 1)
    }

    fn count_once(&self, item: &LargeFileItem, seen: &mut HashSet<(u64, u64)>) -> u64 {
        self.0
            .get(&item.abs_path)
            .map_or(item.size_bytes, |id| id.account(seen, item.size_bytes))
    }

    pub fn visible_bytes(&self, items: &[LargeFileItem]) -> u64 {
        let mut seen = HashSet::new();
        items.iter().fold(0u64, |total, item| {
            total.saturating_add(self.count_once(item, &mut seen))
        })
    }

    /// 只计算跨目录共享的差额，同目录出现多个名字时不重复提示。
    pub fn counted_elsewhere(
        &self,
        items: &[LargeFileItem],
        folder: &LargeFileFolderHotspot,
    ) -> u64 {
        let mut seen = HashSet::new();
        let local = items
            .iter()
            .filter(|item| item_matches_folder(item, &folder.folder_path))
            .fold(0u64, |sum, item| {
                sum.saturating_add(self.count_once(item, &mut seen))
            });
        local.saturating_sub(folder.total_bytes)
    }

    /// 仅用于跨目录聚合。保留每条路径的计数，第二次出现时才复制并调整分摊大小。
    pub fn folder_allocations<'a>(&self, items: &'a [LargeFileItem]) -> Cow<'a, [LargeFileItem]> {
        let mut rows = Cow::Borrowed(items);
        let mut seen = HashSet::new();
        for (index, item) in items.iter().enumerate() {
            let bytes = self.count_once(item, &mut seen);
            if bytes != item.size_bytes {
                rows.to_mut()[index].size_bytes = bytes;
            }
        }
        rows
    }

    /// 在当前选区内去重。单选任一别名时仍显示文件大小，保留其他路径供确认。
    pub fn accounted_sizes<'a>(
        &self,
        items: impl IntoIterator<Item = &'a LargeFileItem>,
    ) -> BTreeMap<String, u64> {
        let mut seen = HashSet::new();
        items
            .into_iter()
            .map(|item| (item.abs_path.clone(), self.count_once(item, &mut seen)))
            .collect()
    }

    /// 跨次扫描保留勾选时，路径和文件身份必须同时匹配。
    pub fn same_file(&self, other: &Self, path: &str) -> bool {
        self.0
            .get(path)
            .is_some_and(|before| other.0.get(path) == Some(before))
    }

    pub fn remove(
        &self,
        paths: &[String],
        allowed_roots: &[PathBuf],
        use_trash: bool,
    ) -> LargeFileRemoveReport {
        remove_many(paths, allowed_roots, use_trash, Some(self))
    }
}

fn checked_target(
    raw: &str,
    canon_roots: &[PathBuf],
    scanned: Option<&LargeFileIdentities>,
    loc: Locale,
) -> Result<(String, u64), String> {
    let path = expand_home(raw);
    let display = shorten_home(&path);
    let err = |zh: &'static str, en: &'static str| format!("{}: {display}", pick_for(loc, zh, en));

    let meta = std::fs::symlink_metadata(&path).map_err(|e| {
        format!(
            "{}: {display} ({e})",
            pick_for(loc, "无法访问目标文件", "Cannot access target file")
        )
    })?;
    if meta.file_type().is_symlink() {
        return Err(err("拒绝删除符号链接", "Refusing to delete symbolic link"));
    }
    if meta.is_dir() || !meta.is_file() {
        return Err(err(
            "仅支持删除常规文件，拒绝删除目录",
            "Only regular files can be deleted; refusing directory",
        ));
    }
    if is_space_protected_path(&path) {
        return Err(err(
            "受保护路径，拒绝删除",
            "Protected path; deletion denied",
        ));
    }
    let canon = path.canonicalize().map_err(|e| {
        format!(
            "{}: {display} ({e})",
            pick_for(
                loc,
                "无法解析目标规范路径",
                "Cannot canonicalize target path"
            )
        )
    })?;
    let canon_meta = std::fs::symlink_metadata(&canon).map_err(|e| {
        format!(
            "{}: {display} ({e})",
            pick_for(
                loc,
                "无法复核目标文件状态",
                "Cannot verify target file state"
            )
        )
    })?;
    if canon_meta.file_type().is_symlink() || !canon_meta.is_file() {
        return Err(err(
            "目标已变更为非常规文件，已中止删除",
            "Target is no longer a regular file; deletion aborted",
        ));
    }
    let identity = FileIdentity::from(&meta);
    if FileIdentity::from(&canon_meta) != identity
        || scanned.is_some_and(|ids| ids.0.get(raw) != Some(&identity))
    {
        return Err(err(
            "文件已变化或无法核实，请重新扫描",
            "File changed or could not be verified. Please rescan",
        ));
    }
    if is_space_protected_path(&canon) || is_inside_opaque_bundle(&canon) {
        return Err(err(
            "受保护路径或 macOS 图库/工程套件内部文件，拒绝删除",
            "Protected path or inside a macOS library/package bundle; deletion denied",
        ));
    }
    if !canon_roots.iter().any(|root| canon.starts_with(root)) {
        return Err(err(
            "目标超出允许的扫描根目录范围，拒绝删除",
            "Target is outside allowed scan roots; deletion denied",
        ));
    }

    let canon = canon
        .into_os_string()
        .into_string()
        .map_err(|_| err("文件路径无法准确表示", "Cannot represent file path safely"))?;
    if !std::fs::symlink_metadata(&canon)
        .is_ok_and(|m| m.is_file() && FileIdentity::from(&m) == identity)
    {
        return Err(err(
            "目标文件在校验期间发生变化，请重新扫描",
            "File changed during verification. Please rescan",
        ));
    }
    // 其他硬链接仍指向同一文件，移除一个名字不能按整份文件记录释放量。
    let reclaimable = if identity.links > 1 {
        0
    } else {
        allocated_file_bytes(&canon_meta)
    };
    Ok((canon, reclaimable))
}

fn remove_one_large_file(
    raw: &str,
    canon_roots: &[PathBuf],
    use_trash: bool,
    scanned: Option<&LargeFileIdentities>,
    loc: Locale,
) -> Result<u64, String> {
    let (canon, size_bytes) = checked_target(raw, canon_roots, scanned, loc)?;
    let res = if use_trash {
        move_to_trash(&canon)
    } else {
        std::fs::remove_file(&canon).map_err(|e| {
            format!(
                "{}: {e}",
                pick_for(loc, "永久删除文件失败", "Failed to permanently delete file")
            )
        })
    };
    res.map(|()| size_bytes)
        .map_err(|e| format!("{}: {e}", shorten_home(Path::new(&canon))))
}

pub fn remove_large_files(
    paths: &[String],
    allowed_roots: &[PathBuf],
    use_trash: bool,
) -> LargeFileRemoveReport {
    remove_many(paths, allowed_roots, use_trash, None)
}

fn remove_many(
    paths: &[String],
    allowed_roots: &[PathBuf],
    use_trash: bool,
    scanned: Option<&LargeFileIdentities>,
) -> LargeFileRemoveReport {
    let loc = current_locale();
    let mut report = LargeFileRemoveReport::default();
    let canon_roots: Vec<PathBuf> = allowed_roots
        .iter()
        .filter(|r| {
            std::fs::symlink_metadata(r).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
        })
        .filter_map(|r| r.canonicalize().ok())
        .collect();

    for raw in paths {
        match remove_one_large_file(raw, &canon_roots, use_trash, scanned, loc) {
            Ok(size_bytes) => {
                report.removed += 1;
                report.reclaimed_bytes = report.reclaimed_bytes.saturating_add(size_bytes);
            }
            Err(msg) => report.errors.push(msg),
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn hard_link_names_share_one_allocation_but_no_reclaim_estimate() {
        let root = crate::update_verify::create_secure_temp_dir("large-links").expect("root");
        let first = root.join("one.zip");
        let alias = root.join("two.zip");
        fs::write(&first, vec![1; 128 * 1024]).expect("payload");
        fs::hard_link(&first, &alias).expect("alias");
        let (report, ids) = scan_large_files_for_removal(Some(&root), 0, 10).expect("scan");
        let size = allocated_file_bytes(&fs::metadata(&first).expect("file"));
        assert_eq!(report.items.len(), 2);
        assert_eq!(report.total_bytes, size);
        assert!(report.duplicate_groups.is_empty());
        let both = ids.accounted_sizes(&report.items);
        assert_eq!(both.len(), 2);
        assert_eq!(both.values().sum::<u64>(), size);
        let roots = [root.canonicalize().expect("root")];
        for item in &report.items {
            assert!(ids.is_hard_link(&item.abs_path));
            assert_eq!(ids.accounted_sizes([item])[&item.abs_path], size);
            let check = checked_target(&item.abs_path, &roots, Some(&ids), Locale::En);
            assert_eq!(check.expect("valid alias").1, 0);
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn disk_identity_keeps_the_scanned_object_across_sorting_and_replacement() {
        let root = crate::update_verify::create_secure_temp_dir("large-check").expect("root");
        let path = root.join("source.bin");
        let second = root.join("other.bin");
        fs::write(&path, b"first").expect("write");
        fs::write(&second, vec![0u8; 32 * 1024]).expect("larger");
        let (report, identities) =
            scan_large_files_for_removal(Some(&root), 0, 2).expect("scan");
        assert_eq!(report.items.len(), 2);
        let roots = [root.canonicalize().expect("canonical root")];
        let raw = path.to_str().expect("path");
        let check = |index: &LargeFileIdentities| {
            checked_target(raw, &roots, Some(index), Locale::En)
        };
        assert!(check(&identities).is_ok());
        assert!(check(&LargeFileIdentities::default()).is_err());
        let replacement = root.join("replacement.bin");
        fs::write(&replacement, b"other").expect("equal length");
        fs::rename(replacement, &path).expect("replace");
        assert!(check(&identities).expect_err("changed").contains("scan"));
        assert_eq!(fs::read(&path).expect("still present"), b"other");
        let (_, fresh) = scan_large_files_for_removal(Some(&root), 0, 2).expect("rescan");
        assert!(!identities.same_file(&fresh, raw));
        assert!(identities.same_file(&fresh, second.to_str().expect("other path")));
        assert!(!identities.same_file(&fresh, "unknown"));
        assert!(!identities.same_file(&LargeFileIdentities::default(), raw));
        assert!(check(&fresh).is_ok());
        fs::write(&path, b"larger content").expect("resize");
        assert!(check(&fresh).is_err());
        fs::rename(&path, root.join("original.bin")).expect("move");
        symlink(&second, &path).expect("link");
        assert!(check(&fresh).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
