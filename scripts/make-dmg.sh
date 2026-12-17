#!/bin/sh
# Makes the installer disk image: Tamp.app, a link to Applications, and the
# window layout from src-tauri/dmg (background.tiff, and DS_Store: Finder's
# saved window size, icon size and positions, and background).
#
#   scripts/make-dmg.sh path/to/Tamp.app out/Tamp.dmg
#
# Signs the image when TAMP_DMG_IDENTITY names a signing identity in the
# keychain. The volume must stay named "Tamp": DS_Store finds the background
# by volume name.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
dmgdir="$root/src-tauri/dmg"
app="$1"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# The disk's contents.
stage="$tmp/Tamp"
mkdir -p "$stage/.background"
ditto "$app" "$stage/Tamp.app"
ln -s /Applications "$stage/Applications"
cp "$dmgdir/background.tiff" "$stage/.background/background.tiff"
cp "$root/src-tauri/icons/icon.icns" "$stage/.VolumeIcon.icns"
cp "$dmgdir/DS_Store" "$stage/.DS_Store"
size=$(($(du -sm "$stage" | cut -f1) + 20))

out="$2"
mkdir -p "$(dirname "$out")"
rm -f "$out"
# Built writable first so the volume can be marked as having a custom icon.
hdiutil create -quiet -volname Tamp -srcfolder "$stage" -fs HFS+ \
  -format UDRW -size "${size}m" "$tmp/rw.dmg"
hdiutil attach -quiet -nobrowse -mountpoint "$tmp/mnt" "$tmp/rw.dmg"
SetFile -a C "$tmp/mnt"
hdiutil detach -quiet "$tmp/mnt"
hdiutil convert -quiet "$tmp/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$out"
if [ -n "${TAMP_DMG_IDENTITY:-}" ]; then
  codesign --force --timestamp --sign "$TAMP_DMG_IDENTITY" "$out"
fi
echo "Made $out"
