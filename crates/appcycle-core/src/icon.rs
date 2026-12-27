use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::fs_utils::home_dir;
use crate::proc_ffi::current_uid;

const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const ICON_HELPER_TIMEOUT: Duration = Duration::from_secs(3);

fn verify_private_dir_meta(dir: &Path, my_uid: u32) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if my_uid != 0 && meta.uid() != my_uid {
            return false;
        }
        if (meta.mode() & 0o022) != 0 {
            return false;
        }
    }
    true
}

/// 逐级核验图标缓存父目录链（`~` -> `Library` -> `Caches` -> `com.appcycle.desktop`）无符号链接、属主合法且无组/其他用户写位。
pub(crate) fn verified_cache_base_dir() -> Option<PathBuf> {
    let home = home_dir()?;
    let my_uid = current_uid();
    if !verify_private_dir_meta(&home, my_uid) {
        return None;
    }
    let mut cur = home;
    for seg in ["Library", "Caches", "com.appcycle.desktop"] {
        cur.push(seg);
        if !cur.exists() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                let _ = std::fs::DirBuilder::new().mode(0o700).create(&cur);
            }
            #[cfg(not(unix))]
            {
                let _ = std::fs::create_dir(&cur);
            }
        }
        if !verify_private_dir_meta(&cur, my_uid) {
            return None;
        }
    }
    Some(cur)
}

fn icon_cache_dir() -> Option<PathBuf> {
    let my_uid = current_uid();
    let mut dir = verified_cache_base_dir()?;
    dir.push("icons");
    if !dir.exists() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
        }
        #[cfg(not(unix))]
        {
            let _ = std::fs::create_dir(&dir);
        }
    }
    if !verify_private_dir_meta(&dir, my_uid) {
        return None;
    }
    Some(dir)
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// 在缓存目录中以 `O_CREAT | O_EXCL | O_NOFOLLOW` 独占创建唯一临时文件，防止并发写冲突与 TOCTOU 软链劫持。
fn create_exclusive_temp_png(cache_dir: &Path) -> Option<PathBuf> {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    for _ in 0..8 {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let cand = cache_dir.join(format!(".tmp_{}_{}.png", std::process::id(), seq));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600).custom_flags(0x0100); // O_NOFOLLOW
        }
        if opts.open(&cand).is_ok() {
            return Some(cand);
        }
    }
    None
}

fn is_valid_cached_png(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() < 68 {
        return false;
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(0x0004 | 0x0100); // O_NONBLOCK | O_NOFOLLOW
    }
    let Ok(mut f) = opts.open(path) else {
        return false;
    };
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr).is_ok() && &hdr == PNG_MAGIC
}

fn commit_temp_png(tmp_png: &Path, out_png: &Path) -> bool {
    if !is_valid_cached_png(tmp_png) {
        let _ = std::fs::remove_file(tmp_png);
        return false;
    }
    if let Ok(existing) = std::fs::symlink_metadata(out_png)
        && (existing.file_type().is_symlink() || existing.is_dir())
    {
        let _ = std::fs::remove_file(tmp_png);
        return false;
    }
    if std::fs::rename(tmp_png, out_png).is_ok() {
        true
    } else {
        let _ = std::fs::remove_file(tmp_png);
        is_valid_cached_png(out_png)
    }
}

fn run_command_with_timeout(cmd: &mut Command, timeout: Duration) -> bool {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

fn run_sips_atomic(icns_path: &Path, cache_dir: &Path, out_png: &Path) -> bool {
    let s = icns_path.to_string_lossy();
    if !icns_path.is_absolute() || s.starts_with('-') {
        return false;
    }
    let Some(tmp_png) = create_exclusive_temp_png(cache_dir) else {
        return false;
    };
    let mut cmd = Command::new("/usr/bin/sips");
    cmd.args(["-s", "format", "png", "-Z", "128"])
        .arg(icns_path)
        .arg("--out")
        .arg(&tmp_png);
    if run_command_with_timeout(&mut cmd, ICON_HELPER_TIMEOUT) {
        commit_temp_png(&tmp_png, out_png)
    } else {
        let _ = std::fs::remove_file(&tmp_png);
        false
    }
}

/// 清空本地提取缓存的应用图标目录（严格拒软链目录与软链文件）。
pub fn clear_icon_cache() -> Result<usize, String> {
    let Some(dir) = icon_cache_dir() else {
        return Ok(0);
    };
    let mut removed = 0usize;
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("读取缓存目录失败", "Failed to read cache directory"),
                e
            )
        })?
        .flatten()
    {
        let p = entry.path();
        if let Ok(m) = std::fs::symlink_metadata(&p)
            && !m.file_type().is_symlink()
            && m.is_file()
            && std::fs::remove_file(&p).is_ok()
        {
            removed += 1;
        }
    }
    crate::runtime_icons::clear_runtime_icon_memory_cache();
    Ok(removed)
}

