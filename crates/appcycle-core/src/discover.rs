pub mod custom_health;
pub mod preview;
pub mod queue;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::brew_api::{is_valid_cask_token, load_or_fetch_cached_json_array, search_casks};
use crate::fs_utils::{escape_applescript_string, home_dir};
use crate::homebrew::find_brew;
use crate::i18n_err::err_cn_colon;

const FORMULA_API_URL: &str = "https://formulae.brew.sh/api/formula.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoverSource {
    #[default]
    All,
    Cask,
    Formula,
    GitHub,
    Custom,
}

impl DiscoverSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => crate::i18n::pick("全部", "All"),
            Self::Cask => crate::i18n::pick("Cask 应用", "Cask Apps"),
            Self::Formula => crate::i18n::pick("CLI 工具", "CLI Tools"),
            Self::GitHub => crate::i18n::pick("GitHub 开源", "GitHub Open Source"),
            Self::Custom => crate::i18n::pick("自定义源", "Custom Sources"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscoverItem {
    pub id: String,
    pub source: DiscoverSource,
    pub name: String,
    pub desc: String,
    pub version: String,
    pub badge: Option<String>,
    pub stars: Option<u64>,
    pub homepage: Option<String>,
    pub download_url: Option<String>,
    pub installed: bool,
}

#[derive(Debug, Deserialize)]
struct FormulaRecord {
    name: String,
    #[serde(default)]
    desc: Option<String>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    versions: FormulaVersions,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    disabled: bool,
}

#[derive(Debug, Default, Deserialize)]
struct FormulaVersions {
    #[serde(default)]
    stable: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhSearchResponse {
    #[serde(default)]
    items: Vec<GhRepo>,
}

#[derive(Debug, Deserialize)]
struct GhRepo {
    full_name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    stargazers_count: u64,
    #[serde(default)]
    language: Option<String>,
    html_url: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomSourceEntry {
    pub name: String,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub cask: Option<String>,
}

pub fn custom_sources_path() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support/com.appcycle.desktop/custom_sources.json"))
}

/// 内置默认自定义源条目（在用户尚未创建 custom_sources.json 时默认展示，同时作为模板内容）。
pub fn default_custom_source_entries() -> Vec<CustomSourceEntry> {
    vec![
        CustomSourceEntry {
            name: "AppCycle".into(),
            desc: crate::i18n::pick(
                "纯 Rust + GPUI 原生 macOS 软件生命周期管理工具",
                "Native macOS app lifecycle manager built with Rust + GPUI",
            )
            .into(),
            version: env!("CARGO_PKG_VERSION").into(),
            url: Some("https://github.com/Jiabinone/AppCycle".into()),
            cask: None,
        },
        CustomSourceEntry {
            name: "Ghostty".into(),
            desc: crate::i18n::pick(
                "示例：可通过 cask 字段直连 Homebrew 安装",
                "Example: installs directly via Homebrew using the cask field",
            )
            .into(),
            version: "latest".into(),
            url: Some("https://ghostty.org".into()),
            cask: Some("ghostty".into()),
        },
    ]
}

/// 若自定义源配置文件尚不存在，则写入带示例条目的模板文件，方便用户直接编辑导入。
pub fn ensure_custom_sources_template() -> Result<PathBuf, String> {
    let path = custom_sources_path().ok_or_else(|| crate::i18n_verify::disc_err("no_home"))?;
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| crate::i18n_verify::disc_io("mkdir", e))?;
        }
        let template = default_custom_source_entries();
        let json = serde_json::to_string_pretty(&template)
            .map_err(|e| crate::i18n_verify::disc_io("ser_tpl", e))?;
        std::fs::write(&path, json).map_err(|e| crate::i18n_verify::disc_io("write_tpl", e))?;
    }
    Ok(path)
}

