use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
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
        }
    }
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
        _ => None,
    }
}

fn modified_days_ago(path: &Path) -> (u32, String) {
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let Some(t) = mtime else {
        return (0, crate::i18n::pick("未知", "Unknown").into());
    };
    let secs = SystemTime::now()
        .duration_since(t)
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

fn project_inactive_days(project_dir: &Path, artifact_dir: &Path) -> (u32, String) {
    // 综合项目目录、构建产物、Git 状态与锁文件的最近修改时间，取最近一方避免深层源码活跃项目被误判静置
    let mut best = modified_days_ago(project_dir);
    let probes = [
        artifact_dir.to_path_buf(),
        project_dir.join(".git/HEAD"),
        project_dir.join(".git/index"),
        project_dir.join("Cargo.lock"),
        project_dir.join("package-lock.json"),
        project_dir.join("pnpm-lock.yaml"),
        project_dir.join("yarn.lock"),
    ];
    for p in probes {
        if std::fs::symlink_metadata(&p).is_ok() {
            let cand = modified_days_ago(&p);
            if cand.0 < best.0 {
                best = cand;
            }
        }
    }
    best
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

    // 有界 4 线程并发统计目录物理大小
    let chunk_size = (raw_candidates.len() / 4).max(1);
    let mut measured: Vec<PurgeArtifact> = std::thread::scope(|s| {
        let mut handles = Vec::new();
        for chunk in raw_candidates.chunks(chunk_size) {
            handles.push(s.spawn(move || {
                let mut local = Vec::new();
                for (project_dir, artifact_path, kind) in chunk {
                    let (inactive_days, age_label) =
                        project_inactive_days(project_dir, artifact_path);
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
