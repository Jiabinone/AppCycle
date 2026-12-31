//! Universal (arm64 + x86_64) Mach-O 分片明细透视、多维筛选排序与 Markdown 审计导出。

use std::cmp::Ordering;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::batch::UniversalSlimCandidate;
use super::inspect_universal_macho_slice_bytes;
use crate::fs_utils::{escape_markdown_cell, expand_home};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::format_size;
use crate::plist_safe::sanitize_terminal_text;

const MIN_SLIM_BINARY_BYTES: u64 = 32 * 1024;
const MAX_INSPECT_DEPTH: usize = 10;
const MAX_INSPECT_NODES: usize = 12_000;
pub const MAX_INSPECT_ENTRIES: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FatBinaryEntry {
    pub relative_path: String,
    pub file_bytes: u64,
    pub reclaim_bytes: u64,
    pub kept_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniversalBinaryBreakdown {
    pub app_path: String,
    pub total_fat_files: usize,
    pub total_universal_bytes: u64,
    pub total_reclaim_bytes: u64,
    pub truncated: bool,
    pub entries: Vec<FatBinaryEntry>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlimFilterMode {
    #[default]
    All,
    Eligible,
    Running,
    Blocked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlimSortMode {
    #[default]
    ReclaimDesc,
    TotalDesc,
    BinariesDesc,
    NameAsc,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlimFilterCounts {
    pub all: usize,
    pub eligible: usize,
    pub running: usize,
    pub blocked: usize,
}

fn validate_inspect_bundle(app_path: &Path) -> Result<std::path::PathBuf, String> {
    let resolved = expand_home(&app_path.to_string_lossy());
    let root_meta = std::fs::symlink_metadata(&resolved).map_err(|_| match current_locale() {
        Locale::ZhHans => format!("应用路径不存在：{}", resolved.display()),
        Locale::En => format!("App path does not exist: {}", resolved.display()),
    })?;
    if root_meta.file_type().is_symlink() {
        return Err(pick_for(
            current_locale(),
            "拒绝解析符号链接应用",
            "Refusing to inspect symbolic link app",
        )
        .into());
    }
    if !root_meta.is_dir() {
        return Err(match current_locale() {
            Locale::ZhHans => format!("应用路径不是目录：{}", resolved.display()),
            Locale::En => format!("App path is not a directory: {}", resolved.display()),
        });
    }
    let contents = resolved.join("Contents");
    let contents_meta = std::fs::symlink_metadata(&contents).ok();
    if !contents_meta.is_some_and(|m| !m.file_type().is_symlink() && m.is_dir()) {
        return Err(pick_for(
            current_locale(),
            "无效的 .app 结构（缺少 Contents 目录）",
            "Invalid .app bundle structure (missing Contents directory)",
        )
        .into());
    }
    Ok(resolved)
}

/// 安全遍历 `.app/Contents` 并逐文件解析 Universal (arm64 + x86_64) Fat Mach-O 分片明细。
/// 严格跳过符号链接，限制最大深度 10 与最大节点数 12,000，并按可释放字节降序返回 Top 40 明细。
pub fn inspect_app_universal_binaries(app_path: &Path) -> Result<UniversalBinaryBreakdown, String> {
    let resolved = validate_inspect_bundle(app_path)?;
    let contents = resolved.join("Contents");

    let mut total_fat_files = 0usize;
    let mut total_universal_bytes = 0u64;
    let mut total_reclaim_bytes = 0u64;
    let mut truncated = false;
    let mut visited_nodes = 0usize;
    let mut entries = Vec::new();

    let mut walker = walkdir::WalkDir::new(&contents)
        .follow_links(false)
        .max_depth(MAX_INSPECT_DEPTH + 1)
        .into_iter();

    while let Some(next) = walker.next() {
        let Ok(entry) = next else {
            continue;
        };
        if entry.depth() > MAX_INSPECT_DEPTH {
            truncated = true;
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            }
            continue;
        }
        visited_nodes = visited_nodes.saturating_add(1);
        if visited_nodes > MAX_INSPECT_NODES {
            truncated = true;
            break;
        }

        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() || meta.len() < MIN_SLIM_BINARY_BYTES {
            continue;
        }

        if let Some((file_bytes, reclaim_bytes)) = inspect_universal_macho_slice_bytes(path) {
            let relative_path = path
                .strip_prefix(&resolved)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.to_string_lossy().to_string());
            total_fat_files = total_fat_files.saturating_add(1);
            total_universal_bytes = total_universal_bytes.saturating_add(file_bytes);
            total_reclaim_bytes = total_reclaim_bytes.saturating_add(reclaim_bytes);
            entries.push(FatBinaryEntry {
                relative_path,
                file_bytes,
                reclaim_bytes,
                kept_bytes: file_bytes.saturating_sub(reclaim_bytes),
            });
        }
    }

    entries.sort_by(|a, b| {
        b.reclaim_bytes
            .cmp(&a.reclaim_bytes)
            .then_with(|| b.file_bytes.cmp(&a.file_bytes))
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });
    if entries.len() > MAX_INSPECT_ENTRIES {
        truncated = true;
        entries.truncate(MAX_INSPECT_ENTRIES);
    }

    Ok(UniversalBinaryBreakdown {
        app_path: resolved.to_string_lossy().to_string(),
        total_fat_files,
        total_universal_bytes,
        total_reclaim_bytes,
        truncated,
        entries,
    })
}

fn is_candidate_eligible(cand: &UniversalSlimCandidate, is_arm64: bool) -> bool {
    is_arm64 && cand.blocked_reason.is_none() && !cand.running
}

fn is_candidate_running_only(cand: &UniversalSlimCandidate) -> bool {
    cand.blocked_reason.is_none() && cand.running
}

fn is_candidate_blocked(cand: &UniversalSlimCandidate, is_arm64: bool) -> bool {
    cand.blocked_reason.is_some() || (!is_arm64 && !cand.running)
}

fn matches_filter(cand: &UniversalSlimCandidate, filter: SlimFilterMode, is_arm64: bool) -> bool {
    match filter {
        SlimFilterMode::All => true,
        SlimFilterMode::Eligible => is_candidate_eligible(cand, is_arm64),
        SlimFilterMode::Running => is_candidate_running_only(cand),
        SlimFilterMode::Blocked => is_candidate_blocked(cand, is_arm64),
    }
}

fn compare_candidates(
    a: &UniversalSlimCandidate,
    b: &UniversalSlimCandidate,
    sort: SlimSortMode,
) -> Ordering {
    match sort {
        SlimSortMode::ReclaimDesc => b
            .estimated_reclaim_bytes
            .cmp(&a.estimated_reclaim_bytes)
            .then_with(|| a.app_name.cmp(&b.app_name))
            .then_with(|| a.app_path.cmp(&b.app_path)),
        SlimSortMode::TotalDesc => b
            .total_universal_bytes
            .cmp(&a.total_universal_bytes)
            .then_with(|| b.estimated_reclaim_bytes.cmp(&a.estimated_reclaim_bytes))
            .then_with(|| a.app_name.cmp(&b.app_name))
            .then_with(|| a.app_path.cmp(&b.app_path)),
        SlimSortMode::BinariesDesc => b
            .binary_count
            .cmp(&a.binary_count)
            .then_with(|| b.estimated_reclaim_bytes.cmp(&a.estimated_reclaim_bytes))
            .then_with(|| a.app_name.cmp(&b.app_name))
            .then_with(|| a.app_path.cmp(&b.app_path)),
        SlimSortMode::NameAsc => a
            .app_name
            .to_lowercase()
            .cmp(&b.app_name.to_lowercase())
            .then_with(|| a.app_name.cmp(&b.app_name))
            .then_with(|| a.app_path.cmp(&b.app_path)),
    }
}

/// 统计各状态快筛胶囊计数（全部 / 可瘦身 / 运行中 / 受限）。
pub fn count_slim_filter_buckets(
    candidates: &[UniversalSlimCandidate],
    is_arm64: bool,
) -> SlimFilterCounts {
    let mut counts = SlimFilterCounts {
        all: candidates.len(),
        ..SlimFilterCounts::default()
    };
    for cand in candidates {
        if is_candidate_eligible(cand, is_arm64) {
            counts.eligible = counts.eligible.saturating_add(1);
        } else if is_candidate_running_only(cand) {
            counts.running = counts.running.saturating_add(1);
        } else if is_candidate_blocked(cand, is_arm64) {
            counts.blocked = counts.blocked.saturating_add(1);
        }
    }
    counts
}

/// 按状态快筛与排序维度返回候选项视图切片。
pub fn filter_and_sort_slim_candidates<'a>(
    candidates: &'a [UniversalSlimCandidate],
    filter: SlimFilterMode,
    sort: SlimSortMode,
    is_arm64: bool,
) -> Vec<&'a UniversalSlimCandidate> {
    let mut filtered: Vec<&'a UniversalSlimCandidate> = candidates
        .iter()
        .filter(|c| matches_filter(c, filter, is_arm64))
        .collect();
    filtered.sort_by(|a, b| compare_candidates(a, b, sort));
    filtered
}

