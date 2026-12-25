use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::fs_utils::home_dir;
use crate::toolchain::{is_valid_cargo_crate, is_valid_npm_pkg};

pub(crate) use crate::toolchain_probe_ext::collect_all_installed_tools;
pub use crate::toolchain_probe_ext::{
    inspect_installed_toolchains, is_go_module_private, is_public_goproxy_allowed,
    is_uv_receipt_from_pypi, parse_go_version_m_output,
};

pub(crate) const MAX_META_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_RC_FILE_BYTES: u64 = 256 * 1024;

/// 本机已纳管开发工具链与全局 CLI 的离线盘点摘要（供 UI 展示已覆盖生态徽章与工具总数）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolchainInventory {
    pub ecosystems: Vec<(String, usize)>,
    pub total_packages: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RegistryKind {
    Npm,
    CratesIo,
    PyPi,
    GoProxy,
    GitHubRelease,
}

#[derive(Clone, Debug)]
pub(crate) struct InstalledToolPkg {
    pub ecosystem_label: String,
    pub upgrade_spec: String,
    pub display_name: String,
    pub current_version: String,
    pub registry: RegistryKind,
    pub lookup_key: String,
}

/// 解析数值版本段用于语义排序（保证 `v24.19.0 > v9.11.2`）。
fn parse_semver_key(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches('v')
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

pub(crate) fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
}

/// 构建注入了主流 macOS 开发者工具目录的 `PATH` 环境变量，消除 GUI 启动缺少 `node` / `cargo` / `go` `PATH` 导致的执行错误。
pub(crate) fn enriched_dev_path(extra_first: Option<&Path>) -> String {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(first) = extra_first {
        dirs.push(first.to_path_buf());
    }
    if let Some(home) = home_dir() {
        dirs.push(home.join(".cargo/bin"));
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".bun/bin"));
        dirs.push(home.join("go/bin"));
        dirs.push(home.join(".volta/bin"));
        dirs.push(home.join("Library/pnpm"));
        if let Some(nvm_bin) = latest_nvm_bin_dir(&home) {
            dirs.push(nvm_bin);
        }
    }
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    dirs.push(PathBuf::from("/usr/local/bin"));
    dirs.push(PathBuf::from("/usr/bin"));
    dirs.push(PathBuf::from("/bin"));
    dirs.push(PathBuf::from("/usr/sbin"));
    dirs.push(PathBuf::from("/sbin"));

    let mut parts: Vec<String> = dirs
        .into_iter()
        .filter_map(|p| p.to_str().map(str::to_string))
        .collect();
    if let Ok(existing) = std::env::var("PATH") {
        for seg in existing.split(':') {
            if !seg.is_empty() && !parts.iter().any(|p| p == seg) {
                parts.push(seg.to_string());
            }
        }
    }
    parts.join(":")
}

fn latest_nvm_bin_dir(home: &Path) -> Option<PathBuf> {
    let versions_dir = home.join(".nvm/versions/node");
    let entries = std::fs::read_dir(versions_dir).ok()?;
    let mut candidates: Vec<(Vec<u64>, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !is_real_dir(&p) {
                return None;
            }
            let name = e.file_name().to_str()?.to_string();
            let bin = p.join("bin");
            if bin.join("node").is_file() {
                Some((parse_semver_key(&name), bin))
            } else {
                None
            }
        })
        .collect();
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    candidates.pop().map(|(_, b)| b)
}

pub(crate) fn find_tool(name: &str) -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin").join(name),
        PathBuf::from("/usr/local/bin").join(name),
    ];
    if let Some(home) = home_dir() {
        candidates.push(home.join(".cargo/bin").join(name));
        candidates.push(home.join(".local/bin").join(name));
        candidates.push(home.join(".bun/bin").join(name));
        candidates.push(home.join("go/bin").join(name));
        candidates.push(home.join(".volta/bin").join(name));
        candidates.push(home.join("Library/pnpm").join(name));
        if let Some(nvm_bin) = latest_nvm_bin_dir(&home) {
            candidates.push(nvm_bin.join(name));
        }
    }
    candidates.push(PathBuf::from("/usr/bin").join(name));
    candidates.into_iter().find(|p| p.is_file())
}