/// 将受信任的系统 `.icns` 图标文件（如 `CoreTypes.bundle` 内系统官方图标）原子转换为缓存 `128x128` PNG。
pub(crate) fn extract_icns_file_to_cache(icns_path: &Path, cache_key: &str) -> Option<PathBuf> {
    if !icns_path.is_absolute() {
        return None;
    }
    let cache_dir = icon_cache_dir()?;
    let prefix: String = cache_key
        .chars()
        .take(56)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let hash = fnv1a_64(cache_key.as_bytes());
    let out_png = cache_dir.join(format!("sys_{}_{:016x}.png", prefix, hash));
    if is_valid_cached_png(&out_png) {
        return Some(out_png);
    }
    let meta = std::fs::symlink_metadata(icns_path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let canon = icns_path.canonicalize().ok()?;
    if !(canon.starts_with("/System/") || canon.starts_with("/Library/")) {
        return None;
    }
    run_sips_atomic(&canon, &cache_dir, &out_png).then_some(out_png)
}

/// 从 `.app/Contents/Resources` 提取并原子转换图标为缓存 `128x128` PNG。
pub fn extract_app_icon(
    app_path: &Path,
    cache_identity: &str,
    icon_file: Option<&str>,
) -> Option<PathBuf> {
    let cache_dir = icon_cache_dir()?;
    let prefix: String = cache_identity
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let hash = fnv1a_64(cache_identity.as_bytes());
    let out_png = cache_dir.join(format!("{}_{:016x}.png", prefix, hash));
    if is_valid_cached_png(&out_png) {
        return Some(out_png);
    }

    let app_canon = app_path.canonicalize().ok()?;
    if !app_canon.is_dir() {
        return None;
    }
    let resources = app_canon.join("Contents/Resources");
    let mut candidates = Vec::new();
    if let Some(name) = icon_file {
        let trimmed = name.trim();
        if is_safe_bundle_relative_name(trimmed) {
            let with_ext = if trimmed.ends_with(".icns") {
                trimmed.to_string()
            } else {
                format!("{}.icns", trimmed)
            };
            candidates.push(resources.join(with_ext));
        }
    }
    candidates.push(resources.join("AppIcon.icns"));
    candidates.push(resources.join("icon.icns"));

    if let Some(icns_path) = candidates
        .into_iter()
        .find(|p| is_regular_file_within(p, &app_canon))
        .or_else(|| {
            std::fs::read_dir(&resources)
                .ok()?
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.extension().and_then(|s| s.to_str()) == Some("icns")
                        && is_regular_file_within(p, &app_canon)
                })
        })
        && run_sips_atomic(&icns_path, &cache_dir, &out_png)
    {
        return Some(out_png);
    }

    // 兜底：对仅含 Assets.car 的现代包，优先通过独立短命子进程主线程提取 128×128 PNG（隔离 AppKit 线程竞态与异常）
    let tmp_png = create_exclusive_temp_png(&cache_dir)?;
    let extracted = extract_icon_via_isolated_helper_or_inproc(&app_canon, &tmp_png);
    if extracted && commit_temp_png(&tmp_png, &out_png) {
        Some(out_png)
    } else {
        let _ = std::fs::remove_file(&tmp_png);
        None
    }
}

fn extract_icon_via_isolated_helper_or_inproc(app_canon: &Path, tmp_png: &Path) -> bool {
    if let Ok(exe) = std::env::current_exe()
        && exe
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("AppCycle") || n == "appcycle")
    {
        let mut cmd = Command::new(exe);
        cmd.arg("__extract-icon").arg(app_canon).arg(tmp_png);
        return run_command_with_timeout(&mut cmd, ICON_HELPER_TIMEOUT);
    }
    extract_icon_via_nsworkspace_inproc(app_canon, tmp_png)
}

