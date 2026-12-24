#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
KEY_FILE="${APPCYCLE_RELEASE_KEY:-$HOME/.config/appcycle/release_ed25519.key}"
OUT_DIR="${ROOT_DIR}/dist/release"
TAP_REPO="${APPCYCLE_TAP_REPO:-Jiabinone/homebrew-tap}"

VERSION=""
PUBLISH=false
KEEP_LATEST_ONLY=false
NOTES_FILE=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --publish)
      PUBLISH=true
      shift
      ;;
    --keep-latest-only)
      KEEP_LATEST_ONLY=true
      shift
      ;;
    --notes-file)
      NOTES_FILE="${2:-}"
      shift 2
      ;;
    -h|--help)
      echo "用法: ./scripts/release.sh <version> [--publish] [--keep-latest-only] [--notes-file <path>]"
      exit 0
      ;;
    *)
      if [[ -z "${VERSION}" ]]; then
        VERSION="$1"
      else
        echo "ERROR: 未知参数: $1" >&2
        exit 1
      fi
      shift
      ;;
  esac
done

if [[ -z "${VERSION}" ]]; then
  echo "用法: ./scripts/release.sh <version> [--publish] [--keep-latest-only] [--notes-file <path>]" >&2
  exit 1
fi

if [[ ! -f "${KEY_FILE}" ]]; then
  echo "ERROR: 未找到离线 Ed25519 私钥: ${KEY_FILE}" >&2
  echo "请先执行: cargo run --locked -p appcycle-core --bin appcycle-sign -- keygen \"${KEY_FILE}\"" >&2
  exit 1
fi

cd "${ROOT_DIR}"

if [[ "${PUBLISH}" == "true" ]]; then
  if [[ -n "$(git status --porcelain)" ]]; then
    echo "ERROR: 发布前请先确保 git 工作区干净（所有改动已提交）" >&2
    exit 1
  fi
fi

echo "[1/6] Running repository guards & version check (${VERSION})..."
"${ROOT_DIR}/scripts/verify_guards.sh" "${VERSION}"

echo "[2/6] Running full checks..."
"${ROOT_DIR}/scripts/check_dependencies.sh"
"${ROOT_DIR}/scripts/check.sh"

RELEASE_SIGN_ID="${APPCYCLE_RELEASE_IDENTITY:-AppCycle Local Dev}"
if [[ "${RELEASE_SIGN_ID}" != "-" ]]; then
  if ! security find-identity -v -p codesigning 2>/dev/null | grep -Fq "\"${RELEASE_SIGN_ID}\""; then
    echo "ERROR: 钥匙串中未找到发布签名证书 \"${RELEASE_SIGN_ID}\"（如需临时退回 ad-hoc，请显式设置 APPCYCLE_RELEASE_IDENTITY=-）" >&2
    exit 1
  fi
fi

echo "[3/6] Building release app bundle (identity=${RELEASE_SIGN_ID}, Hardened Runtime, default leaf-hash DR)..."
APPCYCLE_CODESIGN_IDENTITY="${RELEASE_SIGN_ID}" "${ROOT_DIR}/scripts/bundle.sh"
codesign --verify --deep --strict -- "${ROOT_DIR}/dist/AppCycle.app"
DR_OUTPUT="$(codesign -d -r- "${ROOT_DIR}/dist/AppCycle.app" 2>&1)"
echo "${DR_OUTPUT}"
if [[ "${RELEASE_SIGN_ID}" != "-" ]]; then
  if ! grep -Fq 'certificate leaf = H"' <<< "${DR_OUTPUT}"; then
    echo "ERROR: Designated Requirement 未绑定证书指纹 (certificate leaf = H\"...\")，已中止发布" >&2
    exit 1
  fi
fi

mkdir -p "${OUT_DIR}"
ZIP_NAME="AppCycle-${VERSION}-arm64-macos.zip"
ZIP_PATH="${OUT_DIR}/${ZIP_NAME}"
SHA_PATH="${ZIP_PATH}.sha256"
SIG_PATH="${ZIP_PATH}.sig"

