use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use crate::fs_utils::home_dir;

fn icon_cache_dir() -> Option<PathBuf> {
    let dir = home_dir()?.join("Library/Caches/com.appcycle.desktop/icons");
    let _ = std::fs::create_dir_all(&dir);
    let meta = std::fs::symlink_metadata(&dir).ok()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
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

/// 清空本地提取缓存的应用图标目录（严格拒软链目录与软链文件）。
pub fn clear_icon_cache() -> Result<usize, String> {
    let Some(dir) = home_dir().map(|h| h.join("Library/Caches/com.appcycle.desktop/icons")) else {
        return Err("无法定位缓存目录".into());
    };
    let Ok(dmeta) = std::fs::symlink_metadata(&dir) else {
        return Ok(0);
    };
    if dmeta.file_type().is_symlink() || !dmeta.is_dir() {
        return Err("图标缓存目录为符号链接或非目录，已拒绝清理".into());
    }
    let mut removed = 0usize;
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| format!("读取缓存目录失败: {}", e))?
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
    Ok(removed)
}

/// 从 `.app/Contents/Resources` 提取并转换图标为缓存 `128x128` PNG。
pub fn extract_app_icon(
    app_path: &Path,
    bundle_id: &str,
    icon_file: Option<&str>,
) -> Option<PathBuf> {
    let cache_dir = icon_cache_dir()?;
    let prefix: String = bundle_id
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
    let hash = fnv1a_64(bundle_id.as_bytes());
    let out_png = cache_dir.join(format!("{}_{:016x}.png", prefix, hash));
    if let Ok(meta) = std::fs::symlink_metadata(&out_png) {
        if meta.file_type().is_symlink() || !meta.is_file() {
            return None;
        }
        return Some(out_png);
    }

    let resources = app_path.join("Contents/Resources");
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

    let app_canon = app_path.canonicalize().ok()?;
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
    {
        let status = Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", "-Z", "128"])
            .arg(&icns_path)
            .arg("--out")
            .arg(&out_png)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .ok();

        if status.is_some_and(|s| s.success()) && out_png.exists() {
            return Some(out_png);
        }
    }

    // 兜底：对仅含 Assets.car（如 Apple Silicon iOS Wrapper App / 现代图标集）走原生 NSWorkspace 提取
    if extract_icon_via_nsworkspace(&app_canon, &out_png) && out_png.exists() {
        Some(out_png)
    } else {
        None
    }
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

/// 通过 macOS 原生 `NSWorkspace.sharedWorkspace.iconForFile:` 提取 128×128 PNG（兼容 Assets.car 与 iOS Wrapper App）。
/// 说明：当前通过全局 `Mutex<()>` 串行化调用以消除多线程并发竞态并拒绝写入已有软链目标，
/// 但尚未将 AppKit 调用迁回主线程（后台扫描/单测无主线程 RunLoop）；后续可迁至纯线程安全资源解析。
#[cfg(target_os = "macos")]
pub(crate) fn extract_icon_via_nsworkspace(file_path: &Path, out_png: &Path) -> bool {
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
            let cg_img = msg_cg(
                ns_img,
                sel_registerName(c"CGImageForProposedRect:context:hints:".as_ptr()),
                &mut rect,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if cg_img.is_null() {
                return false;
            }

            let url = CFURLCreateFromFileSystemRepresentation(
                std::ptr::null(),
                out_bytes.as_ptr(),
                out_bytes.len() as isize,
                0,
            );
            if url.is_null() {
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
                return false;
            }
            let dest = CGImageDestinationCreateWithURL(url, png_uti, 1, std::ptr::null());
            CFRelease(png_uti);
            CFRelease(url);
            if dest.is_null() {
                return false;
            }
            CGImageDestinationAddImage(dest, cg_img, std::ptr::null());
            let finalized = CGImageDestinationFinalize(dest) != 0;
            CFRelease(dest as *const c_void);
            finalized
        })();
        objc_autoreleasePoolPop(pool);
        ok
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn extract_icon_via_nsworkspace(_file_path: &Path, _out_png: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nsworkspace_extracts_valid_png_for_macos_app() {
        let app = Path::new("/System/Applications/Calculator.app");
        if !app.exists() {
            return;
        }
        let out = std::env::temp_dir().join(format!("appcycle_ws_icon_{}.png", std::process::id()));
        let _ = std::fs::remove_file(&out);
        assert!(extract_icon_via_nsworkspace(app, &out));
        let bytes = std::fs::read(&out).expect("read png");
        assert!(bytes.len() > 100 && bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        let _ = std::fs::remove_file(&out);
    }
}
