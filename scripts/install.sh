#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="AppCycle"
SRC_APP="${ROOT_DIR}/dist/${APP_NAME}.app"
DEST_APP="/Applications/${APP_NAME}.app"
BACKUP_APP="/Applications/${APP_NAME}.app.appcycle_backup"
NO_LAUNCH=false
FAST_BUNDLE=false

for arg in "$@"; do
  case "$arg" in
    --no-launch) NO_LAUNCH=true ;;
    --fast) FAST_BUNDLE=true ;;
  esac
done

echo "[1/4] Building and signing ${APP_NAME}.app..."
if [[ "${FAST_BUNDLE}" == "true" ]]; then
  APPCYCLE_FAST_BUNDLE=1 "${ROOT_DIR}/scripts/bundle.sh"
else
  "${ROOT_DIR}/scripts/bundle.sh"
fi

echo "[2/4] Stopping running ${APP_NAME} instance (if any)..."
pkill -f '^/Applications/AppCycle\.app/Contents/MacOS/AppCycle$' 2>/dev/null || true
for _ in 1 2 3 4 5 6; do
  pgrep -f '^/Applications/AppCycle\.app/Contents/MacOS/AppCycle$' >/dev/null 2>&1 || break
  sleep 0.05
done

echo "[3/4] Installing to ${DEST_APP} with backup & rollback..."
rm -rf "${BACKUP_APP}"
HAS_BACKUP=false
if [[ -d "${DEST_APP}" ]]; then
  mv "${DEST_APP}" "${BACKUP_APP}"
  HAS_BACKUP=true
fi

if ditto "${SRC_APP}" "${DEST_APP}" && codesign --verify --deep --strict "${DEST_APP}"; then
  if [[ "${HAS_BACKUP}" == "true" ]]; then
    rm -rf "${BACKUP_APP}"
  fi
else
  echo "ERROR: Install or signature verification failed, rolling back..." >&2
  rm -rf "${DEST_APP}"
  if [[ "${HAS_BACKUP}" == "true" ]]; then
    mv "${BACKUP_APP}" "${DEST_APP}"
  fi
  exit 1
fi

echo "[4/4] Install complete: ${DEST_APP}"
du -sh "${DEST_APP}"

if [[ "${NO_LAUNCH}" == "false" ]]; then
  echo "Launching ${DEST_APP}..."
  open "${DEST_APP}"
fi
