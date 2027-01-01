mod admin_helper_script;
pub mod admin_session;
pub mod adopt;
pub mod apfs_snapshots;
pub mod app_ecosystem;
mod app_replace;
pub mod appstore;
pub mod autostart;
pub mod batch_uninstall;
pub mod brew_api;
pub mod brew_askpass;
pub mod brew_manage;
pub mod cache;
pub mod cleanup;
pub mod cleanup_special;
pub mod console_log;
pub mod default_apps;
pub mod discover;
pub mod discover_hot;
pub mod doctor;
pub mod electron;
pub mod extensions;
pub mod extensions_clean;
pub mod fs_utils;
pub mod history;
pub mod homebrew;
mod homebrew_upgrade;
pub mod i18n;
pub(crate) mod i18n_core;
pub(crate) mod i18n_err;
pub(crate) mod i18n_ops;
pub mod i18n_refresh;
pub(crate) mod i18n_verify;
pub mod icon;
pub mod large_files;
pub mod migration;
pub mod models;
pub mod orphans;
pub mod plist_safe;
pub mod proc_ffi;
mod proc_ports;
mod proc_protect;
pub mod process;
pub mod project_purge;
pub mod release_date;
pub mod residuals;
pub mod rollback;
pub mod runtime;
mod runtime_control;
mod runtime_icons;
pub mod scanner;
pub mod security_audit;
pub mod security_profile;
pub mod self_update;
pub mod settings;
pub mod slimmer;
pub mod space_lens;
pub mod sparkle;
mod sparkle_check;
mod sparkle_pkg;
mod sparkle_xml;
pub mod startup;
pub mod storage_trend;
pub mod toolchain;
pub mod toolchain_probe;
mod toolchain_probe_ext;
pub mod trash;
mod unix_peer;
pub mod update_verify;
pub mod updates_report;
pub mod vendor_feeds;
mod vendor_feeds_ext;
pub mod watcher;

pub use i18n::{AppLanguage, Locale};
pub use models::*;
pub use settings::AppSettings;

pub fn serialize_pretty_json<T: serde::Serialize>(val: &T) -> Result<String, String> {
    serde_json::to_string_pretty(val).map_err(|e| {
        i18n_core::fmt1(
            i18n::current_locale(),
            "JSON 序列化失败：",
            "JSON serialization failed: ",
            e,
        )
    })
}

use appstore::check_app_store_updates_with_progress;
use brew_api::check_online_cask_updates;
use cleanup::scan_cleanup_items;
use electron::check_electron_updates_with_progress;
use fs_utils::check_full_disk_access;
use homebrew::check_homebrew_updates;
use orphans::scan_orphan_residuals;
use scanner::{scan_installed_apps, scan_installed_apps_fast, scan_installed_apps_with_progress};
use sparkle::{check_sparkle_updates, check_sparkle_updates_with_progress};
use startup::scan_startup_items;

/// 阶段 1：极速首屏快照（不扫大目录体积与网络，毫秒级显示完整应用清单）。
pub fn scan_fast(settings: &AppSettings) -> SystemSnapshot {
    let apps = scan_installed_apps_fast(settings.scan_system_apps);
    let startup_items = scan_startup_items();
    let fda_granted = check_full_disk_access();
    SystemSnapshot {
        apps,
        updates: Vec::new(),
        cleanup_items: Vec::new(),
        startup_items,
        fda_granted,
    }
}

/// 阶段 2：完整本地扫描（包含进度回调：current, total, label）。
pub fn scan_local_full_with_progress<F>(
    settings: &AppSettings,
    mut on_progress: F,
) -> SystemSnapshot
where
    F: FnMut(usize, usize, &str) + Send,
{
    let apps = scan_installed_apps_with_progress(
        settings.scan_system_apps,
        settings.deep_pro_mode,
        |cur, total, name| {
            on_progress(cur, total, name);
        },
    );
    let app_count = apps.len();
    on_progress(
        app_count,
        app_count,
        i18n::pick("扫描开发缓存与安装包…", "Scanning caches and installers…"),
    );
    let mut cleanup_items =
        scan_cleanup_items(settings.scan_dev_caches, settings.scan_download_installers);
    on_progress(
        app_count,
        app_count,
        i18n::pick("扫描孤儿残留文件…", "Scanning orphan residuals…"),
    );
    let orphan_base = cleanup_items.len() + 100;
    let orphans = scan_orphan_residuals(&apps, orphan_base);
    cleanup_items.extend(orphans);
    cleanup_items.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));

    let startup_items = scan_startup_items();
    let fda_granted = check_full_disk_access();
    SystemSnapshot {
        apps,
        updates: Vec::new(),
        cleanup_items,
        startup_items,
        fda_granted,
    }
}

