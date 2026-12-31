use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::brew_api::{
    extract_cask_bundle_ids_ranked, is_valid_cask_token, load_or_fetch_cached_json_array,
    normalize_cask_version,
};
use crate::homebrew::{find_brew, parse_brew_percent};
use crate::models::{AppEntry, AppSource};
use crate::process::quit_app;
use crate::scanner::read_app_version;
use crate::sparkle::{is_newer_than_app, is_newer_version};
use crate::trash::is_protected_path;

#[path = "adopt/plan.rs"]
pub mod plan;

const CASK_API_URL: &str = "https://formulae.brew.sh/api/cask.json";

/// 可接管至 Homebrew Cask 的本地应用匹配结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AdoptCandidate {
    pub token: String,
    pub cask_name: String,
    pub cask_version: String,
    pub homepage: Option<String>,
    pub expected_app_name: String,
    pub is_upgrade: bool,
    pub is_downgrade: bool,
    pub is_same_version: bool,
}

impl AdoptCandidate {
    pub fn strategy_summary(&self) -> &'static str {
        if self.is_same_version {
            crate::i18n::pick(
                "版本一致：优先无损接管（--adopt），保留现有应用与全部数据",
                "Same version: lossless adoption (--adopt) first, keeping app and all data",
            )
        } else if self.is_upgrade {
            crate::i18n::pick(
                "远端有更新：下载新版覆盖本体并接入 Homebrew（保留全部用户数据）",
                "Update available: download new version, replace bundle, and adopt into Homebrew (keeps all user data)",
            )
        } else if self.is_downgrade {
            crate::i18n::pick(
                "注意：Cask 收录版本低于本机当前版本，强行接管会导致应用降级",
                "Warning: Cask version is older than installed version; adopting will downgrade the app",
            )
        } else {
            crate::i18n::pick(
                "下载 Cask 产物并接入 Homebrew 统一管理（保留全部用户数据）",
                "Download Cask bundle and adopt into Homebrew management (keeps all user data)",
            )
        }
    }
}

/// 接管执行完成后的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdoptOutcome {
    pub used_adopt: bool,
    pub new_version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AdoptCaskRecord {
    token: String,
    #[serde(default)]
    name: Vec<String>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    version: String,
    #[serde(default)]
    artifacts: Vec<serde_json::Value>,
}

/// 提取 Cask `artifacts` 中声明安装到 `/Applications/` 的标准 `.app` 名称（小写）。
/// 若包含 `pkg` 或 `installer` 产物则直接返回空（一期仅接管标准 `.app` Cask，规避系统安装包风险）。
fn extract_standard_app_targets(artifacts: &[serde_json::Value]) -> Vec<String> {
    if artifacts
        .iter()
        .any(|a| a.get("pkg").is_some() || a.get("installer").is_some())
    {
        return Vec::new();
    }

    let mut targets = Vec::new();
    let mut push_name = |raw: &str| {
        if let Some(base) = Path::new(raw).file_name().and_then(|n| n.to_str()) {
            let lower = base.to_lowercase();
            if lower.ends_with(".app") && !targets.contains(&lower) {
                targets.push(lower);
            }
        }
    };

    for art in artifacts {
        let Some(app_arr) = art.get("app").and_then(|v| v.as_array()) else {
            continue;
        };
        if let Some(target_str) = art.get("target").and_then(|v| v.as_str()) {
            push_name(target_str);
            continue;
        }
        let mut explicit_target = false;
        for elem in app_arr {
            if let Some(obj) = elem.as_object()
                && let Some(t) = obj.get("target").and_then(|v| v.as_str())
            {
                push_name(t);
                explicit_target = true;
            }
        }
        if !explicit_target {
            for elem in app_arr {
                if let Some(s) = elem.as_str() {
                    push_name(s);
                }
            }
        }
    }
    targets
}

