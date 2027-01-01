mod activity;
pub mod report;

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::fs_utils::{dir_size_bounded, expand_home, home_dir, shorten_home};
use crate::space_lens::is_space_protected_path;
use crate::trash::{is_protected_path, move_to_trash, remove_permanently};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PurgeArtifactKind {
    RustTarget,
    NodeModules,
    PythonVenv,
    NextBuild,
    GradleCache,
    CocoaPods,
    JsDist,
    BuildDir,
    SwiftBuild,
    ModernWebCache,
    DartTool,
    ZigBuild,
}

impl PurgeArtifactKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::RustTarget => "Rust target",
            Self::NodeModules => "node_modules",
            Self::PythonVenv => "Python venv",
            Self::NextBuild => "Next.js .next",
            Self::GradleCache => "Gradle .gradle",
            Self::CocoaPods => "CocoaPods Pods",
            Self::JsDist => crate::i18n::pick("前端 dist", "Frontend dist"),
            Self::BuildDir => crate::i18n::pick("构建产物 build", "Build output"),
            Self::SwiftBuild => "Swift .build",
            Self::ModernWebCache => crate::i18n::pick("现代前端缓存", "Modern Web Cache"),
            Self::DartTool => "Flutter/Dart .dart_tool",
            Self::ZigBuild => crate::i18n::pick("Zig 构建缓存", "Zig Build Cache"),
        }
    }

    pub fn dir_name(self) -> &'static str {
        match self {
            Self::RustTarget => "target",
            Self::NodeModules => "node_modules",
            Self::PythonVenv => ".venv",
            Self::NextBuild => ".next",
            Self::GradleCache => ".gradle",
            Self::CocoaPods => "Pods",
            Self::JsDist => "dist",
            Self::BuildDir => "build",
            Self::SwiftBuild => ".build",
            Self::ModernWebCache => ".turbo",
            Self::DartTool => ".dart_tool",
            Self::ZigBuild => ".zig-cache",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PurgeKindSummary {
    pub kind: PurgeArtifactKind,
    pub count: usize,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PurgeApplyReport {
    pub cleaned: usize,
    pub reclaimed_bytes: u64,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PurgeArtifact {
    pub id: usize,
    pub project_name: String,
    pub project_dir: String,
    pub artifact_path: String,
    pub kind: PurgeArtifactKind,
    pub size_bytes: u64,
    pub inactive_days: u32,
    pub age_label: String,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct PurgeProjectGroup {
    pub project_name: String,
    pub project_dir: String,
    pub total_bytes: u64,
    pub inactive_days: u32,
    pub items: Vec<PurgeArtifact>,
}

const ALLOWED_ARTIFACT_NAMES: &[&str] = &[
    "target",
    "node_modules",
    ".venv",
    "venv",
    ".next",
    ".gradle",
    "Pods",
    "dist",
    "build",
    ".build",
    ".turbo",
    ".nuxt",
    ".svelte-kit",
    ".astro",
    ".parcel-cache",
    ".dart_tool",
    ".zig-cache",
    "zig-cache",
    "zig-out",
];

/// 自动发现用户主目录下常见且真实存在的代码根目录。
pub fn default_purge_roots() -> Vec<String> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let candidates = [
        "Documents/work",
        "Projects",
        "Code",
        "Developer",
        "Workspace",
        "workspace",
        "src",
        "dev",
    ];
    let mut found = Vec::new();
    for rel in candidates {
        let p = home.join(rel);
        if p.is_dir() {
            found.push(shorten_home(&p));
        }
    }
    if found.is_empty() {
        let docs = home.join("Documents");
        if docs.is_dir() {
            found.push(shorten_home(&docs));
        }
    }
    found
}

fn classify_artifact(parent: &Path, name: &str) -> Option<PurgeArtifactKind> {
    match name {
        "target" if parent.join("Cargo.toml").is_file() => Some(PurgeArtifactKind::RustTarget),
        "node_modules" if parent.join("package.json").is_file() => {
            Some(PurgeArtifactKind::NodeModules)
        }
        ".venv" | "venv"
            if parent.join(name).join("pyvenv.cfg").is_file()
                || parent.join("pyproject.toml").is_file()
                || parent.join("requirements.txt").is_file() =>
        {
            Some(PurgeArtifactKind::PythonVenv)
        }
        ".next" if parent.join("package.json").is_file() => Some(PurgeArtifactKind::NextBuild),
        ".gradle"
            if parent.join("build.gradle").is_file()
                || parent.join("build.gradle.kts").is_file()
                || parent.join("settings.gradle").is_file()
                || parent.join("settings.gradle.kts").is_file() =>
        {
            Some(PurgeArtifactKind::GradleCache)
        }
        "Pods" if parent.join("Podfile").is_file() => Some(PurgeArtifactKind::CocoaPods),
        "dist" if parent.join("package.json").is_file() => Some(PurgeArtifactKind::JsDist),
        "build"
            if parent.join("build.gradle").is_file()
                || parent.join("build.gradle.kts").is_file()
                || parent.join("CMakeLists.txt").is_file()
                || parent.join("Package.swift").is_file()
                || parent.join("pubspec.yaml").is_file() =>
        {
            Some(PurgeArtifactKind::BuildDir)
        }
        ".build" if parent.join("Package.swift").is_file() => Some(PurgeArtifactKind::SwiftBuild),
        ".turbo" | ".nuxt" | ".svelte-kit" | ".astro" | ".parcel-cache"
            if parent.join("package.json").is_file() || parent.join("turbo.json").is_file() =>
        {
            Some(PurgeArtifactKind::ModernWebCache)
        }
        ".dart_tool" if parent.join("pubspec.yaml").is_file() => Some(PurgeArtifactKind::DartTool),
        ".zig-cache" | "zig-cache" | "zig-out" if parent.join("build.zig").is_file() => {
            Some(PurgeArtifactKind::ZigBuild)
        }
        _ => None,
    }
}

fn project_inactive_days(project: Option<SystemTime>, artifact: &Path) -> (u32, String) {
    let modified = std::fs::symlink_metadata(artifact)
        .ok()
        .filter(|meta| meta.is_dir())
        .and_then(|meta| meta.modified().ok());
    let Some((project, artifact)) = project.zip(modified) else {
        return (0, crate::i18n::pick("未知", "Unknown").into());
    };
    let secs = SystemTime::now()
        .duration_since(project.max(artifact))
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86_400) as u32;
    let label = match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => {
            if days == 0 {
                "今天".into()
            } else if days == 1 {
                "昨天".into()
            } else if days < 30 {
                format!("{} 天前", days)
            } else if days < 365 {
                format!("{} 个月前", days / 30)
            } else {
                format!("{} 年前", days / 365)
            }
        }
        crate::i18n::Locale::En => {
            if days == 0 {
                "Today".into()
            } else if days == 1 {
                "Yesterday".into()
            } else if days < 30 {
                format!("{} days ago", days)
            } else if days < 365 {
                let m = days / 30;
                if m == 1 {
                    "1 month ago".into()
                } else {
                    format!("{} months ago", m)
                }
            } else {
                let y = days / 365;
                if y == 1 {
                    "1 year ago".into()
                } else {
                    format!("{} years ago", y)
                }
            }
        }
    };
    (days, label)
}

fn should_skip_walk_dir(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | ".hg"
            | ".svn"
            | ".idea"
            | ".vscode"
            | "__pycache__"
            | ".cargo"
            | ".rustup"
            | "Library"
            | "Applications"
            | "Photos Library.photoslibrary"
    ) || name.ends_with(".app")
        || name.ends_with(".xcarchive")
        || name.ends_with(".xcodeproj")
        || name.ends_with(".xcworkspace")
}

