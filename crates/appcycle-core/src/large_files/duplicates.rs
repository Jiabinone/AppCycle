use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::fs_utils::{escape_markdown_cell, shorten_home};
use crate::i18n::{Locale, pick_for};
use crate::large_files::{LargeFileItem, LargeFilesReport};

mod identity;
pub(super) use identity::FileIdentity;

const SAMPLE_CHUNK_BYTES: usize = 64 * 1024;
const COMPARE_CHUNK_BYTES: usize = 64 * 1024;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

/// 一组字节级完全一致的大文件重复副本。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateFileGroup {
    pub group_id: usize,
    pub size_bytes: u64,
    pub paths: Vec<String>,
    pub keep_path: String,
    pub redundant_paths: Vec<String>,
    pub reclaimable_bytes: u64,
}

#[derive(Clone, Debug)]
struct Candidate<'a> {
    item: &'a LargeFileItem,
    identity: FileIdentity,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn read_at_offset(
    file: &mut File,
    offset: u64,
    buf: &mut [u8],
    hash: &mut u64,
) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(buf)?;
    *hash = fnv1a_update(*hash, buf);
    Ok(())
}

/// 对文件计算「长度 + 首/中/尾 64 KiB」FNV-1a 快速采样指纹；小文件直接读全文。
fn compute_sample_fingerprint(path: &Path, identity: &FileIdentity) -> std::io::Result<u64> {
    let mut file = identity.open(path)?;
    let logical_len = identity.len;
    let mut hash = fnv1a_update(FNV1A_OFFSET_BASIS, &logical_len.to_le_bytes());
    let mut buf = vec![0u8; SAMPLE_CHUNK_BYTES];

    if logical_len <= (SAMPLE_CHUNK_BYTES as u64).saturating_mul(3) {
        let mut remaining = logical_len;
        while remaining > 0 {
            let n = remaining.min(SAMPLE_CHUNK_BYTES as u64) as usize;
            file.read_exact(&mut buf[..n])?;
            hash = fnv1a_update(hash, &buf[..n]);
            remaining -= n as u64;
        }
    } else {
        let mid = (logical_len - SAMPLE_CHUNK_BYTES as u64) / 2;
        let tail = logical_len - SAMPLE_CHUNK_BYTES as u64;
        for offset in [0, mid, tail] {
            read_at_offset(&mut file, offset, &mut buf, &mut hash)?;
        }
    }
    identity.verify(path, &file)?;
    Ok(hash)
}

/// 逐块（64 KiB）流式比对两个常规文件是否字节级 100% 一致，首个差异块立即短路退出。
pub fn files_byte_equal(a: &Path, b: &Path) -> std::io::Result<bool> {
    let meta_a = std::fs::symlink_metadata(a)?;
    let meta_b = std::fs::symlink_metadata(b)?;
    if !meta_a.is_file() || !meta_b.is_file() {
        return Ok(false);
    }
    let left = FileIdentity::from(&meta_a);
    let right = FileIdentity::from(&meta_b);
    compare_files(a, &left, b, &right)
}

fn compare_files(
    a: &Path,
    left: &FileIdentity,
    b: &Path,
    right: &FileIdentity,
) -> std::io::Result<bool> {
    if left.len != right.len {
        return Ok(false);
    }
    let mut file_a = left.open(a)?;
    let mut file_b = right.open(b)?;
    let mut buf_a = vec![0u8; COMPARE_CHUNK_BYTES];
    let mut buf_b = vec![0u8; COMPARE_CHUNK_BYTES];
    let mut remaining = left.len;
    while remaining > 0 {
        let n = remaining.min(COMPARE_CHUNK_BYTES as u64) as usize;
        file_a.read_exact(&mut buf_a[..n])?;
        file_b.read_exact(&mut buf_b[..n])?;
        if buf_a[..n] != buf_b[..n] {
            return Ok(false);
        }
        remaining -= n as u64;
    }
    left.verify(a, &file_a)?;
    right.verify(b, &file_b)?;
    Ok(true)
}

