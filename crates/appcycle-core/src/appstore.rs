use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::models::{
    AppEntry, AppSource, UpdateItem, UpdateSource, icon_color_for_name, icon_fallback_text,
};
use crate::sparkle::{display_installed_version, is_newer_than_app};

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
    #[serde(rename = "currentVersionReleaseDate", default)]
    current_version_release_date: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MasListNdjsonLine {
    #[serde(rename = "adamID", default)]
    adam_id: Option<u64>,
    #[serde(rename = "bundleID", default)]
    bundle_id: Option<String>,
}

/// 探测本机是否已安装 `mas`（Mac App Store CLI）。
pub fn find_mas() -> Option<&'static str> {
    ["/opt/homebrew/bin/mas", "/usr/local/bin/mas"]
        .into_iter()
        .find(|&bin| {
            Command::new(bin)
                .arg("--version")
                .env("MAS_NO_AUTO_INDEX", "1")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
}

/// 校验 Mac App Store `adamID` 是否为非零纯数字标识符（1..=24 位），阻断任何参数注入。
pub fn is_valid_mas_app_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 24
        && id.bytes().all(|b| b.is_ascii_digit())
        && id.bytes().any(|b| b != b'0')
}

/// 通过 Homebrew 一键安装 `mas` CLI 工具（支持 Touch ID / 内置授权框）。
pub fn install_mas_via_homebrew() -> Result<String, String> {
    if crate::settings::offline_checks() {
        return Err(crate::i18n::pick(
            "当前已开启离线模式，无法联网安装 mas",
            "Offline mode is enabled; cannot install mas over the network",
        )
        .into());
    }
    if find_mas().is_some() {
        return Ok(crate::i18n::pick("本机已安装 mas", "mas is already installed").into());
    }
    let Some(brew) = crate::homebrew::find_brew() else {
        return Err(crate::i18n::pick(
            "未检测到 Homebrew，请先安装 Homebrew 后再安装 mas",
            "Homebrew not detected; install Homebrew first before installing mas",
        )
        .into());
    };
    let exec_install = |use_askpass: bool| {
        let askpass = use_askpass
            .then(|| {
                crate::brew_askpass::prepare_brew_askpass(crate::i18n::pick(
                    "安装 mas",
                    "Install mas",
                ))
            })
            .flatten();
        let mut cmd = Command::new(brew);
        cmd.args(["install", "--formula", "--", "mas"])
            .env("HOMEBREW_NO_AUTO_UPDATE", "1")
            .env("NO_COLOR", "1")
            .env("HOMEBREW_COLOR", "0");
        crate::brew_askpass::apply_brew_sudo_askpass(&mut cmd, askpass.as_ref());
        cmd.output()
    };
    let touch_id = crate::brew_askpass::is_sudo_touch_id_enabled();
    let mut out = exec_install(!touch_id).map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick(
                "调用 brew install mas 失败",
                "Failed to run brew install mas"
            ),
            e
        )
    })?;
    if !out.status.success() && touch_id {
        let se = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
        if se.contains("terminal is required") || se.contains("password is required") {
            out = exec_install(true).map_err(|e| {
                format!(
                    "{}: {}",
                    crate::i18n::pick(
                        "调用 brew install mas 失败",
                        "Failed to run brew install mas"
                    ),
                    e
                )
            })?;
        }
    }
    if out.status.success() && find_mas().is_some() {
        Ok(crate::i18n::pick(
            "已成功安装 mas，已启用原生 Mac App Store 更新引擎",
            "Installed mas; native Mac App Store update engine enabled",
        )
        .into())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if let Some(auth_err) = crate::brew_askpass::classify_sudo_auth_failure(&stderr) {
            return Err(auth_err.to_string());
        }
        Err(if stderr.is_empty() {
            crate::i18n::pick(
                "brew install mas 未成功完成",
                "brew install mas did not complete successfully",
            )
            .into()
        } else {
            match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => format!("安装 mas 失败：{}", stderr),
                crate::i18n::Locale::En => format!("Failed to install mas: {}", stderr),
            }
        })
    }
}

