use serde::{Deserialize, Serialize};

use super::queue::is_valid_formula_token;
use super::{DiscoverItem, DiscoverSource};
use crate::brew_api::is_valid_cask_token;
use crate::brew_manage::{BrewPackageInfo, inspect_brew_package_info};
use crate::homebrew::find_brew;
use crate::i18n::{Locale, pick_for};
use crate::plist_safe::sanitize_terminal_text;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoverInstallPreview {
    pub item_id: String,
    pub name: String,
    pub source_label: String,
    pub version: String,
    pub install_command: Option<String>,
    pub brewfile_line: Option<String>,
    pub homepage: Option<String>,
    pub download_host: Option<String>,
    pub license: Option<String>,
    pub tap: Option<String>,
    pub dependencies: Vec<String>,
    pub caveats: Option<String>,
    pub brew_metadata_loaded: bool,
    pub metadata_note: Option<String>,
}

fn is_safe_cask_token(token: &str) -> bool {
    is_valid_cask_token(token) && !token.contains("..")
}

fn sanitize_multiline(raw: &str) -> String {
    raw.lines()
        .map(sanitize_terminal_text)
        .collect::<Vec<_>>()
        .join("\n")
}

fn source_label_for(source: DiscoverSource, loc: Locale) -> String {
    match source {
        DiscoverSource::All => pick_for(loc, "全部", "All"),
        DiscoverSource::Cask => pick_for(loc, "Cask 应用", "Cask Apps"),
        DiscoverSource::Formula => pick_for(loc, "CLI 工具", "CLI Tools"),
        DiscoverSource::GitHub => pick_for(loc, "GitHub 开源", "GitHub Open Source"),
        DiscoverSource::Custom => pick_for(loc, "自定义源", "Custom Sources"),
    }
    .to_string()
}

/// 校验并净化 HTTP/HTTPS URL，拦截 `javascript:` / `file:` 等非网络协议及控制字符。
pub(crate) fn sanitize_http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    if rest.is_empty() || rest.starts_with('/') {
        return None;
    }
    let clean = sanitize_terminal_text(trimmed);
    (!clean.is_empty()).then_some(clean)
}

/// 纯字符串提取 HTTP/HTTPS URL 的宿主域名（去除端口、路径与查询参数），无外部 crate 依赖。
pub fn extract_url_host(raw: &str) -> Option<String> {
    let clean = sanitize_http_url(raw)?;
    let lower = clean.to_ascii_lowercase();
    let after_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    if host_port.is_empty() {
        return None;
    }
    let host = if host_port.starts_with('[') {
        host_port.split(']').next().map(|s| format!("{s}]"))?
    } else {
        host_port.split(':').next().unwrap_or("").to_string()
    };
    let clean_host = sanitize_terminal_text(host.trim());
    (!clean_host.is_empty() && !clean_host.starts_with('.')).then_some(clean_host)
}

/// 解析可走 Homebrew 安装的目标 `(token, is_cask)`；非法 token 返回 `None`。
pub fn resolve_brew_target(item: &DiscoverItem) -> Option<(String, bool)> {
    match item.source {
        DiscoverSource::Cask => {
            let token = item.id.trim();
            is_safe_cask_token(token).then(|| (token.to_string(), true))
        }
        DiscoverSource::Formula => {
            let token = item.id.trim();
            is_valid_formula_token(token).then(|| (token.to_string(), false))
        }
        DiscoverSource::Custom => {
            let raw = item
                .badge
                .as_deref()
                .and_then(|b| b.strip_prefix("cask:"))
                .or_else(|| item.id.strip_prefix("cask:"))?;
            let token = raw.trim();
            is_safe_cask_token(token).then(|| (token.to_string(), true))
        }
        DiscoverSource::GitHub | DiscoverSource::All => None,
    }
}

fn has_unsafe_custom_cask_declaration(item: &DiscoverItem) -> bool {
    if item.source != DiscoverSource::Custom {
        return false;
    }
    item.badge
        .as_deref()
        .and_then(|b| b.strip_prefix("cask:"))
        .or_else(|| item.id.strip_prefix("cask:"))
        .is_some_and(|raw| !is_safe_cask_token(raw.trim()))
}

