use std::collections::HashSet;

use crate::extensions::{ExtensionItem, ExtensionStateTone};
use crate::fs_utils::{expand_home, now_timestamp_label};
use crate::i18n::{Locale, pick_for};
use crate::models::{AppEntry, StartupItem};
use crate::security_profile::BtmEntry;

#[derive(Clone, Debug, Default)]
pub struct AppEcosystemSnapshot {
    pub startup_items: Vec<StartupItem>,
    pub extensions: Vec<ExtensionItem>,
    pub btm_entries: Vec<BtmEntry>,
}

impl AppEcosystemSnapshot {
    pub fn total_count(&self) -> usize {
        self.startup_items.len() + self.extensions.len() + self.btm_entries.len()
    }

    pub fn enabled_startup_count(&self) -> usize {
        self.startup_items.iter().filter(|s| s.enabled).count()
    }

    pub fn zombie_btm_count(&self) -> usize {
        self.btm_entries.iter().filter(|b| b.is_zombie).count()
    }
}

fn normalize_path_str(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let expanded = if trimmed.starts_with("~/") {
        expand_home(trimmed).to_string_lossy().to_string()
    } else {
        trimmed.to_string()
    };
    let clean = expanded.trim_end_matches('/');
    if clean.is_empty() {
        "/".to_string()
    } else {
        clean.to_lowercase()
    }
}

fn path_is_inside_app(candidate: &str, app_path_low: &str) -> bool {
    if app_path_low.is_empty() {
        return false;
    }
    let cand_low = normalize_path_str(candidate);
    if cand_low.is_empty() {
        return false;
    }
    if cand_low == app_path_low {
        return true;
    }
    cand_low.len() > app_path_low.len()
        && cand_low.starts_with(app_path_low)
        && cand_low.as_bytes().get(app_path_low.len()) == Some(&b'/')
}

fn matches_bundle_prefix(candidate_low: &str, app_bid_low: &str) -> bool {
    if app_bid_low.is_empty() || candidate_low.is_empty() {
        return false;
    }
    candidate_low == app_bid_low
        || candidate_low
            .strip_prefix(app_bid_low)
            .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('-'))
}

fn normalize_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn is_generic_segment(seg: &str) -> bool {
    matches!(
        seg,
        "app"
            | "apps"
            | "helper"
            | "agent"
            | "daemon"
            | "launcher"
            | "updater"
            | "service"
            | "services"
            | "menubar"
            | "monitor"
            | "sync"
            | "plugin"
            | "extension"
            | "macos"
            | "mac"
            | "desktop"
            | "client"
            | "server"
            | "main"
            | "system"
            | "apple"
    )
}

fn label_tail_matches_app_name(label_low: &str, norm_app_name: &str) -> bool {
    if norm_app_name.chars().count() < 4 || is_generic_segment(norm_app_name) {
        return false;
    }
    if label_low.starts_with("com.apple.") {
        return false;
    }
    let segments: Vec<&str> = label_low.split('.').filter(|s| !s.is_empty()).collect();
    let Some(&tail) = segments.last() else {
        return false;
    };
    let norm_tail = normalize_token(tail);
    if norm_tail == norm_app_name {
        return true;
    }
    if tail
        .split(['-', '_'])
        .any(|part| normalize_token(part) == norm_app_name)
    {
        return true;
    }
    if let Some(rest) = norm_tail.strip_prefix(norm_app_name)
        && is_generic_segment(rest)
    {
        return true;
    }
    if is_generic_segment(&norm_tail) && segments.len() >= 2 {
        let prev = segments[segments.len() - 2];
        let norm_prev = normalize_token(prev);
        if norm_prev == norm_app_name {
            return true;
        }
    }
    false
}

