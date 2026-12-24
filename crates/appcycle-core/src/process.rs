use std::path::Path;
use std::process::Command;

use crate::fs_utils::escape_applescript_string;

/// 通过 AppleScript 优雅退出正在运行的 macOS 应用（优先按 Bundle ID）。
pub fn quit_app(bundle_id: &str, app_name: &str) -> Result<(), String> {
    let script = if !bundle_id.is_empty() {
        format!(
            "tell application id \"{}\" to quit",
            escape_applescript_string(bundle_id)
        )
    } else {
        format!(
            "tell application \"{}\" to quit",
            escape_applescript_string(app_name)
        )
    };
    let out = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&script)
        .output()
        .map_err(|e| format!("调用 osascript 失败: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "应用未响应退出请求".into()
        } else {
            err
        })
    }
}

/// 将普通字面量路径转义为 POSIX Extended Regex 字面量，防止 `.`、`+`、`(`、`)` 等字符在 `pkill -f` 中误匹配。
pub fn escape_regex_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        if matches!(
            ch,
            '.' | '^' | '$' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// 构造 `pkill -f` 使用的前缀锚定正则（防止匹配到命令行参数含该路径的无关进程）。
pub fn build_app_pkill_pattern(app_path: &str) -> String {
    let needle = format!("{}/Contents/", app_path.trim_end_matches('/'));
    format!("^{}", escape_regex_literal(&needle))
}

/// 强制终止 `.app` 对应的所有运行中进程。
pub fn force_quit_app(app_path: &str) -> Result<(), String> {
    let pattern = build_app_pkill_pattern(app_path);
    let out = Command::new("/usr/bin/pkill")
        .args(["-9", "-f", "--", &pattern])
        .output()
        .map_err(|e| format!("调用 pkill 失败: {}", e))?;
    if out.status.success() || out.status.code() == Some(1) {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(err)
    }
}

/// 读取 `.app` 真实 `codesign` 签名开发者与公证摘要（按需调用，避免全量启动变慢）。
pub fn inspect_codesign(app_path: &Path) -> Option<String> {
    let out = Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=2", "--"])
        .arg(app_path)
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    for line in stderr.lines() {
        if let Some(rest) = line.strip_prefix("Authority=") {
            return Some(rest.trim().to_string());
        }
    }
    if stderr.contains("Signature=adhoc") {
        return Some("Ad-hoc 本地签名".into());
    }
    None
}

/// 复制文本到 macOS 剪贴板（pbcopy）。
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("无法调用 pbcopy: {}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| format!("写入剪贴板失败: {}", e))?;
    }
    let status = child
        .wait()
        .map_err(|e| format!("等待 pbcopy 失败: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err("复制到剪贴板失败".into())
    }
}

/// 从 macOS 剪贴板读取文本（pbpaste）。
pub fn read_from_clipboard() -> Option<String> {
    let out = Command::new("/usr/bin/pbpaste").output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}
