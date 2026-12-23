use std::path::Path;
use std::process::Command;

use crate::models::{AppEntry, UpdateItem, UpdateSource};
use crate::sparkle::is_newer_version;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElectronFeedConfig {
    pub latest_url: String,
    pub base_url: String,
}

/// 解析 `Contents/Resources/app-update.yml`（支持 generic 与 github 两种最常见 provider）。
pub fn parse_app_update_yml(content: &str) -> Option<ElectronFeedConfig> {
    let mut provider = String::new();
    let mut url = String::new();
    let mut owner = String::new();
    let mut repo = String::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim().trim_matches('\'').trim_matches('"');
            match key {
                "provider" => provider = val.to_lowercase(),
                "url" => url = val.trim_end_matches('/').to_string(),
                "owner" => owner = val.to_string(),
                "repo" => repo = val.to_string(),
                _ => {}
            }
        }
    }

    if !url.is_empty() && (url.starts_with("https://") || url.starts_with("http://")) {
        return Some(ElectronFeedConfig {
            latest_url: format!("{}/latest-mac.yml", url),
            base_url: url,
        });
    }

    if provider == "github" && !owner.is_empty() && !repo.is_empty() {
        let base = format!(
            "https://github.com/{}/{}/releases/latest/download",
            owner, repo
        );
        return Some(ElectronFeedConfig {
            latest_url: format!("{}/latest-mac.yml", base),
            base_url: base,
        });
    }

    None
}

/// 解析 Electron `latest-mac.yml` 提取最新版本与首选 `.zip`/`.dmg` 下载地址。
pub fn parse_latest_mac_yml(yaml: &str, base_url: &str) -> Option<(String, Option<String>)> {
    let mut version: Option<String> = None;
    let mut first_zip: Option<String> = None;
    let mut first_dmg: Option<String> = None;
    let mut fallback_path: Option<String> = None;

    for line in yaml.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("version:") {
            let v = rest
                .trim()
                .trim_matches('\'')
                .trim_matches('"')
                .trim_start_matches('v')
                .to_string();
            if !v.is_empty() {
                version = Some(v);
            }
        } else if let Some(rest) = trimmed
            .strip_prefix("- url:")
            .or_else(|| trimmed.strip_prefix("url:"))
            .or_else(|| trimmed.strip_prefix("path:"))
        {
            let p = rest.trim().trim_matches('\'').trim_matches('"').to_string();
            if p.is_empty() {
                continue;
            }
            let full = if p.starts_with("https://") || p.starts_with("http://") {
                p.clone()
            } else {
                format!(
                    "{}/{}",
                    base_url.trim_end_matches('/'),
                    p.trim_start_matches('/')
                )
            };
            let lower = p.to_lowercase();
            // 优先匹配 arm64 包
            if lower.ends_with(".zip") {
                if lower.contains("arm64") || first_zip.is_none() {
                    first_zip = Some(full);
                }
            } else if lower.ends_with(".dmg") {
                if lower.contains("arm64") || first_dmg.is_none() {
                    first_dmg = Some(full);
                }
            } else if fallback_path.is_none() {
                fallback_path = Some(full);
            }
        }
    }

    let dl = first_zip.or(first_dmg).or(fallback_path);
    version.map(|v| (v, dl))
}

/// 检测本机所有带有有效 `app-update.yml` 的 Electron 应用更新（6 路有界并发）。
pub fn check_electron_updates_with_progress<F>(
    apps: &mut [AppEntry],
    start_id: usize,
    on_progress: F,
) -> Vec<UpdateItem>
where
    F: FnMut(usize, usize, &str) + Send,
{
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let candidates: Vec<(usize, String, String, String, u32, ElectronFeedConfig)> = apps
        .iter()
        .enumerate()
        .filter_map(|(idx, a)| {
            if a.new_version.is_some() || a.protected {
                return None;
            }
            let yml_path = Path::new(&a.path).join("Contents/Resources/app-update.yml");
            let content = std::fs::read_to_string(&yml_path).ok()?;
            let cfg = parse_app_update_yml(&content)?;
            Some((
                idx,
                a.name.clone(),
                a.version.clone(),
                a.icon_text.clone(),
                a.icon_color,
                cfg,
            ))
        })
        .take(20)
        .collect();

    let total = candidates.len();
    if total == 0 {
        return Vec::new();
    }

    let next_idx = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let progress_cb = Mutex::new(on_progress);
    let found = Mutex::new(Vec::<(
        usize,
        String,
        String,
        String,
        u32,
        String,
        Option<String>,
    )>::new());
    let workers = total.min(6);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    if i >= total {
                        break;
                    }
                    let (app_idx, ref name, ref local_ver, ref icon_text, icon_color, ref cfg) =
                        candidates[i];
                    let cur_done = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut cb) = progress_cb.lock() {
                        cb(cur_done, total, name);
                    }
                    let Ok(out) = Command::new("curl")
                        .args([
                            "-fsSL",
                            "--max-time",
                            "2.5",
                            "--retry",
                            "0",
                            &cfg.latest_url,
                        ])
                        .output()
                    else {
                        continue;
                    };
                    if !out.status.success() {
                        continue;
                    }
                    let yaml = String::from_utf8_lossy(&out.stdout);
                    let Some((remote_ver, dl_url)) = parse_latest_mac_yml(&yaml, &cfg.base_url)
                    else {
                        continue;
                    };
                    if is_newer_version(&remote_ver, local_ver)
                        && let Ok(mut guard) = found.lock()
                    {
                        guard.push((
                            app_idx,
                            name.clone(),
                            local_ver.clone(),
                            icon_text.clone(),
                            icon_color,
                            remote_ver,
                            dl_url.or_else(|| Some(cfg.base_url.clone())),
                        ));
                    }
                }
            });
        }
    });

    let mut updates = Vec::new();
    for (next_id, (app_idx, name, local_ver, icon_text, icon_color, remote_ver, dl_url)) in
        (start_id..).zip(found.into_inner().unwrap_or_default())
    {
        apps[app_idx].new_version = Some(remote_ver.clone());
        updates.push(UpdateItem {
            id: next_id,
            app_id: Some(apps[app_idx].id),
            name,
            package_name: None,
            icon_text,
            icon_color,
            from_version: local_ver,
            to_version: remote_ver,
            source: UpdateSource::Sparkle,
            is_cask: false,
            download_url: dl_url,
            notes: "检测到 Electron Updater 远端新版本".into(),
        });
    }

    updates
}

pub fn check_electron_updates(apps: &mut [AppEntry], start_id: usize) -> Vec<UpdateItem> {
    check_electron_updates_with_progress(apps, start_id, |_, _, _| {})
}