/// 纯函数（零 I/O）：根据 `DiscoverItem` 即时构建离线可用的基础安装预览。
pub fn build_base_install_preview(item: &DiscoverItem, loc: Locale) -> DiscoverInstallPreview {
    let homepage = item.homepage.as_deref().and_then(sanitize_http_url);
    let download_host = item
        .download_url
        .as_deref()
        .and_then(extract_url_host)
        .or_else(|| homepage.as_deref().and_then(extract_url_host));

    let brew_target = resolve_brew_target(item);
    let (install_command, brewfile_line) = match &brew_target {
        Some((token, true)) => (
            Some(format!("brew install --cask {token}")),
            Some(format!("cask \"{token}\"")),
        ),
        Some((token, false)) => (
            Some(format!("brew install {token}")),
            Some(format!("brew \"{token}\"")),
        ),
        None => (None, None),
    };

    let metadata_note = match item.source {
        DiscoverSource::Cask | DiscoverSource::Formula if brew_target.is_none() => Some(
            pick_for(
                loc,
                "包标识包含非法字符，已拦截安装命令生成",
                "Package identifier contains unsafe characters; install command blocked",
            )
            .to_string(),
        ),
        DiscoverSource::Custom if has_unsafe_custom_cask_declaration(item) => Some(
            pick_for(
                loc,
                "自定义 Cask 标识包含非法字符，已拦截安装命令生成",
                "Custom Cask identifier contains unsafe characters; install command blocked",
            )
            .to_string(),
        ),
        DiscoverSource::GitHub => Some(
            pick_for(
                loc,
                "GitHub 开源项目将优先匹配最新 Release macOS 资产包，或在浏览器打开发布页",
                "GitHub repositories open the latest macOS release asset or releases page in browser",
            )
            .to_string(),
        ),
        DiscoverSource::Custom if brew_target.is_none() => Some(
            pick_for(
                loc,
                "自定义直链来源：点击安装将在浏览器中打开对应下载页面",
                "Custom URL source: clicking install opens the configured download page in browser",
            )
            .to_string(),
        ),
        _ => None,
    };

    DiscoverInstallPreview {
        item_id: sanitize_terminal_text(item.id.trim()),
        name: sanitize_terminal_text(item.name.trim()),
        source_label: source_label_for(item.source, loc),
        version: sanitize_terminal_text(item.version.trim()),
        install_command,
        brewfile_line,
        homepage,
        download_host,
        license: None,
        tap: None,
        dependencies: Vec::new(),
        caveats: None,
        brew_metadata_loaded: false,
        metadata_note,
    }
}

pub(crate) fn merge_brew_package_info(
    preview: &mut DiscoverInstallPreview,
    info: BrewPackageInfo,
    loc: Locale,
) {
    preview.brew_metadata_loaded = true;
    if preview.version.is_empty() && !info.version.trim().is_empty() {
        preview.version = sanitize_terminal_text(info.version.trim());
    }
    if preview.homepage.is_none() {
        preview.homepage = info.homepage.as_deref().and_then(sanitize_http_url);
    }
    if preview.download_host.is_none() {
        preview.download_host = preview.homepage.as_deref().and_then(extract_url_host);
    }
    preview.license = info
        .license
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty());
    preview.tap = info
        .tap
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty());
    preview.dependencies = info
        .dependencies
        .into_iter()
        .map(|d| sanitize_terminal_text(d.trim()))
        .filter(|d| !d.is_empty())
        .collect();
    preview.caveats = info
        .caveats
        .as_deref()
        .map(|c| sanitize_multiline(c.trim()))
        .filter(|s| !s.trim().is_empty());

    preview.metadata_note = if info.disabled {
        Some(
            pick_for(
                loc,
                "警告：该软件包已在 Homebrew 中标记为禁用 (disabled)",
                "Warning: this package is marked disabled in Homebrew",
            )
            .to_string(),
        )
    } else if info.deprecated {
        Some(
            pick_for(
                loc,
                "提示：该软件包已在 Homebrew 中标记为已弃用 (deprecated)",
                "Notice: this package is marked deprecated in Homebrew",
            )
            .to_string(),
        )
    } else {
        None
    };
}

