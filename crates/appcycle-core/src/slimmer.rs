pub mod batch;
pub mod inspect;

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::fs_utils::{dir_size_bounded, expand_home};
use crate::trash::is_protected_path;

const FAT_MAGIC: u32 = 0xCAFE_BABE;
const FAT_CIGAM: u32 = 0xBEBA_FECA;
const FAT_MAGIC_64: u32 = 0xCAFE_BABF;
const FAT_CIGAM_64: u32 = 0xBFBA_FECA;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;
const CPU_TYPE_ARM64: u32 = 0x0100_000C;
const MAX_FAT_ARCH: usize = 64;
const FAT_HEADER_READ_LIMIT: usize = 4096;
const MIN_SLIM_BINARY_BYTES: u64 = 32 * 1024;

/// 瘦身前 Universal 二进制空间预估结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlimEstimate {
    pub binary_count: usize,
    pub total_universal_bytes: u64,
    pub estimated_reclaim_bytes: u64,
    pub blocked_reason: Option<String>,
}

fn read_u32(slice: &[u8], offset: usize, little_endian: bool) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let bytes: [u8; 4] = slice.get(offset..end)?.try_into().ok()?;
    Some(if little_endian {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    })
}

fn read_u64(slice: &[u8], offset: usize, little_endian: bool) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let bytes: [u8; 8] = slice.get(offset..end)?.try_into().ok()?;
    Some(if little_endian {
        u64::from_le_bytes(bytes)
    } else {
        u64::from_be_bytes(bytes)
    })
}

/// 纯 Rust 解析 Mach-O Universal Fat32 / Fat64 头，计算预计可释放的非 `arm64` 字节数。
pub fn parse_fat_macho_reclaim_bytes(header: &[u8], file_size: u64) -> Option<u64> {
    let magic_bytes: [u8; 4] = header.get(0..4)?.try_into().ok()?;
    let magic = u32::from_be_bytes(magic_bytes);
    let (is_64, little_endian) = match magic {
        FAT_MAGIC => (false, false),
        FAT_CIGAM => (false, true),
        FAT_MAGIC_64 => (true, false),
        FAT_CIGAM_64 => (true, true),
        _ => return None,
    };

    let nfat_arch = read_u32(header, 4, little_endian)? as usize;
    if !(2..=MAX_FAT_ARCH).contains(&nfat_arch) {
        return None;
    }

    let entry_size = if is_64 { 32usize } else { 20usize };
    let table_bytes = nfat_arch.checked_mul(entry_size)?;
    let header_end = 8usize.checked_add(table_bytes)?;
    if header.len() < header_end || file_size < header_end as u64 {
        return None;
    }

    let mut has_arm64 = false;
    let mut has_x86_64 = false;
    let mut arm64_slice_size = 0u64;
    let mut non_arm64_sum = 0u64;

    for idx in 0..nfat_arch {
        let base = 8usize.checked_add(idx.checked_mul(entry_size)?)?;
        let cputype = read_u32(header, base, little_endian)?;
        let cpusubtype = read_u32(header, base.checked_add(4)?, little_endian)?;
        let (offset, size) = if is_64 {
            (
                read_u64(header, base.checked_add(8)?, little_endian)?,
                read_u64(header, base.checked_add(16)?, little_endian)?,
            )
        } else {
            (
                u64::from(read_u32(header, base.checked_add(8)?, little_endian)?),
                u64::from(read_u32(header, base.checked_add(12)?, little_endian)?),
            )
        };

        if size == 0 || offset < header_end as u64 {
            return None;
        }
        let slice_end = offset.checked_add(size)?;
        if slice_end > file_size {
            return None;
        }

        if cputype == CPU_TYPE_ARM64 {
            has_arm64 = true;
            // 优先保留纯 arm64 分片（subtype 基础值 0），避免被 arm64e 分片覆盖
            if arm64_slice_size == 0 || (cpusubtype & 0x00FF_FFFF) == 0 {
                arm64_slice_size = size;
            }
        } else {
            if cputype == CPU_TYPE_X86_64 {
                has_x86_64 = true;
            }
            non_arm64_sum = non_arm64_sum.checked_add(size)?;
        }
    }

    if !has_arm64 || !has_x86_64 || arm64_slice_size == 0 {
        return None;
    }

    let raw_reclaim = file_size.saturating_sub(arm64_slice_size);
    Some(raw_reclaim.min(non_arm64_sum))
}

