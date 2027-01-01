use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::fs_utils::expand_home;

#[cfg(target_os = "macos")]
const O_NOFOLLOW_FLAG: i32 = 0x0100;
#[cfg(not(target_os = "macos"))]
const O_NOFOLLOW_FLAG: i32 = 0x20000;

/// 栈式遍历目录树，通过单句柄 `O_NOFOLLOW` + `fchmod` 为当前用户拥有的只读目录（如 Go `~/go/pkg/mod` 的 `0555` 目录）补齐写权限，
/// 严禁跟随任何符号链接，避免误修改目录树外部文件权限。
fn make_tree_writable_nofollow(root: &Path) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(meta) = std::fs::symlink_metadata(&dir) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let mode = meta.permissions().mode();
        if mode & 0o200 == 0
            && let Ok(file) = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(O_NOFOLLOW_FLAG)
                .open(&dir)
        {
            let _ = file.set_permissions(std::fs::Permissions::from_mode(mode | 0o700));
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let child = entry.path();
            let Ok(cmeta) = std::fs::symlink_metadata(&child) else {
                continue;
            };
            if cmeta.file_type().is_symlink() {
                continue;
            }
            if cmeta.is_dir() {
                stack.push(child);
            }
        }
    }
}

fn resolve_canonical_best_effort(path: &Path) -> PathBuf {
    if let Ok(c) = path.canonicalize() {
        return c;
    }
    let mut missing = Vec::new();
    let mut cur = path;
    while !cur.exists() {
        let Some(name) = cur.file_name() else {
            return path.to_path_buf();
        };
        missing.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            return path.to_path_buf();
        };
        cur = parent;
    }
    let mut resolved = cur.canonicalize().unwrap_or_else(|_| cur.to_path_buf());
    for part in missing.into_iter().rev() {
        resolved.push(part);
    }
    resolved
}

fn protection_key(path: &Path) -> String {
    let mut raw = path.to_string_lossy().to_lowercase();
    if raw.len() > 1 {
        raw.truncate(raw.trim_end_matches('/').len());
    }
    raw
}

pub(crate) fn is_protected_system_location(path: &Path) -> bool {
    is_system_key(&protection_key(path))
}

fn is_system_key(trimmed: &str) -> bool {
    const PROTECTED_EXACT_DIRS: &[&str] = &[
        "/",
        "/applications",
        "/library",
        "/users",
        "/private",
        "/var",
        "/private/var",
    ];
    if PROTECTED_EXACT_DIRS.contains(&trimmed) {
        return true;
    }
    const PROTECTED_TREES: &[&str] = &[
        "/system",
        "/usr",
        "/bin",
        "/sbin",
        "/etc",
        "/private/etc",
        "/dev",
        "/library/apple",
        "/private/var/db",
        "/var/db",
        "/applications/safari.app",
    ];
    PROTECTED_TREES.iter().any(|p| {
        trimmed == *p
            || trimmed
                .strip_prefix(p)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

fn is_protected_normalized(path: &Path) -> bool {
    let trimmed = protection_key(path);
    if is_system_key(&trimmed) {
        return true;
    }
    let Some(home) = crate::fs_utils::home_dir() else {
        return false;
    };
    let home_canon = resolve_canonical_best_effort(&home);
    let raw = home_canon.to_string_lossy().to_lowercase();
    let h_low = raw.trim_end_matches('/');
    trimmed == h_low
        || trimmed == format!("{h_low}/library")
        || trimmed == format!("{h_low}/desktop")
        || trimmed == format!("{h_low}/documents")
        || trimmed == format!("{h_low}/downloads")
}

/// 强保护白名单：严禁移入废纸篓、卸载或瘦身系统级关键路径，
/// 统一拦截 `..` 穿越、大小写变体与符号链接指向受保护目录的绕过。
pub fn is_protected_path(path: &Path) -> bool {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return true;
    }
    if is_protected_normalized(path) {
        return true;
    }
    let canonical = resolve_canonical_best_effort(path);
    if is_protected_normalized(&canonical) {
        return true;
    }
    if let Ok(target) = std::fs::read_link(path) {
        let abs_target = if target.is_absolute() {
            target
        } else if let Some(parent) = path.parent() {
            parent.join(target)
        } else {
            target
        };
        if is_protected_normalized(&resolve_canonical_best_effort(&abs_target)) {
            return true;
        }
    }
    false
}

/// 经 macOS Finder 原生 AppleScript 移入废纸篓（路径经 `argv` 传递，无脚本拼接注入）：
/// 当目标位于 `/Applications` 且属主为 `root:wheel`（常见于 `.pkg` / App Store 安装应用）时，
/// Finder 会自动弹出原生 Touch ID / 密码认证窗口完成删除，避免纯 CLI `/usr/bin/trash` 直接 Permission denied。
fn move_to_trash_via_finder(path: &Path) -> Result<(), String> {
    const SCRIPT: &str = r#"on run argv
        set targetPath to item 1 of argv
        tell application "Finder" to delete POSIX file targetPath
    end run"#;
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", SCRIPT, "--"])
        .arg(path)
        .output()
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("无法调用 osascript", "Unable to invoke osascript"),
                e
            )
        })?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            crate::i18n::pick(
                "移入废纸篓失败（用户取消认证或项目仍被占用）",
                "Failed to move to Trash (authorization canceled or item is in use)",
            )
            .into()
        } else {
            stderr
        })
    }
}