/// 列出本机 Homebrew 当前已安装的 Cask token 集合，避免重复提示接管。
fn installed_cask_tokens() -> HashSet<String> {
    let Some(brew) = find_brew() else {
        return HashSet::new();
    };
    let Ok(out) = Command::new(brew)
        .args(["list", "--cask"])
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
    else {
        return HashSet::new();
    };
    if !out.status.success() {
        return HashSet::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .collect()
}

fn is_prerelease_token(token: &str) -> bool {
    let lower = token.to_lowercase();
    lower.contains("@beta")
        || lower.contains("@nightly")
        || lower.contains("@dev")
        || lower.contains("@canary")
        || lower.ends_with("-beta")
        || lower.ends_with("-nightly")
}

fn is_prerelease_version(ver: &str) -> bool {
    let lower = ver.to_lowercase();
    lower.contains("beta")
        || lower.contains("alpha")
        || lower.contains("nightly")
        || lower.contains("canary")
        || lower.contains("dev")
        || lower.contains("-rc")
}

fn token_priority_key(token: &str) -> (u8, usize, String) {
    let has_at = u8::from(token.contains('@'));
    let is_prerelease = u8::from(is_prerelease_token(token));
    (is_prerelease * 2 + has_at, token.len(), token.to_string())
}

/// 若 Cask 带有明确数字大版本后缀（如 `surge@4`），则要求与本机主版本号一致，避免跨代降级误配。
fn matches_pinned_major_version(token: &str, app_version: &str) -> bool {
    let Some((_, suffix)) = token.split_once('@') else {
        return true;
    };
    let Ok(pinned_major) = suffix.parse::<u64>() else {
        return true;
    };
    let Some(app_major_str) = app_version.trim().split('.').next() else {
        return false;
    };
    app_major_str
        .parse::<u64>()
        .is_ok_and(|m| m == pinned_major)
}

/// 判断路径是否严格位于 `/Applications/<Name>.app` 顶层目录，并返回 `.app` 文件名。
fn top_level_applications_bundle_name(path_str: &str) -> Option<&str> {
    let rest = path_str.strip_prefix("/Applications/")?;
    if rest.is_empty() || rest.contains('/') || !rest.ends_with(".app") {
        return None;
    }
    Some(rest)
}

/// 纯函数：基于 `cask.json` 原始数据对已扫描应用执行「Bundle ID + `.app` 产物名」双重精准匹配。
pub fn match_adoptable_casks_from_json(
    raw: &str,
    apps: &[AppEntry],
    already_installed_casks: &HashSet<String>,
) -> HashMap<usize, AdoptCandidate> {
    let Ok(records) = serde_json::from_str::<Vec<AdoptCaskRecord>>(raw) else {
        return HashMap::new();
    };

    // 按 (bundle_id_lower, app_filename_lower) 建立候选索引；
    // 若同一应用键下已有任意 Cask 被本机 Homebrew 安装（如 iterm2 已装），则记录到 installed_keys，
    // 禁止再把同族变体（如 iterm2@beta）推荐成可接管项。
    let mut index: HashMap<(String, String), Vec<AdoptCaskRecord>> = HashMap::new();
    let mut installed_keys: HashSet<(String, String)> = HashSet::new();
    for rec in records {
        if rec.deprecated || rec.disabled || !is_valid_cask_token(&rec.token) {
            continue;
        }
        let app_targets = extract_standard_app_targets(&rec.artifacts);
        if app_targets.is_empty() {
            continue;
        }
        let bundle_ids: Vec<String> = extract_cask_bundle_ids_ranked(&rec.token, &rec.artifacts)
            .into_iter()
            .filter_map(|(bid, score)| (score >= 20).then_some(bid))
            .collect();
        if bundle_ids.is_empty() {
            continue;
        }
        let is_installed = already_installed_casks.contains(&rec.token.to_lowercase());
        for bid in bundle_ids {
            for app_name in &app_targets {
                let key = (bid.clone(), app_name.clone());
                if is_installed {
                    installed_keys.insert(key);
                    continue;
                }
                index.entry(key).or_default().push(AdoptCaskRecord {
                    token: rec.token.clone(),
                    name: rec.name.clone(),
                    homepage: rec.homepage.clone(),
                    deprecated: rec.deprecated,
                    disabled: rec.disabled,
                    version: rec.version.clone(),
                    artifacts: Vec::new(),
                });
            }
        }
    }

    let mut matched = HashMap::new();
    for app in apps {
        if app.source != AppSource::Manual || app.protected || app.is_web_app() {
            continue;
        }
        let Some(bundle_file) = top_level_applications_bundle_name(&app.path) else {
            continue;
        };
        let bid_lower = app.bundle_id.trim().to_lowercase();
        if bid_lower.is_empty() {
            continue;
        }
        let lookup_key = (bid_lower.clone(), bundle_file.to_lowercase());
        if installed_keys.contains(&lookup_key) {
            continue;
        }
        let Some(cands) = index.get(&lookup_key) else {
            continue;
        };
        let app_is_prerelease = is_prerelease_version(&app.version);
        let mut eligible: Vec<&AdoptCaskRecord> = cands
            .iter()
            .filter(|c| {
                // 排除微软大套装附带的 AutoUpdate 错配、`@4` 跨代大版本错配，以及向稳定版误推 @beta/@nightly
                !(bid_lower == "com.microsoft.autoupdate2" && c.token != "microsoft-auto-update")
                    && matches_pinned_major_version(&c.token, &app.version)
                    && (app_is_prerelease || !is_prerelease_token(&c.token))
            })
            .collect();
        if eligible.is_empty() {
            continue;
        }
        eligible.sort_by_key(|c| token_priority_key(&c.token));
        let best = eligible[0];

        let cask_ver = normalize_cask_version(&best.version);
        let is_latest_ver = cask_ver.is_empty() || cask_ver.eq_ignore_ascii_case("latest");
        let is_upgrade = !is_latest_ver
            && is_newer_than_app(&cask_ver, &app.version, app.build_version.as_deref());
        let is_downgrade = !is_latest_ver
            && !is_upgrade
            && !app.version.trim().is_empty()
            && is_newer_version(&app.version, &cask_ver);
        let is_same_version = !is_latest_ver && !is_upgrade && !is_downgrade;

        let cask_display_name = best
            .name
            .first()
            .cloned()
            .unwrap_or_else(|| app.name.clone());

        matched.insert(
            app.id,
            AdoptCandidate {
                token: best.token.clone(),
                cask_name: cask_display_name,
                cask_version: if is_latest_ver {
                    "latest".into()
                } else {
                    cask_ver
                },
                homepage: best.homepage.clone(),
                expected_app_name: bundle_file.to_string(),
                is_upgrade,
                is_downgrade,
                is_same_version,
            },
        );
    }

    matched
}

/// 扫描当前可接管至 Homebrew Cask 的手动安装应用（未安装 Homebrew 时直接返回空映射）。
pub fn find_adoptable_casks(apps: &[AppEntry]) -> HashMap<usize, AdoptCandidate> {
    if find_brew().is_none() {
        return HashMap::new();
    }
    let Some(raw) = load_or_fetch_cached_json_array(CASK_API_URL, "brew_casks.json") else {
        return HashMap::new();
    };
    let installed = installed_cask_tokens();
    match_adoptable_casks_from_json(&raw, apps, &installed)
}

fn run_brew_cask_install_stream_once<F>(
    brew: &str,
    token: &str,
    flag: &str,
    base_ratio: f32,
    use_askpass: bool,
    on_progress: &mut F,
) -> Result<Result<(), (bool, String)>, String>
where
    F: FnMut(f32, &str) + Send,
{
    let askpass = use_askpass
        .then(|| {
            let reason = match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => format!("接管 {}", token),
                crate::i18n::Locale::En => format!("Adopt {}", token),
            };
            crate::brew_askpass::prepare_brew_askpass(&reason)
        })
        .flatten();
    let mut cmd = Command::new(brew);
    cmd.args(["install", "--cask", flag, "--", token])
        .env("NO_COLOR", "1")
        .env("HOMEBREW_COLOR", "0")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::brew_askpass::apply_brew_sudo_askpass(&mut cmd, askpass.as_ref());

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("启动 brew install 失败", "Failed to start brew install"),
            e
        )
    })?;

    let last_line = Arc::new(Mutex::new(String::new()));
    let sudo_info = Arc::new(Mutex::new((false, None::<&'static str>)));
    let prog_state = Arc::new(Mutex::new((
        base_ratio,
        match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => {
                format!("正在执行 brew install --cask {} {}…", flag, token)
            }
            crate::i18n::Locale::En => format!("Running brew install --cask {} {}…", flag, token),
        },
    )));
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let spawn_reader = |stream: Option<Box<dyn Read + Send>>,
                        state: Arc<Mutex<(f32, String)>>,
                        last: Arc<Mutex<String>>,
                        sinfo: Arc<Mutex<(bool, Option<&'static str>)>>| {
        std::thread::spawn(move || {
            let Some(mut r) = stream else {
                return;
            };
            let mut buf = [0u8; 256];
            let mut cur = String::new();
            while let Ok(n) = r.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let text = String::from_utf8_lossy(&buf[..n]);
                for ch in text.chars() {
                    if ch == '\n' || ch == '\r' {
                        let line = cur.trim().to_string();
                        cur.clear();
                        if line.is_empty() {
                            continue;
                        }
                        let low = line.to_ascii_lowercase();
                        if (low.contains("terminal is required")
                            || low.contains("password is required"))
                            && let Ok(mut si) = sinfo.lock()
                        {
                            si.0 = true;
                        }
                        if let Some(classified) =
                            crate::brew_askpass::classify_sudo_auth_failure(&line)
                            && let Ok(mut si) = sinfo.lock()
                        {
                            si.1 = Some(classified);
                        }
                        if let Ok(mut l) = last.lock() {
                            *l = line.clone();
                        }
                        if let Ok(mut st) = state.lock() {
                            if let Some(pct) = parse_brew_percent(&line) {
                                st.0 = (0.20 + 0.55 * pct).clamp(st.0, 0.78);
                                st.1 = format!(
                                    "{} {}%",
                                    crate::i18n::pick("下载中", "Downloading"),
                                    (pct * 100.0).round() as u32
                                );
                            } else if line.contains("Downloading") || line.contains("Fetching") {
                                st.0 = st.0.max(0.20);
                                st.1 = line.chars().take(48).collect();
                            } else if line.contains("Installing Cask")
                                || line.contains("Moving App")
                                || line.contains("Adopting")
                            {
                                st.0 = st.0.max(0.82);
                                st.1 = crate::i18n::pick(
                                    "正在接管并写入 Caskroom…",
                                    "Adopting and registering in Caskroom…",
                                )
                                .into();
                            } else if line.contains("was successfully installed") {
                                st.0 = 0.98;
                                st.1 = crate::i18n::pick(
                                    "Homebrew 接管完成",
                                    "Homebrew adoption complete",
                                )
                                .into();
                            }
                        }
                    } else {
                        cur.push(ch);
                    }
                }
            }
        })
    };

    let t1 = spawn_reader(
        stdout.map(|s| Box::new(s) as Box<dyn Read + Send>),
        prog_state.clone(),
        last_line.clone(),
        sudo_info.clone(),
    );
    let t2 = spawn_reader(
        stderr.map(|s| Box::new(s) as Box<dyn Read + Send>),
        prog_state.clone(),
        last_line.clone(),
        sudo_info.clone(),
    );

    let status = loop {
        if let Ok(st) = prog_state.lock() {
            on_progress(st.0, &st.1);
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(Duration::from_millis(120)),
            Err(e) => {
                return Err(format!(
                    "{}: {}",
                    crate::i18n::pick("等待 brew 结束失败", "Failed waiting for brew to exit"),
                    e
                ));
            }
        }
    };
    let _ = t1.join();
    let _ = t2.join();

    if status.success() {
        on_progress(1.0, crate::i18n::pick("接管完成", "Adoption complete"));
        Ok(Ok(()))
    } else {
        let (needs_fallback, auth_err) = sudo_info.lock().map(|g| *g).unwrap_or((false, None));
        if let Some(msg) = auth_err {
            return Ok(Err((needs_fallback, msg.to_string())));
        }
        let tail = last_line.lock().ok().map(|s| s.clone()).unwrap_or_default();
        let err_msg = if tail.is_empty() {
            match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => {
                    format!("brew install --cask {} {} 执行失败", flag, token)
                }
                crate::i18n::Locale::En => format!("brew install --cask {} {} failed", flag, token),
            }
        } else {
            tail
        };
        Ok(Err((needs_fallback, err_msg)))
    }
}

