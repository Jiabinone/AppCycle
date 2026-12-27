//! 已验签 `.pkg` 更新包的 `root:wheel 0700` 隔离区二次哈希/签名/公证闭环复验与静默安装。

use std::path::Path;

use crate::sparkle::UpdateOutcome;
use crate::update_verify::{
    MAX_UPDATE_DOWNLOAD_BYTES, contains_symlink_recursive, extract_team_id, read_app_version_info,
    verify_and_open_pkg, verify_pkg_signature_for_app,
};

const ROOT_PKG_INSTALL_PERL: &str = r#"
use strict;
use warnings;
use Fcntl qw(O_RDONLY O_WRONLY O_CREAT O_EXCL O_NOFOLLOW);
use File::Temp qw(tempdir);

$SIG{INT} = $SIG{TERM} = $SIG{HUP} = sub { exit 1; };

my ($src, $expected_team, $expected_sha256) = @ARGV;
die "bad args\n" unless defined($src)
    && $src !~ /[\0\r\n]/
    && $src =~ m{\A/}
    && defined($expected_team)
    && $expected_team =~ /\A[A-Za-z0-9]{10}\z/
    && defined($expected_sha256)
    && $expected_sha256 =~ /\A[a-f0-9]{64}\z/;

my $rdir;
my $created_rdir = 0;
END {
    if ($created_rdir && defined($rdir)) {
        my @est = lstat($rdir);
        if (@est && !-l _ && -d _ && $est[4] == 0 && (($est[2] & 0777) == 0700)) {
            system('/bin/rm', '-rf', '--', $rdir);
        }
    }
}

my @tst = lstat('/private/tmp');
die "root stage unsafe\n" unless (@tst && !-l _ && -d _ && $tst[4] == 0 && (($tst[2] & 01000) != 0));
$rdir = tempdir('.appcycle_pkg_root_XXXXXXXX', DIR => '/private/tmp', CLEANUP => 0);
chmod(0700, $rdir) or die "root stage unsafe\n";
my @rst = lstat($rdir);
die "root stage unsafe\n" unless (@rst && !-l _ && -d _ && $rst[4] == 0 && (($rst[2] & 0777) == 0700));
$created_rdir = 1;

my $max_bytes = 2 * 1024 * 1024 * 1024;
sysopen(my $in, $src, O_RDONLY | O_NOFOLLOW) or die "source pkg open failed\n";
my @sst = stat($in) or do { close($in); die "source pkg stat failed\n"; };
if (!-f _ || $sst[7] <= 0 || $sst[7] > $max_bytes) {
    close($in);
    die "source pkg type or size invalid\n";
}

my $staged = "$rdir/payload.pkg";
sysopen(my $out, $staged, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0600) or do {
    close($in);
    die "stage create failed\n";
};
my $copied = 0;
my $buf = '';
while (1) {
    my $r = sysread($in, $buf, 1048576);
    if (!defined($r)) { close($in); close($out); die "stage read failed\n"; }
    last if $r == 0;
    $copied += $r;
    if ($copied > $max_bytes) { close($in); close($out); die "source pkg size invalid\n"; }
    my $off = 0;
    while ($off < $r) {
        my $w = syswrite($out, $buf, $r - $off, $off);
        if (!defined($w) || $w <= 0) { close($in); close($out); die "stage write failed\n"; }
        $off += $w;
    }
}
close($in);
close($out) or die "stage close failed\n";

