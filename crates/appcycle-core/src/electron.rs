use std::path::Path;
use std::process::Command;

use crate::models::{AppEntry, UpdateItem, UpdateSource};
use crate::update_verify::is_https_url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElectronFeedConfig {
    pub latest_url: String,
    pub base_url: String,
}

/// 判断 URL 是否指向更新清单 / 签名等元数据文件（而非实际安装包），
/// 防止回退浏览器打开时误下载 `.yml` / `.yaml` / `.xml` / `.blockmap` 等文件。
pub fn is_metadata_feed_url(url: &str) -> bool {
    let clean = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .trim()
        .to_ascii_lowercase();
    [
        ".yml",
        ".yaml",
        ".xml",
        ".rss",
        ".json",
        ".blockmap",
        ".sig",
        ".sha256",
        ".sha512",
    ]
    .iter()
    .any(|ext| clean.ends_with(ext))
}

/// 解析 `Contents/Resources/app-update.yml`（支持 generic 与 github 两种最常见 provider）。
pub fn parse_app_update_yml(content: &str) -> Option<ElectronFeedConfig> {
    let mut provider = String::new();
    let mut url = String::new();
    let mut owner = String::new();
    let mut repo = String::new();
    let mut channel = String::new();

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
                "channel" => channel = val.to_string(),
                _ => {}
            }
        }
    }

    let manifest_name = if !channel.is_empty()
        && channel.len() <= 32
        && channel
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !channel.contains("..")
    {
        format!("{}-mac.yml", channel)
    } else {
        "latest-mac.yml".to_string()
    };

    if !url.is_empty() && is_https_url(&url) {
        let lower = url.to_ascii_lowercase();
        if lower.ends_with(".yml") || lower.ends_with(".yaml") {
            let base = url
                .rsplit_once('/')
                .map(|(dir, _)| dir.to_string())
                .unwrap_or_else(|| url.clone());
            return Some(ElectronFeedConfig {
                latest_url: url,
                base_url: base,
            });
        }
        return Some(ElectronFeedConfig {
            latest_url: format!("{}/{}", url, manifest_name),
            base_url: url,
        });
    }

    if provider == "github" && !owner.is_empty() && !repo.is_empty() {
        let full_repo = format!("{}/{}", owner, repo);
        if !crate::discover::is_valid_github_repo(&full_repo) {
            return None;
        }
        let base = format!("https://github.com/{}/releases/latest/download", full_repo);
        return Some(ElectronFeedConfig {
            latest_url: format!("{}/{}", base, manifest_name),
            base_url: base,
        });
    }

    None
}

