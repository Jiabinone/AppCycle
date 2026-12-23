use std::path::{Path, PathBuf};
use std::process::Command;

use crate::models::{AppEntry, UpdateItem, UpdateSource};
use crate::process::quit_app;
use crate::trash::{is_protected_path, move_to_trash};
use crate::update_verify::{
    MAX_UPDATE_DOWNLOAD_BYTES, UpdateVerifySpec, create_secure_temp_dir, is_https_url,
    open_https_url, read_app_version_info, verify_and_open_pkg,
    verify_app_signature_and_notarization, verify_team_id_match, verify_update_package_integrity,
    verify_zip_uncompressed_size,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// 已自动下载、校验并替换安装完成，携带新版本号。
    Updated { new_version: String },
    /// 格式为 .pkg 或网页，已自动打开安装器/浏览器交给用户继续。
    OpenedExternally { message: String },
}

/// 从下载 URL 中识别安装包后缀（忽略 query 参数）。
pub fn detect_package_ext(url: &str) -> Option<&'static str> {
    let clean = url.split('?').next().unwrap_or(url).to_lowercase();
    if clean.ends_with(".zip") {
        Some("zip")
    } else if clean.ends_with(".dmg") {
        Some("dmg")
    } else if clean.ends_with(".pkg") {
        Some("pkg")
    } else {
        None
    }
}

struct DmgGuard {
    mount_point: PathBuf,
    mounted: bool,
}

impl Drop for DmgGuard {
    fn drop(&mut self) {
        if self.mounted {
            let _ = Command::new("/usr/bin/hdiutil")
                .args(["detach", "-quiet"])
                .arg(&self.mount_point)
                .status();
        }
    }
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn find_matching_app(
    root: &Path,
    expected_bundle_id: &str,
    depth: usize,
) -> Option<(PathBuf, String)> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        // 严禁跟随符号链接（例如 DMG 根目录常见的 `Applications -> /Applications` 软链！）
        let Ok(sym_meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if sym_meta.file_type().is_symlink() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) == Some("app") && sym_meta.is_dir() {
            let info_path = path.join("Contents/Info.plist");
            if let Ok(val) = plist::Value::from_file(&info_path)
                && let Some(dict) = val.as_dictionary()
            {
                let bid = dict
                    .get("CFBundleIdentifier")
                    .and_then(plist::Value::as_string)
                    .unwrap_or("");
                if bid == expected_bundle_id {
                    let ver = dict
                        .get("CFBundleShortVersionString")
                        .or_else(|| dict.get("CFBundleVersion"))
                        .and_then(plist::Value::as_string)
                        .unwrap_or("新版本")
                        .to_string();
                    return Some((path, ver));
                }
            }
        } else if sym_meta.is_dir()
            && depth > 1
            && let Some(found) = find_matching_app(&path, expected_bundle_id, depth - 1)
        {
            return Some(found);
        }
    }
    None
}

pub fn find_installer_pkg(root: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(sym_meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if sym_meta.file_type().is_symlink() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase());
        if matches!(ext.as_deref(), Some("pkg" | "mpkg")) {
            return Some(path);
        }
        if sym_meta.is_dir()
            && depth > 1
            && let Some(found) = find_installer_pkg(&path, depth - 1)
        {
            return Some(found);
        }
    }
    None
}

/// 安全的 Sparkle 一键自动更新（带实时下载/解压/校验/安装进度回调）。
pub fn auto_update_sparkle_app_with_progress<F>(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
    on_progress: F,
) -> Result<UpdateOutcome, String>
where
    F: FnMut(f32, &str) + Send,
{
    auto_update_sparkle_app_verified_with_progress(
        app_path_str,
        expected_bundle_id,
        app_name,
        download_url,
        &UpdateVerifySpec::default(),
        on_progress,
    )
}

