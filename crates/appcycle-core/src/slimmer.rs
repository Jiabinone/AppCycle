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
        return Err(crate::i18n::pick(
            "仅支持在 Apple Silicon (ARM64) Mac 上执行瘦身",
            "Binary thinning is only supported on Apple Silicon (ARM64) Macs",
        )
        .into());
    }
    let app_path = expand_home(app_path_str);
    let root_meta =
        std::fs::symlink_metadata(&app_path).map_err(|_| match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("应用路径不存在：{}", app_path.display()),
            crate::i18n::Locale::En => format!("App path does not exist: {}", app_path.display()),
        })?;
    if root_meta.file_type().is_symlink() {
        return Err(crate::i18n::pick(
            "拒绝瘦身符号链接应用",
            "Refusing to thin symbolic link app",
        )
        .into());
    }
    if is_protected_path(&app_path) {
        return Err(crate::i18n::pick(
            "受系统保护的应用，禁止瘦身",
            "System-protected apps cannot be thinned",
        )
        .into());
    }
    if !root_meta.is_dir() {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("应用路径不是目录：{}", app_path.display()),
            crate::i18n::Locale::En => {
                format!("App path is not a directory: {}", app_path.display())
            }
        });
    }
    if app_path.join("Contents/_MASReceipt/receipt").exists() {
        return Err(crate::i18n::pick(
            "Mac App Store 应用禁止瘦身，以免破坏商店收据与沙盒签名",
            "Mac App Store apps cannot be thinned to avoid breaking store receipts and sandbox signatures",
        )
        .into());
    }
    if has_app_sandbox_entitlement(&app_path) {
        return Err(crate::i18n::pick(
            "沙盒应用禁止瘦身，以免丢失 App Sandbox 隔离保护",
            "Sandboxed apps cannot be thinned to preserve App Sandbox protection",
        )
        .into());
    }

    let before_bytes = dir_size_bounded(&app_path, 50_000);
    let contents = app_path.join("Contents");
    if !contents.is_dir() {
        return Err(crate::i18n::pick(
            "无效的 .app 结构（缺少 Contents 目录）",
            "Invalid .app bundle structure (missing Contents directory)",
        )
        .into());
    }

    // 瘦身前完整备份 .app，确保重签或中途失败时可原子回滚
    let backup_dir = crate::update_verify::create_secure_temp_dir("appcycle-slim-backup")?;
    let backup_app = backup_dir.join("backup.app");
    let backup_out = Command::new("/usr/bin/ditto")
        .arg(&app_path)
        .arg(&backup_app)
        .output()
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("创建瘦身前备份失败", "Failed to create pre-thinning backup"),
                e
            )
        })?;
    if !backup_out.status.success() {
        let _ = std::fs::remove_dir_all(&backup_dir);
        return Err(crate::i18n::pick(
            "创建瘦身前备份失败，已中止瘦身",
            "Failed to create pre-thinning backup; thinning aborted",
        )
        .into());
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
        let tmp_path = crate::update_verify::unique_sibling_path(path, "appcycle_thin_tmp")
            .inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&backup_dir);
            })?;
        let out = Command::new("/usr/bin/lipo")
            .arg(path)
            .args(["-thin", "arm64", "-output"])
            .arg(&tmp_path)
            .output()
            .map_err(|e| {
                let _ = std::fs::remove_dir_all(&backup_dir);
                format!(
                    "{}: {}",
                    crate::i18n::pick("调用 lipo 失败", "Failed to run lipo"),
                    e
                )
            })?;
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
        let _ = std::fs::remove_dir_all(&backup_dir);
        return Err(crate::i18n::pick(
            "未找到可瘦身的 Universal (arm64 + x86_64) Mach-O 二进制",
            "No Universal (arm64 + x86_64) Mach-O binaries found to thin",
        )
        .into());
    }

    // 瘦身后保留元数据与 Hardened Runtime 重签，失败立即从备份回滚
    let resign = Command::new("/usr/bin/codesign")
        .args([
            "--force",
            "--deep",
            "--preserve-metadata=entitlements,flags,runtime",
            "--options",
            "runtime",
            "--sign",
            "-",
        ])
        .arg(&app_path)
        .output();
    match resign {
        Ok(out) if out.status.success() => {
            let _ = std::fs::remove_dir_all(&backup_dir);
        }
        other => {
            let detail = match other {
                Ok(out) => String::from_utf8_lossy(&out.stderr).trim().to_string(),
                Err(e) => e.to_string(),
            };
            // 安全三步交换回滚：使用唯一兄弟路径，绝不删除固定路径或先删原包
            let Ok(failed_path) =
                crate::update_verify::unique_sibling_path(&app_path, "appcycle_slim_failed")
            else {
                return Err(match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => format!(
                        "瘦身后重签失败（{}），无法创建回滚临时路径；原始备份已保留于：{}",
                        detail,
                        backup_app.display()
                    ),
                    crate::i18n::Locale::En => format!(
                        "Re-signing failed after thinning ({}); unable to create rollback temp path. Original backup preserved at: {}",
                        detail,
                        backup_app.display()
                    ),
                });
            };
            let Ok(restore_path) =
                crate::update_verify::unique_sibling_path(&app_path, "appcycle_slim_restore")
            else {
                return Err(match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => format!(
                        "瘦身后重签失败（{}），无法创建恢复临时路径；原始备份已保留于：{}",
                        detail,
                        backup_app.display()
                    ),
                    crate::i18n::Locale::En => format!(
                        "Re-signing failed after thinning ({}); unable to create restore temp path. Original backup preserved at: {}",
                        detail,
                        backup_app.display()
                    ),
                });
            };
            let restore_ok = Command::new("/usr/bin/ditto")
                .arg(&backup_app)
                .arg(&restore_path)
                .status()
                .is_ok_and(|s| s.success());
            if !restore_ok {
                return Err(match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => format!(
                        "瘦身后重签失败（{}），且自动恢复未完成；原始备份已保留于：{}",
                        detail,
                        backup_app.display()
                    ),
                    crate::i18n::Locale::En => format!(
                        "Re-signing failed after thinning ({}), and automatic restore did not complete. Original backup preserved at: {}",
                        detail,
                        backup_app.display()
                    ),
                });
            }
            if std::fs::rename(&app_path, &failed_path).is_err() {
                let _ = std::fs::remove_dir_all(&restore_path);
                return Err(match crate::i18n::current_locale() {
                    crate::i18n::Locale::ZhHans => format!(
                        "瘦身后重签失败（{}），无法移开受损应用；原始备份已保留于：{}",
                        detail,
                        backup_app.display()
                    ),
                    crate::i18n::Locale::En => format!(
                        "Re-signing failed after thinning ({}); unable to move damaged app aside. Original backup preserved at: {}",
                        detail,
                        backup_app.display()
                    ),
                });
            }
            if std::fs::rename(&restore_path, &app_path).is_ok() {
                let _ = std::fs::remove_dir_all(&failed_path);
                let _ = std::fs::remove_dir_all(&backup_dir);
                return Err(if detail.is_empty() {
                    crate::i18n::pick(
                        "瘦身后重签失败，已自动回滚原应用",
                        "Re-signing failed after thinning; original app restored automatically",
                    )
                    .into()
                } else {
                    match crate::i18n::current_locale() {
                        crate::i18n::Locale::ZhHans => {
                            format!("瘦身后重签失败（已自动回滚原应用）：{}", detail)
                        }
                        crate::i18n::Locale::En => format!(
                            "Re-signing failed after thinning (original app restored): {}",
                            detail
                        ),
                    }
                });
            }
            // 恢复 rename 失败时尽力把原位复原，同时保留备份
            let _ = std::fs::rename(&failed_path, &app_path);
            let _ = std::fs::remove_dir_all(&restore_path);
            return Err(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => format!(
                    "瘦身后重签失败（{}），回滚切换未完成；原始备份已保留于：{}",
                    detail,
                    backup_app.display()
                ),
                crate::i18n::Locale::En => format!(
                    "Re-signing failed after thinning ({}); rollback swap did not complete. Original backup preserved at: {}",
                    detail,
                    backup_app.display()
                ),
            });
        }
    }

    let after_bytes = dir_size_bounded(&app_path, 50_000);
    Ok(before_bytes.saturating_sub(after_bytes))
}

