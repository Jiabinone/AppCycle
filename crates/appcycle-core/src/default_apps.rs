use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, current_locale, pick_for};
use crate::i18n_core;
use crate::models::AppEntry;
use crate::security_profile::is_valid_bundle_id;

pub mod plan_import;
pub mod probe;
pub use plan_import::{
    DefaultAppImportApplyResult, DefaultAppImportEntry, DefaultAppImportPlan,
    DefaultAppImportStatus, apply_default_apps_import_plan, load_default_apps_export_file,
    plan_default_apps_import,
};
pub use probe::{
    CustomHandlerProbeResult, NormalizedProbeTarget, ProbeTargetKind, normalize_probe_input,
    probe_custom_handler, set_custom_handler,
};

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

const DEFAULT_SLOTS: &[(&str, &str, bool)] = &[
    ("https", "https", true),
    ("mailto", "mailto", true),
    ("markdown", "net.daringfireball.markdown", false),
    ("json", "public.json", false),
    ("yaml", "public.yaml", false),
    ("xml", "public.xml", false),
    ("csv", "public.comma-separated-values-text", false),
    ("plaintext", "public.plain-text", false),
    ("source", "public.source-code", false),
    ("shell", "public.shell-script", false),
    ("html", "public.html", false),
    ("pdf", "com.adobe.pdf", false),
    ("png", "public.png", false),
    ("svg", "public.svg-image", false),
    ("mp4", "public.mpeg-4", false),
    ("zip", "public.zip-archive", false),
];

fn slot_category(id: &str, loc: Locale) -> &'static str {
    match id {
        "yaml" | "xml" | "csv" | "shell" | "html" => pick_for(loc, "代码与文档", "Code & Docs"),
        "svg" => pick_for(loc, "媒体与归档", "Media & Archives"),
        _ => i18n_core::default_slot_category(id, loc),
    }
}

fn slot_label(id: &str, loc: Locale) -> &'static str {
    match id {
        "yaml" => pick_for(loc, "YAML 配置 (.yaml/.yml)", "YAML Config (.yaml/.yml)"),
        "xml" => pick_for(loc, "XML 文档 (.xml)", "XML Document (.xml)"),
        "csv" => pick_for(loc, "CSV 表格 (.csv)", "CSV Table (.csv)"),
        "shell" => pick_for(loc, "Shell 脚本 (.sh)", "Shell Script (.sh)"),
        "html" => pick_for(loc, "HTML 网页 (.html)", "HTML Page (.html)"),
        "svg" => pick_for(loc, "SVG 矢量图 (.svg)", "SVG Vector Image (.svg)"),
        _ => i18n_core::default_slot_label(id, loc),
    }
}

#[cfg(target_os = "macos")]
pub(super) mod macos_ls {
    use std::ffi::{CStr, c_char, c_void};

    type CFTypeRef = *const c_void;
    pub(super) type CFStringRef = *const c_void;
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
        pub(super) fn CFRelease(cf: CFTypeRef);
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

    pub(super) fn make_cf_string(s: &str) -> CFStringRef {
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

    pub(super) fn cf_string_to_rust(cf: CFStringRef) -> Option<String> {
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
            return Err(crate::i18n::pick(
                "创建 CoreFoundation 字符串失败",
                "Failed to create CoreFoundation string",
            )
            .into());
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
            Err(crate::i18n_core::fmt1(
                crate::i18n::current_locale(),
                "LaunchServices 返回错误码 ",
                "LaunchServices returned error code ",
                status,
            ))
        }
    }
}

fn friendly_bundle_name(bundle_id: &str, app_map: &HashMap<String, String>, loc: Locale) -> String {
    let low = bundle_id.to_lowercase();
    if let Some(name) = app_map.get(&low) {
        return name.clone();
    }
    if let Some(name) = i18n_core::friendly_apple_bundle_name(&low, loc) {
        return name.into();
    }
    bundle_id
        .rsplit('.')
        .next()
        .unwrap_or(bundle_id)
        .to_string()
}