/// 阶段 2：完整本地扫描（无回调兼容版）。
pub fn scan_local_full(settings: &AppSettings) -> SystemSnapshot {
    scan_local_full_with_progress(settings, |_, _, _| {})
}

/// 快速回读磁盘 `.app/Contents/Info.plist` 实况版本，刷新缓存中因应用内自更新而过期的版本号。
/// 返回发生变化的 `(app_id, version, build_version)` 列表，便于界面层同步回写。
pub fn refresh_app_versions_from_disk(
    apps: &mut [AppEntry],
) -> Vec<(usize, String, Option<String>)> {
    let mut patches = Vec::new();
    for app in apps.iter_mut() {
        if app.path.is_empty() {
            continue;
        }
        if let Some((ver, build_ver)) =
            update_verify::read_app_version_info(std::path::Path::new(&app.path))
            && (app.version != ver || app.build_version != build_ver)
        {
            app.version = ver.clone();
            app.build_version = build_ver.clone();
            patches.push((app.id, ver, build_ver));
        }
    }
    patches
}

/// 阶段 3：独立后台并发网络更新检测（含可选的多语言开发工具链更新通道）。
pub fn scan_updates_for_apps_full_with_progress<F>(
    mut apps: Vec<AppEntry>,
    check_brew: bool,
    check_toolchain: bool,
    on_progress: F,
) -> (Vec<UpdateItem>, Vec<(usize, String)>)
where
    F: FnMut(f32, &str) + Send,
{
    use std::sync::Mutex;

    if settings::offline_checks() {
        return (Vec::new(), Vec::new());
    }
    let cb = Mutex::new(on_progress);
    let notify = |r: f32, msg: &str| {
        if let Ok(mut f) = cb.lock() {
            f(r, msg);
        }
    };

    notify(
        0.83,
        i18n::pick(
            "并发检测 Homebrew / Sparkle / Electron / Cask API…",
            "Checking Homebrew / Sparkle / Electron / Cask API…",
        ),
    );

    // 更新检测仅需元数据，先剥离庞大的 residuals 列表并回读磁盘实况版本，消除应用内自更造成的陈旧误报
    let _ = refresh_app_versions_from_disk(&mut apps);
    for app in &mut apps {
        app.residuals.clear();
        app.residuals.shrink_to_fit();
    }

    let mut apps_brew = apps.clone();
    let mut apps_sparkle = apps.clone();
    let mut apps_electron = apps.clone();
    let mut apps_appstore = apps.clone();
    let mut apps_vendor = apps.clone();
    let mut apps_cask = apps.clone();

    let (
        brew_updates,
        sparkle_updates,
        electron_updates,
        appstore_updates,
        vendor_updates,
        cask_updates,
        toolchain_updates,
    ) = std::thread::scope(|s| {
        let h_brew = s.spawn(|| {
            if check_brew {
                check_homebrew_updates(&mut apps_brew)
            } else {
                Vec::new()
            }
        });
        let h_sparkle = s.spawn(|| {
            check_sparkle_updates_with_progress(&mut apps_sparkle, 1, |cur, total, name| {
                let r = 0.85 + 0.03 * (cur as f32 / total.max(1) as f32);
                notify(r, &format!("Sparkle {}/{} · {}", cur, total, name));
            })
        });
        let h_electron = s.spawn(|| {
            check_electron_updates_with_progress(&mut apps_electron, 1, |cur, total, name| {
                let r = 0.88 + 0.03 * (cur as f32 / total.max(1) as f32);
                notify(r, &format!("Electron {}/{} · {}", cur, total, name));
            })
        });
        let h_appstore = s.spawn(|| {
            check_app_store_updates_with_progress(&mut apps_appstore, 1, |cur, total, name| {
                let r = 0.91 + 0.03 * (cur as f32 / total.max(1) as f32);
                notify(r, &format!("App Store {}/{} · {}", cur, total, name));
            })
        });
        let h_vendor = s.spawn(|| {
            vendor_feeds::check_vendor_feed_updates_with_progress(
                &mut apps_vendor,
                1,
                |cur, total, name| {
                    let r = 0.94 + 0.02 * (cur as f32 / total.max(1) as f32);
                    notify(
                        r,
                        &i18n_core::progress_vendor_feed(cur, total, name, i18n::current_locale()),
                    );
                },
            )
        });
        let h_cask = s.spawn(|| {
            if check_brew {
                check_online_cask_updates(&mut apps_cask, 1)
            } else {
                Vec::new()
            }
        });
        let h_toolchain = s.spawn(|| {
            if check_toolchain {
                toolchain::check_toolchain_updates(1)
            } else {
                Vec::new()
            }
        });
        (
            h_brew.join().unwrap_or_default(),
            h_sparkle.join().unwrap_or_default(),
            h_electron.join().unwrap_or_default(),
            h_appstore.join().unwrap_or_default(),
            h_vendor.join().unwrap_or_default(),
            h_cask.join().unwrap_or_default(),
            h_toolchain.join().unwrap_or_default(),
        )
    });

    notify(
        0.98,
        i18n::pick("汇总去重更新结果…", "Deduplicating update results…"),
    );

    // 按优先级去重合并：本地 Homebrew > Sparkle > Electron > App Store > 厂商官方公开源 > Cask API > 开发工具链
    // 对非 Homebrew 托管的同一应用，若后续源发现严格更高版本（例如官方源 2.0.2 > Cask 1.10.10），自动升级为更高版本条目。
    let mut updates: Vec<UpdateItem> = Vec::new();
    let mut seen_app_pos = std::collections::HashMap::<usize, usize>::new();

    for item in brew_updates
        .into_iter()
        .chain(sparkle_updates)
        .chain(electron_updates)
        .chain(appstore_updates)
        .chain(vendor_updates)
        .chain(cask_updates)
        .chain(toolchain_updates)
    {
        if let Some(aid) = item.app_id {
            if let Some(&pos) = seen_app_pos.get(&aid) {
                let keep_existing = updates[pos].source == UpdateSource::Homebrew
                    || !sparkle::is_newer_version(&item.to_version, &updates[pos].to_version);
                if keep_existing {
                    continue;
                }
                if let Some(a) = apps.iter_mut().find(|a| a.id == aid) {
                    a.new_version = Some(item.to_version.clone());
                }
                updates[pos] = item;
                continue;
            }
            let pos = updates.len();
            seen_app_pos.insert(aid, pos);
            if let Some(a) = apps.iter_mut().find(|a| a.id == aid) {
                a.new_version = Some(item.to_version.clone());
            }
        }
        updates.push(item);
    }

    for (idx, item) in updates.iter_mut().enumerate() {
        item.id = idx + 1;
    }

    release_date::enrich_missing_published_dates(&mut updates);
    vendor_feeds_ext::mark_manual_download_only_updates(&apps, &mut updates);

    let version_patches = apps
        .into_iter()
        .filter_map(|a| a.new_version.map(|v| (a.id, v)))
        .collect();
    (updates, version_patches)
}

