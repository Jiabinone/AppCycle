use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, VerifyingKey};

static SECURE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// 更新包下载上限（2 GiB）。
pub const MAX_UPDATE_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// `.zip` 解压后总字节上限（4 GiB，防 ZIP 炸弹）。
pub const MAX_ZIP_UNCOMPRESSED_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// `.zip` 解压条目数上限（超限直接中止，不再静默截断漏算）。
pub const MAX_ZIP_ENTRIES: usize = 100_000;
/// Ed25519 整包内存验签大小上限（512 MiB，防 OOM）。
pub const MAX_ED25519_VERIFY_BYTES: u64 = 512 * 1024 * 1024;

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(not(target_os = "macos"))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

/// 排他创建权限为 `0700` 的临时目录（避免可预测目录名抢占或复用已存在目录/软链）。
pub fn create_secure_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for _ in 0..8 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SECURE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = base.join(format!("{}-{}-{}-{}", prefix, pid, nanos, seq));
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700);
        match builder.create(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("创建安全临时目录失败: {}", e)),
        }
    }
    Err("创建安全临时目录重试次数耗尽".into())
}

/// 读取 `.app/Contents/Info.plist` 的 `(CFBundleShortVersionString, CFBundleVersion)`。
pub fn read_app_version_info(app_path: &Path) -> Option<(String, Option<String>)> {
    let info_path = app_path.join("Contents/Info.plist");
    let val = plist::Value::from_file(&info_path).ok()?;
    let dict = val.as_dictionary()?;
    let short_ver = dict
        .get("CFBundleShortVersionString")
        .or_else(|| dict.get("CFBundleVersion"))
        .and_then(plist::Value::as_string)?
        .trim()
        .to_string();
    if short_ver.is_empty() {
        return None;
    }
    let build_ver = dict
        .get("CFBundleVersion")
        .and_then(plist::Value::as_string)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Some((short_ver, build_ver))
}

fn contains_symlink_recursive(root: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(root) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    if !meta.is_dir() {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return false;
    };
    for entry in entries.flatten() {
        if contains_symlink_recursive(&entry.path()) {
            return true;
        }
    }
    false
}

fn has_control_or_leading_dash(s: &str) -> bool {
    s.starts_with('-') || s.chars().any(|c| c.is_control())
}

/// 自动更新完整性校验规格（按来源传入可用校验因子）。
#[derive(Clone, Debug, Default)]
pub struct UpdateVerifySpec {
    pub expected_sha512: Option<String>,
    pub expected_sha256: Option<String>,
    pub expected_ed_signature: Option<String>,
    pub require_sha512: bool,
}

/// 严格校验 URL 是否为 HTTPS（拒绝明文 `http://`、前导 `-`、控制字符与其他 scheme）。
pub fn is_https_url(url: &str) -> bool {
    let trimmed = url.trim();
    !has_control_or_leading_dash(trimmed) && trimmed.starts_with("https://")
}

/// 仅允许打开 `https://` 外链。
pub fn open_https_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !is_https_url(trimmed) {
        return Err("出于安全考虑，仅允许打开 HTTPS 链接".into());
    }
    Command::new("/usr/bin/open")
        .arg(trimmed)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法打开链接: {}", e))
}

/// 仅允许打开 `macappstore://` 或 `https://` 商店链接。
pub fn open_store_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if has_control_or_leading_dash(trimmed)
        || (!trimmed.starts_with("macappstore://") && !is_https_url(trimmed))
    {
        return Err("无效的 App Store 链接协议".into());
    }
    Command::new("/usr/bin/open")
        .arg(trimmed)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法打开 App Store: {}", e))
}