fn filter_custom_entries(entries: Vec<CustomSourceEntry>, query: &str) -> Vec<DiscoverItem> {
    let q = query.trim().to_lowercase();
    entries
        .into_iter()
        .filter(|e| {
            q.is_empty()
                || e.name.to_lowercase().contains(&q)
                || e.desc.to_lowercase().contains(&q)
                || e.cask
                    .as_deref()
                    .is_some_and(|c| c.to_lowercase().contains(&q))
        })
        .map(|e| {
            let id = e.cask.clone().unwrap_or_else(|| e.name.clone());
            DiscoverItem {
                id,
                source: DiscoverSource::Custom,
                name: e.name,
                desc: e.desc,
                version: if e.version.is_empty() {
                    "custom".into()
                } else {
                    e.version
                },
                badge: e.cask.as_ref().map(|c| format!("cask: {}", c)),
                stars: None,
                homepage: e.url.clone(),
                download_url: e.url,
                installed: false,
            }
        })
        .collect()
}

pub fn parse_custom_sources_json(raw: &str, query: &str) -> Vec<DiscoverItem> {
    let Ok(entries) = serde_json::from_str::<Vec<CustomSourceEntry>>(raw) else {
        return Vec::new();
    };
    filter_custom_entries(entries, query)
}

pub fn load_custom_source_entries() -> Vec<CustomSourceEntry> {
    if let Some(path) = custom_sources_path()
        && let Ok(raw) = std::fs::read_to_string(&path)
        && let Ok(entries) = serde_json::from_str::<Vec<CustomSourceEntry>>(&raw)
    {
        return entries;
    }
    default_custom_source_entries()
}

pub fn save_custom_source_entries(entries: &[CustomSourceEntry]) -> Result<PathBuf, String> {
    let path = custom_sources_path().ok_or_else(|| crate::i18n_verify::disc_err("no_home"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| crate::i18n_verify::disc_io("mkdir", e))?;
    }
    let json =
        serde_json::to_string_pretty(entries).map_err(|e| crate::i18n_verify::disc_io("ser", e))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| crate::i18n_verify::disc_io("tmp", e))?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        crate::i18n_verify::disc_io("save", e)
    })?;
    Ok(path)
}

pub fn validate_custom_source_entry(
    entry: &CustomSourceEntry,
) -> Result<CustomSourceEntry, String> {
    let name = entry.name.trim().to_string();
    if name.is_empty() {
        return Err(crate::i18n_verify::disc_err("empty_name"));
    }
    let desc = entry.desc.trim().to_string();
    let version = entry.version.trim().to_string();
    let url = entry
        .url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(u) = &url
        && !crate::update_verify::is_https_url(u)
    {
        return Err(crate::i18n_verify::disc_err("https"));
    }
    let cask = entry
        .cask
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(c) = &cask
        && !is_valid_cask_token(c)
    {
        return Err(crate::i18n_err::tc_invalid(
            "非法的 Cask 名称",
            "Invalid Cask name",
            c,
        ));
    }
    if url.is_none() && cask.is_none() {
        return Err(crate::i18n_verify::disc_err("url_or_cask"));
    }
    Ok(CustomSourceEntry {
        name,
        desc,
        version,
        url,
        cask,
    })
}

pub fn upsert_custom_source_entry(
    index: Option<usize>,
    entry: CustomSourceEntry,
) -> Result<Vec<CustomSourceEntry>, String> {
    let clean = validate_custom_source_entry(&entry)?;
    let mut entries = load_custom_source_entries();
    if let Some(idx) = index {
        if idx < entries.len() {
            entries[idx] = clean;
        } else {
            entries.push(clean);
        }
    } else {
        entries.push(clean);
    }
    save_custom_source_entries(&entries)?;
    Ok(entries)
}

pub fn delete_custom_source_entry(index: usize) -> Result<Vec<CustomSourceEntry>, String> {
    let mut entries = load_custom_source_entries();
    if index >= entries.len() {
        return Err(crate::i18n_verify::disc_err("oob"));
    }
    entries.remove(index);
    save_custom_source_entries(&entries)?;
    Ok(entries)
}

