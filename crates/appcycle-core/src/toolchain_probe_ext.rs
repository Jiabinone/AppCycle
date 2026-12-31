use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use crate::fs_utils::home_dir;
use crate::toolchain_probe::{
    InstalledToolPkg, MAX_META_FILE_BYTES, RegistryKind, ToolchainInventory,
    extract_strict_https_host, find_tool, is_real_dir, probe_cargo_crates,
    probe_js_global_packages, read_small_regular_json, read_small_regular_text,
    run_tool_with_timeout,
};

/// 严格判断 `uv-receipt.toml` 是否来自默认公网 PyPI（去空白匹配所有非公网源/自定义索引键，缺失或异常一律 fail-closed）。
pub fn is_uv_receipt_from_pypi(receipt_toml: &str) -> bool {
    let mut has_requirements = false;
    for line in receipt_toml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let no_comment = trimmed.split('#').next().unwrap_or(trimmed);
        let compact: String = no_comment
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if compact.starts_with("requirements=") {
            has_requirements = true;
        }
        for forbidden in [
            "editable=",
            "git=",
            "path=",
            "url=",
            "index=",
            "registry=",
            "directory=",
            "branch=",
            "tag=",
            "rev=",
        ] {
            if compact.contains(forbidden) {
                return false;
            }
        }
    }
    has_requirements
}

