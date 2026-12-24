use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use plist::Value;

use crate::fs_utils::{escape_applescript_string, expand_home, home_dir, shorten_home};
use crate::models::{StartupItem, StartupScope};
use crate::trash::remove_item;

/// 校验 launchd label 合法性（防止注入或以 `-` 开头被误当成命令参数）。
pub fn is_valid_launchd_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 200
        && !label.starts_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn ensure_root_owned_daemons_dir() -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let dir = Path::new("/Library/LaunchDaemons");
    let meta = std::fs::symlink_metadata(dir)
        .map_err(|e| format!("无法检查 /Library/LaunchDaemons: {}", e))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("/Library/LaunchDaemons 不是合法的实体目录".into());
    }
    if meta.uid() != 0 || (meta.mode() & 0o022) != 0 {
        return Err("/Library/LaunchDaemons 目录权限异常（非 root 或可被其他用户写入）".into());
    }
    Ok(())
}

fn read_plist_real_label(path: &Path) -> Option<String> {
    let val = Value::from_file(path).ok()?;
    val.as_dictionary()?
        .get("Label")?
        .as_string()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// 强白名单校验：仅允许操作 `~/Library/LaunchAgents/` 或 `/Library/LaunchDaemons/` 下的常规 `.plist` 文件，
/// 严防路径穿越、控制字符、Apple 系统文件、符号链接替换与管理员提权脚本误伤其他文件。
pub fn is_allowed_startup_plist(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    if raw.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return false;
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if fname.starts_with('.')
        || fname.starts_with('-')
        || fname.to_lowercase().starts_with("com.apple.")
        || !fname.ends_with(".plist")
        || !fname
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    let in_allowed_dir = if parent == Path::new("/Library/LaunchDaemons") {
        true
    } else if let Some(home) = home_dir() {
        parent == home.join("Library/LaunchAgents")
    } else {
        false
    };
    if !in_allowed_dir {
        return false;
    }
    // 如果文件已存在，严禁为符号链接（防止提权脚本跟随软链删除/改写系统文件）
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return false;
    }
    true
}

/// 严格校验目标 plist 是非符号链接的常规文件，且其规范化真实路径仍位于白名单目录内。
fn ensure_regular_startup_plist(path: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|_| format!("配置文件不存在：{}", path.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("拒绝操作符号链接自启动文件：{}", path.display()));
    }
    if !meta.file_type().is_file() {
        return Err(format!("配置文件不是常规文件：{}", path.display()));
    }
    let canon = path
        .canonicalize()
        .map_err(|e| format!("无法解析配置文件真实路径: {}", e))?;
    if !is_allowed_startup_plist(&canon) {
        return Err(format!(
            "配置文件真实路径超出白名单目录：{}",
            canon.display()
        ));
    }
    Ok(())
}

/// 解析 `launchctl list` 输出，返回 `label -> PID` 映射（跳过未运行的 `-` 行）。
pub fn parse_launchctl_list(output: &str) -> HashMap<String, u32> {
    let mut map = HashMap::new();
    for line in output.lines().skip(1) {
        let mut parts = line.split_whitespace();
        let Some(pid_str) = parts.next() else {
            continue;
        };
        let Some(_status) = parts.next() else {
            continue;
        };
        let Some(label) = parts.next() else {
            continue;
        };
        if let Ok(pid) = pid_str.parse::<u32>() {
            map.insert(label.to_string(), pid);
        }
    }
    map
}

