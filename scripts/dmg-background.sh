#!/bin/sh
# Draws src-tauri/dmg/background.tiff (1x and 2x), the installer window's
# background, with ImageMagick (brew install imagemagick). It fills the
# window's content area, 660×387pt, and matches the layout in
# src-tauri/dmg/DS_Store: 128pt icons at (177, 174) and (477, 174), which puts
# the same 124pt margin around their artwork and labels on all four sides, and
# an arrow centred between the two pieces of artwork. Light, because Finder
# draws a background picture over white and its icon labels in black, even in
# dark mode.
#
# The arrow is styled like the app's controls (docs/design/tokens.css): a dark
# fill getting darker towards the bottom, a faint white highlight along its top
# edge, a fine darker edge and a small soft shadow.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

draw() { # scale, output
  k=$1
  # A 72×60pt box around the arrow, with room for its edge and shadow.
  w=$((72 * k)) h=$((60 * k))
  # shape STROKE OUTPUT: the arrow as round-capped strokes, white on black.
  shape() {
    magick -size "${w}x${h}" xc:black -fill none -stroke white -strokewidth "$1" \
      -draw "stroke-linecap round stroke-linejoin round
             line $((14 * k)),$((30 * k)) $((56 * k)),$((30 * k))
             polyline $((41 * k)),$((15 * k)) $((56 * k)),$((30 * k)) $((41 * k)),$((45 * k))" \
      "$2"
  }
  shape "$((10 * k))" "$tmp/body.png"
  shape "$((12 * k))" "$tmp/edge.png"
  # The highlight: the top k pixels of the body.
  magick "$tmp/body.png" \( +clone -roll "+0+$k" \) -compose Minus_Src -composite "$tmp/top.png"

  # Fill, darker towards the bottom.
  magick -size "${w}x${h}" gradient:'#4D4D4D-#1A1A1A' "$tmp/body.png" \
    -alpha off -compose CopyOpacity -composite "$tmp/fill.png"
  # Fine edge, like the controls' border.
  magick -size "${w}x${h}" xc:'rgba(0,0,0,0.12)' "$tmp/edge.png" \
    -compose CopyOpacity -composite "$tmp/edgec.png"
  # Highlight, white at 15%.
  magick -size "${w}x${h}" xc:white \( "$tmp/top.png" -evaluate multiply 0.15 \) \
    -alpha off -compose CopyOpacity -composite "$tmp/hl.png"
  # Shadow: 1pt down, soft.
  magick -size "${w}x${h}" xc:black \( "$tmp/edge.png" -blur "0x$k" -roll "+0+$k" -evaluate multiply 0.2 \) \
    -alpha off -compose CopyOpacity -composite "$tmp/sh.png"

  magick -size "${w}x${h}" xc:none \
    "$tmp/sh.png" -composite "$tmp/edgec.png" -composite "$tmp/fill.png" -composite "$tmp/hl.png" -composite \
    "$tmp/arrow.png"

  magick -size "$((660 * k))x$((387 * k))" gradient:"${TAMP_DMG_TOP:-#FFFFFF}-${TAMP_DMG_BOTTOM:-#E6E6E6}" \
    -attenuate 0.15 +noise Uniform "$tmp/arrow.png" \
    -geometry "+$((288 * k))+$((144 * k))" -composite \
    -alpha off -depth 8 -units PixelsPerInch -density "$((72 * k))" "$2"
}
draw 1 "$tmp/bg.png"
draw 2 "$tmp/bg@2x.png"
tiffutil -cathidpicheck "$tmp/bg.png" "$tmp/bg@2x.png" -out "$tmp/bg.tiff"
tiffutil -lzw "$tmp/bg.tiff" -out "$root/src-tauri/dmg/background.tiff"
