use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;

use crate::models::{
    AppEntry, AppSource, UpdateItem, UpdateSource, icon_color_for_name, icon_fallback_text,
};
use crate::sparkle::is_newer_version;

#[derive(Debug, Deserialize)]
struct ItunesLookupResp {
    #[serde(default)]
    results: Vec<ItunesAppItem>,
}

#[derive(Debug, Deserialize)]
struct ItunesAppItem {
    #[serde(default)]
    kind: String,
    #[serde(rename = "bundleId", default)]
    bundle_id: String,
    #[serde(rename = "trackId", default)]
    track_id: Option<u64>,
    #[serde(default)]
    version: String,
    #[serde(rename = "trackViewUrl", default)]
    track_view_url: Option<String>,
    #[serde(rename = "releaseNotes", default)]
    release_notes: Option<String>,
}

/// 解析 Apple iTunes Lookup API JSON，返回 `(version, store_url, release_notes)`。
/// 仅匹配 `kind == "mac-software"` 且 `bundleId` 一致的条目。
pub fn parse_itunes_lookup_json(
    raw: &str,
    expected_bundle_id: &str,
) -> Option<(String, String, Option<String>)> {
    let parsed: ItunesLookupResp = serde_json::from_str(raw).ok()?;
    let target = parsed.results.into_iter().find(|r| {
        r.kind == "mac-software"
            && r.bundle_id.eq_ignore_ascii_case(expected_bundle_id)
            && !r.version.trim().is_empty()
    })?;
    let store_url = target
        .track_id
        .map(|id| format!("macappstore://apps.apple.com/app/id{}", id))
        .or(target.track_view_url)
        .unwrap_or_else(|| "macappstore://showUpdatesPage".into());
    let notes = target
        .release_notes
        .map(|s| s.lines().next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty());
    Some((target.version.trim().to_string(), store_url, notes))
}

fn fetch_lookup_country(
    bundle_id: &str,
    country: &str,
) -> Option<(String, String, Option<String>)> {
    if crate::settings::offline_checks() {
        return None;
    }
    let encoded: String = bundle_id
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect();
    let url = format!(
        "https://itunes.apple.com/lookup?bundleId={}&country={}",
        encoded, country
    );
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            "4194304",
            "--max-time",
            "6",
            &url,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_itunes_lookup_json(&String::from_utf8_lossy(&out.stdout), bundle_id)
}

/// 依次查询国区与美区 iTunes Lookup API 获取 Mac App Store 最新版本。
pub fn lookup_app_store_latest(bundle_id: &str) -> Option<(String, String, Option<String>)> {
    fetch_lookup_country(bundle_id, "cn").or_else(|| fetch_lookup_country(bundle_id, "us"))
}

/// 并发检测本机 Mac App Store 应用的可更新版本（零外部工具依赖，无需登录）。
pub fn check_app_store_updates_with_progress<F>(
    apps: &mut [AppEntry],
    base_id: usize,
    on_progress: F,
) -> Vec<UpdateItem>
where
    F: FnMut(usize, usize, &str) + Send,
{
    let targets: Vec<(usize, usize, String, String, String)> = apps
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            a.source == AppSource::AppStore
                && !a.protected
                && a.new_version.is_none()
                && !a.bundle_id.trim().is_empty()
                && !a.version.trim().is_empty()
        })
        .map(|(idx, a)| {
            (
                idx,
                a.id,
                a.name.clone(),
                a.bundle_id.clone(),
                a.version.clone(),
            )
        })
        .collect();

    let total = targets.len();
    if total == 0 {
        return Vec::new();
    }

    let next_idx = AtomicUsize::new(0);
    let done_cnt = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, UpdateItem)>> = Mutex::new(Vec::new());
    let cb = Mutex::new(on_progress);
    let workers = 4.min(total);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let pos = next_idx.fetch_add(1, Ordering::Relaxed);
                    let Some((app_idx, app_id, name, bid, cur_ver)) = targets.get(pos).cloned()
                    else {
                        break;
                    };
                    if let Some((latest, store_url, notes)) = lookup_app_store_latest(&bid)
                        && is_newer_version(&latest, &cur_ver)
                    {
                        let note_text = notes
                            .map(|n| format!("App Store 新版本：{}", n))
                            .unwrap_or_else(|| "检测到 Mac App Store 远端新版本".into());
                        let item = UpdateItem {
                            id: base_id,
                            app_id: Some(app_id),
                            name: name.clone(),
                            package_name: Some(bid),
                            icon_text: icon_fallback_text(&name),
                            icon_color: icon_color_for_name(&name),
                            from_version: cur_ver,
                            to_version: latest,
                            source: UpdateSource::AppStore,
                            is_cask: false,
                            download_url: Some(store_url),
                            expected_sha512: None,
                            expected_sha256: None,
                            expected_ed_signature: None,
                            require_integrity_check: false,
                            notes: note_text,
                        };
                        if let Ok(mut g) = results.lock() {
                            g.push((app_idx, item));
                        }
                    }
                    let finished = done_cnt.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut f) = cb.lock() {
                        f(finished, total, &name);
                    }
                }
            });
        }
    });

    let mut out = Vec::new();
    let Ok(mut collected) = results.into_inner() else {
        return out;
    };
    collected.sort_by_key(|(idx, _)| *idx);
    for (offset, (app_idx, mut item)) in collected.into_iter().enumerate() {
        if let Some(a) = apps.get_mut(app_idx) {
            a.new_version = Some(item.to_version.clone());
        }
        item.id = base_id + offset;
        out.push(item);
    }
    out
}
