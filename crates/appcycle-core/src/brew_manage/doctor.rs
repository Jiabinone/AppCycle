//! Homebrew `brew doctor` 健康诊断执行、Warning 结构化解析与 Markdown 报告生成。

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::console_log::{append_console_block, append_console_log};
use crate::homebrew::find_brew;
use crate::i18n::{Locale, pick, pick_for};
use crate::plist_safe::sanitize_terminal_text;

const BREW_DOCTOR_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrewDoctorCategory {
    UnlinkedKeg,
    BrokenSymlink,
    PathOrder,
    XcodeClt,
    StaleCacheOrDep,
    General,
}

impl BrewDoctorCategory {
    pub fn label(self, loc: Locale) -> &'static str {
        match self {
            Self::UnlinkedKeg => pick_for(loc, "未链接 Keg", "Unlinked Keg"),
            Self::BrokenSymlink => pick_for(loc, "失效符号链接", "Broken Symlink"),
            Self::PathOrder => pick_for(loc, "PATH 顺序", "PATH Order"),
            Self::XcodeClt => pick_for(loc, "Xcode / CLT", "Xcode / CLT"),
            Self::StaleCacheOrDep => pick_for(loc, "陈旧缓存 / 依赖", "Stale Cache / Dep"),
            Self::General => pick_for(loc, "常规告警", "General"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrewDoctorWarning {
    pub category: BrewDoctorCategory,
    pub title: String,
    pub detail: String,
    pub suggested_cmd: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrewDoctorReport {
    pub healthy: bool,
    pub warnings: Vec<BrewDoctorWarning>,
    pub raw_output: String,
}

fn sanitize_output_block(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .lines()
        .map(|line| sanitize_terminal_text(line.trim_end()))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn contains_upper_path_token(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| tok == "PATH")
}

fn classify_warning(title: &str, detail: &str) -> BrewDoctorCategory {
    let combined = format!("{title}\n{detail}");
    let low = combined.to_ascii_lowercase();

    if low.contains("unlinked keg") || (low.contains("unlinked") && low.contains("cellar")) {
        return BrewDoctorCategory::UnlinkedKeg;
    }
    if low.contains("broken symlink")
        || low.contains("dangling symlink")
        || (low.contains("symlink") && (low.contains("broken") || low.contains("dead")))
    {
        return BrewDoctorCategory::BrokenSymlink;
    }
    if contains_upper_path_token(&combined)
        || low.contains("in your path")
        || low.contains("your path")
        || low.contains("occurs before")
        || low.contains("path order")
    {
        return BrewDoctorCategory::PathOrder;
    }
    if low.contains("xcode")
        || low.contains("command line tools")
        || low.contains("(clt)")
        || low.contains("xcode-select")
    {
        return BrewDoctorCategory::XcodeClt;
    }
    if low.contains("stale")
        || low.contains("cache")
        || low.contains("outdated")
        || low.contains("deprecated")
        || low.contains("disabled")
        || low.contains("orphan")
        || low.contains("autoremove")
        || low.contains("brew cleanup")
        || low.contains("prunable")
    {
        return BrewDoctorCategory::StaleCacheOrDep;
    }
    BrewDoctorCategory::General
}

fn is_safe_suggested_cmd(cmd: &str) -> bool {
    let rest = if let Some(r) = cmd.strip_prefix("brew ") {
        r
    } else if let Some(r) = cmd.strip_prefix("xcode-select ") {
        r
    } else if let Some(r) = cmd.strip_prefix("sudo xcode-select ") {
        r
    } else {
        return false;
    };
    if rest.trim().is_empty() {
        return false;
    }
    !cmd.contains(';')
        && !cmd.contains("&&")
        && !cmd.contains("||")
        && !cmd.contains('|')
        && !cmd.contains("$(")
        && !cmd.contains('`')
        && !cmd.contains('<')
        && !cmd.contains('>')
}

fn extract_suggested_cmd(detail: &str) -> Option<String> {
    for line in detail.lines() {
        let cleaned = line.trim().trim_matches('`').trim();
        if is_safe_suggested_cmd(cleaned) {
            return Some(cleaned.to_string());
        }
    }
    None
}

fn finalize_warning(title_raw: String, mut body_lines: Vec<String>) -> BrewDoctorWarning {
    while body_lines.first().is_some_and(|l| l.trim().is_empty()) {
        body_lines.remove(0);
    }
    while body_lines.last().is_some_and(|l| l.trim().is_empty()) {
        body_lines.pop();
    }

    let title = if title_raw.trim().is_empty() {
        if let Some(idx) = body_lines.iter().position(|l| !l.trim().is_empty()) {
            body_lines.remove(idx).trim().to_string()
        } else {
            "Homebrew Warning".to_string()
        }
    } else {
        title_raw.trim().to_string()
    };

    while body_lines.first().is_some_and(|l| l.trim().is_empty()) {
        body_lines.remove(0);
    }
    let detail = body_lines.join("\n").trim().to_string();
    let category = classify_warning(&title, &detail);
    let suggested_cmd = extract_suggested_cmd(&detail);

    BrewDoctorWarning {
        category,
        title,
        detail,
        suggested_cmd,
    }
}

fn strip_warning_prefix(trimmed: &str) -> Option<&str> {
    let prefix = trimmed.get(..8)?;
    if prefix.eq_ignore_ascii_case("warning:") {
        Some(trimmed[8..].trim())
    } else {
        None
    }
}

/// 解析 `brew doctor` 的 stdout/stderr 输出为结构化诊断报告。
pub fn parse_brew_doctor_output(stdout: &str, stderr: &str, success: bool) -> BrewDoctorReport {
    let clean_out = sanitize_output_block(stdout);
    let clean_err = sanitize_output_block(stderr);
    let raw_output = match (clean_out.is_empty(), clean_err.is_empty()) {
        (true, true) => String::new(),
        (false, true) => clean_out,
        (true, false) => clean_err,
        (false, false) => format!("{clean_out}\n{clean_err}"),
    };

    let mut warnings = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;

    for line in raw_output.lines() {
        let trimmed = line.trim();
        if let Some(title_part) = strip_warning_prefix(trimmed) {
            if let Some((prev_title, prev_body)) = current.take() {
                warnings.push(finalize_warning(prev_title, prev_body));
            }
            current = Some((title_part.to_string(), Vec::new()));
        } else if let Some((_, ref mut body)) = current {
            body.push(line.trim_end().to_string());
        }
    }

    if let Some((prev_title, prev_body)) = current.take() {
        warnings.push(finalize_warning(prev_title, prev_body));
    }

    let has_ready = raw_output
        .to_ascii_lowercase()
        .contains("your system is ready to brew.");
    let healthy = warnings.is_empty() && (success || has_ready);

    BrewDoctorReport {
        healthy,
        warnings,
        raw_output,
    }
}

fn read_pipe_thread(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut reader) = pipe {
            let _ = reader.read_to_end(&mut buf);
        }
        buf
    })
}

/// 调用本机 `brew doctor` 执行环境健康检查并解析为结构化报告。
/// 注意：`brew doctor` 存在告警时退出码为 1，不视为调用失败。
pub fn run_brew_doctor() -> Result<BrewDoctorReport, String> {
    let brew = find_brew()
        .ok_or_else(|| pick("未检测到 Homebrew", "Homebrew not detected").to_string())?;
    append_console_log("Brew", "$ brew doctor", false);

    let mut child = Command::new(brew)
        .arg("doctor")
        .env("NO_COLOR", "1")
        .env("HOMEBREW_COLOR", "0")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            format!(
                "{}: {}",
                pick("启动 brew doctor 失败", "Failed to start brew doctor"),
                e
            )
        })?;

    let out_handle = read_pipe_thread(child.stdout.take());
    let err_handle = read_pipe_thread(child.stderr.take());

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if started.elapsed() >= BREW_DOCTOR_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    let msg = pick(
                        "brew doctor 执行超时（超过 60 秒）",
                        "brew doctor timed out after 60s",
                    )
                    .to_string();
                    append_console_log("Brew", &msg, true);
                    return Err(msg);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_handle.join();
                let _ = err_handle.join();
                return Err(format!(
                    "{}: {}",
                    pick(
                        "等待 brew doctor 失败",
                        "Failed while waiting for brew doctor"
                    ),
                    e
                ));
            }
        }
    };

    let stdout_bytes = out_handle.join().unwrap_or_default();
    let stderr_bytes = err_handle.join().unwrap_or_default();
    let stdout = String::from_utf8_lossy(&stdout_bytes);
    let stderr = String::from_utf8_lossy(&stderr_bytes);

    let report = parse_brew_doctor_output(&stdout, &stderr, status.success());

    if report.healthy {
        append_console_log("Brew", "brew doctor: Ready to brew (0 warnings)", false);
    } else if !report.warnings.is_empty() {
        let summary = format!("brew doctor: {} warning(s)", report.warnings.len());
        append_console_log("Brew", &summary, true);
        let titles: Vec<String> = report
            .warnings
            .iter()
            .enumerate()
            .map(|(i, w)| format!("{}. [{}] {}", i + 1, w.category.label(Locale::En), w.title))
            .collect();
        append_console_block("Brew", &titles.join("\n"), true);
    } else {
        let msg = format!("brew doctor exited with status {:?}", status.code());
        append_console_log("Brew", &msg, true);
        if !report.raw_output.is_empty() {
            append_console_block("Brew", &report.raw_output, true);
        }
    }

    Ok(report)
}

