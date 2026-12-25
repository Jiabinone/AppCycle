/// 静态只读内联 Perl 临时守护脚本（零磁盘脚本文件，通过 Base64 + `env -i` 透传杜绝环境变量注入与 TOCTOU）：
/// - 强制重置 `%ENV`，`POSIX::setsid()` + 忽略 `SIGHUP`/`SIGPIPE` + `umask(0077)`；
/// - 严格校验会话目录 `0700`、属主与非软链；
/// - `sysopen(O_RDONLY|O_NOFOLLOW)` 限量读取 128B 校验 64B hex token（`0600`/属主），读完强制 `unlink` 确认成功；
/// - `chdir($dir)` 后绑定相对路径 `'s'`（彻底避免 `sun_path[104]` 截断），拒绝已有节点；
/// - 每次 `accept` 均通过 macOS `LOCAL_PEERCRED` 校验对端 UID、带 2s 超时与 4096B 上限读取，
///   并以常量时间 XOR 比对 256-bit 令牌；
/// - 仅接受白名单 `PING` / `LOCK` / `TOGGLE` / `REMOVE` / `REMOVE_EXT` / `DUMP_BTM`
///   （高破坏性 `resetbtm` 不复用会话，独立单次提权）；
/// - 10s 未完成首次握手、300s 无操作或父进程退出即自动 `unlink('s')` + `rmdir($dir)`。
pub(crate) fn helper_perl_source() -> &'static str {
    r#"use strict;
use warnings;
use POSIX ();
use Fcntl qw(O_RDONLY O_WRONLY O_CREAT O_EXCL O_NOFOLLOW);
use File::Temp qw(mktemp);
use IO::Socket::UNIX;
use IO::Select;
use MIME::Base64 qw(encode_base64);

%ENV = (PATH => '/usr/bin:/bin:/usr/sbin:/sbin');
$SIG{HUP} = 'IGNORE';
$SIG{PIPE} = 'IGNORE';
eval { POSIX::setsid() };
umask(0077);
my ($dir, $parent_pid, $caller_uid, $caller_gid, $ttl) = @ARGV;
die "bad args\n" unless defined($ttl) && $parent_pid =~ /^\d+$/ && $caller_uid =~ /^\d+$/ && $caller_gid =~ /^\d+$/ && $ttl =~ /^\d+$/;

my @ds0 = lstat($dir) or die "lstat session dir failed\n";
die "session dir unsafe\n" if (-l _ || !-d _ || $ds0[4] != $caller_uid || ($ds0[2] & 0077));
chdir($dir) or die "chdir failed\n";

sysopen(my $tf, 't', O_RDONLY | O_NOFOLLOW) or die "open token failed\n";
my @ts = stat($tf) or die "stat token failed\n";
die "token unsafe\n" if (!-f _ || $ts[4] != $caller_uid || ($ts[2] & 0077));
my $secret = '';
my $tn = read($tf, $secret, 128);
close($tf);
unlink('t') == 1 or die "unlink token failed\n";
die "bad token\n" unless defined($tn) && $tn > 0 && $tn <= 66;
$secret =~ s/[\r\n]+$//g;
die "bad token\n" unless length($secret) == 64 && $secret =~ /^[0-9a-f]{64}$/;

my @existing_sock = lstat('s');
die "socket already exists\n" if @existing_sock;
my $server = IO::Socket::UNIX->new(
    Type   => SOCK_STREAM,
    Local  => 's',
    Listen => 8,
) or die "bind socket failed: $!\n";
my @ss = lstat('s') or die "lstat socket failed\n";
die "not socket\n" unless -S _;
chown($caller_uid, $caller_gid, 's') == 1 or die "chown socket failed\n";
chmod(0600, 's') == 1 or die "chmod socket failed\n";

sub const_eq {
    my ($a, $b) = @_;
    return 0 unless defined($a) && defined($b) && length($a) == length($b);
    my $diff = 0;
    for my $i (0 .. length($a) - 1) {
        $diff |= ord(substr($a, $i, 1)) ^ ord(substr($b, $i, 1));
    }
    return $diff == 0;
}

sub check_peer_uid {
    my ($client) = @_;
    my $cred = getsockopt($client, 0, 1);
    return 0 unless defined($cred) && length($cred) >= 8;
    my ($ver, $puid) = unpack('LL', $cred);
    return ($ver == 0 && $puid == $caller_uid);
}