fn collect_candidates_recursive(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    seen: &mut HashSet<PathBuf>,
    found: &mut Vec<(PathBuf, PathBuf, PurgeArtifactKind)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if should_skip_walk_dir(&name) {
            continue;
        }
        if let Some(kind) = classify_artifact(dir, &name) {
            if seen.insert(path.clone()) {
                found.push((dir.to_path_buf(), path, kind));
            }
            // 不再进入已识别构建产物目录内部，避免扫描嵌套 node_modules
            continue;
        }
        if name.starts_with('.') {
            continue;
        }
        if depth < max_depth {
            collect_candidates_recursive(&path, depth + 1, max_depth, seen, found);
        }
    }
}

/// 扫描多个代码根目录下的构建产物（并发计算真实物理体积 `st_blocks * 512`）。
pub fn scan_project_artifacts(roots: &[String], min_inactive_days: u32) -> Vec<PurgeArtifact> {
    const MIN_ARTIFACT_BYTES: u64 = 1024 * 1024; // >= 1 MB
    let mut seen = HashSet::new();
    let mut raw_candidates = Vec::new();

    for r in roots {
        let expanded = expand_home(r);
        if !expanded.is_dir() || is_protected_path(&expanded) {
            continue;
        }
        collect_candidates_recursive(&expanded, 0, 5, &mut seen, &mut raw_candidates);
    }

    if raw_candidates.is_empty() {
        return Vec::new();
    }

    // 同一项目可能在不同线程测量多种产物，源码活动只探测一次。
    let projects: HashMap<&Path, OnceLock<Option<SystemTime>>> = raw_candidates
        .iter()
        .map(|(dir, _, _)| (dir.as_path(), OnceLock::new()))
        .collect();
    let chunk_size = raw_candidates.len().div_ceil(4);
    let mut measured: Vec<PurgeArtifact> = std::thread::scope(|s| {
        let mut handles = Vec::new();
        for chunk in raw_candidates.chunks(chunk_size) {
            let projects = &projects;
            handles.push(s.spawn(move || {
                let mut local = Vec::new();
                for (project_dir, artifact_path, kind) in chunk {
                    let modified = projects.get(project_dir.as_path()).and_then(|slot| {
                        *slot.get_or_init(|| activity::project_modified(project_dir))
                    });
                    let (inactive_days, age_label) = project_inactive_days(modified, artifact_path);
                    if inactive_days < min_inactive_days {
                        continue;
                    }
                    let size_bytes = dir_size_bounded(artifact_path, 80_000);
                    if size_bytes < MIN_ARTIFACT_BYTES {
                        continue;
                    }
                    let project_name = project_dir
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_else(|| crate::i18n::pick("未命名项目", "Untitled Project"))
                        .to_string();
                    local.push(PurgeArtifact {
                        id: 0,
                        project_name,
                        project_dir: shorten_home(project_dir),
                        artifact_path: shorten_home(artifact_path),
                        kind: *kind,
                        size_bytes,
                        inactive_days,
                        age_label,
                        selected: inactive_days >= min_inactive_days.max(14),
                    });
                }
                local
            }));
        }
        let mut all = Vec::new();
        for h in handles {
            if let Ok(part) = h.join() {
                all.extend(part);
            }
        }
        all
    });

    measured.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    for (idx, item) in measured.iter_mut().enumerate() {
        item.id = idx + 1;
    }
    measured
}

