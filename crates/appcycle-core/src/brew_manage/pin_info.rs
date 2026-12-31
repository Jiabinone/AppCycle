//! Homebrew Formula 版本锁定（Pin/Unpin）与 Formula/Cask 元数据及 Caveats 深度解析。

use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::brew_manage::run_brew_mutation;
use crate::console_log::{append_console_block, append_console_log};
use crate::homebrew::{find_brew, is_valid_brew_package_name};
use crate::i18n::{Locale, current_locale, pick, pick_for};
use crate::plist_safe::sanitize_terminal_text;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrewPackageInfo {
    pub name: String,
    pub full_name: String,
    pub is_cask: bool,
    pub version: String,
    pub installed_versions: Vec<String>,
    pub pinned: bool,
    pub desc: Option<String>,
    pub homepage: Option<String>,
    pub license: Option<String>,
    pub tap: Option<String>,
    pub dependencies: Vec<String>,
    pub caveats: Option<String>,
    pub deprecated: bool,
    pub disabled: bool,
}

fn trimmed_opt(v: Option<&Value>) -> Option<String> {
    let raw = v.and_then(Value::as_str)?.trim();
    if raw.is_empty() {
        None
    } else {
        Some(raw.to_string())
    }
}

fn push_unique(out: &mut Vec<String>, val: &str) {
    let trimmed = val.trim();
    if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
        out.push(trimmed.to_string());
    }
}

fn sanitize_multiline(raw: &str) -> String {
    raw.lines()
        .map(sanitize_terminal_text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// 解析 `brew list --pinned` 输出，过滤告警与非法包名，按字典序去重排序。
pub fn parse_pinned_formulas(output: &str) -> Vec<String> {
    let mut pkgs = Vec::new();
    for line in output.lines().map(str::trim) {
        let low = line.to_ascii_lowercase();
        if line.is_empty()
            || line.starts_with("==>")
            || line.starts_with('#')
            || low.starts_with("warning:")
            || low.starts_with("error:")
            || line.contains(':')
        {
            continue;
        }
        for tok in line.split_whitespace() {
            if is_valid_brew_package_name(tok) {
                pkgs.push(tok.to_string());
            }
        }
    }
    pkgs.sort();
    pkgs.dedup();
    pkgs
}

/// 判断 Formula 名称是否命中已锁定列表（兼容 `tap/formula` 全名与短名）。
pub fn is_formula_pinned(name: &str, pinned_formulas: &[String]) -> bool {
    let short_name = name.rsplit('/').next().unwrap_or(name);
    pinned_formulas.iter().any(|p| {
        p.eq_ignore_ascii_case(name)
            || p.rsplit('/')
                .next()
                .unwrap_or(p)
                .eq_ignore_ascii_case(short_name)
    })
}

/// 锁定指定 Homebrew Formula 版本（`brew pin --formula -- <name>`）。
pub fn pin_brew_formula(name: &str) -> Result<String, String> {
    if !is_valid_brew_package_name(name) {
        return Err(match current_locale() {
            Locale::ZhHans => format!("非法的 Homebrew Formula 名称：{}", name),
            Locale::En => format!("Invalid Homebrew formula name: {}", name),
        });
    }
    let ok = match current_locale() {
        Locale::ZhHans => format!("已锁定 Formula {} 版本", name),
        Locale::En => format!("Pinned formula {}", name),
    };
    run_brew_mutation("Brew", &["pin", "--formula", "--", name], &ok)
}

/// 解除指定 Homebrew Formula 版本锁定（`brew unpin --formula -- <name>`）。
pub fn unpin_brew_formula(name: &str) -> Result<String, String> {
    if !is_valid_brew_package_name(name) {
        return Err(match current_locale() {
            Locale::ZhHans => format!("非法的 Homebrew Formula 名称：{}", name),
            Locale::En => format!("Invalid Homebrew formula name: {}", name),
        });
    }
    let ok = match current_locale() {
        Locale::ZhHans => format!("已解除 Formula {} 版本锁定", name),
        Locale::En => format!("Unpinned formula {}", name),
    };
    run_brew_mutation("Brew", &["unpin", "--formula", "--", name], &ok)
}

fn extract_installed_versions(obj: &Value, is_cask: bool) -> Vec<String> {
    let mut versions = Vec::new();
    match obj.get("installed") {
        Some(Value::String(s)) if is_cask => push_unique(&mut versions, s),
        Some(Value::Array(items)) => {
            for item in items {
                if let Some(s) = item.as_str() {
                    push_unique(&mut versions, s);
                } else if let Some(s) = item.get("version").and_then(Value::as_str) {
                    push_unique(&mut versions, s);
                }
            }
        }
        _ => {}
    }
    versions
}

fn extract_dependencies(obj: &Value, is_cask: bool) -> Vec<String> {
    let mut deps = Vec::new();
    if let Some(arr) = obj.get("dependencies").and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                push_unique(&mut deps, s);
            }
        }
    }
    if is_cask && let Some(dep_obj) = obj.get("depends_on").and_then(Value::as_object) {
        for key in ["formula", "cask"] {
            if let Some(arr) = dep_obj.get(key).and_then(Value::as_array) {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        push_unique(&mut deps, s);
                    }
                }
            }
        }
    }
    deps
}