/// 仅读取文件头最多 4 KB，判断是否为同时包含 `arm64` 与 `x86_64` 的 Universal Mach-O，
/// 返回 `(file_size_bytes, estimated_reclaim_bytes)`。
pub fn inspect_universal_macho_slice_bytes(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let file_size = meta.len();
    if file_size < 48 {
        return None;
    }

    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; FAT_HEADER_READ_LIMIT];
    let mut filled = 0usize;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled = filled.saturating_add(n),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }

    parse_fat_macho_reclaim_bytes(&buf[..filled], file_size).map(|reclaim| (file_size, reclaim))
}

fn validate_slim_app_path(app_path_str: &str) -> Result<PathBuf, String> {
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
    if !app_path.join("Contents").is_dir() {
        return Err(crate::i18n::pick(
            "无效的 .app 结构（缺少 Contents 目录）",
            "Invalid .app bundle structure (missing Contents directory)",
        )
        .into());
    }
    Ok(app_path)
}

fn check_slim_block_reason(app_path: &Path) -> Option<String> {
    if app_path.join("Contents/_MASReceipt/receipt").exists() {
        return Some(
            crate::i18n::pick(
                "Mac App Store 应用禁止瘦身，以免破坏商店收据与沙盒签名",
                "Mac App Store apps cannot be thinned to avoid breaking store receipts and sandbox signatures",
            )
            .into(),
        );
    }
    if has_app_sandbox_entitlement(app_path) {
        return Some(
            crate::i18n::pick(
                "沙盒应用禁止瘦身，以免丢失 App Sandbox 隔离保护",
                "Sandboxed apps cannot be thinned to preserve App Sandbox protection",
            )
            .into(),
        );
    }
    None
}

/// 预估 `.app` 瘦身可释放空间，并在不破坏文件的前提下执行前置安全与拦截检查。
pub fn estimate_universal_slim(app_path_str: &str) -> Result<SlimEstimate, String> {
    let app_path = validate_slim_app_path(app_path_str)?;
    if let Some(reason) = check_slim_block_reason(&app_path) {
        return Ok(SlimEstimate {
            binary_count: 0,
            total_universal_bytes: 0,
            estimated_reclaim_bytes: 0,
            blocked_reason: Some(reason),
        });
    }

    let contents = app_path.join("Contents");
    let mut binary_count = 0usize;
    let mut total_universal_bytes = 0u64;
    let mut estimated_reclaim_bytes = 0u64;

    for entry in walkdir::WalkDir::new(&contents)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() || meta.len() < MIN_SLIM_BINARY_BYTES {
            continue;
        }
        if let Some((file_size, reclaim)) = inspect_universal_macho_slice_bytes(path) {
            binary_count = binary_count.saturating_add(1);
            total_universal_bytes = total_universal_bytes.saturating_add(file_size);
            estimated_reclaim_bytes = estimated_reclaim_bytes.saturating_add(reclaim);
        }
    }

    Ok(SlimEstimate {
        binary_count,
        total_universal_bytes,
        estimated_reclaim_bytes,
        blocked_reason: None,
    })
}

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
    let app_path = validate_slim_app_path(app_path_str)?;
    if let Some(reason) = check_slim_block_reason(&app_path) {
        return Err(reason);
    }

    let before_bytes = dir_size_bounded(&app_path, 50_000);
    let contents = app_path.join("Contents");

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
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() || meta.len() < MIN_SLIM_BINARY_BYTES {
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
                return Err(rollback_backup_err(
                    &detail,
                    "无法创建回滚临时路径",
                    "unable to create rollback temp path",
                    &backup_app,
                ));
            };
            let Ok(restore_path) =
                crate::update_verify::unique_sibling_path(&app_path, "appcycle_slim_restore")
            else {
                return Err(rollback_backup_err(
                    &detail,
                    "无法创建恢复临时路径",
                    "unable to create restore temp path",
                    &backup_app,
                ));
            };
            let restore_ok = Command::new("/usr/bin/ditto")
                .arg(&backup_app)
                .arg(&restore_path)
                .status()
                .is_ok_and(|s| s.success());
            if !restore_ok {
                return Err(rollback_backup_err(
                    &detail,
                    "且自动恢复未完成",
                    "and automatic restore did not complete",
                    &backup_app,
                ));
            }
            if std::fs::rename(&app_path, &failed_path).is_err() {
                let _ = std::fs::remove_dir_all(&restore_path);
                return Err(rollback_backup_err(
                    &detail,
                    "无法移开受损应用",
                    "unable to move damaged app aside",
                    &backup_app,
                ));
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
            return Err(rollback_backup_err(
                &detail,
                "回滚切换未完成",
                "rollback swap did not complete",
                &backup_app,
            ));
        }
    }

    let after_bytes = dir_size_bounded(&app_path, 50_000);
    Ok(before_bytes.saturating_sub(after_bytes))
}

