#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="AppCycle"
APP_DIR="${ROOT_DIR}/dist/${APP_NAME}.app"
CONTENTS_DIR="${APP_DIR}/Contents"
MACOS_DIR="${CONTENTS_DIR}/MacOS"
RESOURCES_DIR="${CONTENTS_DIR}/Resources"

cd "${ROOT_DIR}"

echo "[1/4] Building release binary..."
cargo build --release

echo "[2/4] Creating bundle structure at ${APP_DIR}..."
rm -rf "${APP_DIR}"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}"

cp "${ROOT_DIR}/target/release/appcycle" "${MACOS_DIR}/${APP_NAME}"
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
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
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
  if security find-identity -v -p codesigning 2>/dev/null | grep -q '"AppCycle Local Dev"'; then
    SIGN_ID="AppCycle Local Dev"
  else
    # 尝试复用钥匙串中已有的 Apple Development / Developer ID 证书
    SIGN_ID="$(security find-identity -v -p codesigning 2>/dev/null \
      | sed -nE 's/.*"((Apple Development|Developer ID Application)[^"]*)".*/\1/p' \
      | head -n 1 || true)"
  fi
fi

if [[ -n "${SIGN_ID}" ]]; then
  echo "Using stable code signing identity: ${SIGN_ID}"
  codesign --force --deep --sign "${SIGN_ID}" "${APP_DIR}"
else
  echo "Using ad-hoc signature (-). Tip: create a self-signed Code Signing cert named 'AppCycle Local Dev' in Keychain Access to keep TCC/FDA permissions across rebuilds."
  codesign --force --deep --sign - "${APP_DIR}"
fi

echo "Done! Bundle created at: ${APP_DIR}"
BUNDLE_KB="$(du -sk "${APP_DIR}" | awk '{print $1}')"
du -sh "${APP_DIR}"
# 体积守护阈值：7.0 MB (7168 KB)
if (( BUNDLE_KB > 7168 )); then
  echo "WARNING: AppCycle.app bundle size (${BUNDLE_KB} KB) exceeds 7.0 MB governance threshold!" >&2
fi
