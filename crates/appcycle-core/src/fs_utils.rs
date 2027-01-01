use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

pub(crate) mod bounded;

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn shorten_home(path: &Path) -> String {
    shorten_with_home(path, home_dir().as_deref())
}

fn shorten_with_home(path: &Path, home: Option<&Path>) -> String {
    // 以目录组件为界，避免把 /Users/alice2 误写成 ~2。
    if let Some(root) = home.filter(|dir| dir.is_absolute())
        && let Ok(rest) = path.strip_prefix(root)
        && !path.components().any(|part| part == Component::ParentDir)
    {
        if rest.as_os_str().is_empty() {
            return "~".into();
        }
        return format!("~/{}", rest.display());
    }
    path.to_string_lossy().into_owned()
}

pub fn expand_home(path: &str) -> PathBuf {
    if !path.starts_with('~') {
        return PathBuf::from(path);
    }
    expand_with_home(path, home_dir().as_deref())
}

fn expand_with_home(path: &str, home: Option<&Path>) -> PathBuf {
    if let Some(root) = home.filter(|dir| dir.is_absolute()) {
        if path == "~" {
            return root.to_path_buf();
        }
        if let Some(rest) = path.strip_prefix("~/") {
            // Path::join 遇到绝对后缀会丢掉前缀，~//tmp 仍应相对主目录展开。
            return root.join(rest.trim_start_matches('/'));
        }
    }
    PathBuf::from(path)
}

/// 返回文件在磁盘上的真实分配字节数（与 macOS Finder / `du` 一致）。
/// 对虚拟机镜像（如 Kiri / UTM / Docker）等 APFS 稀疏文件，`meta.len()` 会返回虚高的逻辑大小，
/// 而 `st_blocks * 512` 才是真正占用的物理磁盘空间。
pub fn allocated_file_bytes(meta: &std::fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let allocated = meta.blocks().saturating_mul(512);
        if allocated > 0 || meta.len() == 0 {
            allocated
        } else {
            meta.len()
        }
    }
    #[cfg(not(unix))]
    {
        meta.len()
    }
}

/// 零依赖标准 Base64 编码（用于安全透传脚本载荷，避免多行与引号转义损坏）。
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[b2 & 0x3f] as char
        } else {
            '='
        });
    }
    out
}

/// 零依赖标准 Base64 解码（用于安全还原守护进程单行透传的大段只读输出）。
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err(crate::i18n::pick("Base64 长度无效", "Invalid Base64 length").into());
    }
    let val_of = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let invalid_char = || {
        crate::i18n::pick("Base64 包含非法字符", "Base64 contains invalid character").to_string()
    };
    let invalid_pad =
        || crate::i18n::pick("Base64 填充位无效", "Invalid Base64 padding").to_string();
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for (idx, chunk) in clean.as_chunks::<4>().0.iter().enumerate() {
        let is_last = (idx + 1) * 4 == clean.len();
        let a = val_of(chunk[0]).ok_or_else(invalid_char)?;
        let b = val_of(chunk[1]).ok_or_else(invalid_char)?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] == b'=' {
            if !is_last || chunk[3] != b'=' {
                return Err(invalid_pad());
            }
            break;
        }
        let c = val_of(chunk[2]).ok_or_else(invalid_char)?;
        out.push((b << 4) | (c >> 2));
        if chunk[3] == b'=' {
            if !is_last {
                return Err(invalid_pad());
            }
            break;
        }
        let d = val_of(chunk[3]).ok_or_else(invalid_char)?;
        out.push((c << 6) | d);
    }
    Ok(out)
}

/// 安全转义 AppleScript 双引号字符串：过滤控制字符并转义反斜杠与双引号。
pub fn escape_applescript_string(s: &str) -> String {
    s.chars()
        .filter(|c| *c != '\0' && *c != '\r' && *c != '\n')
        .fold(String::with_capacity(s.len()), |mut acc, c| {
            if c == '\\' || c == '"' {
                acc.push('\\');
            }
            acc.push(c);
            acc
        })
}