pub fn auto_update_sparkle_app_verified_with_progress<F>(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
    spec: &UpdateVerifySpec,
    mut on_progress: F,
) -> Result<UpdateOutcome, String>
where
    F: FnMut(f32, &str) + Send,
{
    let app_path = Path::new(app_path_str);
    if is_protected_path(app_path) {
        return Err("受系统保护的应用，拒绝自动替换".into());
    }
    if !is_https_url(download_url) {
        return Err("出于安全考虑，仅允许 HTTPS 更新下载地址".into());
    }

    let Some(ext) = detect_package_ext(download_url) else {
        open_https_url(download_url)?;
        return Ok(UpdateOutcome::OpenedExternally {
            message: format!("已在浏览器打开 {} 更新页面", app_name),
        });
    };

    let temp_dir = create_secure_temp_dir("appcycle-sparkle")?;
    let _temp_guard = TempDirGuard(temp_dir.clone());

    let pkg_file = temp_dir.join(format!("update.{}", ext));

    // 先通过 HEAD 探测总大小（用于实时百分比），带上常规 User-Agent 降低 CDN 403 误拦
    let browser_ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    on_progress(0.03, "连接更新服务器…");
    let total_bytes: u64 = Command::new("/usr/bin/curl")
        .args([
            "-fsSIL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-A",
            browser_ua,
            "--max-time",
            "4",
            download_url,
        ])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .rev()
                .find_map(|line| {
                    let lower = line.to_lowercase();
                    lower
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<u64>().ok())
                })
        })
        .unwrap_or(0);

    if total_bytes > MAX_UPDATE_DOWNLOAD_BYTES {
        return Err(format!(
            "更新包体积（{}）超过安全下载上限，已中止下载",
            crate::models::format_size(total_bytes)
        ));
    }

    // 异步启动 curl 下载（加 -sS 屏蔽表头噪音与 --max-filesize 硬上限），每 150ms 上报真实已下载字节进度
    let max_size_arg = MAX_UPDATE_DOWNLOAD_BYTES.to_string();
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            &max_size_arg,
            "-A",
            browser_ua,
            "--max-time",
            "300",
            "-o",
        ])
        .arg(&pkg_file)
        .arg(download_url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("调用 curl 下载失败: {}", e))?;

    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                let cur = pkg_file.metadata().map(|m| m.len()).unwrap_or(0);
                if total_bytes > 0 {
                    let dl_ratio = (cur as f32 / total_bytes as f32).clamp(0.0, 1.0);
                    let overall = 0.05 + 0.67 * dl_ratio;
                    let msg = format!(
                        "下载中 {}%（{} / {}）",
                        (dl_ratio * 100.0).round() as u32,
                        crate::models::format_size(cur),
                        crate::models::format_size(total_bytes)
                    );
                    on_progress(overall, &msg);
                } else {
                    let msg = format!("下载中 {}…", crate::models::format_size(cur));
                    on_progress(0.35, &msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            Err(e) => return Err(format!("等待下载进程失败: {}", e)),
        }
    };

    if !status.success() {
        let mut stderr_buf = String::new();
        if let Some(mut se) = child.stderr.take() {
            use std::io::Read;
            let _ = se.read_to_string(&mut stderr_buf);
        }
        let last_line = stderr_buf
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        let friendly = if last_line.contains("error: 403") {
            "服务器拒绝直链下载 (HTTP 403)，请点击「浏览器下载」".to_string()
        } else if last_line.contains("error: 404") {
            "更新包链接已失效 (HTTP 404)".to_string()
        } else if last_line.is_empty() {
            "下载更新包失败".to_string()
        } else {
            format!("下载失败：{}", last_line)
        };
        return Err(friendly);
    }

    verify_update_package_integrity(&pkg_file, app_path, spec, &mut on_progress)?;

    if ext == "pkg" {
        on_progress(0.9, "校验 .pkg 安装包签名与开发者身份…");
        let raw_name = download_url
            .split('?')
            .next()
            .unwrap_or(download_url)
            .rsplit('/')
            .next()
            .filter(|s| s.to_lowercase().ends_with(".pkg"))
            .map(str::to_string)
            .unwrap_or_else(|| format!("{}-update.pkg", app_name));
        let saved_name = verify_and_open_pkg(&pkg_file, app_path, &raw_name)?;
        on_progress(1.0, "正在打开安装器…");
        return Ok(UpdateOutcome::OpenedExternally {
            message: format!("已验签并保存 {} 至「下载」，正在启动安装器", saved_name),
        });
    }

    let mut dmg_guard = DmgGuard {
        mount_point: temp_dir.join("mnt"),
        mounted: false,
    };
    let search_root = if ext == "zip" {
        on_progress(0.75, "正在预检 .zip 解压体积…");
        verify_zip_uncompressed_size(&pkg_file)?;
        on_progress(0.76, "正在解压 .zip 更新包…");
        let extract_dir = temp_dir.join("extract");
        std::fs::create_dir_all(&extract_dir).map_err(|e| format!("创建解压目录失败: {}", e))?;
        let unzip = Command::new("/usr/bin/ditto")
            .args(["-xk"])
            .arg(&pkg_file)
            .arg(&extract_dir)
            .output()
            .map_err(|e| format!("解压失败: {}", e))?;
        if !unzip.status.success() {
            return Err("解压 .zip 更新包失败".into());
        }
        extract_dir
    } else {
        on_progress(0.76, "正在挂载 .dmg 更新包…");
        std::fs::create_dir_all(&dmg_guard.mount_point)
            .map_err(|e| format!("创建挂载目录失败: {}", e))?;
        let attach = Command::new("/usr/bin/hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-quiet", "-mountpoint"])
            .arg(&dmg_guard.mount_point)
            .arg(&pkg_file)
            .output()
            .map_err(|e| format!("挂载 DMG 失败: {}", e))?;
        if !attach.status.success() {
            return Err("挂载 .dmg 更新包失败".into());
        }
        dmg_guard.mounted = true;
        dmg_guard.mount_point.clone()
    };

    on_progress(0.84, "校验 Bundle ID 与代码签名…");
    let Some((new_app_path, new_version)) = find_matching_app(&search_root, expected_bundle_id, 2)
    else {
        // 部分应用（如 AdGuard）的 Sparkle DMG 内置的是 .pkg/.mpkg 安装器而非直接的 .app；
        // 复制到 ~/Downloads（避免随临时挂载点被卸载）后交由 macOS 安装器引导更新。
        if let Some(nested_pkg) = find_installer_pkg(&search_root, 2) {
            let pkg_name = nested_pkg
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("installer.pkg")
                .to_string();
            on_progress(0.9, "校验内置安装器签名与开发者身份…");
            let saved_name = verify_and_open_pkg(&nested_pkg, app_path, &pkg_name)?;
            on_progress(1.0, "已打开安装器");
            return Ok(UpdateOutcome::OpenedExternally {
                message: format!(
                    "更新包内含已验签的 {}，已保存至「下载」并启动系统安装器",
                    saved_name
                ),
            });
        }
        return Err("更新包内未找到匹配的 Bundle ID 应用或 .pkg 安装器，已中止替换".into());
    };

    if let (Ok(new_canon), Ok(app_canon)) = (new_app_path.canonicalize(), app_path.canonicalize())
        && new_canon == app_canon
    {
        return Err("更新包解析到了本地旧版自身，已安全中止替换".into());
    }

    if let Some((old_short, old_build)) = read_app_version_info(app_path)
        && !is_newer_than_app(&new_version, &old_short, old_build.as_deref())
    {
        return Err(format!(
            "新版版本号 ({}) 不高于当前本地版本 ({})，已中止可能的降级替换",
            new_version, old_short
        ));
    }

    verify_app_signature_and_notarization(&new_app_path)?;
    verify_team_id_match(app_path, &new_app_path)?;

    on_progress(0.91, "正在退出旧版并创建安全回滚备份…");
    let _ = quit_app(expected_bundle_id, app_name);
    std::thread::sleep(std::time::Duration::from_millis(450));

    let backup_path = app_path.with_extension("app.appcycle_backup");
    let _ = std::fs::remove_dir_all(&backup_path);
    let has_backup = if app_path.exists() {
        std::fs::rename(app_path, &backup_path).is_ok()
    } else {
        false
    };
    if !has_backup && app_path.exists() {
        move_to_trash(app_path_str)
            .map_err(|e| format!("移走旧版失败（可能仍在使用或无权限）：{}", e))?;
    }

    on_progress(0.96, "正在安装新版应用…");
    let install = Command::new("/usr/bin/ditto")
        .arg(&new_app_path)
        .arg(app_path)
        .output();
    match install {
        Ok(out) if out.status.success() => {
            if has_backup {
                let _ = move_to_trash(&backup_path.to_string_lossy());
            }
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if has_backup {
                let _ = std::fs::remove_dir_all(app_path);
                let _ = std::fs::rename(&backup_path, app_path);
                return Err(format!("安装新版失败，已自动回滚旧版：{}", stderr));
            }
            return Err(format!("安装新版失败（旧版已在废纸篓可还原）：{}", stderr));
        }
        Err(e) => {
            if has_backup {
                let _ = std::fs::rename(&backup_path, app_path);
                return Err(format!("安装新版异常，已自动回滚旧版：{}", e));
            }
            return Err(format!("安装新版失败（旧版已在废纸篓）：{}", e));
        }
    }

    on_progress(1.0, "更新完成");
    Ok(UpdateOutcome::Updated { new_version })
}

