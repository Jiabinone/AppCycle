use std::fmt::Write as _;
use std::fs::Metadata;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::fs_utils::allocated_file_bytes;
use crate::i18n::{Locale, pick, pick_for};
use crate::models::format_size;
use crate::plist_safe::read_plist_dict_safe;

const MAX_TRAVERSE_DEPTH: usize = 32;
const MAX_TRAVERSE_NODES: usize = 120_000;
const MAX_TAURI_BIN_PROBE_BYTES: usize = 4 * 1024 * 1024;
const STANDARD_SECTIONS: [&str; 7] = [
    "Frameworks",
    "Resources",
    "MacOS",
    "PlugIns",
    "Helpers",
    "Library",
    "XPCServices",
];
const HEAVY_ITEM_SECTIONS: [&str; 5] = ["Frameworks", "Resources", "MacOS", "PlugIns", "Helpers"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BundleFramework {
    Electron { version: Option<String> },
    Tauri,
    MacCatalyst,
    Qt,
    Jvm,
    Python,
    Native,
}

impl BundleFramework {
    pub fn label_for(&self, loc: Locale) -> String {
        match self {
            Self::Electron { version: Some(v) } => format!("Electron {}", v),
            Self::Electron { version: None } => "Electron".to_string(),
            Self::Tauri => "Tauri".to_string(),
            Self::MacCatalyst => "Mac Catalyst".to_string(),
            Self::Qt => "Qt".to_string(),
            Self::Jvm => "JVM / Java".to_string(),
            Self::Python => "Python".to_string(),
            Self::Native => pick_for(loc, "原生应用 (Native)", "Native").to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BundleSectionSize {
    pub name: String,
    pub bytes: u64,
    pub file_count: usize,
    pub ratio: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleHeavyItem {
    pub relative_path: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LprojSummary {
    pub total_count: usize,
    pub total_bytes: u64,
    pub non_en_zh_count: usize,
    pub non_en_zh_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BundleAnatomyReport {
    pub framework: BundleFramework,
    pub total_bytes: u64,
    pub total_files: usize,
    pub sections: Vec<BundleSectionSize>,
    pub top_entries: Vec<BundleHeavyItem>,
    pub lproj_summary: LprojSummary,
    pub truncated: bool,
}

fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
}

fn is_real_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink() && m.is_file())
}

fn dir_any(dir: &Path, mut pred: impl FnMut(&Path, &str) -> bool) -> bool {
    let Ok(entries) = (if is_real_dir(dir) {
        std::fs::read_dir(dir)
    } else {
        return false;
    }) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| pred(&e.path(), &e.file_name().to_string_lossy()))
}

fn read_electron_version(electron_fw: &Path) -> Option<String> {
    let mut candidates = vec![
        electron_fw.join("Versions/A/Resources/Info.plist"),
        electron_fw.join("Resources/Info.plist"),
    ];
    if let Ok(entries) = std::fs::read_dir(electron_fw.join("Versions")) {
        for entry in entries.flatten() {
            let p = entry.path().join("Resources/Info.plist");
            if is_real_dir(&entry.path()) && !candidates.contains(&p) {
                candidates.push(p);
            }
        }
    }
    candidates.into_iter().find_map(|c| {
        let dict = read_plist_dict_safe(&c)?;
        ["CFBundleShortVersionString", "CFBundleVersion"]
            .into_iter()
            .find_map(|k| {
                dict.get(k)?
                    .as_string()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
    })
}

fn binary_contains_tauri_marker(path: &Path) -> bool {
    if !is_real_file(path) {
        return false;
    }
    #[cfg(unix)]
    let file_res = {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(if cfg!(target_os = "macos") {
                0x0004 | 0x0100
            } else {
                0
            })
            .open(path)
    };
    #[cfg(not(unix))]
    let file_res = std::fs::File::open(path);

    let Ok(file) = file_res else { return false };
    let mut buf = Vec::with_capacity(64 * 1024);
    if file
        .take(MAX_TAURI_BIN_PROBE_BYTES as u64)
        .read_to_end(&mut buf)
        .is_err()
    {
        return false;
    }
    [
        b"tauri://".as_slice(),
        b"tauri.localhost".as_slice(),
        b"__TAURI__".as_slice(),
        b"tauri_runtime_wry".as_slice(),
    ]
    .iter()
    .any(|m| buf.len() >= m.len() && buf.windows(m.len()).any(|w| w.eq_ignore_ascii_case(m)))
}

pub fn detect_bundle_framework(contents_dir: &Path) -> BundleFramework {
    let electron_fw = contents_dir.join("Frameworks/Electron Framework.framework");
    let has_asar = is_real_file(&contents_dir.join("Resources/app.asar"))
        || is_real_dir(&contents_dir.join("Resources/app.asar.unpacked"));
    if is_real_dir(&electron_fw) || has_asar {
        return BundleFramework::Electron {
            version: read_electron_version(&electron_fw),
        };
    }
    let info_dict = read_plist_dict_safe(&contents_dir.join("Info.plist"));
    let tauri_plist = info_dict.as_ref().is_some_and(|d| {
        [
            "CFBundleIdentifier",
            "NSHumanReadableCopyright",
            "CFBundleName",
            "CFBundleDisplayName",
        ]
        .iter()
        .any(|k| {
            d.get(k)
                .and_then(|v| v.as_string())
                .is_some_and(|v| v.to_ascii_lowercase().contains("tauri"))
        })
    });
    let mut bin_checked = 0usize;
    if tauri_plist
        || dir_any(&contents_dir.join("Resources"), |_, n| {
            n.to_ascii_lowercase().contains("tauri")
        })
        || dir_any(&contents_dir.join("MacOS"), |p, _| {
            bin_checked < 4 && {
                bin_checked += 1;
                binary_contains_tauri_marker(p)
            }
        })
    {
        return BundleFramework::Tauri;
    }
    let catalyst_plist = info_dict.as_ref().is_some_and(|d| {
        d.get("DTPlatformName")
            .and_then(|v| v.as_string())
            .is_some_and(|p| p.eq_ignore_ascii_case("maccatalyst"))
            || d.get("UIDeviceFamily")
                .and_then(|v| v.as_array())
                .is_some_and(|a| !a.is_empty())
    });
    if is_real_dir(&contents_dir.join("WrappedBundle")) || catalyst_plist {
        return BundleFramework::MacCatalyst;
    }
    if is_real_dir(&contents_dir.join("Frameworks/QtCore.framework"))
        || dir_any(&contents_dir.join("Frameworks"), |_, n| {
            (n.starts_with("Qt") && n.ends_with(".framework")) || n.starts_with("libQt")
        })
    {
        return BundleFramework::Qt;
    }
    if is_real_dir(&contents_dir.join("runtime"))
        || is_real_dir(&contents_dir.join("Java"))
        || is_real_dir(&contents_dir.join("Resources/Java"))
        || dir_any(&contents_dir.join("PlugIns"), |p, n| {
            n.to_ascii_lowercase().ends_with(".jdk") && is_real_dir(p)
        })
    {
        return BundleFramework::Jvm;
    }
    if is_real_dir(&contents_dir.join("Frameworks/Python.framework"))
        || dir_any(&contents_dir.join("Resources/lib"), |p, n| {
            n.to_ascii_lowercase().starts_with("python") && is_real_dir(p)
        })
    {
        return BundleFramework::Python;
    }
    BundleFramework::Native
}

fn is_en_zh_or_base_lproj(dir_name: &str) -> bool {
    let stem = dir_name
        .strip_suffix(".lproj")
        .or_else(|| dir_name.rsplit_once('.').map(|(s, _)| s))
        .unwrap_or(dir_name)
        .trim()
        .to_ascii_lowercase()
        .replace('_', "-");
    matches!(stem.as_str(), "base" | "en" | "zh")
        || stem.starts_with("en-")
        || stem.starts_with("zh-")
}

struct TraverseState {
    nodes_seen: usize,
    truncated: bool,
    lproj: LprojSummary,
}

impl TraverseState {
    fn tick(&mut self) -> bool {
        if self.nodes_seen >= MAX_TRAVERSE_NODES {
            self.truncated = true;
            return false;
        }
        self.nodes_seen += 1;
        true
    }

    fn record_lproj(&mut self, lower_name: &str, bytes: u64) {
        self.lproj.total_count = self.lproj.total_count.saturating_add(1);
        self.lproj.total_bytes = self.lproj.total_bytes.saturating_add(bytes);
        if !is_en_zh_or_base_lproj(lower_name) {
            self.lproj.non_en_zh_count = self.lproj.non_en_zh_count.saturating_add(1);
            self.lproj.non_en_zh_bytes = self.lproj.non_en_zh_bytes.saturating_add(bytes);
        }
    }
}

fn measure_entry(
    path: &Path,
    meta: &Metadata,
    depth: usize,
    parent_is_resources: bool,
    in_lproj_scope: bool,
    state: &mut TraverseState,
) -> (u64, usize) {
    if meta.file_type().is_symlink() {
        return (0, 0);
    }
    if meta.is_file() {
        return (allocated_file_bytes(meta), 1);
    }
    if !meta.is_dir() {
        return (0, 0);
    }
    if depth >= MAX_TRAVERSE_DEPTH {
        state.truncated = true;
        return (0, 0);
    }
    let dir_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let lower = dir_name.to_ascii_lowercase();
    let is_lproj = in_lproj_scope && parent_is_resources && lower.ends_with(".lproj");
    let child_is_resources = dir_name == "Resources";
    let Ok(entries) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    let (mut total_bytes, mut total_files) = (0u64, 0usize);
    for entry in entries.flatten() {
        if !state.tick() {
            break;
        }
        let cpath = entry.path();
        let Ok(cmeta) = std::fs::symlink_metadata(&cpath) else {
            continue;
        };
        let (cb, cf) = measure_entry(
            &cpath,
            &cmeta,
            depth + 1,
            child_is_resources,
            in_lproj_scope,
            state,
        );
        total_bytes = total_bytes.saturating_add(cb);
        total_files = total_files.saturating_add(cf);
    }
    if is_lproj {
        state.record_lproj(&lower, total_bytes);
    }
    (total_bytes, total_files)
}

fn scan_section_dir(
    sec_dir: &Path,
    sec_name: &str,
    collect_heavy: bool,
    state: &mut TraverseState,
    top_candidates: &mut Vec<BundleHeavyItem>,
) -> (u64, usize) {
    let Ok(children) = std::fs::read_dir(sec_dir) else {
        return (0, 0);
    };
    let in_lproj_scope = sec_name == "Resources" || sec_name == "Frameworks";
    let is_res_root = sec_name == "Resources";
    let (mut sec_bytes, mut sec_files) = (0u64, 0usize);
    for child in children.flatten() {
        if !state.tick() {
            break;
        }
        let cpath = child.path();
        let Ok(cmeta) = std::fs::symlink_metadata(&cpath) else {
            continue;
        };
        if cmeta.file_type().is_symlink() {
            continue;
        }
        let (cb, cf) = measure_entry(&cpath, &cmeta, 1, is_res_root, in_lproj_scope, state);
        sec_bytes = sec_bytes.saturating_add(cb);
        sec_files = sec_files.saturating_add(cf);
        if collect_heavy && cb > 0 {
            top_candidates.push(BundleHeavyItem {
                relative_path: format!("{}/{}", sec_name, child.file_name().to_string_lossy()),
                bytes: cb,
            });
        }
    }
    (sec_bytes, sec_files)
}

fn ensure_real_dir(path: &Path, zh_err: &'static str, en_err: &'static str) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| pick(zh_err, en_err).to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick(zh_err, en_err).to_string());
    }
    Ok(())
}

pub fn inspect_app_bundle_anatomy(app_path: &Path) -> Result<BundleAnatomyReport, String> {
    ensure_real_dir(
        app_path,
        "目标路径不是有效的应用包目录",
        "Target path is not a valid app bundle directory",
    )?;
    let contents_dir = app_path.join("Contents");
    ensure_real_dir(
        &contents_dir,
        "应用包缺少有效的 Contents 目录",
        "App bundle is missing a valid Contents directory",
    )?;

    let framework = detect_bundle_framework(&contents_dir);
    let mut state = TraverseState {
        nodes_seen: 0,
        truncated: false,
        lproj: LprojSummary::default(),
    };
    let mut section_totals: Vec<(String, u64, usize)> = STANDARD_SECTIONS
        .iter()
        .map(|s| ((*s).to_string(), 0, 0))
        .collect();
    let (mut other_bytes, mut other_files) = (0u64, 0usize);
    let mut top_candidates = Vec::new();

    let entries = std::fs::read_dir(&contents_dir).map_err(|e| {
        format!(
            "{}: {}",
            pick(
                "读取 Contents 目录失败",
                "Failed to read Contents directory"
            ),
            e
        )
    })?;
    for entry in entries.flatten() {
        if !state.tick() {
            break;
        }
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if meta.is_dir()
            && let Some(sec_idx) = STANDARD_SECTIONS.iter().position(|&s| s == name)
        {
            let (sb, sf) = scan_section_dir(
                &path,
                &name,
                HEAVY_ITEM_SECTIONS.contains(&name.as_str()),
                &mut state,
                &mut top_candidates,
            );
            section_totals[sec_idx].1 = section_totals[sec_idx].1.saturating_add(sb);
            section_totals[sec_idx].2 = section_totals[sec_idx].2.saturating_add(sf);
        } else {
            let (ob, of) = measure_entry(&path, &meta, 1, false, false, &mut state);
            other_bytes = other_bytes.saturating_add(ob);
            other_files = other_files.saturating_add(of);
        }
    }

    if other_bytes > 0 || other_files > 0 {
        section_totals.push(("Other".to_string(), other_bytes, other_files));
    }
    let total_bytes: u64 = section_totals.iter().map(|(_, b, _)| *b).sum();
    let total_files: usize = section_totals.iter().map(|(_, _, f)| *f).sum();
    let mut sections: Vec<BundleSectionSize> = section_totals
        .into_iter()
        .filter(|(_, b, f)| *b > 0 || *f > 0)
        .map(|(name, bytes, file_count)| BundleSectionSize {
            name,
            bytes,
            file_count,
            ratio: if total_bytes > 0 {
                bytes as f32 / total_bytes as f32
            } else {
                0.0
            },
        })
        .collect();
    sections.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    top_candidates.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });
    top_candidates.truncate(6);

    Ok(BundleAnatomyReport {
        framework,
        total_bytes,
        total_files,
        sections,
        top_entries: top_candidates,
        lproj_summary: state.lproj,
        truncated: state.truncated,
    })
}