/// 快速统计目录大小，带最大文件数上限保护避免在超大目录（如 Xcode/Docker）卡顿。
pub fn dir_size_bounded(path: &Path, max_entries: usize) -> u64 {
    let Ok(root_meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if root_meta.is_file() {
        return allocated_file_bytes(&root_meta);
    }
    if root_meta.file_type().is_symlink() {
        return 0;
    }
    let mut total = 0u64;
    for (seen, entry) in WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .flatten()
        .enumerate()
    {
        if seen >= max_entries {
            break;
        }
        if let Ok(meta) = std::fs::symlink_metadata(entry.path())
            && meta.is_file()
        {
            total = total.saturating_add(allocated_file_bytes(&meta));
        }
    }
    total
}

pub fn age_from_path(path: &Path) -> (u32, String) {
    let modified = path
        .metadata()
        .and_then(|m| m.accessed().or_else(|_| m.modified()))
        .ok();
    let Some(t) = modified else {
        return (0, crate::i18n::pick("未知", "Unknown").into());
    };
    let now = SystemTime::now();
    let secs = now
        .duration_since(t)
        .or_else(|_| Ok::<_, std::time::SystemTimeError>(std::time::Duration::from_secs(0)))
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86_400) as u32;
    let label = match crate::i18n::current_locale() {
        crate::i18n::Locale::ZhHans => {
            if days == 0 {
                "今天".into()
            } else if days == 1 {
                "昨天".into()
            } else if days < 30 {
                format!("{} 天前", days)
            } else if days < 365 {
                format!("{} 个月前", days / 30)
            } else {
                format!("{} 年前", days / 365)
            }
        }
        crate::i18n::Locale::En => {
            if days == 0 {
                "Today".into()
            } else if days == 1 {
                "Yesterday".into()
            } else if days < 30 {
                format!("{} days ago", days)
            } else if days < 365 {
                let m = days / 30;
                if m == 1 {
                    "1 month ago".into()
                } else {
                    format!("{} months ago", m)
                }
            } else {
                let y = days / 365;
                if y == 1 {
                    "1 year ago".into()
                } else {
                    format!("{} years ago", y)
                }
            }
        }
    };
    (days, label)
}

pub fn now_timestamp_label() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    crate::release_date::format_local_datetime(secs)
}

/// 精准探测完全磁盘访问权限（FDA）状态：
/// 优先打开全系统必存在的受 TCC 保护文件 `/Library/Application Support/com.apple.TCC/TCC.db`，
/// 并兼容探测多路用户级 TCC 文件/目录，避免未用过 Safari 的机器误判未授权。
pub fn check_full_disk_access() -> bool {
    let mut file_probes = vec![PathBuf::from(
        "/Library/Application Support/com.apple.TCC/TCC.db",
    )];
    let mut dir_probes = Vec::new();
    if let Some(home) = home_dir() {
        file_probes.extend([
            home.join("Library/Safari/CloudTabs.db"),
            home.join("Library/Cookies/Cookies.binarycookies"),
            home.join("Library/Preferences/com.apple.TimeMachine.plist"),
        ]);
        dir_probes.extend([
            home.join("Library/Safari"),
            home.join("Library/Mail"),
            home.join("Library/Messages"),
            home.join("Library/Application Support/com.apple.TCC"),
            home.join("Library/Application Support/MobileSync"),
        ]);
    }
    for f in file_probes {
        if std::fs::File::open(&f).is_ok() {
            return true;
        }
    }
    for d in dir_probes {
        if d.is_dir() && std::fs::read_dir(&d).is_ok() {
            return true;
        }
    }
    false
}

/// 本机主数据卷真实容量信息。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeSpace {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