/// 解析 Electron `latest-mac.yml` 提取最新版本、首选 `.zip`/`.dmg` 下载地址与对应 `sha512`（严格按缩进块作用域防串项错配）。
pub fn parse_latest_mac_yml_with_sha512(
    yaml: &str,
    base_url: &str,
) -> Option<(String, Option<String>, Option<String>)> {
    let mut version: Option<String> = None;
    let mut in_files = false;
    let mut list_indent: Option<usize> = None;
    let mut cur_item_indent: Option<usize> = None;
    let mut nested_block_indent: Option<usize> = None;
    let mut pending_url: Option<String> = None;
    let mut pending_sha512: Option<String> = None;
    let mut top_path: Option<String> = None;
    let mut top_sha512: Option<String> = None;
    let mut first_zip: Option<(String, Option<String>)> = None;
    let mut first_dmg: Option<(String, Option<String>)> = None;
    let mut fallback: Option<(String, Option<String>)> = None;

    let clean_val = |v: &str| v.trim().trim_matches('\'').trim_matches('"').to_string();
    let record_candidate =
        |p: String,
         sha: Option<String>,
         first_zip: &mut Option<(String, Option<String>)>,
         first_dmg: &mut Option<(String, Option<String>)>,
         fallback: &mut Option<(String, Option<String>)>| {
            let full = if p.starts_with("https://") || p.starts_with("http://") {
                p.clone()
            } else {
                format!(
                    "{}/{}",
                    base_url.trim_end_matches('/'),
                    p.trim_start_matches('/')
                )
            };
            if !is_https_url(&full) {
                return;
            }
            let lower = p
                .split(['?', '#'])
                .next()
                .unwrap_or(&p)
                .to_ascii_lowercase();
            let prefer_arm = !cfg!(target_arch = "x86_64");
            let is_arm_pkg = lower.contains("arm64") || lower.contains("aarch64");
            let matches_host_arch = if prefer_arm { is_arm_pkg } else { !is_arm_pkg };
            if lower.ends_with(".zip") {
                if matches_host_arch || first_zip.is_none() {
                    *first_zip = Some((full, sha));
                }
            } else if lower.ends_with(".dmg") {
                if matches_host_arch || first_dmg.is_none() {
                    *first_dmg = Some((full, sha));
                }
            } else if lower.ends_with(".pkg") && fallback.is_none() {
                *fallback = Some((full, sha));
            }
        };

    for line in yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
        if indent == 0 {
            if in_files && let Some(p) = pending_url.take() {
                record_candidate(
                    p,
                    pending_sha512.take(),
                    &mut first_zip,
                    &mut first_dmg,
                    &mut fallback,
                );
            } else {
                pending_sha512.take();
            }
            in_files = false;
            list_indent = None;
            cur_item_indent = None;
            nested_block_indent = None;
            if let Some(rest) = trimmed.strip_prefix("version:") {
                let v = clean_val(rest).trim_start_matches('v').to_string();
                if !v.is_empty() {
                    version = Some(v);
                }
            } else if trimmed == "files:" {
                in_files = true;
            } else if let Some(rest) = trimmed.strip_prefix("path:") {
                let p = clean_val(rest);
                if !p.is_empty() {
                    top_path = Some(p);
                }
            } else if let Some(rest) = trimmed.strip_prefix("sha512:") {
                let s = clean_val(rest);
                if !s.is_empty() {
                    top_sha512 = Some(s);
                }
            }
            continue;
        }
        if !in_files {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| if trimmed == "-" { Some("") } else { None })
        {
            if list_indent.is_none() {
                list_indent = Some(indent);
            }
            if list_indent != Some(indent) {
                continue;
            }
            nested_block_indent = None;
            if let Some(p) = pending_url.take() {
                record_candidate(
                    p,
                    pending_sha512.take(),
                    &mut first_zip,
                    &mut first_dmg,
                    &mut fallback,
                );
            } else {
                pending_sha512.take();
            }
            cur_item_indent = Some(indent);
            let item_kv = rest.trim();
            if let Some(v) = item_kv.strip_prefix("url:") {
                let p = clean_val(v);
                if !p.is_empty() {
                    pending_url = Some(p);
                }
            } else if let Some(v) = item_kv.strip_prefix("sha512:") {
                let s = clean_val(v);
                if !s.is_empty() {
                    pending_sha512 = Some(s);
                }
            }
        } else if let Some(item_ind) = cur_item_indent
            && indent > item_ind
        {
            if let Some(nb) = nested_block_indent {
                if indent > nb {
                    continue;
                }
                nested_block_indent = None;
            }
            if trimmed.ends_with(':') {
                nested_block_indent = Some(indent);
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("sha512:") {
                let s = clean_val(rest);
                if !s.is_empty() {
                    pending_sha512 = Some(s);
                }
            } else if let Some(rest) = trimmed.strip_prefix("url:") {
                let p = clean_val(rest);
                if !p.is_empty() {
                    pending_url = Some(p);
                }
            }
        }
    }
    if let Some(p) = pending_url.take() {
        record_candidate(
            p,
            pending_sha512.take(),
            &mut first_zip,
            &mut first_dmg,
            &mut fallback,
        );
    }
    if first_zip.is_none()
        && first_dmg.is_none()
        && fallback.is_none()
        && let Some(p) = top_path
    {
        record_candidate(p, top_sha512, &mut first_zip, &mut first_dmg, &mut fallback);
    }

    let chosen = first_zip.or(first_dmg).or(fallback);
    let (dl, sha) = match chosen {
        Some((u, s)) => (Some(u), s),
        None => (None, None),
    };
    version.map(|v| (v, dl, sha))
}