/// 阶段 3：独立后台并发网络更新检测（兼容旧调用签名，默认不开启开发工具链检测）。
pub fn scan_updates_for_apps_with_progress<F>(
    apps: Vec<AppEntry>,
    check_brew: bool,
    on_progress: F,
) -> (Vec<UpdateItem>, Vec<(usize, String)>)
where
    F: FnMut(f32, &str) + Send,
{
    scan_updates_for_apps_full_with_progress(apps, check_brew, false, on_progress)
}

pub fn scan_updates_for_apps(
    apps: Vec<AppEntry>,
    check_brew: bool,
) -> (Vec<UpdateItem>, Vec<(usize, String)>) {
    scan_updates_for_apps_with_progress(apps, check_brew, |_, _| {})
}

/// 一次性扫描本机系统快照（兼容旧接口）。
pub fn scan_system_with_settings(settings: &AppSettings) -> SystemSnapshot {
    if settings.offline_mode || settings::offline_checks() {
        return scan_local_full(settings);
    }
    let mut apps = scan_installed_apps(settings.scan_system_apps);
    let mut updates = if settings.check_homebrew_updates {
        check_homebrew_updates(&mut apps)
    } else {
        Vec::new()
    };
    let sparkle_base = updates.len() + 1;
    let sparkle_updates = check_sparkle_updates(&mut apps, sparkle_base);
    updates.extend(sparkle_updates);

    let mut cleanup_items =
        scan_cleanup_items(settings.scan_dev_caches, settings.scan_download_installers);
    let orphan_base = cleanup_items.len() + 100;
    let orphans = scan_orphan_residuals(&apps, orphan_base);
    cleanup_items.extend(orphans);
    cleanup_items.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));

    let startup_items = scan_startup_items();
    let fda_granted = check_full_disk_access();
    SystemSnapshot {
        apps,
        updates,
        cleanup_items,
        startup_items,
        fda_granted,
    }
}

pub fn scan_system() -> SystemSnapshot {
    scan_system_with_settings(&AppSettings::load())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_admin_session;
#[cfg(test)]
mod tests_adopt;
#[cfg(test)]
mod tests_i18n;
#[cfg(test)]
mod tests_isolated;
#[cfg(test)]
mod tests_roadmap;
#[cfg(test)]
mod tests_runtime;
#[cfg(test)]
mod tests_security;
#[cfg(test)]
mod tests_self_update;
#[cfg(test)]
mod tests_wonderbox;
