pub mod bundle_anatomy;
pub mod capabilities;
pub mod cli_query;
pub mod report;

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use plist::Value;

use crate::fs_utils::{age_from_path, dir_size_bounded, home_dir};
use crate::icon::extract_app_icon;
use crate::models::{AppEntry, AppSource, Arch, icon_color_for_name, icon_fallback_text};
use crate::residuals::LibraryIndex;
use crate::trash::is_protected_path;

/// 读取当前正在运行的 `.app` 路径集合（直接基于 `libproc` 内存态枚举，无需 fork `/bin/ps`）。
fn running_app_paths() -> HashSet<String> {
    crate::proc_ffi::list_running_app_bundle_paths()
}

/// 纯 Rust 解析 Mach-O 单架构 / Universal Fat Header，零外部依赖（不依赖 Xcode CLT 的 `/usr/bin/lipo`）。
pub(crate) fn parse_macho_arch(bytes: &[u8]) -> Arch {
    const MH_MAGIC: u32 = 0xFEED_FACE;
    const MH_CIGAM: u32 = 0xCEFA_EDFE;
    const MH_MAGIC_64: u32 = 0xFEED_FACF;
    const MH_CIGAM_64: u32 = 0xCFFA_EDFE;
    const FAT_MAGIC: u32 = 0xCAFE_BABE;
    const FAT_MAGIC_64: u32 = 0xCAFE_BABF;

    const CPU_TYPE_X86: u32 = 0x0000_0007;
    const CPU_TYPE_X86_64: u32 = 0x0100_0007;
    const CPU_TYPE_ARM64: u32 = 0x0100_000C;
    const CPU_TYPE_ARM64_32: u32 = 0x0200_000C;

    if bytes.len() < 8 {
        return Arch::Unknown;
    }
    let read_be = |off: usize| -> Option<u32> {
        let s: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(s))
    };
    let read_le = |off: usize| -> Option<u32> {
        let s: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
        Some(u32::from_le_bytes(s))
    };

    let Some(magic) = read_be(0) else {
        return Arch::Unknown;
    };

    let mut has_arm = false;
    let mut has_x86 = false;
    let mut record = |cpu: u32| match cpu {
        CPU_TYPE_ARM64 | CPU_TYPE_ARM64_32 => has_arm = true,
        CPU_TYPE_X86_64 | CPU_TYPE_X86 => has_x86 = true,
        _ => {}
    };

    match magic {
        MH_MAGIC | MH_MAGIC_64 => {
            if let Some(cpu) = read_be(4) {
                record(cpu);
            }
        }
        MH_CIGAM | MH_CIGAM_64 => {
            if let Some(cpu) = read_le(4) {
                record(cpu);
            }
        }
        FAT_MAGIC | FAT_MAGIC_64 => {
            let stride = if magic == FAT_MAGIC_64 { 32 } else { 20 };
            let count = read_be(4).unwrap_or(0) as usize;
            // 排除 Java .class（同样以 0xCAFEBABE 开头但 4..8 为版本号而非 1..=16 的切片数）
            if count == 0 || count > 16 || bytes.len() < 8 + count * stride {
                return Arch::Unknown;
            }
            for i in 0..count {
                if let Some(cpu) = read_be(8 + i * stride) {
                    record(cpu);
                }
            }
        }
        _ => return Arch::Unknown,
    }

    match (has_arm, has_x86) {
        (true, true) => Arch::Universal,
        (true, false) => Arch::Arm64,
        (false, true) => Arch::Intel,
        _ => Arch::Unknown,
    }
}

/// 逐层固定目录句柄，避免包内的中间目录链接将主程序探测引到包外。
fn open_main_executable(bundle: &Path, name: &str) -> Option<std::fs::File> {
    use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, statat};

    if !crate::icon::is_safe_bundle_relative_name(name) {
        return None;
    }
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let dirs = flags | OFlags::DIRECTORY;
    let root = open(bundle, dirs, Mode::empty()).ok()?;
    let contents = openat(&root, "Contents", dirs, Mode::empty()).ok()?;
    let bin = openat(&contents, "MacOS", dirs, Mode::empty()).ok()?;
    let info = statat(&bin, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
    if !FileType::from_raw_mode(info.st_mode).is_file() {
        return None;
    }
    let fd = openat(&bin, name, flags, Mode::empty()).ok()?;
    Some(std::fs::File::from(fd))
}

fn bundle_arch(bundle: &Path, executable: Option<&str>) -> Arch {
    executable
        .and_then(|name| open_main_executable(bundle, name))
        .map(detect_arch)
        .unwrap_or(Arch::Unknown)
}

