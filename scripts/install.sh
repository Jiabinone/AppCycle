#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="AppCycle"
SRC_APP="${ROOT_DIR}/dist/${APP_NAME}.app"
DEST_APP="/Applications/${APP_NAME}.app"
NO_LAUNCH=false

if [[ "${1:-}" == "--no-launch" ]]; then
  NO_LAUNCH=true
fi

echo "[1/4] Building and signing ${APP_NAME}.app..."
"${ROOT_DIR}/scripts/bundle.sh"

echo "[2/4] Stopping running ${APP_NAME} instance (if any)..."
pkill -f "AppCycle.app/Contents/MacOS/AppCycle" 2>/dev/null || true
sleep 0.6

echo "[3/4] Installing to ${DEST_APP}..."
rm -rf "${DEST_APP}"
ditto "${SRC_APP}" "${DEST_APP}"
xattr -dr com.apple.quarantine "${DEST_APP}" 2>/dev/null || true
codesign -v "${DEST_APP}"

echo "[4/4] Install complete: ${DEST_APP}"
du -sh "${DEST_APP}"

if [[ "${NO_LAUNCH}" == "false" ]]; then
  echo "Launching ${DEST_APP}..."
  open "${DEST_APP}"
fi