/// 合并导入外部 JSON 文件：保留原有条目，同名条目以导入文件为准。
pub fn merge_custom_sources_json(
    existing: &[CustomSourceEntry],
    raw: &str,
) -> Result<(Vec<CustomSourceEntry>, usize), String> {
    let incoming: Vec<CustomSourceEntry> =
        serde_json::from_str(raw).map_err(|e| crate::i18n_verify::disc_io("json", e))?;
    let mut merged = existing.to_vec();
    let mut imported = 0usize;
    for item in incoming {
        let Ok(clean) = validate_custom_source_entry(&item) else {
            continue;
        };
        if let Some(pos) = merged
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(&clean.name))
        {
            merged[pos] = clean;
        } else {
            merged.push(clean);
        }
        imported += 1;
    }
    Ok((merged, imported))
}

pub fn import_custom_sources_from_file(
    path: &Path,
) -> Result<(Vec<CustomSourceEntry>, usize), String> {
    let raw =
        std::fs::read_to_string(path).map_err(|e| crate::i18n_verify::disc_io("read_imp", e))?;
    let existing = load_custom_source_entries();
    let (merged, count) = merge_custom_sources_json(&existing, &raw)?;
    if count == 0 {
        return Err(crate::i18n_verify::disc_err("empty_import"));
    }
    save_custom_source_entries(&merged)?;
    Ok((merged, count))
}

pub fn export_custom_sources_to_file(path: &Path) -> Result<usize, String> {
    let entries = load_custom_source_entries();
    let json = serde_json::to_string_pretty(&entries)
        .map_err(|e| crate::i18n_verify::disc_io("ser_exp", e))?;
    std::fs::write(path, json).map_err(|e| crate::i18n_verify::disc_io("write_exp", e))?;
    Ok(entries.len())
}

pub fn pick_import_json_path() -> Option<PathBuf> {
    let script = crate::i18n::pick(
        r#"POSIX path of (choose file of type {"json", "public.json"} with prompt "选择要导入的自定义源 JSON 文件")"#,
        r#"POSIX path of (choose file of type {"json", "public.json"} with prompt "Choose custom sources JSON file to import")"#,
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!p.is_empty()).then(|| PathBuf::from(p))
}

pub fn pick_export_json_path(default_name: &str) -> Option<PathBuf> {
    let escaped = escape_applescript_string(default_name);
    let prompt = crate::i18n::pick("导出自定义源 JSON", "Export custom sources JSON");
    let script = format!(
        r#"POSIX path of (choose file name default name "{}" with prompt "{}")"#,
        escaped, prompt
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!p.is_empty()).then(|| PathBuf::from(p))
}

pub fn load_custom_sources(query: &str) -> Vec<DiscoverItem> {
    filter_custom_entries(load_custom_source_entries(), query)
}

fn load_or_fetch_formulae_json() -> Option<String> {
    load_or_fetch_cached_json_array(FORMULA_API_URL, "brew_formulae.json")
}

