use std::collections::HashSet;
use std::process::Command;

use crate::extensions::{ExtensionItem, ExtensionKind, ExtensionStateTone};
use crate::fs_utils::expand_home;
use crate::i18n::{Locale, current_locale, pick_for};

use super::remove_standalone_extension;

/// 可批量安全清理的用户级孤儿扩展候选项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserOrphanCleanCandidate {
    pub name: String,
    pub path: String,
}

/// 批量安全清理用户级孤儿扩展的执行汇总。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchOrphanCleanSummary {
    pub removed: Vec<String>,
    pub skipped: Vec<(String, String)>,
    pub failed: Vec<(String, String)>,
}

/// 严格校验 `pluginkit` 扩展标识符：非空、包含 `.`、仅含 ASCII 字母/数字/`.`/`-`/`_`，
/// 不以 `-` 或 `.` 开头、不以 `.` 结尾、不含 `..`，且拒绝 `com.apple.` 系统前缀（忽略大小写）。
pub fn is_valid_pluginkit_identifier(id: &str) -> bool {
    if id.is_empty()
        || !id.contains('.')
        || id.starts_with('-')
        || id.starts_with('.')
        || id.ends_with('.')
        || id.contains("..")
    {
        return false;
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return false;
    }
    let low = id.to_ascii_lowercase();
    !low.starts_with("com.apple.") && low != "com.apple"
}

/// 仅允许对合法的第三方 `AppPlugin` 执行启停操作。
pub fn is_toggleable_app_plugin(item: &ExtensionItem) -> bool {
    item.kind == ExtensionKind::AppPlugin && is_valid_pluginkit_identifier(&item.identifier)
}

/// 基于 `ExtensionStateTone` 判断扩展当前是否处于启用/激活状态。
pub fn is_app_plugin_enabled(item: &ExtensionItem) -> bool {
    matches!(
        item.state_display_for(Locale::En).1,
        ExtensionStateTone::Active | ExtensionStateTone::Enabled
    )
}

/// 调用 `/usr/bin/pluginkit -e <use|ignore> -i <identifier>` 启停第三方 `AppPlugin`。
pub fn toggle_app_plugin(identifier: &str, enable: bool) -> Result<String, String> {
    let loc = current_locale();
    if !is_valid_pluginkit_identifier(identifier) {
        return Err(pick_for(
            loc,
            "扩展标识非法或受系统保护，已拒绝操作",
            "Invalid or system-protected plugin identifier; operation rejected",
        )
        .into());
    }
    let action = if enable { "use" } else { "ignore" };
    let out = Command::new("/usr/bin/pluginkit")
        .args(["-e", action, "-i", identifier])
        .output()
        .map_err(|e| match loc {
            Locale::ZhHans => format!("执行 pluginkit 失败：{e}"),
            Locale::En => format!("Failed to execute pluginkit: {e}"),
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(match (loc, detail.is_empty()) {
            (Locale::ZhHans, false) => format!("pluginkit 切换失败：{detail}"),
            (Locale::ZhHans, true) => {
                format!("pluginkit 切换失败（退出码 {:?}）", out.status.code())
            }
            (Locale::En, false) => format!("pluginkit toggle failed: {detail}"),
            (Locale::En, true) => {
                format!("pluginkit toggle failed (exit {:?})", out.status.code())
            }
        });
    }
    Ok(match (loc, enable) {
        (Locale::ZhHans, true) => format!("已启用扩展 {identifier}"),
        (Locale::ZhHans, false) => format!("已停用扩展 {identifier}"),
        (Locale::En, true) => format!("Enabled plugin {identifier}"),
        (Locale::En, false) => format!("Disabled plugin {identifier}"),
    })
}

/// 筛选可批量安全清理的用户级孤儿扩展（仅 `~/Library/QuickLook`、`~/Library/Spotlight`、
/// `~/Library/Input Methods` 直接子项，绝不触碰 `/Library/` 系统级目录），并按绝对路径去重。
pub fn collect_user_orphan_cleanup_candidates(
    items: &[ExtensionItem],
) -> Vec<UserOrphanCleanCandidate> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        if !item.orphan_residual || item.is_system_scope() || !item.is_removable() {
            continue;
        }
        let Some(raw_path) = item.path.as_deref() else {
            continue;
        };
        let dedup_key = expand_home(raw_path).to_string_lossy().into_owned();
        if seen.insert(dedup_key) {
            out.push(UserOrphanCleanCandidate {
                name: item.name.clone(),
                path: raw_path.to_string(),
            });
        }
    }
    out
}