pub fn auto_update_sparkle_app(
    app_path_str: &str,
    expected_bundle_id: &str,
    app_name: &str,
    download_url: &str,
) -> Result<UpdateOutcome, String> {
    auto_update_sparkle_app_with_progress(
        app_path_str,
        expected_bundle_id,
        app_name,
        download_url,
        |_, _| {},
    )
}

/// 从 Sparkle Appcast XML 中提取最新 `shortVersionString`（优先）或 `version`、下载 URL 与 `edSignature`。
pub fn parse_appcast_latest_with_sig(
    xml: &str,
) -> Option<(String, Option<String>, Option<String>)> {
    let mut best_ver: Option<String> = None;
    let mut best_url: Option<String> = None;
    let mut best_ed_sig: Option<String> = None;

    for chunk in xml.split("<item").skip(1) {
        if !chunk.starts_with(['>', ' ', '\t', '\n', '\r']) {
            continue;
        }
        let item_end = chunk.find("</item>").unwrap_or(chunk.len());
        let item = &chunk[..item_end];

        let enc_slice = extract_enclosure_slice(item);
        let ver = enc_slice
            .and_then(|e| extract_attr(e, "sparkle:shortVersionString"))
            .or_else(|| extract_tag(item, "sparkle:shortVersionString"))
            .or_else(|| enc_slice.and_then(|e| extract_attr(e, "sparkle:version")))
            .or_else(|| extract_tag(item, "sparkle:version"));

        let Some(v) = ver else {
            continue;
        };
        let v_clean = v.trim().trim_start_matches('v').to_string();
        if v_clean.is_empty() {
            continue;
        }
        let url = enc_slice.and_then(|e| extract_attr(e, "url"));
        let ed_sig = enc_slice.and_then(|e| extract_attr(e, "sparkle:edSignature"));

        match &best_ver {
            None => {
                best_ver = Some(v_clean);
                best_url = url;
                best_ed_sig = ed_sig;
            }
            Some(cur) if is_newer_version(&v_clean, cur) => {
                best_ver = Some(v_clean);
                best_url = url;
                best_ed_sig = ed_sig;
            }
            _ => {}
        }
    }

    best_ver.map(|v| (v, best_url, best_ed_sig))
}