pub(super) fn resolve_handlers_for_display(
    current: Option<&str>,
    raw_handlers: Vec<String>,
    apps: &[AppEntry],
    loc: Locale,
) -> (String, Vec<DefaultAppCandidate>) {
    let mut app_map = HashMap::new();
    for app in apps {
        if !app.bundle_id.is_empty() {
            app_map.insert(app.bundle_id.to_lowercase(), app.name.clone());
        }
    }
    let current_app_name = current
        .map(|b| friendly_bundle_name(b, &app_map, loc))
        .unwrap_or_else(|| pick_for(loc, "系统默认", "System Default").into());
    let mut candidates: Vec<DefaultAppCandidate> = raw_handlers
        .into_iter()
        .map(|bid| DefaultAppCandidate {
            display_name: friendly_bundle_name(&bid, &app_map, loc),
            bundle_id: bid,
        })
        .collect();
    let cur_low = current.unwrap_or("").to_lowercase();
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
    (current_app_name, candidates)
}

/// 读取常见文件类型与 URL Scheme 的当前默认打开应用与候选应用列表。
pub fn scan_default_app_slots(apps: &[AppEntry]) -> Vec<DefaultAppSlot> {
    let loc = current_locale();

    DEFAULT_SLOTS
        .iter()
        .map(|&(id, spec, is_url_scheme)| {
            #[cfg(target_os = "macos")]
            let (current, raw_handlers) = (
                macos_ls::get_default_handler(spec, is_url_scheme),
                macos_ls::list_all_handlers(spec, is_url_scheme),
            );
            #[cfg(not(target_os = "macos"))]
            let (current, raw_handlers): (Option<String>, Vec<String>) = (None, Vec::new());

            let (current_app_name, candidates) =
                resolve_handlers_for_display(current.as_deref(), raw_handlers, apps, loc);

            DefaultAppSlot {
                id: id.to_string(),
                category: slot_category(id, loc).to_string(),
                label: slot_label(id, loc).to_string(),
                spec: spec.to_string(),
                is_url_scheme,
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
    let loc = current_locale();
    if !is_valid_bundle_id(bundle_id) {
        return Err(i18n_core::err_invalid_bundle_id(bundle_id, loc));
    }
    let allowed = DEFAULT_SLOTS
        .iter()
        .any(|&(_, s, u)| s == spec && u == is_url_scheme);
    if !allowed {
        return Err(i18n_core::fmt1(
            loc,
            "不支持的文件类型或协议：",
            "Unsupported file type or URL scheme: ",
            spec,
        ));
    }
    #[cfg(target_os = "macos")]
    {
        let candidates = macos_ls::list_all_handlers(spec, is_url_scheme);
        if !candidates
            .iter()
            .any(|cand| cand.eq_ignore_ascii_case(bundle_id))
        {
            return Err(i18n_core::err_handler_not_registered(bundle_id, spec, loc));
        }
        if is_url_scheme && spec == "https" {
            macos_ls::set_default_handler("http", true, bundle_id)?;
        }
        macos_ls::set_default_handler(spec, is_url_scheme, bundle_id)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (spec, is_url_scheme, bundle_id);
        Err(pick_for(loc, "仅支持 macOS", "Supported on macOS only").into())
    }
}

pub fn is_code_text_slot(slot_id: &str) -> bool {
    matches!(
        slot_id,
        "markdown" | "json" | "yaml" | "xml" | "csv" | "plaintext" | "source" | "shell" | "html"
    )
}

/// 聚合可处理至少 2 个代码/文本槽位的常见编辑器候选，按可覆盖槽位数降序、名称升序排列（最多 8 个）。
pub fn common_code_editor_candidates(
    slots: &[DefaultAppSlot],
) -> Vec<(DefaultAppCandidate, usize)> {
    let mut counts: HashMap<String, (DefaultAppCandidate, usize)> = HashMap::new();
    for slot in slots.iter().filter(|s| is_code_text_slot(&s.id)) {
        let mut seen_in_slot = HashSet::new();
        for cand in &slot.candidates {
            let key = cand.bundle_id.to_lowercase();
            if key.is_empty() || !seen_in_slot.insert(key.clone()) {
                continue;
            }
            counts
                .entry(key)
                .and_modify(|(_, c)| *c += 1)
                .or_insert_with(|| (cand.clone(), 1));
        }
    }
    let mut out: Vec<(DefaultAppCandidate, usize)> = counts
        .into_values()
        .filter(|(_, count)| *count >= 2)
        .collect();
    out.sort_by(|(a, ca), (b, cb)| {
        cb.cmp(ca)
            .then_with(|| {
                a.display_name
                    .to_lowercase()
                    .cmp(&b.display_name.to_lowercase())
            })
            .then_with(|| a.bundle_id.to_lowercase().cmp(&b.bundle_id.to_lowercase()))
    });
    out.truncate(8);
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchDefaultResult {
    pub updated: usize,
    pub skipped: usize,
    pub failed: Vec<(String, String)>,
}

/// 批量将已注册给定 Bundle ID 的代码/文本类槽位统一设为该应用。
pub fn batch_set_code_editor(slots: &[DefaultAppSlot], bundle_id: &str) -> BatchDefaultResult {
    let loc = current_locale();
    let mut res = BatchDefaultResult::default();
    if !is_valid_bundle_id(bundle_id) {
        res.failed.push((
            bundle_id.to_string(),
            i18n_core::err_invalid_bundle_id(bundle_id, loc),
        ));
        return res;
    }
    for slot in slots.iter().filter(|s| is_code_text_slot(&s.id)) {
        let registered = slot
            .candidates
            .iter()
            .any(|c| c.bundle_id.eq_ignore_ascii_case(bundle_id));
        let already = slot
            .current_bundle_id
            .as_deref()
            .is_some_and(|cur| cur.eq_ignore_ascii_case(bundle_id));
        if !registered || already {
            res.skipped += 1;
            continue;
        }
        match set_default_app_for_slot(&slot.spec, slot.is_url_scheme, bundle_id) {
            Ok(()) => res.updated += 1,
            Err(e) => res.failed.push((slot.label.clone(), e)),
        }
    }
    res
}

/// 将当前默认应用槽位格式化为中英文 Markdown 表格摘要。
pub fn format_default_apps_markdown(slots: &[DefaultAppSlot], loc: Locale) -> String {
    let title = pick_for(loc, "# 默认应用配置方案", "# Default Apps Plan");
    if slots.is_empty() {
        let empty = pick_for(
            loc,
            "暂无默认应用配置记录。",
            "No default app records available.",
        );
        return format!("{title}\n\n{empty}\n");
    }
    let header = match loc {
        Locale::ZhHans => {
            "| 分类 | 类型 / 协议 | UTI / Scheme | 当前默认应用 | Bundle ID |\n| --- | --- | --- | --- | --- |"
        }
        Locale::En => {
            "| Category | Type / Scheme | UTI / Scheme | Current Default App | Bundle ID |\n| --- | --- | --- | --- | --- |"
        }
    };
    let mut lines = Vec::with_capacity(slots.len() + 3);
    lines.push(title.to_string());
    lines.push(String::new());
    lines.push(header.to_string());
    for s in slots {
        let bid = s.current_bundle_id.as_deref().unwrap_or("-");
        lines.push(format!(
            "| {} | {} | `{}` | {} | `{}` |",
            crate::fs_utils::escape_markdown_cell(&s.category),
            crate::fs_utils::escape_markdown_cell(&s.label),
            crate::fs_utils::escape_markdown_cell(&s.spec),
            crate::fs_utils::escape_markdown_cell(&s.current_app_name),
            crate::fs_utils::escape_markdown_cell(bid),
        ));
    }
    lines.join("\n") + "\n"
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultAppsExport {
    pub exported_at: String,
    pub slot_count: usize,
    pub slots: Vec<DefaultAppSlot>,
}

/// 将默认应用方案原子写入指定目录（0600 权限，拒绝符号链接）。
pub fn export_default_apps_json_to_dir(
    slots: &[DefaultAppSlot],
    dir: &Path,
) -> Result<PathBuf, String> {
    let loc = current_locale();
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            format!(
                "{}: {}",
                pick_for(loc, "创建导出目录失败", "Failed to create export directory"),
                e
            )
        })?;
    }
    let payload = DefaultAppsExport {
        exported_at: crate::fs_utils::now_timestamp_label(),
        slot_count: slots.len(),
        slots: slots.to_vec(),
    };
    let json = serde_json::to_string_pretty(&payload).map_err(|e| {
        format!(
            "{}: {}",
            pick_for(loc, "序列化 JSON 失败", "Failed to serialize JSON"),
            e
        )
    })?;
    let stamp = crate::fs_utils::compact_local_timestamp_now();
    let path =
        crate::fs_utils::unique_export_path(dir, &format!("AppCycle-DefaultApps-{stamp}"), "json");
    crate::fs_utils::write_file_atomic_nofollow(&path, json.as_bytes(), 0o600)?;
    Ok(path)
}

pub fn export_default_apps_json(slots: &[DefaultAppSlot]) -> Result<PathBuf, String> {
    let loc = current_locale();
    let home = crate::fs_utils::home_dir().ok_or_else(|| i18n_core::err_no_home_dir(loc))?;
    export_default_apps_json_to_dir(slots, &home.join("Downloads"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_slot(
        id: &str,
        spec: &str,
        current: Option<&str>,
        cands: &[(&str, &str)],
    ) -> DefaultAppSlot {
        DefaultAppSlot {
            id: id.to_string(),
            category: slot_category(id, Locale::En).to_string(),
            label: slot_label(id, Locale::En).to_string(),
            spec: spec.to_string(),
            is_url_scheme: id == "https" || id == "mailto",
            current_bundle_id: current.map(str::to_string),
            current_app_name: current.unwrap_or("System Default").to_string(),
            candidates: cands
                .iter()
                .map(|(bid, name)| DefaultAppCandidate {
                    bundle_id: (*bid).to_string(),
                    display_name: (*name).to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn new_developer_slots_have_zh_and_en_labels_and_categories() {
        for id in ["yaml", "xml", "csv", "shell", "html", "svg"] {
            assert!(DEFAULT_SLOTS.iter().any(|d| d.0 == id));
            assert!(!slot_category(id, Locale::ZhHans).is_empty());
            assert!(!slot_category(id, Locale::En).is_empty());
            assert_ne!(slot_label(id, Locale::ZhHans), slot_label(id, Locale::En));
        }
        assert!(is_code_text_slot("yaml") && is_code_text_slot("shell"));
        assert!(!is_code_text_slot("https") && !is_code_text_slot("svg"));
    }

    #[test]
    fn common_code_editor_candidates_aggregates_dedups_filters_and_sorts() {
        let mut many_cands: Vec<(&str, &str)> = vec![
            ("com.todesktop.230313mzl4w4u92", "Cursor"),
            ("com.todesktop.230313mzl4w4u92", "Cursor"),
            ("com.microsoft.VSCode", "VS Code"),
            ("dev.zed.Zed", "Zed"),
            ("com.onlyone.app", "OnlyOne"),
        ];
        let extra = [
            ("org.vim.MacVim", "MacVim"),
            ("com.barebones.bbedit", "BBEdit"),
            ("abnerworks.Typora", "Typora"),
            ("com.sublimetext.4", "Sublime Text"),
            ("com.jetbrains.intellij", "IntelliJ"),
            ("com.panic.Nova", "Nova"),
        ];
        many_cands.extend_from_slice(&extra);
        let mut shared_two = vec![
            ("com.todesktop.230313mzl4w4u92", "Cursor"),
            ("com.microsoft.VSCode", "VS Code"),
            ("dev.zed.Zed", "Zed"),
        ];
        shared_two.extend_from_slice(&extra);
        let slots = vec![
            sample_slot(
                "https",
                "https",
                None,
                &[("com.todesktop.230313mzl4w4u92", "Cursor")],
            ),
            sample_slot("markdown", "net.daringfireball.markdown", None, &many_cands),
            sample_slot("json", "public.json", None, &shared_two),
            sample_slot(
                "yaml",
                "public.yaml",
                None,
                &[("com.todesktop.230313mzl4w4u92", "Cursor")],
            ),
        ];

        let agg = common_code_editor_candidates(&slots);
        assert_eq!(agg.len(), 8);
        assert_eq!((agg[0].0.display_name.as_str(), agg[0].1), ("Cursor", 3));
        assert_eq!((agg[1].0.display_name.as_str(), agg[1].1), ("BBEdit", 2));
        assert!(!agg.iter().any(|(c, _)| c.bundle_id == "com.onlyone.app"));
    }

    #[test]
    fn batch_set_code_editor_skips_already_and_unregistered_and_rejects_invalid_bid() {
        let slots = vec![
            sample_slot(
                "https",
                "https",
                None,
                &[("com.microsoft.VSCode", "VS Code")],
            ),
            sample_slot(
                "markdown",
                "net.daringfireball.markdown",
                Some("com.microsoft.VSCode"),
                &[("com.microsoft.VSCode", "VS Code")],
            ),
            sample_slot("json", "public.json", None, &[("dev.zed.Zed", "Zed")]),
        ];
        let res = batch_set_code_editor(&slots, "com.microsoft.VSCode");
        assert_eq!((res.updated, res.skipped, res.failed.len()), (0, 2, 0));

        let invalid = batch_set_code_editor(&slots, "bad id!");
        assert_eq!((invalid.updated, invalid.failed.len()), (0, 1));
    }

    #[test]
    fn format_default_apps_markdown_handles_empty_and_bilingual_tables() {
        assert!(format_default_apps_markdown(&[], Locale::ZhHans).contains("默认应用"));
        assert!(format_default_apps_markdown(&[], Locale::En).contains("Default Apps"));

        let mut slot = sample_slot(
            "yaml",
            "public.yaml",
            Some("dev.zed.Zed"),
            &[("dev.zed.Zed", "Zed")],
        );
        slot.current_app_name = "Zed | Preview".to_string();
        let slots = vec![slot];
        let md_zh = format_default_apps_markdown(&slots, Locale::ZhHans);
        let md_en = format_default_apps_markdown(&slots, Locale::En);
        assert!(md_zh.contains("| 分类 |") && md_en.contains("| Category |"));
        assert!(md_zh.contains("Zed \\| Preview") && md_en.contains("`dev.zed.Zed`"));
    }

    #[test]
    fn export_default_apps_json_to_dir_writes_0600_and_roundtrips() {
        let tmp =
            std::env::temp_dir().join(format!("appcycle-defapps-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let slots = vec![sample_slot(
            "yaml",
            "public.yaml",
            Some("dev.zed.Zed"),
            &[("dev.zed.Zed", "Zed")],
        )];
        let path = export_default_apps_json_to_dir(&slots, &tmp).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("AppCycle-DefaultApps-") && name.ends_with(".json"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let parsed: DefaultAppsExport =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed.slot_count, 1);
        assert_eq!(parsed.slots, slots);

        let path2 = export_default_apps_json_to_dir(&[], &tmp).unwrap();
        assert_ne!(path2, path);
        assert!(path.exists());
        let parsed_first: DefaultAppsExport =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed_first.slot_count, 1);
        let parsed_second: DefaultAppsExport =
            serde_json::from_str(&std::fs::read_to_string(&path2).unwrap()).unwrap();
        assert_eq!(parsed_second.slot_count, 0);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