/// 3. 扫描 Python `uv tool` 与 `pipx` 全局隔离 CLI 工具（fail-closed 严格过滤非 PyPI 源与自定义 `--index-url`）。
fn probe_python_cli_tools() -> Vec<InstalledToolPkg> {
    let mut out = Vec::new();
    let Some(home) = home_dir() else {
        return out;
    };
    // 3a. uv tool list + 强制要求 uv-receipt.toml 存在、非软链且通过纯净 PyPI 核验（fail-closed）
    if let Some(uv_bin) = find_tool("uv")
        && let Some((true, stdout)) =
            run_tool_with_timeout(&uv_bin, &["tool", "list"], Duration::from_secs(3))
    {
        for line in stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('-') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let (Some(name), Some(ver_raw)) = (parts.next(), parts.next()) else {
                continue;
            };
            let ver = ver_raw.trim_start_matches('v');
            if !crate::toolchain::is_valid_pypi_pkg(name) || ver.is_empty() {
                continue;
            }
            let tool_dir = home.join(".local/share/uv/tools").join(name);
            if !is_real_dir(&tool_dir) {
                continue;
            }
            let receipt_path = tool_dir.join("uv-receipt.toml");
            let Some(raw_toml) = read_small_regular_text(&receipt_path, MAX_META_FILE_BYTES) else {
                continue;
            };
            if !is_uv_receipt_from_pypi(&raw_toml) {
                continue;
            }
            out.push(InstalledToolPkg {
                ecosystem_label: "uv".into(),
                upgrade_spec: format!("uv:{}", name),
                display_name: name.to_string(),
                current_version: ver.to_string(),
                registry: RegistryKind::PyPi,
                lookup_key: name.to_ascii_lowercase(),
            });
        }
    }

    // 3b. pipx：要求 `package_or_url` 必存在且为纯包名，同时排查 `pip_args` 不含自定义私有 index/find-links（fail-closed）
    for rel in [".local/pipx/venvs", ".local/share/pipx/venvs"] {
        let venvs_dir = home.join(rel);
        if !is_real_dir(&venvs_dir) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&venvs_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let ep = entry.path();
            if !is_real_dir(&ep) {
                continue;
            }
            let Some(val) = read_small_regular_json(&ep.join("pipx_metadata.json")) else {
                continue;
            };
            let Some(main_pkg) = val.get("main_package") else {
                continue;
            };
            let Some(name) = main_pkg
                .get("package")
                .and_then(|v| v.as_str())
                .map(str::trim)
            else {
                continue;
            };
            let Some(pkg_or_url) = main_pkg
                .get("package_or_url")
                .and_then(|v| v.as_str())
                .map(str::trim)
            else {
                continue;
            };
            if pkg_or_url.is_empty()
                || pkg_or_url.contains(['/', ':', '@', '\\'])
                || !crate::toolchain::is_valid_pypi_pkg(pkg_or_url)
            {
                continue;
            }
            let has_custom_index = main_pkg
                .get("pip_args")
                .and_then(|v| v.as_array())
                .is_some_and(|arr| {
                    arr.iter().filter_map(|x| x.as_str()).any(|arg| {
                        let low = arg.trim().to_ascii_lowercase();
                        low == "-i"
                            || low == "-f"
                            || low.starts_with("--index-url")
                            || low.starts_with("--extra-index-url")
                            || low.starts_with("--find-links")
                    })
                });
            if has_custom_index {
                continue;
            }
            let Some(ver) = main_pkg
                .get("package_version")
                .and_then(|v| v.as_str())
                .map(str::trim)
            else {
                continue;
            };
            if crate::toolchain::is_valid_pypi_pkg(name) && !ver.is_empty() {
                out.push(InstalledToolPkg {
                    ecosystem_label: "pipx".into(),
                    upgrade_spec: format!("pipx:{}", name),
                    display_name: name.to_string(),
                    current_version: ver.trim_start_matches('v').to_string(),
                    registry: RegistryKind::PyPi,
                    lookup_key: name.to_ascii_lowercase(),
                });
            }
        }
        if out.iter().any(|i| i.ecosystem_label == "pipx") {
            break;
        }
    }
    out
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p_bytes = pattern.as_bytes();
    let t_bytes = text.as_bytes();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None::<usize>, 0usize);
    while ti < t_bytes.len() {
        if pi < p_bytes.len() && (p_bytes[pi] == b'?' || p_bytes[pi] == t_bytes[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p_bytes.len() && p_bytes[pi] == b'*' {
            star_pi = Some(pi);
            pi += 1;
            star_ti = ti;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p_bytes.len() && p_bytes[pi] == b'*' {
        pi += 1;
    }
    pi == p_bytes.len()
}

/// 遵循 Go `GOPRIVATE` / `GONOPROXY` 逗号分隔前缀与通配符规则，判断模块是否属于企业私有模块。
pub fn is_go_module_private(mod_path: &str, patterns_csv: &str) -> bool {
    let m = mod_path.trim().to_ascii_lowercase();
    for raw_pat in patterns_csv.split(',') {
        let pat = raw_pat.trim().trim_end_matches('/').to_ascii_lowercase();
        if pat.is_empty() {
            continue;
        }
        if pat.contains(['*', '?']) {
            if wildcard_match(&pat, &m) || wildcard_match(&format!("{}/*", pat), &m) {
                return true;
            }
        } else if m == pat || m.starts_with(&format!("{}/", pat)) {
            return true;
        }
    }
    false
}

/// 解析 `go version -m` 批量输出，提取 `(bin_name, install_pkg_path, module_path, clean_version)`。
pub fn parse_go_version_m_output(raw: &str) -> Vec<(String, String, String, String)> {
    let mut results = Vec::new();
    let mut cur_bin: Option<String> = None;
    let mut cur_path: Option<String> = None;
    let mut cur_mod: Option<(String, String)> = None;

    let flush = |bin: &mut Option<String>,
                 pkg_path: &mut Option<String>,
                 mod_info: &mut Option<(String, String)>,
                 acc: &mut Vec<(String, String, String, String)>| {
        if let (Some(b), Some(p), Some((m, v))) = (bin.take(), pkg_path.take(), mod_info.take())
            && crate::toolchain::is_valid_go_pkg_path(&p)
            && crate::toolchain::escape_go_module_path(&m).is_some()
        {
            acc.push((b, p, m, v));
        }
        *bin = None;
        *pkg_path = None;
        *mod_info = None;
    };

    for line in raw.lines() {
        if !line.starts_with('\t') && !line.starts_with(' ') {
            flush(&mut cur_bin, &mut cur_path, &mut cur_mod, &mut results);
            if let Some((file_part, _)) = line.split_once(": ") {
                let bname = Path::new(file_part.trim())
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                if !bname.is_empty() {
                    cur_bin = Some(bname);
                }
            }
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 2 && cols[0] == "path" {
            cur_path = Some(cols[1].to_string());
        } else if cols.len() >= 3 && cols[0] == "mod" {
            let mod_path = cols[1];
            let ver_raw = cols[2];
            if ver_raw != "(devel)" && !ver_raw.contains("-0.") && !ver_raw.starts_with("v0.0.0-") {
                let clean_v = ver_raw
                    .trim_start_matches('v')
                    .split('+')
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !clean_v.is_empty() {
                    cur_mod = Some((mod_path.to_string(), clean_v));
                }
            }
        }
    }
    flush(&mut cur_bin, &mut cur_path, &mut cur_mod, &mut results);
    results
}

/// 严格校验 `GOPROXY` 配置是否允许向公网代理查询模块版本：
/// 按 `,` 与 `|` 顺序扫描，仅当首个生效代理是公网官方代理/公网开源镜像（`proxy.golang.org` / `goproxy.cn` / `goproxy.io`）时放行；
/// 若前置了任何企业私有代理或为 `off` / `direct` / 空值，一律 fail-closed 拦截。
pub fn is_public_goproxy_allowed(goproxy_raw: &str) -> bool {
    for raw_seg in goproxy_raw.split([',', '|']) {
        let seg = raw_seg.trim();
        if seg.is_empty() {
            continue;
        }
        if seg.eq_ignore_ascii_case("off") || seg.eq_ignore_ascii_case("direct") {
            return false;
        }
        return matches!(
            extract_strict_https_host(seg).as_deref(),
            Some("proxy.golang.org" | "goproxy.cn" | "goproxy.io")
        );
    }
    false
}

/// 4. 扫描 `~/go/bin` 二进制内嵌模块元数据（尊重 `GOPRIVATE`/`GONOPROXY`/`GOPROXY` 企业隔离策略，fail-closed）。
fn probe_go_binaries() -> Vec<InstalledToolPkg> {
    let mut out = Vec::new();
    let Some(go_bin) = find_tool("go") else {
        return out;
    };
    let Some(gobin_dir) = home_dir().map(|h| h.join("go/bin")) else {
        return out;
    };
    if !is_real_dir(&gobin_dir) {
        return out;
    };

    let Some((true, env_out)) = run_tool_with_timeout(
        &go_bin,
        &["env", "GOPRIVATE", "GONOPROXY", "GOPROXY"],
        Duration::from_secs(2),
    ) else {
        return out;
    };
    let lines: Vec<&str> = env_out.lines().map(str::trim).collect();
    let Some(&goproxy) = lines.get(2) else {
        return out;
    };
    if !is_public_goproxy_allowed(goproxy) {
        return out;
    }
    let mut private_patterns = String::new();
    for pat_line in lines.into_iter().take(2) {
        if !pat_line.is_empty() {
            if !private_patterns.is_empty() {
                private_patterns.push(',');
            }
            private_patterns.push_str(pat_line);
        }
    }

    let Ok(entries) = std::fs::read_dir(&gobin_dir) else {
        return out;
    };
    let mut bin_paths: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = std::fs::symlink_metadata(&p)
            && meta.is_file()
            && !meta.file_type().is_symlink()
            && let Some(s) = p.to_str()
        {
            bin_paths.push(s.to_string());
        }
    }
    bin_paths.sort();
    if bin_paths.is_empty() {
        return out;
    }
    let mut args: Vec<&str> = Vec::with_capacity(bin_paths.len() + 3);
    args.push("version");
    args.push("-m");
    args.push("--");
    for s in &bin_paths {
        args.push(s.as_str());
    }
    let Some((true, stdout)) = run_tool_with_timeout(&go_bin, &args, Duration::from_secs(4)) else {
        return out;
    };
    for (bin_name, pkg_path, mod_path, cur_ver) in parse_go_version_m_output(&stdout) {
        if is_go_module_private(&mod_path, &private_patterns)
            || is_go_module_private(&pkg_path, &private_patterns)
        {
            continue;
        }
        out.push(InstalledToolPkg {
            ecosystem_label: "Go".into(),
            upgrade_spec: format!("go:{}", pkg_path),
            display_name: bin_name,
            current_version: cur_ver,
            registry: RegistryKind::GoProxy,
            lookup_key: mod_path,
        });
    }
    out
}

/// 5. 扫描 GitHub CLI 扩展（`gh extension list`）。
fn probe_gh_extensions() -> Vec<InstalledToolPkg> {
    let mut out = Vec::new();
    let Some(gh_bin) = find_tool("gh") else {
        return out;
    };
    let Some((true, stdout)) =
        run_tool_with_timeout(&gh_bin, &["extension", "list"], Duration::from_secs(3))
    else {
        return out;
    };
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        if cols.len() >= 3 {
            let repo = cols[1];
            let ver = cols[2].trim_start_matches('v');
            if crate::toolchain::is_valid_gh_repo(repo)
                && !ver.is_empty()
                && ver.bytes().any(|b| b.is_ascii_digit())
            {
                let short_name = repo.split('/').nth(1).unwrap_or(repo).to_string();
                out.push(InstalledToolPkg {
                    ecosystem_label: "gh".into(),
                    upgrade_spec: format!("gh:{}", short_name),
                    display_name: short_name,
                    current_version: ver.to_string(),
                    registry: RegistryKind::GitHubRelease,
                    lookup_key: repo.to_string(),
                });
            }
        }
    }
    out
}

/// 收集本机全部已安装公共开发工具（纯本地毫秒级直读，无外网请求）。
pub(crate) fn collect_all_installed_tools() -> Vec<InstalledToolPkg> {
    let mut all = Vec::new();
    all.extend(probe_cargo_crates());
    all.extend(probe_js_global_packages());
    all.extend(probe_python_cli_tools());
    all.extend(probe_go_binaries());
    all.extend(probe_gh_extensions());
    all
}

/// 离线盘点本机已纳管的开发工具链生态与工具数量（供「软件更新 → 开发工具链」面板实时展示）。
pub fn inspect_installed_toolchains() -> ToolchainInventory {
    let tools = collect_all_installed_tools();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    if find_tool("rustup").is_some() {
        counts.insert("Rustup".into(), 1);
    }
    for t in &tools {
        let group = if t.ecosystem_label.starts_with("NVM ") {
            "NVM".to_string()
        } else {
            t.ecosystem_label.clone()
        };
        *counts.entry(group).or_insert(0) += 1;
    }
    let total_packages = counts.values().copied().sum();
    let ecosystems = counts.into_iter().collect();
    ToolchainInventory {
        ecosystems,
        total_packages,
    }
}

/// 从各包仓库响应 JSON 提取 `(published_at, optional_npm_tarball_url)`。
pub(crate) fn extract_registry_release_meta(
    kind: &RegistryKind,
    val: &serde_json::Value,
) -> (Option<i64>, Option<String>) {
    use crate::release_date::parse_release_timestamp;
    match kind {
        RegistryKind::Npm => {
            let tarball = val
                .get("dist")
                .and_then(|d| d.get("tarball"))
                .and_then(|v| v.as_str())
                .map(str::to_string);
            (None, tarball)
        }
        RegistryKind::CratesIo => {
            let ts = val
                .get("versions")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|x| x.get("created_at"))
                .and_then(|v| v.as_str())
                .or_else(|| {
                    val.get("crate")
                        .and_then(|c| c.get("updated_at"))
                        .and_then(|v| v.as_str())
                })
                .and_then(parse_release_timestamp);
            (ts, None)
        }
        RegistryKind::PyPi => {
            let ts = val
                .get("urls")
                .and_then(|u| u.as_array())
                .and_then(|a| a.first())
                .and_then(|x| x.get("upload_time_iso_8601"))
                .and_then(|v| v.as_str())
                .and_then(parse_release_timestamp);
            (ts, None)
        }
        RegistryKind::GoProxy => {
            let ts = val
                .get("Time")
                .and_then(|v| v.as_str())
                .and_then(parse_release_timestamp);
            (ts, None)
        }
        RegistryKind::GitHubRelease => {
            let ts = val
                .get("published_at")
                .and_then(|v| v.as_str())
                .and_then(parse_release_timestamp);
            (ts, None)
        }
    }
}

/// 校验 Go 目标语义版本号标签合法性（防止参数注入或异常路径）。
pub(crate) fn is_valid_go_semver_tag(v: &str) -> bool {
    let clean = v.trim().trim_start_matches('v');
    !clean.is_empty()
        && clean.len() <= 64
        && !clean.starts_with(['-', '.'])
        && !clean.contains("..")
        && clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
}

/// 核验 `go install` 后 `~/go/bin` 对应二进制的磁盘版本是否已达到目标版本，防止镜像缓存滞后导致静默重装旧版。
pub(crate) fn verify_go_binary_reached_version(
    pkg_path: &str,
    expected_version: &str,
) -> Result<(), String> {
    let Some(go_bin) = find_tool("go") else {
        return Ok(());
    };
    let Some(gobin_dir) = home_dir().map(|h| h.join("go/bin")) else {
        return Ok(());
    };
    if !is_real_dir(&gobin_dir) {
        return Ok(());
    }
    let Ok(entries) = std::fs::read_dir(&gobin_dir) else {
        return Ok(());
    };
    let mut bin_paths: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = std::fs::symlink_metadata(&p)
            && meta.is_file()
            && !meta.file_type().is_symlink()
            && let Some(s) = p.to_str()
        {
            bin_paths.push(s.to_string());
        }
    }
    if bin_paths.is_empty() {
        return Ok(());
    }
    let mut args: Vec<&str> = Vec::with_capacity(bin_paths.len() + 3);
    args.push("version");
    args.push("-m");
    args.push("--");
    for s in &bin_paths {
        args.push(s.as_str());
    }
    let Some((true, stdout)) = run_tool_with_timeout(&go_bin, &args, Duration::from_secs(4)) else {
        return Ok(());
    };
    let clean_expected = expected_version.trim().trim_start_matches('v');
    for (_, parsed_pkg, _, cur_ver) in parse_go_version_m_output(&stdout) {
        if parsed_pkg == pkg_path {
            if crate::sparkle::is_newer_version(clean_expected, &cur_ver) {
                return Err(match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => format!(
                        "升级后磁盘二进制仍为 v{}，未达到目标 v{}（可能 GOPROXY 镜像尚未同步）",
                        cur_ver, clean_expected
                    ),
                    crate::i18n::Locale::En => format!(
                        "Disk binary is still v{} instead of target v{} (GOPROXY mirror may be stale)",
                        cur_ver, clean_expected
                    ),
                });
            }
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolchain::{
        escape_go_module_path, is_valid_gh_repo, is_valid_go_pkg_path, is_valid_pypi_pkg,
    };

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
        assert!(is_valid_go_semver_tag("1.69.0"));
        assert!(is_valid_go_semver_tag("v2.17.8"));
        assert!(!is_valid_go_semver_tag("../evil"));
        assert!(!is_valid_go_semver_tag("1.0.0@bad"));
        assert!(is_valid_pypi_pkg("frida-tools"));
        assert!(!is_valid_pypi_pkg("--pre"));
        assert!(is_valid_gh_repo("github/gh-copilot"));
        assert!(!is_valid_gh_repo("../evil"));
        assert!(is_uv_receipt_from_pypi(
            "[tool]\nrequirements = [{ name = \"gflow-cli\" }]\n"
        ));
        assert!(!is_uv_receipt_from_pypi(
            "[tool]\nrequirements = [{ name = \"specify-cli\", git = \"https://github.com/github/spec-kit.git\" }]\n"
        ));
        assert!(!is_uv_receipt_from_pypi(
            "[tool]\nrequirements = [{ name = \"local\", editable = \"/tmp/local\" }]\n"
        ));
        assert!(!is_uv_receipt_from_pypi(
            "[tool]\nrequirements=[{name=\"x\",git=\"https://github.com/a/b\"}]\n"
        ));
        assert!(!is_uv_receipt_from_pypi(
            "[tool]\nrequirements=[{name=\"x\",index=\"https://priv.corp/simple\"}]\n"
        ));
        assert!(!is_uv_receipt_from_pypi(""));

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
        assert!(is_public_goproxy_allowed("https://proxy.golang.org,direct"));
        assert!(is_public_goproxy_allowed("https://goproxy.cn,direct"));
        assert!(!is_public_goproxy_allowed(
            "https://goproxy.internal.corp,https://proxy.golang.org,direct"
        ));
        assert!(!is_public_goproxy_allowed(
            "https://goproxy.internal.corp|off"
        ));
        assert!(!is_public_goproxy_allowed("direct"));
        assert!(!is_public_goproxy_allowed(""));

        assert!(is_go_module_private(
            "git.corp.internal/team/tool",
            "*.corp.internal,github.com/myorg/*"
        ));
        assert!(is_go_module_private(
            "github.com/myorg/secret/cmd",
            "*.corp.internal,github.com/myorg/*"
        ));
        assert!(!is_go_module_private(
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
