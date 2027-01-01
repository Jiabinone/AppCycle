use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use walkdir::{DirEntry, WalkDir};

use crate::fs_utils::{allocated_file_bytes, home_dir, shorten_home};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::space_lens::is_space_protected_path;
use crate::trash::is_protected_system_location;

pub mod duplicates;
pub mod filter;
pub mod folders;
mod removal;
pub mod report;

pub use removal::{LargeFileIdentities, remove_large_files, scan_large_files_for_removal};

const MAX_SCAN_DEPTH: usize = 10;
const MAX_VISITED_ENTRIES: usize = 120_000;

const DEFAULT_ROOT_NAMES: &[&str] = &[
    "Downloads",
    "Desktop",
    "Documents",
    "Movies",
    "Pictures",
    "Music",
];

const SKIPPED_DIR_NAMES: &[&str] = &[
    "library",
    "node_modules",
    "target",
    "build",
    "dist",
    "__pycache__",
    "venv",
    "pods",
    "deriveddata",
];

const BUNDLE_EXTENSIONS: &[&str] = &[
    ".app",
    ".framework",
    ".xcarchive",
    ".bundle",
    ".kext",
    ".dext",
    ".plugin",
    ".photoslibrary",
    ".photolibrary",
    ".musiclibrary",
    ".tvlibrary",
    ".imovielibrary",
    ".fcpbundle",
    ".logicx",
    ".band",
    ".vmwarevm",
    ".pvm",
    ".utm",
    ".sparsebundle",
    ".lrlibrary",
    ".aplibrary",
];

fn is_opaque_bundle_or_descendant(path: &Path) -> bool {
    path.ancestors().any(|anc| {
        anc.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| {
                let lower = name.to_ascii_lowercase();
                BUNDLE_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
            })
    })
}