fn cluster_exact_duplicates<'a>(candidates: Vec<Candidate<'a>>) -> Vec<Vec<Candidate<'a>>> {
    let mut clusters: Vec<Vec<Candidate<'a>>> = Vec::new();
    for cand in candidates {
        let cand_path = Path::new(&cand.item.abs_path);
        let mut matched_idx = None;
        for (idx, cluster) in clusters.iter().enumerate() {
            let rep = &cluster[0];
            let rep_path = Path::new(&rep.item.abs_path);
            let equal = compare_files(cand_path, &cand.identity, rep_path, &rep.identity);
            if matches!(equal, Ok(true)) {
                matched_idx = Some(idx);
                break;
            }
        }
        if let Some(idx) = matched_idx {
            clusters[idx].push(cand);
        } else {
            clusters.push(vec![cand]);
        }
    }
    clusters
        .into_iter()
        .filter(|cluster| cluster.len() >= 2)
        .collect()
}

fn build_group_from_cluster(mut cluster: Vec<Candidate<'_>>) -> Option<DuplicateFileGroup> {
    // 其他候选还在比对时，先前已通过核对的文件也可能被替换。
    cluster.retain(|c| c.identity.matches_path(Path::new(&c.item.abs_path)));
    if cluster.len() < 2 {
        return None;
    }
    cluster.sort_by(|a, b| {
        b.identity
            .modified
            .cmp(&a.identity.modified)
            .then_with(|| a.item.abs_path.cmp(&b.item.abs_path))
    });

    let size_bytes = cluster[0].item.size_bytes;
    let keep_path = cluster[0].item.abs_path.clone();
    let paths: Vec<String> = cluster.iter().map(|c| c.item.abs_path.clone()).collect();
    let redundant_paths: Vec<String> = cluster[1..]
        .iter()
        .map(|c| c.item.abs_path.clone())
        .collect();
    let reclaimable_bytes = size_bytes.saturating_mul(redundant_paths.len() as u64);

    Some(DuplicateFileGroup {
        group_id: 0,
        size_bytes,
        paths,
        keep_path,
        redundant_paths,
        reclaimable_bytes,
    })
}

/// 两阶段精确重复大文件侦测：
/// 1) 物理体积分桶 + 逻辑长度校验 + 排除多链接文件并按 Unix `(dev, ino)` 去重；
/// 2) 首/中/尾 64 KiB FNV-1a 采样快筛 + 64 KiB 逐块精确字节比对。
pub fn detect_duplicate_large_files(items: &[LargeFileItem]) -> Vec<DuplicateFileGroup> {
    detect_scanned_duplicates(items.iter().filter_map(|item| {
        let meta = std::fs::symlink_metadata(&item.abs_path).ok()?;
        meta.is_file().then(|| (item, FileIdentity::from(&meta)))
    }))
}

pub(super) fn detect_scanned_duplicates<'a>(
    items: impl Iterator<Item = (&'a LargeFileItem, FileIdentity)>,
) -> Vec<DuplicateFileGroup> {
    let mut buckets: HashMap<_, Vec<Candidate<'a>>> = HashMap::new();
    for (item, identity) in items {
        // 外部硬链接仍会占用空间，原始文件和别名均不纳入建议清单。
        if item.size_bytes > 0 && identity.len > 0 && identity.links == 1 {
            buckets
                .entry((item.size_bytes, identity.len))
                .or_default()
                .push(Candidate { item, identity });
        }
    }

    let mut groups = Vec::new();
    for mut candidates in buckets.into_values().filter(|v| v.len() >= 2) {
        candidates.sort_by(|a, b| a.item.abs_path.cmp(&b.item.abs_path));
        let mut seen = HashSet::new();
        candidates.retain(|c| seen.insert(c.identity.object));
        if candidates.len() < 2 {
            continue;
        }
        let mut samples: HashMap<u64, Vec<_>> = HashMap::new();
        for cand in candidates {
            let path = Path::new(&cand.item.abs_path);
            if let Ok(fp) = compute_sample_fingerprint(path, &cand.identity) {
                samples.entry(fp).or_default().push(cand);
            }
        }
        for sample in samples.into_values().filter(|v| v.len() >= 2) {
            for cluster in cluster_exact_duplicates(sample) {
                if let Some(group) = build_group_from_cluster(cluster) {
                    groups.push(group);
                }
            }
        }
    }

    groups.sort_by(|a, b| {
        b.reclaimable_bytes
            .cmp(&a.reclaimable_bytes)
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
            .then_with(|| a.keep_path.cmp(&b.keep_path))
    });
    for (idx, group) in groups.iter_mut().enumerate() {
        group.group_id = idx + 1;
    }
    groups
}

