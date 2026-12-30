#!/bin/bash
# Builds libmasonkit.so (crates/mason-linux) for HarmonyOS (arm64 and x86_64) into packages/nativescript-masonkit/platforms/harmonyos.
#
# Needs the OpenHarmony native SDK (DevEco Studio's by default, else OHOS_SDK_NATIVE) and the
# rust-src component. Runs on macOS and Linux.
#
# Links libfontmanager.so from @nativescript/font-manager (resolved from the package, or
# FONT_MANAGER_DIR pointing at a font-manager package folder).
#
# Usage: [ARCHES="arm64 x64"] tools/scripts/masonkit-build-harmonyos.sh [--debug]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

PROFILE=release
FLAGS=(--release)
[ "${1:-}" = "--debug" ] && { PROFILE=debug; FLAGS=(); }

export OHOS_SDK_NATIVE="${OHOS_SDK_NATIVE:-/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native}"
LLVM="$OHOS_SDK_NATIVE/llvm"
[ -d "$LLVM/bin" ] || { echo "no OpenHarmony native SDK in $OHOS_SDK_NATIVE: set OHOS_SDK_NATIVE" >&2; exit 1; }
[ -d "$(rustc --print sysroot)/lib/rustlib/src/rust/library" ] || { echo "rust-src not found: rustup component add rust-src" >&2; exit 1; }

FM_DIR="${FONT_MANAGER_DIR:-$(cd packages/nativescript-masonkit && node -p "require('path').dirname(require.resolve('@nativescript/font-manager/package.json'))" 2>/dev/null || true)}"

BUILD="$ROOT/target/harmonyos"
mkdir -p "$BUILD"
export RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR="$BUILD/build"

# Keeps the paths of the machine that built it out of the library.
REMAP="--remap-path-prefix=$(rustc --print sysroot)=rust --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$ROOT=mason"
OUT=packages/nativescript-masonkit/platforms/harmonyos

for ARCH in ${ARCHES:-arm64 x64}; do
    case "$ARCH" in
        arm64) CPU=aarch64 ;;
        x64) CPU=x86_64 ;;
        *) echo "unknown architecture: $ARCH" >&2; exit 1 ;;
    esac
    TARGET=$CPU-unknown-linux-ohos
    export FONT_MANAGER_LIB_DIR="$FM_DIR/platforms/harmonyos/lib/$ARCH"
    [ -f "$FONT_MANAGER_LIB_DIR/libfontmanager.so" ] || {
        echo "libfontmanager.so not found in '$FONT_MANAGER_LIB_DIR': install @nativescript/font-manager or set FONT_MANAGER_DIR" >&2
        exit 1
    }

    # Rust gives every thread local of this target its own pthread key, and a process only has 128:
    # emulated TLS takes one per library, but needs its own standard library.
    rustc -Z unstable-options --print target-spec-json --target $TARGET |
        sed 's/^{$/{ "has-thread-local": true,/' > "$BUILD/$TARGET.json"
    # The name has to end in clang: rustc picks the kind of linker by it.
    BUILTINS=$(ls "$LLVM"/lib/clang/*/lib/$CPU-linux-ohos/libclang_rt.builtins.a | tail -1)
    printf '#!/bin/sh\nexec "%s" "$@" "%s"\n' "$LLVM/bin/$TARGET-clang" "$BUILTINS" > "$BUILD/$CPU-clang"
    chmod +x "$BUILD/$CPU-clang"

    ENV=${TARGET//-/_}
    CARGO_ENV=CARGO_TARGET_$(echo "$ENV" | tr '[:lower:]' '[:upper:]')
    env "CC_$ENV=$LLVM/bin/$TARGET-clang" "CXX_$ENV=$LLVM/bin/$TARGET-clang++" "AR_$ENV=$LLVM/bin/llvm-ar" \
        "${CARGO_ENV}_LINKER=$BUILD/$CPU-clang" "${CARGO_ENV}_RUSTFLAGS=$REMAP" \
        cargo build -p mason-linux ${FLAGS[@]+"${FLAGS[@]}"} -Z json-target-spec -Z build-std=std,panic_unwind,panic_abort --target "$BUILD/$TARGET.json"

    mkdir -p "$OUT/lib/$ARCH"
    install -m 755 "$CARGO_TARGET_DIR/$TARGET/$PROFILE/libmasonkit.so" "$OUT/lib/$ARCH/libmasonkit.so"
    [ "$PROFILE" = debug ] || "$LLVM/bin/llvm-strip" --strip-debug "$OUT/lib/$ARCH/libmasonkit.so"
    echo "built $OUT/lib/$ARCH/libmasonkit.so ($PROFILE)"
done

mkdir -p "$OUT/include"
cp crates/mason-linux/include/mason_harmonyos.h crates/mason-linux/include/mason_linux.h "$OUT/include/"
