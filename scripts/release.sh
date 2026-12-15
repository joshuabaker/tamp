#!/usr/bin/env bash
# Prepares a release: sets the version everywhere, checks CHANGELOG.md has
# notes for it, commits, and tags vX.Y.Z. Pushing the tag starts the release
# workflow, which builds, signs, notarises and publishes it.
# Usage: scripts/release.sh 1.2.0
set -euo pipefail

version="${1:-}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Usage: scripts/release.sh X.Y.Z (semver, no leading v)" >&2
  exit 1
fi
cd "$(dirname "$0")/.."
if [[ -n "$(git status --porcelain)" ]]; then
  echo "Commit or stash your changes first." >&2
  exit 1
fi
if git rev-parse -q --verify "refs/tags/v$version" >/dev/null; then
  echo "v$version is already tagged." >&2
  exit 1
fi
if ! grep -q "^## $version\b" CHANGELOG.md; then
  echo "Add a '## $version' section to CHANGELOG.md first (move Unreleased into it)." >&2
  exit 1
fi

python3 - "$version" <<'PY'
import json, re, sys
from pathlib import Path
v = sys.argv[1]
for f in ("package.json", "src-tauri/tauri.conf.json"):
    p = Path(f)
    d = json.loads(p.read_text())
    d["version"] = v
    p.write_text(json.dumps(d, indent=2, ensure_ascii=False) + "\n")
p = Path("src-tauri/Cargo.toml")
p.write_text(re.sub(r'(?m)^version = "[^"]+"', f'version = "{v}"', p.read_text(), count=1))
PY
cargo update --quiet --manifest-path src-tauri/Cargo.toml --workspace
pnpm exec biome format --write package.json src-tauri/tauri.conf.json >/dev/null

git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -q -m "🔖 Tamp $version"
git tag -a "v$version" -m "Tamp $version"
echo "Tagged v$version. Push it to release: git push origin main v$version"
