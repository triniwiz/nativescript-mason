#!/bin/bash
# Builds libmasonkit.so (crates/mason-linux) for HarmonyOS (arm64) into packages/nativescript-masonkit/platforms/harmonyos.
#
# Needs the OpenHarmony native SDK (DevEco Studio's by default, else OHOS_SDK_NATIVE) and the
# rust-src component. Runs on macOS and Linux.
#
# Links libfontmanager.so from @nativescript/font-manager (resolved from the package, or
# FONT_MANAGER_DIR pointing at a font-manager package folder).
#
# Usage: tools/scripts/masonkit-build-harmonyos.sh [--debug]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

PROFILE=release
FLAGS=(--release)
[ "${1:-}" = "--debug" ] && { PROFILE=debug; FLAGS=(); }

export OHOS_SDK_NATIVE="${OHOS_SDK_NATIVE:-/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native}"
TARGET=aarch64-unknown-linux-ohos
LLVM="$OHOS_SDK_NATIVE/llvm"
[ -x "$LLVM/bin/$TARGET-clang" ] || { echo "no OpenHarmony native SDK in $OHOS_SDK_NATIVE: set OHOS_SDK_NATIVE" >&2; exit 1; }
[ -d "$(rustc --print sysroot)/lib/rustlib/src/rust/library" ] || { echo "rust-src not found: rustup component add rust-src" >&2; exit 1; }

FM_DIR="${FONT_MANAGER_DIR:-$(cd packages/nativescript-masonkit && node -p "require('path').dirname(require.resolve('@nativescript/font-manager/package.json'))" 2>/dev/null || true)}"
export FONT_MANAGER_LIB_DIR="$FM_DIR/platforms/harmonyos/lib/arm64"
[ -f "$FONT_MANAGER_LIB_DIR/libfontmanager.so" ] || {
    echo "libfontmanager.so not found in '$FONT_MANAGER_LIB_DIR': install @nativescript/font-manager or set FONT_MANAGER_DIR" >&2
    exit 1
}

BUILD="$ROOT/target/harmonyos"
mkdir -p "$BUILD"
export RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR="$BUILD/build"

# Rust gives every thread local of this target its own pthread key, and a process only has 128:
# emulated TLS takes one per library, but needs its own standard library.
rustc -Z unstable-options --print target-spec-json --target $TARGET |
    sed 's/^{$/{ "has-thread-local": true,/' > "$BUILD/$TARGET.json"
# The name has to end in clang: rustc picks the kind of linker by it.
BUILTINS=$(ls "$LLVM"/lib/clang/*/lib/aarch64-linux-ohos/libclang_rt.builtins.a | tail -1)
printf '#!/bin/sh\nexec "%s" "$@" "%s"\n' "$LLVM/bin/$TARGET-clang" "$BUILTINS" > "$BUILD/ohos-clang"
chmod +x "$BUILD/ohos-clang"

ENV=${TARGET//-/_}
export "CC_$ENV=$LLVM/bin/$TARGET-clang" "CXX_$ENV=$LLVM/bin/$TARGET-clang++" "AR_$ENV=$LLVM/bin/llvm-ar"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER="$BUILD/ohos-clang"
# Keeps the paths of the machine that built it out of the library.
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_RUSTFLAGS="--remap-path-prefix=$(rustc --print sysroot)=rust --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$ROOT=mason"

cargo build -p mason-linux ${FLAGS[@]+"${FLAGS[@]}"} -Z json-target-spec -Z build-std=std,panic_unwind,panic_abort --target "$BUILD/$TARGET.json"

OUT=packages/nativescript-masonkit/platforms/harmonyos
mkdir -p "$OUT/lib/arm64" "$OUT/include"
install -m 755 "$CARGO_TARGET_DIR/$TARGET/$PROFILE/libmasonkit.so" "$OUT/lib/arm64/libmasonkit.so"
[ "$PROFILE" = debug ] || "$LLVM/bin/llvm-strip" --strip-debug "$OUT/lib/arm64/libmasonkit.so"
cp crates/mason-linux/include/mason_harmonyos.h crates/mason-linux/include/mason_linux.h "$OUT/include/"
echo "built $OUT/lib/arm64/libmasonkit.so ($PROFILE)"