fn rollback_backup_err(detail: &str, zh_msg: &str, en_msg: &str, backup_app: &Path) -> String {
    match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => format!(
            "瘦身后重签失败（{}），{}；原始备份已保留于：{}",
            detail,
            zh_msg,
            backup_app.display()
        ),
        crate::i18n::Locale::En => format!(
            "Re-signing failed after thinning ({}); {}. Original backup preserved at: {}",
            detail,
            en_msg,
            backup_app.display()
        ),
    }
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
    inspect_universal_macho_slice_bytes(path).is_some()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const TEST_CPU_TYPE_X86_64: u32 = 0x0100_0007;
    const TEST_CPU_TYPE_ARM64: u32 = 0x0100_000C;

    fn build_fat_header(
        magic: u32,
        is_64: bool,
        little_endian: bool,
        entries: &[(u32, u32, u64, u64)],
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(8 + entries.len() * if is_64 { 32 } else { 20 });
        buf.extend_from_slice(&magic.to_be_bytes());
        let push_u32 = |b: &mut Vec<u8>, v: u32| {
            b.extend_from_slice(&if little_endian {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            });
        };
        let push_u64 = |b: &mut Vec<u8>, v: u64| {
            b.extend_from_slice(&if little_endian {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            });
        };
        push_u32(&mut buf, entries.len() as u32);
        for &(cputype, cpusubtype, offset, size) in entries {
            push_u32(&mut buf, cputype);
            push_u32(&mut buf, cpusubtype);
            if is_64 {
                push_u64(&mut buf, offset);
                push_u64(&mut buf, size);
                push_u32(&mut buf, 14);
                push_u32(&mut buf, 0);
            } else {
                push_u32(&mut buf, offset as u32);
                push_u32(&mut buf, size as u32);
                push_u32(&mut buf, 14);
            }
        }
        buf
    }

    #[test]
    fn parses_fat32_be_and_le_reclaim_bytes() {
        let header_be = build_fat_header(
            0xCAFE_BABE,
            false,
            false,
            &[
                (TEST_CPU_TYPE_X86_64, 3, 16_384, 60_000),
                (TEST_CPU_TYPE_ARM64, 0, 81_920, 40_000),
            ],
        );
        assert_eq!(
            parse_fat_macho_reclaim_bytes(&header_be, 121_920),
            Some(60_000)
        );

        let header_le = build_fat_header(
            0xBEBA_FECA,
            false,
            true,
            &[
                (TEST_CPU_TYPE_ARM64, 0, 16_384, 50_000),
                (TEST_CPU_TYPE_X86_64, 3, 81_920, 75_000),
            ],
        );
        assert_eq!(
            parse_fat_macho_reclaim_bytes(&header_le, 156_920),
            Some(75_000)
        );
    }

    #[test]
    fn parses_fat64_be_and_le_reclaim_bytes() {
        let header_be = build_fat_header(
            0xCAFE_BABF,
            true,
            false,
            &[
                (TEST_CPU_TYPE_ARM64, 0, 16_384, 120_000),
                (TEST_CPU_TYPE_X86_64, 3, 147_456, 95_000),
            ],
        );
        assert_eq!(
            parse_fat_macho_reclaim_bytes(&header_be, 242_456),
            Some(95_000)
        );

        let header_le = build_fat_header(
            0xBFBA_FECA,
            true,
            true,
            &[
                (TEST_CPU_TYPE_X86_64, 3, 16_384, 88_000),
                (TEST_CPU_TYPE_ARM64, 0, 114_688, 100_000),
            ],
        );
        assert_eq!(
            parse_fat_macho_reclaim_bytes(&header_le, 214_688),
            Some(88_000)
        );
    }

    #[test]
    fn rejects_single_arch_non_macho_truncated_and_oversized_nfat() {
        let single = build_fat_header(
            0xCAFE_BABE,
            false,
            false,
            &[(TEST_CPU_TYPE_ARM64, 0, 16_384, 40_000)],
        );
        assert_eq!(parse_fat_macho_reclaim_bytes(&single, 56_384), None);

        let arm_only = build_fat_header(
            0xCAFE_BABE,
            false,
            false,
            &[
                (TEST_CPU_TYPE_ARM64, 0, 16_384, 40_000),
                (TEST_CPU_TYPE_ARM64, 2, 65_536, 40_000),
            ],
        );
        assert_eq!(parse_fat_macho_reclaim_bytes(&arm_only, 105_536), None);

        let thin_macho = [0xCF, 0xFA, 0xED, 0xFE, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(parse_fat_macho_reclaim_bytes(&thin_macho, 65_536), None);

        let mut java_class = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 55];
        java_class.resize(2048, 0x11);
        assert_eq!(parse_fat_macho_reclaim_bytes(&java_class, 2048), None);

        let full = build_fat_header(
            0xCAFE_BABE,
            false,
            false,
            &[
                (TEST_CPU_TYPE_X86_64, 3, 16_384, 60_000),
                (TEST_CPU_TYPE_ARM64, 0, 81_920, 40_000),
            ],
        );
        assert_eq!(parse_fat_macho_reclaim_bytes(&full[..24], 121_920), None);

        let mut evil = vec![0xCA, 0xFE, 0xBA, 0xBE];
        evil.extend_from_slice(&65u32.to_be_bytes());
        evil.resize(4096, 0);
        assert_eq!(parse_fat_macho_reclaim_bytes(&evil, 10_000_000), None);
        assert_eq!(parse_fat_macho_reclaim_bytes(&full, 90_000), None);
    }

    #[test]
    fn estimates_temp_app_and_detects_mas_receipt_block() {
        let dir =
            crate::update_verify::create_secure_temp_dir("appcycle-slim-test").expect("temp dir");
        let app_dir = dir.join("Demo.app");
        let macos_dir = app_dir.join("Contents/MacOS");
        std::fs::create_dir_all(&macos_dir).expect("mkdir");

        let bin_path = macos_dir.join("Demo");
        let hdr = build_fat_header(
            0xCAFE_BABE,
            false,
            false,
            &[
                (TEST_CPU_TYPE_ARM64, 0, 16_384, 32_768),
                (TEST_CPU_TYPE_X86_64, 3, 49_152, 40_960),
            ],
        );
        let file_len = 90_112usize;
        let mut file_bytes = vec![0u8; file_len];
        file_bytes[..hdr.len()].copy_from_slice(&hdr);
        let mut f = std::fs::File::create(&bin_path).expect("create bin");
        f.write_all(&file_bytes).expect("write bin");
        drop(f);

        let small_path = macos_dir.join("SmallHelper");
        let mut small_bytes = vec![0u8; 4096];
        small_bytes[..hdr.len()].copy_from_slice(&hdr);
        std::fs::write(&small_path, &small_bytes).expect("write small");

        let est = estimate_universal_slim(&app_dir.to_string_lossy()).expect("estimate ok");
        assert_eq!(est.binary_count, 1);
        assert_eq!(est.total_universal_bytes, file_len as u64);
        assert_eq!(est.estimated_reclaim_bytes, 40_960);
        assert_eq!(est.blocked_reason, None);

        let mas_dir = app_dir.join("Contents/_MASReceipt");
        std::fs::create_dir_all(&mas_dir).expect("mas mkdir");
        std::fs::write(mas_dir.join("receipt"), b"dummy-receipt").expect("write receipt");
        let blocked = estimate_universal_slim(&app_dir.to_string_lossy()).expect("blocked ok");
        assert!(blocked.blocked_reason.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