echo "[4/6] Archiving ${ZIP_NAME}..."
rm -f "${ZIP_PATH}" "${SHA_PATH}" "${SIG_PATH}"
ditto -c -k --sequesterRsrc --keepParent "${ROOT_DIR}/dist/AppCycle.app" "${ZIP_PATH}"

echo "[5/6] Computing SHA-256 and Ed25519 offline signature..."
(cd "${OUT_DIR}" && shasum -a 256 "${ZIP_NAME}" > "${ZIP_NAME}.sha256")
cargo run --locked --quiet -p appcycle-core --bin appcycle-sign -- sign "${KEY_FILE}" "${ZIP_PATH}" > "${SIG_PATH}"
echo "Verifying final ZIP, checksum, Ed25519 signature and app identity..."
SHA256_VAL="$(cargo run --locked --quiet -p appcycle-core --bin appcycle-sign -- verify "${ZIP_PATH}" "${VERSION}")"

echo "[6/6] Release artifacts ready in ${OUT_DIR}:"
ls -lh "${ZIP_PATH}" "${SHA_PATH}" "${SIG_PATH}"
cat "${SHA_PATH}"

if [[ "${PUBLISH}" == "false" ]]; then
  echo "Done (local build only). Add --publish to push tag, publish GitHub Release and update Homebrew Tap."
  exit 0
fi

TAG="v${VERSION}"
echo "[publish 1/4] Pushing master and tag ${TAG}..."
git push origin master
if ! git rev-parse -q --verify "refs/tags/${TAG}" >/dev/null; then
  git tag -a "${TAG}" -m "AppCycle ${TAG}"
fi
git push origin "${TAG}"

echo "[publish 2/4] Creating GitHub Release ${TAG}..."
if [[ -n "${NOTES_FILE}" && -f "${NOTES_FILE}" ]]; then
  gh release create "${TAG}" \
    --title "AppCycle ${TAG}" \
    --notes-file "${NOTES_FILE}" \
    "${ZIP_PATH}" "${SHA_PATH}" "${SIG_PATH}"
else
  gh release create "${TAG}" \
    --title "AppCycle ${TAG}" \
    --generate-notes \
    "${ZIP_PATH}" "${SHA_PATH}" "${SIG_PATH}"
fi

echo "[publish 3/4] Updating Homebrew Tap (${TAP_REPO})..."
TMP_TAP="$(mktemp -d)"
trap 'rm -rf "${TMP_TAP}"' EXIT
gh repo clone "${TAP_REPO}" "${TMP_TAP}" -- --depth 1
python3 - "${TMP_TAP}/Casks/appcycle.rb" "${VERSION}" "${SHA256_VAL}" <<'PY'
import re, sys

path, ver, sha = sys.argv[1], sys.argv[2], sys.argv[3]
txt = open(path, "r", encoding="utf-8").read()
txt = re.sub(r'version\s+"[^"]+"', f'version "{ver}"', txt, count=1)
txt = re.sub(r'sha256\s+"[^"]+"', f'sha256 "{sha}"', txt, count=1)
open(path, "w", encoding="utf-8").write(txt)
PY
git -C "${TMP_TAP}" add Casks/appcycle.rb
git -C "${TMP_TAP}" commit -m "chore: bump appcycle to ${TAG}"
git -C "${TMP_TAP}" push origin main

if [[ "${KEEP_LATEST_ONLY}" == "true" ]]; then
  echo "[publish 4/4] Cleaning up older releases and tags (keeping only ${TAG})..."
  while IFS= read -r old_tag; do
    [[ -z "${old_tag}" || "${old_tag}" == "${TAG}" ]] && continue
    gh release delete "${old_tag}" --cleanup-tag -y || true
    git tag -d "${old_tag}" 2>/dev/null || true
  done < <(gh release list --limit 50 --json tagName --jq '.[].tagName')
else
  echo "[publish 4/4] Keeping existing releases."
fi

echo "Published AppCycle ${TAG} and updated ${TAP_REPO}!"
