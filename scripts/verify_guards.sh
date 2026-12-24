#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
EXPECTED_VERSION="${1:-}"

cd "${ROOT_DIR}"

echo "[guard 1/3] Checking Rust file line limit (<= 800 lines)..."
python3 - <<'PY'
import glob, sys

violations = []
for path in sorted(glob.glob("src/**/*.rs", recursive=True) + glob.glob("crates/**/*.rs", recursive=True)):
    with open(path, "r", encoding="utf-8") as f:
        count = sum(1 for _ in f)
    if count > 800:
        violations.append((path, count))

if violations:
    for path, count in violations:
        print(f"ERROR: {path} has {count} lines (limit: 800)", file=sys.stderr)
    sys.exit(1)
PY

echo "[guard 2/3] Checking version consistency across Cargo.toml & scripts/bundle.sh..."
python3 - "${EXPECTED_VERSION}" <<'PY'
import re, sys

expected = sys.argv[1].strip()

def read_cargo_version(path: str) -> str:
    txt = open(path, "r", encoding="utf-8").read()
    m = re.search(r'^version\s*=\s*"([^"]+)"', txt, re.M)
    if not m:
        raise RuntimeError(f"cannot find version in {path}")
    return m.group(1)

def read_bundle_version(path: str) -> str:
    txt = open(path, "r", encoding="utf-8").read()
    m = re.search(r"<key>CFBundleShortVersionString</key>\s*<string>([^<]+)</string>", txt)
    if not m:
        raise RuntimeError(f"cannot find CFBundleShortVersionString in {path}")
    return m.group(1)

v_root = read_cargo_version("Cargo.toml")
v_core = read_cargo_version("crates/appcycle-core/Cargo.toml")
v_bundle = read_bundle_version("scripts/bundle.sh")

if len({v_root, v_core, v_bundle}) != 1:
    print(
        f"ERROR: Version mismatch: Cargo.toml={v_root}, appcycle-core={v_core}, bundle.sh={v_bundle}",
        file=sys.stderr,
    )
    sys.exit(1)

if expected and v_root != expected:
    print(
        f"ERROR: Expected version {expected}, but repo is at {v_root}",
        file=sys.stderr,
    )
    sys.exit(1)

print(f"OK: version={v_root}")
PY

echo "[guard 3/3] Checking production code safety (0 unwrap/expect/panic!/xattr)..."
python3 - <<'PY'
import glob, re, sys

hits = []
for path in sorted(glob.glob("src/**/*.rs", recursive=True) + glob.glob("crates/**/*.rs", recursive=True)):
    base = path.split("/")[-1]
    if base.startswith("tests"):
        continue
    txt = open(path, "r", encoding="utf-8").read()
    prod = txt.split("#[cfg(test)]")[0]
    for idx, line in enumerate(prod.splitlines(), 1):
        s = line.strip()
        if s.startswith("//"):
            continue
        if re.search(r"\.(unwrap|expect)\(|panic!\(|xattr", s):
            hits.append(f"{path}:{idx}: {s}")

if hits:
    print("ERROR: Forbidden pattern found in production Rust code:", file=sys.stderr)
    for h in hits:
        print(f"  {h}", file=sys.stderr)
    sys.exit(1)
PY

echo "All repository guards passed."
