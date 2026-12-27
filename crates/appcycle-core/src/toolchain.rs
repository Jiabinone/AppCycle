use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::console_log::{append_console_block, append_console_log};
use crate::fs_utils::home_dir;
use crate::models::{UpdateItem, UpdateSource, icon_color_for_name, icon_fallback_text};
use crate::sparkle::is_newer_version;
use crate::toolchain_probe::{
    RegistryKind, collect_all_installed_tools, enriched_dev_path, find_tool, run_tool_with_timeout,
};

/// 校验 npm/pnpm/bun 包名：仅允许合法 registry 包名（`name` 或 `@scope/name`），禁止 URL/file/git/多 `@`。
pub fn is_valid_npm_pkg(pkg: &str) -> bool {
    if pkg.is_empty() || pkg.len() > 140 || pkg.starts_with('-') || pkg.contains("..") {
        return false;
    }
    let is_seg = |s: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if let Some(rest) = pkg.strip_prefix('@') {
        let Some((scope, name)) = rest.split_once('/') else {
            return false;
        };
        !name.contains('/') && !name.contains('@') && is_seg(scope) && is_seg(name)
    } else {
        !pkg.contains('/') && !pkg.contains('@') && !pkg.contains(':') && is_seg(pkg)
    }
}

/// 校验 rustup toolchain 名称（如 `stable-aarch64-apple-darwin`）。
pub fn is_valid_rustup_channel(ch: &str) -> bool {
    !ch.is_empty()
        && ch.len() <= 100
        && !ch.starts_with('-')
        && !ch.contains("..")
        && ch
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// 校验 Cargo crate 名称（如 `ripgrep`、`cargo-ndk`）。
pub fn is_valid_cargo_crate(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 100
        && !pkg.starts_with('-')
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// 校验 PyPI 包名（PEP 508 规范字母数字与 `-`/`_`/`.`）。
pub fn is_valid_pypi_pkg(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 100
        && !pkg.starts_with(['-', '.'])
        && !pkg.contains("..")
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// 校验 Go install 包导入路径（必须包含域名点号与 `/`、不含 `..`、`@` 或前导 `-`）。
pub fn is_valid_go_pkg_path(p: &str) -> bool {
    if p.is_empty()
        || p.len() > 200
        || p.starts_with(['-', '/', '.'])
        || p.ends_with('/')
        || p.contains("..")
        || p.contains("//")
        || p.contains('@')
    {
        return false;
    }
    let Some((domain, _)) = p.split_once('/') else {
        return false;
    };
    domain.contains('.')
        && p.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_' | b'~'))
}

/// 按 Go Module Proxy 规范转义大写字母（`C` -> `!<lower>`），同时校验模块路径合法性。
pub fn escape_go_module_path(m: &str) -> Option<String> {
    if !is_valid_go_pkg_path(m) {
        return None;
    }
    let mut out = String::with_capacity(m.len() + 8);
    for ch in m.chars() {
        if ch.is_ascii_uppercase() {
            out.push('!');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

/// 校验 GitHub `owner/repo` 或 `gh-<ext>` 名称。
pub fn is_valid_gh_repo(repo: &str) -> bool {
    let Some((owner, name)) = repo.split_once('/') else {
        return false;
    };
    let ok_seg = |s: &str| {
        !s.is_empty()
            && s.len() <= 80
            && !s.starts_with(['-', '.'])
            && !s.contains("..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    !name.contains('/') && ok_seg(owner) && ok_seg(name)
}

fn is_valid_nvm_node_ver(ver: &str) -> bool {
    ver.starts_with('v')
        && ver.len() >= 2
        && ver.len() <= 32
        && ver[1..].bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && !ver.contains("..")
}

pub fn is_valid_toolchain_pkg(pkg: &str) -> bool {
    is_valid_npm_pkg(pkg)
        || is_valid_rustup_channel(pkg)
        || is_valid_cargo_crate(pkg)
        || is_valid_pypi_pkg(pkg)
        || is_valid_go_pkg_path(pkg)
}

/// 解析 `rustup check` 输出，检测可更新的 Rust toolchain。
pub fn parse_rustup_check(raw: &str) -> Vec<(String, String, String)> {
    let mut updates = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        let Some((channel, rest)) = t.split_once(" - ") else {
            continue;
        };
        if !rest.contains("Update available") {
            continue;
        }
        if let Some((_, ver_part)) = rest.split_once(':')
            && let Some((from, to)) = ver_part.split_once("->")
        {
            let from_v = from.split_whitespace().next().unwrap_or("").trim();
            let to_v = to.split_whitespace().next().unwrap_or("").trim();
            if !from_v.is_empty() && !to_v.is_empty() && from_v != to_v {
                updates.push((
                    channel.trim().to_string(),
                    from_v.to_string(),
                    to_v.to_string(),
                ));
            }
        }
    }
    updates
}

/// 解析 `npm outdated -g --json` 或 `pnpm outdated -g --format json` 输出（保留向后兼容）。
pub fn parse_npm_outdated_json(raw: &str) -> Vec<(String, String, String)> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (pkg, info) in obj {
        if !is_valid_npm_pkg(pkg) {
            continue;
        }
        let current = info
            .get("current")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| crate::i18n::pick("已安装", "Installed"));
        let latest = info
            .get("latest")
            .and_then(|v| v.as_str())
            .or_else(|| info.get("wanted").and_then(|v| v.as_str()))
            .unwrap_or("");
        if !latest.is_empty() && latest != current {
            out.push((pkg.clone(), current.to_string(), latest.to_string()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// 解析 `cargo install-update -l` 表格输出（保留向后兼容）。
pub fn parse_cargo_install_update(raw: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 && cols[3].eq_ignore_ascii_case("yes") {
            let pkg = cols[0];
            let from = cols[1].trim_start_matches('v');
            let to = cols[2].trim_start_matches('v');
            if is_valid_cargo_crate(pkg) && !to.is_empty() && from != to {
                out.push((pkg.to_string(), from.to_string(), to.to_string()));
            }
        }
    }
    out
}

fn is_prerelease_version(ver: &str) -> bool {
    let lower = ver.to_ascii_lowercase();
    lower.contains("-alpha")
        || lower.contains("-beta")
        || lower.contains("-rc")
        || lower.contains("-canary")
        || lower.contains("-dev")
        || lower.contains("-nightly")
}

fn fetch_registry_latest(kind: &RegistryKind, key: &str) -> Option<String> {
    let url = match kind {
        RegistryKind::Npm => {
            if !is_valid_npm_pkg(key) {
                return None;
            }
            format!("https://registry.npmjs.org/{}/latest", key)
        }
        RegistryKind::CratesIo => {
            if !is_valid_cargo_crate(key) {
                return None;
            }
            format!("https://crates.io/api/v1/crates/{}", key)
        }
        RegistryKind::PyPi => {
            if !is_valid_pypi_pkg(key) {
                return None;
            }
            format!("https://pypi.org/pypi/{}/json", key)
        }
        RegistryKind::GoProxy => {
            let escaped = escape_go_module_path(key)?;
            format!("https://proxy.golang.org/{}/@latest", escaped)
        }
        RegistryKind::GitHubRelease => {
            if !is_valid_gh_repo(key) {
                return None;
            }
            format!("https://api.github.com/repos/{}/releases/latest", key)
        }
    };

    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--compressed",
            "--max-filesize",
            "4194304",
            "--max-time",
            "3.5",
            "--retry",
            "0",
            "-A",
            "AppCycle-Updater/0.1",
            "--",
            &url,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let raw_ver = match kind {
        RegistryKind::Npm => val.get("version")?.as_str()?,
        RegistryKind::CratesIo => {
            let cr = val.get("crate")?;
            cr.get("max_stable_version")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| cr.get("max_version").and_then(|v| v.as_str()))?
        }
        RegistryKind::PyPi => val.get("info")?.get("version")?.as_str()?,
        RegistryKind::GoProxy => val.get("Version")?.as_str()?,
        RegistryKind::GitHubRelease => {
            if val
                .get("prerelease")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                return None;
            }
            val.get("tag_name")?.as_str()?
        }
    };
    let clean = raw_ver
        .trim()
        .trim_start_matches('v')
        .split('+')
        .next()
        .unwrap_or("")
        .trim();
    (!clean.is_empty()).then(|| clean.to_string())
}

/// 并发检测本机 9 大开发工具链生态（Rustup / Cargo / Node & npm / NVM / pnpm / Bun / uv / pipx / Go / gh）。
pub fn check_toolchain_updates(start_id: usize) -> Vec<UpdateItem> {
    if crate::settings::offline_checks() {
        return Vec::new();
    }

    let installed = collect_all_installed_tools();
    let mut unique_queries: Vec<(RegistryKind, String)> = Vec::new();
    let mut seen_q: HashSet<(u8, String)> = HashSet::new();
    let kind_tag = |k: &RegistryKind| -> u8 {
        match k {
            RegistryKind::Npm => 1,
            RegistryKind::CratesIo => 2,
            RegistryKind::PyPi => 3,
            RegistryKind::GoProxy => 4,
            RegistryKind::GitHubRelease => 5,
        }
    };
    for tool in &installed {
        let sig = (kind_tag(&tool.registry), tool.lookup_key.clone());
        if seen_q.insert(sig) {
            unique_queries.push((tool.registry.clone(), tool.lookup_key.clone()));
        }
    }

    let total_q = unique_queries.len();
    let next_idx = AtomicUsize::new(0);
    let resolved: Mutex<HashMap<(u8, String), String>> = Mutex::new(HashMap::new());
    let workers = total_q.min(8);

    let rustup_items = std::thread::scope(|s| {
        // 独立线程带 4s 硬超时运行 `rustup check`，绝不因网络不通拖慢扫描
        let h_rustup = s.spawn(|| {
            let Some(bin) = find_tool("rustup") else {
                return Vec::new();
            };
            let Some((_, stdout)) = run_tool_with_timeout(&bin, &["check"], Duration::from_secs(4))
            else {
                return Vec::new();
            };
            parse_rustup_check(&stdout)
        });

        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    let Some((kind, key)) = unique_queries.get(i) else {
                        break;
                    };
                    if crate::settings::offline_checks() {
                        break;
                    }
                    if let Some(ver) = fetch_registry_latest(kind, key)
                        && let Ok(mut g) = resolved.lock()
                    {
                        g.insert((kind_tag(kind), key.clone()), ver);
                    }
                }
            });
        }

        h_rustup.join().unwrap_or_default()
    });

    let latest_map = resolved.into_inner().unwrap_or_default();
    let mut items = Vec::new();
    let mut next_id = start_id;

    for (ch, from, to) in rustup_items {
        items.push(UpdateItem {
            id: next_id,
            app_id: None,
            name: format!("{} (Rustup)", ch),
            package_name: Some(format!("rustup:{}", ch)),
            icon_text: icon_fallback_text("rustup"),
            icon_color: icon_color_for_name("rustup"),
            from_version: from,
            to_version: to,
            source: UpdateSource::Toolchain,
            is_cask: false,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            notes: crate::i18n::pick(
                "来源：Rustup 官方工具链通道",
                "Source: Official Rustup toolchain channel",
            )
            .into(),
        });
        next_id += 1;
    }

    for tool in installed {
        let Some(latest) = latest_map.get(&(kind_tag(&tool.registry), tool.lookup_key.clone()))
        else {
            continue;
        };
        // 若本地装的是稳定版，不推送 alpha/beta/rc 预发布版
        if !is_prerelease_version(&tool.current_version) && is_prerelease_version(latest) {
            continue;
        }
        if !is_newer_version(latest, &tool.current_version) {
            continue;
        }
        let note = match tool.registry {
            RegistryKind::Npm => crate::i18n_ops::toolchain_npm_notes(&tool.ecosystem_label),
            RegistryKind::CratesIo => crate::i18n::pick(
                "来源：Cargo 全局工具 (crates.io)",
                "Source: Cargo global tool (crates.io)",
            )
            .into(),
            RegistryKind::PyPi => crate::i18n_ops::toolchain_pypi_notes(&tool.ecosystem_label),
            RegistryKind::GoProxy => crate::i18n_ops::toolchain_go_notes(&tool.lookup_key),
            RegistryKind::GitHubRelease => crate::i18n_ops::toolchain_gh_notes(&tool.lookup_key),
        };
        items.push(UpdateItem {
            id: next_id,
            app_id: None,
            name: format!("{} ({})", tool.display_name, tool.ecosystem_label),
            package_name: Some(tool.upgrade_spec),
            icon_text: icon_fallback_text(&tool.ecosystem_label),
            icon_color: icon_color_for_name(&tool.ecosystem_label),
            from_version: tool.current_version,
            to_version: latest.clone(),
            source: UpdateSource::Toolchain,
            is_cask: false,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            notes: note,
        });
        next_id += 1;
    }

    items
}

/// 升级单个开发工具链更新项（自动补齐 GUI 缺失的 `PATH`，所有输出写入 Console 抽屉）。
pub fn upgrade_toolchain_item(package_spec: &str) -> Result<String, String> {
    let Some((manager, rest)) = package_spec.split_once(':') else {
        return Err(crate::i18n_verify::tc_err("spec", package_spec));
    };

    let (bin, args, extra_path_dir, label): (PathBuf, Vec<String>, Option<PathBuf>, String) =
        match manager {
            "rustup" => {
                if !is_valid_rustup_channel(rest) {
                    return Err(crate::i18n_verify::tc_err("rustup", rest));
                }
                (
                    find_tool("rustup")
                        .ok_or_else(|| crate::i18n_err::toolchain_not_found("rustup"))?,
                    vec!["update".into(), "--".into(), rest.into()],
                    None,
                    format!("{} (Rustup)", rest),
                )
            }
            "npm" => {
                if !is_valid_npm_pkg(rest) {
                    return Err(crate::i18n_verify::tc_err("npm", rest));
                }
                let npm =
                    find_tool("npm").ok_or_else(|| crate::i18n_err::toolchain_not_found("npm"))?;
                let pdir = npm.parent().map(Path::to_path_buf);
                (
                    npm,
                    vec![
                        "install".into(),
                        "-g".into(),
                        "--".into(),
                        format!("{}@latest", rest),
                    ],
                    pdir,
                    format!("{} (npm)", rest),
                )
            }
            "nvm" => {
                let Some((node_ver, pkg)) = rest.split_once(':') else {
                    return Err(crate::i18n_verify::tc_err("nvm_spec", rest));
                };
                if !is_valid_nvm_node_ver(node_ver) || !is_valid_npm_pkg(pkg) {
                    return Err(crate::i18n_verify::tc_err("nvm", rest));
                }
                let home = home_dir().ok_or_else(|| {
                    crate::i18n_err::v_msg(
                        "无法解析用户主目录",
                        "Unable to resolve user home directory",
                    )
                })?;
                let nvm_bin = home.join(".nvm/versions/node").join(node_ver).join("bin");
                let npm = nvm_bin.join("npm");
                if !npm.is_file() {
                    return Err(crate::i18n_err::toolchain_nvm_npm_missing(node_ver));
                }
                (
                    npm,
                    vec![
                        "install".into(),
                        "-g".into(),
                        "--".into(),
                        format!("{}@latest", pkg),
                    ],
                    Some(nvm_bin),
                    format!("{} (NVM {})", pkg, node_ver),
                )
            }
            "pnpm" => {
                if !is_valid_npm_pkg(rest) {
                    return Err(crate::i18n_verify::tc_err("pnpm", rest));
                }
                (
                    find_tool("pnpm")
                        .ok_or_else(|| crate::i18n_err::toolchain_not_found("pnpm"))?,
                    vec![
                        "add".into(),
                        "-g".into(),
                        "--".into(),
                        format!("{}@latest", rest),
                    ],
                    None,
                    format!("{} (pnpm)", rest),
                )
            }
            "bun" => {
                if !is_valid_npm_pkg(rest) {
                    return Err(crate::i18n_verify::tc_err("bun", rest));
                }
                (
                    find_tool("bun").ok_or_else(|| crate::i18n_err::toolchain_not_found("bun"))?,
                    vec![
                        "add".into(),
                        "-g".into(),
                        "--".into(),
                        format!("{}@latest", rest),
                    ],
                    None,
                    format!("{} (Bun)", rest),
                )
            }
            "cargo" => {
                if !is_valid_cargo_crate(rest) {
                    return Err(crate::i18n_verify::tc_err("cargo", rest));
                }
                if let Some(binstall) = find_tool("cargo-install-update") {
                    (
                        binstall,
                        vec!["install-update".into(), "--".into(), rest.into()],
                        None,
                        format!("{} (Cargo)", rest),
                    )
                } else {
                    (
                        find_tool("cargo")
                            .ok_or_else(|| crate::i18n_err::toolchain_not_found("cargo"))?,
                        vec![
                            "install".into(),
                            "--locked".into(),
                            "--".into(),
                            rest.into(),
                        ],
                        None,
                        format!("{} (Cargo)", rest),
                    )
                }
            }
            "uv" => {
                if !is_valid_pypi_pkg(rest) {
                    return Err(crate::i18n_verify::tc_err("pypi", rest));
                }
                (
                    find_tool("uv").ok_or_else(|| crate::i18n_err::toolchain_not_found("uv"))?,
                    vec!["tool".into(), "upgrade".into(), "--".into(), rest.into()],
                    None,
                    format!("{} (uv)", rest),
                )
            }
            "pipx" => {
                if !is_valid_pypi_pkg(rest) {
                    return Err(crate::i18n_verify::tc_err("pypi", rest));
                }
                (
                    find_tool("pipx")
                        .ok_or_else(|| crate::i18n_err::toolchain_not_found("pipx"))?,
                    vec!["upgrade".into(), "--".into(), rest.into()],
                    None,
                    format!("{} (pipx)", rest),
                )
            }
            "go" => {
                if !is_valid_go_pkg_path(rest) {
                    return Err(crate::i18n_verify::tc_err("go", rest));
                }
                (
                    find_tool("go").ok_or_else(|| crate::i18n_err::toolchain_not_found("go"))?,
                    vec!["install".into(), "--".into(), format!("{}@latest", rest)],
                    None,
                    format!("{} (Go)", rest),
                )
            }
            "gh" => {
                let ok_ext = !rest.is_empty()
                    && rest.len() <= 80
                    && !rest.starts_with(['-', '.'])
                    && !rest.contains("..")
                    && rest
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
                if !ok_ext {
                    return Err(crate::i18n_verify::tc_err("gh", rest));
                }
                (
                    find_tool("gh").ok_or_else(|| crate::i18n_err::toolchain_not_found("gh"))?,
                    vec![
                        "extension".into(),
                        "upgrade".into(),
                        "--".into(),
                        rest.into(),
                    ],
                    None,
                    format!("{} (gh)", rest),
                )
            }
            _ => {
                return Err(crate::i18n_verify::tc_err("unsupported", manager));
            }
        };

    let tag = crate::i18n::pick("工具链", "Toolchain");
    append_console_log(
        tag,
        &format!("$ {} {}", bin.display(), args.join(" ")),
        false,
    );
    let out = Command::new(&bin)
        .args(&args)
        .env("PATH", enriched_dev_path(extra_path_dir.as_deref()))
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| crate::i18n_err::toolchain_exec_upgrade_failed(manager, e))?;
    append_console_block(tag, &String::from_utf8_lossy(&out.stdout), false);
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !stderr.trim().is_empty() {
        append_console_block(tag, &stderr, !out.status.success());
    }
    if out.status.success() {
        Ok(crate::i18n_ops::toolchain_upgraded(&label))
    } else {
        let msg = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_else(|| crate::i18n::pick("升级失败", "Upgrade failed"))
            .trim()
            .to_string();
        Err(crate::i18n_err::toolchain_upgrade_failed(&label, &msg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolchain_probe::parse_go_version_m_output;

    #[test]
    fn validates_and_escapes_go_pypi_gh_and_parses_go_version_m() {
        assert_eq!(
            escape_go_module_path("github.com/BurntSushi/toml").as_deref(),
            Some("github.com/!burnt!sushi/toml")
        );
        assert!(escape_go_module_path("-bad/pkg").is_none());
        assert!(escape_go_module_path("localpkg_without_domain/cmd").is_none());
        assert!(!is_valid_go_pkg_path("github.com/foo/../bar"));
        assert!(!is_valid_go_pkg_path("github.com/foo@evil"));
        assert!(is_valid_pypi_pkg("frida-tools"));
        assert!(!is_valid_pypi_pkg("--pre"));
        assert!(is_valid_gh_repo("github/gh-copilot"));
        assert!(!is_valid_gh_repo("../evil"));
        assert!(crate::toolchain_probe::is_uv_receipt_from_pypi(
            "[tool]\nrequirements = [{ name = \"gflow-cli\" }]\n"
        ));
        assert!(!crate::toolchain_probe::is_uv_receipt_from_pypi(
            "[tool]\nrequirements = [{ name = \"specify-cli\", git = \"https://github.com/github/spec-kit.git\" }]\n"
        ));
        assert!(!crate::toolchain_probe::is_uv_receipt_from_pypi(
            "[tool]\nrequirements = [{ name = \"local\", editable = \"/tmp/local\" }]\n"
        ));
        assert!(!crate::toolchain_probe::is_uv_receipt_from_pypi(
            "[tool]\nrequirements=[{name=\"x\",git=\"https://github.com/a/b\"}]\n"
        ));
        assert!(!crate::toolchain_probe::is_uv_receipt_from_pypi(
            "[tool]\nrequirements=[{name=\"x\",index=\"https://priv.corp/simple\"}]\n"
        ));
        assert!(!crate::toolchain_probe::is_uv_receipt_from_pypi(""));

        let npm_pol = crate::toolchain_probe::parse_npmrc_policy(
            "@corp:registry=https://npm.corp.internal/\n//npm.corp.internal/:_authToken=secret\n",
        );
        assert!(!npm_pol.allows_public_lookup("@corp/secret-cli", None));
        assert!(npm_pol.allows_public_lookup("@tavily/cli", None));
        assert!(
            !npm_pol
                .allows_public_lookup("foo", Some("https://npm.corp.internal/foo/-/foo-1.0.0.tgz"))
        );
        for spoof in [
            "https://registry.npmjs.org.evil.com/",
            "https://registry.npmjs.org:x@evil.com/",
            "https://registry.npmjs.org@evil.com/",
            "https://registry.npmmirror.com.evil.com/",
        ] {
            assert!(!crate::toolchain_probe::is_official_npmjs_url(spoof));
            assert!(!npm_pol.allows_public_lookup("foo", Some(spoof)));
        }
        assert!(crate::toolchain_probe::is_official_npmjs_url(
            "https://registry.npmjs.org:443/@vue/cli"
        ));
        assert!(crate::toolchain_probe::is_public_goproxy_allowed(
            "https://proxy.golang.org,direct"
        ));
        assert!(crate::toolchain_probe::is_public_goproxy_allowed(
            "https://goproxy.cn,direct"
        ));
        assert!(!crate::toolchain_probe::is_public_goproxy_allowed(
            "https://goproxy.internal.corp,https://proxy.golang.org,direct"
        ));
        assert!(!crate::toolchain_probe::is_public_goproxy_allowed(
            "https://goproxy.internal.corp|off"
        ));
        assert!(!crate::toolchain_probe::is_public_goproxy_allowed("direct"));
        assert!(!crate::toolchain_probe::is_public_goproxy_allowed(""));

        assert!(crate::toolchain_probe::is_go_module_private(
            "git.corp.internal/team/tool",
            "*.corp.internal,github.com/myorg/*"
        ));
        assert!(crate::toolchain_probe::is_go_module_private(
            "github.com/myorg/secret/cmd",
            "*.corp.internal,github.com/myorg/*"
        ));
        assert!(!crate::toolchain_probe::is_go_module_private(
            "golang.org/x/tools/gopls",
            "*.corp.internal,github.com/myorg/*"
        ));

        let sample_go = "\
/Users/dev/go/bin/gopls: go1.27.0
\tpath\tgolang.org/x/tools/gopls
\tmod\tgolang.org/x/tools/gopls\tv0.23.0\th1:abc=
/Users/dev/go/bin/localdev: go1.27.0
\tpath\tgithub.com/me/localdev
\tmod\tgithub.com/me/localdev\t(devel)\t
";
        let parsed = parse_go_version_m_output(sample_go);
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0],
            (
                "gopls".into(),
                "golang.org/x/tools/gopls".into(),
                "golang.org/x/tools/gopls".into(),
                "0.23.0".into()
            )
        );
    }
}
