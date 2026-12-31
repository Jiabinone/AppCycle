use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::extensions::{ExtensionItem, ExtensionKind};
use crate::fs_utils::{expand_home, home_dir};
use crate::i18n::{current_locale, pick_for};
use crate::i18n_core;
use crate::models::AppEntry;

#[path = "extensions_clean/ops.rs"]
pub mod ops;
#[path = "extensions_clean/report.rs"]
mod report;

pub use ops::{
    BatchOrphanCleanSummary, UserOrphanCleanCandidate, batch_remove_user_orphan_extensions,
    collect_user_orphan_cleanup_candidates, is_app_plugin_enabled, is_toggleable_app_plugin,
    is_valid_pluginkit_identifier, toggle_app_plugin,
};
pub use report::{
    ExtensionsAuditSummary, export_extensions_json_to_dir, export_extensions_json_to_downloads,
    format_extensions_markdown, matches_extension_query, summarize_extensions,
};

/// 排除共享托管/巨型多产品平台前缀，避免不同独立软件误认作同一宿主。
const SHARED_VENDOR_PREFIXES: &[&str] = &[
    "com.github.",
    "io.github.",
    "org.jetbrains.",
    "com.google.",
    "com.microsoft.",
    "com.adobe.",
    "org.mozilla.",
    "org.apache.",
    "net.sourceforge.",
];

fn bundle_vendor_prefix(bundle_id: &str) -> Option<String> {
    let parts: Vec<&str> = bundle_id.split('.').collect();
    if parts.len() >= 2 && parts[1].len() >= 3 {
        let prefix = format!("{}.{}.", parts[0].to_lowercase(), parts[1].to_lowercase());
        if SHARED_VENDOR_PREFIXES.contains(&prefix.as_str()) {
            return None;
        }
        Some(prefix)
    } else {
        None
    }
}

/// 标记未匹配到已安装宿主应用与输入法的独立 QuickLook / Spotlight 插件。
/// 当 `apps` 为空（应用列表尚未就绪）时直接跳过，避免将正常插件误标。
pub fn mark_orphan_extensions(items: &mut [ExtensionItem], apps: &[AppEntry]) {
    if apps.is_empty() {
        return;
    }
    let mut known_vendors: HashSet<String> = HashSet::new();
    let mut known_names: Vec<String> = Vec::new();
    for app in apps {
        if let Some(vp) = bundle_vendor_prefix(&app.bundle_id) {
            known_vendors.insert(vp);
        }
        let low_name = app.name.trim().to_lowercase();
        if low_name.len() >= 4 {
            known_names.push(low_name);
        }
    }
    for it in items
        .iter()
        .filter(|i| i.kind == ExtensionKind::InputMethod)
    {
        if let Some(vp) = bundle_vendor_prefix(&it.identifier) {
            known_vendors.insert(vp);
        }
        let low_name = it.name.trim().to_lowercase();
        if low_name.len() >= 4 {
            known_names.push(low_name);
        }
    }
    for item in items.iter_mut() {
        if item.kind != ExtensionKind::QuickLookOrSpotlight || item.host_app.is_some() {
            continue;
        }
        let matched_vendor =
            bundle_vendor_prefix(&item.identifier).is_some_and(|vp| known_vendors.contains(&vp));
        let low_name = item.name.trim().to_lowercase();
        let matched_name = low_name.len() >= 4
            && known_names
                .iter()
                .any(|n| low_name.contains(n.as_str()) || n.contains(low_name.as_str()));
        if !matched_vendor && !matched_name {
            item.orphan_residual = true;
        }
    }
}