/// 安全移入 macOS 废纸篓：
/// 优先使用系统内置 `/usr/bin/trash`（无阻塞式弹窗、支持撤销还原）；
/// 若遇到管理员属主权限不足或系统未提供 `/usr/bin/trash`，自动回退至 Finder 原生移入废纸篓（可自动唤起系统认证框）。
pub fn move_to_trash(path_str: &str) -> Result<(), String> {
    if path_str.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err(crate::i18n::pick(
            "路径包含非法控制字符，拒绝删除",
            "Path contains invalid control characters; deletion denied",
        )
        .into());
    }
    let path = expand_home(path_str);
    if !path.is_absolute() {
        return Err(format!(
            "{}{}",
            crate::i18n::pick(
                "仅支持绝对路径移入废纸篓：",
                "Only absolute paths can be moved to Trash: "
            ),
            path.display()
        ));
    }
    if std::fs::symlink_metadata(&path).is_err() {
        return Ok(());
    }
    if is_protected_path(&path) {
        return Err(format!(
            "{}{}",
            crate::i18n::pick(
                "受系统保护的路径，拒绝删除：",
                "System-protected path; deletion denied: "
            ),
            path.display()
        ));
    }

    // 注意：macOS 原生 /usr/bin/trash 不支持 `--` 选项终止符（会把 `--` 当成文件名报错），
    // 上方已强制校验 path 为绝对路径（必以 `/` 开头），天然免疫 `-` 前缀选项注入。
    let native_trash = Path::new("/usr/bin/trash");
    if native_trash.exists() {
        let output = Command::new(native_trash)
            .arg(&path)
            .output()
            .map_err(|e| {
                format!(
                    "{}: {}",
                    crate::i18n::pick("无法调用 /usr/bin/trash", "Unable to invoke /usr/bin/trash"),
                    e
                )
            })?;
        if output.status.success() {
            return Ok(());
        }
        let trash_err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        // 遇到 root 属主应用（.pkg / App Store）或权限不足时，回退由 Finder 弹出原生系统认证框移入废纸篓
        if move_to_trash_via_finder(&path).is_ok() {
            return Ok(());
        }
        return Err(if trash_err.is_empty() {
            crate::i18n::pick(
                "项目正在使用中或无权限移入废纸篓",
                "Item is in use or lacks permission to move to Trash",
            )
            .into()
        } else {
            trash_err
        });
    }

    move_to_trash_via_finder(&path)
}

const PRIV_RM_PERL: &str = r#"
use strict;
use warnings;
use Fcntl qw(O_RDONLY O_DIRECTORY O_NOFOLLOW);