/// 供 `appcycle __extract-icon <app_path> <out_png>` 内部隔离子进程主线程直接调用。
pub fn run_isolated_icon_extract_worker(app_path: &Path, out_png: &Path) -> bool {
    extract_icon_via_nsworkspace_inproc(app_path, out_png)
}

/// 校验来自 `Info.plist` 的单层文件名不包含路径分隔符、`..` 或控制字符，防止 `Path::join` 越界。
pub fn is_safe_bundle_relative_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.chars().any(|c| c.is_control())
}

fn is_regular_file_within(candidate: &Path, bundle_canon: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(candidate) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return false;
    }
    candidate
        .canonicalize()
        .is_ok_and(|c| c.starts_with(bundle_canon))
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct CgPoint {
    x: f64,
    y: f64,
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct CgSize {
    width: f64,
    height: f64,
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
struct CgRect {
    origin: CgPoint,
    size: CgSize,
}

#[cfg(target_os = "macos")]
#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
    fn sel_registerName(name: *const std::ffi::c_char) -> *mut std::ffi::c_void;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut std::ffi::c_void;
    fn objc_autoreleasePoolPop(pool: *mut std::ffi::c_void);
}

#[cfg(target_os = "macos")]
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> *mut std::ffi::c_void;
    fn CGColorSpaceRelease(space: *mut std::ffi::c_void);
    fn CGBitmapContextCreate(
        data: *mut std::ffi::c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *mut std::ffi::c_void,
        bitmap_info: u32,
    ) -> *mut std::ffi::c_void;
    fn CGContextDrawImage(c: *mut std::ffi::c_void, rect: CgRect, image: *const std::ffi::c_void);
    fn CGBitmapContextCreateImage(context: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn CGContextRelease(c: *mut std::ffi::c_void);
    fn CGImageRelease(image: *mut std::ffi::c_void);
}

#[cfg(target_os = "macos")]
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithBytes(
        alloc: *const std::ffi::c_void,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external: u8,
    ) -> *const std::ffi::c_void;
    fn CFURLCreateFromFileSystemRepresentation(
        alloc: *const std::ffi::c_void,
        buffer: *const u8,
        buf_len: isize,
        is_directory: u8,
    ) -> *const std::ffi::c_void;
    fn CFRelease(cf: *const std::ffi::c_void);
}

#[cfg(target_os = "macos")]
#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    fn CGImageDestinationCreateWithURL(
        url: *const std::ffi::c_void,
        type_uti: *const std::ffi::c_void,
        count: usize,
        options: *const std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn CGImageDestinationAddImage(
        idst: *mut std::ffi::c_void,
        image: *const std::ffi::c_void,
        properties: *const std::ffi::c_void,
    );
    fn CGImageDestinationFinalize(idst: *mut std::ffi::c_void) -> u8;
}