/// 读取 `.app` 的 `TeamIdentifier`（排除空值与 `not set`）。
pub fn extract_team_id(app_path: &Path) -> Option<String> {
    let out = Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=2", "--"])
        .arg(app_path)
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    for line in stderr.lines() {
        if let Some(rest) = line.strip_prefix("TeamIdentifier=") {
            let val = rest.trim();
            if !val.is_empty() && val != "not set" {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// 读取应用 `Info.plist` 中声明的 Sparkle Ed25519 公钥（`SUPublicEDKey`）。
pub fn read_sparkle_public_ed_key(app_path: &Path) -> Option<String> {
    let info_path = app_path.join("Contents/Info.plist");
    let val = plist::Value::from_file(&info_path).ok()?;
    let key = val
        .as_dictionary()?
        .get("SUPublicEDKey")?
        .as_string()?
        .trim();
    if key.is_empty() {
        None
    } else {
        Some(key.to_string())
    }
}

/// 严格校验 `.app` 代码签名完整性（`--deep --strict`）与 Gatekeeper 公证状态。
pub fn verify_app_signature_and_notarization(app_path: &Path) -> Result<(), String> {
    let sig = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "--"])
        .arg(app_path)
        .output()
        .map_err(|e| format!("签名校验执行失败: {}", e))?;
    if !sig.status.success() {
        return Err("新版应用签名校验未通过（--deep --strict），已中止替换".into());
    }

    let spctl = Command::new("/usr/sbin/spctl")
        .args(["--assess", "--type", "execute", "--"])
        .arg(app_path)
        .output()
        .map_err(|e| format!("公证校验执行失败: {}", e))?;
    if !spctl.status.success() {
        return Err("新版应用未通过 macOS Gatekeeper / 公证校验，已中止替换".into());
    }

    Ok(())
}

/// 严格比对新旧版开发者 `TeamIdentifier`：
/// 任意一侧缺少 Team ID 或两者不一致，均拒绝自动替换。
pub fn verify_team_id_match_values(
    old_team: Option<&str>,
    new_team: Option<&str>,
) -> Result<(), String> {
    match (old_team, new_team) {
        (Some(ot), Some(nt)) if ot == nt => Ok(()),
        (Some(ot), Some(nt)) => Err(format!(
            "新版开发者 Team ID ({}) 与旧版 ({}) 不一致，已安全中止替换",
            nt, ot
        )),
        (Some(ot), None) => Err(format!(
            "新版应用缺少开发者 Team ID（旧版为 {}），无法确认来源一致，已安全中止替换",
            ot
        )),
        (None, Some(nt)) => Err(format!(
            "本地旧版缺少开发者 Team ID（新版为 {}），无法交叉验证开发者身份，请手动更新",
            nt
        )),
        (None, None) => Err("新旧应用均缺少开发者 Team ID，已拒绝自动静默替换".into()),
    }
}

pub fn verify_team_id_match(old_app: &Path, new_app: &Path) -> Result<(), String> {
    let old_team = extract_team_id(old_app);
    let new_team = extract_team_id(new_app);
    verify_team_id_match_values(old_team.as_deref(), new_team.as_deref())
}

/// 从 `pkgutil --check-signature` 输出中提取第 1 张叶证书末尾括号内的 10 位 Team ID。
pub fn extract_pkg_team_id_from_output(output: &str) -> Option<String> {
    let mut in_chain = false;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Certificate Chain:") {
            in_chain = true;
            continue;
        }
        if !in_chain || !trimmed.starts_with("1.") {
            continue;
        }
        let open = trimmed.rfind('(')?;
        let close = trimmed.rfind(')')?;
        if close <= open {
            return None;
        }
        let candidate = trimmed[open + 1..close].trim();
        if candidate.len() == 10 && candidate.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Some(candidate.to_string());
        }
        return None;
    }
    None
}

/// 校验 `.pkg` / `.mpkg` 安装包签名，并返回 `pkgutil --check-signature` 完整输出。
pub fn verify_pkg_signature(pkg_path: &Path) -> Result<String, String> {
    let out = Command::new("/usr/sbin/pkgutil")
        .arg("--check-signature")
        .arg(pkg_path)
        .output()
        .map_err(|e| format!("无法调用 pkgutil 校验安装包签名: {}", e))?;
    if !out.status.success() {
        return Err("安装包签名校验未通过（未签名或签名无效），已中止打开".into());
    }
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !combined.contains("Status: signed by a developer certificate issued by Apple") {
        return Err("安装包缺少受信任的 Apple 开发者签名，已中止打开".into());
    }
    Ok(combined)
}

