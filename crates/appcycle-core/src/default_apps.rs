use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::models::AppEntry;
use crate::security_profile::is_valid_bundle_id;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultAppCandidate {
    pub bundle_id: String,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultAppSlot {
    pub id: String,
    pub category: String,
    pub label: String,
    pub spec: String,
    pub is_url_scheme: bool,
    pub current_bundle_id: Option<String>,
    pub current_app_name: String,
    pub candidates: Vec<DefaultAppCandidate>,
}

struct SlotDef {
    id: &'static str,
    category: &'static str,
    label: &'static str,
    spec: &'static str,
    is_url_scheme: bool,
}

const DEFAULT_SLOTS: &[SlotDef] = &[
    SlotDef {
        id: "https",
        category: "网络与通讯",
        label: "默认浏览器 (HTTPS)",
        spec: "https",
        is_url_scheme: true,
    },
    SlotDef {
        id: "mailto",
        category: "网络与通讯",
        label: "默认邮件客户端 (mailto)",
        spec: "mailto",
        is_url_scheme: true,
    },
    SlotDef {
        id: "markdown",
        category: "代码与文档",
        label: "Markdown 文档 (.md)",
        spec: "net.daringfireball.markdown",
        is_url_scheme: false,
    },
    SlotDef {
        id: "json",
        category: "代码与文档",
        label: "JSON 配置文件 (.json)",
        spec: "public.json",
        is_url_scheme: false,
    },
    SlotDef {
        id: "plaintext",
        category: "代码与文档",
        label: "纯文本文件 (.txt)",
        spec: "public.plain-text",
        is_url_scheme: false,
    },
    SlotDef {
        id: "source",
        category: "代码与文档",
        label: "通用源码文件",
        spec: "public.source-code",
        is_url_scheme: false,
    },
    SlotDef {
        id: "pdf",
        category: "媒体与归档",
        label: "PDF 文档 (.pdf)",
        spec: "com.adobe.pdf",
        is_url_scheme: false,
    },
    SlotDef {
        id: "png",
        category: "媒体与归档",
        label: "PNG 图片 (.png)",
        spec: "public.png",
        is_url_scheme: false,
    },
    SlotDef {
        id: "mp4",
        category: "媒体与归档",
        label: "MP4 视频 (.mp4)",
        spec: "public.mpeg-4",
        is_url_scheme: false,
    },
    SlotDef {
        id: "zip",
        category: "媒体与归档",
        label: "ZIP 压缩包 (.zip)",
        spec: "public.zip-archive",
        is_url_scheme: false,
    },
];

#[cfg(target_os = "macos")]
mod macos_ls {
    use std::ffi::{CStr, c_char, c_void};

    type CFTypeRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFArrayRef = *const c_void;
    type CFAllocatorRef = *const c_void;
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_LS_ROLES_ALL: u32 = 0xFFFF_FFFF;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithBytes(
            alloc: CFAllocatorRef,
            bytes: *const u8,
            num_bytes: isize,
            encoding: u32,
            is_external: u8,
        ) -> CFStringRef;
        fn CFStringGetCString(
            the_string: CFStringRef,
            buffer: *mut c_char,
            buffer_size: isize,
            encoding: u32,
        ) -> u8;
        fn CFArrayGetCount(the_array: CFArrayRef) -> isize;
        fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: isize) -> CFTypeRef;
        fn CFArrayGetTypeID() -> usize;
        fn CFGetTypeID(cf: CFTypeRef) -> usize;
        fn CFStringGetTypeID() -> usize;
        fn CFRelease(cf: CFTypeRef);
    }

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn LSCopyDefaultRoleHandlerForContentType(
            in_content_type: CFStringRef,
            in_role: u32,
        ) -> CFStringRef;
        fn LSCopyAllRoleHandlersForContentType(
            in_content_type: CFStringRef,
            in_role: u32,
        ) -> CFArrayRef;
        fn LSSetDefaultRoleHandlerForContentType(
            in_content_type: CFStringRef,
            in_role: u32,
            in_handler_bundle_id: CFStringRef,
        ) -> i32;
        fn LSCopyDefaultHandlerForURLScheme(in_url_scheme: CFStringRef) -> CFStringRef;
        fn LSCopyAllHandlersForURLScheme(in_url_scheme: CFStringRef) -> CFArrayRef;
        fn LSSetDefaultHandlerForURLScheme(
            in_url_scheme: CFStringRef,
            in_handler_bundle_id: CFStringRef,
        ) -> i32;
    }

    fn make_cf_string(s: &str) -> CFStringRef {
        // SAFETY: 传入有效 UTF-8 字节指针与长度，返回值由调用方负责 CFRelease。
        unsafe {
            CFStringCreateWithBytes(
                std::ptr::null(),
                s.as_ptr(),
                s.len() as isize,
                K_CF_STRING_ENCODING_UTF8,
                0,
            )
        }
    }

    fn cf_string_to_rust(cf: CFStringRef) -> Option<String> {
        if cf.is_null() {
            return None;
        }
        // SAFETY: cf 非空，先校验其确为 CFString 类型再提取 UTF-8 内容。
        if unsafe { CFGetTypeID(cf) != CFStringGetTypeID() } {
            return None;
        }
        let mut buf: [c_char; 1024] = [0; 1024];
        // SAFETY: cf 为有效 CFString 且 buf 具备 1024 字节容量存放 NUL 结尾 UTF-8 字符串。
        let ok = unsafe {
            CFStringGetCString(
                cf,
                buf.as_mut_ptr(),
                buf.len() as isize,
                K_CF_STRING_ENCODING_UTF8,
            )
        };
        if ok == 0 {
            return None;
        }
        // SAFETY: CFStringGetCString 返回非零时保证 buf 为 NUL 结尾有效 C 字符串。
        let cstr = unsafe { CStr::from_ptr(buf.as_ptr()) };
        let s = cstr.to_string_lossy().trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }

    pub fn get_default_handler(spec: &str, is_url_scheme: bool) -> Option<String> {
        let cf_spec = make_cf_string(spec);
        if cf_spec.is_null() {
            return None;
        }
        // SAFETY: cf_spec 有效，返回值如非空则归属调用方并在转换后释放。
        unsafe {
            let h = if is_url_scheme {
                LSCopyDefaultHandlerForURLScheme(cf_spec)
            } else {
                LSCopyDefaultRoleHandlerForContentType(cf_spec, K_LS_ROLES_ALL)
            };
            CFRelease(cf_spec);
            let s = cf_string_to_rust(h);
            if !h.is_null() {
                CFRelease(h);
            }
            s
        }
    }

    pub fn list_all_handlers(spec: &str, is_url_scheme: bool) -> Vec<String> {
        let cf_spec = make_cf_string(spec);
        if cf_spec.is_null() {
            return Vec::new();
        }
        let mut out = Vec::new();
        // SAFETY: cf_spec 有效，arr 归属调用方，数组内元素借用不单独释放。
        unsafe {
            let arr = if is_url_scheme {
                LSCopyAllHandlersForURLScheme(cf_spec)
            } else {
                LSCopyAllRoleHandlersForContentType(cf_spec, K_LS_ROLES_ALL)
            };
            CFRelease(cf_spec);
            if !arr.is_null() {
                if CFGetTypeID(arr) == CFArrayGetTypeID() {
                    let count = CFArrayGetCount(arr).clamp(0, 64);
                    for i in 0..count {
                        let elem = CFArrayGetValueAtIndex(arr, i);
                        if let Some(bid) = cf_string_to_rust(elem)
                            && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&bid))
                        {
                            out.push(bid);
                        }
                    }
                }
                CFRelease(arr);
            }
        }
        out
    }

    pub fn set_default_handler(
        spec: &str,
        is_url_scheme: bool,
        bundle_id: &str,
    ) -> Result<(), String> {
        let cf_spec = make_cf_string(spec);
        let cf_bid = make_cf_string(bundle_id);
        if cf_spec.is_null() || cf_bid.is_null() {
            unsafe {
                if !cf_spec.is_null() {
                    CFRelease(cf_spec);
                }
                if !cf_bid.is_null() {
                    CFRelease(cf_bid);
                }
            }
            return Err("创建 CoreFoundation 字符串失败".into());
        }
        // SAFETY: 两个 CFStringRef 均有效，调用后立即释放。
        let status = unsafe {
            let code = if is_url_scheme {
                LSSetDefaultHandlerForURLScheme(cf_spec, cf_bid)
            } else {
                LSSetDefaultRoleHandlerForContentType(cf_spec, K_LS_ROLES_ALL, cf_bid)
            };
            CFRelease(cf_spec);
            CFRelease(cf_bid);
            code
        };
        if status == 0 {
            Ok(())
        } else {
            Err(format!("LaunchServices 返回错误码 {}", status))
        }
    }
}