fn run_brew_cask_install_stream<F>(
    brew: &str,
    token: &str,
    flag: &str,
    base_ratio: f32,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32, &str) + Send,
{
    let touch_id = crate::brew_askpass::is_sudo_touch_id_enabled();
    match run_brew_cask_install_stream_once(
        brew,
        token,
        flag,
        base_ratio,
        !touch_id,
        &mut on_progress,
    )? {
        Ok(()) => Ok(()),
        Err((needs_fallback, _)) if touch_id && needs_fallback => {
            on_progress(
                0.78,
                crate::i18n::pick(
                    "切换至密码授权继续接管…",
                    "Switching to password authorization to continue adoption…",
                ),
            );
            match run_brew_cask_install_stream_once(
                brew,
                token,
                flag,
                base_ratio,
                true,
                &mut on_progress,
            )? {
                Ok(()) => Ok(()),
                Err((_, err)) => Err(err),
            }
        }
        Err((_, err)) => Err(err),
    }
}

/// 将指定手动安装应用接管到 Homebrew Cask 管理（带实时进度回调）。
/// - `try_adopt_first = true`（通常用于同版本）：先尝试无损 `--adopt`，若内容有差异再回退 `--force` 覆盖本体；
/// - `try_adopt_first = false`（远端有新版本）：直接走 `--force` 下载新版覆盖本体并接入 Caskroom（保留用户数据）。
pub fn adopt_app_to_homebrew_with_progress<F>(
    app_path: &str,
    bundle_id: &str,
    app_name: &str,
    running: bool,
    token: &str,
    try_adopt_first: bool,
    mut on_progress: F,
) -> Result<AdoptOutcome, String>
where
    F: FnMut(f32, &str) + Send,
{
    let brew = find_brew().ok_or_else(|| {
        crate::i18n::pick(
            "未检测到本机 Homebrew，请先安装 brew",
            "Homebrew not detected; please install brew first",
        )
        .to_string()
    })?;
    if !is_valid_cask_token(token) {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("非法的 Cask token：{}", token),
            crate::i18n::Locale::En => format!("Invalid Cask token: {}", token),
        });
    }
    if top_level_applications_bundle_name(app_path).is_none() {
        return Err(crate::i18n::pick(
            "仅支持接管位于 /Applications 根目录下的应用",
            "Only apps directly inside /Applications can be adopted",
        )
        .into());
    }
    let path_obj = Path::new(app_path);
    if is_protected_path(path_obj) {
        return Err(crate::i18n::pick(
            "受系统保护的应用不可接管",
            "System-protected apps cannot be adopted",
        )
        .into());
    }
    let meta =
        std::fs::symlink_metadata(path_obj).map_err(|e| match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("无法读取目标应用：{}", e),
            crate::i18n::Locale::En => format!("Unable to inspect target app: {}", e),
        })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(crate::i18n::pick(
            "目标应用路径不是标准 .app 目录（或为软链接），已中止接管",
            "Target path is not a standard .app directory (or is a symlink); adoption aborted",
        )
        .into());
    }

    if running {
        let msg = match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("正在退出运行中的 {}…", app_name),
            crate::i18n::Locale::En => format!("Quitting running {}…", app_name),
        };
        on_progress(0.06, &msg);
        let _ = quit_app(bundle_id, app_name);
        std::thread::sleep(Duration::from_millis(450));
    }

    let used_adopt = if try_adopt_first {
        let msg = match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("尝试无损接管 {} (--adopt)…", token),
            crate::i18n::Locale::En => format!("Trying lossless adoption for {} (--adopt)…", token),
        };
        on_progress(0.10, &msg);
        match run_brew_cask_install_stream(brew, token, "--adopt", 0.12, &mut on_progress) {
            Ok(()) => true,
            Err(_) => {
                on_progress(
                    0.15,
                    crate::i18n::pick(
                        "本地包内容存在差异，切换为覆盖接管 (--force)…",
                        "Local bundle differs; falling back to force adoption (--force)…",
                    ),
                );
                run_brew_cask_install_stream(brew, token, "--force", 0.18, &mut on_progress)?;
                false
            }
        }
    } else {
        let msg = match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("正在通过 Homebrew 接管 {}…", token),
            crate::i18n::Locale::En => format!("Adopting {} via Homebrew…", token),
        };
        on_progress(0.10, &msg);
        run_brew_cask_install_stream(brew, token, "--force", 0.12, &mut on_progress)?;
        false
    };

    let new_version = read_app_version(path_obj);
    Ok(AdoptOutcome {
        used_adopt,
        new_version,
    })
}