/// 解析 Electron `latest-mac.yml` 提取最新版本与首选 `.zip`/`.dmg` 下载地址。
pub fn parse_latest_mac_yml(yaml: &str, base_url: &str) -> Option<(String, Option<String>)> {
    parse_latest_mac_yml_with_sha512(yaml, base_url).map(|(v, dl, _)| (v, dl))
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

    if crate::settings::offline_checks() {
        return Vec::new();
    }

    struct ElectronCandidate {
        app_idx: usize,
        name: String,
        local_ver: String,
        local_build: Option<String>,
        icon_text: String,
        icon_color: u32,
        cfg: ElectronFeedConfig,
    }

    let candidates: Vec<ElectronCandidate> = apps
        .iter()
        .enumerate()
        .filter_map(|(idx, a)| {
            if a.new_version.is_some() || a.protected {
                return None;
            }
            let yml_path = Path::new(&a.path).join("Contents/Resources/app-update.yml");
            let content = std::fs::read_to_string(&yml_path).ok()?;
            let cfg = parse_app_update_yml(&content)?;
            Some(ElectronCandidate {
                app_idx: idx,
                name: a.name.clone(),
                local_ver: a.version.clone(),
                local_build: a.build_version.clone(),
                icon_text: a.icon_text.clone(),
                icon_color: a.icon_color,
                cfg,
            })
        })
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
                    let cand = &candidates[i];
                    let cur_done = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut cb) = progress_cb.lock() {
                        cb(cur_done, total, &cand.name);
                    }
                    if crate::settings::offline_checks() {
                        break;
                    }
                    let Ok(out) = Command::new("/usr/bin/curl")
                        .args([
                            "-fsSL",
                            "--proto",
                            "=https",
                            "--proto-redir",
                            "=https",
                            "--max-filesize",
                            "2097152",
                            "--max-time",
                            "3",
                            "--retry",
                            "0",
                            "--",
                            &cand.cfg.latest_url,
                        ])
                        .output()
                    else {
                        continue;
                    };
                    if !out.status.success() {
                        continue;
                    }
                    let yaml = String::from_utf8_lossy(&out.stdout);
                    let Some((remote_ver, dl_url, sha512)) =
                        parse_latest_mac_yml_with_sha512(&yaml, &cand.cfg.base_url)
                    else {
                        continue;
                    };
                    if crate::sparkle::is_newer_than_app(
                        &remote_ver,
                        &cand.local_ver,
                        cand.local_build.as_deref(),
                    ) && let Ok(mut guard) = found.lock()
                    {
                        let from_disp = crate::sparkle::display_installed_version(
                            &cand.local_ver,
                            cand.local_build.as_deref(),
                            &remote_ver,
                        );
                        guard.push((
                            cand.app_idx,
                            cand.name.clone(),
                            from_disp,
                            cand.icon_text.clone(),
                            cand.icon_color,
                            remote_ver,
                            dl_url,
                            sha512,
                        ));
                    }
                }
            });
        }
    });

    let mut updates = Vec::new();
    for (next_id, (app_idx, name, local_ver, icon_text, icon_color, remote_ver, dl_url, sha512)) in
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
            expected_sha512: sha512,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: true,
            notes: crate::i18n::pick(
                "检测到 Electron Updater 远端新版本",
                "New Electron Updater release available",
            )
            .into(),
        });
    }

    updates
}

pub fn check_electron_updates(apps: &mut [AppEntry], start_id: usize) -> Vec<UpdateItem> {
    check_electron_updates_with_progress(apps, start_id, |_, _, _| {})
}