/// 校验 `.pkg` / `.mpkg` 签名、Gatekeeper 公证状态并强制与本地旧版应用的开发者 Team ID 一致。
pub fn verify_pkg_signature_for_app(pkg_path: &Path, old_app: &Path) -> Result<(), String> {
    let output = verify_pkg_signature(pkg_path)?;
    let pkg_team = extract_pkg_team_id_from_output(&output);
    let old_team = extract_team_id(old_app);
    verify_team_id_match_values(old_team.as_deref(), pkg_team.as_deref())?;
    let spctl = Command::new("/usr/sbin/spctl")
        .args(["--assess", "--type", "install"])
        .arg(pkg_path)
        .output()
        .map_err(|e| format!("安装包公证校验执行失败: {}", e))?;
    if !spctl.status.success() {
        return Err("安装包未通过 macOS Gatekeeper / 公证校验，已中止打开".into());
    }
    Ok(())
}

/// 按应用声明与更新源规格统一执行更新包完整性校验（EdDSA / SHA-512 / SHA-256）。
pub fn verify_update_package_integrity(
    pkg_file: &Path,
    old_app: &Path,
    spec: &UpdateVerifySpec,
    mut on_progress: impl FnMut(f32, &str),
) -> Result<(), String> {
    // 非 Sparkle Appcast 渠道（如 Homebrew Cask API 提供的 SHA-256 或 Electron 的 SHA-512）
    // 协议中不含 sparkle:edSignature，只要提供了强摘要校验，后续还会叠加 codesign + 公证 + Team ID 一致性校验。
    let has_strong_digest =
        spec.expected_sha256.as_deref().is_some() || spec.expected_sha512.as_deref().is_some();
    if let Some(pub_key) = read_sparkle_public_ed_key(old_app) {
        if let Some(sig) = spec.expected_ed_signature.as_deref() {
            on_progress(0.72, "校验 Sparkle EdDSA 签名…");
            verify_ed25519_file(pkg_file, &pub_key, sig)?;
        } else if !has_strong_digest {
            return Err(
                "应用声明了 SUPublicEDKey，但远端缺少 sparkle:edSignature 且无强摘要校验，已中止安装"
                    .to_string(),
            );
        }
    }
    if spec.require_sha512 {
        let sha512 = spec
            .expected_sha512
            .as_deref()
            .ok_or_else(|| "Electron 更新源缺少 SHA-512 校验值，已拒绝自动安装".to_string())?;
        on_progress(0.73, "校验更新包 SHA-512 摘要…");
        verify_sha512_base64(pkg_file, sha512)?;
    } else if let Some(sha512) = spec.expected_sha512.as_deref() {
        on_progress(0.73, "校验更新包 SHA-512 摘要…");
        verify_sha512_base64(pkg_file, sha512)?;
    }
    if let Some(sha256) = spec.expected_sha256.as_deref() {
        on_progress(0.74, "校验更新包 SHA-256 摘要…");
        verify_sha256_hex(pkg_file, sha256)?;
    }
    Ok(())
}

/// 生成同目录下绝对不存在（含悬空软链）的唯一兄弟路径，避免删/覆写固定临时名。
pub fn unique_sibling_path(target: &Path, tag: &str) -> Result<PathBuf, String> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let fname = target
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("app");
    let pid = std::process::id();
    for _ in 0..16 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SECURE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let suffix = if target.extension().is_some_and(|ext| ext == "app") {
            ".app"
        } else {
            ""
        };
        let candidate = parent.join(format!(".{fname}.{tag}.{pid}.{nanos}.{seq}{suffix}"));
        if std::fs::symlink_metadata(&candidate)
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        {
            return Ok(candidate);
        }
    }
    Err("无法生成唯一的临时回滚路径".into())
}