fn detect_arch(file: std::fs::File) -> Arch {
    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return Arch::Unknown;
    }
    // 最多读取 520 字节即可覆盖 16 个 fat_arch_64 头（8 + 16 * 32 = 520）
    let mut buf = Vec::with_capacity(520);
    if file.take(520).read_to_end(&mut buf).is_err() {
        return Arch::Unknown;
    }
    parse_macho_arch(&buf)
}

fn detect_source(app_path: &Path, bundle_id: &str, brew_casks: &HashSet<String>) -> AppSource {
    let path_str = app_path.to_string_lossy();
    if path_str.starts_with("/System/") || path_str == "/Applications/Safari.app" {
        return AppSource::System;
    }
    if app_path.join("Contents/_MASReceipt/receipt").exists() {
        return AppSource::AppStore;
    }
    let file_name_lower = app_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let name_stem = app_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase()
        .replace(' ', "-");
    if (!file_name_lower.is_empty() && brew_casks.contains(&file_name_lower))
        || brew_casks.contains(&name_stem)
        || (!bundle_id.is_empty() && brew_casks.contains(&bundle_id.to_lowercase()))
        || brew_casks.iter().any(|c| {
            !c.ends_with(".app")
                && !c.contains('.')
                && c.len() >= 3
                && name_stem.strip_prefix(c).is_some_and(|rest| {
                    rest.starts_with('-')
                        && rest[1..].bytes().next().is_some_and(|b| b.is_ascii_digit())
                })
        })
    {
        return AppSource::Homebrew;
    }
    AppSource::Manual
}

/// 快速读取指定 `.app` 路径当前磁盘上的 `CFBundleShortVersionString`（或 `CFBundleVersion`）。
pub fn read_app_version(app_path: &Path) -> Option<String> {
    let dict = crate::plist_safe::read_plist_dict_safe(&app_path.join("Contents/Info.plist"))?;
    plist_str(&dict, "CFBundleShortVersionString")
        .or_else(|| plist_str(&dict, "CFBundleVersion"))
        .map(str::to_string)
}

fn plist_str<'a>(dict: &'a plist::Dictionary, key: &str) -> Option<&'a str> {
    dict.get(key).and_then(Value::as_string)
}

/// 提取 Safari 网页应用（`Manifest.start_url`）或 Chrome/Edge/Brave 等 Chromium 系列 PWA（`CrAppModeShortcutURL`）的绑定网址。
fn extract_web_app_url(dict: &plist::Dictionary, bundle_id: &str) -> Option<String> {
    if bundle_id
        .to_lowercase()
        .starts_with("com.apple.safari.webapp.")
    {
        let manifest = dict.get("Manifest")?.as_dictionary()?;
        let url = plist_str(manifest, "start_url")?.trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            return Some(url.to_string());
        }
        return None;
    }
    if let Some(raw_url) = plist_str(dict, "CrAppModeShortcutURL") {
        let url = raw_url.trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            return Some(url.to_string());
        }
    }
    None
}

fn homebrew_cask_names() -> HashSet<String> {
    let mut tokens = HashSet::new();
    let cask_dirs = ["/opt/homebrew/Caskroom", "/usr/local/Caskroom"];
    for dir in cask_dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                tokens.insert(e.file_name().to_string_lossy().to_lowercase());
            }
        }
    }
    let (app_names, bundle_ids) = crate::adopt::installed_cask_identities_from_cache(&tokens);
    tokens.extend(app_names);
    tokens.extend(bundle_ids);
    tokens
}

fn collect_app_bundles(root: &Path, max_depth: usize, out: &mut Vec<PathBuf>) {
    if max_depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("app") && path.is_dir() {
            out.push(path);
        } else if path.is_dir() && max_depth > 1 {
            // 仅深入一层（如 /Applications/Adobe Photoshop/xxx.app 或 Utilities）
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if !name.starts_with('.') {
                collect_app_bundles(&path, max_depth - 1, out);
            }
        }
    }
}