impl VolumeSpace {
    pub fn used_ratio(self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        let used = self.total_bytes.saturating_sub(self.available_bytes);
        (used as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
    }

    pub fn free_ratio(self) -> f32 {
        (1.0 - self.used_ratio()).clamp(0.0, 1.0)
    }
}

/// 解析 `df -k` 输出（单位 1K-blocks），返回总容量与可用容量（字节）。
pub fn parse_df_volume_space(df_out: &str) -> Option<VolumeSpace> {
    let line = df_out.lines().nth(1)?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 4 {
        return None;
    }
    let total_kb: u64 = cols[1].parse().ok()?;
    let avail_kb: u64 = cols[3].parse().ok()?;
    if total_kb == 0 {
        return None;
    }
    Some(VolumeSpace {
        total_bytes: total_kb.saturating_mul(1024),
        available_bytes: avail_kb.saturating_mul(1024),
    })
}

/// 获取 macOS 数据卷（优先 `/System/Volumes/Data`，回退 `/`）真实可用与总空间。
pub fn root_volume_space() -> Option<VolumeSpace> {
    let target = if std::path::Path::new("/System/Volumes/Data").exists() {
        "/System/Volumes/Data"
    } else {
        "/"
    };
    let out = std::process::Command::new("/bin/df")
        .args(["-k", target])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_df_volume_space(&String::from_utf8_lossy(&out.stdout))
}

/// 在目标所在目录独占创建并同步临时文件，由调用方负责发布或移除。
fn write_synced_temp(path: &Path, bytes: &[u8], mode: u32) -> Result<PathBuf, String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);
    #[cfg(target_os = "macos")]
    const O_NOFOLLOW_FLAG: i32 = 0x0100;
    #[cfg(not(target_os = "macos"))]
    const O_NOFOLLOW_FLAG: i32 = 0x20000;

    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| {
            crate::i18n::pick("无效的目标文件路径", "Invalid target file path").to_string()
        })?;
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("tmp");
    let pid = std::process::id();
    let mut created = None;
    for _ in 0..16 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(".{}.appcycle.{}.{}.{}", fname, pid, nanos, seq));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(O_NOFOLLOW_FLAG)
            .mode(mode)
            .open(&tmp)
        {
            Ok(f) => {
                created = Some((tmp, f));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "{}: {}",
                    crate::i18n::pick(
                        "创建临时写入文件失败",
                        "Failed to create temporary write file"
                    ),
                    e
                ));
            }
        }
    }
    let (tmp_path, mut file) = created.ok_or_else(|| {
        crate::i18n::pick(
            "无法创建唯一临时写入文件",
            "Unable to create unique temporary file",
        )
        .to_string()
    })?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!(
            "{}: {}",
            crate::i18n::pick("写入临时文件失败", "Failed to write temporary file"),
            e
        ));
    }
    drop(file);
    Ok(tmp_path)
}

/// 首次生成配置时只发布一次，若另一进程先一步创建了文件则保留它。
pub(crate) fn create_private_file_once(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    let tmp = write_synced_temp(path, bytes, 0o600)?;
    let result = std::fs::hard_link(&tmp, path);
    let _ = std::fs::remove_file(tmp);
    match result {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(crate::i18n_err::err_colon(
            "创建配置文件失败",
            "Failed to create configuration file",
            e,
        )),
    }
}

/// 原子替换已有文件，写入临时文件前后均拒绝目标符号链接。
pub fn write_file_atomic_nofollow(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("拒绝写入符号链接文件：{}", path.display()),
            crate::i18n::Locale::En => {
                format!("Refusing to write to symbolic link: {}", path.display())
            }
        });
    }
    let tmp_path = write_synced_temp(path, bytes, mode)?;
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => {
                format!("目标已被替换为符号链接，已中止写入：{}", path.display())
            }
            crate::i18n::Locale::En => {
                format!(
                    "Target was replaced by a symbolic link; write aborted: {}",
                    path.display()
                )
            }
        });
    }
    std::fs::rename(&tmp_path, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!(
            "{}: {}",
            crate::i18n::pick("原子替换文件失败", "Failed to atomically replace file"),
            e
        )
    })
}

/// 应用、启动项与运行清单沿用首选路径拒绝链接的约定，普通重名交给独占发布处理。
pub(crate) fn write_inventory_report(
    dir: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
    loc: crate::i18n::Locale,
) -> Result<PathBuf, String> {
    use crate::i18n::pick_for;

    if std::fs::symlink_metadata(dir).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        std::fs::create_dir_all(dir).map_err(|e| {
            crate::i18n_core::fmt1(
                loc,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }
    if !std::fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir()) {
        return Err(pick_for(
            loc,
            "导出目录无效或为符号链接",
            "Export directory is invalid or a symbolic link",
        )
        .into());
    }
    let preferred = dir.join(format!("{stem}.{ext}"));
    if std::fs::symlink_metadata(&preferred).is_ok_and(|meta| !meta.is_file()) {
        return Err(pick_for(
            loc,
            "导出目标不是普通文件或为符号链接",
            "Export target is not a regular file or is a symbolic link",
        )
        .into());
    }
    write_unique_export(dir, stem, ext, bytes)
}

/// 原子发布私有报告。硬链接只创建新目录项，重名时不会替换其他导出或符号链接。
pub(crate) fn write_unique_export(
    dir: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    if stem.is_empty() || ext.is_empty() || stem.contains('/') || ext.contains('/') {
        return Err(crate::i18n::pick("导出文件名无效", "Invalid export filename").into());
    }
    if !std::fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir()) {
        return Err(crate::i18n::pick(
            "导出目录无效或为符号链接",
            "Export directory is invalid or a symbolic link",
        )
        .into());
    }
    let tmp = write_synced_temp(&dir.join(stem), bytes, 0o600)?;
    let result = link_export(&tmp, dir, stem, ext);
    let _ = std::fs::remove_file(tmp);
    result
}

