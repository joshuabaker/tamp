#!/usr/bin/env bash
# Puts Tamp's ffmpeg and ffprobe into src-tauri/binaries/ as Tauri sidecars.
# They come from scripts/build-ffmpeg.sh: a static, self-contained build that
# is the same for local development and for releases. The first run builds
# it (several minutes); later runs reuse it.
set -euo pipefail

cd "$(dirname "$0")/.."
scripts/build-ffmpeg.sh

triple="$(rustc -vV | sed -n 's/^host: //p')"
dest="src-tauri/binaries"
mkdir -p "$dest"
for bin in ffmpeg ffprobe; do
  # Remove first: copying over a binary in place leaves macOS with a stale
  # signature for it, and it's killed on launch.
  rm -f "$dest/$bin-$triple"
  cp "src-tauri/target/ffmpeg/bin/$bin" "$dest/$bin-$triple"
  # Writable, so the bundler can sign the copies.
  chmod u+wx "$dest/$bin-$triple"
done
echo "Sidecars ready in $dest for $triple."