fn is_safety_skip_reason(err: &str) -> bool {
    let low = err.to_lowercase();
    [
        "symlink",
        "符号链接",
        "currently running",
        "正在运行",
        "protected",
        "受白名单保护",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

/// 逐项复用 `remove_standalone_extension(..., true)` 批量安全清理用户级孤儿扩展。
pub fn batch_remove_user_orphan_extensions(items: &[ExtensionItem]) -> BatchOrphanCleanSummary {
    let candidates = collect_user_orphan_cleanup_candidates(items);
    let mut summary = BatchOrphanCleanSummary::default();
    for cand in candidates {
        match remove_standalone_extension(&cand.path, true) {
            Ok(()) => summary.removed.push(cand.name),
            Err(err) if is_safety_skip_reason(&err) => summary.skipped.push((cand.name, err)),
            Err(err) => summary.failed.push((cand.name, err)),
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_utils::home_dir;

    fn make_item(
        kind: ExtensionKind,
        name: &str,
        identifier: &str,
        state: &str,
        path: Option<&str>,
        orphan: bool,
    ) -> ExtensionItem {
        ExtensionItem {
            id: 1,
            kind,
            name: name.to_string(),
            identifier: identifier.to_string(),
            version: "1.0".to_string(),
            state: state.to_string(),
            host_app: None,
            host_bundle_id: None,
            path: path.map(str::to_string),
            icon_png_path: None,
            orphan_residual: orphan,
        }
    }

    #[test]
    fn pluginkit_identifier_validation_blocks_injection_and_apple() {
        assert!(is_valid_pluginkit_identifier("com.vendor.FinderSync"));
        assert!(is_valid_pluginkit_identifier(
            "io.app_1-test.ShareExtension"
        ));

        assert!(!is_valid_pluginkit_identifier(""));
        assert!(!is_valid_pluginkit_identifier("nodot"));
        assert!(!is_valid_pluginkit_identifier("-evil.flag"));
        assert!(!is_valid_pluginkit_identifier(".hidden.ext"));
        assert!(!is_valid_pluginkit_identifier("com.vendor."));
        assert!(!is_valid_pluginkit_identifier("com..vendor.ext"));
        assert!(!is_valid_pluginkit_identifier("com.vendor.ext;rm"));
        assert!(!is_valid_pluginkit_identifier("com.vendor.ext space"));
        assert!(!is_valid_pluginkit_identifier("com.apple.share"));
        assert!(!is_valid_pluginkit_identifier("COM.APPLE.FinderSync"));
        assert!(!is_valid_pluginkit_identifier("com.apple"));
    }

    #[test]
    fn toggleable_and_enabled_state_detection_work() {
        let enabled_plugin = make_item(
            ExtensionKind::AppPlugin,
            "KekaFinder",
            "com.aone.keka.KekaFinder",
            "已启用",
            None,
            false,
        );
        assert!(is_toggleable_app_plugin(&enabled_plugin));
        assert!(is_app_plugin_enabled(&enabled_plugin));

        let disabled_plugin = make_item(
            ExtensionKind::AppPlugin,
            "KekaFinder",
            "com.aone.keka.KekaFinder",
            "Disabled",
            None,
            false,
        );
        assert!(is_toggleable_app_plugin(&disabled_plugin));
        assert!(!is_app_plugin_enabled(&disabled_plugin));

        let default_plugin = make_item(
            ExtensionKind::AppPlugin,
            "DefaultExt",
            "com.example.DefaultExt",
            "Default",
            None,
            false,
        );
        assert!(is_toggleable_app_plugin(&default_plugin));
        assert!(!is_app_plugin_enabled(&default_plugin));

        let apple_plugin = make_item(
            ExtensionKind::AppPlugin,
            "AppleExt",
            "com.apple.CloudPhotos",
            "Enabled",
            None,
            false,
        );
        assert!(!is_toggleable_app_plugin(&apple_plugin));

        let sysext = make_item(
            ExtensionKind::SystemExtension,
            "SysExt",
            "com.vendor.sysext",
            "activated enabled",
            None,
            false,
        );
        assert!(!is_toggleable_app_plugin(&sysext));
        assert!(is_app_plugin_enabled(&sysext));
    }

    #[test]
    fn toggle_app_plugin_rejects_invalid_or_apple_identifiers() {
        assert!(toggle_app_plugin("com.apple.share", false).is_err());
        assert!(toggle_app_plugin("-e", true).is_err());
        assert!(toggle_app_plugin("com.bad..ext", true).is_err());
        assert!(toggle_app_plugin("no_dot", false).is_err());
    }

    #[test]
    fn collect_user_orphan_cleanup_candidates_filters_system_non_orphan_and_dedups() {
        let Some(home) = home_dir() else {
            return;
        };
        let abs_user_ql = home
            .join("Library/QuickLook/Alpha.qlgenerator")
            .to_string_lossy()
            .into_owned();

        let items = vec![
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "Alpha",
                "com.example.alpha",
                "User QuickLook",
                Some("~/Library/QuickLook/Alpha.qlgenerator"),
                true,
            ),
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "Alpha Dup",
                "com.example.alpha.dup",
                "User QuickLook",
                Some(&abs_user_ql),
                true,
            ),
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "Beta",
                "com.example.beta",
                "User Spotlight",
                Some("~/Library/Spotlight/Beta.mdimporter"),
                true,
            ),
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "SysOrphan",
                "com.example.sys",
                "System QuickLook",
                Some("/Library/QuickLook/SysOrphan.qlgenerator"),
                true,
            ),
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "Healthy",
                "com.example.healthy",
                "User QuickLook",
                Some("~/Library/QuickLook/Healthy.qlgenerator"),
                false,
            ),
            make_item(
                ExtensionKind::AppPlugin,
                "HostAppPlugin",
                "com.example.appplugin",
                "Enabled",
                Some("/Applications/Foo.app/Contents/PlugIns/Bar.appex"),
                true,
            ),
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "Nested",
                "com.example.nested",
                "User QuickLook",
                Some("~/Library/QuickLook/Sub/Nested.qlgenerator"),
                true,
            ),
        ];

        let candidates = collect_user_orphan_cleanup_candidates(&items);
        assert_eq!(
            candidates,
            vec![
                UserOrphanCleanCandidate {
                    name: "Alpha".to_string(),
                    path: "~/Library/QuickLook/Alpha.qlgenerator".to_string(),
                },
                UserOrphanCleanCandidate {
                    name: "Beta".to_string(),
                    path: "~/Library/Spotlight/Beta.mdimporter".to_string(),
                },
            ]
        );
    }

    #[test]
    fn batch_remove_ignores_non_candidates_and_records_missing_as_failed() {
        let items = vec![
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "SysOrphan",
                "com.example.sys",
                "System QuickLook",
                Some("/Library/QuickLook/SysOrphan.qlgenerator"),
                true,
            ),
            make_item(
                ExtensionKind::QuickLookOrSpotlight,
                "NonExistentTestOrphan",
                "com.example.missing",
                "User QuickLook",
                Some("~/Library/QuickLook/__appcycle_nonexistent_orphan_test__.qlgenerator"),
                true,
            ),
        ];
        let summary = batch_remove_user_orphan_extensions(&items);
        assert!(summary.removed.is_empty());
        assert!(summary.skipped.is_empty());
        assert_eq!(summary.failed.len(), 1);
        assert_eq!(summary.failed[0].0, "NonExistentTestOrphan");
    }

    #[test]
    fn safety_skip_reason_classification_matches_symlink_running_and_protected() {
        assert!(is_safety_skip_reason("Target is a symlink; rejected"));
        assert!(is_safety_skip_reason("目标为符号链接，已拒绝移除"));
        assert!(is_safety_skip_reason(
            "This input method is currently running"
        ));
        assert!(is_safety_skip_reason("该输入法正在运行中"));
        assert!(is_safety_skip_reason("系统核心扩展受白名单保护"));
        assert!(!is_safety_skip_reason("Cannot access target plugin"));
    }
}