/// 调用 `mas upgrade -- <adam_id>` 尝试在当前普通用户权限下升级指定 App Store 应用。
/// 安全边界：由于 `/opt/homebrew/bin/mas` 归属普通用户可写目录，**严禁**通过 `sudo` 提权以 root 身份执行 `mas`；
/// 当遇到 `root:wheel` 商店应用提示权限不足时，直接返回错误并由前端无缝接力唤起系统官方 App Store 完成更新。
pub fn upgrade_mas_app(adam_id: &str) -> Result<String, String> {
    if !is_valid_mas_app_id(adam_id) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("无效的 App Store 应用 ID：{}", adam_id),
            crate::i18n::Locale::En => format!("Invalid App Store app ID: {}", adam_id),
        });
    }
    let Some(mas) = find_mas() else {
        return Err(crate::i18n::pick("未检测到 mas CLI", "mas CLI not detected").into());
    };
    let Some((ok, combined)) =
        run_mas_with_timeout(mas, &["upgrade", "--", adam_id], Duration::from_secs(180))
    else {
        return Err(crate::i18n::pick("mas upgrade 执行超时", "mas upgrade timed out").into());
    };
    let lower = combined.to_ascii_lowercase();
    if !ok
        || lower.contains("requires root")
        || lower.contains("root privileges")
        || lower.contains("permission denied")
        || lower.contains("error:")
    {
        let first_err = combined
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with("Warning:"))
            .unwrap_or_else(|| {
                crate::i18n::pick(
                    "需要系统 App Store 授权",
                    "System App Store authorization required",
                )
            });
        return Err(first_err.to_string());
    }
    Ok(match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!("已通过 mas 完成升级 (#{})", adam_id),
        crate::i18n::Locale::En => format!("Upgraded via mas (#{})", adam_id),
    })
}

/// 带超时保护运行 `mas` 子命令，自动注入 `MAS_NO_AUTO_INDEX=1` 避免触发后台 Spotlight 重建阻塞。
fn run_mas_with_timeout(mas_bin: &str, args: &[&str], timeout: Duration) -> Option<(bool, String)> {
    let mut child = Command::new(mas_bin)
        .args(args)
        .env("MAS_NO_AUTO_INDEX", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;

    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let h_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut r) = out_pipe {
            let _ = r.take(8 * 1024 * 1024).read_to_end(&mut buf);
        }
        buf
    });
    let h_err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut r) = err_pipe {
            let _ = r.take(2 * 1024 * 1024).read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };

    let stdout_bytes = h_out.join().unwrap_or_default();
    let stderr_bytes = h_err.join().unwrap_or_default();
    let st = status?;
    let stdout_str = String::from_utf8_lossy(&stdout_bytes);
    let stderr_str = String::from_utf8_lossy(&stderr_bytes);
    let combined = if stderr_str.trim().is_empty() {
        stdout_str.into_owned()
    } else if stdout_str.trim().is_empty() {
        stderr_str.into_owned()
    } else {
        format!("{}\n{}", stdout_str, stderr_str)
    };
    Some((st.success(), combined))
}

/// 解析 `mas list --json` 的 NDJSON 输出（每行一个 JSON 对象），构建 `adam_id -> bundle_id_lower` 映射。
pub fn parse_mas_list_ndjson(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('{') {
            continue;
        }
        if let Ok(rec) = serde_json::from_str::<MasListNdjsonLine>(trimmed)
            && let (Some(adam), Some(bid)) = (rec.adam_id, rec.bundle_id)
        {
            let bid_clean = bid.trim().to_lowercase();
            if adam > 0 && !bid_clean.is_empty() {
                map.insert(adam.to_string(), bid_clean);
            }
        }
    }
    map
}

