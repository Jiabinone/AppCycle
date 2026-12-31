//! Homebrew 第三方 Tap 仓库校验/GitHub 推导/安全移出与缓存清理干跑预演。

use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::console_log::{append_console_block, append_console_log};
use crate::homebrew::find_brew;
use crate::i18n::{Locale, current_locale, pick};
use crate::plist_safe::sanitize_terminal_text;

const MAX_CLEANUP_PREVIEW_ENTRIES: usize = 200;
const MAX_TAP_SEGMENT_LEN: usize = 128;

/// `brew cleanup --dry-run --prune=all` 干跑预演解析结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrewCleanupPreview {
    pub entries: Vec<String>,
    pub total_count: usize,
    pub summary_hint: Option<String>,
}

fn is_valid_tap_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg.len() <= MAX_TAP_SEGMENT_LEN
        && seg != "."
        && !seg.starts_with('-')
        && !seg.contains("..")
        && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// 严格校验 `<owner>/<repo>` 两段式 Homebrew Tap 名称合法性。
pub fn is_valid_brew_tap_name(tap: &str) -> bool {
    let mut parts = tap.split('/');
    let (Some(owner), Some(repo), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    is_valid_tap_segment(owner) && is_valid_tap_segment(repo)
}

/// 识别 Homebrew 官方核心 Tap（不区分大小写），用于 UI 只读徽章与防误删保护。
pub fn is_core_official_tap(tap: &str) -> bool {
    matches!(
        tap.trim().to_ascii_lowercase().as_str(),
        "homebrew/core"
            | "homebrew/cask"
            | "homebrew/services"
            | "homebrew/bundle"
            | "homebrew/command-not-found"
    )
}

/// 对合法 Tap 推导对应的 GitHub 仓库主页 URL。
pub fn tap_github_url(tap: &str) -> Option<String> {
    if !is_valid_brew_tap_name(tap) {
        return None;
    }
    let (owner, repo) = tap.split_once('/')?;
    if repo.to_ascii_lowercase().starts_with("homebrew-") {
        Some(format!("https://github.com/{owner}/{repo}"))
    } else {
        Some(format!("https://github.com/{owner}/homebrew-{repo}"))
    }
}

/// 安全移出指定 Homebrew 第三方 Tap（`brew untap -- <tap>`，拒绝非法名称与官方核心 Tap）。
pub fn untap_brew_repo(tap: &str) -> Result<String, String> {
    if !is_valid_brew_tap_name(tap) {
        return Err(match current_locale() {
            Locale::ZhHans => format!("非法的 Homebrew Tap 名称：{}", sanitize_terminal_text(tap)),
            Locale::En => format!("Invalid Homebrew tap name: {}", sanitize_terminal_text(tap)),
        });
    }
    if is_core_official_tap(tap) {
        return Err(match current_locale() {
            Locale::ZhHans => format!("{} 为 Homebrew 官方核心仓库，已保护禁止移出", tap),
            Locale::En => {
                format!(
                    "{} is an official core Homebrew tap and cannot be untapped",
                    tap
                )
            }
        });
    }
    let ok = match current_locale() {
        Locale::ZhHans => format!("已移出 Homebrew Tap {}", tap),
        Locale::En => format!("Untapped Homebrew repo {}", tap),
    };
    let msg = super::run_brew_mutation("Brew", &["untap", "--", tap], &ok)?;
    append_console_log("Brew", &msg, false);
    Ok(msg)
}

/// 解析 `brew cleanup --dry-run` 输出，提取最多前 200 条待清理路径、真实总数与预计释放空间提示。
pub fn parse_brew_cleanup_dry_run(output: &str) -> BrewCleanupPreview {
    let normalized = output.replace("\r\n", "\n").replace('\r', "\n");
    let mut entries = Vec::new();
    let mut total_count = 0usize;
    let mut summary_hint = None;

    for raw_line in normalized.lines() {
        let clean = sanitize_terminal_text(raw_line).trim().to_string();
        if clean.is_empty() {
            continue;
        }
        if let Some(rest) = clean.strip_prefix("Would remove:") {
            let item = rest.trim();
            if !item.is_empty() {
                total_count += 1;
                if entries.len() < MAX_CLEANUP_PREVIEW_ENTRIES {
                    entries.push(item.to_string());
                }
            }
            continue;
        }
        let low = clean.to_ascii_lowercase();
        if (clean.starts_with("==>") || low.starts_with("this operation would free"))
            && low.contains("would free")
        {
            let hint = clean.trim_start_matches("==>").trim();
            if !hint.is_empty() {
                summary_hint = Some(hint.to_string());
            }
        }
    }

    BrewCleanupPreview {
        entries,
        total_count,
        summary_hint,
    }
}

/// 调用 `brew cleanup --dry-run --prune=all` 执行干跑预演，合并解析 stdout/stderr。
pub fn preview_brew_cleanup() -> Result<BrewCleanupPreview, String> {
    let brew = find_brew()
        .ok_or_else(|| pick("未检测到 Homebrew", "Homebrew not detected").to_string())?;
    append_console_log("Brew", "$ brew cleanup --dry-run --prune=all", false);

    let out = Command::new(brew)
        .args(["cleanup", "--dry-run", "--prune=all"])
        .env("NO_COLOR", "1")
        .env("HOMEBREW_COLOR", "0")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
        .map_err(|e| {
            format!(
                "{}: {}",
                pick(
                    "执行 brew cleanup 预演失败",
                    "Failed to run brew cleanup dry-run"
                ),
                e
            )
        })?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let combined = match (stdout.trim().is_empty(), stderr.trim().is_empty()) {
        (true, true) => String::new(),
        (false, true) => stdout.to_string(),
        (true, false) => stderr.to_string(),
        (false, false) => format!("{}\n{}", stdout, stderr),
    };

    if !out.status.success() {
        if !combined.trim().is_empty() {
            append_console_block("Brew", &combined, true);
        }
        let err = combined
            .lines()
            .rev()
            .map(|l| sanitize_terminal_text(l.trim()))
            .find(|l| !l.is_empty())
            .unwrap_or_else(|| {
                pick("缓存清理预演失败", "Cache cleanup dry-run failed").to_string()
            });
        return Err(err);
    }

    let preview = parse_brew_cleanup_dry_run(&combined);
    append_console_log(
        "Brew",
        &format!(
            "brew cleanup --dry-run: {} item(s){}",
            preview.total_count,
            preview
                .summary_hint
                .as_deref()
                .map(|h| format!(" ({h})"))
                .unwrap_or_default()
        ),
        false,
    );
    Ok(preview)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_brew_tap_name_enforces_strict_two_segment_rules() {
        for valid in [
            "homebrew/core",
            "Homebrew/Cask",
            "oven-sh/bun",
            "jiabinone/tap",
            "my_org/homebrew-my.tap_2",
            "user123/repo-name",
        ] {
            assert!(is_valid_brew_tap_name(valid), "expected valid: {valid:?}");
        }

        for invalid in [
            "",
            "ripgrep",
            "owner/",
            "/repo",
            "a/b/c",
            "-owner/repo",
            "owner/-repo",
            "--force/tap",
            "../repo",
            "owner/..",
            "./repo",
            "owner/.",
            "owner/foo..bar",
            " owner/repo",
            "owner/repo ",
            "owner/repo\n",
            "owner/repo\x07",
            "owner/repo@1",
            "owner/repo+x",
            "owner/repo;rm",
        ] {
            assert!(
                !is_valid_brew_tap_name(invalid),
                "expected invalid: {invalid:?}"
            );
        }
    }

    #[test]
    fn core_official_tap_detection_is_case_insensitive() {
        for official in [
            "homebrew/core",
            "Homebrew/Cask",
            "HOMEBREW/SERVICES",
            "homebrew/bundle",
            "Homebrew/Command-Not-Found",
            " homebrew/core ",
        ] {
            assert!(
                is_core_official_tap(official),
                "expected official: {official}"
            );
        }

        for custom in [
            "oven-sh/bun",
            "homebrew/cask-fonts",
            "jiabinone/tap",
            "homebrew/autoupdate",
        ] {
            assert!(!is_core_official_tap(custom), "expected custom: {custom}");
        }
    }

    #[test]
    fn tap_github_url_handles_homebrew_prefix_and_invalid_taps() {
        assert_eq!(
            tap_github_url("homebrew/core").as_deref(),
            Some("https://github.com/homebrew/homebrew-core")
        );
        assert_eq!(
            tap_github_url("oven-sh/bun").as_deref(),
            Some("https://github.com/oven-sh/homebrew-bun")
        );
        assert_eq!(
            tap_github_url("acme/homebrew-tools").as_deref(),
            Some("https://github.com/acme/homebrew-tools")
        );
        assert_eq!(
            tap_github_url("acme/Homebrew-Tools").as_deref(),
            Some("https://github.com/acme/Homebrew-Tools")
        );
        assert_eq!(tap_github_url("invalid"), None);
        assert_eq!(tap_github_url("a/b/c"), None);
        assert_eq!(tap_github_url("-bad/tap"), None);
    }

    #[test]
    fn untap_brew_repo_blocks_invalid_and_core_taps() {
        assert!(untap_brew_repo("").is_err());
        assert!(untap_brew_repo("ripgrep").is_err());
        assert!(untap_brew_repo("a/b/c").is_err());
        assert!(untap_brew_repo("--force").is_err());
        assert!(untap_brew_repo("-bad/tap").is_err());
        assert!(untap_brew_repo("owner/foo..bar").is_err());

        for official in [
            "homebrew/core",
            "Homebrew/Cask",
            "homebrew/services",
            "homebrew/bundle",
            "homebrew/command-not-found",
        ] {
            assert!(
                untap_brew_repo(official).is_err(),
                "expected core tap {official} to be blocked"
            );
        }
    }

    #[test]
    fn parse_brew_cleanup_dry_run_extracts_entries_hint_and_caps_at_200() {
        let sample = "\
Warning: Skipping unlinked keg foo
==> Removing old versions
Would remove: /Users/alice/Library/Caches/Homebrew/downloads/a.tar.gz (12.4MB)
\x1b[32mWould remove:\x1b[0m /opt/homebrew/Cellar/node/20.0.0 (1,200 files, 85MB)
Would remove:   
==> This operation would free approximately 97.4MB of disk space.
";
        let preview = parse_brew_cleanup_dry_run(sample);
        assert_eq!(preview.total_count, 2);
        assert_eq!(
            preview.entries,
            vec![
                "/Users/alice/Library/Caches/Homebrew/downloads/a.tar.gz (12.4MB)",
                "/opt/homebrew/Cellar/node/20.0.0 (1,200 files, 85MB)",
            ]
        );
        assert_eq!(
            preview.summary_hint.as_deref(),
            Some("This operation would free approximately 97.4MB of disk space.")
        );

        let empty = parse_brew_cleanup_dry_run("   \nWarning: nothing to clean\n");
        assert_eq!(empty.total_count, 0);
        assert!(empty.entries.is_empty());
        assert_eq!(empty.summary_hint, None);

        let mut many = String::new();
        for i in 0..235 {
            many.push_str(&format!("Would remove: /tmp/cache/item-{i}.tar.gz\n"));
        }
        many.push_str("==> This operation would free approximately 2.1GB of disk space.\n");
        let capped = parse_brew_cleanup_dry_run(&many);
        assert_eq!(capped.total_count, 235);
        assert_eq!(capped.entries.len(), 200);
        assert_eq!(capped.entries[0], "/tmp/cache/item-0.tar.gz");
        assert_eq!(capped.entries[199], "/tmp/cache/item-199.tar.gz");
        assert_eq!(
            capped.summary_hint.as_deref(),
            Some("This operation would free approximately 2.1GB of disk space.")
        );
    }
}