/// 构造安装前预检预览；非离线且本机存在 Homebrew 时实时补齐许可证、依赖与 Caveats。
pub fn fetch_discover_install_preview(
    item: &DiscoverItem,
    offline: bool,
    loc: Locale,
) -> DiscoverInstallPreview {
    let mut preview = build_base_install_preview(item, loc);
    let Some((token, is_cask)) = resolve_brew_target(item) else {
        return preview;
    };

    if offline {
        preview.metadata_note = Some(
            pick_for(
                loc,
                "当前处于离线模式，已生成本地安装命令与 Brewfile 声明",
                "Offline mode active — showing local install command and Brewfile entry",
            )
            .to_string(),
        );
        return preview;
    }

    if find_brew().is_none() {
        preview.metadata_note = Some(
            pick_for(
                loc,
                "未检测到 Homebrew，已生成离线安装命令与 Brewfile 声明",
                "Homebrew not found — showing offline install command and Brewfile entry",
            )
            .to_string(),
        );
        return preview;
    }

    match inspect_brew_package_info(&token, is_cask) {
        Ok(info) => merge_brew_package_info(&mut preview, info, loc),
        Err(err) => {
            let clean_err = sanitize_terminal_text(err.trim());
            preview.brew_metadata_loaded = false;
            preview.metadata_note = Some(match loc {
                Locale::ZhHans => {
                    format!("未能读取 Homebrew 实时详情（{clean_err}），已保留基础安装预览")
                }
                Locale::En => {
                    format!("Could not load live Homebrew info ({clean_err}); showing base preview")
                }
            });
        }
    }
    preview
}

