#!/usr/bin/env bash
# Vendors crates offline, syncs math-viz-rust sources to the Windows ARM64 VM,
# builds & tests natively with llvm-mingw clang, captures a screenshot, and
# copies the PNG back to macOS.
#
# Usage:
#   scripts/build-windows.sh [out-png]
#   scripts/build-windows.sh --shot <out-png>
set -euo pipefail

REPO_DIR="$(cd "$(dirname "$0")/.." && pwd)"
OUT_PNG="/opt/dev/tmp/math-viz-rust/windows-arm.png"

while [ $# -gt 0 ]; do
    case "$1" in
        --shot)
            shift
            if [ $# -eq 0 ]; then
                echo "error: --shot requires an output path" >&2
                exit 2
            fi
            OUT_PNG="$1"
            ;;
        -h|--help)
            echo "usage: $0 [--shot <out-png> | <out-png>]"
            exit 0
            ;;
        -*)
            echo "error: unknown option: $1" >&2
            exit 2
            ;;
        *)
            OUT_PNG="$1"
            ;;
    esac
    shift
done

SSH_KEY="${WIN_VM_KEY:-$HOME/vms/win11-arm/ssh/id_vm}"
SSH_PORT="${WIN_VM_PORT:-2222}"
SSH_HOST="${WIN_VM_HOST:-probe@127.0.0.1}"

SSH_OPTS=(
    -i "$SSH_KEY"
    -p "$SSH_PORT"
    -o StrictHostKeyChecking=no
    -o UserKnownHostsFile=/dev/null
    -o ConnectTimeout=15
)
SCP_OPTS=(
    -i "$SSH_KEY"
    -P "$SSH_PORT"
    -o StrictHostKeyChecking=no
    -o UserKnownHostsFile=/dev/null
    -o ConnectTimeout=15
)

if [ ! -f "$SSH_KEY" ]; then
    echo "error: SSH key not found: $SSH_KEY" >&2
    exit 1
fi

STAGE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/math-viz-rust-win-stage.XXXXXX")"
TMP_TAR="$(mktemp "${TMPDIR:-/tmp}/math-viz-rust-win.XXXXXX.tar.gz")"
cleanup() {
    rm -rf "$STAGE_DIR" "$TMP_TAR"
}
trap cleanup EXIT

echo "=== staging sources from $REPO_DIR ==="
cp "$REPO_DIR/Cargo.toml" "$REPO_DIR/Cargo.lock" "$STAGE_DIR/"
cp -R "$REPO_DIR/crates" "$STAGE_DIR/crates"
cp -R "$REPO_DIR/windows" "$STAGE_DIR/windows"
if [ -d "$REPO_DIR/assets" ]; then
    cp -R "$REPO_DIR/assets" "$STAGE_DIR/assets"
fi
if [ -f "$REPO_DIR/rust-toolchain.toml" ]; then
    cp "$REPO_DIR/rust-toolchain.toml" "$STAGE_DIR/"
fi

echo "=== vendoring crates offline into staging directory ==="
cargo vendor --locked --manifest-path "$REPO_DIR/Cargo.toml" "$STAGE_DIR/vendor" >/dev/null
mkdir -p "$STAGE_DIR/.cargo"
cat > "$STAGE_DIR/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF

echo "=== packaging tarball ==="
COPYFILE_DISABLE=1 tar -czf "$TMP_TAR" \
    -C "$STAGE_DIR" \
    --exclude='.git' \
    --exclude='.DS_Store' \
    .

echo "=== uploading tarball to $SSH_HOST:$SSH_PORT ==="
scp "${SCP_OPTS[@]}" "$TMP_TAR" "$SSH_HOST:C:/work/math-viz-rust-src.tar.gz"

echo "=== unpacking and building inside Windows ARM64 VM ==="
REMOTE_PS='
$ErrorActionPreference = "Stop"
if (Test-Path C:\work\math-viz-rust) { Remove-Item -Recurse -Force C:\work\math-viz-rust }
New-Item -ItemType Directory -Force C:\work\math-viz-rust | Out-Null
tar -xzf C:\work\math-viz-rust-src.tar.gz -C C:\work\math-viz-rust
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& C:\work\math-viz-rust\windows\build.ps1 -Root C:\work\math-viz-rust -Test -Shot C:\work\math-viz-rust\build\windows-arm.png
exit $LASTEXITCODE
'
REMOTE_PS_B64="$(printf '%s' "$REMOTE_PS" | iconv -f UTF-8 -t UTF-16LE | base64 | tr -d '\n')"
set +e
ssh "${SSH_OPTS[@]}" "$SSH_HOST" \
    "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $REMOTE_PS_B64"
BUILD_RC=$?
set -e
echo "remote build exit code: $BUILD_RC"
if [ "$BUILD_RC" -ne 0 ]; then
    exit "$BUILD_RC"
fi

echo "=== fetching screenshot to $OUT_PNG ==="
mkdir -p "$(dirname "$OUT_PNG")"
scp "${SCP_OPTS[@]}" "$SSH_HOST:C:/work/math-viz-rust/build/windows-arm.png" "$OUT_PNG"

if [ ! -s "$OUT_PNG" ]; then
    echo "error: downloaded screenshot is missing or empty: $OUT_PNG" >&2
    exit 1
fi

ls -lh "$OUT_PNG"
file "$OUT_PNG"
echo "WINDOWS BUILD & SHOT OK"
