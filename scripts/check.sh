#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "${ROOT_DIR}"

echo "[1/3] Checking formatting (cargo fmt)..."
cargo fmt --all -- --check

echo "[2/3] Running clippy (-D warnings)..."
cargo clippy --locked --workspace --all-targets -- -D warnings

echo "[3/3] Running tests..."
cargo test --locked --workspace -- --test-threads=1

echo "All checks passed."