/// 提取并强制重采样为精确 `128×128` RGBA PNG。正式运行时由 `__extract-icon` 独立子进程主线程执行。
#[cfg(target_os = "macos")]
pub(crate) fn extract_icon_via_nsworkspace_inproc(file_path: &Path, out_png: &Path) -> bool {
    use std::ffi::{CString, c_void};
    use std::os::unix::ffi::OsStrExt;

    static NSWORKSPACE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let Ok(_guard) = NSWORKSPACE_LOCK.get_or_init(|| Mutex::new(())).lock() else {
        return false;
    };
    if let Ok(meta) = std::fs::symlink_metadata(out_png)
        && (meta.file_type().is_symlink() || !meta.is_file())
    {
        return false;
    }
    let Ok(c_path) = CString::new(file_path.as_os_str().as_bytes()) else {
        return false;
    };
    let out_bytes = out_png.as_os_str().as_bytes();
    if out_bytes.is_empty() {
        return false;
    }

    unsafe {
        let pool = objc_autoreleasePoolPush();
        let ok = (|| -> bool {
            let ns_string_cls = objc_getClass(c"NSString".as_ptr());
            let ns_workspace_cls = objc_getClass(c"NSWorkspace".as_ptr());
            if ns_string_cls.is_null() || ns_workspace_cls.is_null() {
                return false;
            }
            let msg_str: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *const std::ffi::c_char,
            ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
            let msg_0: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let msg_1: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let msg_cg: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut CgRect,
                *mut c_void,
                *mut c_void,
            ) -> *const c_void = std::mem::transmute(objc_msgSend as *const ());

            let ns_path = msg_str(
                ns_string_cls,
                sel_registerName(c"stringWithUTF8String:".as_ptr()),
                c_path.as_ptr(),
            );
            if ns_path.is_null() {
                return false;
            }
            let ws = msg_0(
                ns_workspace_cls,
                sel_registerName(c"sharedWorkspace".as_ptr()),
            );
            if ws.is_null() {
                return false;
            }
            let ns_img = msg_1(ws, sel_registerName(c"iconForFile:".as_ptr()), ns_path);
            if ns_img.is_null() {
                return false;
            }
            let mut rect = CgRect {
                origin: CgPoint { x: 0.0, y: 0.0 },
                size: CgSize {
                    width: 128.0,
                    height: 128.0,
                },
            };
            let raw_cg = msg_cg(
                ns_img,
                sel_registerName(c"CGImageForProposedRect:context:hints:".as_ptr()),
                &mut rect,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if raw_cg.is_null() {
                return false;
            }

            // 强制下采样至精确 128×128 RGBA 位图，避免写出 1024×1024 大尺寸缓存
            let cs = CGColorSpaceCreateDeviceRGB();
            if cs.is_null() {
                return false;
            }
            const K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST: u32 = 1;
            let ctx = CGBitmapContextCreate(
                std::ptr::null_mut(),
                128,
                128,
                8,
                128 * 4,
                cs,
                K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST,
            );
            CGColorSpaceRelease(cs);
            let mut owned_scaled: *mut c_void = std::ptr::null_mut();
            let img_to_write: *const c_void = if !ctx.is_null() {
                let target_rect = CgRect {
                    origin: CgPoint { x: 0.0, y: 0.0 },
                    size: CgSize {
                        width: 128.0,
                        height: 128.0,
                    },
                };
                CGContextDrawImage(ctx, target_rect, raw_cg);
                owned_scaled = CGBitmapContextCreateImage(ctx);
                CGContextRelease(ctx);
                if owned_scaled.is_null() {
                    raw_cg
                } else {
                    owned_scaled as *const c_void
                }
            } else {
                raw_cg
            };

            let url = CFURLCreateFromFileSystemRepresentation(
                std::ptr::null(),
                out_bytes.as_ptr(),
                out_bytes.len() as isize,
                0,
            );
            if url.is_null() {
                if !owned_scaled.is_null() {
                    CGImageRelease(owned_scaled);
                }
                return false;
            }
            const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
            let png_uti = CFStringCreateWithBytes(
                std::ptr::null(),
                b"public.png".as_ptr(),
                10,
                K_CF_STRING_ENCODING_UTF8,
                0,
            );
            if png_uti.is_null() {
                CFRelease(url);
                if !owned_scaled.is_null() {
                    CGImageRelease(owned_scaled);
                }
                return false;
            }
            let dest = CGImageDestinationCreateWithURL(url, png_uti, 1, std::ptr::null());
            CFRelease(png_uti);
            CFRelease(url);
            if dest.is_null() {
                if !owned_scaled.is_null() {
                    CGImageRelease(owned_scaled);
                }
                return false;
            }
            CGImageDestinationAddImage(dest, img_to_write, std::ptr::null());
            let finalized = CGImageDestinationFinalize(dest) != 0;
            CFRelease(dest as *const c_void);
            if !owned_scaled.is_null() {
                CGImageRelease(owned_scaled);
            }
            finalized
        })();
        objc_autoreleasePoolPop(pool);
        ok
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn extract_icon_via_nsworkspace_inproc(_file_path: &Path, _out_png: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nsworkspace_extracts_valid_128_png_for_macos_app() {
        let app = Path::new("/System/Applications/Calculator.app");
        if !app.exists() {
            return;
        }
        let out = std::env::temp_dir().join(format!("appcycle_ws_icon_{}.png", std::process::id()));
        let _ = std::fs::remove_file(&out);
        assert!(extract_icon_via_nsworkspace_inproc(app, &out));
        let bytes = std::fs::read(&out).expect("read png");
        assert!(bytes.len() > 100 && bytes.starts_with(PNG_MAGIC));
        // PNG IHDR width@16..20, height@20..24 must be 128x128
        assert_eq!(
            u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
            128
        );
        assert_eq!(
            u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
            128
        );
        let _ = std::fs::remove_file(&out);
    }
}