pub fn parse_and_search_formulae(raw: &str, query: &str, limit: usize) -> Vec<DiscoverItem> {
    const FEATURED: &[&str] = &[
        "ripgrep", "fd", "bat", "fzf", "jq", "yazi", "lazygit", "zoxide", "gh", "htop", "btop",
        "tmux", "neovim", "eza", "uv", "starship",
    ];
    let Ok(records) = serde_json::from_str::<Vec<FormulaRecord>>(raw) else {
        return Vec::new();
    };
    let q = query.trim().to_lowercase();
    let mut scored = Vec::new();
    for rec in records {
        if rec.disabled {
            continue;
        }
        let name_l = rec.name.to_lowercase();
        let desc = rec.desc.unwrap_or_default();
        let desc_l = desc.to_lowercase();
        let score: u8 = if q.is_empty() {
            if let Some(pos) = FEATURED.iter().position(|&f| f == name_l) {
                (100 - pos as u8).max(1)
            } else {
                continue;
            }
        } else if name_l == q {
            100
        } else if name_l.starts_with(&q) {
            80
        } else if name_l.contains(&q) {
            50
        } else if desc_l.contains(&q) {
            20
        } else {
            continue;
        };
        let ver = rec.versions.stable.unwrap_or_else(|| "latest".into());
        scored.push((
            score,
            DiscoverItem {
                id: rec.name.clone(),
                source: DiscoverSource::Formula,
                name: rec.name,
                desc,
                version: ver,
                badge: if rec.deprecated {
                    Some(crate::i18n::pick("已弃用", "Deprecated").into())
                } else {
                    Some("brew CLI".into())
                },
                stars: None,
                homepage: rec.homepage,
                download_url: None,
                installed: false,
            },
        ));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
    scored.into_iter().take(limit).map(|(_, i)| i).collect()
}

pub fn search_formulae(query: &str, limit: usize) -> Vec<DiscoverItem> {
    let Some(raw) = load_or_fetch_formulae_json() else {
        return Vec::new();
    };
    parse_and_search_formulae(&raw, query, limit)
}

pub fn parse_github_search_json(raw: &str) -> Vec<DiscoverItem> {
    let Ok(parsed) = serde_json::from_str::<GhSearchResponse>(raw) else {
        return Vec::new();
    };
    parsed
        .items
        .into_iter()
        .map(|repo| DiscoverItem {
            id: repo.full_name.clone(),
            source: DiscoverSource::GitHub,
            name: repo.full_name,
            desc: repo.description.unwrap_or_default(),
            version: "Release".into(),
            badge: repo.language,
            stars: Some(repo.stargazers_count),
            homepage: Some(repo.html_url),
            download_url: None,
            installed: false,
        })
        .collect()
}

pub fn search_github_repos(query: &str, limit: usize) -> Vec<DiscoverItem> {
    if crate::settings::offline_checks() {
        return Vec::new();
    }
    let q_raw = if query.trim().is_empty() {
        "macos app".to_string()
    } else {
        format!("{} macos", query.trim())
    };
    let encoded: String = q_raw
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect();
    let url = format!(
        "https://api.github.com/search/repositories?q={}&sort=stars&per_page={}",
        encoded,
        limit.clamp(1, 20)
    );
    let Ok(out) = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            "8388608",
            "--max-time",
            "8",
            "-H",
            "User-Agent: AppCycle",
            "-H",
            "Accept: application/vnd.github+json",
            &url,
        ])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_github_search_json(&String::from_utf8_lossy(&out.stdout))
}

/// 从 GitHub Release 资产列表挑选最适合本机 macOS 的安装包（优先 arm64 `.dmg` / `.zip`）。
pub fn pick_best_macos_asset(assets_json: &str) -> Option<(String, String)> {
    let rel: GhRelease = serde_json::from_str(assets_json).ok()?;
    let mut best: Option<(u8, String)> = None;
    for asset in rel.assets {
        let lower = asset.name.to_lowercase();
        let is_dmg = lower.ends_with(".dmg");
        let is_zip = lower.ends_with(".zip");
        let is_pkg = lower.ends_with(".pkg");
        if !is_dmg && !is_zip && !is_pkg {
            continue;
        }
        let mut score: u8 = if is_dmg {
            30
        } else if is_pkg {
            25
        } else {
            15
        };
        if lower.contains("arm64") || lower.contains("aarch64") || lower.contains("apple-silicon") {
            score += 40;
        } else if lower.contains("universal") {
            score += 30;
        } else if lower.contains("x86_64") || lower.contains("intel") || lower.contains("amd64") {
            score += 5;
        } else if lower.contains("mac") || lower.contains("darwin") || lower.contains("osx") {
            score += 20;
        }
        if lower.contains("win") || lower.contains("linux") || lower.contains("ubuntu") {
            continue;
        }
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, asset.browser_download_url));
        }
    }
    best.map(|(_, url)| (rel.tag_name, url))
}