sub read_bounded_line {
    my ($client) = @_;
    my $csel = IO::Select->new($client);
    my $buf = '';
    my $deadline = time() + 2;
    while (length($buf) < 4096) {
        my $rem = $deadline - time();
        last if $rem <= 0;
        my @r = $csel->can_read($rem);
        last unless @r;
        my $chunk = '';
        my $n = sysread($client, $chunk, 4096 - length($buf));
        last unless defined($n) && $n > 0;
        $buf .= $chunk;
        last if index($buf, "\n") >= 0;
    }
    my $nl = index($buf, "\n");
    return undef if $nl < 0;
    return substr($buf, 0, $nl);
}

sub reap_child {
    my ($pid, $fh) = @_;
    kill('TERM', $pid);
    for (1 .. 3) {
        my $w = waitpid($pid, POSIX::WNOHANG());
        if ($w == $pid || $w == -1) {
            close($fh);
            return;
        }
        select(undef, undef, undef, 0.1);
    }
    kill('KILL', $pid);
    close($fh);
    waitpid($pid, 0);
}

sub run_cmd_bounded {
    my ($timeout, $limit, @cmd) = @_;
    my $pid = open(my $fh, '-|', @cmd);
    return (0, "open failed") unless defined $pid;
    my $bsel = IO::Select->new($fh);
    my $buf = '';
    my $deadline = time() + $timeout;
    while (1) {
        my $rem = $deadline - time();
        if ($rem <= 0) {
            reap_child($pid, $fh);
            return (0, "timeout");
        }
        my @r = $bsel->can_read($rem);
        if (!@r) {
            reap_child($pid, $fh);
            return (0, "timeout");
        }
        my $chunk = '';
        my $n = sysread($fh, $chunk, 65536);
        if (!defined($n)) {
            reap_child($pid, $fh);
            return (0, "read failed");
        }
        last if $n == 0;
        if (length($buf) + $n > $limit) {
            reap_child($pid, $fh);
            return (0, "output too large");
        }
        $buf .= $chunk;
    }
    my $ok = close($fh);
    return (0, "exit non-zero") unless $ok;
    return (1, $buf);
}

sub check_root_dir {
    my ($d) = @_;
    my @ds = lstat($d) or return "lstat dir failed";
    return "dir symlink or non-root" if (-l _ || !-d _ || $ds[4] != 0 || ($ds[2] & 0022));
    return "";
}

sub check_target {
    my ($p, $lbl) = @_;
    return "invalid path" unless defined($p)
        && $p !~ /[\x00-\x1f\x7f]/
        && $p =~ m{^/Library/LaunchDaemons/([^/]+)\.plist$}
        && index($p, '..') == -1;
    my $base = $1;
    return "invalid filename" if ($base =~ /^[.-]/ || lc($base) =~ /^com\.apple\./);
    return "invalid label" unless defined($lbl)
        && length($lbl) > 0 && length($lbl) <= 200
        && $lbl !~ /^-/
        && $lbl =~ /^[A-Za-z0-9._-]+$/
        && lc($lbl) !~ /^com\.apple\./;
    my $lerr = check_root_dir('/Library');
    return $lerr if $lerr ne "";
    return check_root_dir('/Library/LaunchDaemons');
}

sub verify_plist_real_label {
    my ($p, $lbl) = @_;
    my ($ok, $real) = run_cmd_bounded(5, 1024, '/usr/bin/plutil', '-extract', 'Label', 'raw', '-o', '-', '--', $p);
    return "plutil label failed" unless $ok;
    $real =~ s/^\s+|\s+$//g;
    return "empty plist label" unless length($real) > 0;
    return "apple label protected" if lc($real) =~ /^com\.apple\./;
    return "label mismatch" unless $real eq $lbl;
    return "";
}