fn md_cell(raw: &str) -> String {
    escape_markdown_cell(&sanitize_terminal_text(raw))
}

/// 生成单个 `.app` 的 Universal Mach-O 分片明细 Markdown 报告。
pub fn format_app_fat_breakdown_markdown(
    app_name: &str,
    breakdown: &UniversalBinaryBreakdown,
    loc: Locale,
) -> String {
    let mut out = String::new();
    let escaped_name = md_cell(app_name);
    let escaped_path = md_cell(&breakdown.app_path).replace('`', "'");
    match loc {
        Locale::ZhHans => {
            out.push_str(&format!(
                "# {} · Universal Mach-O 分片明细\n\n",
                escaped_name
            ));
            out.push_str(&format!("- 应用路径：`{}`\n", escaped_path));
            out.push_str(&format!(
                "- Fat 二进制总数：{}\n",
                breakdown.total_fat_files
            ));
            out.push_str(&format!(
                "- Universal 总体积：{} · 预计可释放 x86_64：{}\n\n",
                format_size(breakdown.total_universal_bytes),
                format_size(breakdown.total_reclaim_bytes)
            ));
        }
        Locale::En => {
            out.push_str(&format!(
                "# {} · Universal Mach-O Breakdown\n\n",
                escaped_name
            ));
            out.push_str(&format!("- App path: `{}`\n", escaped_path));
            out.push_str(&format!("- Fat binaries: {}\n", breakdown.total_fat_files));
            out.push_str(&format!(
                "- Total Universal size: {} · Est. reclaimable x86_64: {}\n\n",
                format_size(breakdown.total_universal_bytes),
                format_size(breakdown.total_reclaim_bytes)
            ));
        }
    }

    if breakdown.entries.is_empty() {
        out.push_str(pick_for(
            loc,
            "未检测到 >= 32 KB 的 Universal (arm64 + x86_64) Mach-O 文件。\n",
            "No Universal (arm64 + x86_64) Mach-O binaries >= 32 KB found.\n",
        ));
        return out;
    }

    out.push_str(pick_for(
        loc,
        "| # | Mach-O 相对路径 | 文件体积 | 可剥离 x86_64 | 保留 arm64 | 冗余占比 |\n| --- | --- | --- | --- | --- | --- |\n",
        "| # | Mach-O Relative Path | File Size | Reclaimable x86_64 | Kept arm64 | Reclaim % |\n| --- | --- | --- | --- | --- | --- |\n",
    ));

    for (idx, entry) in breakdown.entries.iter().enumerate() {
        let pct = if entry.file_bytes == 0 {
            0.0
        } else {
            (entry.reclaim_bytes as f64 / entry.file_bytes as f64) * 100.0
        };
        let rel = md_cell(&entry.relative_path).replace('`', "'");
        out.push_str(&format!(
            "| {} | `{}` | {} | {} | {} | {:.1}% |\n",
            idx + 1,
            rel,
            format_size(entry.file_bytes),
            format_size(entry.reclaim_bytes),
            format_size(entry.kept_bytes),
            pct,
        ));
    }

    if breakdown.truncated {
        match loc {
            Locale::ZhHans => out.push_str(&format!(
                "\n> 注：列表已截断，仅展示前 {} 项（总计 {} 个 Fat 文件或触发遍历上限）。\n",
                breakdown.entries.len(),
                breakdown.total_fat_files
            )),
            Locale::En => out.push_str(&format!(
                "\n> Note: List truncated to top {} entries ({} total Fat files or traversal limit reached).\n",
                breakdown.entries.len(),
                breakdown.total_fat_files
            )),
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_CPU_TYPE_X86_64: u32 = 0x0100_0007;
    const TEST_CPU_TYPE_ARM64: u32 = 0x0100_000C;

    fn build_fat_header(entries: &[(u32, u32, u64, u64)]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(8 + entries.len() * 20);
        buf.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        buf.extend_from_slice(&(entries.len() as u32).to_be_bytes());
        for &(cputype, cpusubtype, offset, size) in entries {
            buf.extend_from_slice(&cputype.to_be_bytes());
            buf.extend_from_slice(&cpusubtype.to_be_bytes());
            buf.extend_from_slice(&(offset as u32).to_be_bytes());
            buf.extend_from_slice(&(size as u32).to_be_bytes());
            buf.extend_from_slice(&14u32.to_be_bytes());
        }
        buf
    }

    fn write_fat_binary(path: &Path, arm64_size: u64, x86_size: u64) -> u64 {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        let hdr = build_fat_header(&[
            (TEST_CPU_TYPE_ARM64, 0, 16_384, arm64_size),
            (TEST_CPU_TYPE_X86_64, 3, 16_384 + arm64_size, x86_size),
        ]);
        let file_len = (16_384 + arm64_size + x86_size) as usize;
        let mut bytes = vec![0u8; file_len];
        bytes[..hdr.len()].copy_from_slice(&hdr);
        std::fs::write(path, &bytes).expect("write fat bin");
        file_len as u64
    }

    fn write_thin_binary(path: &Path, len: usize) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        let mut bytes = vec![0u8; len];
        bytes[..4].copy_from_slice(&[0xCF, 0xFA, 0xED, 0xFE]);
        std::fs::write(path, &bytes).expect("write thin bin");
    }

    fn mk_cand(
        name: &str,
        running: bool,
        blocked: Option<&str>,
        binaries: usize,
        total: u64,
        reclaim: u64,
    ) -> UniversalSlimCandidate {
        UniversalSlimCandidate {
            app_name: name.to_string(),
            bundle_id: format!("com.example.{}", name.to_lowercase()),
            version: "1.0.0".to_string(),
            app_path: format!("/Applications/{name}.app"),
            running,
            binary_count: binaries,
            total_universal_bytes: total,
            estimated_reclaim_bytes: reclaim,
            blocked_reason: blocked.map(str::to_string),
        }
    }

    #[test]
    fn inspect_app_universal_binaries_collects_sorts_and_skips_symlinks() {
        let dir =
            crate::update_verify::create_secure_temp_dir("appcycle-slim-inspect-1").expect("tmp");
        let app_dir = dir.join("Demo.app");
        let main_bin = app_dir.join("Contents/MacOS/Demo");
        let fw_bin = app_dir.join("Contents/Frameworks/CoreEngine.framework/CoreEngine");
        let thin_bin = app_dir.join("Contents/MacOS/HelperThin");
        let small_bin = app_dir.join("Contents/MacOS/TooSmall");

        let main_len = write_fat_binary(&main_bin, 32_768, 40_960);
        let fw_len = write_fat_binary(&fw_bin, 40_960, 81_920);
        write_thin_binary(&thin_bin, 40_960);
        write_fat_binary(&small_bin, 4_096, 8_192);

        #[cfg(unix)]
        {
            let link_bin = app_dir.join("Contents/MacOS/SymlinkedBin");
            std::os::unix::fs::symlink(&fw_bin, &link_bin).expect("symlink bin");
            let link_dir = app_dir.join("Contents/LinkedFrameworks");
            std::os::unix::fs::symlink(app_dir.join("Contents/Frameworks"), &link_dir)
                .expect("symlink dir");
        }

        let breakdown = inspect_app_universal_binaries(&app_dir).expect("inspect ok");
        assert_eq!(breakdown.total_fat_files, 2);
        assert_eq!(breakdown.total_universal_bytes, main_len + fw_len);
        assert_eq!(breakdown.total_reclaim_bytes, 81_920 + 40_960);
        assert!(!breakdown.truncated);
        assert_eq!(breakdown.entries.len(), 2);
        assert_eq!(
            breakdown.entries[0].relative_path,
            "Contents/Frameworks/CoreEngine.framework/CoreEngine"
        );
        assert_eq!(breakdown.entries[0].reclaim_bytes, 81_920);
        assert_eq!(breakdown.entries[0].kept_bytes, fw_len - 81_920);
        assert_eq!(breakdown.entries[1].relative_path, "Contents/MacOS/Demo");
        assert_eq!(breakdown.entries[1].reclaim_bytes, 40_960);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspect_app_universal_binaries_rejects_invalid_and_symlink_app_paths() {
        let dir =
            crate::update_verify::create_secure_temp_dir("appcycle-slim-inspect-err").expect("tmp");
        assert!(inspect_app_universal_binaries(&dir.join("Missing.app")).is_err());

        let no_contents = dir.join("Empty.app");
        std::fs::create_dir_all(&no_contents).expect("mkdir");
        assert!(inspect_app_universal_binaries(&no_contents).is_err());

        let valid_app = dir.join("Real.app");
        std::fs::create_dir_all(valid_app.join("Contents")).expect("mkdir");
        #[cfg(unix)]
        {
            let symlink_app = dir.join("Link.app");
            std::os::unix::fs::symlink(&valid_app, &symlink_app).expect("symlink app");
            assert!(inspect_app_universal_binaries(&symlink_app).is_err());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspect_app_universal_binaries_truncates_to_top_40_by_reclaim_bytes() {
        let dir =
            crate::update_verify::create_secure_temp_dir("appcycle-slim-inspect-cap").expect("tmp");
        let app_dir = dir.join("ManyBins.app");
        let mut expected_total_reclaim = 0u64;
        for idx in 1..=45usize {
            let x86 = (idx as u64) * 1024 + 20_480;
            expected_total_reclaim += x86;
            let bin = app_dir.join(format!("Contents/Frameworks/lib_{idx:02}.dylib"));
            write_fat_binary(&bin, 16_384, x86);
        }

        let breakdown = inspect_app_universal_binaries(&app_dir).expect("inspect ok");
        assert!(breakdown.truncated);
        assert_eq!(breakdown.total_fat_files, 45);
        assert_eq!(breakdown.total_reclaim_bytes, expected_total_reclaim);
        assert_eq!(breakdown.entries.len(), MAX_INSPECT_ENTRIES);
        assert_eq!(
            breakdown.entries[0].relative_path,
            "Contents/Frameworks/lib_45.dylib"
        );
        assert_eq!(
            breakdown.entries[39].relative_path,
            "Contents/Frameworks/lib_06.dylib"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn count_and_filter_slim_candidates_cover_all_buckets_and_arches() {
        let candidates = vec![
            mk_cand("ReadyA", false, None, 2, 100, 40),
            mk_cand("RunningB", true, None, 3, 200, 80),
            mk_cand("MasC", false, Some("App Store"), 1, 50, 20),
            mk_cand("RunningMasD", true, Some("Sandboxed"), 4, 300, 120),
        ];

        let arm_counts = count_slim_filter_buckets(&candidates, true);
        assert_eq!(
            arm_counts,
            SlimFilterCounts {
                all: 4,
                eligible: 1,
                running: 1,
                blocked: 2,
            }
        );

        let intel_counts = count_slim_filter_buckets(&candidates, false);
        assert_eq!(
            intel_counts,
            SlimFilterCounts {
                all: 4,
                eligible: 0,
                running: 1,
                blocked: 3,
            }
        );

        assert_eq!(
            filter_and_sort_slim_candidates(
                &candidates,
                SlimFilterMode::Eligible,
                SlimSortMode::ReclaimDesc,
                true
            )
            .iter()
            .map(|c| c.app_name.as_str())
            .collect::<Vec<_>>(),
            vec!["ReadyA"]
        );
        assert_eq!(
            filter_and_sort_slim_candidates(
                &candidates,
                SlimFilterMode::Running,
                SlimSortMode::ReclaimDesc,
                true
            )
            .iter()
            .map(|c| c.app_name.as_str())
            .collect::<Vec<_>>(),
            vec!["RunningB"]
        );
        assert_eq!(
            filter_and_sort_slim_candidates(
                &candidates,
                SlimFilterMode::Blocked,
                SlimSortMode::ReclaimDesc,
                true
            )
            .iter()
            .map(|c| c.app_name.as_str())
            .collect::<Vec<_>>(),
            vec!["RunningMasD", "MasC"]
        );
    }

    #[test]
    fn sort_slim_candidates_supports_all_four_modes() {
        let candidates = vec![
            mk_cand("zeta", false, None, 1, 500, 100),
            mk_cand("Alpha", false, None, 5, 200, 150),
            mk_cand("beta", false, None, 3, 900, 50),
        ];

        let by_reclaim: Vec<&str> = filter_and_sort_slim_candidates(
            &candidates,
            SlimFilterMode::All,
            SlimSortMode::ReclaimDesc,
            true,
        )
        .into_iter()
        .map(|c| c.app_name.as_str())
        .collect();
        assert_eq!(by_reclaim, vec!["Alpha", "zeta", "beta"]);

        let by_total: Vec<&str> = filter_and_sort_slim_candidates(
            &candidates,
            SlimFilterMode::All,
            SlimSortMode::TotalDesc,
            true,
        )
        .into_iter()
        .map(|c| c.app_name.as_str())
        .collect();
        assert_eq!(by_total, vec!["beta", "zeta", "Alpha"]);

        let by_bins: Vec<&str> = filter_and_sort_slim_candidates(
            &candidates,
            SlimFilterMode::All,
            SlimSortMode::BinariesDesc,
            true,
        )
        .into_iter()
        .map(|c| c.app_name.as_str())
        .collect();
        assert_eq!(by_bins, vec!["Alpha", "beta", "zeta"]);

        let by_name: Vec<&str> = filter_and_sort_slim_candidates(
            &candidates,
            SlimFilterMode::All,
            SlimSortMode::NameAsc,
            true,
        )
        .into_iter()
        .map(|c| c.app_name.as_str())
        .collect();
        assert_eq!(by_name, vec!["Alpha", "beta", "zeta"]);
    }

    #[test]
    fn format_app_fat_breakdown_markdown_is_bilingual_and_escaped() {
        let breakdown = UniversalBinaryBreakdown {
            app_path: "/Applications/Pipe|App`Demo.app".to_string(),
            total_fat_files: 42,
            total_universal_bytes: 100 * 1024 * 1024,
            total_reclaim_bytes: 45 * 1024 * 1024,
            truncated: true,
            entries: vec![FatBinaryEntry {
                relative_path: "Contents/MacOS/Pipe|Bin\nLine2".to_string(),
                file_bytes: 80 * 1024 * 1024,
                reclaim_bytes: 40 * 1024 * 1024,
                kept_bytes: 40 * 1024 * 1024,
            }],
        };

        let zh = format_app_fat_breakdown_markdown("Demo | App", &breakdown, Locale::ZhHans);
        assert!(zh.contains("Demo \\| App"));
        assert!(zh.contains("Contents/MacOS/Pipe\\|Bin Line2"));
        assert!(zh.contains("50.0%"));
        assert!(zh.contains("已截断"));

        let en = format_app_fat_breakdown_markdown("Demo | App", &breakdown, Locale::En);
        assert!(en.contains("Universal Mach-O Breakdown"));
        assert!(en.contains("List truncated"));
        assert!(!en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));

        let empty = UniversalBinaryBreakdown {
            app_path: "/Applications/Empty.app".to_string(),
            total_fat_files: 0,
            total_universal_bytes: 0,
            total_reclaim_bytes: 0,
            truncated: false,
            entries: Vec::new(),
        };
        let empty_en = format_app_fat_breakdown_markdown("Empty", &empty, Locale::En);
        assert!(empty_en.contains("No Universal (arm64 + x86_64) Mach-O binaries"));
    }
}