fn friendly_bundle_name(bundle_id: &str, app_map: &HashMap<String, String>) -> String {
    if let Some(name) = app_map.get(&bundle_id.to_lowercase()) {
        return name.clone();
    }
    match bundle_id.to_lowercase().as_str() {
        "com.apple.safari" => "Safari".into(),
        "com.apple.mail" => "邮件 (Mail)".into(),
        "com.apple.preview" => "预览 (Preview)".into(),
        "com.apple.textedit" => "文本编辑 (TextEdit)".into(),
        "com.apple.quicktimeplayerx" => "QuickTime Player".into(),
        "com.apple.archiveutility" => "归档实用工具".into(),
        _ => bundle_id
            .rsplit('.')
            .next()
            .unwrap_or(bundle_id)
            .to_string(),
    }
}

/// 读取常见文件类型与 URL Scheme 的当前默认打开应用与候选应用列表。
pub fn scan_default_app_slots(apps: &[AppEntry]) -> Vec<DefaultAppSlot> {
    let mut app_map = HashMap::new();
    for app in apps {
        if !app.bundle_id.is_empty() {
            app_map.insert(app.bundle_id.to_lowercase(), app.name.clone());
        }
    }

    DEFAULT_SLOTS
        .iter()
        .map(|def| {
            #[cfg(target_os = "macos")]
            let (current, raw_handlers) = (
                macos_ls::get_default_handler(def.spec, def.is_url_scheme),
                macos_ls::list_all_handlers(def.spec, def.is_url_scheme),
            );
            #[cfg(not(target_os = "macos"))]
            let (current, raw_handlers): (Option<String>, Vec<String>) = (None, Vec::new());

            let current_app_name = current
                .as_deref()
                .map(|b| friendly_bundle_name(b, &app_map))
                .unwrap_or_else(|| "系统默认".into());

            let mut candidates: Vec<DefaultAppCandidate> = raw_handlers
                .into_iter()
                .map(|bid| DefaultAppCandidate {
                    display_name: friendly_bundle_name(&bid, &app_map),
                    bundle_id: bid,
                })
                .collect();
            let cur_low = current.as_deref().unwrap_or("").to_lowercase();
            candidates.sort_by(|a, b| {
                let a_cur = !cur_low.is_empty() && a.bundle_id.to_lowercase() == cur_low;
                let b_cur = !cur_low.is_empty() && b.bundle_id.to_lowercase() == cur_low;
                b_cur.cmp(&a_cur).then_with(|| {
                    a.display_name
                        .to_lowercase()
                        .cmp(&b.display_name.to_lowercase())
                })
            });
            candidates.truncate(18);

            DefaultAppSlot {
                id: def.id.to_string(),
                category: def.category.to_string(),
                label: def.label.to_string(),
                spec: def.spec.to_string(),
                is_url_scheme: def.is_url_scheme,
                current_bundle_id: current,
                current_app_name,
                candidates,
            }
        })
        .collect()
}