/// 按产物类型聚合数量与占用字节，按总字节降序、数量降序排序。
pub fn summarize_purge_by_kind(items: &[PurgeArtifact]) -> Vec<PurgeKindSummary> {
    let mut map: HashMap<PurgeArtifactKind, (usize, u64)> = HashMap::new();
    for item in items {
        let entry = map.entry(item.kind).or_insert((0, 0));
        entry.0 += 1;
        entry.1 = entry.1.saturating_add(item.size_bytes);
    }
    let mut out: Vec<PurgeKindSummary> = map
        .into_iter()
        .map(|(kind, (count, total_bytes))| PurgeKindSummary {
            kind,
            count,
            total_bytes,
        })
        .collect();
    out.sort_by(|a, b| {
        b.total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.kind.dir_name().cmp(b.kind.dir_name()))
    });
    out
}

/// 按类型筛选构建产物；`None` 返回全量克隆。
pub fn filter_purge_artifacts(
    items: &[PurgeArtifact],
    kind_filter: Option<PurgeArtifactKind>,
) -> Vec<PurgeArtifact> {
    match kind_filter {
        None => items.to_vec(),
        Some(kind) => items.iter().filter(|i| i.kind == kind).cloned().collect(),
    }
}

/// 将扫描结果按项目目录分组并按项目总可清体积降序排序。
pub fn group_purge_artifacts(items: &[PurgeArtifact]) -> Vec<PurgeProjectGroup> {
    let mut map: HashMap<String, Vec<PurgeArtifact>> = HashMap::new();
    for item in items {
        map.entry(item.project_dir.clone())
            .or_default()
            .push(item.clone());
    }
    let mut groups: Vec<PurgeProjectGroup> = map
        .into_iter()
        .map(|(project_dir, mut items)| {
            items.sort_by_key(|i| std::cmp::Reverse(i.size_bytes));
            let project_name = items
                .first()
                .map(|i| i.project_name.clone())
                .unwrap_or_default();
            let total_bytes = items.iter().map(|i| i.size_bytes).sum();
            let inactive_days = items.iter().map(|i| i.inactive_days).min().unwrap_or(0);
            PurgeProjectGroup {
                project_name,
                project_dir,
                total_bytes,
                inactive_days,
                items,
            }
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.total_bytes));
    groups
}