/// 从 Sparkle Appcast XML 中提取最新 `shortVersionString`（优先）或 `version` 与下载 URL。
pub fn parse_appcast_latest(xml: &str) -> Option<(String, Option<String>)> {
    parse_appcast_latest_with_sig(xml).map(|(v, url, _)| (v, url))
}

fn unescape_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn extract_attr(s: &str, key: &str) -> Option<String> {
    let mut offset = 0usize;
    while let Some(rel) = s[offset..].find(key) {
        let idx = offset + rel;
        let prev_ok = idx == 0
            || s[..idx]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
        let after = &s[idx + key.len()..];
        let trimmed = after.trim_start();
        if prev_ok && let Some(eq_rest) = trimmed.strip_prefix('=') {
            let val_rest = eq_rest.trim_start();
            let quote = val_rest.chars().next()?;
            if quote == '"' || quote == '\'' {
                let inner = &val_rest[quote.len_utf8()..];
                let end = inner.find(quote)?;
                return Some(unescape_xml_entities(&inner[..end]));
            }
        }
        offset = idx + key.len();
    }
    None
}

fn extract_tag(s: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = s.find(&open)? + open.len();
    let end = s[start..].find(&close)? + start;
    Some(unescape_xml_entities(&s[start..end]))
}

fn extract_enclosure_slice(item: &str) -> Option<&str> {
    let enc_idx = item.find("<enclosure")?;
    let next_ch = item[enc_idx + "<enclosure".len()..].chars().next()?;
    if !next_ch.is_whitespace() && next_ch != '>' && next_ch != '/' {
        return None;
    }
    let tag_end = item[enc_idx..]
        .find('>')
        .map(|e| enc_idx + e)
        .unwrap_or(item.len());
    Some(&item[enc_idx..tag_end])
}

