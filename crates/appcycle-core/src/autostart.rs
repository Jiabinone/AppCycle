use std::path::PathBuf;
use std::process::Command;

use plist::{Dictionary, Value};

use crate::fs_utils::home_dir;

pub const LOGIN_AGENT_LABEL: &str = "com.appcycle.desktop.login";

pub fn login_agent_plist_path() -> Option<PathBuf> {
    Some(home_dir()?.join(format!("Library/LaunchAgents/{}.plist", LOGIN_AGENT_LABEL)))
}

fn target_executable_path() -> String {
    let installed = PathBuf::from("/Applications/AppCycle.app/Contents/MacOS/AppCycle");
    if installed.is_file() {
        return installed.to_string_lossy().to_string();
    }
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "/Applications/AppCycle.app/Contents/MacOS/AppCycle".into())
}

/// 生成标准 macOS Login LaunchAgent XML plist 内容（经 `plist` 库严格转义防 XML 注入）。
pub fn build_login_agent_plist(exe_path: &str) -> String {
    let mut dict = Dictionary::new();
    dict.insert("Label".into(), Value::String(LOGIN_AGENT_LABEL.into()));
    dict.insert(
        "ProgramArguments".into(),
        Value::Array(vec![Value::String(exe_path.to_string())]),
    );
    dict.insert("RunAtLoad".into(), Value::Boolean(true));
    dict.insert("ProcessType".into(), Value::String("Interactive".into()));
    let mut buf = Vec::new();
    if Value::Dictionary(dict).to_writer_xml(&mut buf).is_ok()
        && let Ok(xml) = String::from_utf8(buf)
    {
        return xml;
    }
    String::new()
}

/// 读取当前磁盘上是否已开启登录自启动。
pub fn is_login_autostart_enabled() -> bool {
    login_agent_plist_path().is_some_and(|p| p.is_file())
}

/// 开启或关闭「登录 macOS 时自动启动」。
pub fn set_login_autostart(enable: bool) -> Result<(), String> {
    let path = login_agent_plist_path().ok_or_else(|| {
        crate::i18n::pick("无法定位用户主目录", "Unable to locate user home directory").to_string()
    })?;
    if enable {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "{}: {}",
                    crate::i18n::pick(
                        "创建 LaunchAgents 目录失败",
                        "Failed to create LaunchAgents directory"
                    ),
                    e
                )
            })?;
        }
        let exe = target_executable_path();
        let xml = build_login_agent_plist(&exe);
        if xml.is_empty() {
            return Err(crate::i18n::pick(
                "序列化登录自启动 plist 失败",
                "Failed to serialize login item plist",
            )
            .into());
        }
        crate::fs_utils::write_file_atomic_nofollow(&path, xml.as_bytes(), 0o644).map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick(
                    "写入登录自启动 plist 失败",
                    "Failed to write login item plist"
                ),
                e
            )
        })?;
        let _ = Command::new("/bin/launchctl")
            .args(["load", "-w"])
            .arg(&path)
            .output();
        Ok(())
    } else {
        if path.exists() {
            let _ = Command::new("/bin/launchctl")
                .args(["unload", "-w"])
                .arg(&path)
                .output();
            std::fs::remove_file(&path).map_err(|e| {
                format!(
                    "{}: {}",
                    crate::i18n::pick(
                        "移除登录自启动 plist 失败",
                        "Failed to remove login item plist"
                    ),
                    e
                )
            })?;
        }
        Ok(())
    }
}