/// 校验 GitHub 仓库全名 `owner/repo` 格式，防止 URL 路径穿越或查询参数注入。
pub fn is_valid_github_repo(full_name: &str) -> bool {
    let Some((owner, repo)) = full_name.split_once('/') else {
        return false;
    };
    if repo.contains('/') {
        return false;
    }
    let valid_part = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !s.starts_with('.')
            && !s.starts_with('-')
            && !s.contains("..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    valid_part(owner) && valid_part(repo)
}

fn resolve_github_latest_asset(full_name: &str) -> Result<(String, String), String> {
    if !is_valid_github_repo(full_name) {
        return Err(crate::i18n_err::err_cn_colon(
            "非法的 GitHub 仓库名称",
            "Invalid GitHub repository name",
            full_name,
        ));
    }
    let url = format!("https://api.github.com/repos/{}/releases/latest", full_name);
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            "8388608",
            "--max-time",
            "8",
            "-H",
            "User-Agent: AppCycle",
            &url,
        ])
        .output()
        .map_err(|e| crate::i18n_verify::disc_io("gh", e))?;
    if !out.status.success() {
        return Err(crate::i18n_verify::disc_err("no_gh_rel"));
    }
    pick_best_macos_asset(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| crate::i18n_verify::disc_err("no_mac_asset"))
}

/// 扫描本机 Homebrew Cellar 目录，毫秒级识别已安装的 CLI Formula（零子进程开销）。
pub fn installed_formula_names() -> HashSet<String> {
    let mut set = HashSet::new();
    for dir in ["/opt/homebrew/Cellar", "/usr/local/Cellar"] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for entry in rd.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    set.insert(name.to_lowercase());
                }
            }
        }
    }
    set
}

/// 统计当前结果列表中各来源条目数量：`(cask, formula, github, custom)`。
pub fn count_by_source(items: &[DiscoverItem]) -> (usize, usize, usize, usize) {
    let (mut cask, mut formula, mut github, mut custom) = (0, 0, 0, 0);
    for item in items {
        match item.source {
            DiscoverSource::Cask => cask += 1,
            DiscoverSource::Formula => formula += 1,
            DiscoverSource::GitHub => github += 1,
            DiscoverSource::Custom => custom += 1,
            DiscoverSource::All => {}
        }
    }
    (cask, formula, github, custom)
}

/// 统一多源搜索入口。
pub fn search_discover_items(
    source: DiscoverSource,
    query: &str,
    installed_bids: &HashSet<String>,
    installed_names: &HashSet<String>,
) -> Vec<DiscoverItem> {
    let mut out = Vec::new();
    if matches!(source, DiscoverSource::All | DiscoverSource::Cask) {
        let limit = if source == DiscoverSource::All {
            14
        } else {
            30
        };
        for c in search_casks(query, installed_bids, installed_names, limit) {
            let installed = c.installed || installed_names.contains(&c.token.to_lowercase());
            out.push(DiscoverItem {
                id: c.token,
                source: DiscoverSource::Cask,
                name: c.name,
                desc: c.desc,
                version: c.version,
                badge: if c.deprecated {
                    Some(crate::i18n::pick("已弃用", "Deprecated").into())
                } else {
                    Some("Cask".into())
                },
                stars: None,
                homepage: c.homepage,
                download_url: c.url,
                installed,
            });
        }
    }
    if matches!(source, DiscoverSource::All | DiscoverSource::Formula) {
        let limit = if source == DiscoverSource::All { 8 } else { 30 };
        let installed_cli = installed_formula_names();
        for mut item in search_formulae(query, limit) {
            item.installed = installed_cli.contains(&item.id.to_lowercase());
            out.push(item);
        }
    }
    if matches!(source, DiscoverSource::GitHub)
        || (source == DiscoverSource::All && !query.trim().is_empty())
    {
        let limit = if source == DiscoverSource::All { 8 } else { 18 };
        out.extend(search_github_repos(query, limit));
    }
    if matches!(source, DiscoverSource::All | DiscoverSource::Custom) {
        for mut item in load_custom_sources(query) {
            item.installed = installed_names.contains(&item.name.to_lowercase())
                || installed_names.contains(&item.id.to_lowercase());
            out.push(item);
        }
    }
    out
}