/// 精确判断远端版本是否严格高于本地应用（综合 `CFBundleShortVersionString` 与 `CFBundleVersion`）。
/// 彻底消除 `WeChat 4.2.1 vs 4.2.1.100`、`UTM 5.0.9 vs 5.0.9-2`、`Excel 16.118 vs 16.118.26121439`、`AdGuard 2.20.5 vs 2.20.5.2645` 等误报。
pub fn is_newer_than_app(remote: &str, short_ver: &str, build_ver: Option<&str>) -> bool {
    let parse_nums = |v: &str| -> Vec<u64> {
        let s = v.trim().trim_start_matches('v');
        let s = s.split(',').next().unwrap_or(s);
        let s = s.split('+').next().unwrap_or(s);
        let s = match s.split_once('-') {
            Some((left, right)) if right.chars().any(|c| c.is_ascii_alphabetic()) => left,
            _ => s,
        };
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse::<u64>().ok())
            .collect()
    };

    let r = parse_nums(remote);
    let l = parse_nums(short_ver);
    if r.is_empty() || l.is_empty() {
        return false;
    }

    // 1. 若远端完整字符串直接等于本地 CFBundleVersion，必然已是同一版本
    if let Some(bv) = build_ver
        && remote.trim().eq_ignore_ascii_case(bv.trim())
    {
        return false;
    }

    // 2. 仅比较双方共有的语义版本前缀段（例如 4.2.1 vs 4.2.1）
    let common_len = r.len().min(l.len());
    for i in 0..common_len {
        if r[i] > l[i] {
            return true;
        }
        if r[i] < l[i] {
            return false;
        }
    }

    // 3. 若共有前缀完全相等、且远端仅多了 build/打包尾段（如 4.2.1.100 vs 4.2.1）：
    //    仅当本地存在同样段数的完整 CFBundleVersion 且严格小于远端时，才判定为真更新！
    if r.len() > l.len()
        && let Some(bv) = build_ver
    {
        let b = parse_nums(bv);
        if b.len() == r.len() {
            for i in 0..r.len() {
                if r[i] > b[i] {
                    return true;
                }
                if r[i] < b[i] {
                    return false;
                }
            }
            return false;
        }
        if let Some(last_r) = r.last()
            && let Some(last_b) = b.last()
            && b.len() == 1
            && *last_r == *last_b
        {
            return false;
        }
    }

    false
}

