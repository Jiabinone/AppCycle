#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${1:-}"
KEY_FILE="${APPCYCLE_RELEASE_KEY:-$HOME/.config/appcycle/release_ed25519.key}"
OUT_DIR="${ROOT_DIR}/dist/release"

if [[ -z "${VERSION}" ]]; then
  echo "用法: ./scripts/release.sh <version>   (例如: ./scripts/release.sh 0.1.5)" >&2
  exit 1
fi

if [[ ! -f "${KEY_FILE}" ]]; then
  echo "ERROR: 未找到离线 Ed25519 私钥: ${KEY_FILE}" >&2
  echo "请先执行: cargo run -p appcycle-core --bin appcycle-sign -- keygen \"${KEY_FILE}\"" >&2
  exit 1
fi

echo "[1/5] Running full checks..."
"${ROOT_DIR}/scripts/check.sh"

echo "[2/5] Building release app bundle (ad-hoc + Hardened Runtime for public distribution)..."
APPCYCLE_CODESIGN_IDENTITY="-" "${ROOT_DIR}/scripts/bundle.sh"
codesign --verify --deep --strict "${ROOT_DIR}/dist/AppCycle.app"

mkdir -p "${OUT_DIR}"
ZIP_NAME="AppCycle-${VERSION}-arm64-macos.zip"
ZIP_PATH="${OUT_DIR}/${ZIP_NAME}"
SHA_PATH="${ZIP_PATH}.sha256"
SIG_PATH="${ZIP_PATH}.sig"

echo "[3/5] Archiving ${ZIP_NAME}..."
rm -f "${ZIP_PATH}" "${SHA_PATH}" "${SIG_PATH}"
ditto -c -k --sequesterRsrc --keepParent "${ROOT_DIR}/dist/AppCycle.app" "${ZIP_PATH}"

echo "[4/5] Computing SHA-256 and Ed25519 offline signature..."
(cd "${OUT_DIR}" && shasum -a 256 "${ZIP_NAME}" > "${ZIP_NAME}.sha256")
cargo run --quiet -p appcycle-core --bin appcycle-sign -- sign "${KEY_FILE}" "${ZIP_PATH}" > "${SIG_PATH}"

echo "[5/5] Release artifacts ready in ${OUT_DIR}:"
ls -lh "${ZIP_PATH}" "${SHA_PATH}" "${SIG_PATH}"
cat "${SHA_PATH}"
echo "Ed25519 sig: $(cat "${SIG_PATH}")"
