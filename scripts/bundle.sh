#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="AppCycle"
APP_DIR="${ROOT_DIR}/dist/${APP_NAME}.app"
CONTENTS_DIR="${APP_DIR}/Contents"
MACOS_DIR="${CONTENTS_DIR}/MacOS"
RESOURCES_DIR="${CONTENTS_DIR}/Resources"

cd "${ROOT_DIR}"

echo "[1/4] Building binary..."
if [[ "${APPCYCLE_FAST_BUNDLE:-0}" == "1" ]]; then
  cargo build --locked
  BIN_SRC="${ROOT_DIR}/target/debug/appcycle"
else
  cargo build --locked --release
  BIN_SRC="${ROOT_DIR}/target/release/appcycle"
fi

echo "[2/4] Creating bundle structure at ${APP_DIR}..."
rm -rf "${APP_DIR}"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}"

cp "${BIN_SRC}" "${MACOS_DIR}/${APP_NAME}"
if [[ "${APPCYCLE_FAST_BUNDLE:-0}" == "1" ]]; then
  strip -x "${MACOS_DIR}/${APP_NAME}" 2>/dev/null || true
fi
cp "${ROOT_DIR}/assets/AppCycle.icns" "${RESOURCES_DIR}/AppCycle.icns"
cp "${ROOT_DIR}/assets/icon_128.png" "${RESOURCES_DIR}/icon_128.png"
cp "${ROOT_DIR}/assets/icon_dark_128.png" "${RESOURCES_DIR}/icon_dark_128.png"

echo "[3/4] Writing Info.plist..."
cat > "${CONTENTS_DIR}/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>zh_CN</string>
    <key>CFBundleLocalizations</key>
    <array>
        <string>zh_CN</string>
        <string>en</string>
    </array>
    <key>CFBundleDisplayName</key>
    <string>AppCycle</string>
    <key>CFBundleExecutable</key>
    <string>AppCycle</string>
    <key>CFBundleIconFile</key>
    <string>AppCycle</string>
    <key>CFBundleIdentifier</key>
    <string>com.appcycle.desktop</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>AppCycle</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.19</string>
    <key>CFBundleVersion</key>
    <string>20</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.utilities</string>
</dict>
</plist>
PLIST

echo "[4/4] Signing ${APP_DIR}..."
SIGN_ID="${APPCYCLE_CODESIGN_IDENTITY:-}"
if [[ -z "${SIGN_ID}" ]]; then
  if security find-identity -v -p codesigning 2>/dev/null | grep -F '"AppCycle Local Dev"' >/dev/null; then
    SIGN_ID="AppCycle Local Dev"
  fi
fi

if [[ -n "${SIGN_ID}" ]]; then
  echo "Using explicit code signing identity: ${SIGN_ID}"
  codesign --force --deep --options runtime --sign "${SIGN_ID}" "${APP_DIR}"
else
  echo "Using ad-hoc signature (-). Set APPCYCLE_CODESIGN_IDENTITY='<identity>' or create a self-signed cert named 'AppCycle Local Dev' in Keychain Access to keep TCC/FDA permissions across rebuilds."
  codesign --force --deep --options runtime --sign - "${APP_DIR}"
fi

echo "Done! Bundle created at: ${APP_DIR}"
BUNDLE_KB="$(du -sk "${APP_DIR}" | awk '{print $1}')"
du -sh "${APP_DIR}"
# 体积守护硬门禁：正式 Release 包（fat LTO）严格 <= 9.5 MB (9728 KB)
if [[ "${APPCYCLE_FAST_BUNDLE:-0}" != "1" ]] && (( BUNDLE_KB > 9728 )); then
  echo "ERROR: AppCycle.app bundle size (${BUNDLE_KB} KB) exceeds 9.5 MB governance threshold!" >&2
  exit 1
fi
