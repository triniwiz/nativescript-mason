#!/bin/bash
# Builds libmasonkit.so (crates/mason-linux) into packages/nativescript-masonkit/platforms/linux.
#
# Needs the GTK 4 (>= 4.6) development files, or NS_SYSROOT pointing at a sysroot made by
# NativeScript/linux's metadata-generator/linux/fetch-sysroot.sh (headers and .pc files only).
#
# Links libfontmanager.so from @nativescript/font-manager (resolved from the package, or
# FONT_MANAGER_DIR pointing at a font-manager package folder).
#
# Usage: tools/scripts/masonkit-build-linux.sh [--debug|--profile]
set -euo pipefail
cd "$(dirname "$0")/../.."

PROFILE=release
[ "${1:-}" = "--debug" ] && PROFILE=debug
SELECTION="${1:-}"

case "$(uname -m)" in
    x86_64) ARCH=x64; TRIPLE=x86_64-linux-gnu ;;
    aarch64) ARCH=arm64; TRIPLE=aarch64-linux-gnu ;;
    *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
esac

if ! pkg-config --exists 'gtk4 >= 4.6' 2>/dev/null; then
    SYSROOT="${NS_SYSROOT:-/tmp/ns-sysroot}"
    [ -f "$SYSROOT/usr/lib/$TRIPLE/pkgconfig/gtk4.pc" ] || {
        echo "GTK 4 development files not found: install libgtk-4-dev or set NS_SYSROOT" >&2
        exit 1
    }
    host_pc=$(pkg-config --variable pc_path pkg-config)
    export PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
    export PKG_CONFIG_LIBDIR="$(echo "$host_pc" | tr ':' '\n' | sed "s|^|$SYSROOT|" | paste -sd:):$host_pc"
    # A sysroot's lib*.so links point at runtime libraries it doesn't have: link the host's.
    LINK="$PWD/target/linux-link"
    mkdir -p "$LINK"
    for dev in "$SYSROOT/usr/lib/$TRIPLE"/lib*.so; do
        soname=$(readlink "$dev" || true)
        [ -n "$soname" ] && [ -e "/usr/lib/$TRIPLE/$soname" ] && ln -sf "/usr/lib/$TRIPLE/$soname" "$LINK/$(basename "$dev")"
    done
    export RUSTFLAGS="${RUSTFLAGS:-} -L $LINK"
fi

FM_DIR="${FONT_MANAGER_DIR:-$(cd packages/nativescript-masonkit && node -p "require('path').dirname(require.resolve('@nativescript/font-manager/package.json'))" 2>/dev/null || true)}"
export FONT_MANAGER_LIB_DIR="$FM_DIR/platforms/linux/lib/$ARCH"
[ -f "$FONT_MANAGER_LIB_DIR/libfontmanager.so" ] || {
    echo "libfontmanager.so not found in '$FONT_MANAGER_LIB_DIR': install @nativescript/font-manager or set FONT_MANAGER_DIR" >&2
    exit 1
}

FLAGS=()
[ "$PROFILE" = release ] && FLAGS+=(--release)
OUT=packages/nativescript-masonkit/platforms/linux
if [ "$SELECTION" = "--profile" ]; then
    [ "$(uname -s)" = Linux ] || { echo "GTK profiles must be linked on a Linux host" >&2; exit 1; }
    FEATURE_LIST=$(node tools/masonkit-profiles/linux-abi.mjs features)
    PROFILE_NAME="layout${FEATURE_LIST:+-${FEATURE_LIST//,/-}}"
    OUT="dist/native/masonkit-linux-profiles/$PROFILE_NAME"
    FLAGS+=(--no-default-features)
    CARGO_FEATURES=$(node tools/masonkit-profiles/linux-abi.mjs cargo-features)
    [ -z "$CARGO_FEATURES" ] || FLAGS+=(--features "$CARGO_FEATURES")
fi

if command -v mbx >/dev/null; then
    MBX_TARGET_VIEWS=0 mbx build -p mason-linux "${FLAGS[@]}"
else
    cargo build -p mason-linux "${FLAGS[@]}"
fi
mkdir -p "$OUT/lib/$ARCH" "$OUT/include"
install -m 755 "${CARGO_TARGET_DIR:-target}/$PROFILE/libmasonkit.so" "$OUT/lib/$ARCH/libmasonkit.so"
if [ "$SELECTION" = "--profile" ]; then
    node tools/masonkit-profiles/linux-abi.mjs verify "$OUT" "$ARCH"
else
    cp crates/mason-linux/include/mason_linux.h "$OUT/include/"
fi
echo "built $OUT/lib/$ARCH/libmasonkit.so ($PROFILE)"