fn escape_md_cell(raw: &str) -> String {
    raw.replace('\r', "")
        .replace('\n', " ")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

pub fn format_bundle_anatomy_markdown(
    app_name: &str,
    bundle_id: &str,
    report: &BundleAnatomyReport,
    loc: Locale,
) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}{}\n",
        pick_for(loc, "# 应用包结构报告：", "# App Bundle Anatomy Report: "),
        escape_md_cell(app_name)
    );
    let _ = writeln!(out, "- **Bundle ID**: `{}`", escape_md_cell(bundle_id));
    let _ = writeln!(
        out,
        "- **{}**: {}",
        pick_for(loc, "运行框架 / 技术栈", "Runtime / Framework"),
        escape_md_cell(&report.framework.label_for(loc))
    );
    let trunc = if report.truncated {
        pick_for(loc, "，已触及安全遍历上限", ", scan limit reached")
    } else {
        ""
    };
    let (sz, lp_tot, lp_non) = (
        format_size(report.total_bytes),
        format_size(report.lproj_summary.total_bytes),
        format_size(report.lproj_summary.non_en_zh_bytes),
    );
    let _ = writeln!(
        out,
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "- **包内总占用**: {sz}（{} 个文件{trunc}）\n- **多语言包 (`.lproj`)**: 共 {} 个（{lp_tot}），其中非中/英文 {} 个（{lp_non}）",
                report.total_files,
                report.lproj_summary.total_count,
                report.lproj_summary.non_en_zh_count
            ),
            Locale::En => format!(
                "- **Bundle Size**: {sz} ({} files{trunc})\n- **Localizations (`.lproj`)**: {} total ({lp_tot}), {} non-EN/ZH ({lp_non})",
                report.total_files,
                report.lproj_summary.total_count,
                report.lproj_summary.non_en_zh_count
            ),
        }
    );
    if !report.sections.is_empty() {
        out.push_str(pick_for(loc, "\n## 分区体积分布\n\n| 分区 | 大小 | 占比 | 文件数 |\n| --- | --- | --- | --- |\n", "\n## Section Breakdown\n\n| Section | Size | Share | Files |\n| --- | --- | --- | --- |\n"));
        for sec in &report.sections {
            let _ = writeln!(
                out,
                "| {} | {} | {:.1}% | {} |",
                escape_md_cell(&sec.name),
                format_size(sec.bytes),
                sec.ratio * 100.0,
                sec.file_count
            );
        }
    }
    if !report.top_entries.is_empty() {
        out.push_str(pick_for(
            loc,
            "\n## Top 最大内部组件\n\n| 组件路径 (Contents/) | 大小 |\n| --- | --- |\n",
            "\n## Top Largest Components\n\n| Component (Contents/) | Size |\n| --- | --- |\n",
        ));
        for item in &report.top_entries {
            let _ = writeln!(
                out,
                "| `{}` | {} |",
                escape_md_cell(&item.relative_path),
                format_size(item.bytes)
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    fn make_temp_app(prefix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "appcycle_anatomy_{prefix}_{}_{}.app",
            std::process::id(),
            TEST_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Contents")).expect("create Contents");
        dir
    }

    fn write_bytes(path: &Path, size: usize) {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).expect("mkdir");
        }
        std::fs::write(path, vec![b'A'; size]).expect("write");
    }

    fn write_plist(path: &Path, body: &str) {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).expect("mkdir");
        }
        std::fs::write(path, format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>{body}</dict></plist>")).expect("plist");
    }

    #[test]
    fn inspects_electron_bundle_sections_top_entries_and_lproj() {
        let app = make_temp_app("electron");
        let c = app.join("Contents");
        write_plist(
            &c.join("Frameworks/Electron Framework.framework/Resources/Info.plist"),
            "<key>CFBundleShortVersionString</key><string>33.2.0</string>",
        );
        write_bytes(
            &c.join("Frameworks/Electron Framework.framework/Electron Framework"),
            64 * 1024,
        );
        write_bytes(&c.join("Resources/app.asar"), 32 * 1024);
        write_bytes(&c.join("MacOS/MyElectronApp"), 16 * 1024);
        for (lang, sz) in [("en", 4096), ("zh-Hans", 4096), ("fr", 8192), ("ja", 8192)] {
            write_bytes(
                &c.join(format!("Resources/{lang}.lproj/Localizable.strings")),
                sz,
            );
        }
        let report = inspect_app_bundle_anatomy(&app).expect("inspect electron");
        assert_eq!(
            report.framework,
            BundleFramework::Electron {
                version: Some("33.2.0".into())
            }
        );
        assert!(!report.truncated && report.total_files >= 8);
        assert_eq!(report.sections[0].name, "Frameworks");
        assert_eq!(
            report.top_entries[0].relative_path,
            "Frameworks/Electron Framework.framework"
        );
        assert_eq!(
            (
                report.lproj_summary.total_count,
                report.lproj_summary.non_en_zh_count
            ),
            (4, 2)
        );
        assert!(report.lproj_summary.total_bytes > report.lproj_summary.non_en_zh_bytes);
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn detects_all_supported_frameworks_and_electron_versions_a_plist() {
        let cases = [
            (
                "e_va",
                BundleFramework::Electron {
                    version: Some("34.1.2".into()),
                },
            ),
            ("asar", BundleFramework::Electron { version: None }),
            ("tauri", BundleFramework::Tauri),
            ("cat", BundleFramework::MacCatalyst),
            ("qt", BundleFramework::Qt),
            ("jvm", BundleFramework::Jvm),
            ("py", BundleFramework::Python),
            ("nat", BundleFramework::Native),
        ];
        for (tag, expected) in cases {
            let app = make_temp_app(tag);
            let c = app.join("Contents");
            match tag {
                "e_va" => write_plist(
                    &c.join(
                        "Frameworks/Electron Framework.framework/Versions/A/Resources/Info.plist",
                    ),
                    "<key>CFBundleVersion</key><string>34.1.2</string>",
                ),
                "asar" => write_bytes(&c.join("Resources/app.asar"), 512),
                "tauri" => {
                    std::fs::create_dir_all(c.join("MacOS")).expect("mkdir");
                    std::fs::write(c.join("MacOS/App"), b"\xCF\xFA\xED\xFEtauri://localhost")
                        .expect("bin");
                }
                "cat" => write_plist(
                    &c.join("Info.plist"),
                    "<key>DTPlatformName</key><string>maccatalyst</string>",
                ),
                "qt" => std::fs::create_dir_all(c.join("Frameworks/QtCore.framework")).expect("qt"),
                "jvm" => std::fs::create_dir_all(c.join("PlugIns/temurin-21.jdk")).expect("jvm"),
                "py" => std::fs::create_dir_all(c.join("Frameworks/Python.framework")).expect("py"),
                _ => write_bytes(&c.join("MacOS/NativeApp"), 1024),
            }
            assert_eq!(detect_bundle_framework(&c), expected, "case {tag}");
            let _ = std::fs::remove_dir_all(&app);
        }
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinks_to_avoid_loops_and_external_size_inflation() {
        let app = make_temp_app("symlinks");
        let outside =
            std::env::temp_dir().join(format!("appcycle_anatomy_outside_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&outside);
        write_bytes(&outside.join("huge.bin"), 256 * 1024);
        write_bytes(&app.join("Contents/MacOS/RealBin"), 4096);
        std::fs::create_dir_all(app.join("Contents/Resources")).expect("mkdir");
        std::os::unix::fs::symlink(&outside, app.join("Contents/Resources/escape_link"))
            .expect("sym");
        std::os::unix::fs::symlink(
            app.join("Contents"),
            app.join("Contents/Resources/loop_link"),
        )
        .expect("loop");
        let report = inspect_app_bundle_anatomy(&app).expect("inspect");
        assert_eq!(report.total_files, 1);
        assert!(report.total_bytes < 64 * 1024 && !report.truncated);
        let _ = std::fs::remove_dir_all(&app);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn rejects_missing_or_invalid_contents_and_caps_top_entries_at_six() {
        assert!(
            inspect_app_bundle_anatomy(&std::env::temp_dir().join("appcycle_missing_999.app"))
                .is_err()
        );
        let no_contents =
            std::env::temp_dir().join(format!("appcycle_no_contents_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&no_contents);
        std::fs::create_dir_all(&no_contents).expect("mkdir");
        assert!(inspect_app_bundle_anatomy(&no_contents).is_err());
        let _ = std::fs::remove_dir_all(&no_contents);

        let app = make_temp_app("top6");
        for i in 1..=8 {
            write_bytes(
                &app.join(format!("Contents/Resources/asset_{i}.bin")),
                i * 4096,
            );
        }
        let report = inspect_app_bundle_anatomy(&app).expect("top6");
        assert_eq!(report.top_entries.len(), 6);
        assert_eq!(report.top_entries[0].relative_path, "Resources/asset_8.bin");
        assert_eq!(report.top_entries[5].relative_path, "Resources/asset_3.bin");
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn formats_bilingual_markdown_without_chinese_in_english_mode() {
        let report = BundleAnatomyReport {
            framework: BundleFramework::Electron {
                version: Some("33.2.0".into()),
            },
            total_bytes: 120 * 1024 * 1024,
            total_files: 420,
            sections: vec![BundleSectionSize {
                name: "Frameworks".into(),
                bytes: 80 * 1024 * 1024,
                file_count: 180,
                ratio: 0.667,
            }],
            top_entries: vec![BundleHeavyItem {
                relative_path: "Frameworks/Electron Framework.framework".into(),
                bytes: 75 * 1024 * 1024,
            }],
            lproj_summary: LprojSummary {
                total_count: 38,
                total_bytes: 24 * 1024 * 1024,
                non_en_zh_count: 35,
                non_en_zh_bytes: 22 * 1024 * 1024,
            },
            truncated: false,
        };
        let zh =
            format_bundle_anatomy_markdown("Demo|App", "com.example.demo", &report, Locale::ZhHans);
        assert!(
            zh.contains("# 应用包结构报告：Demo\\|App")
                && zh.contains("Electron 33.2.0")
                && zh.contains("非中/英文 35 个")
        );
        let en =
            format_bundle_anatomy_markdown("Demo|App", "com.example.demo", &report, Locale::En);
        assert!(
            en.contains("# App Bundle Anatomy Report: Demo\\|App") && en.contains("35 non-EN/ZH")
        );
        assert!(!en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