/// 首屏扫描只探测主程序头，不做目录体积遍历与残留扫描。
pub fn scan_installed_apps_fast(include_system: bool) -> Vec<AppEntry> {
    let mut roots = vec![(PathBuf::from("/Applications"), 2)];
    if include_system {
        roots.push((PathBuf::from("/System/Applications"), 2));
    }
    if let Some(home) = home_dir() {
        roots.push((home.join("Applications"), 2));
    }

    let mut bundles = Vec::new();
    for (root, depth) in roots {
        collect_app_bundles(&root, depth, &mut bundles);
    }
    let mau =
        PathBuf::from("/Library/Application Support/Microsoft/MAU2.0/Microsoft AutoUpdate.app");
    if mau.is_dir() {
        bundles.push(mau);
    }

    let running = running_app_paths();
    let brew_casks = homebrew_cask_names();
    let mut apps = Vec::new();
    let mut seen_paths = HashSet::new();
    let mut next_id = 1usize;

    for bundle in bundles {
        let path_str = bundle.to_string_lossy().to_string();
        if !seen_paths.insert(path_str.clone()) {
            continue;
        }
        let info_path = bundle.join("Contents/Info.plist");
        let Ok(plist_val) = crate::plist_safe::read_plist_value_safe(&info_path) else {
            continue;
        };
        let Some(dict) = plist_val.as_dictionary() else {
            continue;
        };
        let display_name = plist_str(dict, "CFBundleDisplayName")
            .or_else(|| plist_str(dict, "CFBundleName"))
            .map(str::to_string)
            .unwrap_or_else(|| {
                bundle
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Unknown")
                    .to_string()
            });
        let bundle_id = plist_str(dict, "CFBundleIdentifier")
            .unwrap_or("")
            .to_string();
        if bundle_id.is_empty() {
            continue;
        }
        let version = plist_str(dict, "CFBundleShortVersionString")
            .or_else(|| plist_str(dict, "CFBundleVersion"))
            .unwrap_or("1.0")
            .to_string();
        let build_version = plist_str(dict, "CFBundleVersion").map(str::to_string);
        let sparkle_feed = plist_str(dict, "SUFeedURL").map(str::to_string);
        let web_app_url = extract_web_app_url(dict, &bundle_id);
        let source = detect_source(&bundle, &bundle_id, &brew_casks);
        let protected = is_protected_path(&bundle) || source == AppSource::System;
        let is_running = running.contains(&path_str);
        let (last_opened_days, last_opened_label) = if is_running {
            (0, crate::i18n::pick("今天", "Today").to_string())
        } else {
            age_from_path(&bundle)
        };
        let icon_file =
            plist_str(dict, "CFBundleIconFile").or_else(|| plist_str(dict, "CFBundleIconName"));
        let icon_png_path = extract_app_icon(&bundle, &bundle_id, icon_file);

        apps.push(AppEntry {
            id: next_id,
            name: display_name.clone(),
            icon_text: icon_fallback_text(&display_name),
            icon_color: icon_color_for_name(&display_name),
            icon_png_path,
            bundle_id,
            version,
            build_version,
            new_version: None,
            sparkle_feed,
            source,
            arch: bundle_arch(&bundle, plist_str(dict, "CFBundleExecutable")),
            signed_by: crate::i18n::pick("正在校验详情…", "Verifying details…").into(),
            path: path_str,
            binary_size_bytes: 0,
            last_opened_days,
            last_opened_label,
            running: is_running,
            protected,
            web_app_url,
            residuals: Vec::new(),
        });
        next_id += 1;
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// 真实并发扫描本机 macOS 应用并解析元数据、图标与关联残留（带实时进度回调）。
pub fn scan_installed_apps_with_progress<F>(
    include_system: bool,
    deep_pro: bool,
    on_progress: F,
) -> Vec<AppEntry>
where
    F: FnMut(usize, usize, &str) + Send,
{
    let mut roots = vec![(PathBuf::from("/Applications"), 2)];
    if include_system {
        roots.push((PathBuf::from("/System/Applications"), 2));
    }
    if let Some(home) = home_dir() {
        roots.push((home.join("Applications"), 2));
    }

    let mut raw_bundles = Vec::new();
    for (root, depth) in roots {
        collect_app_bundles(&root, depth, &mut raw_bundles);
    }
    let mau =
        PathBuf::from("/Library/Application Support/Microsoft/MAU2.0/Microsoft AutoUpdate.app");
    if mau.is_dir() {
        raw_bundles.push(mau);
    }

    // 去重路径
    let mut seen_paths = HashSet::new();
    let bundles: Vec<PathBuf> = raw_bundles
        .into_iter()
        .filter(|p| seen_paths.insert(p.to_string_lossy().to_string()))
        .collect();

    let total_bundles = bundles.len();
    let running = running_app_paths();
    let brew_casks = homebrew_cask_names();
    let lib_index = LibraryIndex::build_with_mode(deep_pro);
    let done_counter = AtomicUsize::new(0);
    let next_idx = AtomicUsize::new(0);
    let progress_cb = Mutex::new(on_progress);
    let results = Mutex::new(Vec::with_capacity(total_bundles));

    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 8))
        .unwrap_or(4);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    if i >= total_bundles {
                        break;
                    }
                    let bundle = &bundles[i];
                    let stem_name = bundle.file_stem().and_then(|s| s.to_str()).unwrap_or("App");
                    let path_str = bundle.to_string_lossy().to_string();

                    let app_opt = (|| -> Option<AppEntry> {
                        let info_path = bundle.join("Contents/Info.plist");
                        let plist_val =
                            crate::plist_safe::read_plist_value_safe(&info_path).ok()?;
                        let dict = plist_val.as_dictionary()?;

                        let display_name = plist_str(dict, "CFBundleDisplayName")
                            .or_else(|| plist_str(dict, "CFBundleName"))
                            .map(str::to_string)
                            .unwrap_or_else(|| stem_name.to_string());

                        let bundle_id = plist_str(dict, "CFBundleIdentifier")
                            .unwrap_or("")
                            .to_string();
                        if bundle_id.is_empty() {
                            return None;
                        }
                        let version = plist_str(dict, "CFBundleShortVersionString")
                            .or_else(|| plist_str(dict, "CFBundleVersion"))
                            .unwrap_or("1.0")
                            .to_string();
                        let build_version = plist_str(dict, "CFBundleVersion").map(str::to_string);
                        let icon_file = plist_str(dict, "CFBundleIconFile")
                            .or_else(|| plist_str(dict, "CFBundleIconName"));
                        let sparkle_feed = plist_str(dict, "SUFeedURL").map(str::to_string);
                        let web_app_url = extract_web_app_url(dict, &bundle_id);
                        let arch = bundle_arch(bundle, plist_str(dict, "CFBundleExecutable"));
                        let source = detect_source(bundle, &bundle_id, &brew_casks);
                        let protected = is_protected_path(bundle) || source == AppSource::System;
                        let is_running = running.contains(&path_str);
                        let (last_opened_days, last_opened_label) = if is_running {
                            (0, crate::i18n::pick("今天", "Today").to_string())
                        } else {
                            age_from_path(bundle)
                        };
                        let binary_size_bytes = dir_size_bounded(bundle, 12_000);
                        let icon_png_path = extract_app_icon(bundle, &bundle_id, icon_file);
                        let id = i + 1;
                        let residuals = if protected {
                            Vec::new()
                        } else {
                            lib_index.match_app(&display_name, &bundle_id, id * 1000)
                        };

                        let signed_by = match source {
                            AppSource::System => {
                                crate::i18n::pick("Apple Inc. (系统保护)", "Apple Inc. (System)")
                                    .into()
                            }
                            AppSource::AppStore => {
                                crate::i18n::pick("Mac App Store 签名", "Mac App Store").into()
                            }
                            AppSource::Homebrew => "Homebrew Cask".into(),
                            AppSource::Manual => {
                                crate::i18n::pick("本地安装应用", "Local App").into()
                            }
                        };

                        Some(AppEntry {
                            id,
                            name: display_name.clone(),
                            icon_text: icon_fallback_text(&display_name),
                            icon_color: icon_color_for_name(&display_name),
                            icon_png_path,
                            bundle_id,
                            version,
                            build_version,
                            new_version: None,
                            sparkle_feed,
                            source,
                            arch,
                            signed_by,
                            path: path_str,
                            binary_size_bytes,
                            last_opened_days,
                            last_opened_label,
                            running: is_running,
                            protected,
                            web_app_url,
                            residuals,
                        })
                    })();

                    if let Some(app) = app_opt
                        && let Ok(mut guard) = results.lock()
                    {
                        guard.push(app);
                    }
                    let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut cb) = progress_cb.lock() {
                        cb(done, total_bundles, stem_name);
                    }
                }
            });
        }
    });

    let mut apps = results.into_inner().unwrap_or_default();
    crate::mark_shared_residuals(&mut apps);
    apps.sort_by_key(|a| std::cmp::Reverse(a.total_size_bytes()));
    apps
}