open(my $sh, '-|', '/usr/bin/shasum', '-a', '256', '--', $staged) or die "shasum exec failed\n";
my $sha_line = <$sh> // '';
close($sh);
die "shasum failed\n" if ($? != 0);
my ($actual_sha) = ($sha_line =~ /\A([A-Fa-f0-9]{64})\b/);
$actual_sha = lc($actual_sha // '');
die "pkg sha256 mismatch\n" unless (length($actual_sha) == 64 && $actual_sha eq $expected_sha256);

open(my $ph, '-|', '/usr/sbin/pkgutil', '--check-signature', $staged) or die "pkgutil exec failed\n";
my $sig_out = do { local $/; <$ph> // '' };
close($ph);
die "pkgutil verify failed\n" if ($? != 0 || $sig_out !~ /^\s*Status:\s+signed by a developer certificate issued by Apple\b/m);

my $team = '';
my $in_chain = 0;
for my $line (split(/\n/, $sig_out)) {
    if ($line =~ /\A\s*Certificate Chain:/) { $in_chain = 1; next; }
    if ($in_chain && $line =~ /\A\s*1\..*\(([A-Za-z0-9]{10})\)\s*\z/) {
        $team = $1;
        last;
    }
}
die "pkg team id mismatch ($team vs $expected_team)\n" unless ($team eq $expected_team);

system('/usr/sbin/spctl', '--assess', '--type', 'install', $staged) == 0 or die "spctl notarize check failed\n";
system('/usr/sbin/installer', '-pkg', $staged, '-target', '/') == 0 or die "installer failed\n";
"#;

/// 对已在完整性校验时刻锚定 `pinned_sha256` 的 `.pkg`/`.mpkg` 执行签名预检与隔离区静默安装：
/// - 若提供了在 `verify_update_package_integrity` 同刻锚定的 `pinned_sha256` 且为常规单文件 `.pkg`：
///   在 root 侧以 `O_RDONLY | O_NOFOLLOW` + `fstat` 限量拷入 `0700` 隔离区，闭环复验锚定 `pinned_sha256` + `pkgutil` 签名 + `Team ID` + `spctl` 公证后再执行 `installer`；
/// - 对目录型 `.mpkg` 或交互式安装包，回退系统图形安装器引导升级。
pub(crate) fn verify_and_install_pkg_silently_or_open<F>(
    pkg_path: &Path,
    app_path: &Path,
    app_name: &str,
    raw_name: &str,
    pinned_sha256: Option<&str>,
    on_progress: &mut F,
) -> Result<UpdateOutcome, String>
where
    F: FnMut(f32, &str),
{
    if !pkg_path.is_absolute() {
        return Err(crate::i18n::pick(
            "安装包路径必须为绝对路径",
            "Installer package path must be absolute",
        )
        .into());
    }
    let meta = std::fs::symlink_metadata(pkg_path).map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("无法校验安装包文件", "Unable to inspect installer package"),
            e
        )
    })?;
    if meta.file_type().is_symlink() || (meta.is_dir() && contains_symlink_recursive(pkg_path)) {
        return Err(crate::i18n::pick(
            "安装包包含符号链接，已安全中止安装",
            "Installer package contains symlinks; installation aborted safely",
        )
        .into());
    }
    verify_pkg_signature_for_app(pkg_path, app_path)?;

    if meta.is_file()
        && meta.len() > 0
        && meta.len() <= MAX_UPDATE_DOWNLOAD_BYTES
        && let Some(sha256_hex) = pinned_sha256
    {
        let old_team = extract_team_id(app_path);
        if let (Some(pkg_str), Some(expected_team)) = (pkg_path.to_str(), old_team.as_deref()) {
            on_progress(
                0.93,
                crate::i18n::pick(
                    "等待指纹/管理员授权静默安装更新…",
                    "Waiting for Touch ID / administrator authorization to install update silently…",
                ),
            );
            let script_b64 = crate::fs_utils::encode_base64(ROOT_PKG_INSTALL_PERL.as_bytes());
            let reason = match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => format!("安装 {} 更新", app_name),
                crate::i18n::Locale::En => format!("Install {} update", app_name),
            };
            if let Ok(out) = crate::brew_askpass::run_sudo_privileged_command(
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
                    pkg_str,
                    expected_team,
                    sha256_hex,
                ],
            ) {
                if out.status.success() {
                    let new_version = read_app_version_info(app_path)
                        .map(|(v, bv)| match bv {
                            Some(b) if b.starts_with(&format!("{}.", v)) => b,
                            _ => v,
                        })
                        .unwrap_or_else(|| crate::i18n::pick("最新版本", "Latest").into());
                    on_progress(1.0, crate::i18n::pick("更新完成", "Update complete"));
                    return Ok(UpdateOutcome::Updated { new_version });
                }
                let raw_stderr = String::from_utf8_lossy(&out.stderr);
                if let Some(auth_err) = crate::brew_askpass::classify_sudo_auth_failure(&raw_stderr)
                {
                    return Err(auth_err.to_string());
                }
                let stderr = raw_stderr.to_ascii_lowercase();
                if stderr.contains("team id mismatch")
                    || stderr.contains("pkg sha256 mismatch")
                    || stderr.contains("pkgutil verify failed")
                    || stderr.contains("spctl notarize check failed")
                    || stderr.contains("root stage unsafe")
                    || stderr.contains("source pkg")
                {
                    return Err(crate::i18n::pick(
                        "root 隔离区二次哈希、签名或公证复验未通过，已安全中止安装",
                        "Secondary hash, signature, or notarization verification in root staging failed; installation aborted safely",
                    )
                    .into());
                }
            }
        }
    }

    let saved_name = verify_and_open_pkg(pkg_path, app_path, raw_name)?;
    on_progress(
        1.0,
        crate::i18n::pick("正在打开安装器…", "Opening installer…"),
    );
    Ok(UpdateOutcome::OpenedExternally {
        message: match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => {
                format!("已验签并保存 {} 至「下载」，正在启动安装器", saved_name)
            }
            crate::i18n::Locale::En => {
                format!(
                    "Verified and saved {} to Downloads; launching installer",
                    saved_name
                )
            }
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn root_pkg_install_perl_compiles_cleanly() {
        let script_b64 = crate::fs_utils::encode_base64(ROOT_PKG_INSTALL_PERL.as_bytes());
        let check = format!(
            "/usr/bin/env -i PATH=/usr/bin:/bin /usr/bin/perl -MMIME::Base64 -e 'my $c=decode_base64(shift @ARGV); open(my $fh, \"|-\", \"/usr/bin/perl\", \"-c\") or exit 1; print $fh $c; close($fh) or exit 1;' '{}'",
            script_b64
        );
        let out = Command::new("/bin/sh")
            .args(["-c", &check])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "ROOT_PKG_INSTALL_PERL syntax error: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