sub rmtree_in_cwd {
    my ($name, $parent_fd, $root_dev, $depth) = @_;
    die "recursion depth exceeded\n" if $depth > 64;
    die "unsafe entry\n" if ($name eq '' || $name eq '.' || $name eq '..' || index($name, '/') >= 0 || index($name, "\0") >= 0);
    my @st = lstat($name);
    return unless @st;
    if (-l _ || !-d _) {
        unlink($name) or die "unlink $name: $!\n";
        return;
    }
    die "cross-device mount blocked\n" if $st[0] != $root_dev;
    sysopen(my $dfd, $name, O_RDONLY | O_DIRECTORY | O_NOFOLLOW) or die "open subdir $name: $!\n";
    my @fst = stat($dfd) or do { close($dfd); die "stat subdir fd: $!\n"; };
    if (!-d _ || $fst[0] != $st[0] || $fst[1] != $st[1]) {
        close($dfd);
        die "subdir race blocked\n";
    }
    chmod(0700, $dfd);
    chdir($dfd) or do { close($dfd); die "fchdir subdir: $!\n"; };
    opendir(my $dh, '.') or do { chdir($parent_fd); close($dfd); die "opendir .: $!\n"; };
    my @entries = grep { $_ ne '.' && $_ ne '..' } readdir($dh);
    closedir($dh);
    for my $e (@entries) {
        rmtree_in_cwd($e, $dfd, $root_dev, $depth + 1);
    }
    chdir($parent_fd) or do { close($dfd); die "fchdir back: $!\n"; };
    close($dfd);
    rmdir($name) or die "rmdir $name: $!\n";
}

my $t = shift @ARGV;
die "bad target\n" unless defined($t)
    && $t !~ /[\0\r\n]/
    && $t =~ m{\A/(Applications|Library)/}
    && $t !~ m{/\.\.?(?:/|\z)}
    && $t !~ m{/\z};

my @parts = grep { length($_) > 0 } split(m{/}, $t);
die "bad depth\n" unless @parts >= 2;
my $fname = $parts[-1];
die "unsafe leaf name\n" if ($fname =~ /\A[.-]/);
my $fl = lc($fname);
die "protected name\n" if (
    $fl eq 'apple'
    || $fl eq 'diagnosticreports'
    || $fl eq 'crashreporter'
    || $fl eq 'updates'
    || $fl eq 'homebrew'
    || $fl eq 'caches'
    || $fl eq 'application support'
    || $fl eq 'appcycle'
    || $fl eq 'com.appcycle.desktop'
    || $fl eq 'safari.app'
    || $fl =~ /\Acom\.apple\./
);