pub fn scan_installed_apps(include_system: bool) -> Vec<AppEntry> {
    scan_installed_apps_with_progress(include_system, false, |_, _, _| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_arch_reads_only_the_named_executable_inside_the_bundle() {
        use std::fs;
        use std::os::unix::fs::symlink;

        let root = crate::update_verify::create_secure_temp_dir("appcycle-arch").expect("dir");
        let bundle = root.join("Demo.app");
        let bin = bundle.join("Contents/MacOS");
        fs::create_dir_all(&bin).expect("bundle");
        let path = bin.join("Demo");
        let probe = |name: &str| bundle_arch(&bundle, Some(name));
        assert_eq!(bundle_arch(&bundle, None), Arch::Unknown);
        assert_eq!(probe("Demo"), Arch::Unknown);
        assert_eq!(probe("."), Arch::Unknown);

        let intel = [0xcf_u8, 0xfa, 0xed, 0xfe, 7, 0, 0, 1];
        fs::write(&path, intel).expect("intel");
        assert_eq!(probe("Demo"), Arch::Intel);
        fs::write(&path, [0xcf, 0xfa, 0xed, 0xfe, 12, 0, 0, 1]).expect("arm64");
        assert_eq!(probe("Demo"), Arch::Arm64);

        let mut fat = [0u8; 48];
        fat[..8].copy_from_slice(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 2]);
        fat[8..12].copy_from_slice(&[1, 0, 0, 7]);
        fat[28..32].copy_from_slice(&[1, 0, 0, 12]);
        fs::write(&path, fat).expect("universal");
        assert_eq!(probe("Demo"), Arch::Universal);
        fs::write(&path, &fat[..32]).expect("truncated");
        assert_eq!(probe("Demo"), Arch::Unknown);

        let outside = root.join("External");
        fs::write(&outside, intel).expect("external");
        assert_eq!(probe("../../../External"), Arch::Unknown);
        symlink(&outside, bin.join("Link")).expect("linked executable");
        assert_eq!(probe("Link"), Arch::Unknown);
        fs::rename(&bin, root.join("Saved")).expect("move directory");
        symlink(&root, &bin).expect("linked parent");
        assert_eq!(probe("External"), Arch::Unknown);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn parse_macho_arch_identifies_arm64_x86_universal_and_rejects_non_macho() {
        // 小端 64-bit ARM64 Mach-O
        let mut arm64 = Vec::new();
        arm64.extend_from_slice(&0xCFFA_EDFEu32.to_be_bytes());
        arm64.extend_from_slice(&0x0100_000Cu32.to_le_bytes());
        assert_eq!(parse_macho_arch(&arm64), Arch::Arm64);

        // 小端 64-bit x86_64 Mach-O
        let mut intel = Vec::new();
        intel.extend_from_slice(&0xCFFA_EDFEu32.to_be_bytes());
        intel.extend_from_slice(&0x0100_0007u32.to_le_bytes());
        assert_eq!(parse_macho_arch(&intel), Arch::Intel);

        // 32-bit Universal Fat Binary (x86_64 + arm64)
        let mut fat = Vec::new();
        fat.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        fat.extend_from_slice(&2u32.to_be_bytes());
        fat.extend_from_slice(&0x0100_0007u32.to_be_bytes());
        fat.extend_from_slice(&[0u8; 16]);
        fat.extend_from_slice(&0x0100_000Cu32.to_be_bytes());
        fat.extend_from_slice(&[0u8; 16]);
        assert_eq!(parse_macho_arch(&fat), Arch::Universal);

        // 64-bit Universal Fat Binary (arm64 + x86_64)
        let mut fat64 = Vec::new();
        fat64.extend_from_slice(&0xCAFE_BABFu32.to_be_bytes());
        fat64.extend_from_slice(&2u32.to_be_bytes());
        fat64.extend_from_slice(&0x0100_000Cu32.to_be_bytes());
        fat64.extend_from_slice(&[0u8; 28]);
        fat64.extend_from_slice(&0x0100_0007u32.to_be_bytes());
        fat64.extend_from_slice(&[0u8; 28]);
        assert_eq!(parse_macho_arch(&fat64), Arch::Universal);
        assert_eq!(parse_macho_arch(&fat64[..40]), Arch::Unknown);

        // Java .class (0xCAFEBABE + major version 52) 不应误判
        let mut java_class = Vec::new();
        java_class.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        java_class.extend_from_slice(&52u32.to_be_bytes());
        assert_eq!(parse_macho_arch(&java_class), Arch::Unknown);

        // 本机系统可执行文件实测（/bin/ls 在 Apple Silicon macOS 上应识别为非 Unknown）
        #[cfg(target_os = "macos")]
        assert_ne!(
            detect_arch(std::fs::File::open("/bin/ls").expect("system binary")),
            Arch::Unknown
        );
    }
}