/// 解析 `mas outdated` 文本输出（兼容 `mas 1.x ~ 7.x` 右对齐前导空格格式）：
/// 例如 ` 932747118  Shadowrocket          (2.2.93 -> 2.2.94)` -> `("932747118", "Shadowrocket", "2.2.93", "2.2.94")`。
pub fn parse_mas_outdated_output(raw: &str) -> Vec<(String, String, String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("Warning:") {
            continue;
        }
        let digit_len = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digit_len == 0 {
            continue;
        }
        let adam_id = &trimmed[..digit_len];
        if !is_valid_mas_app_id(adam_id) {
            continue;
        }
        let rest = trimmed[digit_len..].trim();
        if !rest.ends_with(')') {
            continue;
        }
        let Some(open_paren) = rest.rfind('(') else {
            continue;
        };
        let app_name = rest[..open_paren].trim();
        let ver_pair = &rest[open_paren + 1..rest.len() - 1];
        let Some((from_raw, to_raw)) = ver_pair.split_once("->") else {
            continue;
        };
        let from_ver = from_raw.trim();
        let to_ver = to_raw.trim();
        if app_name.is_empty() || from_ver.is_empty() || to_ver.is_empty() || to_ver == "unknown" {
            continue;
        }
        out.push((
            adam_id.to_string(),
            app_name.to_string(),
            from_ver.to_string(),
            to_ver.to_string(),
        ));
    }
    out
}

pub type ItunesLookupMeta = (String, String, Option<String>, Option<i64>);

/// 解析 Apple iTunes Lookup API JSON，返回 `(version, store_url, release_notes, published_at)`。
/// 仅匹配 `kind == "mac-software"` 且 `bundleId` 一致的条目。
pub fn parse_itunes_lookup_full(raw: &str, expected_bundle_id: &str) -> Option<ItunesLookupMeta> {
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
    let published_at = target
        .current_version_release_date
        .as_deref()
        .and_then(crate::release_date::parse_release_timestamp);
    Some((
        target.version.trim().to_string(),
        store_url,
        notes,
        published_at,
    ))
}

/// 解析 Apple iTunes Lookup API JSON，返回 `(version, store_url, release_notes)`。
pub fn parse_itunes_lookup_json(
    raw: &str,
    expected_bundle_id: &str,
) -> Option<(String, String, Option<String>)> {
    parse_itunes_lookup_full(raw, expected_bundle_id).map(|(v, u, n, _)| (v, u, n))
}

fn fetch_lookup_country(bundle_id: &str, country: &str) -> Option<ItunesLookupMeta> {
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
            "--",
            &url,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_itunes_lookup_full(&String::from_utf8_lossy(&out.stdout), bundle_id)
}

/// 依次查询国区与美区 iTunes Lookup API 获取 Mac App Store 最新版本。
pub fn lookup_app_store_latest(bundle_id: &str) -> Option<(String, String, Option<String>)> {
    lookup_app_store_latest_full(bundle_id).map(|(v, u, n, _)| (v, u, n))
}

fn lookup_app_store_latest_full(bundle_id: &str) -> Option<ItunesLookupMeta> {
    fetch_lookup_country(bundle_id, "cn").or_else(|| fetch_lookup_country(bundle_id, "us"))
}