/// 将 `DiscoverInstallPreview` 渲染为可一键复制的结构化 Markdown 预检报告。
pub fn format_discover_preview_markdown(preview: &DiscoverInstallPreview, loc: Locale) -> String {
    let name = sanitize_terminal_text(preview.name.trim());
    let heading = if name.is_empty() {
        sanitize_terminal_text(preview.item_id.trim())
    } else {
        name
    };
    let mut lines = vec![format!("# {heading}")];

    let source_label = sanitize_terminal_text(preview.source_label.trim());
    if !source_label.is_empty() {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "来源", "Source"),
            source_label
        ));
    }
    let version = sanitize_terminal_text(preview.version.trim());
    if !version.is_empty() {
        lines.push(format!(
            "- **{}**: `{}`",
            pick_for(loc, "版本", "Version"),
            version
        ));
    }
    if let Some(tap) = preview
        .tap
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty())
    {
        lines.push(format!("- **Tap**: `{tap}`"));
    }
    if let Some(license) = preview
        .license
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty())
    {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "许可证", "License"),
            license
        ));
    }
    if let Some(host) = preview
        .download_host
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty())
    {
        lines.push(format!(
            "- **{}**: `{}`",
            pick_for(loc, "下载域名", "Download Host"),
            host
        ));
    }
    if let Some(homepage) = preview.homepage.as_deref().and_then(sanitize_http_url) {
        lines.push(format!(
            "- **{}**: {}",
            pick_for(loc, "官方主页", "Homepage"),
            homepage
        ));
    }
    if let Some(note) = preview
        .metadata_note
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty())
    {
        lines.push(format!("- **{}**: {}", pick_for(loc, "说明", "Note"), note));
    }

    if let Some(cmd) = preview
        .install_command
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty())
    {
        lines.push(String::new());
        lines.push(format!(
            "## {}",
            pick_for(loc, "安装命令", "Install Command")
        ));
        lines.push(format!("```sh\n{cmd}\n```"));
    }

    if let Some(bf) = preview
        .brewfile_line
        .as_deref()
        .map(|s| sanitize_terminal_text(s.trim()))
        .filter(|s| !s.is_empty())
    {
        lines.push(String::new());
        lines.push("## Brewfile".to_string());
        lines.push(format!("```ruby\n{bf}\n```"));
    }

    if !preview.dependencies.is_empty() {
        let deps = preview
            .dependencies
            .iter()
            .map(|d| sanitize_terminal_text(d.trim()))
            .filter(|d| !d.is_empty())
            .map(|d| format!("`{d}`"))
            .collect::<Vec<_>>()
            .join(", ");
        if !deps.is_empty() {
            lines.push(String::new());
            lines.push(format!(
                "## {} ({})",
                pick_for(loc, "直接依赖", "Dependencies"),
                preview.dependencies.len()
            ));
            lines.push(deps);
        }
    }

    if let Some(caveats) = preview
        .caveats
        .as_deref()
        .map(|c| sanitize_multiline(c.trim()))
        .filter(|c| !c.is_empty())
    {
        let fence = if caveats.contains("```") {
            "````"
        } else {
            "```"
        };
        lines.push(String::new());
        lines.push("## Caveats".to_string());
        lines.push(format!("{fence}text\n{caveats}\n{fence}"));
    }

    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discover::DiscoverSource;

    fn make_item(
        source: DiscoverSource,
        id: &str,
        name: &str,
        badge: Option<&str>,
        homepage: Option<&str>,
        download_url: Option<&str>,
    ) -> DiscoverItem {
        DiscoverItem {
            id: id.into(),
            source,
            name: name.into(),
            desc: "Test description".into(),
            version: "1.2.3".into(),
            badge: badge.map(str::to_string),
            stars: None,
            homepage: homepage.map(str::to_string),
            download_url: download_url.map(str::to_string),
            installed: false,
        }
    }

    #[test]
    fn base_preview_builds_cask_formula_github_and_custom_variants() {
        let cask = make_item(
            DiscoverSource::Cask,
            "ghostty",
            "Ghostty",
            Some("Cask"),
            Some("https://ghostty.org/"),
            Some("https://release.files.ghostty.org/1.0/Ghostty.dmg"),
        );
        let cask_prev = build_base_install_preview(&cask, Locale::En);
        assert_eq!(cask_prev.source_label, "Cask Apps");
        assert_eq!(
            cask_prev.install_command.as_deref(),
            Some("brew install --cask ghostty")
        );
        assert_eq!(cask_prev.brewfile_line.as_deref(), Some("cask \"ghostty\""));
        assert_eq!(
            cask_prev.download_host.as_deref(),
            Some("release.files.ghostty.org")
        );
        assert_eq!(cask_prev.homepage.as_deref(), Some("https://ghostty.org/"));

        let formula = make_item(
            DiscoverSource::Formula,
            "oven-sh/bun/bun",
            "bun",
            Some("brew CLI"),
            Some("https://bun.sh:443/docs?ref=app"),
            None,
        );
        let formula_prev = build_base_install_preview(&formula, Locale::ZhHans);
        assert_eq!(formula_prev.source_label, "CLI 工具");
        assert_eq!(
            formula_prev.install_command.as_deref(),
            Some("brew install oven-sh/bun/bun")
        );
        assert_eq!(
            formula_prev.brewfile_line.as_deref(),
            Some("brew \"oven-sh/bun/bun\"")
        );
        assert_eq!(formula_prev.download_host.as_deref(), Some("bun.sh"));

        let github = make_item(
            DiscoverSource::GitHub,
            "Jiabinone/AppCycle",
            "Jiabinone/AppCycle",
            Some("Rust"),
            Some("https://github.com/Jiabinone/AppCycle"),
            None,
        );
        let gh_prev = build_base_install_preview(&github, Locale::En);
        assert_eq!(gh_prev.install_command, None);
        assert_eq!(gh_prev.brewfile_line, None);
        assert_eq!(gh_prev.download_host.as_deref(), Some("github.com"));
        assert!(gh_prev.metadata_note.is_some());

        let custom_cask = make_item(
            DiscoverSource::Custom,
            "ghostty",
            "Ghostty",
            Some("cask: ghostty"),
            Some("https://ghostty.org"),
            Some("https://ghostty.org"),
        );
        let custom_cask_prev = build_base_install_preview(&custom_cask, Locale::En);
        assert_eq!(
            custom_cask_prev.install_command.as_deref(),
            Some("brew install --cask ghostty")
        );
        assert_eq!(
            custom_cask_prev.brewfile_line.as_deref(),
            Some("cask \"ghostty\"")
        );

        let custom_url = make_item(
            DiscoverSource::Custom,
            "AppCycle",
            "AppCycle",
            None,
            Some("https://github.com/Jiabinone/AppCycle"),
            Some("https://dl.example.com:8443/AppCycle.dmg"),
        );
        let custom_url_prev = build_base_install_preview(&custom_url, Locale::ZhHans);
        assert_eq!(custom_url_prev.install_command, None);
        assert_eq!(custom_url_prev.brewfile_line, None);
        assert_eq!(
            custom_url_prev.download_host.as_deref(),
            Some("dl.example.com")
        );
        assert!(custom_url_prev.metadata_note.is_some());
    }

    #[test]
    fn base_preview_rejects_unsafe_tokens_and_non_http_urls() {
        for bad in [
            "-rf",
            "--force",
            "foo;rm",
            "../evil",
            "bad token",
            "BadUpper",
        ] {
            let cask = make_item(
                DiscoverSource::Cask,
                bad,
                "Evil",
                None,
                Some("javascript:alert(1)"),
                Some("file:///etc/passwd"),
            );
            let prev = build_base_install_preview(&cask, Locale::En);
            assert_eq!(prev.install_command, None, "must block cask {bad}");
            assert_eq!(prev.brewfile_line, None, "must block brewfile {bad}");
            assert_eq!(prev.homepage, None);
            assert_eq!(prev.download_host, None);
            assert!(prev.metadata_note.is_some());
        }

        for bad_formula in ["", "-v", "foo;id", "a..b", "/abs", "a//b", "foo\nbar"] {
            let formula = make_item(
                DiscoverSource::Formula,
                bad_formula,
                "EvilCli",
                None,
                None,
                None,
            );
            let prev = build_base_install_preview(&formula, Locale::ZhHans);
            assert_eq!(
                prev.install_command, None,
                "must block formula {bad_formula}"
            );
            assert_eq!(prev.brewfile_line, None);
            assert!(prev.metadata_note.is_some());
        }
    }

    #[test]
    fn fetch_preview_degrades_gracefully_in_offline_mode() {
        let cask = make_item(
            DiscoverSource::Cask,
            "ghostty",
            "Ghostty",
            Some("Cask"),
            Some("https://ghostty.org"),
            None,
        );
        let prev = fetch_discover_install_preview(&cask, true, Locale::ZhHans);
        assert!(!prev.brew_metadata_loaded);
        assert_eq!(
            prev.install_command.as_deref(),
            Some("brew install --cask ghostty")
        );
        assert_eq!(prev.brewfile_line.as_deref(), Some("cask \"ghostty\""));
        let note = prev.metadata_note.as_deref().unwrap_or("");
        assert!(note.contains("离线"), "unexpected note: {note}");
    }

    #[test]
    fn merge_brew_package_info_populates_metadata_and_sanitizes_fields() {
        let formula = make_item(
            DiscoverSource::Formula,
            "ripgrep",
            "ripgrep",
            Some("brew CLI"),
            None,
            None,
        );
        let mut preview = build_base_install_preview(&formula, Locale::En);
        let info = BrewPackageInfo {
            name: "ripgrep".into(),
            full_name: "ripgrep".into(),
            is_cask: false,
            version: "14.1.1".into(),
            installed_versions: vec![],
            pinned: false,
            desc: Some("Fast search".into()),
            homepage: Some("https://github.com/BurntSushi/ripgrep".into()),
            license: Some("MIT\x1b[31m".into()),
            tap: Some("homebrew/core".into()),
            dependencies: vec!["pcre2".into(), "  ".into(), "zlib".into()],
            caveats: Some("  Run `rg` \x1b[33mnow  ".into()),
            deprecated: true,
            disabled: false,
        };
        merge_brew_package_info(&mut preview, info, Locale::En);
        assert!(preview.brew_metadata_loaded);
        assert_eq!(preview.license.as_deref(), Some("MIT"));
        assert_eq!(preview.tap.as_deref(), Some("homebrew/core"));
        assert_eq!(preview.dependencies, vec!["pcre2", "zlib"]);
        assert_eq!(preview.caveats.as_deref(), Some("Run `rg` now"));
        assert_eq!(preview.download_host.as_deref(), Some("github.com"));
        assert!(
            preview
                .metadata_note
                .as_deref()
                .is_some_and(|n| n.contains("deprecated"))
        );
    }

    #[test]
    fn format_markdown_renders_structured_report_and_sanitizes_control_chars() {
        let preview = DiscoverInstallPreview {
            item_id: "ripgrep".into(),
            name: "ripgrep\x1b[31m".into(),
            source_label: "CLI Tools".into(),
            version: "14.1.1".into(),
            install_command: Some("brew install ripgrep".into()),
            brewfile_line: Some("brew \"ripgrep\"".into()),
            homepage: Some("https://github.com/BurntSushi/ripgrep".into()),
            download_host: Some("github.com".into()),
            license: Some("MIT OR Unlicense".into()),
            tap: Some("homebrew/core".into()),
            dependencies: vec!["pcre2".into(), "zlib".into()],
            caveats: Some("Add to PATH\n```\necho hi\n```".into()),
            brew_metadata_loaded: true,
            metadata_note: None,
        };
        let md = format_discover_preview_markdown(&preview, Locale::En);
        assert!(!md.contains('\x1b'));
        assert!(md.contains("# ripgrep"));
        assert!(md.contains("brew install ripgrep"));
        assert!(md.contains("brew \"ripgrep\""));
        assert!(md.contains("MIT OR Unlicense"));
        assert!(md.contains("homebrew/core"));
        assert!(md.contains("`pcre2`, `zlib`"));
        assert!(md.contains("````text"));
        assert!(md.contains("Add to PATH"));
    }
}