fn link_export(tmp: &Path, dir: &Path, stem: &str, ext: &str) -> Result<PathBuf, String> {
    for suffix in 1..=1000 {
        let path = if suffix == 1 {
            dir.join(format!("{stem}.{ext}"))
        } else {
            dir.join(format!("{stem}-{suffix}.{ext}"))
        };
        match std::fs::hard_link(tmp, &path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(crate::i18n_err::err_colon(
                    "创建导出文件失败",
                    "Failed to create export file",
                    e,
                ));
            }
        }
    }
    Err(crate::i18n::pick(
        "同名导出文件过多，请稍后重试",
        "Too many exports with this name. Try again later.",
    )
    .into())
}

/// 转义 Markdown 表格单元格文本：将换行折叠为单空格、转义 `|` 并裁剪首尾空白。
pub fn escape_markdown_cell(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        match ch {
            '\r' | '\n' => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
            '|' => {
                out.push_str("\\|");
                prev_space = false;
            }
            _ => {
                out.push(ch);
                prev_space = ch == ' ';
            }
        }
    }
    out.trim().to_string()
}

/// 将 Unix 秒时间戳与 UTC 偏移秒数格式化为 `YYYYMMDD-HHMMSS` 紧凑本地时间戳。
pub fn format_compact_local_timestamp(unix_secs: i64, offset_secs: i64) -> String {
    let local = unix_secs.saturating_add(offset_secs);
    let days = local.div_euclid(86_400);
    let sec_of_day = local.rem_euclid(86_400) as u32;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let base_year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = base_year + i64::from(month <= 2);
    let hh = sec_of_day / 3600;
    let mm = (sec_of_day % 3600) / 60;
    let ss = sec_of_day % 60;
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        year, month, day, hh, mm, ss
    )
}

/// 生成当前本机时区的 `YYYYMMDD-HHMMSS` 紧凑时间戳。
pub fn compact_local_timestamp_now() -> String {
    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_compact_local_timestamp(unix_secs, crate::release_date::local_utc_offset_secs())
}

