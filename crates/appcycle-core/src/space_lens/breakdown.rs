use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_utils::{allocated_file_bytes, escape_markdown_cell, expand_home, shorten_home};
use crate::i18n::{Locale, pick_for};
use crate::plist_safe::sanitize_terminal_text;

use super::{SpaceEntry, is_space_protected_path};

const MAX_NODES: usize = 80_000;
const MAX_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceEntryFilter {
    #[default]
    All,
    DirsOnly,
    FilesOnly,
    CleanableOnly,
}

impl SpaceEntryFilter {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::All => pick_for(loc, "全部", "All"),
            Self::DirsOnly => pick_for(loc, "仅目录", "Folders"),
            Self::FilesOnly => pick_for(loc, "仅文件", "Files"),
            Self::CleanableOnly => pick_for(loc, "仅可清理", "Cleanable"),
        }
    }
}

/// 按筛选模式过滤空间透视条目列表。
pub fn filter_space_entries(entries: &[SpaceEntry], filter: SpaceEntryFilter) -> Vec<SpaceEntry> {
    entries
        .iter()
        .filter(|entry| match filter {
            SpaceEntryFilter::All => true,
            SpaceEntryFilter::DirsOnly => entry.is_dir,
            SpaceEntryFilter::FilesOnly => !entry.is_dir,
            SpaceEntryFilter::CleanableOnly => !entry.protected,
        })
        .cloned()
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpaceCategory {
    Directory,
    ArchiveAndImage,
    AiModel,
    Media,
    ImageDesign,
    CodeAndDoc,
    Other,
}

impl SpaceCategory {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::Directory => pick_for(loc, "目录", "Folders"),
            Self::ArchiveAndImage => pick_for(loc, "镜像与压缩包", "Archives & Images"),
            Self::AiModel => pick_for(loc, "AI 模型", "AI Models"),
            Self::Media => pick_for(loc, "音视频", "Media"),
            Self::ImageDesign => pick_for(loc, "图片与设计", "Images & Design"),
            Self::CodeAndDoc => pick_for(loc, "文档与代码", "Docs & Code"),
            Self::Other => pick_for(loc, "其他文件", "Other"),
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Directory => 0x2563eb,
            Self::ArchiveAndImage => 0xf59e0b,
            Self::AiModel => 0x8b5cf6,
            Self::Media => 0xec4899,
            Self::ImageDesign => 0x10b981,
            Self::CodeAndDoc => 0x06b6d4,
            Self::Other => 0x64748b,
        }
    }
}