/// 将 `BrewDoctorReport` 格式化为可读的双语 Markdown 诊断单。
pub fn format_brew_doctor_markdown(report: &BrewDoctorReport, loc: Locale) -> String {
    let mut lines = vec![format!(
        "# {}",
        pick_for(
            loc,
            "Homebrew Doctor 环境健康诊断报告",
            "Homebrew Doctor Health Report"
        )
    )];

    let status_val = if report.healthy {
        pick_for(loc, "环境健康 · Ready to brew", "Healthy · Ready to brew").to_string()
    } else if !report.warnings.is_empty() {
        match loc {
            Locale::ZhHans => format!("发现 {} 项环境告警", report.warnings.len()),
            Locale::En => {
                let noun = if report.warnings.len() == 1 {
                    "warning"
                } else {
                    "warnings"
                };
                format!("{} {} found", report.warnings.len(), noun)
            }
        }
    } else {
        pick_for(
            loc,
            "检测到异常输出（请查看原始输出）",
            "Non-zero status detected (see raw output)",
        )
        .to_string()
    };

    lines.push(format!(
        "- **{}**: {}",
        pick_for(loc, "诊断结论", "Status"),
        status_val
    ));

    if report.healthy && report.warnings.is_empty() {
        lines.push(String::new());
        lines.push(
            pick_for(
                loc,
                "系统 Homebrew 环境状态正常，未发现配置或依赖隐患。",
                "Your system is ready to brew. No configuration or dependency warnings found.",
            )
            .to_string(),
        );
    } else if !report.warnings.is_empty() {
        for (idx, w) in report.warnings.iter().enumerate() {
            lines.push(String::new());
            lines.push(format!(
                "## {}. [{}] {}",
                idx + 1,
                w.category.label(loc),
                sanitize_terminal_text(&w.title)
            ));
            let clean_detail = sanitize_output_block(&w.detail);
            if !clean_detail.is_empty() {
                lines.push(String::new());
                lines.push(clean_detail);
            }
            if let Some(ref cmd) = w.suggested_cmd {
                lines.push(String::new());
                lines.push(format!(
                    "- **{}**: `{}`",
                    pick_for(loc, "建议修复命令", "Suggested Command"),
                    sanitize_terminal_text(cmd)
                ));
            }
        }
    } else if !report.raw_output.trim().is_empty() {
        lines.push(String::new());
        lines.push(format!("## {}", pick_for(loc, "原始输出", "Raw Output")));
        lines.push(String::new());
        lines.push("```text".to_string());
        lines.push(sanitize_output_block(&report.raw_output));
        lines.push("```".to_string());
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_healthy_ready_to_brew_output() {
        let report = parse_brew_doctor_output("Your system is ready to brew.\n", "", true);
        assert!(report.healthy);
        assert!(report.warnings.is_empty());
        assert_eq!(report.raw_output, "Your system is ready to brew.");

        // 即使进程返回非 0，只要包含 Ready to brew 且无 Warning 段也判定健康
        let report_alt = parse_brew_doctor_output("", "Your system is ready to brew.\n", false);
        assert!(report_alt.healthy);
        assert!(report_alt.warnings.is_empty());
    }

    #[test]
    fn parse_nonzero_without_warnings_or_ready_is_unhealthy() {
        let report = parse_brew_doctor_output("", "Error: Permission denied", false);
        assert!(!report.healthy);
        assert!(report.warnings.is_empty());
        assert!(report.raw_output.contains("Permission denied"));
    }

    #[test]
    fn parse_multiple_warnings_and_classify_categories() {
        let stderr = "\
Please note that these warnings are just used to help the Homebrew maintainers
with debugging if you file an issue. If everything you use Homebrew for is
working fine: please don't worry or file an issue; just ignore this. Thanks!

Warning: You have unlinked kegs in your Cellar.
Leaving kegs unlinked can lead to build-trouble and cause formulae that depend on
those kegs to fail to run properly once built.
  brew link node

Warning: Broken symlinks were found. Remove them with `brew cleanup`:
  /opt/homebrew/bin/dead-link
  `brew cleanup`

Warning: /usr/local/bin occurs before /opt/homebrew/bin in your PATH.
This means that system-provided programs will be used instead of those
provided by Homebrew.

Warning: Your Command Line Tools (CLT) does not support macOS 15.
Update them from Software Update in the App Store or run:
  xcode-select --install

Warning: Some installed formulae are deprecated or disabled.
You should find replacements for the following formulae:
  openssl@1.1
  brew cleanup --prune=all
";

        let report = parse_brew_doctor_output("", stderr, false);
        assert!(!report.healthy);
        assert_eq!(report.warnings.len(), 5);

        assert_eq!(report.warnings[0].category, BrewDoctorCategory::UnlinkedKeg);
        assert_eq!(
            report.warnings[0].title,
            "You have unlinked kegs in your Cellar."
        );
        assert_eq!(
            report.warnings[0].suggested_cmd.as_deref(),
            Some("brew link node")
        );

        assert_eq!(
            report.warnings[1].category,
            BrewDoctorCategory::BrokenSymlink
        );
        assert_eq!(
            report.warnings[1].suggested_cmd.as_deref(),
            Some("brew cleanup")
        );

        assert_eq!(report.warnings[2].category, BrewDoctorCategory::PathOrder);
        assert_eq!(report.warnings[2].suggested_cmd, None);

        assert_eq!(report.warnings[3].category, BrewDoctorCategory::XcodeClt);
        assert_eq!(
            report.warnings[3].suggested_cmd.as_deref(),
            Some("xcode-select --install")
        );

        assert_eq!(
            report.warnings[4].category,
            BrewDoctorCategory::StaleCacheOrDep
        );
        assert_eq!(
            report.warnings[4].suggested_cmd.as_deref(),
            Some("brew cleanup --prune=all")
        );
    }

    #[test]
    fn suggested_cmd_extraction_enforces_whitelist_and_safety() {
        let stderr = "\
Warning: Custom warning with unsafe or plain text lines.
Please check your /path/to/filepath configuration manually.
  rm -rf /opt/homebrew
  sudo rm -rf /Library/Developer/CommandLineTools
  brew doctor; rm -rf ~
  brew link foo && echo pwned
  `brew link --overwrite foo`

Warning: Xcode needs attention.
  `sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer`
";
        let report = parse_brew_doctor_output("", stderr, false);
        assert_eq!(report.warnings.len(), 2);
        // "filepath" 小写单词不应误判为 PATH 顺序
        assert_eq!(report.warnings[0].category, BrewDoctorCategory::General);
        assert_eq!(
            report.warnings[0].suggested_cmd.as_deref(),
            Some("brew link --overwrite foo")
        );
        assert_eq!(report.warnings[1].category, BrewDoctorCategory::XcodeClt);
        assert_eq!(
            report.warnings[1].suggested_cmd.as_deref(),
            Some("sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer")
        );

        let no_cmd = "\
Warning: Plain informational warning.
Consider checking your setup manually.
brew
";
        let r2 = parse_brew_doctor_output("", no_cmd, false);
        assert_eq!(r2.warnings[0].suggested_cmd, None);
    }

    #[test]
    fn format_markdown_renders_bilingual_healthy_and_warning_reports() {
        let healthy = parse_brew_doctor_output("Your system is ready to brew.\n", "", true);
        let md_zh = format_brew_doctor_markdown(&healthy, Locale::ZhHans);
        let md_en = format_brew_doctor_markdown(&healthy, Locale::En);
        assert!(md_zh.contains("环境健康 · Ready to brew"));
        assert!(md_en.contains("Healthy · Ready to brew"));

        let warn_stderr = "\
Warning: You have unlinked kegs in your Cellar.
Run the following command:
  `brew link python@3.12`
";
        let unhealthy = parse_brew_doctor_output("", warn_stderr, false);
        let w_zh = format_brew_doctor_markdown(&unhealthy, Locale::ZhHans);
        let w_en = format_brew_doctor_markdown(&unhealthy, Locale::En);
        assert!(w_zh.contains("发现 1 项环境告警"));
        assert!(w_zh.contains("[未链接 Keg]"));
        assert!(w_zh.contains("建议修复命令"));
        assert!(w_zh.contains("`brew link python@3.12`"));

        assert!(w_en.contains("1 warning found"));
        assert!(w_en.contains("[Unlinked Keg]"));
        assert!(w_en.contains("Suggested Command"));
        assert!(w_en.contains("`brew link python@3.12`"));
    }

    #[test]
    fn ansi_sequences_are_stripped_from_parsed_report() {
        let raw =
            "\x1b[33mWarning:\x1b[0m Broken symlinks were found.\n  \x1b[1m`brew cleanup`\x1b[0m\n";
        let report = parse_brew_doctor_output("", raw, false);
        assert_eq!(report.warnings.len(), 1);
        assert!(!report.raw_output.contains('\x1b'));
        assert_eq!(report.warnings[0].title, "Broken symlinks were found.");
        assert_eq!(
            report.warnings[0].suggested_cmd.as_deref(),
            Some("brew cleanup")
        );
    }
}
