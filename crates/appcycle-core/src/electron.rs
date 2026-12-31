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

/// 解析 `Contents/Resources/app-update.yml`（支持 YAML 与 JSON 格式，覆盖 generic 与 github provider）。
pub fn parse_app_update_yml(content: &str) -> Option<ElectronFeedConfig> {
    let mut provider = String::new();
    let mut url = String::new();
    let mut owner = String::new();
    let mut repo = String::new();
    let mut channel = String::new();

    if content.trim_start().starts_with('{')
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(content)
        && let Some(obj) = val.as_object()
    {
        let get_str = |k: &str| {
            obj.get(k)
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("")
        };
        provider = get_str("provider").to_lowercase();
        url = get_str("url").trim_end_matches('/').to_string();
        owner = get_str("owner").to_string();
        repo = get_str("repo").to_string();
        channel = get_str("channel").to_string();
    } else {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim().trim_matches(['"', '\'']);
                let val = v
                    .trim()
                    .trim_end_matches(',')
                    .trim()
                    .trim_matches(['"', '\'']);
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

pub type ElectronLatestMeta = (String, Option<String>, Option<String>, Option<i64>);

#[derive(Clone, Copy)]
enum MultilineField {
    ItemUrl,
    ItemSha512,
    TopPath,
    TopSha512,
}

fn is_yaml_block_scalar(val: &str) -> bool {
    matches!(val, ">" | ">-" | ">+" | "|" | "|-" | "|+")
}

/// 解析 Electron `latest-mac.yml` 提取最新版本、首选 `.zip`/`.dmg` 下载地址、对应 `sha512` 与 `releaseDate`
/// （严格按缩进块作用域防串项错配，并支持 `>-` / `|` 折叠多行值）。
pub fn parse_latest_mac_yml_with_meta(yaml: &str, base_url: &str) -> Option<ElectronLatestMeta> {
    let mut version: Option<String> = None;
    let mut published_at: Option<i64> = None;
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
    let mut ml_state: Option<(MultilineField, usize, String)> = None;

    let clean_val = |v: &str| v.trim().trim_matches('\'').trim_matches('"').to_string();
    let flush_multiline = |ml: &mut Option<(MultilineField, usize, String)>,
                           pending_url: &mut Option<String>,
                           pending_sha512: &mut Option<String>,
                           top_path: &mut Option<String>,
                           top_sha512: &mut Option<String>| {
        if let Some((field, _, buf)) = ml.take() {
            let v = clean_val(&buf);
            if !v.is_empty() {
                match field {
                    MultilineField::ItemUrl => *pending_url = Some(v),
                    MultilineField::ItemSha512 => *pending_sha512 = Some(v),
                    MultilineField::TopPath => *top_path = Some(v),
                    MultilineField::TopSha512 => *top_sha512 = Some(v),
                }
            }
        }
    };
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
        if let Some((_, key_indent, ref mut buf)) = ml_state {
            if indent > key_indent {
                buf.push_str(trimmed);
                continue;
            }
            flush_multiline(
                &mut ml_state,
                &mut pending_url,
                &mut pending_sha512,
                &mut top_path,
                &mut top_sha512,
            );
        }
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
            } else if let Some(rest) = trimmed.strip_prefix("releaseDate:") {
                published_at = crate::release_date::parse_release_timestamp(&clean_val(rest));
            } else if trimmed == "files:" {
                in_files = true;
            } else if let Some(rest) = trimmed.strip_prefix("path:") {
                let p = clean_val(rest);
                if is_yaml_block_scalar(&p) {
                    ml_state = Some((MultilineField::TopPath, indent, String::new()));
                } else if !p.is_empty() {
                    top_path = Some(p);
                }
            } else if let Some(rest) = trimmed.strip_prefix("sha512:") {
                let s = clean_val(rest);
                if is_yaml_block_scalar(&s) {
                    ml_state = Some((MultilineField::TopSha512, indent, String::new()));
                } else if !s.is_empty() {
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
                if is_yaml_block_scalar(&p) {
                    ml_state = Some((MultilineField::ItemUrl, indent + 2, String::new()));
                } else if !p.is_empty() {
                    pending_url = Some(p);
                }
            } else if let Some(v) = item_kv.strip_prefix("sha512:") {
                let s = clean_val(v);
                if is_yaml_block_scalar(&s) {
                    ml_state = Some((MultilineField::ItemSha512, indent + 2, String::new()));
                } else if !s.is_empty() {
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
                if is_yaml_block_scalar(&s) {
                    ml_state = Some((MultilineField::ItemSha512, indent, String::new()));
                } else if !s.is_empty() {
                    pending_sha512 = Some(s);
                }
            } else if let Some(rest) = trimmed.strip_prefix("url:") {
                let p = clean_val(rest);
                if is_yaml_block_scalar(&p) {
                    ml_state = Some((MultilineField::ItemUrl, indent, String::new()));
                } else if !p.is_empty() {
                    pending_url = Some(p);
                }
            }
        }
    }
    flush_multiline(
        &mut ml_state,
        &mut pending_url,
        &mut pending_sha512,
        &mut top_path,
        &mut top_sha512,
    );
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
    version.map(|v| (v, dl, sha, published_at))
}

/// 解析 Electron `latest-mac.yml` 提取最新版本、首选 `.zip`/`.dmg` 下载地址与对应 `sha512`（严格按缩进块作用域防串项错配）。
pub fn parse_latest_mac_yml_with_sha512(
    yaml: &str,
    base_url: &str,
) -> Option<(String, Option<String>, Option<String>)> {
    parse_latest_mac_yml_with_meta(yaml, base_url).map(|(v, dl, sha, _)| (v, dl, sha))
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

    struct ElectronHit {
        app_idx: usize,
        name: String,
        local_ver: String,
        icon_text: String,
        icon_color: u32,
        remote_ver: String,
        dl_url: Option<String>,
        sha512: Option<String>,
        published_at: Option<i64>,
    }

    let next_idx = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let progress_cb = Mutex::new(on_progress);
    let found = Mutex::new(Vec::<ElectronHit>::new());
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
                    let Some((remote_ver, dl_url, sha512, pub_ts)) =
                        parse_latest_mac_yml_with_meta(&yaml, &cand.cfg.base_url)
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
                        guard.push(ElectronHit {
                            app_idx: cand.app_idx,
                            name: cand.name.clone(),
                            local_ver: from_disp,
                            icon_text: cand.icon_text.clone(),
                            icon_color: cand.icon_color,
                            remote_ver,
                            dl_url,
                            sha512,
                            published_at: pub_ts,
                        });
                    }
                }
            });
        }
    });

    let mut updates = Vec::new();
    for (next_id, hit) in (start_id..).zip(found.into_inner().unwrap_or_default()) {
        apps[hit.app_idx].new_version = Some(hit.remote_ver.clone());
        updates.push(UpdateItem {
            id: next_id,
            app_id: Some(apps[hit.app_idx].id),
            name: hit.name,
            package_name: None,
            icon_text: hit.icon_text,
            icon_color: hit.icon_color,
            from_version: hit.local_ver,
            to_version: hit.remote_ver,
            source: UpdateSource::Sparkle,
            is_cask: false,
            download_url: hit.dl_url,
            expected_sha512: hit.sha512,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: true,
            published_at: hit.published_at,
            manual_download_only: false,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_app_update_yml_and_folded_latest_mac_yml() {
        let cue_json = r#"{
          "provider": "generic",
          "url": "https://download.cue.im/",
          "channel": "latest",
          "useMultipleRangeRequest": false
        }"#;
        let cfg = parse_app_update_yml(cue_json).expect("cue json");
        assert_eq!(cfg.latest_url, "https://download.cue.im/latest-mac.yml");

        let dsh_yml = "\
version: 0.4.0-rc.2
files:
  - url: >-
      https://download.deepseek.com/dsh-desk/bin/mac-arm64/stable/deepseek-harness-0.4.0-rc.2-mac-arm64.zip
    size: 376415709
    sha512: >-
      vhixFul9dJwume91+qVjCuwTPwIOwG9G9Bovyvgkmw05fFsemAiXM4/cHZAkOWDSlFcAO/Ovi9sCrjSQcyf/lg==
path: >-
  https://download.deepseek.com/dsh-desk/bin/mac-arm64/stable/deepseek-harness-0.4.0-rc.2-mac-arm64.zip
releaseDate: '2026-12-30T15:00:00.000Z'
";
        let (ver, dl, sha, pub_ts) = parse_latest_mac_yml_with_meta(
            dsh_yml,
            "https://download.deepseek.com/dsh-desk/feeds/mac-arm64",
        )
        .expect("dsh yml");
        assert_eq!(ver, "0.4.0-rc.2");
        assert_eq!(
            dl.as_deref(),
            Some(
                "https://download.deepseek.com/dsh-desk/bin/mac-arm64/stable/deepseek-harness-0.4.0-rc.2-mac-arm64.zip"
            )
        );
        assert_eq!(
            sha.as_deref(),
            Some(
                "vhixFul9dJwume91+qVjCuwTPwIOwG9G9Bovyvgkmw05fFsemAiXM4/cHZAkOWDSlFcAO/Ovi9sCrjSQcyf/lg=="
            )
        );
        assert!(pub_ts.is_some());
    }
}