/// 筛选只收窄冗余路径。保留项可能在其他目录，不能因切换视图重新选定。
pub fn visible_duplicate_groups(
    groups: &[DuplicateFileGroup],
    visible: &[LargeFileItem],
) -> Vec<DuplicateFileGroup> {
    if groups.is_empty() || visible.is_empty() {
        return Vec::new();
    }
    let mut sizes: HashMap<_, _> = visible
        .iter()
        .map(|item| (item.abs_path.as_str(), item.size_bytes))
        .collect();
    for group in groups {
        sizes.remove(group.keep_path.as_str());
    }
    let mut scoped = Vec::new();
    for group in groups {
        if group.keep_path.is_empty() {
            continue;
        }
        let mut redundant_paths = Vec::new();
        let mut reclaimable_bytes = 0u64;
        for path in &group.redundant_paths {
            if let Some(size) = sizes.remove(path.as_str()) {
                redundant_paths.push(path.clone());
                reclaimable_bytes = reclaimable_bytes.saturating_add(size);
            }
        }
        if redundant_paths.is_empty() {
            continue;
        }
        let mut paths = vec![group.keep_path.clone()];
        paths.extend_from_slice(&redundant_paths);
        scoped.push(DuplicateFileGroup {
            group_id: group.group_id,
            size_bytes: group.size_bytes,
            keep_path: group.keep_path.clone(),
            paths,
            redundant_paths,
            reclaimable_bytes,
        });
    }
    scoped
}

/// 统计所有重复组可释放的冗余空间总字节数。
pub fn total_duplicate_reclaimable_bytes(groups: &[DuplicateFileGroup]) -> u64 {
    groups
        .iter()
        .map(|g| g.reclaimable_bytes)
        .fold(0u64, u64::saturating_add)
}

/// 收集所有重复组中待清理的冗余副本绝对路径（始终排除 `keep_path`）。
pub fn all_redundant_paths(groups: &[DuplicateFileGroup]) -> Vec<String> {
    groups
        .iter()
        .flat_map(|g| g.redundant_paths.iter().cloned())
        .collect()
}

/// 生成双语 Markdown 格式的大文件精确重复副本清单，自动转义特殊字符并标明保留/冗余项。
pub fn format_duplicate_large_files_markdown(report: &LargeFilesReport, loc: Locale) -> String {
    format_duplicate_groups_markdown(&report.items, &report.duplicate_groups, loc)
}