/// 尝试通过本机 `mas outdated` 原生引擎检测更新；成功返回 `Some(updates)`，未安装或执行异常返回 `None` 以便无缝回退 Web API。
fn try_check_via_mas<F>(
    apps: &mut [AppEntry],
    base_id: usize,
    on_progress: &mut F,
) -> Option<Vec<UpdateItem>>
where
    F: FnMut(usize, usize, &str) + Send,
{
    let mas = find_mas()?;
    on_progress(0, 1, "mas outdated");
    let (ok, stdout) = run_mas_with_timeout(mas, &["outdated"], Duration::from_secs(12))?;
    if !ok {
        return None;
    }
    let outdated = parse_mas_outdated_output(&stdout);
    if outdated.is_empty() {
        on_progress(
            1,
            1,
            crate::i18n::pick("mas 已完成校验", "mas check complete"),
        );
        return Some(Vec::new());
    }

    let adam_to_bundle = run_mas_with_timeout(mas, &["list", "--json"], Duration::from_secs(5))
        .filter(|(ok_list, _)| *ok_list)
        .map(|(_, raw)| parse_mas_list_ndjson(&raw))
        .unwrap_or_default();

    let mut updates = Vec::new();
    let total = outdated.len();
    for (idx, (adam_id, mas_name, mas_from, mas_to)) in outdated.into_iter().enumerate() {
        on_progress(idx + 1, total, &mas_name);
        let mapped_bid = adam_to_bundle.get(&adam_id);
        let matched_idx = apps
            .iter()
            .position(|a| {
                !a.protected && mapped_bid.is_some_and(|b| a.bundle_id.eq_ignore_ascii_case(b))
            })
            .or_else(|| {
                apps.iter().position(|a| {
                    a.source == AppSource::AppStore
                        && !a.protected
                        && a.name.eq_ignore_ascii_case(&mas_name)
                })
            });

        let store_url = format!("macappstore://apps.apple.com/app/id{}", adam_id);
        let next_id = base_id + updates.len();

        if let Some(app_idx) = matched_idx {
            let app = &mut apps[app_idx];
            if app.new_version.is_some() {
                continue;
            }
            if !is_newer_than_app(&mas_to, &app.version, app.build_version.as_deref()) {
                continue;
            }
            let from_disp =
                display_installed_version(&app.version, app.build_version.as_deref(), &mas_to);
            app.new_version = Some(mas_to.clone());
            updates.push(UpdateItem {
                id: next_id,
                app_id: Some(app.id),
                name: app.name.clone(),
                package_name: Some(adam_id.clone()),
                icon_text: app.icon_text.clone(),
                icon_color: app.icon_color,
                from_version: from_disp,
                to_version: mas_to,
                source: UpdateSource::AppStore,
                is_cask: false,
                download_url: Some(store_url),
                expected_sha512: None,
                expected_sha256: None,
                expected_ed_signature: None,
                require_integrity_check: false,
                published_at: None,
                manual_download_only: false,
                notes: match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => {
                        format!("来源：Mac App Store 原生引擎 (mas #{})", adam_id)
                    }
                    crate::i18n::Locale::En => {
                        format!("Source: Native Mac App Store engine (mas #{})", adam_id)
                    }
                },
            });
        } else {
            updates.push(UpdateItem {
                id: next_id,
                app_id: None,
                name: mas_name.clone(),
                package_name: Some(adam_id.clone()),
                icon_text: icon_fallback_text(&mas_name),
                icon_color: icon_color_for_name(&mas_name),
                from_version: mas_from,
                to_version: mas_to,
                source: UpdateSource::AppStore,
                is_cask: false,
                download_url: Some(store_url),
                expected_sha512: None,
                expected_sha256: None,
                expected_ed_signature: None,
                require_integrity_check: false,
                published_at: None,
                manual_download_only: false,
                notes: match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => {
                        format!("来源：Mac App Store 原生引擎 (mas #{})", adam_id)
                    }
                    crate::i18n::Locale::En => {
                        format!("Source: Native Mac App Store engine (mas #{})", adam_id)
                    }
                },
            });
        }
    }

    Some(updates)
}