fn has_app_sandbox_entitlement(app_path: &Path) -> bool {
    let Ok(out) = Command::new("/usr/bin/codesign")
        .args(["-d", "--entitlements", "-"])
        .arg(app_path)
        .output()
    else {
        return false;
    };
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    text.contains("com.apple.security.app-sandbox")
}

fn is_macho_universal(path: &Path) -> bool {
    let Ok(out) = Command::new("/usr/bin/lipo")
        .arg("-info")
        .arg(path)
        .output()
    else {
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
    let verify = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app_path)
        .output();
    let Ok(v_out) = verify else {
        return crate::i18n::pick("无法调用 codesign", "Unable to run codesign").into();
    };
    if !v_out.status.success() {
        return crate::i18n::pick("签名异常或已损坏", "Invalid or damaged signature").into();
    }

    let info = Command::new("/usr/bin/codesign")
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
        return crate::i18n::pick(
            "本地 Ad-hoc 签名（无公证）",
            "Local Ad-hoc Signature (Not Notarized)",
        )
        .into();
    }

    let spctl = Command::new("/usr/sbin/spctl")
        .args(["--assess", "--type", "execute"])
        .arg(app_path)
        .output();
    let notarized = spctl.map(|o| o.status.success()).unwrap_or(false);
    match (authority, notarized) {
        (Some(auth), true) => format!("{} · {}", crate::i18n::pick("已公证", "Notarized"), auth),
        (Some(auth), false) => format!(
            "{} · {}",
            crate::i18n::pick(
                "已签名（未通过 Gatekeeper）",
                "Signed (Gatekeeper rejected)"
            ),
            auth
        ),
        (None, true) => {
            crate::i18n::pick("已通过 Gatekeeper 校验", "Passed Gatekeeper verification").into()
        }
        (None, false) => {
            crate::i18n::pick("已签名（未知发行者）", "Signed (Unknown issuer)").into()
        }
    }
}