sub check_ext_target {
    my ($p) = @_;
    return "invalid ext path" unless defined($p)
        && $p !~ /[\x00-\x1f\x7f]/
        && index($p, '..') == -1
        && $p =~ m{^(/Library/(?:QuickLook|Spotlight|Input Methods))/([^/]+)$};
    my ($dir, $base) = ($1, $2);
    return "invalid ext filename" if ($base =~ /^[.-]/ || lc($base) =~ /^com\.apple\./);
    if ($dir eq '/Library/QuickLook') {
        return "invalid ext suffix" unless $base =~ /\.qlgenerator$/i;
    } elsif ($dir eq '/Library/Spotlight') {
        return "invalid ext suffix" unless $base =~ /\.mdimporter$/i;
    } elsif ($dir eq '/Library/Input Methods') {
        return "invalid ext suffix" unless $base =~ /\.(?:app|bundle)$/i;
    } else {
        return "invalid ext dir";
    }
    my $lerr = check_root_dir('/Library');
    return $lerr if $lerr ne "";
    my $derr = check_root_dir($dir);
    return $derr if $derr ne "";
    my @ts = lstat($p) or return "target not found";
    return "target is symlink or not dir" if (-l _ || !-d _);
    my $contents = "$p/Contents";
    my @cs = lstat($contents) or return "contents missing";
    return "contents is symlink or not dir" if (-l _ || !-d _);
    my $plist = "$contents/Info.plist";
    my @ps = lstat($plist) or return "info plist missing";
    return "plist is symlink or not regular file" if (-l _ || !-f _);
    my ($ok, $bid) = run_cmd_bounded(5, 1024, '/usr/bin/plutil', '-extract', 'CFBundleIdentifier', 'raw', '-o', '-', '--', $plist);
    return "plutil bid failed" unless $ok;
    $bid =~ s/^\s+|\s+$//g;
    return "empty bundle id" unless length($bid) > 0;
    return "apple bundle protected" if lc($bid) =~ /^com\.apple\./;
    return "";
}

sub do_toggle {
    my ($en, $lbl, $p) = @_;
    return "ERR invalid enable flag" unless defined($en) && ($en eq '0' || $en eq '1');
    my $err = check_target($p, $lbl);
    return "ERR $err" if $err ne "";
    sysopen(my $in, $p, O_RDONLY | O_NOFOLLOW) or return "ERR open failed";
    my @st = stat($in) or do { close($in); return "ERR stat failed"; };
    if (!-f _) { close($in); return "ERR not regular file"; }
    if ($st[4] != 0 || ($st[2] & 0022)) { close($in); return "ERR plist unsafe owner or mode"; }
    if ($st[7] > 2 * 1024 * 1024) { close($in); return "ERR plist too large"; }
    my $orig_dev = $st[0];
    my $orig_ino = $st[1];
    my $orig_mode = $st[2] & 0777;
    my $orig_uid = $st[4];
    my $orig_gid = $st[5];
    my $data = '';
    my $read_n = read($in, $data, 2 * 1024 * 1024 + 1);
    close($in);
    return "ERR plist read failed" unless defined($read_n) && $read_n <= 2 * 1024 * 1024;
    my $dis = ($en eq '1') ? 'false' : 'true';
    my $tmp = mktemp("$p.appcycle.XXXXXXXX");
    sysopen(my $out, $tmp, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0600) or return "ERR tmp failed";
    print $out $data or do { close($out); unlink($tmp); return "ERR write failed"; };
    close($out) or do { unlink($tmp); return "ERR close tmp failed"; };
    my $lerr = verify_plist_real_label($tmp, $lbl);
    if ($lerr ne "") { unlink($tmp); return "ERR $lerr"; }
    my $rc = system('/usr/bin/plutil', '-replace', 'Disabled', '-bool', $dis, '--', $tmp);
    if ($rc != 0) { unlink($tmp); return "ERR plutil failed"; }
    sysopen(my $tfh, $tmp, O_RDONLY | O_NOFOLLOW) or do { unlink($tmp); return "ERR reopen tmp failed"; };
    if (chown($orig_uid, $orig_gid, $tfh) != 1 || chmod($orig_mode, $tfh) != 1) {
        close($tfh); unlink($tmp); return "ERR fchown/fchmod failed";
    }
    close($tfh);
    my @cur_st = lstat($p);
    if (!@cur_st || -l _ || $cur_st[0] != $orig_dev || $cur_st[1] != $orig_ino) {
        unlink($tmp);
        return "ERR target plist changed during toggle";
    }
    rename($tmp, $p) or do { unlink($tmp); return "ERR rename failed"; };
    if ($en eq '1') {
        my $r1 = system('/bin/launchctl', 'enable', "system/$lbl");
        return "ERR launchctl enable failed" if $r1 != 0;
        my $r2 = system('/bin/launchctl', 'bootstrap', 'system', $p);
        my $e2 = $r2 >> 8;
        # 37: Operation already in progress / already bootstrapped
        return "ERR launchctl bootstrap failed ($e2)" if ($r2 != 0 && $e2 != 37);
    } else {
        my $r1 = system('/bin/launchctl', 'disable', "system/$lbl");
        return "ERR launchctl disable failed" if $r1 != 0;
        my $r2 = system('/bin/launchctl', 'bootout', "system/$lbl");
        my $e2 = $r2 >> 8;
        # 3: No such process, 5: I/O error (未加载), 113: Could not find specified service
        return "ERR launchctl bootout failed ($e2)" if ($r2 != 0 && $e2 != 3 && $e2 != 5 && $e2 != 113);
    }
    return "OK toggled";
}

