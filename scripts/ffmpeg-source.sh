#!/usr/bin/env bash
# Packages the complete corresponding source of the ffmpeg build Tamp ships,
# as the GPL requires: ffmpeg, x265, libvmaf and zimg at their pinned tags
# (with submodules), Tamp's patches, and the scripts that build them.
# Usage: scripts/ffmpeg-source.sh <output.tar.xz>
set -euo pipefail

out="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
cd "$(dirname "$0")/.."
source scripts/ffmpeg-versions.sh

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
root="$work/tamp-ffmpeg-source"
mkdir -p "$root/scripts"

fetch() { # name repo tag
  local clone="$work/git/$1"
  git -c advice.detachedHead=false clone --quiet --depth 1 --recurse-submodules \
    --shallow-submodules --branch "$3" "$2" "$clone"
  git -C "$clone" rev-parse HEAD >"$root/$1.commit"
  # Exported with git archive, so no .git folders end up in the package.
  mkdir -p "$root/$1"
  git -C "$clone" archive HEAD | tar -x -C "$root/$1"
  git -C "$clone" submodule --quiet foreach --recursive \
    "git archive --prefix=\"\$displaypath/\" HEAD | tar -x -C '$root/$1'"
}
fetch ffmpeg "$FFMPEG_REPO" "$FFMPEG_TAG"
fetch x265 "$X265_REPO" "$X265_TAG"
fetch vmaf "$VMAF_REPO" "$VMAF_TAG"
fetch zimg "$ZIMG_REPO" "$ZIMG_TAG"
cp -R scripts/build-ffmpeg.sh scripts/ffmpeg-versions.sh scripts/ffmpeg-patches "$root/scripts/"
cat >"$root/README.txt" <<TXT
Source code for the ffmpeg and ffprobe programs bundled with Tamp.

ffmpeg $FFMPEG_TAG, x265 $X265_TAG, libvmaf $VMAF_TAG and zimg $ZIMG_TAG, as
cloned from their official repositories (commits in the *.commit files).
Tamp's only change is scripts/ffmpeg-patches/. scripts/build-ffmpeg.sh
builds them; see THIRD_PARTY_NOTICES in Tamp's repository for licences.
TXT
tar -C "$work" -cJf "$out" tamp-ffmpeg-source
echo "Wrote $out"