my $parent = '/' . join('/', @parts[0 .. $#parts - 1]);
my $acc = '';
my ($last_dev, $last_ino) = (0, 0);
for my $seg (@parts[0 .. $#parts - 1]) {
    $acc .= '/' . $seg;
    my @pst = lstat($acc);
    die "ancestor missing\n" unless @pst;
    die "ancestor symlink blocked\n" if (-l _ || !-d _);
    ($last_dev, $last_ino) = ($pst[0], $pst[1]);
}

my $allowed = 0;
if ($parent eq '/Applications') {
    $allowed = 1 if ($fl =~ /\.app\z/ && $fl ne 'safari.app');
} elsif ($parent =~ m{\A/Applications/([^/]+)\z}) {
    my $vendor = lc($1);
    $allowed = 1 if ($vendor ne 'utilities' && $vendor !~ /\.app\z/ && $fl =~ /\.app\z/);
} elsif ($parent eq '/Library/Application Support' || $parent eq '/Library/Caches' || $parent eq '/Library/Logs' || $parent eq '/Library/PrivilegedHelperTools') {
    $allowed = 1;
} elsif ($parent eq '/Library/Preferences' || $parent eq '/Library/LaunchAgents' || $parent eq '/Library/LaunchDaemons') {
    $allowed = 1 if ($fl =~ /\.plist\z/);
} elsif ($parent eq '/Library/Saved Application State') {
    $allowed = 1 if ($fl =~ /\.savedstate\z/);
}
die "target not in whitelist\n" unless $allowed;

sysopen(my $pfd, $parent, O_RDONLY | O_DIRECTORY | O_NOFOLLOW) or die "open parent dir: $!\n";
my @fdst = stat($pfd) or die "stat parent fd: $!\n";
die "parent replaced race blocked\n" unless (-d _ && $fdst[0] == $last_dev && $fdst[1] == $last_ino);
chdir($pfd) or do { close($pfd); die "fchdir parent: $!\n"; };

my @st = lstat($fname);
if (!@st) {
    close($pfd);
    exit 0;
}
if (-l _ || !-d _) {
    unlink($fname) or do { close($pfd); die "unlink: $!\n"; };
    close($pfd);
    exit 0;
}
rmtree_in_cwd($fname, $pfd, $st[0], 0);
close($pfd);
"#;

fn is_blocked_privileged_leaf(fname_low: &str) -> bool {
    fname_low.is_empty()
        || fname_low.starts_with('.')
        || fname_low.starts_with('-')
        || fname_low.starts_with("com.apple.")
        || matches!(
            fname_low,
            "apple"
                | "diagnosticreports"
                | "crashreporter"
                | "updates"
                | "homebrew"
                | "caches"
                | "application support"
                | "appcycle"
                | "com.appcycle.desktop"
                | "safari.app"
        )
}

/// 解析并校验特权永久删除的规范化目标路径（父目录规范化消除软链 + 保留末尾条目名以便对软链仅做 `unlink`）。
fn resolve_allowed_privileged_remove_target(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return None;
    }
    let raw = path.to_string_lossy();
    if raw.is_empty()
        || raw.ends_with('/')
        || raw.chars().any(|c| matches!(c, '\0' | '\r' | '\n'))
        || is_protected_path(path)
    {
        return None;
    }
    let file_name = path.file_name()?.to_str()?;
    let fname_low = file_name.to_ascii_lowercase();
    if is_blocked_privileged_leaf(&fname_low) {
        return None;
    }
    let parent = path.parent()?;
    let canon_parent = resolve_canonical_best_effort(parent);
    let cp = canon_parent.to_string_lossy();
    let cp_trimmed = cp.trim_end_matches('/');

    let ok = if cp_trimmed == "/Applications" {
        fname_low.ends_with(".app") && fname_low != "safari.app"
    } else if let Some(vendor_seg) = cp_trimmed.strip_prefix("/Applications/") {
        let vendor_low = vendor_seg.to_ascii_lowercase();
        !vendor_seg.is_empty()
            && !vendor_seg.contains('/')
            && !vendor_seg.starts_with('.')
            && vendor_low != "utilities"
            && !vendor_low.ends_with(".app")
            && fname_low.ends_with(".app")
    } else {
        match cp_trimmed {
            "/Library/Application Support"
            | "/Library/Caches"
            | "/Library/Logs"
            | "/Library/PrivilegedHelperTools" => true,
            "/Library/Preferences" | "/Library/LaunchAgents" | "/Library/LaunchDaemons" => {
                fname_low.ends_with(".plist")
            }
            "/Library/Saved Application State" => fname_low.ends_with(".savedstate"),
            _ => false,
        }
    };
    if !ok {
        return None;
    }
    let resolved = canon_parent.join(file_name);
    if is_protected_path(&resolved) {
        return None;
    }
    Some(resolved)
}

/// 严格校验路径是否属于允许在 `PermissionDenied` 时通过 Touch ID / 管理员授权永久删除的系统级第三方应用或残留。
pub fn is_allowed_privileged_remove_target(path: &Path) -> bool {
    resolve_allowed_privileged_remove_target(path).is_some()
}

fn remove_permanently_with_privilege(path: &Path) -> Result<(), String> {
    let resolved = resolve_allowed_privileged_remove_target(path).ok_or_else(|| {
        crate::i18n::pick(
            "目标不在受信任的系统级第三方应用/残留白名单内，已拒绝特权永久删除",
            "Target is not in the trusted system third-party app/leftover allowlist; privileged deletion denied",
        )
        .to_string()
    })?;
    let path_str = resolved.to_str().ok_or_else(|| {
        crate::i18n::pick(
            "路径包含非 UTF-8 字符，拒绝特权删除",
            "Path contains non-UTF-8 characters; privileged deletion denied",
        )
        .to_string()
    })?;
    let item_name = resolved
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_else(|| crate::i18n::pick("系统级项目", "System item"));
    let script_b64 = crate::fs_utils::encode_base64(PRIV_RM_PERL.as_bytes());
    let reason = format!(
        "{} {}",
        crate::i18n::pick("永久删除", "Permanently delete"),
        item_name
    );
    let out = crate::brew_askpass::run_sudo_privileged_command(
        &reason,
        true,
        &[
            "/usr/bin/env",
            "-i",
            "PATH=/usr/bin:/bin:/usr/sbin:/sbin",
            "/usr/bin/perl",
            "-MMIME::Base64",
            "-e",
            "my $c=decode_base64(shift @ARGV); eval $c; die $@ if $@;",
            &script_b64,
            path_str,
        ],
    )?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if let Some(auth_err) = crate::brew_askpass::classify_sudo_auth_failure(&stderr) {
            return Err(auth_err.to_string());
        }
        let msg = stderr.trim();
        Err(if msg.is_empty() {
            crate::i18n::pick("特权永久删除失败", "Privileged permanent deletion failed").into()
        } else {
            format!(
                "{}{}",
                crate::i18n::pick(
                    "特权永久删除失败：",
                    "Privileged permanent deletion failed: "
                ),
                msg
            )
        })
    }
}

/// 安全永久删除（不经过废纸篓，不可还原）。
/// 仍严格经过 `is_protected_path` 白名单校验，对符号链接仅删除链接本身不递归穿透；
/// 当遇到 `root:wheel` 属主的 `/Applications/*.app` 或 `/Library` 白名单残留 `PermissionDenied` 时，
/// 自动通过 Touch ID 指纹或内置授权框提权删除。
pub fn remove_permanently(path_str: &str) -> Result<(), String> {
    if path_str.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err(crate::i18n::pick(
            "路径包含非法控制字符，拒绝删除",
            "Path contains invalid control characters; deletion denied",
        )
        .into());
    }
    let path = expand_home(path_str);
    if !path.is_absolute() {
        return Err(format!(
            "{}{}",
            crate::i18n::pick(
                "仅支持绝对路径删除：",
                "Only absolute paths can be deleted: "
            ),
            path.display()
        ));
    }
    let Ok(meta) = std::fs::symlink_metadata(&path) else {
        return Ok(());
    };
    if is_protected_path(&path) {
        return Err(format!(
            "{}{}",
            crate::i18n::pick(
                "受系统保护的路径，拒绝删除：",
                "System-protected path; deletion denied: "
            ),
            path.display()
        ));
    }
    let res = if meta.file_type().is_symlink() || meta.is_file() {
        std::fs::remove_file(&path)
    } else {
        match std::fs::remove_dir_all(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                make_tree_writable_nofollow(&path);
                std::fs::remove_dir_all(&path)
            }
            Err(e) => Err(e),
        }
    };
    match res {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            if is_allowed_privileged_remove_target(&path) {
                return remove_permanently_with_privilege(&path);
            }
            Err(crate::i18n::pick(
                "无权限删除该路径（非白名单系统目录），请点击「在 Finder 显示」核实后手动处理",
                "Permission denied (non-allowlisted system path); click Reveal in Finder to inspect and handle manually",
            )
            .into())
        }
        Err(e) => Err(format!(
            "{}{}",
            crate::i18n::pick("永久删除失败：", "Permanent deletion failed: "),
            e
        )),
    }
}