/// 根据文件名与目录属性识别所属空间占用类别。
pub fn classify_space_name(name: &str, is_dir: bool) -> SpaceCategory {
    if is_dir {
        return SpaceCategory::Directory;
    }
    let Some(ext) = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
    else {
        return SpaceCategory::Other;
    };
    match ext.as_str() {
        "dmg" | "pkg" | "iso" | "img" | "sparseimage" | "sparsebundle" | "zip" | "tar" | "gz"
        | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "xip" | "ipsw" | "vmdk" | "qcow2"
        | "ova" => SpaceCategory::ArchiveAndImage,
        "gguf" | "ggml" | "safetensors" | "ckpt" | "pt" | "pth" | "bin" | "onnx" | "mlmodel"
        | "mlpackage" | "tflite" | "h5" | "pb" | "llamafile" => SpaceCategory::AiModel,
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "flv" | "wmv" | "m2ts" | "mp3" | "wav"
        | "flac" | "aac" | "m4a" | "ogg" | "opus" | "aiff" | "wma" => SpaceCategory::Media,
        "png" | "jpg" | "jpeg" | "webp" | "heic" | "heif" | "gif" | "tiff" | "tif" | "bmp"
        | "raw" | "dng" | "psd" | "psb" | "ai" | "fig" | "sketch" | "svg" | "eps" | "ico"
        | "icns" | "exr" => SpaceCategory::ImageDesign,
        "pdf" | "md" | "markdown" | "txt" | "rtf" | "doc" | "docx" | "xls" | "xlsx" | "ppt"
        | "pptx" | "csv" | "tsv" | "json" | "jsonc" | "jsonl" | "yaml" | "yml" | "toml" | "xml"
        | "html" | "htm" | "css" | "scss" | "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs"
        | "py" | "go" | "java" | "kt" | "swift" | "c" | "cc" | "cpp" | "h" | "hpp" | "sh"
        | "zsh" | "bash" | "sql" | "lock" | "log" => SpaceCategory::CodeAndDoc,
        _ => SpaceCategory::Other,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceCategoryBucket {
    pub category: SpaceCategory,
    pub size_bytes: u64,
    pub count: usize,
    pub ratio: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpaceBreakdown {
    pub total_bytes: u64,
    pub buckets: Vec<SpaceCategoryBucket>,
}

/// 统计当前目录子项按类型聚类的总字节数、数量与占比（按 `size_bytes` 降序，忽略 0 字节桶）。
pub fn analyze_space_breakdown(entries: &[SpaceEntry]) -> SpaceBreakdown {
    let mut agg: HashMap<SpaceCategory, (u64, usize)> = HashMap::new();
    for entry in entries {
        if entry.size_bytes == 0 {
            continue;
        }
        let cat = classify_space_name(&entry.name, entry.is_dir);
        let slot = agg.entry(cat).or_insert((0, 0));
        slot.0 = slot.0.saturating_add(entry.size_bytes);
        slot.1 = slot.1.saturating_add(1);
    }
    let total_bytes: u64 = agg.values().map(|(sz, _)| *sz).sum();
    let denom = total_bytes.max(1) as f64;
    let mut buckets: Vec<SpaceCategoryBucket> = agg
        .into_iter()
        .filter(|(_, (sz, _))| *sz > 0)
        .map(|(category, (size_bytes, count))| SpaceCategoryBucket {
            category,
            size_bytes,
            count,
            ratio: (size_bytes as f64 / denom) as f32,
        })
        .collect();
    buckets.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.category.cmp(&b.category))
    });
    SpaceBreakdown {
        total_bytes,
        buckets,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceTopFile {
    pub name: String,
    pub rel_path: String,
    pub path: String,
    pub size_bytes: u64,
    pub protected: bool,
    pub category: SpaceCategory,
}

fn inspect_dir_entries(
    read_dir: std::fs::ReadDir,
    depth: usize,
    visited: &mut usize,
    stack: &mut Vec<(PathBuf, usize)>,
    heap: &mut BinaryHeap<(Reverse<u64>, PathBuf)>,
    limit: usize,
) -> bool {
    for entry in read_dir.flatten() {
        *visited = visited.saturating_add(1);
        if *visited > MAX_NODES {
            return false;
        }
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if depth < MAX_DEPTH {
                stack.push((path, depth + 1));
            }
        } else if meta.is_file() {
            let sz = allocated_file_bytes(&meta);
            if sz == 0 {
                continue;
            }
            // 堆顶为最应淘汰的一项：体积最小，同体积时路径字典序最大。
            let candidate = (Reverse(sz), path);
            if heap.len() < limit {
                heap.push(candidate);
            } else if let Some(mut worst) = heap.peek_mut()
                && candidate < *worst
            {
                *worst = candidate;
            }
        }
    }
    true
}

/// 在当前目录树下做严格有界的深层 Top N 单文件扫描（跳过符号链接，按物理分配大小降序）。
pub fn scan_dir_top_files(root_spec: &str, limit: usize) -> Result<Vec<SpaceTopFile>, String> {
    if root_spec.trim().is_empty() {
        return Err(match crate::i18n::current_locale() {
            Locale::ZhHans => "目录路径为空".to_string(),
            Locale::En => "Directory path is empty".to_string(),
        });
    }
    let root = expand_home(root_spec);
    if !root.is_dir() {
        return Err(match crate::i18n::current_locale() {
            Locale::ZhHans => format!("目录不存在或无法访问：{}", root_spec),
            Locale::En => format!("Directory does not exist or is inaccessible: {}", root_spec),
        });
    }
    let root_entries =
        std::fs::read_dir(&root).map_err(|e| match crate::i18n::current_locale() {
            Locale::ZhHans => format!("读取目录失败：{}", e),
            Locale::En => format!("Failed to read directory: {}", e),
        })?;
    if limit == 0 {
        return Ok(Vec::new());
    }

    let mut heap = BinaryHeap::new();
    let mut stack: Vec<(PathBuf, usize)> = Vec::new();
    let mut visited: usize = 0;

    if inspect_dir_entries(root_entries, 0, &mut visited, &mut stack, &mut heap, limit) {
        while let Some((dir_path, depth)) = stack.pop() {
            if visited >= MAX_NODES {
                break;
            }
            let Ok(rd) = std::fs::read_dir(&dir_path) else {
                continue;
            };
            if !inspect_dir_entries(rd, depth, &mut visited, &mut stack, &mut heap, limit) {
                break;
            }
        }
    }

    let files = heap
        .into_sorted_vec()
        .into_iter()
        .map(|(Reverse(size_bytes), path)| {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            let rel_path = path
                .strip_prefix(&root)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .to_string();
            let protected = is_space_protected_path(&path);
            let category = classify_space_name(&name, false);
            SpaceTopFile {
                name,
                rel_path,
                path: shorten_home(&path),
                size_bytes,
                protected,
                category,
            }
        })
        .collect();

    Ok(files)
}

/// 将已按物理占用排序的文件列表导出为双语 Markdown，保留路径和保护状态。
pub fn format_top_files_markdown(root: &str, files: &[SpaceTopFile], loc: Locale) -> String {
    use std::fmt::Write as _;

    let cell = |raw: &str| escape_markdown_cell(&sanitize_terminal_text(raw));
    let title = pick_for(loc, "空间透视 · 大文件排行", "Space Lens · Largest Files");
    let directory = pick_for(loc, "目录", "Directory");
    let mut out = format!("# {title}\n\n- {directory}: {}\n\n", cell(root));
    if files.is_empty() {
        out.push_str(pick_for(
            loc,
            "未找到非空文件。\n",
            "No files with allocated space.\n",
        ));
        return out;
    }
    out.push_str(pick_for(
        loc,
        "| # | 相对路径 | 类别 | 物理大小 | 受保护 |\n",
        "| # | Relative Path | Category | Physical Size | Protected |\n",
    ));
    out.push_str("| ---: | --- | --- | ---: | --- |\n");
    for (index, file) in files.iter().enumerate() {
        let protected = if file.protected {
            pick_for(loc, "是", "Yes")
        } else {
            pick_for(loc, "否", "No")
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {protected} |",
            index + 1,
            cell(&file.rel_path),
            file.category.label_for(loc),
            crate::format_size(file.size_bytes)
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(name: &str, is_dir: bool, size_bytes: u64, protected: bool) -> SpaceEntry {
        SpaceEntry {
            name: name.to_string(),
            path: format!("~/Downloads/{name}"),
            is_dir,
            size_bytes,
            ratio: 0.0,
            protected,
            color: 0x2563eb,
        }
    }

    #[test]
    fn classify_space_name_covers_categories_and_case() {
        assert_eq!(
            classify_space_name("Projects", true),
            SpaceCategory::Directory
        );
        assert_eq!(
            classify_space_name("Xcode.dmg", false),
            SpaceCategory::ArchiveAndImage
        );
        assert_eq!(
            classify_space_name("backup.tar.GZ", false),
            SpaceCategory::ArchiveAndImage
        );
        assert_eq!(
            classify_space_name("qwen-7b.GGUF", false),
            SpaceCategory::AiModel
        );
        assert_eq!(
            classify_space_name("weights.safetensors", false),
            SpaceCategory::AiModel
        );
        assert_eq!(classify_space_name("demo.mp4", false), SpaceCategory::Media);
        assert_eq!(
            classify_space_name("track.FLAC", false),
            SpaceCategory::Media
        );
        assert_eq!(
            classify_space_name("hero.psd", false),
            SpaceCategory::ImageDesign
        );
        assert_eq!(
            classify_space_name("icon.svg", false),
            SpaceCategory::ImageDesign
        );
        assert_eq!(
            classify_space_name("main.rs", false),
            SpaceCategory::CodeAndDoc
        );
        assert_eq!(
            classify_space_name("app.ts", false),
            SpaceCategory::CodeAndDoc
        );
        assert_eq!(
            classify_space_name("spec.pdf", false),
            SpaceCategory::CodeAndDoc
        );
        assert_eq!(
            classify_space_name("mystery.unknownext", false),
            SpaceCategory::Other
        );
        assert_eq!(classify_space_name("Makefile", false), SpaceCategory::Other);
    }

    #[test]
    fn filter_space_entries_handles_all_four_modes() {
        let entries = vec![
            mk_entry("dir_clean", true, 500, false),
            mk_entry("dir_prot", true, 400, true),
            mk_entry("file_clean.zip", false, 300, false),
            mk_entry("file_prot.key", false, 200, true),
        ];

        let all = filter_space_entries(&entries, SpaceEntryFilter::All);
        assert_eq!(all.len(), 4);

        let dirs = filter_space_entries(&entries, SpaceEntryFilter::DirsOnly);
        assert_eq!(
            dirs.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            vec!["dir_clean", "dir_prot"]
        );

        let files = filter_space_entries(&entries, SpaceEntryFilter::FilesOnly);
        assert_eq!(
            files.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            vec!["file_clean.zip", "file_prot.key"]
        );

        let cleanable = filter_space_entries(&entries, SpaceEntryFilter::CleanableOnly);
        assert_eq!(
            cleanable
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            vec!["dir_clean", "file_clean.zip"]
        );
    }

    #[test]
    fn analyze_space_breakdown_aggregates_sorts_and_ignores_zero_entries() {
        let entries = vec![
            mk_entry("zero.dmg", false, 0, false),
            mk_entry("model.gguf", false, 400, false),
            mk_entry("video.mp4", false, 200, false),
            mk_entry("audio.mp3", false, 100, false),
            mk_entry("build", true, 300, false),
        ];
        let bd = analyze_space_breakdown(&entries);
        assert_eq!(bd.total_bytes, 1000);
        assert_eq!(bd.buckets.len(), 3);
        assert_eq!(bd.buckets[0].category, SpaceCategory::AiModel);
        assert_eq!(bd.buckets[0].size_bytes, 400);
        assert_eq!(bd.buckets[0].count, 1);
        assert!((bd.buckets[0].ratio - 0.4).abs() < 1e-5);

        // Tie on size_bytes (300): higher count (Media=2) precedes Directory (count=1).
        assert_eq!(bd.buckets[1].category, SpaceCategory::Media);
        assert_eq!(bd.buckets[1].size_bytes, 300);
        assert_eq!(bd.buckets[1].count, 2);

        assert_eq!(bd.buckets[2].category, SpaceCategory::Directory);
        assert_eq!(bd.buckets[2].size_bytes, 300);
        assert_eq!(bd.buckets[2].count, 1);

        let ratio_sum: f32 = bd.buckets.iter().map(|b| b.ratio).sum();
        assert!((ratio_sum - 1.0).abs() < 1e-5);

        let empty = analyze_space_breakdown(&[]);
        assert_eq!(empty.total_bytes, 0);
        assert!(empty.buckets.is_empty());
    }

    #[test]
    fn top_files_break_size_ties_by_path_before_truncating() {
        let dir = crate::update_verify::create_secure_temp_dir("space-tie").expect("dir");
        let payload = vec![b'x'; 16 * 1024];
        for name in ["z.log", "c.log", "a.log", "b.log"] {
            std::fs::write(dir.join(name), &payload).expect("write");
        }
        let files = scan_dir_top_files(&dir.to_string_lossy(), 2).expect("scan");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].rel_path, "a.log");
        assert_eq!(files[1].rel_path, "b.log");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn top_files_report_escapes_paths_and_handles_empty_results() {
        let files = [SpaceTopFile {
            name: "a|b.log".into(),
            rel_path: "logs/a|b.log".into(),
            path: "~/logs/a|b.log".into(),
            size_bytes: 2048,
            protected: true,
            category: SpaceCategory::CodeAndDoc,
        }];
        let zh = format_top_files_markdown("~", &files, Locale::ZhHans);
        assert!(zh.contains("相对路径") && zh.contains("受保护"));
        let en = format_top_files_markdown("~", &files, Locale::En);
        assert!(en.contains("Relative Path") && en.contains("Protected"));
        for report in [zh, en] {
            assert!(report.contains("logs/a\\|b.log"));
            assert!(report.contains("2 KB"));
        }
        assert!(format_top_files_markdown("~", &[], Locale::En).contains("No files"));
    }

    #[test]
    fn scan_dir_top_files_sorts_truncates_and_skips_symlinks() {
        use std::os::unix::fs::symlink;

        let base = crate::update_verify::create_secure_temp_dir("appcycle-space-top-files")
            .expect("create temp dir");
        let sub = base.join("nested/deep");
        std::fs::create_dir_all(&sub).expect("create nested dir");

        let small = base.join("notes.md");
        let medium = base.join("nested/clip.mov");
        let large = sub.join("model.gguf");
        let zero = sub.join("empty.txt");
        // Use distinct 16KiB-multiple sizes so physical st_blocks differ reliably on APFS.
        std::fs::write(&small, vec![b'a'; 16 * 1024]).expect("write small");
        std::fs::write(&medium, vec![b'b'; 64 * 1024]).expect("write medium");
        std::fs::write(&large, vec![b'c'; 128 * 1024]).expect("write large");
        std::fs::write(&zero, b"").expect("write zero");

        // Symlinked file & symlinked outside dir should both be skipped.
        let outside = crate::update_verify::create_secure_temp_dir("appcycle-space-outside")
            .expect("create outside dir");
        let outside_big = outside.join("huge.iso");
        std::fs::write(&outside_big, vec![b'z'; 256 * 1024]).expect("write outside");
        symlink(&outside_big, base.join("link-file.iso")).expect("symlink file");
        symlink(&outside, base.join("link-dir")).expect("symlink dir");

        let top2 = scan_dir_top_files(&base.to_string_lossy(), 2).expect("scan top 2");
        assert_eq!(top2.len(), 2);
        assert_eq!(top2[0].name, "model.gguf");
        assert_eq!(top2[0].rel_path, "nested/deep/model.gguf");
        assert_eq!(top2[0].category, SpaceCategory::AiModel);
        assert_eq!(top2[1].name, "clip.mov");
        assert_eq!(top2[1].rel_path, "nested/clip.mov");
        assert_eq!(top2[1].category, SpaceCategory::Media);
        assert!(top2[0].size_bytes > top2[1].size_bytes);

        let top_all = scan_dir_top_files(&base.to_string_lossy(), 10).expect("scan top 10");
        assert_eq!(top_all.len(), 3);
        assert_eq!(top_all[2].name, "notes.md");
        assert_eq!(top_all[2].category, SpaceCategory::CodeAndDoc);

        let top0 = scan_dir_top_files(&base.to_string_lossy(), 0).expect("scan limit 0");
        assert!(top0.is_empty());

        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn scan_dir_top_files_errors_on_missing_or_empty_path() {
        assert!(scan_dir_top_files("", 10).is_err());
        assert!(scan_dir_top_files("   ", 10).is_err());
        assert!(scan_dir_top_files("/nonexistent_appcycle_space_lens_dir_12345", 10).is_err());
    }
}