/// 带硬超时与管道大小上限运行外部工具，超时立即 `kill` + `wait` 防止阻塞扫描。
pub(crate) fn run_tool_with_timeout(
    bin: &Path,
    args: &[&str],
    timeout: Duration,
) -> Option<(bool, String)> {
    let mut child = Command::new(bin)
        .args(args)
        .env("PATH", enriched_dev_path(bin.parent()))
        .env("NO_COLOR", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out_pipe = child.stdout.take();
    let h_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut r) = out_pipe {
            let _ = r.take(4 * 1024 * 1024).read_to_end(&mut buf);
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
    let bytes = h_out.join().unwrap_or_default();
    let st = status?;
    Some((st.success(), String::from_utf8_lossy(&bytes).into_owned()))
}

pub(crate) fn read_small_regular_text(path: &Path, limit: u64) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > limit {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

pub(crate) fn read_small_regular_json(path: &Path) -> Option<serde_json::Value> {
    let raw = read_small_regular_text(path, MAX_META_FILE_BYTES)?;
    serde_json::from_str(&raw).ok()
}

/// npm / pnpm / Bun 私有 Registry 保护策略（仅检查 registry 主机是否指向官方公网 npmjs.org，绝不记录任何 token）。
#[derive(Clone, Debug, Default)]
pub struct NpmRegistryPolicy {
    pub custom_default_registry: bool,
    pub private_scopes: HashSet<String>,
}

/// 从 `https://...` URL 中严格提取小写 host，显式拒绝 authority 中的 `@`（userinfo 伪造）、全串 `\`/空白/控制字符与非法端口。
pub(crate) fn extract_strict_https_host(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim().trim_matches(['"', '\'']).trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = if let Some((h, port)) = authority.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        h
    } else {
        authority
    };
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
        || !host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
    {
        return None;
    }
    Some(host.to_string())
}

pub fn is_official_npmjs_url(raw_val: &str) -> bool {
    let v = raw_val
        .trim()
        .trim_matches(['"', '\''])
        .trim()
        .to_ascii_lowercase();
    if v == "registry.npmjs.org" {
        return true;
    }
    matches!(
        extract_strict_https_host(&v).as_deref(),
        Some("registry.npmjs.org" | "registry.npmmirror.com")
    )
}

/// 解析 `.npmrc` 文本中的全局 `registry=` 与 `@scope:registry=`（忽略注释与凭证行，仅提取非公网源布尔标记与私有 `@scope` 集合）。
pub fn parse_npmrc_policy(raw: &str) -> NpmRegistryPolicy {
    let mut policy = NpmRegistryPolicy::default();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(['#', ';']) {
            continue;
        }
        let Some((k_raw, v_raw)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k_raw.trim().to_ascii_lowercase();
        if key == "registry" {
            if !is_official_npmjs_url(v_raw) {
                policy.custom_default_registry = true;
            }
        } else if let Some(scope) = key.strip_suffix(":registry")
            && scope.starts_with('@')
            && !is_official_npmjs_url(v_raw)
        {
            policy.private_scopes.insert(scope.trim().to_string());
        }
    }
    policy
}

impl NpmRegistryPolicy {
    pub fn allows_public_lookup(&self, pkg_name: &str, resolved_url: Option<&str>) -> bool {
        if let Some(res) = resolved_url {
            let trimmed = res.trim();
            if !trimmed.is_empty() && !is_official_npmjs_url(trimmed) {
                return false;
            }
        }
        if let Some((scope, _)) = pkg_name.split_once('/')
            && scope.starts_with('@')
        {
            if self.private_scopes.contains(&scope.to_ascii_lowercase()) {
                return false;
            }
            return !self.custom_default_registry;
        }
        !self.custom_default_registry
    }
}

fn load_user_npm_policy() -> NpmRegistryPolicy {
    let Some(home) = home_dir() else {
        return NpmRegistryPolicy::default();
    };
    let mut merged = NpmRegistryPolicy::default();
    if let Some(raw) = read_small_regular_text(&home.join(".npmrc"), MAX_RC_FILE_BYTES) {
        let p = parse_npmrc_policy(&raw);
        merged.custom_default_registry |= p.custom_default_registry;
        merged.private_scopes.extend(p.private_scopes);
    }
    // 兼容检查 `~/.bunfig.toml` 是否显式配置了非公网 registry
    if let Some(bunfig) = read_small_regular_text(&home.join(".bunfig.toml"), MAX_RC_FILE_BYTES) {
        for line in bunfig.lines() {
            let t = line.trim();
            if !t.starts_with('#')
                && let Some((k, v)) = t.split_once('=')
                && k.trim().eq_ignore_ascii_case("registry")
                && !is_official_npmjs_url(v)
            {
                merged.custom_default_registry = true;
            }
        }
    }
    merged
}

/// 扫描标准 `node_modules` 目录下的顶层（含 `@scope/*`）非软链公共包。
fn scan_node_modules_dir(
    nm_dir: &Path,
    eco_label: &str,
    spec_prefix: &str,
    policy: &NpmRegistryPolicy,
    out: &mut Vec<InstalledToolPkg>,
) {
    if !is_real_dir(nm_dir) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(nm_dir) else {
        return;
    };
    let mut push_pkg = |pkg_name: String, pkg_dir: PathBuf| {
        if matches!(pkg_name.as_str(), "npm" | "corepack") || !is_valid_npm_pkg(&pkg_name) {
            return;
        }
        // 跳过 `npm link` 本地开发软链包
        if !is_real_dir(&pkg_dir) {
            return;
        }
        let Some(pj) = read_small_regular_json(&pkg_dir.join("package.json")) else {
            return;
        };
        let resolved = pj.get("_resolved").and_then(|v| v.as_str());
        if !policy.allows_public_lookup(&pkg_name, resolved) {
            return;
        }
        let Some(ver) = pj.get("version").and_then(|v| v.as_str()).map(str::trim) else {
            return;
        };
        if ver.is_empty() {
            return;
        }
        out.push(InstalledToolPkg {
            ecosystem_label: eco_label.to_string(),
            upgrade_spec: format!("{}:{}", spec_prefix, pkg_name),
            display_name: pkg_name.clone(),
            current_version: ver.trim_start_matches('v').to_string(),
            registry: RegistryKind::Npm,
            lookup_key: pkg_name,
        });
    };

    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(name) = fname.to_str() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if name.starts_with('@') {
            if is_real_dir(&path)
                && let Ok(scoped) = std::fs::read_dir(&path)
            {
                for sub in scoped.flatten() {
                    if let Some(sub_name) = sub.file_name().to_str()
                        && !sub_name.starts_with('.')
                    {
                        push_pkg(format!("{}/{}", name, sub_name), sub.path());
                    }
                }
            }
        } else {
            push_pkg(name.to_string(), path);
        }
    }
}