/// 根据设置统一执行删除：优先移入废纸篓，或在用户显式确认关闭保护后永久删除。
pub fn remove_item(path_str: &str, use_trash: bool) -> Result<(), String> {
    if use_trash {
        move_to_trash(path_str)
    } else {
        remove_permanently(path_str)
    }
}

/// 在 Finder 中打开并选中目标文件或应用。
pub fn reveal_in_finder(path_str: &str) -> Result<(), String> {
    let path = expand_home(path_str);
    if !path.exists() {
        return Err(format!(
            "{}{}",
            crate::i18n::pick("路径不存在：", "Path does not exist: "),
            path.display()
        ));
    }
    let status = Command::new("/usr/bin/open")
        .args(["-R", "--"])
        .arg(&path)
        .status()
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("无法调用 open", "Unable to invoke open"),
                e
            )
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::i18n::pick("在 Finder 中显示失败", "Failed to reveal in Finder").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_tree_protection_is_independent_of_personal_folders() {
        for path in [
            "/",
            "/USERS/",
            "/System/Documents",
            "/private/VAR/db/Desktop",
        ] {
            assert!(is_protected_system_location(Path::new(path)));
            assert!(is_protected_normalized(Path::new(path)));
        }
        for path in ["/Systematic/Documents", "/Users/demo/Downloads"] {
            assert!(!is_protected_system_location(Path::new(path)));
        }
    }

    #[test]
    fn remove_permanently_deletes_readonly_go_mod_tree_without_chmod_symlink_target() {
        let base = crate::update_verify::create_secure_temp_dir("appcycle-ro-tree")
            .expect("create temp dir");
        let outside = base.join("outside.txt");
        std::fs::write(&outside, b"keep").expect("write outside");
        std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o444))
            .expect("chmod outside");

        let mod_root = base.join("mod");
        let pkg_dir = mod_root.join("gopkg.in/demo@v1.0.0");
        std::fs::create_dir_all(&pkg_dir).expect("mkdir pkg");
        let ro_file = pkg_dir.join("go.mod");
        std::fs::write(&ro_file, b"module demo\n").expect("write ro file");
        std::os::unix::fs::symlink(&outside, pkg_dir.join("link_outside")).expect("symlink");

        // 模拟 Go mod cache：文件 0444、目录 0555
        std::fs::set_permissions(&ro_file, std::fs::Permissions::from_mode(0o444))
            .expect("chmod ro_file");
        std::fs::set_permissions(&pkg_dir, std::fs::Permissions::from_mode(0o555))
            .expect("chmod pkg_dir");

        remove_permanently(&mod_root.to_string_lossy()).expect("should delete readonly tree");
        assert!(!mod_root.exists());
        assert!(outside.exists());
        let out_mode = std::fs::symlink_metadata(&outside)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(out_mode, 0o444, "不得修改符号链接指向的外部文件权限");

        let _ = std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o600));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn privileged_remove_whitelist_allows_third_party_apps_and_blocks_apple_or_system_paths() {
        assert!(is_allowed_privileged_remove_target(Path::new(
            "/Applications/AdGuard.app"
        )));
        assert!(is_allowed_privileged_remove_target(Path::new(
            "/Library/Caches/com.adguard.mac.adguard"
        )));
        assert!(is_allowed_privileged_remove_target(Path::new(
            "/Library/Application Support/Microsoft"
        )));
        assert!(is_allowed_privileged_remove_target(Path::new(
            "/Library/Preferences/com.microsoft.autoupdate2.plist"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Applications"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Applications/Safari.app"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Applications/Utilities/Terminal.app"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Library/Caches/com.apple.Safari"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Library/Application Support/Apple"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Library/Logs/DiagnosticReports"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/System/Applications/Notes.app"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Applications/../etc/passwd"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Applications/HostApp.app/NestedHelper.app"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Library/Caches/com.appcycle.desktop"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Library/Logs/CrashReporter"
        )));
        assert!(!is_allowed_privileged_remove_target(Path::new(
            "/Library/Application Support/-dash"
        )));

        let syn = Command::new("/usr/bin/perl")
            .args(["-c", "-e", PRIV_RM_PERL])
            .output()
            .unwrap();
        assert!(
            syn.status.success(),
            "PRIV_RM_PERL syntax error: {}",
            String::from_utf8_lossy(&syn.stderr)
        );

        // 动态实测 `rmtree_in_cwd` 的逐层 fd 锚定删除：能删掉只读子目录且绝不跟随符号链接或修改目标目录权限
        let box_dir =
            crate::update_verify::create_secure_temp_dir("appcycle-priv-rm-fd").expect("temp");
        let victim_dir = box_dir.join("outside_victim");
        std::fs::create_dir_all(&victim_dir).unwrap();
        std::fs::write(victim_dir.join("secret.txt"), b"keep").unwrap();
        std::fs::set_permissions(&victim_dir, std::fs::Permissions::from_mode(0o555)).unwrap();

        let target_app = box_dir.join("Demo.app");
        let nested_ro = target_app.join("Contents/MacOS");
        std::fs::create_dir_all(&nested_ro).unwrap();
        std::fs::write(nested_ro.join("bin"), b"elf").unwrap();
        std::os::unix::fs::symlink(&victim_dir, target_app.join("Contents/link_to_victim"))
            .unwrap();
        std::fs::set_permissions(&nested_ro, std::fs::Permissions::from_mode(0o555)).unwrap();

        let fn_end = PRIV_RM_PERL
            .find("\nmy $t = shift @ARGV;")
            .expect("rmtree_in_cwd end");
        let harness = format!(
            "{}\nsysopen(my $pfd, $ARGV[0], O_RDONLY | O_DIRECTORY | O_NOFOLLOW) or die $!;\nchdir($pfd) or die $!;\nmy @st = lstat('Demo.app') or die $!;\nrmtree_in_cwd('Demo.app', $pfd, $st[0], 0);\nclose($pfd);\n",
            &PRIV_RM_PERL[..fn_end]
        );
        let run = Command::new("/usr/bin/perl")
            .args(["-e", &harness, box_dir.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "rmtree_in_cwd failed: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(!target_app.exists());
        assert!(victim_dir.join("secret.txt").exists());
        assert_eq!(
            std::fs::symlink_metadata(&victim_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o555
        );
        let _ = std::fs::set_permissions(&victim_dir, std::fs::Permissions::from_mode(0o700));
        let _ = std::fs::remove_dir_all(&box_dir);
    }
}