fn is_inside_opaque_bundle(path: &Path) -> bool {
    path.parent().is_some_and(is_opaque_bundle_or_descendant)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LargeFileKind {
    Video,
    Archive,
    DiskImage,
    Audio,
    Document,
    AiModel,
    Other,
}

impl LargeFileKind {
    pub fn label_for(self, loc: Locale) -> &'static str {
        match self {
            Self::Video => pick_for(loc, "视频", "Video"),
            Self::Archive => pick_for(loc, "压缩包", "Archive"),
            Self::DiskImage => pick_for(loc, "镜像与安装包", "Disk Image"),
            Self::Audio => pick_for(loc, "音频", "Audio"),
            Self::Document => pick_for(loc, "文档", "Document"),
            Self::AiModel => pick_for(loc, "模型权重", "AI Model"),
            Self::Other => pick_for(loc, "其他", "Other"),
        }
    }

    pub fn label(self) -> &'static str {
        self.label_for(current_locale())
    }

    pub fn classify_extension(path: &Path) -> Self {
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return Self::Other;
        };
        match ext.to_ascii_lowercase().as_str() {
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "wmv" | "flv" | "ts" | "m2ts"
            | "mpg" | "mpeg" | "3gp" | "ogv" => Self::Video,
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "lz4" | "cab"
            | "jar" | "war" | "cbz" | "cbr" => Self::Archive,
            "dmg" | "iso" | "img" | "pkg" | "sparseimage" | "sparsebundle" | "cdr" | "vmdk"
            | "vdi" | "qcow2" | "vhd" | "vhdx" | "ova" | "ovf" | "toast" | "ipsw" => {
                Self::DiskImage
            }
            "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "opus" | "aiff" | "aif" | "alac"
            | "wma" | "mka" | "caf" | "mid" | "midi" => Self::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "key" | "pages"
            | "numbers" | "epub" | "mobi" | "rtf" | "odt" | "ods" | "odp" | "csv" | "txt"
            | "md" => Self::Document,
            "gguf" | "safetensors" | "onnx" | "ckpt" | "pt" | "pth" | "mlmodel" | "mlx"
            | "ggml" => Self::AiModel,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LargeFileItem {
    pub id: usize,
    pub name: String,
    pub path: String,
    pub abs_path: String,
    pub kind: LargeFileKind,
    pub size_bytes: u64,
    pub age_days: u32,
    pub age_label: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LargeFilesReport {
    pub roots: Vec<String>,
    pub min_bytes: u64,
    pub scanned_files: usize,
    pub truncated: bool,
    pub total_bytes: u64,
    pub items: Vec<LargeFileItem>,
    #[serde(default)]
    pub duplicate_groups: Vec<duplicates::DuplicateFileGroup>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LargeFileRemoveReport {
    pub removed: usize,
    pub reclaimed_bytes: u64,
    pub errors: Vec<String>,
}

pub fn default_large_file_roots() -> Vec<PathBuf> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    DEFAULT_ROOT_NAMES
        .iter()
        .map(|name| home.join(name))
        .filter(|path| {
            path.canonicalize()
                .is_ok_and(|real| personal_scan_root(path, &real, &home))
        })
        .collect()
}

/// 仅允许默认的个人文件夹作为扫描起点。不得将这一判断用于移除目标。
fn personal_scan_root(dir: &Path, canon: &Path, home: &Path) -> bool {
    let Some(name) = dir.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if !home.is_absolute()
        || dir.parent() != Some(home)
        || !DEFAULT_ROOT_NAMES.contains(&name)
        || dir
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        || is_protected_system_location(home)
        || is_protected_system_location(dir)
        || is_protected_system_location(canon)
        || is_opaque_bundle_or_descendant(canon)
        || !std::fs::symlink_metadata(home).is_ok_and(|m| m.is_dir())
        || !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir())
    {
        return false;
    }
    home.canonicalize()
        .is_ok_and(|real| !is_protected_system_location(&real) && canon == real.join(name))
}

fn should_skip_dir_name(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if SKIPPED_DIR_NAMES.contains(&lower.as_str()) {
        return true;
    }
    BUNDLE_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

fn should_enter_entry(entry: &DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if entry.file_type().is_symlink() {
        return false;
    }
    let path = entry.path();
    if entry.file_type().is_dir() {
        if let Some(name) = entry.file_name().to_str()
            && should_skip_dir_name(name)
        {
            return false;
        }
        return !is_space_protected_path(path);
    }
    !is_space_protected_path(path)
}

fn age_from_metadata(meta: &std::fs::Metadata, loc: Locale) -> (u32, String) {
    let Ok(modified) = meta.modified() else {
        return (0, pick_for(loc, "未知", "Unknown").to_string());
    };
    let secs = SystemTime::now()
        .duration_since(modified)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as u32;
    let label = match (loc, days) {
        (Locale::ZhHans, 0) => "今天".to_string(),
        (Locale::ZhHans, 1) => "昨天".to_string(),
        (Locale::ZhHans, 2..30) => format!("{days} 天前"),
        (Locale::ZhHans, 30..365) => format!("{} 个月前", days / 30),
        (Locale::ZhHans, _) => format!("{} 年前", days / 365),
        (Locale::En, 0) => "Today".to_string(),
        (Locale::En, 1) => "Yesterday".to_string(),
        (Locale::En, 2..30) => format!("{days} days ago"),
        (Locale::En, 30..365) => match days / 30 {
            1 => "1 month ago".to_string(),
            m => format!("{m} months ago"),
        },
        (Locale::En, _) => match days / 365 {
            1 => "1 year ago".to_string(),
            y => format!("{y} years ago"),
        },
    };
    (days, label)
}

pub fn scan_large_files_in_roots(
    roots: &[PathBuf],
    min_bytes: u64,
    limit: usize,
) -> LargeFilesReport {
    scan_matching_roots(roots, min_bytes, limit, &Default::default())
}

fn scan_matching_roots(
    roots: &[PathBuf],
    min_bytes: u64,
    limit: usize,
    query: &filter::LargeFileQueryFilter,
) -> LargeFilesReport {
    scan_with_identities(roots, min_bytes, limit, query).0
}

fn scan_with_identities(
    roots: &[PathBuf],
    min_bytes: u64,
    limit: usize,
    query: &filter::LargeFileQueryFilter,
) -> (LargeFilesReport, Vec<duplicates::FileIdentity>) {
    let loc = current_locale();
    let effective_limit = limit.max(1);
    let report_roots: Vec<String> = roots.iter().map(|r| shorten_home(r)).collect();

    let mut visited = 0usize;
    let mut scanned_files = 0usize;
    let mut truncated = false;
    let mut seen_paths = HashSet::<PathBuf>::new();
    let mut scanned = Vec::new();

    for root in roots {
        if visited >= MAX_VISITED_ENTRIES {
            truncated = true;
            break;
        }
        let normalized: PathBuf = root.components().collect();
        let root = normalized.as_path();
        let Ok(root_meta) = std::fs::symlink_metadata(root) else {
            continue;
        };
        if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
            continue;
        }
        // 根目录不经过子目录过滤，需单独排除图库、应用包及其内部目录。
        let Ok(canon_root) = root.canonicalize() else {
            continue;
        };
        if is_opaque_bundle_or_descendant(&canon_root) {
            continue;
        }

        let walker = WalkDir::new(root)
            .follow_links(false)
            .follow_root_links(false)
            .max_depth(MAX_SCAN_DEPTH)
            .into_iter()
            .filter_entry(should_enter_entry);

        for entry in walker.flatten() {
            if visited >= MAX_VISITED_ENTRIES {
                truncated = true;
                break;
            }
            visited += 1;

            if entry.depth() == 0 || entry.file_type().is_symlink() || !entry.file_type().is_file()
            {
                continue;
            }

            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_file() {
                continue;
            }

            scanned_files += 1;
            let size_bytes = allocated_file_bytes(&meta);
            if size_bytes < min_bytes.max(1) {
                continue;
            }

            let dedup_key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            if !seen_paths.insert(dedup_key) {
                continue;
            }

            let (age_days, age_label) = age_from_metadata(&meta, loc);
            let kind = LargeFileKind::classify_extension(path);
            if !query.matches_metadata(kind, age_days) {
                continue;
            }
            // 操作入口以字符串保存路径，不能把有损转换后的名字当成另一个真实文件。
            let Some(abs_path) = path.to_str() else {
                continue;
            };
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(abs_path);

            let item = LargeFileItem {
                id: 0,
                name: name.to_owned(),
                path: shorten_home(path),
                abs_path: abs_path.to_owned(),
                kind,
                size_bytes,
                age_days,
                age_label,
                selected: false,
            };
            scanned.push((item, duplicates::FileIdentity::from(&meta)));
        }
    }

    scanned.sort_by(|(a, _), (b, _)| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| b.age_days.cmp(&a.age_days))
            .then_with(|| a.abs_path.cmp(&b.abs_path))
    });

    if scanned.len() > effective_limit {
        truncated = true;
        scanned.truncate(effective_limit);
    }

    let (mut items, identities): (Vec<_>, Vec<_>) = scanned.into_iter().unzip();
    let mut total_bytes = 0u64;
    let mut seen_objects = HashSet::new();
    for (idx, (item, identity)) in items.iter_mut().zip(&identities).enumerate() {
        item.id = idx + 1;
        let bytes = identity.account(&mut seen_objects, item.size_bytes);
        total_bytes = total_bytes.saturating_add(bytes);
    }

    let duplicate_groups =
        duplicates::detect_scanned_duplicates(items.iter().zip(identities.iter().copied()));

    let report = LargeFilesReport {
        roots: report_roots,
        min_bytes,
        scanned_files,
        truncated,
        total_bytes,
        items,
        duplicate_groups,
    };
    (report, identities)
}

