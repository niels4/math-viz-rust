#!/usr/bin/env bash
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
IOS_MIN="17.0"
SDL3_REF_SRC="/opt/dev/agent/src/sdl3-lab/vendor/src/SDL3-3.4.20"
VENDOR_SRC="$REPO/vendor/src"
VENDOR_IOS="$REPO/vendor/ios-sim"
SDL3_SRC="$VENDOR_SRC/SDL3-3.4.20"
SDL3_DIR="$VENDOR_IOS/sdl3"
SDL3_LIB="$SDL3_DIR/lib/libSDL3.a"
SDL3_BUILD="$VENDOR_IOS/build-sdl3"

CLEAN=0
if [[ "${1:-}" == "--clean" ]]; then
    CLEAN=1
    shift
fi
if [[ $# -gt 0 ]]; then
    echo "usage: $0 [--clean]" >&2
    exit 1
fi

if [[ "$CLEAN" -eq 1 ]]; then
    echo "=== cleaning iOS Simulator vendor and build outputs ==="
    rm -rf "$VENDOR_IOS" "$REPO/build-ios" "$REPO/target-ios"
fi

if [[ ! -d "$SDL3_SRC" ]]; then
    if [[ ! -d "$SDL3_REF_SRC" ]]; then
        echo "error: SDL3 source missing at $SDL3_REF_SRC" >&2
        exit 1
    fi
    echo "=== cloning SDL3 source into $SDL3_SRC ==="
    mkdir -p "$VENDOR_SRC"
    cp -cR "$SDL3_REF_SRC" "$SDL3_SRC"
fi

if [[ ! -f "$SDL3_LIB" ]]; then
    echo "=== building vendored SDL3 (static, iphonesimulator arm64) ==="
    rm -rf "$SDL3_DIR" "$SDL3_BUILD"
    cmake -S "$SDL3_SRC" -B "$SDL3_BUILD" \
        -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_SYSTEM_NAME=iOS \
        -DCMAKE_OSX_SYSROOT=iphonesimulator \
        -DCMAKE_OSX_ARCHITECTURES=arm64 \
        -DCMAKE_OSX_DEPLOYMENT_TARGET="$IOS_MIN" \
        -DCMAKE_INSTALL_PREFIX="$SDL3_DIR" \
        -DSDL_SHARED=OFF \
        -DSDL_STATIC=ON \
        -DSDL_TEST_LIBRARY=OFF \
        -DSDL_TESTS=OFF \
        -DSDL_EXAMPLES=OFF
    cmake --build "$SDL3_BUILD" --parallel
    cmake --install "$SDL3_BUILD"
    rm -rf "$SDL3_BUILD"
fi

echo "=== building Rust staticlib (aarch64-apple-ios-sim) ==="
export CARGO_TARGET_DIR="$REPO/target-ios"
cargo rustc --release --target aarch64-apple-ios-sim -p mv-app --lib --crate-type staticlib

echo "=== generating Xcode project ==="
(cd "$REPO/xcode" && xcodegen generate)

echo "=== building math-viz-rust-ios (iphonesimulator arm64 Debug) ==="
xcodebuild \
    -project "$REPO/xcode/math-viz-rust.xcodeproj" \
    -scheme math-viz-rust-ios \
    -sdk iphonesimulator \
    -arch arm64 \
    -configuration Debug \
    -derivedDataPath "$REPO/build-ios" \
    CODE_SIGN_IDENTITY="-" \
    CODE_SIGNING_REQUIRED=NO \
    AD_HOC_CODE_SIGNING_ALLOWED=YES \
    build

APP_PATH="$REPO/build-ios/Build/Products/Debug-iphonesimulator/math-viz-rust.app"
BIN_PATH="$APP_PATH/math-viz-rust"
echo "=== built: $APP_PATH ==="
file "$BIN_PATH"