/// 1. 扫描 Cargo 全局安装记录 `~/.cargo/.crates2.json`（严格限定官方 crates.io 索引后缀，跳过 git/path/私有源）。
pub(crate) fn probe_cargo_crates() -> Vec<InstalledToolPkg> {
    let mut out = Vec::new();
    let Some(path) = home_dir().map(|h| h.join(".cargo/.crates2.json")) else {
        return out;
    };
    let Some(val) = read_small_regular_json(&path) else {
        return out;
    };
    let Some(installs) = val.get("installs").and_then(|v| v.as_object()) else {
        return out;
    };
    for key in installs.keys() {
        let trimmed = key.trim();
        let is_official = trimmed
            .ends_with("(registry+https://github.com/rust-lang/crates.io-index)")
            || trimmed.ends_with("(registry+sparse+https://index.crates.io/)");
        if !is_official {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let (Some(name), Some(ver)) = (parts.next(), parts.next()) else {
            continue;
        };
        let clean_ver = ver.trim().trim_start_matches('v');
        if is_valid_cargo_crate(name) && !clean_ver.is_empty() {
            out.push(InstalledToolPkg {
                ecosystem_label: "Cargo".into(),
                upgrade_spec: format!("cargo:{}", name),
                display_name: name.to_string(),
                current_version: clean_ver.to_string(),
                registry: RegistryKind::CratesIo,
                lookup_key: name.to_string(),
            });
        }
    }
    out
}

/// 2. 扫描 Node / NVM / pnpm / Bun 全局包（纯磁盘直读 `package.json`，尊重 `.npmrc` 私有源隔离）。
pub(crate) fn probe_js_global_packages() -> Vec<InstalledToolPkg> {
    let mut out = Vec::new();
    let policy = load_user_npm_policy();
    for sys_nm in [
        PathBuf::from("/opt/homebrew/lib/node_modules"),
        PathBuf::from("/usr/local/lib/node_modules"),
    ] {
        if is_real_dir(&sys_nm) {
            scan_node_modules_dir(&sys_nm, "Node / npm", "npm", &policy, &mut out);
        }
    }
    if let Some(home) = home_dir() {
        let user_npm = home.join(".npm-global/lib/node_modules");
        if is_real_dir(&user_npm) {
            scan_node_modules_dir(&user_npm, "Node / npm", "npm", &policy, &mut out);
        }
        // NVM 各版本独立全局包（非软链目录 + 语义版本号数值排序）
        let nvm_root = home.join(".nvm/versions/node");
        if is_real_dir(&nvm_root)
            && let Ok(entries) = std::fs::read_dir(&nvm_root)
        {
            let mut vers: Vec<String> = entries
                .flatten()
                .filter(|e| is_real_dir(&e.path()))
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .filter(|v| {
                    v.starts_with('v')
                        && v.len() >= 2
                        && v.len() <= 32
                        && v[1..].bytes().all(|b| b.is_ascii_digit() || b == b'.')
                })
                .collect();
            vers.sort_by_key(|v| parse_semver_key(v));
            for nv in vers {
                let nm = nvm_root.join(&nv).join("lib/node_modules");
                if is_real_dir(&nm) {
                    scan_node_modules_dir(
                        &nm,
                        &format!("NVM {}", nv),
                        &format!("nvm:{}", nv),
                        &policy,
                        &mut out,
                    );
                }
            }
        }
        // pnpm 全局目录（跳过软链目录）
        let pnpm_glob = home.join("Library/pnpm/global");
        if is_real_dir(&pnpm_glob)
            && let Ok(entries) = std::fs::read_dir(&pnpm_glob)
        {
            for e in entries.flatten() {
                let ep = e.path();
                if is_real_dir(&ep) {
                    let nm = ep.join("node_modules");
                    if is_real_dir(&nm) {
                        scan_node_modules_dir(&nm, "pnpm", "pnpm", &policy, &mut out);
                    }
                }
            }
        }
        // Bun 全局目录 `~/.bun/install/global`（校验包目录本身非软链，跳过 `bun link` 本地包）
        let bun_root = home.join(".bun/install/global");
        if is_real_dir(&bun_root)
            && let Some(bun_pj) = read_small_regular_json(&bun_root.join("package.json"))
            && let Some(deps) = bun_pj.get("dependencies").and_then(|v| v.as_object())
        {
            let bun_nm = bun_root.join("node_modules");
            for pkg_name in deps.keys() {
                if !is_valid_npm_pkg(pkg_name) {
                    continue;
                }
                if let Some((scope, _)) = pkg_name.split_once('/')
                    && !is_real_dir(&bun_nm.join(scope))
                {
                    continue;
                }
                let pkg_dir = bun_nm.join(pkg_name);
                if !is_real_dir(&pkg_dir) {
                    continue;
                }
                if let Some(installed_pj) = read_small_regular_json(&pkg_dir.join("package.json")) {
                    let resolved = installed_pj.get("_resolved").and_then(|v| v.as_str());
                    if !policy.allows_public_lookup(pkg_name, resolved) {
                        continue;
                    }
                    if let Some(ver) = installed_pj
                        .get("version")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        && !ver.is_empty()
                    {
                        out.push(InstalledToolPkg {
                            ecosystem_label: "Bun".into(),
                            upgrade_spec: format!("bun:{}", pkg_name),
                            display_name: pkg_name.clone(),
                            current_version: ver.trim_start_matches('v').to_string(),
                            registry: RegistryKind::Npm,
                            lookup_key: pkg_name.clone(),
                        });
                    }
                }
            }
        }
    }
    out
}