/// 使用完整条目表解析保留位置，报告只列入指定组的冗余路径。
pub fn format_duplicate_groups_markdown(
    items: &[LargeFileItem],
    groups: &[DuplicateFileGroup],
    loc: Locale,
) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 大文件重复副本清单\n\n",
        "# AppCycle Duplicate Large Files Report\n\n",
    ));

    let total_redundant: usize = groups.iter().map(|g| g.redundant_paths.len()).sum();
    let total_reclaimable = crate::format_size(total_duplicate_reclaimable_bytes(groups));

    match loc {
        Locale::ZhHans => {
            out.push_str(&format!(
                "- 重复组数：{}\n- 冗余副本数：{total_redundant}\n- 预计可释放空间：{total_reclaimable}\n\n",
                groups.len()
            ));
        }
        Locale::En => {
            out.push_str(&format!(
                "- Duplicate groups: {}\n- Redundant copies: {total_redundant}\n- Reclaimable space: {total_reclaimable}\n\n",
                groups.len()
            ));
        }
    }

    if groups.is_empty() {
        out.push_str(pick_for(
            loc,
            "当前扫描结果中未发现字节级完全一致的重复大文件。\n",
            "No byte-identical duplicate large files were found in this scan.\n",
        ));
        return out;
    }

    let item_by_abs: HashMap<&str, &LargeFileItem> =
        items.iter().map(|i| (i.abs_path.as_str(), i)).collect();
    let display_path = |abs: &str| -> String {
        item_by_abs
            .get(abs)
            .map(|it| it.path.clone())
            .unwrap_or_else(|| shorten_home(Path::new(abs)))
    };

    out.push_str(pick_for(
        loc,
        "| 组别 | 单个大小 | 建议保留（最新） | 冗余副本 | 可释放空间 |\n| --- | --- | --- | --- | --- |\n",
        "| Group | File Size | Keep (Newest) | Redundant Copies | Reclaimable |\n| --- | --- | --- | --- | --- |\n",
    ));

    for group in groups {
        let keep_disp = escape_markdown_cell(&display_path(&group.keep_path));
        let redundant_disp = group
            .redundant_paths
            .iter()
            .map(|p| format!("`{}`", escape_markdown_cell(&display_path(p))))
            .collect::<Vec<_>>()
            .join("<br>");
        out.push_str(&format!(
            "| #{} | {} | `{}` | {} | {} |\n",
            group.group_id,
            crate::format_size(group.size_bytes),
            keep_disp,
            redundant_disp,
            crate::format_size(group.reclaimable_bytes),
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::large_files::{LargeFileKind, scan_large_files_in_roots};
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        crate::update_verify::create_secure_temp_dir(prefix).expect("create temp dir")
    }

    fn write_bytes_with_mtime(path: &Path, bytes: &[u8], secs_after_epoch: u64) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(path)
            .expect("open test file");
        f.write_all(bytes).expect("write test bytes");
        f.flush().expect("flush");
        let ts = UNIX_EPOCH + Duration::from_secs(secs_after_epoch);
        f.set_modified(ts).expect("set modified time");
    }

    fn make_item_from_path(id: usize, path: &Path, size_bytes: u64) -> LargeFileItem {
        LargeFileItem {
            id,
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: shorten_home(path),
            abs_path: path.to_string_lossy().to_string(),
            kind: LargeFileKind::classify_extension(path),
            size_bytes,
            age_days: 1,
            age_label: "1d".into(),
            selected: false,
        }
    }

    #[test]
    fn same_name_and_length_do_not_reuse_an_earlier_scan_identity() {
        let root = make_temp_dir("dup-refresh");
        let a = root.join("a.bin");
        let b = root.join("b.bin");
        let new = root.join("new.bin");
        for path in [&a, &b, &new] {
            write_bytes_with_mtime(path, b"identical", 1_700_000_100);
        }
        let items = [make_item_from_path(1, &a, 9), make_item_from_path(2, &b, 9)];
        let identities = [&a, &b].map(|p| FileIdentity::from(&fs::metadata(p).expect("meta")));
        fs::rename(new, &b).expect("replace");
        assert!(detect_scanned_duplicates(items.iter().zip(identities)).is_empty());
        assert_eq!(detect_duplicate_large_files(&items).len(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn groups_identical_files_keeps_newest_and_calculates_reclaimable_bytes() {
        let base = make_temp_dir("appcycle-dup-newest");
        let payload = vec![0x5A_u8; 256 * 1024];

        let older = base.join("a_older.gguf");
        let oldest = base.join("sub/c_oldest.gguf");
        let newest = base.join("b_newest.gguf");
        let unique = base.join("unique.gguf");

        write_bytes_with_mtime(&oldest, &payload, 1_700_000_100);
        write_bytes_with_mtime(&older, &payload, 1_700_000_200);
        write_bytes_with_mtime(&newest, &payload, 1_700_000_300);
        write_bytes_with_mtime(&unique, &vec![0x3C_u8; 256 * 1024], 1_700_000_400);

        let items = vec![
            make_item_from_path(1, &older, 262_144),
            make_item_from_path(2, &oldest, 262_144),
            make_item_from_path(3, &newest, 262_144),
            make_item_from_path(4, &unique, 262_144),
        ];

        let groups = detect_duplicate_large_files(&items);
        assert_eq!(groups.len(), 1);
        let g = &groups[0];
        assert_eq!(g.group_id, 1);
        assert_eq!(g.size_bytes, 262_144);
        assert_eq!(g.keep_path, newest.to_string_lossy());
        assert_eq!(
            g.redundant_paths,
            vec![
                older.to_string_lossy().to_string(),
                oldest.to_string_lossy().to_string(),
            ]
        );
        assert_eq!(g.reclaimable_bytes, 262_144 * 2);
        assert_eq!(total_duplicate_reclaimable_bytes(&groups), 262_144 * 2);
        assert_eq!(all_redundant_paths(&groups), g.redundant_paths);

        // Equal mtime should fall back deterministically to lexicographical order.
        let tie_b = base.join("tie_b.bin");
        let tie_a = base.join("tie_a.bin");
        let small = vec![0x7E_u8; 32 * 1024];
        write_bytes_with_mtime(&tie_b, &small, 1_700_000_500);
        write_bytes_with_mtime(&tie_a, &small, 1_700_000_500);
        let tie_groups = detect_duplicate_large_files(&[
            make_item_from_path(1, &tie_b, 32_768),
            make_item_from_path(2, &tie_a, 32_768),
        ]);
        assert_eq!(tie_groups.len(), 1);
        assert_eq!(tie_groups[0].keep_path, tie_a.to_string_lossy());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn excludes_same_size_files_differing_in_head_middle_tail_or_unsampled_interior() {
        let base = make_temp_dir("appcycle-dup-diff");
        let len = 512 * 1024;
        let orig = vec![0x11_u8; len];

        let mut diff_head = orig.clone();
        diff_head[12] = 0x99;

        let mut diff_mid = orig.clone();
        diff_mid[len / 2] = 0x99;

        let mut diff_tail = orig.clone();
        diff_tail[len - 10] = 0x99;

        // Differs outside the 64 KiB head/mid/tail sample windows to verify Stage 2 byte-compare.
        let mut diff_unsampled = orig.clone();
        diff_unsampled[90 * 1024] = 0x99;

        let p_orig = base.join("orig.dmg");
        let p_head = base.join("head.dmg");
        let p_mid = base.join("mid.dmg");
        let p_tail = base.join("tail.dmg");
        let p_unsampled = base.join("unsampled.dmg");
        let p_dup = base.join("dup.dmg");

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1_700_000_000);
        write_bytes_with_mtime(&p_orig, &orig, now_secs - 10);
        write_bytes_with_mtime(&p_head, &diff_head, now_secs - 9);
        write_bytes_with_mtime(&p_mid, &diff_mid, now_secs - 8);
        write_bytes_with_mtime(&p_tail, &diff_tail, now_secs - 7);
        write_bytes_with_mtime(&p_unsampled, &diff_unsampled, now_secs - 6);
        write_bytes_with_mtime(&p_dup, &orig, now_secs - 5);

        assert!(!files_byte_equal(&p_orig, &p_unsampled).expect("byte compare"));
        assert!(files_byte_equal(&p_orig, &p_dup).expect("byte compare"));

        let report = scan_large_files_in_roots(std::slice::from_ref(&base), 1024, 50);
        assert_eq!(report.duplicate_groups.len(), 1);
        let group = &report.duplicate_groups[0];
        assert_eq!(group.keep_path, p_dup.to_string_lossy());
        assert_eq!(group.redundant_paths, vec![p_orig.to_string_lossy()]);

        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn external_hard_link_is_not_counted_as_reclaimable_space() {
        let base = make_temp_dir("appcycle-dup-external");
        let root = base.join("scan");
        let linked = root.join("linked.dmg");
        let external = base.join("outside.dmg");
        let older = root.join("older.dmg");
        let newest = root.join("newest.dmg");
        let payload = vec![0x5A_u8; 128 * 1024];
        write_bytes_with_mtime(&linked, &payload, 1_700_000_100);
        fs::hard_link(&linked, &external).expect("link outside the scan");
        write_bytes_with_mtime(&older, &payload, 1_700_000_200);

        let scan = || scan_large_files_in_roots(std::slice::from_ref(&root), 1024, 50);
        let pair = scan();
        assert_eq!(pair.items.len(), 2);
        assert!(pair.duplicate_groups.is_empty());

        // 两份独立副本仍按修改时间择新保留，多链接文件不会出现在自动勾选列表。
        write_bytes_with_mtime(&newest, &payload, 1_700_000_300);
        let mixed = scan();
        assert_eq!(mixed.items.len(), 3);
        assert_eq!(mixed.duplicate_groups.len(), 1);
        let group = &mixed.duplicate_groups[0];
        assert_eq!(group.keep_path, newest.to_string_lossy());
        assert_eq!(group.redundant_paths, vec![older.to_string_lossy()]);
        assert_eq!(group.reclaimable_bytes, group.size_bytes);

        fs::remove_file(external).expect("drop external link");
        let unlinked = scan();
        assert_eq!(unlinked.duplicate_groups.len(), 1);
        let group = &unlinked.duplicate_groups[0];
        assert_eq!(group.redundant_paths.len(), 2);
        assert_eq!(group.reclaimable_bytes, group.size_bytes * 2);
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn hard_links_sharing_inode_are_not_reported_as_duplicates() {
        let base = make_temp_dir("appcycle-dup-hardlink");
        let orig = base.join("model.gguf");
        let link = base.join("model-hardlink.gguf");
        write_bytes_with_mtime(&orig, &vec![0xAB_u8; 128 * 1024], 1_700_000_100);
        fs::hard_link(&orig, &link).expect("create hard link");

        let report = scan_large_files_in_roots(std::slice::from_ref(&base), 1024, 50);
        assert_eq!(report.items.len(), 2);
        assert!(
            report.duplicate_groups.is_empty(),
            "hard links share physical disk blocks and must not be flagged as duplicates"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn visible_duplicates_preserve_group_identity_and_hidden_keep_reference() {
        let keep = make_item_from_path(1, Path::new("/current/new.dmg"), 100);
        let old = make_item_from_path(2, Path::new("/cache/old.dmg"), 70);
        let hidden = make_item_from_path(3, Path::new("/other/copy.dmg"), 90);
        let group = DuplicateFileGroup {
            group_id: 7,
            size_bytes: 100,
            paths: vec![
                keep.abs_path.clone(),
                old.abs_path.clone(),
                hidden.abs_path.clone(),
            ],
            keep_path: keep.abs_path.clone(),
            redundant_paths: vec![old.abs_path.clone(), hidden.abs_path.clone()],
            reclaimable_bytes: 160,
        };
        let groups = [group];
        assert!(visible_duplicate_groups(&groups, &[]).is_empty());
        assert!(visible_duplicate_groups(&groups, std::slice::from_ref(&keep)).is_empty());
        let scoped = visible_duplicate_groups(&groups, std::slice::from_ref(&old));
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].group_id, 7);
        assert_eq!(scoped[0].keep_path, keep.abs_path);
        assert_eq!(
            scoped[0].paths,
            [keep.abs_path.clone(), old.abs_path.clone()]
        );
        assert_eq!(
            scoped[0].redundant_paths,
            std::slice::from_ref(&old.abs_path)
        );
        assert_eq!(scoped[0].reclaimable_bytes, 70);
        let all = [keep, old, hidden];
        assert_eq!(visible_duplicate_groups(&groups, &all), groups);
        for loc in [Locale::ZhHans, Locale::En] {
            let md = format_duplicate_groups_markdown(&all, &scoped, loc);
            assert!(md.contains("#7") && md.contains("/current/new.dmg"));
            assert!(md.contains("/cache/old.dmg") && !md.contains("/other/copy.dmg"));
            assert!(md.contains("70 B"));
        }
    }

    #[test]
    fn format_duplicate_markdown_supports_bilingual_output_and_pipe_escaping() {
        let group = DuplicateFileGroup {
            group_id: 1,
            size_bytes: 2 * 1024 * 1024,
            paths: vec![
                "/Users/demo/Downloads/a|new.dmg".into(),
                "/Users/demo/Desktop/a|old.dmg".into(),
            ],
            keep_path: "/Users/demo/Downloads/a|new.dmg".into(),
            redundant_paths: vec!["/Users/demo/Desktop/a|old.dmg".into()],
            reclaimable_bytes: 2 * 1024 * 1024,
        };
        let report = LargeFilesReport {
            roots: vec!["~/Downloads".into()],
            min_bytes: 1024 * 1024,
            scanned_files: 2,
            truncated: false,
            total_bytes: 4 * 1024 * 1024,
            items: vec![
                LargeFileItem {
                    id: 1,
                    name: "a|new.dmg".into(),
                    path: "~/Downloads/a|new.dmg".into(),
                    abs_path: "/Users/demo/Downloads/a|new.dmg".into(),
                    kind: LargeFileKind::DiskImage,
                    size_bytes: 2 * 1024 * 1024,
                    age_days: 0,
                    age_label: "Today".into(),
                    selected: false,
                },
                LargeFileItem {
                    id: 2,
                    name: "a|old.dmg".into(),
                    path: "~/Desktop/a|old.dmg".into(),
                    abs_path: "/Users/demo/Desktop/a|old.dmg".into(),
                    kind: LargeFileKind::DiskImage,
                    size_bytes: 2 * 1024 * 1024,
                    age_days: 5,
                    age_label: "5 days ago".into(),
                    selected: false,
                },
            ],
            duplicate_groups: vec![group],
        };

        let zh = format_duplicate_large_files_markdown(&report, Locale::ZhHans);
        assert!(zh.contains("# AppCycle 大文件重复副本清单"));
        assert!(zh.contains("重复组数：1"));
        assert!(zh.contains("冗余副本数：1"));
        assert!(zh.contains("| #1 |"));
        assert!(zh.contains("~/Downloads/a\\|new.dmg"));
        assert!(zh.contains("~/Desktop/a\\|old.dmg"));

        let en = format_duplicate_large_files_markdown(&report, Locale::En);
        assert!(en.contains("# AppCycle Duplicate Large Files Report"));
        assert!(en.contains("Duplicate groups: 1"));
        assert!(en.contains("Redundant copies: 1"));
        assert!(en.contains("~/Downloads/a\\|new.dmg"));
        assert!(en.contains("~/Desktop/a\\|old.dmg"));

        let empty_report = LargeFilesReport::default();
        assert!(
            format_duplicate_large_files_markdown(&empty_report, Locale::ZhHans)
                .contains("未发现字节级完全一致的重复大文件")
        );
        assert!(
            format_duplicate_large_files_markdown(&empty_report, Locale::En)
                .contains("No byte-identical duplicate large files")
        );
    }
}
