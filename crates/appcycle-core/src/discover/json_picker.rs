use std::path::PathBuf;
use std::process::Command;

use crate::fs_utils::escape_applescript_string;
use crate::i18n::pick;

pub fn pick_import_json_path() -> Option<PathBuf> {
    pick_import_json_with_prompt(pick(
        "选择要导入的自定义源 JSON 文件",
        "Choose custom sources JSON file to import",
    ))
}

pub fn pick_export_json_path(default_name: &str) -> Option<PathBuf> {
    let prompt = pick("导出自定义源 JSON", "Export custom sources JSON");
    pick_export_json_with_prompt(default_name, prompt)
}

pub fn pick_import_json_with_prompt(prompt: &str) -> Option<PathBuf> {
    pick_json_file(&import_script(prompt))
}

pub fn pick_export_json_with_prompt(default_name: &str, prompt: &str) -> Option<PathBuf> {
    pick_json_file(&export_script(default_name, prompt))
}

fn import_script(prompt: &str) -> String {
    format!(
        r#"POSIX path of (choose file of type {{"json", "public.json"}} with prompt "{}")"#,
        escape_applescript_string(prompt)
    )
}

fn export_script(default_name: &str, prompt: &str) -> String {
    format!(
        r#"POSIX path of (choose file name default name "{}" with prompt "{}")"#,
        escape_applescript_string(default_name),
        escape_applescript_string(prompt)
    )
}

fn pick_json_file(script: &str) -> Option<PathBuf> {
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    selected_path(&out.stdout)
}

fn selected_path(stdout: &[u8]) -> Option<PathBuf> {
    // 只去掉 osascript 输出的行尾，文件名本身的空格不能被裁掉。
    let raw = std::str::from_utf8(stdout).ok()?;
    let path = raw
        .strip_suffix("\r\n")
        .or_else(|| raw.strip_suffix('\n'))
        .unwrap_or(raw);
    if !path.starts_with('/') || path.contains(['\r', '\n', '\0']) {
        return None;
    }
    Some(PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_picker_escapes_prompt_and_suggested_name() {
        let open = import_script("Load \"A\"\nC:\\folder");
        assert!(open.contains(r#"of type {"json", "public.json"}"#));
        assert!(open.contains(r#"with prompt "Load \"A\"C:\\folder""#));
        let save = export_script("A\"B\\C.json", "备份\r配置");
        assert!(save.contains(r#"default name "A\"B\\C.json""#));
        assert!(save.contains(r#"with prompt "备份配置""#));
        assert!(!save.contains("custom sources"));
    }

    #[test]
    fn chooser_preserves_exact_paths_and_rejects_ambiguous_output() {
        for ending in ["", "\n", "\r\n"] {
            let bytes = format!("/tmp/配置 文件.json {ending}");
            let path = selected_path(bytes.as_bytes()).expect("absolute path");
            assert_eq!(path, PathBuf::from("/tmp/配置 文件.json "));
        }
        for data in ["", "\n", "relative.json", "/tmp/a\0b", "/tmp/a\n/tmp/b\n"] {
            assert!(selected_path(data.as_bytes()).is_none());
        }
        assert!(selected_path(b"/tmp/\xff.json\n").is_none());
    }
}