/// 校验解压目录的真实逻辑/物理体积与条目数上限（超条目数直接报错，杜绝静默截断漏算）。
pub fn check_extracted_limits(
    root: &Path,
    max_bytes: u64,
    max_entries: usize,
) -> Result<u64, String> {
    let mut total_bytes: u64 = 0;
    let mut entries: usize = 0;
    for entry in walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        entries += 1;
        if entries > max_entries {
            return Err(format!(
                "解压文件数量超过安全上限（{} 项），已中止解压",
                max_entries
            ));
        }
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if meta.file_type().is_file() {
            let sz = meta.len().max(crate::fs_utils::allocated_file_bytes(&meta));
            total_bytes = total_bytes.saturating_add(sz);
            if total_bytes > max_bytes {
                return Err(format!(
                    "解压实际体积（{}）超过安全上限（{}），已中止解压",
                    crate::models::format_size(total_bytes),
                    crate::models::format_size(max_bytes)
                ));
            }
        }
    }
    Ok(total_bytes)
}

/// 预检并监控解压 `.zip`：中央目录头检查 + 解压期实时逻辑/物理体积与条目数硬上限（防伪造头 ZIP 炸弹）。
pub fn extract_zip_with_size_limit(zip_path: &Path, extract_dir: &Path) -> Result<(), String> {
    verify_zip_uncompressed_size(zip_path)?;
    let mut child = Command::new("/usr/bin/ditto")
        .args(["-xk"])
        .arg(zip_path)
        .arg(extract_dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("解压失败: {}", e))?;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if let Err(err) =
                    check_extracted_limits(extract_dir, MAX_ZIP_UNCOMPRESSED_BYTES, MAX_ZIP_ENTRIES)
                {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(err);
                }
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            Err(e) => return Err(format!("等待解压进程失败: {}", e)),
        }
    };
    if !status.success() {
        return Err("解压 .zip 更新包失败".into());
    }
    check_extracted_limits(extract_dir, MAX_ZIP_UNCOMPRESSED_BYTES, MAX_ZIP_ENTRIES)?;
    Ok(())
}

