#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=0.22.3
if ! command -v cargo-deny >/dev/null || [[ "$(cargo deny --version)" != "cargo-deny ${version}" ]]; then
  if [[ "$(uname -sm)" != "Darwin arm64" ]]; then
    echo "Install cargo-deny with cargo install --locked cargo-deny --version =${version}" >&2
    exit 1
  fi
  tools="$(mktemp -d)"
  trap 'rm -rf "$tools"' EXIT
  archive="cargo-deny-${version}-aarch64-apple-darwin"
  checksum=be9bf38764d7b87998a27cd1897e507161bd6ac18fca12609cb292b6853ba4c9
  curl -qfsSL --proto '=https' --proto-redir '=https' --retry 2 --max-time 90 \
    "https://github.com/EmbarkStudios/cargo-deny/releases/download/${version}/${archive}.tar.gz" \
    -o "$tools/deny.tar.gz"
  (cd "$tools" && echo "$checksum  deny.tar.gz" | shasum -a 256 -c -)
  tar -xzf "$tools/deny.tar.gz" -C "$tools" --strip-components=1 "$archive/cargo-deny"
  export PATH="$tools:$PATH"
fi
cargo deny --locked check advisories licenses sources