/// 严格校验待清理的项目构建产物路径：必须在允许代码根目录内、非软链、目录名及父项目特征均匹配白名单、非受保护目录。
pub fn is_safe_purge_target(artifact_path: &str, allowed_roots: &[String]) -> bool {
    if artifact_path.trim().is_empty()
        || Path::new(artifact_path)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return false;
    }
    let full = expand_home(artifact_path);
    let Some(name) = full.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !ALLOWED_ARTIFACT_NAMES.contains(&name) {
        return false;
    }
    let Ok(meta) = std::fs::symlink_metadata(&full) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() || is_space_protected_path(&full) {
        return false;
    }
    let Ok(canon) = full.canonicalize() else {
        return false;
    };
    if is_space_protected_path(&canon) {
        return false;
    }
    let Some(canon_parent) = canon.parent() else {
        return false;
    };
    if classify_artifact(canon_parent, name).is_none() {
        return false;
    }
    allowed_roots.iter().any(|root| {
        let root_full = expand_home(root);
        root_full
            .canonicalize()
            .is_ok_and(|rc| canon.starts_with(&rc) && canon != rc)
    })
}

pub fn clean_purge_artifacts(
    targets: &[PurgeArtifact],
    allowed_roots: &[String],
    use_trash: bool,
) -> (usize, u64, Vec<String>) {
    let mut cleaned = 0usize;
    let mut reclaimed = 0u64;
    let mut errors = Vec::new();

    for item in targets {
        if !is_safe_purge_target(&item.artifact_path, allowed_roots) {
            errors.push(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => {
                    format!("已跳过越界或受保护路径：{}", item.artifact_path)
                }
                crate::i18n::Locale::En => {
                    format!(
                        "Skipped out-of-scope or protected path: {}",
                        item.artifact_path
                    )
                }
            });
            continue;
        }
        let full = expand_home(&item.artifact_path);
        let full_str = full.to_string_lossy().to_string();
        let res = if use_trash {
            move_to_trash(&full_str)
        } else {
            remove_permanently(&full_str)
        };
        match res {
            Ok(()) => {
                cleaned += 1;
                reclaimed = reclaimed.saturating_add(item.size_bytes);
            }
            Err(err) => errors.push(format!(
                "{}{}{}",
                item.artifact_path,
                crate::i18n::pick("：", ": "),
                err
            )),
        }
    }
    (cleaned, reclaimed, errors)
}

