use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use crate::fs_utils::home_dir;
use crate::models::ResidualFile;
use crate::residuals::scan_residuals;

#[derive(Clone, Debug)]
pub struct AppRemovalEvent {
    pub app_path: String,
    pub app_name: String,
    pub bundle_id: String,
    pub residuals: Vec<ResidualFile>,
}

impl AppRemovalEvent {
    pub fn total_residual_bytes(&self) -> u64 {
        self.residuals.iter().map(|r| r.size_bytes).sum()
    }
}

/// 轻量快照：记录当前 `/Applications` 与 `~/Applications` 中 `.app` 的 (path -> (name, bundle_id))。
pub fn snapshot_app_paths(apps: &[crate::models::AppEntry]) -> HashMap<String, (String, String)> {
    let mut map = HashMap::new();
    for app in apps {
        if app.path.starts_with("/Applications/")
            || home_dir()
                .map(|h| {
                    app.path
                        .starts_with(&h.join("Applications").to_string_lossy().to_string())
                })
                .unwrap_or(false)
        {
            map.insert(app.path.clone(), (app.name.clone(), app.bundle_id.clone()));
        }
    }
    map
}

/// 对比上次快照与当前磁盘，检测用户是否在 Finder 中手动移走了某个 App（SmartDelete）。
pub fn detect_removed_apps(prev: &HashMap<String, (String, String)>) -> Vec<AppRemovalEvent> {
    let mut removed = Vec::new();
    let mut base_id = 900_000usize;
    for (path_str, (name, bundle_id)) in prev {
        if PathBuf::from(path_str).exists() {
            continue;
        }
        let residuals = scan_residuals(name, bundle_id, base_id);
        base_id += residuals.len() + 1;
        removed.push(AppRemovalEvent {
            app_path: path_str.clone(),
            app_name: name.clone(),
            bundle_id: bundle_id.clone(),
            residuals,
        });
    }
    removed
}

/// 发送一条原生 macOS 系统通知（不依赖额外通知框架或签名 entitlement）。
pub fn send_macos_notification(title: &str, body: &str) {
    let esc_title = crate::fs_utils::escape_applescript_string(title);
    let esc_body = crate::fs_utils::escape_applescript_string(body);
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        esc_body, esc_title
    );
    let _ = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&script)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}