/// 将指定 UTI / URL Scheme 的默认打开方式切换为给定 Bundle ID。
pub fn set_default_app_for_slot(
    spec: &str,
    is_url_scheme: bool,
    bundle_id: &str,
) -> Result<(), String> {
    if !is_valid_bundle_id(bundle_id) {
        return Err(format!("无效的 Bundle ID：{}", bundle_id));
    }
    let allowed = DEFAULT_SLOTS
        .iter()
        .any(|d| d.spec == spec && d.is_url_scheme == is_url_scheme);
    if !allowed {
        return Err(format!("不支持的文件类型或协议：{}", spec));
    }
    #[cfg(target_os = "macos")]
    {
        let candidates = macos_ls::list_all_handlers(spec, is_url_scheme);
        if !candidates
            .iter()
            .any(|cand| cand.eq_ignore_ascii_case(bundle_id))
        {
            return Err(format!(
                "目标应用 {} 不在系统已注册的 {} 处理程序列表中",
                bundle_id, spec
            ));
        }
        if is_url_scheme && spec == "https" {
            macos_ls::set_default_handler("http", true, bundle_id)?;
        }
        macos_ls::set_default_handler(spec, is_url_scheme, bundle_id)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (spec, is_url_scheme, bundle_id);
        Err("仅支持 macOS".into())
    }
}
