#!/usr/bin/env bash
# Builds the ffmpeg and ffprobe that Tamp bundles: a static, self-contained
# GPL build for Apple Silicon with libx265 (10-bit), libvmaf and libzimg.
# They link only to macOS's own system libraries, so they work on any Mac
# running macOS 13 or later. Sources come from each project's official
# repository at the pinned tags below; THIRD_PARTY_NOTICES lists them.
# Tamp's own changes to ffmpeg are the patches in scripts/ffmpeg-patches/.
#
# Output: src-tauri/target/ffmpeg/bin/{ffmpeg,ffprobe}, plus
# src-tauri/target/ffmpeg/VERSIONS. A finished build is reused; pass
# --clean to rebuild from scratch.
#
# Needs: Xcode command line tools, cmake, nasm, meson, ninja, pkg-config,
# autoconf, automake and libtool (brew install cmake nasm meson ninja
# pkg-config autoconf automake libtool).
set -euo pipefail

FFMPEG_TAG=n9.1
X265_TAG=4.2
VMAF_TAG=v3.2.1
ZIMG_TAG=release-3.0.6

cd "$(dirname "$0")/.."
root="$PWD/src-tauri/target/ffmpeg"
src="$root/src"
prefix="$root/prefix"
stamp="$root/VERSIONS"
patches=(scripts/ffmpeg-patches/*.patch)
patch_sum="$(cat "${patches[@]}" | shasum -a 256 | cut -c1-12)"
want="ffmpeg $FFMPEG_TAG, x265 $X265_TAG, libvmaf $VMAF_TAG, zimg $ZIMG_TAG, patches $patch_sum"

if [[ "${1:-}" == "--clean" ]]; then
  rm -rf "$root"
fi
if [[ -f "$stamp" && "$(head -1 "$stamp")" == "$want" && -x "$root/bin/ffmpeg" ]]; then
  echo "ffmpeg already built ($want)."
  exit 0
fi

if [[ "$(uname -m)" != "arm64" ]]; then
  echo "Tamp's ffmpeg is built on and for Apple Silicon." >&2
  exit 1
fi

export MACOSX_DEPLOYMENT_TARGET=13.0
export CFLAGS="-O3 -mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET"
export CXXFLAGS="$CFLAGS"
export LDFLAGS="-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET"
# Only our own libraries, never Homebrew's.
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig"
export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"
jobs="$(sysctl -n hw.ncpu)"

rm -rf "$src" "$prefix" "$root/bin"
mkdir -p "$src" "$prefix" "$root/bin"

fetch() { # name repo tag
  echo "==> Fetching $1 $3"
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$3" "$2" "$src/$1"
  git -C "$src/$1" rev-parse HEAD >"$src/$1.commit"
}

fetch zimg https://github.com/sekrit-twc/zimg.git "$ZIMG_TAG"
fetch x265 https://bitbucket.org/multicoreware/x265_git.git "$X265_TAG"
fetch vmaf https://github.com/Netflix/vmaf.git "$VMAF_TAG"
fetch ffmpeg https://git.ffmpeg.org/ffmpeg.git "$FFMPEG_TAG"
for patch in "${patches[@]}"; do
  echo "==> Applying $(basename "$patch")"
  git -C "$src/ffmpeg" apply "$PWD/$patch"
done

echo "==> Building zimg"
(
  cd "$src/zimg"
  git submodule update --init --depth 1 --quiet
  ./autogen.sh >/dev/null
  ./configure --prefix="$prefix" --disable-shared --enable-static >/dev/null
  make -j"$jobs" >/dev/null
  make install >/dev/null
)

echo "==> Building x265 (10-bit)"
(
  cd "$src/x265/build"
  mkdir -p tamp && cd tamp
  cmake ../../source -G Ninja \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX="$prefix" \
    -DCMAKE_OSX_DEPLOYMENT_TARGET="$MACOSX_DEPLOYMENT_TARGET" \
    -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    -DHIGH_BIT_DEPTH=ON \
    -DENABLE_SHARED=OFF \
    -DENABLE_CLI=OFF \
    -DENABLE_HDR10_PLUS=ON >/dev/null
  ninja >/dev/null
  ninja install >/dev/null
)
# x265 is C++; static linking needs the C++ runtime (macOS's own libc++).
sed -i '' 's/^Libs.private:.*/& -lc++/' "$prefix/lib/pkgconfig/x265.pc"
grep -q -- '-lc++' "$prefix/lib/pkgconfig/x265.pc" ||
  echo 'Libs.private: -lc++' >>"$prefix/lib/pkgconfig/x265.pc"

echo "==> Building libvmaf"
(
  cd "$src/vmaf/libvmaf"
  meson setup build --prefix="$prefix" --libdir=lib --buildtype=release \
    --default-library=static \
    -Denable_tests=false -Denable_docs=false \
    -Dbuilt_in_models=true -Denable_float=true >/dev/null
  ninja -C build >/dev/null
  ninja -C build install >/dev/null
)

echo "==> Building ffmpeg"
(
  cd "$src/ffmpeg"
  # --disable-autodetect keeps out anything installed on this Mac; only
  # what's listed is built in.
  ./configure \
    --prefix="$prefix" \
    --pkg-config-flags=--static \
    --extra-cflags="-I$prefix/include" \
    --extra-ldflags="-L$prefix/lib" \
    --extra-libs="-lc++" \
    --disable-autodetect \
    --disable-shared --enable-static \
    --disable-ffplay --disable-doc --disable-network --disable-debug \
    --enable-gpl --enable-version3 \
    --enable-libx265 --enable-libvmaf --enable-libzimg \
    --enable-zlib --enable-pthreads >/dev/null
  make -j"$jobs" >/dev/null
  cp ffmpeg ffprobe "$root/bin/"
)

# Nothing but macOS's own libraries may be linked.
for bin in ffmpeg ffprobe; do
  if otool -L "$root/bin/$bin" | tail -n +2 | grep -vE '^\s+(/usr/lib/|/System/Library/)'; then
    echo "$bin links to a library outside macOS (above)." >&2
    exit 1
  fi
done

conf="$("$root/bin/ffmpeg" -hide_banner -buildconf)"
for flag in --enable-gpl --enable-libx265 --enable-libvmaf --enable-libzimg; do
  grep -q -- "$flag" <<<"$conf" || {
    echo "ffmpeg was built without $flag." >&2
    exit 1
  }
done

{
  echo "$want"
  for name in ffmpeg x265 vmaf zimg; do
    echo "$name $(cat "$src/$name.commit")"
  done
} >"$stamp"
echo "==> Built: $root/bin/ffmpeg, $root/bin/ffprobe"
