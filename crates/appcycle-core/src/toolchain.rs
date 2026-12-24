use std::path::PathBuf;
use std::process::Command;

use crate::console_log::{append_console_block, append_console_log};
use crate::fs_utils::home_dir;
use crate::models::{UpdateItem, UpdateSource, icon_color_for_name, icon_fallback_text};

fn find_tool(name: &str) -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin").join(name),
        PathBuf::from("/usr/local/bin").join(name),
        PathBuf::from("/usr/bin").join(name),
    ];
    if let Some(home) = home_dir() {
        candidates.push(home.join(".cargo/bin").join(name));
        candidates.push(home.join(".local/bin").join(name));
        candidates.push(home.join(".volta/bin").join(name));
        candidates.push(home.join(".nvm/current/bin").join(name));
        candidates.push(home.join("Library/pnpm").join(name));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// 校验 npm/pnpm 包名：仅允许合法 registry 包名（`name` 或 `@scope/name`），禁止 URL/file/git/多 `@`。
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

/// 校验 Cargo crate 名称（如 `ripgrep`、`fd-find`）。
pub fn is_valid_cargo_crate(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 100
        && !pkg.starts_with('-')
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn is_valid_toolchain_pkg(pkg: &str) -> bool {
    is_valid_npm_pkg(pkg) || is_valid_rustup_channel(pkg) || is_valid_cargo_crate(pkg)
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

/// 解析 `npm outdated -g --json` 或 `pnpm outdated -g --format json` 输出。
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
            .unwrap_or("已安装");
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

/// 解析 `cargo install-update -l` 表格输出。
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

/// 并发检测本机多语言开发工具链更新（rustup / npm -g / pnpm -g / cargo-update）。
pub fn check_toolchain_updates(start_id: usize) -> Vec<UpdateItem> {
    if crate::settings::offline_checks() {
        return Vec::new();
    }
    let (rustup_items, npm_items, pnpm_items, cargo_items) = std::thread::scope(|s| {
        let h_rust = s.spawn(|| {
            let Some(bin) = find_tool("rustup") else {
                return Vec::new();
            };
            let Ok(out) = Command::new(bin).arg("check").output() else {
                return Vec::new();
            };
            parse_rustup_check(&String::from_utf8_lossy(&out.stdout))
        });

        let h_npm = s.spawn(|| {
            let Some(bin) = find_tool("npm") else {
                return Vec::new();
            };
            let Ok(out) = Command::new(bin)
                .args(["outdated", "-g", "--json", "--depth=0"])
                .output()
            else {
                return Vec::new();
            };
            // `npm outdated` 在发现过期包时返回 exit code 1，stdout 仍是合法 JSON
            parse_npm_outdated_json(&String::from_utf8_lossy(&out.stdout))
        });

        let h_pnpm = s.spawn(|| {
            let Some(bin) = find_tool("pnpm") else {
                return Vec::new();
            };
            let Ok(out) = Command::new(bin)
                .args(["outdated", "-g", "--format", "json"])
                .output()
            else {
                return Vec::new();
            };
            parse_npm_outdated_json(&String::from_utf8_lossy(&out.stdout))
        });

        let h_cargo = s.spawn(|| {
            let Some(bin) = find_tool("cargo-install-update") else {
                return Vec::new();
            };
            let Ok(out) = Command::new(bin).args(["install-update", "-l"]).output() else {
                return Vec::new();
            };
            parse_cargo_install_update(&String::from_utf8_lossy(&out.stdout))
        });

        (
            h_rust.join().unwrap_or_default(),
            h_npm.join().unwrap_or_default(),
            h_pnpm.join().unwrap_or_default(),
            h_cargo.join().unwrap_or_default(),
        )
    });

    let mut items = Vec::new();
    let mut next_id = start_id;
    let mut push = |manager: &str, pkg: String, from: String, to: String, note: &str| {
        items.push(UpdateItem {
            id: next_id,
            app_id: None,
            name: format!("{} ({})", pkg, manager),
            package_name: Some(format!("{}:{}", manager, pkg)),
            icon_text: icon_fallback_text(manager),
            icon_color: icon_color_for_name(manager),
            from_version: from,
            to_version: to,
            source: UpdateSource::Toolchain,
            is_cask: false,
            download_url: None,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: None,
            require_integrity_check: false,
            notes: note.to_string(),
        });
        next_id += 1;
    };

    for (ch, from, to) in rustup_items {
        push("rustup", ch, from, to, "Rustup 工具链可用更新");
    }
    for (pkg, from, to) in npm_items {
        push("npm", pkg, from, to, "npm 全局包可用更新");
    }
    for (pkg, from, to) in pnpm_items {
        push("pnpm", pkg, from, to, "pnpm 全局包可用更新");
    }
    for (pkg, from, to) in cargo_items {
        push("cargo", pkg, from, to, "Cargo 全局二进制工具可用更新");
    }

    items
}

/// 升级单个开发工具链更新项，所有输出写入 Console 抽屉。
pub fn upgrade_toolchain_item(package_spec: &str) -> Result<String, String> {
    let Some((manager, pkg)) = package_spec.split_once(':') else {
        return Err(format!("无效的工具链包标识：{}", package_spec));
    };
    let (bin, args): (PathBuf, Vec<String>) = match manager {
        "rustup" => {
            if !is_valid_rustup_channel(pkg) {
                return Err(format!("非法的 rustup 工具链名：{}", pkg));
            }
            (
                find_tool("rustup").ok_or_else(|| "未找到 rustup".to_string())?,
                vec!["update".into(), "--".into(), pkg.into()],
            )
        }
        "npm" => {
            if !is_valid_npm_pkg(pkg) {
                return Err(format!("非法的 npm 注册表包名：{}", pkg));
            }
            (
                find_tool("npm").ok_or_else(|| "未找到 npm".to_string())?,
                vec![
                    "install".into(),
                    "-g".into(),
                    "--".into(),
                    format!("{}@latest", pkg),
                ],
            )
        }
        "pnpm" => {
            if !is_valid_npm_pkg(pkg) {
                return Err(format!("非法的 pnpm 注册表包名：{}", pkg));
            }
            (
                find_tool("pnpm").ok_or_else(|| "未找到 pnpm".to_string())?,
                vec![
                    "add".into(),
                    "-g".into(),
                    "--".into(),
                    format!("{}@latest", pkg),
                ],
            )
        }
        "cargo" => {
            if !is_valid_cargo_crate(pkg) {
                return Err(format!("非法的 Cargo crate 名称：{}", pkg));
            }
            (
                find_tool("cargo-install-update")
                    .ok_or_else(|| "未找到 cargo-install-update".to_string())?,
                vec!["install-update".into(), "--".into(), pkg.into()],
            )
        }
        _ => return Err(format!("不支持的工具链管理器：{}", manager)),
    };

    append_console_log(
        "工具链",
        &format!("$ {} {}", manager, args.join(" ")),
        false,
    );
    let out = Command::new(&bin)
        .args(&args)
        .output()
        .map_err(|e| format!("执行 {} 升级失败：{}", manager, e))?;
    append_console_block("工具链", &String::from_utf8_lossy(&out.stdout), false);
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !stderr.trim().is_empty() {
        append_console_block("工具链", &stderr, !out.status.success());
    }
    if out.status.success() {
        Ok(format!("已升级 {} ({})", pkg, manager))
    } else {
        let msg = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("升级失败")
            .trim()
            .to_string();
        Err(format!("升级 {} 失败：{}", pkg, msg))
    }
}