fn matches_startup(
    item: &StartupItem,
    app_bid_low: &str,
    app_path_low: &str,
    norm_app_name: &str,
) -> bool {
    let label_low = item.name.trim().to_lowercase();
    if matches_bundle_prefix(&label_low, app_bid_low) {
        return true;
    }
    if item
        .program_path
        .as_deref()
        .is_some_and(|p| path_is_inside_app(p, app_path_low))
    {
        return true;
    }
    if item
        .linked_app_bundle_path()
        .as_deref()
        .is_some_and(|b| path_is_inside_app(b, app_path_low))
    {
        return true;
    }
    label_tail_matches_app_name(&label_low, norm_app_name)
}

fn matches_extension(ext: &ExtensionItem, app_bid_low: &str, app_path_low: &str) -> bool {
    if ext
        .host_bundle_id
        .as_deref()
        .is_some_and(|h| !app_bid_low.is_empty() && h.trim().eq_ignore_ascii_case(app_bid_low))
    {
        return true;
    }
    let id_low = ext.identifier.trim().to_lowercase();
    if matches_bundle_prefix(&id_low, app_bid_low) {
        return true;
    }
    ext.path
        .as_deref()
        .is_some_and(|p| path_is_inside_app(p, app_path_low))
}

fn extension_sort_rank(ext: &ExtensionItem) -> u8 {
    match ext.state_display_for(Locale::En).1 {
        ExtensionStateTone::Active | ExtensionStateTone::Enabled => 0,
        ExtensionStateTone::Neutral => 1,
        ExtensionStateTone::Disabled => 2,
    }
}

fn matches_btm(
    btm: &BtmEntry,
    app_bid_low: &str,
    app_path_low: &str,
    matched_launchd_labels: &HashSet<String>,
) -> bool {
    if btm
        .host_bundle_id
        .as_deref()
        .is_some_and(|h| !app_bid_low.is_empty() && h.trim().eq_ignore_ascii_case(app_bid_low))
    {
        return true;
    }
    if path_is_inside_app(&btm.url_path, app_path_low) {
        return true;
    }
    btm.linked_launchd
        .as_deref()
        .is_some_and(|lbl| matched_launchd_labels.contains(&lbl.trim().to_lowercase()))
}

/// 聚合指定应用关联的 launchd 自启动项、系统/宿主扩展与 BTM 后台任务。
pub fn collect_app_ecosystem(
    app: &AppEntry,
    startups: &[StartupItem],
    extensions: &[ExtensionItem],
    btm_entries: &[BtmEntry],
) -> AppEcosystemSnapshot {
    let app_bid_low = app.bundle_id.trim().to_lowercase();
    let app_path_low = normalize_path_str(&app.path);
    let norm_app_name = normalize_token(&app.name);

    // 1. 匹配 launchd 自启动项（启用态优先 + 名称字典序稳定排序 + 去重）
    let mut matched_startups: Vec<StartupItem> = startups
        .iter()
        .filter(|item| matches_startup(item, &app_bid_low, &app_path_low, &norm_app_name))
        .cloned()
        .collect();
    matched_startups.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| {
                a.display_name()
                    .to_lowercase()
                    .cmp(&b.display_name().to_lowercase())
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
    });
    let mut seen_startups = HashSet::new();
    matched_startups.retain(|item| {
        seen_startups.insert((
            item.name.trim().to_lowercase(),
            item.path.trim().to_lowercase(),
        ))
    });

    let matched_launchd_labels: HashSet<String> = matched_startups
        .iter()
        .map(|s| s.name.trim().to_lowercase())
        .collect();

    // 2. 匹配系统/应用扩展（激活/启用态优先 + 名称字典序稳定排序 + 去重）
    let mut matched_exts: Vec<ExtensionItem> = extensions
        .iter()
        .filter(|ext| matches_extension(ext, &app_bid_low, &app_path_low))
        .cloned()
        .collect();
    matched_exts.sort_by(|a, b| {
        extension_sort_rank(a)
            .cmp(&extension_sort_rank(b))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| {
                a.identifier
                    .to_lowercase()
                    .cmp(&b.identifier.to_lowercase())
            })
            .then_with(|| {
                a.path
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .cmp(&b.path.as_deref().unwrap_or("").to_lowercase())
            })
    });
    let mut seen_exts = HashSet::new();
    matched_exts.retain(|ext| {
        seen_exts.insert((
            ext.kind,
            ext.identifier.trim().to_lowercase(),
            ext.path.as_deref().unwrap_or("").trim().to_lowercase(),
            ext.name.trim().to_lowercase(),
        ))
    });

    // 3. 匹配 BTM 后台任务（启用态优先 + 名称字典序稳定排序 + 去重）
    let mut matched_btm: Vec<BtmEntry> = btm_entries
        .iter()
        .filter(|btm| matches_btm(btm, &app_bid_low, &app_path_low, &matched_launchd_labels))
        .cloned()
        .collect();
    matched_btm.sort_by(|a, b| {
        b.is_enabled
            .cmp(&a.is_enabled)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.url_path.to_lowercase().cmp(&b.url_path.to_lowercase()))
    });
    let mut seen_btm = HashSet::new();
    matched_btm.retain(|btm| {
        seen_btm.insert((
            btm.name.trim().to_lowercase(),
            btm.url_path.trim().to_lowercase(),
        ))
    });

    AppEcosystemSnapshot {
        startup_items: matched_startups,
        extensions: matched_exts,
        btm_entries: matched_btm,
    }
}