/// 解析 `brew info --json=v2` 输出的 `formulae[0]` 或 `casks[0]`。
pub fn parse_brew_info_v2_json(raw: &str, is_cask: bool) -> Result<BrewPackageInfo, String> {
    let root: Value = serde_json::from_str(raw).map_err(|e| {
        format!(
            "{}: {}",
            pick("解析 brew info JSON 失败", "Failed to parse brew info JSON"),
            e
        )
    })?;

    let list_key = if is_cask { "casks" } else { "formulae" };
    let obj = root
        .get(list_key)
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .ok_or_else(|| {
            pick(
                "未在 brew info 输出中找到匹配的软件包信息",
                "No matching package entry found in brew info output",
            )
            .to_string()
        })?;

    let installed_versions = extract_installed_versions(obj, is_cask);
    let (name, full_name, version) = if is_cask {
        let name = trimmed_opt(obj.get("token"))
            .or_else(|| trimmed_opt(obj.get("name")))
            .or_else(|| {
                obj.get("name")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(|v| trimmed_opt(Some(v)))
            })
            .unwrap_or_default();
        let full_name = trimmed_opt(obj.get("full_token"))
            .or_else(|| trimmed_opt(obj.get("full_name")))
            .unwrap_or_else(|| name.clone());
        let version = trimmed_opt(obj.get("version"))
            .or_else(|| installed_versions.first().cloned())
            .unwrap_or_default();
        (name, full_name, version)
    } else {
        let name = trimmed_opt(obj.get("name"))
            .or_else(|| trimmed_opt(obj.get("full_name")))
            .unwrap_or_default();
        let full_name = trimmed_opt(obj.get("full_name")).unwrap_or_else(|| name.clone());
        let version = trimmed_opt(obj.get("versions").and_then(|v| v.get("stable")))
            .or_else(|| trimmed_opt(obj.get("linked_keg")))
            .or_else(|| installed_versions.first().cloned())
            .unwrap_or_default();
        (name, full_name, version)
    };

    if name.is_empty() {
        return Err(pick(
            "brew info 返回条目缺少软件包名称",
            "brew info entry is missing package name",
        )
        .to_string());
    }

    let caveats = obj
        .get("caveats")
        .and_then(Value::as_str)
        .map(|s| s.trim_matches(['\r', '\n', ' ', '\t']))
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    Ok(BrewPackageInfo {
        name,
        full_name,
        is_cask,
        version,
        installed_versions,
        pinned: obj.get("pinned").and_then(Value::as_bool).unwrap_or(false),
        desc: trimmed_opt(obj.get("desc")),
        homepage: trimmed_opt(obj.get("homepage")),
        license: trimmed_opt(obj.get("license")),
        tap: trimmed_opt(obj.get("tap")),
        dependencies: extract_dependencies(obj, is_cask),
        caveats,
        deprecated: obj
            .get("deprecated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        disabled: obj
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// 查询指定 Homebrew Formula 或 Cask 的详细元数据与 Caveats。
pub fn inspect_brew_package_info(name: &str, is_cask: bool) -> Result<BrewPackageInfo, String> {
    if !is_valid_brew_package_name(name) {
        return Err(match current_locale() {
            Locale::ZhHans => format!("非法的 Homebrew 包名：{}", name),
            Locale::En => format!("Invalid Homebrew package name: {}", name),
        });
    }
    let brew = find_brew()
        .ok_or_else(|| pick("未检测到 Homebrew", "Homebrew not detected").to_string())?;
    let flag = if is_cask { "--cask" } else { "--formula" };
    append_console_log(
        "Brew",
        &format!("$ brew info --json=v2 {} -- {}", flag, name),
        false,
    );
    let out = Command::new(brew)
        .args(["info", "--json=v2", flag, "--", name])
        .env("NO_COLOR", "1")
        .env("HOMEBREW_COLOR", "0")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
        .map_err(|e| format!("{}: {}", pick("执行 brew 失败", "Failed to run brew"), e))?;

    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !stderr.trim().is_empty() {
        append_console_block("Brew", &stderr, !out.status.success());
    }
    if !out.status.success() {
        let err = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_else(|| {
                pick(
                    "读取 Homebrew 包详情失败",
                    "Failed to inspect Homebrew package info",
                )
            })
            .trim()
            .to_string();
        return Err(err);
    }
    parse_brew_info_v2_json(&stdout, is_cask)
}

/// 将 `BrewPackageInfo` 格式化为结构化双语 Markdown 详情（净化控制字符）。
pub fn format_brew_package_info_markdown(info: &BrewPackageInfo, loc: Locale) -> String {
    let name = sanitize_terminal_text(info.name.trim());
    let full_name = sanitize_terminal_text(info.full_name.trim());
    let kind = if info.is_cask { "Cask" } else { "Formula" };
    let version = sanitize_terminal_text(info.version.trim());
    let mut lines = vec![format!("# {} ({})", name, kind)];

    if !full_name.is_empty() && full_name != name {
        lines.push(format!(
            "- **{}**: `{}`",
            pick_for(loc, "完整名称", "Full Name"),
            full_name
        ));
    }
    if !version.is_empty() {
        lines.push(format!(
            "- **{}**: `{}`",
            pick_for(loc, "最新版本", "Version"),
            version
        ));
    }
    if !info.installed_versions.is_empty() {
        let installed = info
            .installed_versions
            .iter()
            .map(|v| sanitize_terminal_text(v.trim()))
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        if !installed.is_empty() {
            lines.push(format!(
                "- **{}**: `{}`",
                pick_for(loc, "已装版本", "Installed"),
                installed
            ));
        }
    }
    if !info.is_cask || info.pinned {
        let pin_label = if info.pinned {
            pick_for(loc, "已锁定 (Pinned)", "Pinned")
        } else {
            pick_for(loc, "未锁定", "Not pinned")
        };
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "锁定状态", "Pin Status"),
            pin_label
        ));
    }
    if info.deprecated {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "生命周期", "Lifecycle"),
            pick_for(loc, "已弃用 (Deprecated)", "Deprecated")
        ));
    }
    if info.disabled {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "可用状态", "Availability"),
            pick_for(loc, "已禁用 (Disabled)", "Disabled")
        ));
    }
    if let Some(desc) = info.desc.as_deref() {
        let clean = sanitize_terminal_text(desc.trim());
        if !clean.is_empty() {
            lines.push(format!(
                "- **{}**: {}",
                pick_for(loc, "简介", "Description"),
                clean
            ));
        }
    }
    if let Some(tap) = info.tap.as_deref() {
        let clean = sanitize_terminal_text(tap.trim());
        if !clean.is_empty() {
            lines.push(format!("- **Tap**: `{}`", clean));
        }
    }
    if let Some(license) = info.license.as_deref() {
        let clean = sanitize_terminal_text(license.trim());
        if !clean.is_empty() {
            lines.push(format!(
                "- **{}**: {}",
                pick_for(loc, "许可证", "License"),
                clean
            ));
        }
    }
    if let Some(homepage) = info.homepage.as_deref() {
        let clean = sanitize_terminal_text(homepage.trim());
        if !clean.is_empty() {
            lines.push(format!(
                "- **{}**: {}",
                pick_for(loc, "官方主页", "Homepage"),
                clean
            ));
        }
    }
    if !info.dependencies.is_empty() {
        let deps = info
            .dependencies
            .iter()
            .map(|d| format!("`{}`", sanitize_terminal_text(d.trim())))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "- **{} ({})**: {}",
            pick_for(loc, "直接依赖", "Dependencies"),
            info.dependencies.len(),
            deps
        ));
    }
    if let Some(caveats) = info.caveats.as_deref() {
        let clean = sanitize_multiline(caveats.trim());
        if !clean.is_empty() {
            let fence = if clean.contains("```") { "````" } else { "```" };
            lines.push(String::new());
            lines.push("## Caveats".to_string());
            lines.push(format!("{fence}text\n{clean}\n{fence}"));
        }
    }

    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pinned_formulas_filters_invalid_dedups_and_sorts() {
        let raw = "\n==> Pinned Formulae\nWarning: ignore me\npostgresql@16\n  node  \npostgresql@16\n--evil-flag\n../bad\noven-sh/bun/bun\nfoo;rm\n";
        assert_eq!(
            parse_pinned_formulas(raw),
            vec!["node", "oven-sh/bun/bun", "postgresql@16"]
        );
        assert!(parse_pinned_formulas("   \nWarning: nothing\n").is_empty());
    }

    #[test]
    fn pin_and_unpin_reject_invalid_package_names() {
        for bad in ["", "--force", "-v", "../etc", "a b", "foo;id", "pkg\"bad"] {
            assert!(pin_brew_formula(bad).is_err(), "pin should reject {bad:?}");
            assert!(
                unpin_brew_formula(bad).is_err(),
                "unpin should reject {bad:?}"
            );
            assert!(
                inspect_brew_package_info(bad, false).is_err(),
                "inspect formula should reject {bad:?}"
            );
            assert!(
                inspect_brew_package_info(bad, true).is_err(),
                "inspect cask should reject {bad:?}"
            );
        }
    }

    #[test]
    fn parse_brew_info_v2_json_parses_formula_with_caveats_pinned_and_deprecated() {
        let json = r#"{
            "formulae": [{
                "name": "postgresql@16",
                "full_name": "postgresql@16",
                "tap": "homebrew/core",
                "desc": "Object-relational database system",
                "license": "PostgreSQL",
                "homepage": "https://www.postgresql.org/",
                "versions": { "stable": "16.6", "head": null },
                "installed": [{ "version": "16.4" }, { "version": "16.6" }],
                "pinned": true,
                "dependencies": ["icu4c@76", "openssl@3", "readline"],
                "caveats": "To start postgresql@16 now:\n  brew services start postgresql@16\n",
                "deprecated": true,
                "disabled": false
            }],
            "casks": []
        }"#;
        let info = parse_brew_info_v2_json(json, false).expect("formula json should parse");
        assert_eq!(info.name, "postgresql@16");
        assert_eq!(info.full_name, "postgresql@16");
        assert!(!info.is_cask);
        assert_eq!(info.version, "16.6");
        assert_eq!(info.installed_versions, vec!["16.4", "16.6"]);
        assert!(info.pinned);
        assert_eq!(
            info.desc.as_deref(),
            Some("Object-relational database system")
        );
        assert_eq!(
            info.homepage.as_deref(),
            Some("https://www.postgresql.org/")
        );
        assert_eq!(info.license.as_deref(), Some("PostgreSQL"));
        assert_eq!(info.tap.as_deref(), Some("homebrew/core"));
        assert_eq!(info.dependencies, vec!["icu4c@76", "openssl@3", "readline"]);
        assert_eq!(
            info.caveats.as_deref(),
            Some("To start postgresql@16 now:\n  brew services start postgresql@16")
        );
        assert!(info.deprecated);
        assert!(!info.disabled);
    }

    #[test]
    fn parse_brew_info_v2_json_parses_cask_and_handles_missing_fields() {
        let json = r#"{
            "formulae": [],
            "casks": [{
                "token": "ghostty",
                "full_token": "homebrew/cask/ghostty",
                "tap": "homebrew/cask",
                "name": ["Ghostty"],
                "desc": "Terminal emulator",
                "homepage": "https://ghostty.org/",
                "version": "1.4.0",
                "installed": "1.4.0",
                "depends_on": {
                    "formula": ["libx"],
                    "cask": ["font-hack"]
                },
                "caveats": null
            }]
        }"#;
        let info = parse_brew_info_v2_json(json, true).expect("cask json should parse");
        assert_eq!(info.name, "ghostty");
        assert_eq!(info.full_name, "homebrew/cask/ghostty");
        assert!(info.is_cask);
        assert_eq!(info.version, "1.4.0");
        assert_eq!(info.installed_versions, vec!["1.4.0"]);
        assert!(!info.pinned);
        assert_eq!(info.dependencies, vec!["libx", "font-hack"]);
        assert!(info.caveats.is_none());
        assert!(!info.deprecated);
        assert!(!info.disabled);
    }

    #[test]
    fn parse_brew_info_v2_json_rejects_empty_or_invalid_json() {
        assert!(parse_brew_info_v2_json("not json", false).is_err());
        assert!(parse_brew_info_v2_json(r#"{"formulae":[],"casks":[]}"#, false).is_err());
        assert!(parse_brew_info_v2_json(r#"{"formulae":[],"casks":[]}"#, true).is_err());
    }

    #[test]
    fn format_brew_package_info_markdown_outputs_bilingual_and_sanitizes_control_chars() {
        let info = BrewPackageInfo {
            name: "node\x1b[31m".to_string(),
            full_name: "node".to_string(),
            is_cask: false,
            version: "22.1.0".to_string(),
            installed_versions: vec!["22.1.0".to_string()],
            pinned: true,
            desc: Some("Platform built on V8\x07".to_string()),
            homepage: Some("https://nodejs.org/".to_string()),
            license: Some("MIT".to_string()),
            tap: Some("homebrew/core".to_string()),
            dependencies: vec!["icu4c".to_string(), "openssl@3".to_string()],
            caveats: Some("Line1\x1b]52;c;abc\x07\n```\necho hi\n```".to_string()),
            deprecated: false,
            disabled: false,
        };
        let zh = format_brew_package_info_markdown(&info, Locale::ZhHans);
        let en = format_brew_package_info_markdown(&info, Locale::En);
        assert!(zh.contains("已锁定") && zh.contains("Caveats") && zh.contains("MIT"));
        assert!(
            en.contains("Pinned") && en.contains("Caveats") && en.contains("https://nodejs.org/")
        );
        assert!(
            zh.contains("````"),
            "should upgrade fence when caveats contains ```"
        );
        assert!(!zh.contains('\x1b') && !zh.contains('\x07'));
        assert!(!en.contains('\x1b') && !en.contains('\x07'));
    }

    #[test]
    fn brew_inventory_deserializes_without_pinned_formulas_field() {
        let legacy_json = r#"{
            "available": true,
            "brew_path": "/opt/homebrew/bin/brew",
            "leaves": ["git"],
            "auto_deps": [],
            "casks": [],
            "taps": ["homebrew/core"],
            "autoremove_candidates": [],
            "cache_dir": "~/Library/Caches/Homebrew",
            "cache_bytes": 0,
            "services": []
        }"#;
        let inv: crate::brew_manage::BrewInventory =
            serde_json::from_str(legacy_json).expect("legacy BrewInventory JSON should parse");
        assert!(inv.pinned_formulas.is_empty());
    }
}
