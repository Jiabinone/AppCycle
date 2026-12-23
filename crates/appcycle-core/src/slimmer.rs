use std::path::Path;
use std::process::Command;

use crate::fs_utils::{dir_size_bounded, expand_home};
use crate::trash::is_protected_path;

/// 对 Universal 二进制应用执行 `lipo -thin arm64` 瘦身，剥离冗余的 `x86_64` 分片。
/// 安全策略：
/// 1. 严格拒绝受保护系统路径与含 `..` 的路径；
/// 2. 仅处理当前主机为 Apple Silicon (`aarch64`) 的场景；
/// 3. 对每个同时包含 `arm64` 与 `x86_64` 的 Mach-O 文件，先写入临时副本并验证成功再原子替换；
/// 4. 瘦身完成后必须重签 Ad-hoc 签名以保证 macOS 可正常启动（注意：会丢失原厂 Developer ID、公证及部分 entitlements，需调用方二次确认）。
pub fn slim_universal_app(app_path_str: &str) -> Result<u64, String> {
    if !cfg!(target_arch = "aarch64") {
        return Err("仅支持在 Apple Silicon (ARM64) Mac 上执行瘦身".into());
    }
    let app_path = expand_home(app_path_str);
    if is_protected_path(&app_path) {
        return Err("受系统保护的应用，禁止瘦身".into());
    }
    if !app_path.is_dir() {
        return Err(format!("应用路径不存在：{}", app_path.display()));
    }

    let before_bytes = dir_size_bounded(&app_path, 50_000);
    let contents = app_path.join("Contents");
    if !contents.is_dir() {
        return Err("无效的 .app 结构（缺少 Contents 目录）".into());
    }

    let mut thinned_count = 0usize;
    for entry in walkdir::WalkDir::new(&contents)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if meta.file_type().is_symlink() || meta.len() < 32 * 1024 {
            continue;
        }
        if !is_macho_universal(path) {
            continue;
        }
        let tmp_path = path.with_extension("appcycle_thin_tmp");
        let out = Command::new("lipo")
            .arg(path)
            .args(["-thin", "arm64", "-output"])
            .arg(&tmp_path)
            .output()
            .map_err(|e| format!("调用 lipo 失败: {}", e))?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&tmp_path);
            continue;
        }
        // 保留可执行权限后原子替换
        let _ = std::fs::set_permissions(&tmp_path, meta.permissions());
        if std::fs::rename(&tmp_path, path).is_ok() {
            thinned_count += 1;
        } else {
            let _ = std::fs::remove_file(&tmp_path);
        }
    }

    if thinned_count == 0 {
        return Err("未找到可瘦身的 Universal (arm64 + x86_64) Mach-O 二进制".into());
    }

    // 瘦身后重新进行本地 Ad-hoc 签名，防止 macOS Gatekeeper 提示签名损坏
    let _ = Command::new("codesign")
        .args(["--force", "--deep", "--sign", "-"])
        .arg(&app_path)
        .output();

    let after_bytes = dir_size_bounded(&app_path, 50_000);
    Ok(before_bytes.saturating_sub(after_bytes))
}

fn is_macho_universal(path: &Path) -> bool {
    let Ok(out) = Command::new("lipo").arg("-info").arg(path).output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.contains("are:") && text.contains("arm64") && text.contains("x86_64")
}

/// 综合评估 `.app` 的代码签名与 Gatekeeper 公证状态。
pub fn audit_app_signature(app_path: &Path) -> String {
    let verify = Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app_path)
        .output();
    let Ok(v_out) = verify else {
        return "无法调用 codesign".into();
    };
    if !v_out.status.success() {
        return "签名异常或已损坏".into();
    }

    let info = Command::new("codesign")
        .args(["-dv", "--verbose=2"])
        .arg(app_path)
        .output();
    let mut authority = None;
    let mut is_adhoc = false;
    if let Ok(i_out) = info {
        let stderr = String::from_utf8_lossy(&i_out.stderr);
        for line in stderr.lines() {
            if let Some(rest) = line.strip_prefix("Authority=") {
                authority = Some(rest.trim().to_string());
                break;
            }
        }
        is_adhoc = stderr.contains("Signature=adhoc");
    }

    if is_adhoc {
        return "本地 Ad-hoc 签名（无公证）".into();
    }

    let spctl = Command::new("spctl")
        .args(["--assess", "--type", "execute"])
        .arg(app_path)
        .output();
    let notarized = spctl.map(|o| o.status.success()).unwrap_or(false);
    match (authority, notarized) {
        (Some(auth), true) => format!("已公证 · {}", auth),
        (Some(auth), false) => format!("已签名（未通过 Gatekeeper）· {}", auth),
        (None, true) => "已通过 Gatekeeper 校验".into(),
        (None, false) => "已签名（未知发行者）".into(),
    }
}
