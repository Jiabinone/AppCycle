#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "Usage: $0 <command> [args...]" >&2
  exit 2
fi

LOCK_PATH="${APPCYCLE_BUILD_LOCK_PATH:-/tmp/appcycle-build.lock}"

if [ "${APPCYCLE_DISABLE_SCCACHE:-0}" != "1" ] && [ -z "${RUSTC_WRAPPER:-}" ]; then
  if SCCACHE_BIN="$(command -v sccache 2>/dev/null)"; then
    export RUSTC_WRAPPER="$SCCACHE_BIN"
    export CARGO_INCREMENTAL=0
  fi
fi

run_target() {
  if [ "${APPCYCLE_BG_QOS:-0}" = "1" ] && [ "${APPCYCLE_BG_QOS_APPLIED:-0}" != "1" ] && [ -x /usr/sbin/taskpolicy ]; then
    export APPCYCLE_BG_QOS_APPLIED=1
    exec /usr/sbin/taskpolicy -b -- "$@"
  fi
  exec "$@"
}

if [ "${APPCYCLE_BUILD_LOCK_HELD:-0}" = "1" ]; then
  run_target "$@"
fi

exec python3 - "$LOCK_PATH" "$@" <<'PY'
import fcntl
import os
import subprocess
import sys

lock_path = sys.argv[1]
cmd = sys.argv[2:]

os.makedirs(os.path.dirname(lock_path) or "/tmp", exist_ok=True)
lock_fd = os.open(lock_path, os.O_CREAT | os.O_RDWR, 0o666)
fcntl.flock(lock_fd, fcntl.LOCK_EX)

env = os.environ.copy()
env["APPCYCLE_BUILD_LOCK_HELD"] = "1"

if (
    env.get("APPCYCLE_BG_QOS") == "1"
    and env.get("APPCYCLE_BG_QOS_APPLIED") != "1"
    and os.access("/usr/sbin/taskpolicy", os.X_OK)
):
    env["APPCYCLE_BG_QOS_APPLIED"] = "1"
    cmd = ["/usr/sbin/taskpolicy", "-b", "--", *cmd]

try:
    proc = subprocess.run(cmd, env=env)
    sys.exit(proc.returncode)
finally:
    try:
        fcntl.flock(lock_fd, fcntl.LOCK_UN)
    finally:
        os.close(lock_fd)
PY