fn verify_owned_non_symlink_dir(path: &Path, expected_uid: u32) -> Result<(), String> {
    let loc = current_locale();
    let meta = std::fs::symlink_metadata(path).map_err(|e| {
        i18n_core::fmt2(
            loc,
            "无法校验目录 ",
            "Failed to verify directory ",
            path.display(),
            "：",
            ": ",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(i18n_core::fmt1(
            loc,
            "拒绝符号链接或非目录路径：",
            "Rejected symlink or non-directory path: ",
            path.display(),
        ));
    }
    if meta.uid() != expected_uid {
        return Err(i18n_core::fmt1(
            loc,
            "目录属主不匹配：",
            "Directory owner mismatch: ",
            path.display(),
        ));
    }
    if (meta.mode() & 0o022) != 0 {
        return Err(i18n_core::fmt1(
            loc,
            "目录可被组或其他用户写入：",
            "Directory is writable by group or others: ",
            path.display(),
        ));
    }
    Ok(())
}

fn validate_user_standalone_extension_path(
    abs_path: &Path,
    check_fs_chain: bool,
) -> Result<(), String> {
    let loc = current_locale();
    let Some(home) = home_dir() else {
        return Err(i18n_core::err_no_home_dir(loc));
    };
    let p_str = abs_path.to_string_lossy();
    if p_str.bytes().any(|b| b < 0x20 || b == 0x7f) || p_str.contains("..") {
        return Err(pick_for(
            loc,
            "路径包含非法控制字符或目录穿越",
            "Path contains invalid control characters or directory traversal",
        )
        .into());
    }
    let lib = home.join("Library");
    let dirs: [(PathBuf, &[&str]); 3] = [
        (lib.join("QuickLook"), &[".qlgenerator"]),
        (lib.join("Spotlight"), &[".mdimporter"]),
        (lib.join("Input Methods"), &[".app", ".bundle"]),
    ];
    for (dir, exts) in dirs {
        if abs_path.parent() == Some(dir.as_path())
            && let Some(fname) = abs_path.file_name().and_then(|s| s.to_str())
            && !fname.is_empty()
            && !fname.starts_with('.')
            && !fname.starts_with('-')
            && !fname.to_lowercase().starts_with("com.apple.")
            && exts.iter().any(|e| fname.to_lowercase().ends_with(e))
        {
            if check_fs_chain {
                let home_meta = std::fs::symlink_metadata(&home).map_err(|e| {
                    i18n_core::fmt1(
                        loc,
                        "无法校验用户主目录：",
                        "Failed to verify home directory: ",
                        e,
                    )
                })?;
                if home_meta.file_type().is_symlink() || !home_meta.is_dir() {
                    return Err(pick_for(
                        loc,
                        "用户主目录为符号链接或非目录，已拒绝",
                        "Home directory is a symlink or not a directory; rejected",
                    )
                    .into());
                }
                let uid = home_meta.uid();
                verify_owned_non_symlink_dir(&lib, uid)?;
                verify_owned_non_symlink_dir(&dir, uid)?;
            }
            return Ok(());
        }
    }
    Err(pick_for(
        loc,
        "该路径不在用户级独立插件安全白名单内",
        "Path is not in the user standalone plugin allowlist",
    )
    .into())
}

/// 校验路径是否属于允许一键移除的独立插件白名单（系统级或用户级直接子项）。
pub fn is_removable_standalone_extension_path(abs_path: &Path) -> bool {
    crate::admin_session::validate_system_extension_path(abs_path).is_ok()
        || validate_user_standalone_extension_path(abs_path, false).is_ok()
}

/// 检测输入法 bundle 当前是否正有活跃进程在运行（精确匹配 `<bundle>/Contents/MacOS/` 前缀）。
pub fn is_input_method_running(abs_path: &Path) -> bool {
    let needle = format!("{}/Contents/MacOS/", abs_path.to_string_lossy());
    let Ok(out) = Command::new("/bin/ps").args(["-axo", "args"]).output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|line| line.contains(&needle))
}

fn verify_target_bundle_safe(abs: &Path, require_info_plist: bool) -> Result<(), String> {
    let loc = current_locale();
    let meta = std::fs::symlink_metadata(abs).map_err(|e| {
        i18n_core::fmt2(
            loc,
            "无法访问目标插件 ",
            "Cannot access target plugin ",
            abs.display(),
            "：",
            ": ",
            e,
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            loc,
            "目标不是合法插件目录或为符号链接，已拒绝移除",
            "Target is not a valid plugin directory or is a symlink; removal rejected",
        )
        .into());
    }
    let contents = abs.join("Contents");
    match std::fs::symlink_metadata(&contents) {
        Ok(cmeta) => {
            if cmeta.file_type().is_symlink() || !cmeta.is_dir() {
                return Err(pick_for(
                    loc,
                    "插件 Contents 为符号链接或非目录，已拒绝移除",
                    "Plugin Contents is a symlink or not a directory; removal rejected",
                )
                .into());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !require_info_plist => {}
        Err(e) => {
            return Err(i18n_core::fmt1(
                loc,
                "插件缺少或无法校验 Contents 目录：",
                "Plugin Contents directory is missing or unverifiable: ",
                e,
            ));
        }
    }
    let plist_path = contents.join("Info.plist");
    match std::fs::symlink_metadata(&plist_path) {
        Ok(pmeta) => {
            if pmeta.file_type().is_symlink() || !pmeta.is_file() {
                return Err(pick_for(
                    loc,
                    "插件 Info.plist 为符号链接或非常规文件，已拒绝移除",
                    "Plugin Info.plist is a symlink or not a regular file; removal rejected",
                )
                .into());
            }
            let val = crate::plist_safe::read_plist_value_safe(&plist_path).map_err(|e| {
                i18n_core::fmt1(
                    loc,
                    "插件 Info.plist 解析失败，已拒绝移除：",
                    "Failed to parse plugin Info.plist; removal rejected: ",
                    e,
                )
            })?;
            let Some(dict) = val.as_dictionary() else {
                return Err(pick_for(
                    loc,
                    "插件 Info.plist 结构异常，已拒绝移除",
                    "Invalid plugin Info.plist structure; removal rejected",
                )
                .into());
            };
            let bid = dict
                .get("CFBundleIdentifier")
                .and_then(|v| v.as_string())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if require_info_plist && bid.is_none() {
                return Err(pick_for(
                    loc,
                    "系统插件缺少有效 CFBundleIdentifier，已拒绝移除",
                    "System plugin is missing a valid CFBundleIdentifier; removal rejected",
                )
                .into());
            }
            if let Some(b) = bid
                && b.to_lowercase().starts_with("com.apple.")
            {
                return Err(pick_for(
                    loc,
                    "系统核心扩展受白名单保护，禁止移除",
                    "Core system extensions are protected and cannot be removed",
                )
                .into());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !require_info_plist => {}
        Err(e) => {
            return Err(i18n_core::fmt1(
                loc,
                "插件缺少或无法校验 Info.plist：",
                "Plugin Info.plist is missing or unverifiable: ",
                e,
            ));
        }
    }
    Ok(())
}

/// 安全移除独立的 QuickLook / Spotlight / 输入法插件（白名单前置校验 + fail-closed + 运行中输入法保护）。
pub fn remove_standalone_extension(path_str: &str, use_trash: bool) -> Result<(), String> {
    let abs = expand_home(path_str);
    let is_system = crate::admin_session::validate_system_extension_path(&abs).is_ok();
    if !is_system {
        validate_user_standalone_extension_path(&abs, true)?;
    }

    verify_target_bundle_safe(&abs, is_system)?;

    if abs.to_string_lossy().contains("/Library/Input Methods/") && is_input_method_running(&abs) {
        return Err(pick_for(
            current_locale(),
            "该输入法正在运行中，请先切换为其他输入法并在系统设置中停用后再移除",
            "This input method is currently running. Switch to another input method and disable it in System Settings before removing",
        )
        .into());
    }

    if is_system {
        crate::admin_session::session_remove_system_extension(&abs)?;
    } else {
        crate::trash::remove_item(&abs.to_string_lossy(), use_trash)?;
    }

    if abs
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("qlgenerator"))
    {
        let _ = Command::new("/usr/bin/qlmanage").arg("-r").output();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_target_bundle_safe_fails_closed_on_bad_or_symlink_plist() {
        let root = std::env::temp_dir().join(format!("appcycle_ext_safe_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let b1 = root.join("BadPlist.qlgenerator");
        std::fs::create_dir_all(b1.join("Contents")).expect("mkdir");
        std::fs::write(b1.join("Contents/Info.plist"), b"not-a-valid-plist").expect("write");
        assert!(verify_target_bundle_safe(&b1, true).is_err());

        let b2 = root.join("SymlinkPlist.qlgenerator");
        std::fs::create_dir_all(b2.join("Contents")).expect("mkdir");
        let outside = root.join("outside.plist");
        std::fs::write(&outside, b"<plist><dict/></plist>").expect("write");
        std::os::unix::fs::symlink(&outside, b2.join("Contents/Info.plist")).expect("symlink");
        assert!(verify_target_bundle_safe(&b2, true).is_err());

        let b3 = root.join("AppleInside.qlgenerator");
        std::fs::create_dir_all(b3.join("Contents")).expect("mkdir");
        std::fs::write(
            b3.join("Contents/Info.plist"),
            br#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.apple.fake</string></dict></plist>"#,
        )
        .expect("write");
        assert!(verify_target_bundle_safe(&b3, true).is_err());

        let b_missing = root.join("MissingPlist.qlgenerator");
        std::fs::create_dir_all(&b_missing).expect("mkdir");
        assert!(verify_target_bundle_safe(&b_missing, true).is_err());

        let b4 = root.join("ValidThirdParty.qlgenerator");
        std::fs::create_dir_all(b4.join("Contents")).expect("mkdir");
        std::fs::write(
            b4.join("Contents/Info.plist"),
            br#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.sogou.test</string></dict></plist>"#,
        )
        .expect("write");
        assert!(verify_target_bundle_safe(&b4, true).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }
}