/// 通过 macOS 原生目录选择对话框让用户新增一个代码根目录。
pub fn pick_directory_path(prompt: &str) -> Option<PathBuf> {
    let script = format!(
        "POSIX path of (choose folder with prompt \"{}\")",
        crate::fs_utils::escape_applescript_string(prompt)
    );
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s.trim_end_matches('/')))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "appcycle_purge_test_{}_{}_{}",
            tag,
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn write_blob(dir: &Path, name: &str) {
        let _ = fs::create_dir_all(dir);
        let blob = vec![b'x'; 1_250_000];
        let _ = fs::write(dir.join(name), &blob);
    }

    #[test]
    fn unstaged_nested_edit_protects_an_otherwise_idle_project() {
        let root = unique_temp_dir("unstaged");
        let roots = vec![root.to_string_lossy().to_string()];
        let target = root.join("target");
        let manifest = root.join("Cargo.toml");
        let src = root.join("src");
        let nested = src.join("worker");
        let code = nested.join("mod.rs");
        write_blob(&target, "build.bin");
        fs::create_dir_all(&nested).expect("source tree");
        fs::write(&manifest, "[package]").expect("manifest");
        fs::write(&code, "fn old() {}").expect("source");
        for path in [&manifest, &code, &nested, &src, &target, &root] {
            fs::File::open(path)
                .expect("open")
                .set_modified(std::time::UNIX_EPOCH)
                .expect("backdate");
        }
        let idle = scan_project_artifacts(&roots, 14);
        assert_eq!(idle.len(), 1);
        assert!(idle[0].selected);

        // 只改文件内容，不改根目录、索引或构建产物的时间。
        fs::write(&code, "fn current() {}").expect("edit");
        assert!(scan_project_artifacts(&roots, 14).is_empty());
        let all = scan_project_artifacts(&roots, 0);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].inactive_days, 0);
        assert!(!all[0].selected);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn modern_ecosystems_scan_and_safety_validation() {
        let root = unique_temp_dir("modern_ecosystems");
        let roots = vec![root.to_string_lossy().to_string()];

        // SwiftPM: Package.swift + .build
        let swift_proj = root.join("swift-cli");
        write_blob(&swift_proj.join(".build"), "cache.bin");
        let _ = fs::write(
            swift_proj.join("Package.swift"),
            "// swift-tools-version:5.9\n",
        );

        // ModernWebCache: package.json + .turbo / .nuxt / .svelte-kit / .astro / .parcel-cache
        let turbo_proj = root.join("turbo-mono");
        write_blob(&turbo_proj.join(".turbo"), "cache.bin");
        let _ = fs::write(turbo_proj.join("turbo.json"), "{}\n");

        let nuxt_proj = root.join("nuxt-app");
        write_blob(&nuxt_proj.join(".nuxt"), "cache.bin");
        let _ = fs::write(nuxt_proj.join("package.json"), "{}\n");

        let svelte_proj = root.join("svelte-app");
        write_blob(&svelte_proj.join(".svelte-kit"), "cache.bin");
        let _ = fs::write(svelte_proj.join("package.json"), "{}\n");

        // Flutter/Dart: pubspec.yaml + .dart_tool
        let dart_proj = root.join("flutter-app");
        write_blob(&dart_proj.join(".dart_tool"), "cache.bin");
        let _ = fs::write(dart_proj.join("pubspec.yaml"), "name: demo\n");

        // Zig: build.zig + .zig-cache + zig-out
        let zig_proj = root.join("zig-app");
        write_blob(&zig_proj.join(".zig-cache"), "cache.bin");
        write_blob(&zig_proj.join("zig-out"), "out.bin");
        let _ = fs::write(
            zig_proj.join("build.zig"),
            "const std = @import(\"std\");\n",
        );

        // 缺少对应清单文件的同名目录必须被忽略且判为不安全
        let orphan_build = root.join("orphan-swift").join(".build");
        write_blob(&orphan_build, "orphan.bin");
        let orphan_turbo = root.join("orphan-web").join(".turbo");
        write_blob(&orphan_turbo, "orphan.bin");
        let orphan_dart = root.join("orphan-dart").join(".dart_tool");
        write_blob(&orphan_dart, "orphan.bin");
        let orphan_zig = root.join("orphan-zig").join("zig-out");
        write_blob(&orphan_zig, "orphan.bin");

        let items = scan_project_artifacts(&roots, 0);
        assert_eq!(items.len(), 7);

        let count_kind = |k: PurgeArtifactKind| items.iter().filter(|i| i.kind == k).count();
        assert_eq!(count_kind(PurgeArtifactKind::SwiftBuild), 1);
        assert_eq!(count_kind(PurgeArtifactKind::ModernWebCache), 3);
        assert_eq!(count_kind(PurgeArtifactKind::DartTool), 1);
        assert_eq!(count_kind(PurgeArtifactKind::ZigBuild), 2);

        for item in &items {
            assert!(is_safe_purge_target(&item.artifact_path, &roots));
        }

        assert!(!is_safe_purge_target(
            &orphan_build.to_string_lossy(),
            &roots
        ));
        assert!(!is_safe_purge_target(
            &orphan_turbo.to_string_lossy(),
            &roots
        ));
        assert!(!is_safe_purge_target(
            &orphan_dart.to_string_lossy(),
            &roots
        ));
        assert!(!is_safe_purge_target(&orphan_zig.to_string_lossy(), &roots));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn summarize_and_filter_purge_artifacts_work_correctly() {
        let mk = |id: usize, kind: PurgeArtifactKind, size_bytes: u64| PurgeArtifact {
            id,
            project_name: format!("proj-{id}"),
            project_dir: format!("~/code/proj-{id}"),
            artifact_path: format!("~/code/proj-{id}/{}", kind.dir_name()),
            kind,
            size_bytes,
            inactive_days: 20,
            age_label: "20 days ago".into(),
            selected: false,
        };

        let items = vec![
            mk(1, PurgeArtifactKind::SwiftBuild, 100),
            mk(2, PurgeArtifactKind::ModernWebCache, 400),
            mk(3, PurgeArtifactKind::SwiftBuild, 500),
            mk(4, PurgeArtifactKind::ZigBuild, 400),
            mk(5, PurgeArtifactKind::ZigBuild, 200),
            mk(6, PurgeArtifactKind::DartTool, 300),
        ];

        let summaries = summarize_purge_by_kind(&items);
        assert_eq!(summaries.len(), 4);
        // SwiftBuild = 600 (2), ZigBuild = 600 (2), ModernWebCache = 400 (1), DartTool = 300 (1)
        assert_eq!(summaries[0].total_bytes, 600);
        assert_eq!(summaries[0].count, 2);
        assert_eq!(summaries[1].total_bytes, 600);
        assert_eq!(summaries[1].count, 2);
        assert_eq!(summaries[2].kind, PurgeArtifactKind::ModernWebCache);
        assert_eq!(summaries[2].total_bytes, 400);
        assert_eq!(summaries[3].kind, PurgeArtifactKind::DartTool);
        assert_eq!(summaries[3].total_bytes, 300);

        let all = filter_purge_artifacts(&items, None);
        assert_eq!(all.len(), 6);

        let zig = filter_purge_artifacts(&items, Some(PurgeArtifactKind::ZigBuild));
        assert_eq!(zig.len(), 2);
        assert!(zig.iter().all(|i| i.kind == PurgeArtifactKind::ZigBuild));

        assert!(summarize_purge_by_kind(&[]).is_empty());
        assert!(filter_purge_artifacts(&[], Some(PurgeArtifactKind::SwiftBuild)).is_empty());
    }
}