pub fn scan_large_files(min_mb: u64, limit: usize) -> LargeFilesReport {
    scan_large_files_in_roots(
        &default_large_file_roots(),
        min_mb.saturating_mul(1024 * 1024),
        limit,
    )
}

/// 扫描用户显式选择的自定义目录中的大文件（允许根目录本身为隐藏目录如 `~/.ollama`，
/// 严格拒绝不存在、非目录、符号链接或受保护系统/隐私目录）。
pub fn scan_large_files_in_custom_dir(
    dir: &Path,
    min_mb: u64,
    limit: usize,
) -> Result<LargeFilesReport, String> {
    filter::scan_matching_large_files(Some(dir), min_mb, limit, &Default::default())
}

fn validate_custom_dir(dir: &Path) -> Result<(), String> {
    // 末尾斜杠或 /. 会令系统在读取元数据前先解析目录链接。
    let normalized: PathBuf = dir.components().collect();
    let dir = normalized.as_path();
    let loc = current_locale();
    let display = shorten_home(dir);
    let err = |zh: &'static str, en: &'static str| format!("{}: {display}", pick_for(loc, zh, en));
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        format!(
            "{}: {display} ({e})",
            pick_for(
                loc,
                "目录不存在或无法访问",
                "Directory does not exist or is inaccessible"
            )
        )
    })?;
    if meta.file_type().is_symlink() {
        return Err(err(
            "拒绝扫描符号链接目录",
            "Refusing to scan symbolic link directory",
        ));
    }
    if !meta.is_dir() {
        return Err(err("所选路径不是目录", "Selected path is not a directory"));
    }
    let canon = dir.canonicalize().map_err(|e| {
        format!(
            "{}: {display} ({e})",
            pick_for(loc, "无法解析目录路径", "Cannot resolve directory path")
        )
    })?;
    let protected = is_space_protected_path(dir) || is_space_protected_path(&canon);
    if is_opaque_bundle_or_descendant(&canon)
        || (protected && !home_dir().is_some_and(|home| personal_scan_root(dir, &canon, &home)))
    {
        return Err(err(
            "受保护的系统或敏感隐私目录，拒绝扫描",
            "Protected system or sensitive privacy directory; scan denied",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn make_temp_dir(prefix: &str) -> PathBuf {
        crate::update_verify::create_secure_temp_dir(prefix).expect("create temp dir")
    }

    fn write_sized_file(path: &Path, size: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        let data = vec![b'x'; size];
        fs::write(path, data).expect("write test file");
    }

    #[test]
    fn classify_extension_and_bilingual_labels() {
        let cases = [
            ("/tmp/movie.MP4", LargeFileKind::Video),
            ("/tmp/clip.mkv", LargeFileKind::Video),
            ("/tmp/backup.tar.gz", LargeFileKind::Archive),
            ("/tmp/archive.ZIP", LargeFileKind::Archive),
            ("/tmp/installer.dmg", LargeFileKind::DiskImage),
            ("/tmp/os.ISO", LargeFileKind::DiskImage),
            ("/tmp/track.flac", LargeFileKind::Audio),
            ("/tmp/report.PDF", LargeFileKind::Document),
            ("/tmp/llama.GGUF", LargeFileKind::AiModel),
            ("/tmp/weights.safetensors", LargeFileKind::AiModel),
            ("/tmp/model.onnx", LargeFileKind::AiModel),
            ("/tmp/sd.ckpt", LargeFileKind::AiModel),
            ("/tmp/net.pt", LargeFileKind::AiModel),
            ("/tmp/net.pth", LargeFileKind::AiModel),
            ("/tmp/vision.mlmodel", LargeFileKind::AiModel),
            ("/tmp/qwen.mlx", LargeFileKind::AiModel),
            ("/tmp/legacy.ggml", LargeFileKind::AiModel),
            ("/tmp/no_ext", LargeFileKind::Other),
            ("/tmp/blob.bin", LargeFileKind::Other),
        ];
        for (p, expected) in cases {
            assert_eq!(LargeFileKind::classify_extension(Path::new(p)), expected);
        }

        for kind in [
            LargeFileKind::Video,
            LargeFileKind::Archive,
            LargeFileKind::DiskImage,
            LargeFileKind::Audio,
            LargeFileKind::Document,
            LargeFileKind::AiModel,
            LargeFileKind::Other,
        ] {
            let zh = kind.label_for(Locale::ZhHans);
            let en = kind.label_for(Locale::En);
            assert!(!zh.is_empty() && !en.is_empty() && zh != en);
        }
        assert_eq!(LargeFileKind::AiModel.label_for(Locale::ZhHans), "模型权重");
        assert_eq!(LargeFileKind::AiModel.label_for(Locale::En), "AI Model");
    }

    #[test]
    fn scan_sorts_deduplicates_filters_and_truncates() {
        let base = make_temp_dir("appcycle-lf-scan");
        write_sized_file(&base.join("empty.txt"), 0);
        write_sized_file(&base.join("small.txt"), 2048);
        write_sized_file(&base.join("medium.zip"), 16_384);
        write_sized_file(&base.join("large.mp4"), 40_960);
        write_sized_file(&base.join("sub/huge.dmg"), 65_536);

        // Pass the same root twice to verify deduplication.
        let report = scan_large_files_in_roots(&[base.clone(), base.clone()], 8192, 2);
        assert_eq!(report.items.len(), 2);
        assert!(report.truncated);
        assert_eq!(report.min_bytes, 8192);
        assert_eq!(report.items[0].id, 1);
        assert_eq!(report.items[1].id, 2);
        assert_eq!(report.items[0].name, "huge.dmg");
        assert_eq!(report.items[0].kind, LargeFileKind::DiskImage);
        assert_eq!(report.items[1].name, "large.mp4");
        assert_eq!(report.items[1].kind, LargeFileKind::Video);
        assert!(report.items[0].size_bytes >= report.items[1].size_bytes);
        assert_eq!(
            report.total_bytes,
            report.items[0].size_bytes + report.items[1].size_bytes
        );
        assert!(report.items.iter().all(|it| !it.selected));
        assert!(report.items.iter().all(|it| !it.age_label.is_empty()));

        // min_bytes == 0 should include all non-empty files and exclude 0-byte files.
        let all_report = scan_large_files_in_roots(std::slice::from_ref(&base), 0, 20);
        assert_eq!(all_report.items.len(), 4);
        assert!(!all_report.truncated);
        assert!(all_report.items.iter().all(|it| it.name != "empty.txt"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn scan_prunes_hidden_build_bundle_and_symlink_entries() {
        let base = make_temp_dir("appcycle-lf-prune");
        let outside = make_temp_dir("appcycle-lf-outside");

        write_sized_file(&base.join("keep/real.mp4"), 24_576);
        write_sized_file(&base.join(".Trash/trashed.mp4"), 32_768);
        write_sized_file(&base.join(".git/objects/pack.bin"), 32_768);
        write_sized_file(&base.join("Library/Caches/cache.bin"), 32_768);
        write_sized_file(&base.join("node_modules/pkg/index.js"), 32_768);
        write_sized_file(&base.join("target/debug/app"), 32_768);
        write_sized_file(&base.join("build/out.bin"), 32_768);
        write_sized_file(&base.join("dist/bundle.js"), 32_768);
        write_sized_file(&base.join("__pycache__/mod.pyc"), 32_768);
        write_sized_file(&base.join("venv/lib.bin"), 32_768);
        write_sized_file(&base.join("Pods/pod.bin"), 32_768);
        write_sized_file(&base.join("DerivedData/index.bin"), 32_768);
        write_sized_file(&base.join("Demo.app/Contents/MacOS/Demo"), 32_768);
        write_sized_file(&base.join("Core.framework/Versions/A/Core"), 32_768);
        write_sized_file(&base.join("Release.xcarchive/Products/bin"), 32_768);

        let outside_file = outside.join("secret.mp4");
        write_sized_file(&outside_file, 65_536);
        symlink(&outside_file, base.join("link_file.mp4")).expect("symlink file");
        symlink(&outside, base.join("link_dir")).expect("symlink dir");

        let report = scan_large_files_in_roots(std::slice::from_ref(&base), 4096, 50);
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].name, "real.mp4");

        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn remove_large_files_enforces_confinement_symlink_dir_and_protected_refusal() {
        let allowed = make_temp_dir("appcycle-lf-allowed");
        let outside = make_temp_dir("appcycle-lf-outside-rm");

        let inside_file = allowed.join("inside.bin");
        let outside_file = outside.join("outside.bin");
        let sub_dir = allowed.join("subdir");
        write_sized_file(&inside_file, 16_384);
        write_sized_file(&outside_file, 16_384);
        fs::create_dir_all(&sub_dir).expect("create subdir");

        let sym_inside = allowed.join("sym_to_inside.bin");
        symlink(&inside_file, &sym_inside).expect("symlink inside");

        let targets = vec![
            outside_file.to_string_lossy().to_string(),
            sym_inside.to_string_lossy().to_string(),
            sub_dir.to_string_lossy().to_string(),
            "/etc/hosts".to_string(),
        ];

        let rep = remove_large_files(&targets, std::slice::from_ref(&allowed), false);
        assert_eq!(rep.removed, 0);
        assert_eq!(rep.reclaimed_bytes, 0);
        assert_eq!(rep.errors.len(), 4);
        assert!(outside_file.exists());
        assert!(inside_file.exists());
        assert!(fs::symlink_metadata(&sym_inside).is_ok());
        assert!(sub_dir.exists());

        // Empty allowed_roots must also refuse removal.
        let rep_empty =
            remove_large_files(&[inside_file.to_string_lossy().to_string()], &[], false);
        assert_eq!(rep_empty.removed, 0);
        assert_eq!(rep_empty.errors.len(), 1);
        assert!(inside_file.exists());

        let _ = fs::remove_dir_all(&allowed);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn remove_large_files_deletes_confined_regular_file_permanently() {
        let allowed = make_temp_dir("appcycle-lf-rm-ok");
        let target = allowed.join("nested/delete_me.dmg");
        write_sized_file(&target, 32_768);

        let rep = remove_large_files(
            &[target.to_string_lossy().to_string()],
            std::slice::from_ref(&allowed),
            false,
        );
        assert_eq!(rep.removed, 1);
        assert!(rep.reclaimed_bytes >= 32_768);
        assert!(rep.errors.is_empty());
        assert!(!target.exists());

        let _ = fs::remove_dir_all(&allowed);
    }

    #[test]
    fn skips_and_refuses_files_inside_macos_media_library_bundles() {
        let root = make_temp_dir("appcycle-lf-photos-bundle");
        let sqlite = root.join("Photos Library.photoslibrary/database/Photos.sqlite");
        let orig = root.join("Photos Library.photoslibrary/originals/A/clip.mov");
        let normal = root.join("normal_clip.mov");
        write_sized_file(&sqlite, 16_384);
        write_sized_file(&orig, 16_384);
        write_sized_file(&normal, 16_384);

        let scan = scan_large_files_in_roots(std::slice::from_ref(&root), 4_096, 50);
        assert_eq!(scan.items.len(), 1);
        assert_eq!(scan.items[0].name, "normal_clip.mov");

        let library = root.join("Photos Library.photoslibrary");
        assert!(scan_large_files_in_custom_dir(&library, 0, 50).is_err());
        assert!(scan_large_files_in_custom_dir(&library.join("originals"), 0, 50).is_err());
        let direct = scan_large_files_in_roots(&[library], 0, 50);
        assert!(direct.items.is_empty());

        let rm = remove_large_files(
            &[sqlite.to_string_lossy().to_string()],
            std::slice::from_ref(&root),
            false,
        );
        assert_eq!(rm.removed, 0);
        assert_eq!(rm.errors.len(), 1);
        assert!(sqlite.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn personal_scan_roots_are_real_direct_children_of_the_given_home() {
        let base = make_temp_dir("personal-scan");
        let home = base.join("home");
        let outside = base.join("elsewhere/Documents");
        fs::create_dir_all(&outside).expect("outside");
        for name in DEFAULT_ROOT_NAMES {
            let child = home.join(name);
            fs::create_dir_all(&child).expect("personal folder");
            let canon = child.canonicalize().expect("canonical");
            assert!(personal_scan_root(&child, &canon, &home));
            assert!(!personal_scan_root(&child, &outside, &home));
        }
        for not_root in [
            home.clone(),
            outside.clone(),
            home.join("Library"),
            home.join(".ssh"),
            home.join("Downloads/../Documents"),
            home.join("Projects/Documents"),
        ] {
            fs::create_dir_all(&not_root).expect("fixture");
            let canon = not_root.canonicalize().expect("canonical");
            assert!(!personal_scan_root(&not_root, &canon, &home));
        }
        let linked_home = base.join("linked");
        symlink(&home, &linked_home).expect("home link");
        let docs = linked_home.join("Documents");
        let canon = docs.canonicalize().expect("target");
        assert!(!personal_scan_root(&docs, &canon, &linked_home));
        let desktop = home.join("Desktop");
        fs::remove_dir(&desktop).expect("empty");
        symlink(&outside, &desktop).expect("redirect");
        let target = desktop.canonicalize().expect("target");
        assert!(!personal_scan_root(&desktop, &target, &home));
        assert!(validate_custom_dir(&desktop.join(".")).is_err());
        write_sized_file(&outside.join("external.bin"), 8192);
        let redirected = scan_large_files_in_roots(&[desktop.join(".")], 1, 10);
        assert!(redirected.items.is_empty());
        let nest = base.join("Photos.photoslibrary");
        let nested = nest.join("Documents");
        fs::create_dir_all(&nested).expect("library");
        let real = nested.canonicalize().expect("nested");
        assert!(!personal_scan_root(&nested, &real, &nest));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn default_large_file_roots_returns_only_existing_dirs() {
        let roots = default_large_file_roots();
        for root in &roots {
            assert!(root.is_dir(), "root should be an existing dir: {:?}", root);
        }
    }
}