/// 纯函数：从 `cask.json` 原始字符串提取指定已安装 Cask token 对应的 `(app_filenames_lower, bundle_ids_lower)`。
pub(crate) fn extract_installed_cask_identities_from_json(
    raw: &str,
    installed_tokens: &HashSet<String>,
) -> (HashSet<String>, HashSet<String>) {
    let mut app_names = HashSet::new();
    let mut bundle_ids = HashSet::new();
    if installed_tokens.is_empty() {
        return (app_names, bundle_ids);
    }
    let Ok(records) = serde_json::from_str::<Vec<AdoptCaskRecord>>(raw) else {
        return (app_names, bundle_ids);
    };
    for rec in records {
        if !installed_tokens.contains(&rec.token.to_lowercase()) {
            continue;
        }
        for name in extract_standard_app_targets(&rec.artifacts) {
            app_names.insert(name);
        }
        // 仅保留亲和度 >= 20 的主归属 Bundle ID，剔除 `uninstall.quit` 中共享伴生进程（如 microsoft-excel 中的 com.microsoft.autoupdate2）
        for (bid, score) in extract_cask_bundle_ids_ranked(&rec.token, &rec.artifacts) {
            if score >= 20 {
                bundle_ids.insert(bid);
            }
        }
    }
    (app_names, bundle_ids)
}

/// 仅读取本地已缓存的 `brew_casks.json`（不触发网络请求），补全本机已安装 Cask 对应的 `.app` 名与 Bundle ID，
/// 解决如 `iTerm.app` (`iterm2`)、`企业微信.app` (`wechatwork`)、`Cue.app` (`manus-cue`) 归属识别漏判问题。
pub(crate) fn installed_cask_identities_from_cache(
    installed_tokens: &HashSet<String>,
) -> (HashSet<String>, HashSet<String>) {
    if installed_tokens.is_empty() {
        return (HashSet::new(), HashSet::new());
    }
    let Some(path) = crate::fs_utils::home_dir()
        .map(|h| h.join("Library/Caches/com.appcycle.desktop/brew_casks.json"))
    else {
        return (HashSet::new(), HashSet::new());
    };
    let Some(raw) = crate::brew_api::read_cached_json_safe(&path) else {
        return (HashSet::new(), HashSet::new());
    };
    extract_installed_cask_identities_from_json(&raw, installed_tokens)
}