fn validate_formula_install_id(id: &str) -> Result<(), String> {
    queue::is_valid_formula_token(id)
        .then_some(())
        .ok_or_else(|| err_cn_colon("非法的 Formula 名称", "Invalid Formula name", id))
}

/// 统一多源安装/获取入口。
pub fn install_discover_item(item: &DiscoverItem) -> Result<String, String> {
    match item.source {
        DiscoverSource::Cask => {
            crate::brew_api::install_cask_app(&item.id, item.download_url.as_deref())
        }
        DiscoverSource::Formula => {
            validate_formula_install_id(&item.id)?;
            let brew = find_brew().ok_or_else(|| crate::i18n_verify::disc_err("no_brew"))?;
            let out = Command::new(brew)
                .args(["install", "--", &item.id])
                .env("HOMEBREW_NO_AUTO_UPDATE", "1")
                .output()
                .map_err(|e| crate::i18n_verify::disc_io("brew", e))?;
            if out.status.success() {
                Ok(crate::i18n_ops::discover_installed_cli(&item.id))
            } else {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                Err(if stderr.is_empty() {
                    crate::i18n_err::discover_brew_install_failed(&item.id)
                } else {
                    stderr
                })
            }
        }
        DiscoverSource::GitHub => match resolve_github_latest_asset(&item.id) {
            Ok((tag, dl_url)) => {
                crate::update_verify::open_https_url(&dl_url)?;
                Ok(crate::i18n_ops::discover_opened_gh_asset(&item.id, &tag))
            }
            Err(_) => {
                if let Some(hp) = &item.homepage {
                    let releases = format!("{}/releases", hp.trim_end_matches('/'));
                    crate::update_verify::open_https_url(&releases)?;
                    Ok(crate::i18n_ops::discover_opened_gh_releases(&item.id))
                } else {
                    Err(crate::i18n_verify::disc_err("no_dl"))
                }
            }
        },
        DiscoverSource::Custom => {
            if let Some(cask) = item.badge.as_deref().and_then(|b| b.strip_prefix("cask: ")) {
                return crate::brew_api::install_cask_app(cask, item.download_url.as_deref());
            }
            if let Some(url) = item.download_url.as_deref() {
                crate::update_verify::open_https_url(url)?;
                return Ok(crate::i18n_ops::discover_opened_in_browser(&item.name));
            }
            Err(crate::i18n_verify::disc_err("custom_empty"))
        }
        DiscoverSource::All => Err(crate::i18n_verify::disc_err("all")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_install_id_validation_and_guard() {
        assert!(validate_formula_install_id("gtk+3").is_ok());
        assert!(validate_formula_install_id("python@3.13").is_ok());
        assert!(validate_formula_install_id("oven-sh/bun/bun").is_ok());
        assert!(validate_formula_install_id("MyOrg/tap/Tool_2").is_ok());
        let mut item = DiscoverItem {
            source: DiscoverSource::Formula,
            ..Default::default()
        };
        for bad in ["-flag", "foo;bar", "a/../b", ""] {
            assert!(validate_formula_install_id(bad).is_err());
            item.id = bad.into();
            let err = install_discover_item(&item).unwrap_err();
            assert!(err.contains("Formula"));
        }
    }
}