/// 通过 `/usr/bin/zipinfo -t` 预检 `.zip` 总未压缩体积，超过上限拒绝解压（防 ZIP 炸弹）。
pub fn verify_zip_uncompressed_size(zip_path: &Path) -> Result<(), String> {
    let out = Command::new("/usr/bin/zipinfo")
        .args(["-t"])
        .arg(zip_path)
        .output()
        .map_err(|e| format!("无法调用 zipinfo 预检压缩包: {}", e))?;
    if !out.status.success() {
        return Err("压缩包结构异常，已中止解压".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let total_uncompressed = text.lines().rev().find_map(|line| {
        let idx = line.find("bytes uncompressed")?;
        line[..idx].split_whitespace().last()?.parse::<u64>().ok()
    });
    let Some(bytes) = total_uncompressed else {
        return Err("无法解析压缩包未压缩大小，已中止解压".into());
    };
    if bytes > MAX_ZIP_UNCOMPRESSED_BYTES {
        return Err(format!(
            "压缩包解压后体积（{}）超过安全上限，已中止解压",
            crate::models::format_size(bytes)
        ));
    }
    Ok(())
}

/// 验签 `.pkg/.mpkg`，排他复制到 `~/Downloads`（防悬空软链覆写），并在打开前复验签名与开发者身份。
pub fn verify_and_open_pkg(
    pkg_path: &Path,
    old_app: &Path,
    raw_name: &str,
) -> Result<String, String> {
    verify_pkg_signature_for_app(pkg_path, old_app)?;
    let dest_dir = crate::fs_utils::home_dir()
        .map(|h| h.join("Downloads"))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&dest_dir);

    let dest_pkg = if pkg_path.is_dir() {
        if contains_symlink_recursive(pkg_path) {
            return Err("安装包目录内包含符号链接，已拒绝复制并打开".into());
        }
        let mut created = None;
        for _ in 0..8 {
            let candidate = unique_dest_path(&dest_dir, raw_name);
            let mut builder = std::fs::DirBuilder::new();
            builder.mode(0o755);
            match builder.create(&candidate) {
                Ok(()) => {
                    created = Some(candidate);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("创建安装包目标目录失败: {}", e)),
            }
        }
        let dest = created.ok_or_else(|| "无法创建唯一安装包目录".to_string())?;
        let out = Command::new("/usr/bin/ditto")
            .arg(pkg_path)
            .arg(&dest)
            .output()
            .map_err(|e| {
                let _ = std::fs::remove_dir_all(&dest);
                format!("复制安装器失败: {}", e)
            })?;
        if !out.status.success() {
            let _ = std::fs::remove_dir_all(&dest);
            return Err("复制 .mpkg 安装器失败".into());
        }
        dest
    } else {
        let mut src =
            std::fs::File::open(pkg_path).map_err(|e| format!("读取安装包失败: {}", e))?;
        let mut created = None;
        for _ in 0..8 {
            let candidate = unique_dest_path(&dest_dir, raw_name);
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .custom_flags(O_NOFOLLOW_FLAG)
                .mode(0o644)
                .open(&candidate)
            {
                Ok(dst) => {
                    created = Some((candidate, dst));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("创建安装包目标文件失败: {}", e)),
            }
        }
        let (dest, mut dst) = created.ok_or_else(|| "无法创建唯一安装包文件".to_string())?;
        if let Err(e) = std::io::copy(&mut src, &mut dst).and_then(|_| dst.sync_all()) {
            let _ = std::fs::remove_file(&dest);
            return Err(format!("保存安装包失败: {}", e));
        }
        dest
    };

    // 打开前对最终落盘文件复验签名与开发者 Team ID
    if let Err(err) = verify_pkg_signature_for_app(&dest_pkg, old_app) {
        if dest_pkg.is_dir() {
            let _ = std::fs::remove_dir_all(&dest_pkg);
        } else {
            let _ = std::fs::remove_file(&dest_pkg);
        }
        return Err(err);
    }

    let _ = Command::new("/usr/bin/open").arg(&dest_pkg).spawn();
    Ok(dest_pkg
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(raw_name)
        .to_string())
}

/// 在目标目录下生成不覆盖已有文件或悬空软链的安全路径（仅保留文件名，防止路径穿越）。
pub fn unique_dest_path(dir: &Path, raw_file_name: &str) -> PathBuf {
    let clean_name = Path::new(raw_file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .unwrap_or("installer.pkg");
    let candidate = dir.join(clean_name);
    if std::fs::symlink_metadata(&candidate).is_err() {
        return candidate;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let p = Path::new(clean_name);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("installer");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
    for _ in 0..16 {
        let seq = SECURE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let alt = if !ext.is_empty() {
            dir.join(format!("{}-{}-{}.{}", stem, ts, seq, ext))
        } else {
            dir.join(format!("{}-{}-{}", stem, ts, seq))
        };
        if std::fs::symlink_metadata(&alt).is_err() {
            return alt;
        }
    }
    dir.join(format!("{}-{}-fallback", stem, ts))
}

/// 使用系统 `shasum -a 512` 计算文件摘要并转换为标准 Base64，与预期值比对。
pub fn verify_sha512_base64(file_path: &Path, expected_b64: &str) -> Result<(), String> {
    let expected = expected_b64.trim();
    if expected.is_empty() {
        return Err("预期 SHA-512 校验值为空".into());
    }
    let out = Command::new("/usr/bin/shasum")
        .args(["-a", "512"])
        .arg(file_path)
        .output()
        .map_err(|e| format!("无法调用 shasum 计算 SHA-512: {}", e))?;
    if !out.status.success() {
        return Err("计算更新包 SHA-512 失败".into());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let Some(hex) = stdout.split_whitespace().next() else {
        return Err("无法解析 shasum 输出".into());
    };
    let bytes = hex_to_bytes(hex).ok_or_else(|| "SHA-512 十六进制格式异常".to_string())?;
    let actual = base64_encode(&bytes);
    if constant_time_eq(actual.as_bytes(), expected.as_bytes()) {
        Ok(())
    } else {
        Err("更新包 SHA-512 校验不匹配，可能已被篡改或下载损坏，已中止安装".into())
    }
}

/// 使用系统 `shasum -a 256` 计算文件摘要，与预期十六进制 SHA-256 常量时间比对。
pub fn verify_sha256_hex(file_path: &Path, expected_hex: &str) -> Result<(), String> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("预期 SHA-256 格式无效".into());
    }
    let out = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(file_path)
        .output()
        .map_err(|e| format!("无法调用 shasum 计算 SHA-256: {}", e))?;
    if !out.status.success() {
        return Err("计算更新包 SHA-256 失败".into());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let Some(hex) = stdout.split_whitespace().next() else {
        return Err("无法解析 shasum 输出".into());
    };
    let actual = hex.trim().to_ascii_lowercase();
    if constant_time_eq(actual.as_bytes(), expected.as_bytes()) {
        Ok(())
    } else {
        Err("更新包 SHA-256 校验不匹配，可能已被篡改或下载损坏，已中止安装".into())
    }
}

/// 使用 `ed25519-dalek` 对文件完整内容执行 Sparkle EdDSA (`SUPublicEDKey`) 严格验签。
pub fn verify_ed25519_file(
    file_path: &Path,
    public_key_b64: &str,
    signature_b64: &str,
) -> Result<(), String> {
    let pk_bytes = base64_decode(public_key_b64)
        .ok_or_else(|| "应用 SUPublicEDKey Base64 格式无效".to_string())?;
    let pk_arr: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| "应用 SUPublicEDKey 长度必须为 32 字节".to_string())?;
    let vk = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|_| "应用 SUPublicEDKey 不是有效的 Ed25519 公钥".to_string())?;

    let sig_bytes = base64_decode(signature_b64)
        .ok_or_else(|| "Sparkle edSignature Base64 格式无效".to_string())?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Sparkle edSignature 长度必须为 64 字节".to_string())?;
    let sig = Signature::from_bytes(&sig_arr);

    use std::io::Read;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW_FLAG)
        .open(file_path)
        .map_err(|e| format!("拒绝或无法打开待验签更新包（不允许软链）: {}", e))?;
    let meta = file
        .metadata()
        .map_err(|e| format!("无法读取待验签更新包句柄元数据: {}", e))?;
    if !meta.is_file() {
        return Err("待验签更新包不是常规文件，已中止安装".into());
    }
    let mut data = Vec::new();
    file.take(MAX_ED25519_VERIFY_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("读取待验签更新包失败: {}", e))?;
    if (data.len() as u64) > MAX_ED25519_VERIFY_BYTES {
        return Err(format!(
            "待验签更新包体积超过 Ed25519 内存验签上限（{}），已中止安装",
            crate::models::format_size(MAX_ED25519_VERIFY_BYTES)
        ));
    }
    vk.verify_strict(&data, &sig)
        .map_err(|_| "Sparkle EdDSA 签名校验失败，已中止安装".to_string())
}

fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let raw = hex.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        let hi = (raw[i] as char).to_digit(16)?;
        let lo = (raw[i + 1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    Some(out)
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub(crate) fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() || !clean.len().is_multiple_of(4) {
        return None;
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for (idx, chunk) in clean.chunks(4).enumerate() {
        let is_last = idx + 1 == clean.len() / 4;
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c_pad = chunk[2] == b'=';
        let d_pad = chunk[3] == b'=';
        if (c_pad || d_pad) && !is_last {
            return None;
        }
        if c_pad && !d_pad {
            return None;
        }
        let c = if c_pad { 0 } else { val(chunk[2])? };
        let d = if d_pad { 0 } else { val(chunk[3])? };
        let n = ((a as u32) << 18) | ((b as u32) << 12) | ((c as u32) << 6) | (d as u32);
        out.push(((n >> 16) & 0xff) as u8);
        if !c_pad {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if !d_pad {
            out.push((n & 0xff) as u8);
        }
    }
    Some(out)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
