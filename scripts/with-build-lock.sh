#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "Usage: $0 <command> [args...]" >&2
  exit 2
fi

LOCK_PATH="${APPCYCLE_BUILD_LOCK_PATH:-/tmp/appcycle-build.lock}"

# 跨 worktree 共享主仓热 target/：串行锁下复用已编译的 gpui / objc2-app-kit 等三方依赖，
# 避免每个隔离 worktree 重复冷编译数百个 crate。
if [ "${APPCYCLE_DISABLE_SHARED_TARGET:-0}" != "1" ] && [ -z "${CARGO_TARGET_DIR:-}" ]; then
  if [ -n "${APPCYCLE_SHARED_TARGET_DIR:-}" ]; then
    export CARGO_TARGET_DIR="$APPCYCLE_SHARED_TARGET_DIR"
  elif GIT_COMMON_DIR="$(git rev-parse --git-common-dir 2>/dev/null || true)" && [ -n "$GIT_COMMON_DIR" ]; then
    COMMON_ABS="$(cd "$GIT_COMMON_DIR" && pwd)"
    if [ "$(basename "$COMMON_ABS")" = ".git" ]; then
      export CARGO_TARGET_DIR="$(dirname "$COMMON_ABS")/target"
    fi
  fi
fi

# 共享热 target 下默认保留增量编译；仅在显式请求时启用 sccache（会禁用 incremental）。
if [ "${APPCYCLE_ENABLE_SCCACHE:-0}" = "1" ] && [ -z "${RUSTC_WRAPPER:-}" ]; then
  if SCCACHE_BIN="$(command -v sccache 2>/dev/null)"; then
    export RUSTC_WRAPPER="$SCCACHE_BIN"
    export CARGO_INCREMENTAL=0
  fi
fi

run_target() {
  if [ "${APPCYCLE_STRICT_BG_QOS:-0}" = "1" ] && [ "${APPCYCLE_BG_QOS_APPLIED:-0}" != "1" ] && [ -x /usr/sbin/taskpolicy ]; then
    export APPCYCLE_BG_QOS_APPLIED=1
    exec /usr/sbin/taskpolicy -b -- "$@"
  fi
  # 使用 nice -n 10 温和让出前台交互优先级，同时保留 Apple Silicon P-Core 满速编译能力。
  if [ "${APPCYCLE_BG_QOS:-0}" = "1" ] && [ "${APPCYCLE_BG_QOS_APPLIED:-0}" != "1" ] && [ -x /usr/bin/nice ]; then
    export APPCYCLE_BG_QOS_APPLIED=1
    exec /usr/bin/nice -n 10 -- "$@"
  fi
  exec "$@"
}

if [ "${APPCYCLE_BUILD_LOCK_HELD:-0}" = "1" ]; then
  run_target "$@"
fi

exec python3 - "$LOCK_PATH" "$@" <<'PY'
import errno
import fcntl
import os
import subprocess
import sys
import time

lock_path = sys.argv[1]
info_path = f"{lock_path}.info"
cmd = sys.argv[2:]

os.makedirs(os.path.dirname(lock_path) or "/tmp", exist_ok=True)
lock_fd = os.open(lock_path, os.O_CREAT | os.O_RDWR, 0o666)

wait_start = time.monotonic()
last_report = 0.0
while True:
    try:
        fcntl.flock(lock_fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        break
    except BlockingIOError:
        pass
    except OSError as exc:
        if exc.errno not in (errno.EAGAIN, errno.EACCES, errno.EWOULDBLOCK):
            raise
    waited = time.monotonic() - wait_start
    if waited - last_report >= 10.0:
        last_report = waited
        holder = "unknown"
        try:
            with open(info_path, "r", encoding="utf-8") as fh:
                holder = fh.read().strip() or "unknown"
        except OSError:
            pass
        sys.stderr.write(f"[build-lock] waiting ({waited:.0f}s) for holder: {holder}\n")
        sys.stderr.flush()
    time.sleep(0.25)

cmd_preview = " ".join(cmd)[:160]
try:
    with open(info_path, "w", encoding="utf-8") as fh:
        fh.write(f"pid={os.getpid()} cwd={os.getcwd()} cmd={cmd_preview}\n")
except OSError:
    pass

env = os.environ.copy()
env["APPCYCLE_BUILD_LOCK_HELD"] = "1"

# 跨 worktree 共享热 CARGO_TARGET_DIR 时，若本次构建切换了 worktree，主动刷新本地 crate
# 入口源码 mtime，避免 Cargo 误判旧 worktree 产物为 Fresh 并链接过期符号。
target_dir = env.get("CARGO_TARGET_DIR", "").strip()
uses_cargo = any(
    arg == "cargo"
    or arg.endswith("/cargo")
    or arg == "scripts/check.sh"
    or arg.endswith("/scripts/check.sh")
    for arg in cmd
)
if target_dir and uses_cargo:
    try:
        cwd = os.getcwd()
        stamp_path = os.path.join(target_dir, ".appcycle-last-worktree")
        prev_cwd = None
        try:
            with open(stamp_path, "r", encoding="utf-8") as fh:
                prev_cwd = fh.read().strip()
        except OSError:
            pass
        if prev_cwd != cwd:
            for entry in ("crates/appcycle-core/src/lib.rs", "src/main.rs"):
                if os.path.exists(entry):
                    try:
                        os.utime(entry, None)
                    except OSError:
                        pass
            os.makedirs(target_dir, exist_ok=True)
            with open(stamp_path, "w", encoding="utf-8") as fh:
                fh.write(cwd)
    except OSError:
        pass

if (
    env.get("APPCYCLE_STRICT_BG_QOS") == "1"
    and env.get("APPCYCLE_BG_QOS_APPLIED") != "1"
    and os.access("/usr/sbin/taskpolicy", os.X_OK)
):
    env["APPCYCLE_BG_QOS_APPLIED"] = "1"
    cmd = ["/usr/sbin/taskpolicy", "-b", "--", *cmd]
elif (
    env.get("APPCYCLE_BG_QOS") == "1"
    and env.get("APPCYCLE_BG_QOS_APPLIED") != "1"
    and os.access("/usr/bin/nice", os.X_OK)
):
    env["APPCYCLE_BG_QOS_APPLIED"] = "1"
    cmd = ["/usr/bin/nice", "-n", "10", "--", *cmd]

try:
    proc = subprocess.run(cmd, env=env)
    sys.exit(proc.returncode)
finally:
    try:
        os.unlink(info_path)
    except OSError:
        pass
    try:
        fcntl.flock(lock_fd, fcntl.LOCK_UN)
    finally:
        os.close(lock_fd)
PY