sub do_remove {
    my ($lbl, $p) = @_;
    my $err = check_target($p, $lbl);
    return "ERR $err" if $err ne "";
    sysopen(my $fh, $p, O_RDONLY | O_NOFOLLOW) or return "ERR open failed";
    my @fs = stat($fh) or do { close($fh); return "ERR stat failed"; };
    close($fh);
    return "ERR not regular file" unless -f _;
    return "ERR plist unsafe owner or mode" if ($fs[4] != 0 || ($fs[2] & 0022));
    my $lerr = verify_plist_real_label($p, $lbl);
    return "ERR $lerr" if $lerr ne "";
    my $rb = system('/bin/launchctl', 'bootout', "system/$lbl");
    my $eb = $rb >> 8;
    # 3: No such process, 5: I/O error (未加载), 113: Could not find specified service
    return "ERR launchctl bootout failed ($eb)" if ($rb != 0 && $eb != 3 && $eb != 5 && $eb != 113);
    unlink($p) == 1 or return "ERR unlink failed: $!";
    return "OK removed";
}

sub do_remove_ext {
    my ($p) = @_;
    my $err = check_ext_target($p);
    return "ERR $err" if $err ne "";
    my $rc = system('/bin/rm', '-rf', '--', $p);
    return "ERR rm failed" if $rc != 0;
    return "OK removed_ext";
}

sub do_dump_btm {
    my ($ok, $res) = run_cmd_bounded(15, 4 * 1024 * 1024, '/usr/bin/sfltool', 'dumpbtm');
    return "ERR sfltool $res" unless $ok;
    return "OK " . encode_base64($res, '');
}

my $sel = IO::Select->new($server);
my $started = time();
my $last_active = $started;
my $handshaked = 0;
my $running = 1;

while ($running) {
    last if kill(0, $parent_pid) == 0;
    my $now = time();
    last if (!$handshaked && ($now - $started) >= 10);
    last if ($now - $last_active) >= $ttl;
    my @ready = $sel->can_read(1);
    for my $s (@ready) {
        my $client = $s->accept();
        next unless $client;
        if (!check_peer_uid($client)) {
            print $client "ERR peer uid mismatch\n";
            close($client);
            next;
        }
        my $line = read_bounded_line($client);
        if (defined $line) {
            $line =~ s/\r$//;
            my @parts = split(/\t/, $line, -1);
            my $tok = shift(@parts) // '';
            if (!const_eq($tok, $secret)) {
                print $client "ERR unauthorized\n";
            } else {
                my $op = shift(@parts) // '';
                if ($op eq 'PING') {
                    $handshaked = 1;
                    my $rem = $ttl - (time() - $last_active);
                    $rem = 0 if $rem < 0;
                    print $client "OK $rem\n";
                } elsif ($op eq 'LOCK') {
                    print $client "OK locked\n";
                    $running = 0;
                } elsif ($op eq 'TOGGLE') {
                    $handshaked = 1;
                    my ($en, $lbl, $p) = @parts;
                    my $res = do_toggle($en, $lbl, $p);
                    $last_active = time() if $res =~ /^OK/;
                    print $client "$res\n";
                } elsif ($op eq 'REMOVE') {
                    $handshaked = 1;
                    my ($lbl, $p) = @parts;
                    my $res = do_remove($lbl, $p);
                    $last_active = time() if $res =~ /^OK/;
                    print $client "$res\n";
                } elsif ($op eq 'REMOVE_EXT') {
                    $handshaked = 1;
                    my ($p) = @parts;
                    my $res = do_remove_ext($p);
                    $last_active = time() if $res =~ /^OK/;
                    print $client "$res\n";
                } elsif ($op eq 'DUMP_BTM') {
                    $handshaked = 1;
                    if (@parts) {
                        print $client "ERR unexpected args\n";
                    } else {
                        my $res = do_dump_btm();
                        $last_active = time() if $res =~ /^OK/;
                        print $client "$res\n";
                    }
                } else {
                    print $client "ERR unknown op\n";
                }
            }
        }
        close($client);
    }
}

close($server);
unlink('s');
chdir('/');
rmdir($dir);
"#
}