/// 将单应用的关联后台生态快照格式化为双语 Markdown 清单，便于留档或排障分享。
pub fn format_app_ecosystem_markdown(
    app: &AppEntry,
    eco: &AppEcosystemSnapshot,
    loc: Locale,
) -> String {
    let ts = now_timestamp_label();
    let bid = if app.bundle_id.trim().is_empty() {
        "-"
    } else {
        app.bundle_id.trim()
    };
    let mut out = String::new();

    match loc {
        Locale::ZhHans => {
            out.push_str(&format!("# {} — 关联后台生态清单\n\n", app.name));
            out.push_str(&format!(
                "> 生成时间：{} · Bundle ID：`{}` · 路径：`{}`\n",
                ts, bid, app.path
            ));
            out.push_str(&format!(
                "> 汇总：共 {} 项（自启动 {} / 已启用 {} · 扩展 {} · BTM {} / 僵尸 {}）\n\n",
                eco.total_count(),
                eco.startup_items.len(),
                eco.enabled_startup_count(),
                eco.extensions.len(),
                eco.btm_entries.len(),
                eco.zombie_btm_count(),
            ));
        }
        Locale::En => {
            out.push_str(&format!("# {} — Linked Ecosystem Checklist\n\n", app.name));
            out.push_str(&format!(
                "> Generated at: {} · Bundle ID: `{}` · Path: `{}`\n",
                ts, bid, app.path
            ));
            out.push_str(&format!(
                "> Summary: {} total (Startup {} / {} enabled · Extensions {} · BTM {} / {} zombie)\n\n",
                eco.total_count(),
                eco.startup_items.len(),
                eco.enabled_startup_count(),
                eco.extensions.len(),
                eco.btm_entries.len(),
                eco.zombie_btm_count(),
            ));
        }
    }

    out.push_str(pick_for(
        loc,
        "## 开机自启动 (launchd)\n\n",
        "## Launchd Startup Items\n\n",
    ));
    if eco.startup_items.is_empty() {
        out.push_str(pick_for(
            loc,
            "- 暂未发现关联的 launchd 自启动项\n\n",
            "- No linked launchd startup items found\n\n",
        ));
    } else {
        for item in &eco.startup_items {
            let check = if item.enabled { "x" } else { " " };
            let status = if item.enabled {
                pick_for(loc, "已启用", "Enabled")
            } else {
                pick_for(loc, "已禁用", "Disabled")
            };
            out.push_str(&format!(
                "- [{check}] **{}** (`{}`) · {} · {} · `{}`\n",
                item.display_name(),
                item.name,
                item.scope.label_for(loc),
                status,
                item.path,
            ));
        }
        out.push('\n');
    }

    out.push_str(pick_for(
        loc,
        "## 系统与宿主扩展\n\n",
        "## System & App Extensions\n\n",
    ));
    if eco.extensions.is_empty() {
        out.push_str(pick_for(
            loc,
            "- 暂未发现关联扩展（如未扫描可在扩展页刷新）\n\n",
            "- No linked extensions found (scan in Extensions if needed)\n\n",
        ));
    } else {
        for ext in &eco.extensions {
            let (state_label, _) = ext.state_display_for(loc);
            let path_part = ext
                .path
                .as_deref()
                .filter(|p| !p.trim().is_empty())
                .map(|p| format!(" · `{p}`"))
                .unwrap_or_default();
            out.push_str(&format!(
                "- **{}** (`{}`) · {} · {}{}\n",
                ext.name,
                ext.identifier,
                ext.kind.label_for(loc),
                state_label,
                path_part,
            ));
        }
        out.push('\n');
    }

    out.push_str(pick_for(
        loc,
        "## BTM 后台任务\n\n",
        "## Background Tasks (BTM)\n\n",
    ));
    if eco.btm_entries.is_empty() {
        out.push_str(pick_for(
            loc,
            "- 暂未发现关联 BTM 后台任务\n",
            "- No linked BTM background tasks found\n",
        ));
    } else {
        for btm in &eco.btm_entries {
            let state = if btm.is_zombie {
                pick_for(loc, "僵尸残留", "Zombie")
            } else if btm.is_enabled {
                pick_for(loc, "已允许", "Allowed")
            } else {
                pick_for(loc, "已禁用", "Disabled")
            };
            let launchd_part = btm
                .linked_launchd
                .as_deref()
                .map(|l| format!(" · launchd: `{l}`"))
                .unwrap_or_default();
            let url_part = if btm.url_path.trim().is_empty() {
                String::new()
            } else {
                format!(" · `{}`", btm.url_path)
            };
            out.push_str(&format!(
                "- **{}** · {} · {}{}{}\n",
                btm.name,
                btm.item_type_label_for(loc),
                state,
                launchd_part,
                url_part,
            ));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::ExtensionKind;

    fn mk_app(name: &str, bundle_id: &str, path: &str) -> AppEntry {
        serde_json::from_value(serde_json::json!({
            "id": 1, "name": name, "icon_text": "AP", "icon_color": 0x2563eb,
            "icon_png_path": null, "bundle_id": bundle_id, "version": "1.0.0",
            "new_version": null, "source": "Manual", "arch": "Arm64",
            "signed_by": "Developer ID", "path": path, "binary_size_bytes": 1024,
            "last_opened_days": 0, "last_opened_label": "Today",
            "running": false, "protected": false, "residuals": []
        }))
        .expect("valid AppEntry")
    }

    fn mk_startup(id: usize, name: &str, enabled: bool, program_path: Option<&str>) -> StartupItem {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "publisher": "Vendor",
            "path": format!("~/Library/LaunchAgents/{name}.plist"),
            "scope": "UserAgent", "enabled": enabled, "protected": false,
            "description": "", "program_path": program_path,
            "missing_binary": false, "running_pid": null
        }))
        .expect("valid StartupItem")
    }

    fn mk_ext(
        id: usize,
        kind: ExtensionKind,
        name: &str,
        identifier: &str,
        state: &str,
        host_bundle_id: Option<&str>,
        path: Option<&str>,
    ) -> ExtensionItem {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": kind, "name": name, "identifier": identifier,
            "version": "1.0", "state": state, "host_app": null,
            "host_bundle_id": host_bundle_id, "path": path,
            "icon_png_path": null, "orphan_residual": false
        }))
        .expect("valid ExtensionItem")
    }

    fn mk_btm(
        name: &str,
        url_path: &str,
        is_enabled: bool,
        is_zombie: bool,
        host_bundle_id: Option<&str>,
        linked_launchd: Option<&str>,
    ) -> BtmEntry {
        serde_json::from_value(serde_json::json!({
            "name": name, "developer_name": "Vendor", "team_id": "TEAM123",
            "item_type": "background tasks (0x2000)",
            "disposition": if is_enabled { "enabled, allowed" } else { "disabled" },
            "url_path": url_path, "is_enabled": is_enabled, "is_zombie": is_zombie,
            "linked_launchd": linked_launchd, "host_app": null,
            "host_bundle_id": host_bundle_id, "linked_startup_path": null,
            "linked_startup_enabled": null, "path_exists": !is_zombie, "icon_png_path": null
        }))
        .expect("valid BtmEntry")
    }

    #[test]
    fn matches_startup_by_bundle_id_app_path_and_safe_tail() {
        let app = mk_app("Raycast", "com.raycast.macos", "/Applications/Raycast.app");
        let startups = vec![
            mk_startup(
                1,
                "com.raycast.macos.launcher",
                false,
                Some("/Applications/Raycast.app/Contents/MacOS/Launcher"),
            ),
            mk_startup(
                2,
                "com.other.helper",
                true,
                Some("/Applications/Raycast.app/Contents/Library/Helper"),
            ),
            mk_startup(3, "org.custom.raycast-agent", true, None),
            mk_startup(4, "com.apple.raycast", true, None),
            mk_startup(5, "com.unrelated.other", true, None),
        ];

        let eco = collect_app_ecosystem(&app, &startups, &[], &[]);
        let names: Vec<&str> = eco.startup_items.iter().map(|s| s.name.as_str()).collect();
        // Enabled items sorted before disabled, then alphabetical
        assert_eq!(
            names,
            vec![
                "com.other.helper",
                "org.custom.raycast-agent",
                "com.raycast.macos.launcher"
            ]
        );
        assert_eq!(eco.enabled_startup_count(), 2);
    }

    #[test]
    fn short_app_name_does_not_false_match_unrelated_daemons() {
        let go_app = mk_app("Go", "org.example.go", "/Applications/Go.app");
        let up_app = mk_app("Up", "org.example.up", "/Applications/Up.app");
        let startups = vec![
            mk_startup(1, "com.vendor.go", true, None),
            mk_startup(2, "com.vendor.google.up", true, None),
            mk_startup(3, "com.apple.updates", true, None),
        ];

        assert!(
            collect_app_ecosystem(&go_app, &startups, &[], &[])
                .startup_items
                .is_empty()
        );
        assert!(
            collect_app_ecosystem(&up_app, &startups, &[], &[])
                .startup_items
                .is_empty()
        );
    }

    #[test]
    fn matches_extensions_and_btm_via_bundle_path_and_linked_launchd() {
        let app = mk_app("Surge", "com.nssurge.surge-mac", "/Applications/Surge.app");
        let startups = vec![mk_startup(
            1,
            "com.nssurge.surge-mac.helper",
            true,
            Some("/Library/PrivilegedHelperTools/com.nssurge.surge-mac.helper"),
        )];
        let extensions = vec![
            mk_ext(
                1,
                ExtensionKind::SystemExtension,
                "Surge Network Extension",
                "com.nssurge.surge-mac.ne",
                "activated enabled",
                None,
                None,
            ),
            mk_ext(
                2,
                ExtensionKind::AppPlugin,
                "Surge Embedded Plugin",
                "org.embedded.plugin",
                "disabled",
                None,
                Some("/Applications/Surge.app/Contents/PlugIns/Ext.appex"),
            ),
            mk_ext(
                3,
                ExtensionKind::QuickLookOrSpotlight,
                "Surge Host Ext",
                "org.other.ql",
                "enabled",
                Some("com.nssurge.surge-mac"),
                None,
            ),
            mk_ext(
                4,
                ExtensionKind::AppPlugin,
                "Other App Ext",
                "com.other.app.ext",
                "enabled",
                Some("com.other.app"),
                None,
            ),
        ];
        let btm = vec![
            mk_btm(
                "Surge Helper",
                "/Library/PrivilegedHelperTools/com.nssurge.surge-mac.helper",
                true,
                false,
                None,
                Some("com.nssurge.surge-mac.helper"),
            ),
            mk_btm(
                "Surge Login Item",
                "/Applications/Surge.app/Contents/Library/LoginItems/SurgeLogin.app",
                false,
                true,
                None,
                None,
            ),
            mk_btm(
                "Surge Host BTM",
                "/usr/local/bin/surge-cli",
                true,
                false,
                Some("com.nssurge.surge-mac"),
                None,
            ),
            mk_btm(
                "Unrelated BTM",
                "/Applications/Other.app/Contents/MacOS/Other",
                true,
                false,
                Some("com.other.app"),
                None,
            ),
        ];

        let eco = collect_app_ecosystem(&app, &startups, &extensions, &btm);
        assert_eq!(eco.startup_items.len(), 1);
        assert_eq!(eco.extensions.len(), 3);
        assert_eq!(eco.btm_entries.len(), 3);
        assert_eq!(eco.total_count(), 7);
        assert_eq!(eco.zombie_btm_count(), 1);

        // Active/Enabled extensions come before disabled ones
        assert_eq!(eco.extensions[0].name, "Surge Host Ext");
        assert_eq!(eco.extensions[1].name, "Surge Network Extension");
        assert_eq!(eco.extensions[2].name, "Surge Embedded Plugin");

        // Enabled BTM entries come before disabled ones
        assert!(eco.btm_entries[0].is_enabled);
        assert!(eco.btm_entries[1].is_enabled);
        assert!(!eco.btm_entries[2].is_enabled);
    }

    #[test]
    fn deduplicates_and_sorts_stably_across_all_categories() {
        let app = mk_app("Warp", "dev.warp.Warp-Stable", "/Applications/Warp.app");
        let startups = vec![
            mk_startup(1, "dev.warp.Warp-Stable.helper", true, None),
            mk_startup(2, "dev.warp.Warp-Stable.helper", true, None),
        ];
        let extensions = vec![
            mk_ext(
                1,
                ExtensionKind::AppPlugin,
                "Warp Share",
                "dev.warp.Warp-Stable.share",
                "enabled",
                Some("dev.warp.Warp-Stable"),
                None,
            ),
            mk_ext(
                2,
                ExtensionKind::AppPlugin,
                "Warp Share",
                "dev.warp.Warp-Stable.share",
                "enabled",
                Some("dev.warp.Warp-Stable"),
                None,
            ),
        ];
        let btm = vec![
            mk_btm(
                "Warp Daemon",
                "/Applications/Warp.app/Contents/MacOS/daemon",
                true,
                false,
                Some("dev.warp.Warp-Stable"),
                None,
            ),
            mk_btm(
                "Warp Daemon",
                "/Applications/Warp.app/Contents/MacOS/daemon",
                true,
                false,
                Some("dev.warp.Warp-Stable"),
                None,
            ),
        ];

        let eco = collect_app_ecosystem(&app, &startups, &extensions, &btm);
        assert_eq!(eco.startup_items.len(), 1);
        assert_eq!(eco.extensions.len(), 1);
        assert_eq!(eco.btm_entries.len(), 1);
    }

    #[test]
    fn formats_bilingual_markdown_report() {
        let app = mk_app("Raycast", "com.raycast.macos", "/Applications/Raycast.app");
        let startups = vec![mk_startup(
            1,
            "com.raycast.macos.launcher",
            true,
            Some("/Applications/Raycast.app/Contents/MacOS/Launcher"),
        )];
        let eco = collect_app_ecosystem(&app, &startups, &[], &[]);

        let zh = format_app_ecosystem_markdown(&app, &eco, Locale::ZhHans);
        assert!(zh.contains("Raycast"));
        assert!(zh.contains("com.raycast.macos.launcher"));
        assert!(zh.contains("关联后台生态"));

        let en = format_app_ecosystem_markdown(&app, &eco, Locale::En);
        assert!(en.contains("Raycast"));
        assert!(en.contains("com.raycast.macos.launcher"));
        assert!(en.contains("Linked Ecosystem"));
    }
}
