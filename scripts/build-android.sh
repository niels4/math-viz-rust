#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
ANDROID_DIR="${REPO_ROOT}/android"

export JAVA_HOME="${JAVA_HOME:-$HOME/.local/jdk-21/current}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/.local/android-sdk}"
export ANDROID_SDK_ROOT="${ANDROID_HOME}"
export ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
export CARGO_TARGET_DIR="${REPO_ROOT}/target-android"
export PATH="${JAVA_HOME}/bin:${ANDROID_HOME}/platform-tools:${PATH}"

if [[ ! -d "${JAVA_HOME}" ]]; then
    echo "error: JAVA_HOME not found: ${JAVA_HOME}" >&2
    exit 1
fi
if [[ ! -d "${ANDROID_HOME}" ]]; then
    echo "error: ANDROID_HOME not found: ${ANDROID_HOME}" >&2
    exit 1
fi
if [[ ! -d "${ANDROID_HOME}/ndk" ]]; then
    echo "error: no NDK directory found under ${ANDROID_HOME}/ndk" >&2
    exit 1
fi

NDK_VER="$(ls -1 "${ANDROID_HOME}/ndk" | sort -V | tail -n1)"
if [[ -z "${NDK_VER}" ]]; then
    echo "error: no NDK version installed under ${ANDROID_HOME}/ndk" >&2
    exit 1
fi
export ANDROID_NDK_HOME="${ANDROID_HOME}/ndk/${NDK_VER}"

CMAKE_BIN="cmake"
if [[ -d "${ANDROID_HOME}/cmake" ]]; then
    CMAKE_VER="$(ls -1 "${ANDROID_HOME}/cmake" | sort -V | tail -n1)"
    if [[ -n "${CMAKE_VER}" && -x "${ANDROID_HOME}/cmake/${CMAKE_VER}/bin/cmake" ]]; then
        CMAKE_BIN="${ANDROID_HOME}/cmake/${CMAKE_VER}/bin/cmake"
    fi
fi

# 1. APFS-clone SDL3 source if not present
SDL_SRC_REF="/opt/dev/agent/src/sdl3-lab/vendor/src/SDL3-3.4.20"
SDL_SRC="${REPO_ROOT}/vendor/src/SDL3-3.4.20"
if [[ ! -d "${SDL_SRC}" ]]; then
    if [[ ! -d "${SDL_SRC_REF}" ]]; then
        echo "error: SDL3 reference source not found: ${SDL_SRC_REF}" >&2
        exit 1
    fi
    mkdir -p "${REPO_ROOT}/vendor/src"
    cp -cR "${SDL_SRC_REF}" "${SDL_SRC}" 2>/dev/null || cp -R "${SDL_SRC_REF}" "${SDL_SRC}"
fi

# 2. Build shared libSDL3.so for arm64-v8a with NDK r28 16KB alignment
SDL_BUILD_DIR="${REPO_ROOT}/vendor/android/arm64-v8a"
if [[ ! -f "${SDL_BUILD_DIR}/libSDL3.so" ]]; then
    mkdir -p "${SDL_BUILD_DIR}"
    "${CMAKE_BIN}" \
        -S "${SDL_SRC}" \
        -B "${SDL_BUILD_DIR}" \
        -DANDROID_ABI=arm64-v8a \
        -DANDROID_PLATFORM=android-26 \
        -DCMAKE_TOOLCHAIN_FILE="${ANDROID_NDK_HOME}/build/cmake/android.toolchain.cmake" \
        -DCMAKE_BUILD_TYPE=Release \
        -DSDL_SHARED=ON \
        -DSDL_STATIC=OFF \
        -DSDL_TEST_LIBRARY=OFF \
        -DSDL_TESTS=OFF \
        -DSDL_EXAMPLES=OFF \
        -DCMAKE_SHARED_LINKER_FLAGS="-Wl,-z,max-page-size=16384"
    "${CMAKE_BIN}" --build "${SDL_BUILD_DIR}" --target SDL3-shared -j
fi

# 3. Build Rust cdylib (libmv_app.so) linked dynamically against libSDL3.so
export MV_ANDROID_SDL3_LIB_DIR="${SDL_BUILD_DIR}"
cargo ndk -t arm64-v8a -- rustc --release -p mv-app --lib --crate-type cdylib

# 4. Copy both shared libraries into jniLibs/arm64-v8a/
JNILIBS_DIR="${ANDROID_DIR}/app/src/main/jniLibs/arm64-v8a"
mkdir -p "${JNILIBS_DIR}"
cp -f "${SDL_BUILD_DIR}/libSDL3.so" "${JNILIBS_DIR}/libSDL3.so"
cp -f "${CARGO_TARGET_DIR}/aarch64-linux-android/release/libmv_app.so" "${JNILIBS_DIR}/libmain.so"

# 5. Verify 16KB LOAD alignment and dynamic NEEDED libSDL3.so
READELF="$(ls "${ANDROID_NDK_HOME}"/toolchains/llvm/prebuilt/*/bin/llvm-readelf | head -n1)"
echo "=== ELF check: libSDL3.so ==="
"${READELF}" -l "${JNILIBS_DIR}/libSDL3.so" | grep -E "LOAD" || true
echo "=== ELF check: libmain.so ==="
"${READELF}" -l "${JNILIBS_DIR}/libmain.so" | grep -E "LOAD" || true
"${READELF}" -d "${JNILIBS_DIR}/libmain.so" | grep -E "NEEDED" || true

# 6. Write local.properties and build APK
printf 'sdk.dir=%s\n' "${ANDROID_HOME}" > "${ANDROID_DIR}/local.properties"

echo "JAVA_HOME=${JAVA_HOME}"
echo "ANDROID_HOME=${ANDROID_HOME}"
echo "NDK_VERSION=${NDK_VER}"
if [[ -n "${CMAKE_VER:-}" ]]; then
    echo "CMAKE_VERSION=${CMAKE_VER}"
fi

(
    cd "${ANDROID_DIR}"
    ./gradlew assembleDebug "-PNDK_VERSION=${NDK_VER}" "$@"
)

APK="${ANDROID_DIR}/app/build/outputs/apk/debug/app-debug.apk"
if [[ ! -f "${APK}" ]]; then
    echo "error: expected APK not found: ${APK}" >&2
    exit 1
fi

ls -lh "${APK}"
unzip -l "${APK}" "lib/arm64-v8a/*.so"
