use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// 严格校验 URL 是否为 HTTPS（拒绝明文 `http://` 与其他 scheme）。
pub fn is_https_url(url: &str) -> bool {
    url.trim().starts_with("https://")
}

/// 读取 `.app` 的 `TeamIdentifier`（排除空值与 `not set`）。
pub fn extract_team_id(app_path: &Path) -> Option<String> {
    let out = Command::new("codesign")
        .args(["-dv", "--verbose=2"])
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

/// 严格校验 `.app` 代码签名完整性（`--deep --strict`）与 Gatekeeper 公证状态。
pub fn verify_app_signature_and_notarization(app_path: &Path) -> Result<(), String> {
    let sig = Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app_path)
        .output()
        .map_err(|e| format!("签名校验执行失败: {}", e))?;
    if !sig.status.success() {
        return Err("新版应用签名校验未通过（--deep --strict），已中止替换".into());
    }

    let spctl = Command::new("spctl")
        .args(["--assess", "--type", "execute"])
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

/// 校验 `.pkg` / `.mpkg` 安装包签名（通过 `pkgutil --check-signature`）。
pub fn verify_pkg_signature(pkg_path: &Path) -> Result<(), String> {
    let out = Command::new("pkgutil")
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
    Ok(())
}

/// 在目标目录下生成不覆盖已有文件的安全路径（仅保留文件名，防止路径穿越）。
pub fn unique_dest_path(dir: &Path, raw_file_name: &str) -> PathBuf {
    let clean_name = Path::new(raw_file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .unwrap_or("installer.pkg");
    let candidate = dir.join(clean_name);
    if !candidate.exists() {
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
    match p.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() => dir.join(format!("{}-{}.{}", stem, ts, ext)),
        _ => dir.join(format!("{}-{}", stem, ts)),
    }
}

/// 使用系统 `shasum -a 512` 计算文件摘要并转换为标准 Base64，与预期值比对。
pub fn verify_sha512_base64(file_path: &Path, expected_b64: &str) -> Result<(), String> {
    let expected = expected_b64.trim();
    if expected.is_empty() {
        return Err("预期 SHA-512 校验值为空".into());
    }
    let out = Command::new("shasum")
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
