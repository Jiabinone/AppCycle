use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn shorten_home(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    if let Some(home) = home_dir() {
        let hs = home.to_string_lossy();
        if let Some(rest) = s.strip_prefix(hs.as_ref()) {
            return format!("~{}", rest);
        }
    }
    s
}

pub fn expand_home(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = home_dir()
    {
        return home.join(rest);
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
        return (0, "未知".into());
    };
    let now = SystemTime::now();
    let secs = now
        .duration_since(t)
        .or_else(|_| Ok::<_, std::time::SystemTimeError>(std::time::Duration::from_secs(0)))
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86_400) as u32;
    let label = if days == 0 {
        "今天".into()
    } else if days == 1 {
        "昨天".into()
    } else if days < 30 {
        format!("{} 天前", days)
    } else if days < 365 {
        format!("{} 个月前", days / 30)
    } else {
        format!("{} 年前", days / 365)
    };
    (days, label)
}

pub fn now_timestamp_label() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mins = (secs / 60) % 60;
    let hours = ((secs / 3600) + 8) % 24;
    format!("今天 {:02}:{:02}", hours, mins)
}

/// 通过探测 `~/Library/Safari` 等受 TCC 保护的目录估算完全磁盘访问权限状态。
pub fn check_full_disk_access() -> bool {
    let Some(home) = home_dir() else {
        return false;
    };
    let probes = [
        home.join("Library/Safari"),
        home.join("Library/Application Support/com.apple.TCC"),
    ];
    for p in probes {
        if p.exists() && std::fs::read_dir(&p).is_ok() {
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