/// 为导出文件生成防同秒覆写的唯一路径：优先 `{stem}.{ext}`，冲突时依次尝试 `{stem}-2.{ext}`、`{stem}-3.{ext}`…（上限 1000）。
pub fn unique_export_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if std::fs::symlink_metadata(&first).is_err() {
        return first;
    }
    for suffix in 2..=1000 {
        let candidate = dir.join(format!("{stem}-{suffix}.{ext}"));
        if std::fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-1001.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_shortening_requires_a_complete_directory_component() {
        let home = Path::new("/Users/林 林/");
        let short = |s: &str| shorten_with_home(Path::new(s), Some(home));
        assert_eq!(short("/Users/林 林"), "~");
        assert_eq!(short("/Users/林 林/"), "~");
        assert_eq!(short("/Users/林 林//代码/ Demo "), "~/代码/ Demo ");
        for raw in [
            "/Users/林 林2/代码",
            "/Users/林 林.backup",
            "/Users/林 林/../Other",
            "Users/林 林/代码",
        ] {
            assert_eq!(short(raw), raw);
        }
        let raw = "/Users/林 林/代码";
        for invalid in [None, Some(Path::new("")), Some(Path::new("Users"))] {
            assert_eq!(shorten_with_home(Path::new(raw), invalid), raw);
        }
    }

    #[test]
    fn home_expansion_keeps_repeated_slashes_relative_and_round_trips() {
        let home = Path::new("/Users/alice");
        let expand = |s: &str| expand_with_home(s, Some(home));
        assert_eq!(expand("~"), home);
        assert_eq!(expand("~///"), home);
        assert_eq!(expand("~//tmp/report"), home.join("tmp/report"));
        assert_eq!(expand("~other/Desktop"), Path::new("~other/Desktop"));
        assert_eq!(expand("/tmp/~"), Path::new("/tmp/~"));
        assert_eq!(expand("~/../other"), home.join("../other"));
        assert_eq!(expand_with_home("~/src", None), Path::new("~/src"));
        let path = home.join("Projects/示例 App/ data ");
        assert_eq!(expand(&shorten_with_home(&path, Some(home))), path);
    }

    #[test]
    fn escape_markdown_cell_collapses_newlines_escapes_pipes_and_trims() {
        assert_eq!(escape_markdown_cell("  hello | world  "), "hello \\| world");
        assert_eq!(
            escape_markdown_cell("line1\r\nline2\n\nline3"),
            "line1 line2 line3"
        );
        assert_eq!(escape_markdown_cell(" a |\r\nb "), "a \\| b");
    }

    #[test]
    fn format_compact_local_timestamp_formats_utc_and_utc_plus_8() {
        assert_eq!(
            format_compact_local_timestamp(1_700_000_000, 0),
            "20231114-221320"
        );
        assert_eq!(
            format_compact_local_timestamp(1_700_000_000, 8 * 3600),
            "20231115-061320"
        );
    }

    #[test]
    fn concurrent_exports_preserve_existing_files_and_links() {
        use std::fs;
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = crate::update_verify::create_secure_temp_dir("appcycle-export").expect("dir");
        let original = dir.join("report.json");
        let link = dir.join("report-2.json");
        fs::write(&original, "original").expect("seed");
        symlink(&original, &link).expect("link");

        let (first, second) = std::thread::scope(|scope| {
            let worker = scope.spawn(|| write_unique_export(&dir, "report", "json", b"one"));
            let other = write_unique_export(&dir, "report", "json", b"two").expect("second");
            (worker.join().expect("join").expect("first"), other)
        });
        let mut paths = [first.clone(), second.clone()];
        paths.sort();
        assert_eq!(
            paths,
            [dir.join("report-3.json"), dir.join("report-4.json")]
        );
        for path in [&first, &second] {
            let mode = fs::metadata(path).expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert_eq!(fs::read(first).expect("first data"), b"one");
        assert_eq!(fs::read(second).expect("second data"), b"two");
        assert_eq!(fs::read(&original).expect("unchanged"), b"original");
        assert_eq!(fs::read_link(link).expect("still a link"), original);
        assert_eq!(fs::read_dir(&dir).expect("entries").count(), 4);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn inventory_reports_keep_each_writer_and_reject_primary_links() {
        use crate::i18n::Locale;
        use std::fs;
        use std::os::unix::fs::{PermissionsExt, symlink};
        use std::sync::Barrier;

        let base = crate::update_verify::create_secure_temp_dir("inventory").expect("dir");
        let dir = base.join("reports");
        let barrier = Barrier::new(2);
        let save = |data: &[u8]| {
            barrier.wait();
            write_inventory_report(&dir, "startup", "md", data, Locale::En).expect("report")
        };
        let (one, two) = std::thread::scope(|scope| {
            let writer = scope.spawn(|| save(b"one"));
            let two = save(b"two");
            (writer.join().expect("join"), two)
        });
        assert_ne!(one, two);
        assert!(dir.join("startup.md").is_file());
        assert!(dir.join("startup-2.md").is_file());
        for path in [&one, &two] {
            let mode = fs::metadata(path).expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        symlink(&one, dir.join("apps.csv")).expect("link");
        assert!(write_inventory_report(&dir, "apps", "csv", b"new", Locale::En).is_err());
        assert!(!dir.join("apps-2.csv").exists());
        assert_eq!(fs::read(one).expect("one"), b"one");
        assert_eq!(fs::read(two).expect("two"), b"two");
        assert_eq!(fs::read_dir(&dir).expect("entries").count(), 3);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn unique_export_path_handles_no_conflict_single_and_multiple_collisions() {
        let dir = crate::update_verify::create_secure_temp_dir("appcycle-fs-unique")
            .expect("create temp dir");

        let p1 = unique_export_path(&dir, "AppCycle-Export-20261231-210000", "json");
        assert_eq!(
            p1.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-Export-20261231-210000.json")
        );
        std::fs::write(&p1, "{}").expect("write first");

        let p2 = unique_export_path(&dir, "AppCycle-Export-20261231-210000", "json");
        assert_eq!(
            p2.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-Export-20261231-210000-2.json")
        );
        std::fs::write(&p2, "{}").expect("write second");

        let p3 = unique_export_path(&dir, "AppCycle-Export-20261231-210000", "json");
        assert_eq!(
            p3.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-Export-20261231-210000-3.json")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