/// 双模检测本机 Mac App Store 应用更新：
/// 1. 若已安装 `mas` CLI，优先走原生 `mas outdated`（毫秒级完成，精准覆盖 iOS/Mac 通用购买应用）；
/// 2. 若未安装 `mas` 或执行异常，自动无缝回退至国区/美区 iTunes Lookup API 免登录并发检测。
pub fn check_app_store_updates_with_progress<F>(
    apps: &mut [AppEntry],
    base_id: usize,
    mut on_progress: F,
) -> Vec<UpdateItem>
where
    F: FnMut(usize, usize, &str) + Send,
{
    if crate::settings::offline_checks() {
        return Vec::new();
    }

    let has_any_mas_app = apps
        .iter()
        .any(|a| a.source == AppSource::AppStore && !a.protected && a.new_version.is_none());
    if !has_any_mas_app {
        return Vec::new();
    }

    if let Some(mas_updates) = try_check_via_mas(apps, base_id, &mut on_progress) {
        return mas_updates;
    }

    struct StoreTarget {
        app_idx: usize,
        app_id: usize,
        name: String,
        bundle_id: String,
        version: String,
        build_version: Option<String>,
        icon_text: String,
        icon_color: u32,
    }

    let targets: Vec<StoreTarget> = apps
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            a.source == AppSource::AppStore
                && !a.protected
                && a.new_version.is_none()
                && !a.bundle_id.trim().is_empty()
                && !a.version.trim().is_empty()
        })
        .map(|(idx, a)| StoreTarget {
            app_idx: idx,
            app_id: a.id,
            name: a.name.clone(),
            bundle_id: a.bundle_id.clone(),
            version: a.version.clone(),
            build_version: a.build_version.clone(),
            icon_text: a.icon_text.clone(),
            icon_color: a.icon_color,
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
                    let Some(t) = targets.get(pos) else {
                        break;
                    };
                    if crate::settings::offline_checks() {
                        break;
                    }
                    if let Some((latest, store_url, notes, pub_ts)) =
                        lookup_app_store_latest_full(&t.bundle_id)
                        && is_newer_than_app(&latest, &t.version, t.build_version.as_deref())
                    {
                        let note_text = notes
                            .map(|n| match crate::i18n::current_locale() {
                                crate::i18n::Locale::ZhHans => format!("App Store 新版本：{}", n),
                                crate::i18n::Locale::En => format!("App Store update: {}", n),
                            })
                            .unwrap_or_else(|| {
                                crate::i18n::pick(
                                    "来源：Apple iTunes 公开目录检测",
                                    "Source: Apple iTunes public catalog",
                                )
                                .into()
                            });
                        let from_disp = display_installed_version(
                            &t.version,
                            t.build_version.as_deref(),
                            &latest,
                        );
                        let item = UpdateItem {
                            id: base_id,
                            app_id: Some(t.app_id),
                            name: t.name.clone(),
                            package_name: Some(t.bundle_id.clone()),
                            icon_text: t.icon_text.clone(),
                            icon_color: t.icon_color,
                            from_version: from_disp,
                            to_version: latest,
                            source: UpdateSource::AppStore,
                            is_cask: false,
                            download_url: Some(store_url),
                            expected_sha512: None,
                            expected_sha256: None,
                            expected_ed_signature: None,
                            require_integrity_check: false,
                            published_at: pub_ts,
                            manual_download_only: false,
                            notes: note_text,
                        };
                        if let Ok(mut g) = results.lock() {
                            g.push((t.app_idx, item));
                        }
                    }
                    let finished = done_cnt.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut f) = cb.lock() {
                        f(finished, total, &t.name);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mas_outdated_with_leading_spaces_warnings_and_localized_names() {
        let sample = "\
Warning: Found a likely App Store app that is not indexed in Spotlight
 932747118  Shadowrocket          (2.2.93 -> 2.2.94)
6447957425  沉浸式翻译 (Safari)   (1.36.5 -> 1.37.0)
1569813296  1Password for Safari  (8.12.50 -> unknown)
";
        let parsed = parse_mas_outdated_output(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[0],
            (
                "932747118".into(),
                "Shadowrocket".into(),
                "2.2.93".into(),
                "2.2.94".into()
            )
        );
        assert_eq!(
            parsed[1],
            (
                "6447957425".into(),
                "沉浸式翻译 (Safari)".into(),
                "1.36.5".into(),
                "1.37.0".into()
            )
        );
    }

    #[test]
    fn parses_mas_list_ndjson_and_validates_adam_id() {
        let ndjson = r#"
Warning: Indexing now
{"name":""}
{"adamID":6447957425,"bundleID":"com.immersivetranslate.Immersive-Translate","name":"沉浸式翻译"}
{"adamID":497799835,"bundleID":"com.apple.dt.Xcode","name":"Xcode"}
"#;
        let map = parse_mas_list_ndjson(ndjson);
        assert_eq!(
            map.get("6447957425").map(String::as_str),
            Some("com.immersivetranslate.immersive-translate")
        );
        assert_eq!(
            map.get("497799835").map(String::as_str),
            Some("com.apple.dt.xcode")
        );
        assert!(is_valid_mas_app_id("6447957425"));
        assert!(!is_valid_mas_app_id(""));
        assert!(!is_valid_mas_app_id("--force"));
        assert!(!is_valid_mas_app_id("123;id"));
    }
}