fn running_launchd_pids() -> HashMap<String, u32> {
    let Ok(out) = Command::new("/bin/launchctl").arg("list").output() else {
        return HashMap::new();
    };
    if !out.status.success() {
        return HashMap::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_launchctl_list(&text)
}

/// 校验自启动项指向的可执行文件是否已失效：
/// 仅检查 `/` 或 `~/` 开头的绝对路径；像 `sh`、`env` 这类 PATH 内命令默认视为有效。
pub fn binary_is_missing(program: &str) -> bool {
    let trimmed = program.trim();
    if trimmed.is_empty() {
        return false;
    }
    if !trimmed.starts_with('/') && !trimmed.starts_with("~/") {
        return false;
    }
    !expand_home(trimmed).exists()
}

/// 移除自启动配置文件（先尝试 `launchctl unload`，再移入废纸篓或永久删除）。
pub fn remove_startup_item(path_str: &str, label: &str, use_trash: bool) -> Result<(), String> {
    if label.to_lowercase().starts_with("com.apple.") {
        return Err("系统核心服务受白名单保护，禁止移除".into());
    }
    let path = expand_home(path_str);
    if !is_allowed_startup_plist(&path) {
        return Err(format!("不允许操作非白名单自启动路径：{}", path.display()));
    }
    ensure_regular_startup_plist(&path)?;
    let effective_label = read_plist_real_label(&path).unwrap_or_else(|| label.to_string());
    if effective_label.to_lowercase().starts_with("com.apple.") {
        return Err("目标 plist 属于 Apple 系统核心服务，禁止移除".into());
    }
    if path.to_string_lossy().starts_with("/Library/") {
        if !is_valid_launchd_label(&effective_label) {
            return Err("非法的 LaunchDaemon Label，拒绝提权操作".into());
        }
        ensure_root_owned_daemons_dir()?;
        // 使用系统内置 /usr/bin/perl 的 lstat + O_NOFOLLOW 消除检查与执行间的软链竞态
        let perl_src = r#"use strict; use warnings; use Fcntl qw(O_RDONLY O_NOFOLLOW);
my ($p, $lbl) = @ARGV;
my @ds = lstat('/Library/LaunchDaemons') or die "lstat dir failed\n";
die "dir symlink or non-root\n" if (-l _ || !-d _ || $ds[4] != 0 || ($ds[2] & 0022));
sysopen(my $fh, $p, O_RDONLY | O_NOFOLLOW) or die "open failed\n";
my @fs = stat($fh) or die "stat failed\n";
die "not regular file\n" unless -f _;
close($fh);
system('/bin/launchctl', 'bootout', "system/$lbl");
unlink($p) or die "unlink failed: $!\n";"#;
        let escaped_path = path.to_string_lossy().replace('\'', "'\\''");
        let escaped_label = effective_label.replace('\'', "'\\''");
        let shell_cmd = format!(
            "/usr/bin/perl -e '{}' -- '{}' '{}'",
            perl_src.replace('\'', "'\\''"),
            escaped_path,
            escaped_label
        );
        let script = format!(
            "do shell script \"{}\" with administrator privileges",
            escape_applescript_string(&shell_cmd)
        );
        let out = Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(&script)
            .output()
            .map_err(|e| format!("无法发起管理员授权: {}", e))?;
        if out.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.contains("User canceled") || stderr.contains("-128") {
            return Err("已取消管理员授权".into());
        }
        return Err(if stderr.is_empty() {
            "移除系统级 LaunchDaemon 失败".into()
        } else {
            stderr
        });
    }

    let _ = Command::new("/bin/launchctl")
        .args(["unload", "-w"])
        .arg(&path)
        .output();
    remove_item(&path.to_string_lossy(), use_trash)
}

/// 真实启用/禁用用户级 LaunchAgent（通过 `launchctl` + plist `Disabled` 字段）。
pub fn toggle_startup_item(path_str: &str, label: &str, enable: bool) -> Result<(), String> {
    if label.to_lowercase().starts_with("com.apple.") {
        return Err("系统核心服务受白名单保护，禁止操作".into());
    }
    let path = expand_home(path_str);
    if !is_allowed_startup_plist(&path) {
        return Err(format!("不允许操作非白名单自启动路径：{}", path.display()));
    }
    ensure_regular_startup_plist(&path)?;
    let effective_label = read_plist_real_label(&path).unwrap_or_else(|| label.to_string());
    if effective_label.to_lowercase().starts_with("com.apple.") {
        return Err("目标 plist 属于 Apple 系统核心服务，禁止操作".into());
    }
    if path.to_string_lossy().starts_with("/Library/") {
        if !is_valid_launchd_label(&effective_label) {
            return Err("非法的 LaunchDaemon Label，拒绝提权操作".into());
        }
        ensure_root_owned_daemons_dir()?;
        let disabled_val = if enable { "false" } else { "true" };
        let perl_src = r#"use strict; use warnings; use Fcntl qw(O_RDONLY O_WRONLY O_CREAT O_EXCL O_NOFOLLOW);
my ($p, $lbl, $dis, $en) = @ARGV;
my @ds = lstat('/Library/LaunchDaemons') or die "lstat dir failed\n";
die "dir symlink or non-root\n" if (-l _ || !-d _ || $ds[4] != 0 || ($ds[2] & 0022));
sysopen(my $in, $p, O_RDONLY | O_NOFOLLOW) or die "open failed\n";
my @st = stat($in) or die "stat failed\n";
die "not regular file\n" unless -f _;
my $orig_mode = $st[2] & 0777;
my $orig_uid = $st[4];
my $orig_gid = $st[5];
local $/;
my $data = <$in>;
close($in);
my $tmp = "$p.appcycle.$$";
sysopen(my $out, $tmp, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0600) or die "tmp failed\n";
print $out $data or die "write failed\n";
close($out);
my $rc = system('/usr/bin/plutil', '-replace', 'Disabled', '-bool', $dis, $tmp);
if ($rc != 0) { unlink($tmp); die "plutil failed\n"; }
sysopen(my $tfh, $tmp, O_RDONLY | O_NOFOLLOW) or do { unlink($tmp); die "reopen tmp failed\n"; };
chown($orig_uid, $orig_gid, $tfh) == 1 or do { close($tfh); unlink($tmp); die "fchown failed\n"; };
chmod($orig_mode, $tfh) == 1 or do { close($tfh); unlink($tmp); die "fchmod failed\n"; };
close($tfh);
rename($tmp, $p) or do { unlink($tmp); die "rename failed\n"; };
if ($en eq '1') {
  system('/bin/launchctl', 'enable', "system/$lbl");
  system('/bin/launchctl', 'bootstrap', 'system', $p);
} else {
  system('/bin/launchctl', 'disable', "system/$lbl");
  system('/bin/launchctl', 'bootout', "system/$lbl");
}"#;
        let escaped_path = path.to_string_lossy().replace('\'', "'\\''");
        let escaped_label = effective_label.replace('\'', "'\\''");
        let en_flag = if enable { "1" } else { "0" };
        let shell_cmd = format!(
            "/usr/bin/perl -e '{}' -- '{}' '{}' '{}' '{}'",
            perl_src.replace('\'', "'\\''"),
            escaped_path,
            escaped_label,
            disabled_val,
            en_flag
        );
        let script = format!(
            "do shell script \"{}\" with administrator privileges",
            escape_applescript_string(&shell_cmd)
        );
        let out = Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(&script)
            .output()
            .map_err(|e| format!("无法发起管理员授权: {}", e))?;
        if out.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.contains("User canceled") || stderr.contains("-128") {
            return Err("已取消管理员授权".into());
        }
        return Err(if stderr.is_empty() {
            "系统级 LaunchDaemon 切换失败".into()
        } else {
            stderr
        });
    }

    // 更新 plist 的 Disabled 字段
    let mut val = Value::from_file(&path).map_err(|e| format!("解析 plist 失败: {}", e))?;
    if let Some(dict) = val.as_dictionary_mut() {
        dict.insert("Disabled".to_string(), Value::Boolean(!enable));
        if enable {
            dict.insert("RunAtLoad".to_string(), Value::Boolean(true));
        }
    }
    let mut xml_buf = Vec::new();
    val.to_writer_xml(&mut xml_buf)
        .map_err(|e| format!("序列化 plist 失败: {}", e))?;
    crate::fs_utils::write_file_atomic_nofollow(&path, &xml_buf, 0o644)
        .map_err(|e| format!("写入 plist 失败: {}", e))?;

    // 调用 launchctl load / unload 立即生效
    let action = if enable { "load" } else { "unload" };
    let out = Command::new("/bin/launchctl")
        .args([action, "-w"])
        .arg(&path)
        .output()
        .map_err(|e| format!("调用 launchctl 失败: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        // 部分现代 LaunchAgent 已改由 smappservice 托管，plist 改写成功即返回友好提示
        if stderr.is_empty() {
            Ok(())
        } else {
            Err(format!("plist 已更新，launchctl 返回：{}", stderr))
        }
    }
}

/// 真实扫描用户 LaunchAgents 与系统级 LaunchDaemons plist。
pub fn scan_startup_items() -> Vec<StartupItem> {
    let mut dirs = vec![(
        PathBuf::from("/Library/LaunchDaemons"),
        StartupScope::SystemDaemon,
    )];
    if let Some(home) = home_dir() {
        dirs.insert(
            0,
            (home.join("Library/LaunchAgents"), StartupScope::UserAgent),
        );
    }

    let running_pids = running_launchd_pids();
    let mut items = Vec::new();
    let mut next_id = 1usize;

    for (dir, scope) in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("plist") {
                continue;
            }
            let Ok(val) = Value::from_file(&path) else {
                continue;
            };
            let Some(dict) = val.as_dictionary() else {
                continue;
            };
            let label = dict
                .get("Label")
                .and_then(Value::as_string)
                .map(str::to_string)
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("unknown")
                        .to_string()
                });
            let disabled = dict
                .get("Disabled")
                .and_then(Value::as_boolean)
                .unwrap_or(false);
            let run_at_load = dict
                .get("RunAtLoad")
                .and_then(Value::as_boolean)
                .unwrap_or(true);
            let protected = label.starts_with("com.apple.");
            let publisher = label
                .split('.')
                .nth(1)
                .map(|s| s.to_string())
                .unwrap_or_else(|| "未知发布者".into());
            let (program_path, description) =
                if let Some(prog) = dict.get("Program").and_then(Value::as_string) {
                    (Some(prog.to_string()), format!("启动程序：{}", prog))
                } else if let Some(arr) = dict.get("ProgramArguments").and_then(Value::as_array) {
                    let first = arr.first().and_then(Value::as_string).unwrap_or("");
                    let p_opt = if first.is_empty() {
                        None
                    } else {
                        Some(first.to_string())
                    };
                    (p_opt, format!("启动命令：{}", first))
                } else {
                    (None, "后台 Launchd 任务配置".into())
                };
            let missing_binary = program_path
                .as_deref()
                .map(binary_is_missing)
                .unwrap_or(false);
            let running_pid = running_pids.get(&label).copied();

            items.push(StartupItem {
                id: next_id,
                name: label,
                publisher,
                path: shorten_home(&path),
                scope,
                enabled: !disabled && run_at_load,
                protected,
                description,
                program_path,
                missing_binary,
                running_pid,
            });
            next_id += 1;
        }
    }

    items.sort_by(|a, b| {
        b.missing_binary
            .cmp(&a.missing_binary)
            .then(a.protected.cmp(&b.protected))
            .then(b.running_pid.is_some().cmp(&a.running_pid.is_some()))
            .then(b.enabled.cmp(&a.enabled))
            .then(
                a.display_name()
                    .to_lowercase()
                    .cmp(&b.display_name().to_lowercase()),
            )
    });
    items
}
