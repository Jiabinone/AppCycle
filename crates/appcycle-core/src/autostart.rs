use std::path::PathBuf;
use std::process::Command;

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

/// 生成标准 macOS Login LaunchAgent XML plist 内容。
pub fn build_login_agent_plist(exe_path: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#,
        label = LOGIN_AGENT_LABEL,
        exe = exe_path
    )
}

/// 读取当前磁盘上是否已开启登录自启动。
pub fn is_login_autostart_enabled() -> bool {
    login_agent_plist_path().is_some_and(|p| p.is_file())
}

/// 开启或关闭「登录 macOS 时自动启动」。
pub fn set_login_autostart(enable: bool) -> Result<(), String> {
    let path = login_agent_plist_path().ok_or_else(|| "无法定位用户主目录".to_string())?;
    if enable {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("创建 LaunchAgents 目录失败: {}", e))?;
        }
        let exe = target_executable_path();
        let xml = build_login_agent_plist(&exe);
        std::fs::write(&path, xml).map_err(|e| format!("写入登录自启动 plist 失败: {}", e))?;
        let _ = Command::new("launchctl")
            .args(["load", "-w"])
            .arg(&path)
            .output();
        Ok(())
    } else {
        if path.exists() {
            let _ = Command::new("launchctl")
                .args(["unload", "-w"])
                .arg(&path)
                .output();
            std::fs::remove_file(&path).map_err(|e| format!("移除登录自启动 plist 失败: {}", e))?;
        }
        Ok(())
    }
}