/// 轻量数字分段版本比较：如 `1.10.0 > 1.9.2`（自动忽略 `-53be01da` 类 git hash / build 尾缀）。
pub fn is_newer_version(remote: &str, local: &str) -> bool {
    is_newer_than_app(remote, local, None)
}

/// 通过系统 `curl`（带超时、6 路有界并发）检测带 `SUFeedURL` 的第三方应用是否有远端更新。
pub fn check_sparkle_updates_with_progress<F>(
    apps: &mut [AppEntry],
    start_id: usize,
    on_progress: F,
) -> Vec<UpdateItem>
where
    F: FnMut(usize, usize, &str) + Send,
{
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let candidates: Vec<(usize, String, String, String, u32, String)> = apps
        .iter()
        .enumerate()
        .filter_map(|(idx, a)| {
            if a.new_version.is_some() {
                return None;
            }
            let feed = a.sparkle_feed.clone()?;
            if !is_https_url(&feed) {
                return None;
            }
            Some((
                idx,
                a.name.clone(),
                a.version.clone(),
                a.icon_text.clone(),
                a.icon_color,
                feed,
            ))
        })
        .take(12)
        .collect();

    let total = candidates.len();
    if total == 0 {
        return Vec::new();
    }

    let next_idx = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let progress_cb = Mutex::new(on_progress);
    let found = Mutex::new(Vec::<(
        usize,
        String,
        String,
        String,
        u32,
        String,
        Option<String>,
        Option<String>,
    )>::new());
    let workers = total.min(6);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    if i >= total {
                        break;
                    }
                    let (app_idx, ref name, ref local_ver, ref icon_text, icon_color, ref feed_url) =
                        candidates[i];
                    let cur_done = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut cb) = progress_cb.lock() {
                        cb(cur_done, total, name);
                    }
                    let Ok(out) = Command::new("/usr/bin/curl")
                        .args([
                            "-fsSL",
                            "--proto",
                            "=https",
                            "--proto-redir",
                            "=https",
                            "--max-time",
                            "2.5",
                            "--retry",
                            "0",
                            feed_url,
                        ])
                        .output()
                    else {
                        continue;
                    };
                    if !out.status.success() {
                        continue;
                    }
                    let xml = String::from_utf8_lossy(&out.stdout);
                    let Some((remote_ver, dl_url, ed_sig)) = parse_appcast_latest_with_sig(&xml)
                    else {
                        continue;
                    };
                    if is_newer_version(&remote_ver, local_ver)
                        && let Ok(mut guard) = found.lock()
                    {
                        guard.push((
                            app_idx,
                            name.clone(),
                            local_ver.clone(),
                            icon_text.clone(),
                            icon_color,
                            remote_ver,
                            dl_url.or_else(|| Some(feed_url.clone())),
                            ed_sig,
                        ));
                    }
                }
            });
        }
    });

    let mut updates = Vec::new();
    for (next_id, (app_idx, name, local_ver, icon_text, icon_color, remote_ver, dl_url, ed_sig)) in
        (start_id..).zip(found.into_inner().unwrap_or_default())
    {
        apps[app_idx].new_version = Some(remote_ver.clone());
        updates.push(UpdateItem {
            id: next_id,
            app_id: Some(apps[app_idx].id),
            name,
            package_name: None,
            icon_text,
            icon_color,
            from_version: local_ver,
            to_version: remote_ver,
            source: UpdateSource::Sparkle,
            is_cask: false,
            download_url: dl_url,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: ed_sig,
            require_integrity_check: false,
            notes: "检测到 Sparkle Appcast 远端新版本".into(),
        });
    }

    updates
}

pub fn check_sparkle_updates(apps: &mut [AppEntry], start_id: usize) -> Vec<UpdateItem> {
    check_sparkle_updates_with_progress(apps, start_id, |_, _, _| {})
}
