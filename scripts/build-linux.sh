#!/usr/bin/env bash
# Syncs math-viz-rust sources to the Linux ARM64 VM, builds & tests natively,
# runs --selftest, captures a screenshot, and copies the PNG back to macOS.
#
# Usage:
#   scripts/build-linux.sh [out-png]
#   scripts/build-linux.sh --shot <out-png>
set -euo pipefail

REPO_DIR="$(cd "$(dirname "$0")/.." && pwd)"
OUT_PNG="/opt/dev/tmp/math-viz-rust/linux-arm.png"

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

SSH_KEY="${LINUX_VM_KEY:-$HOME/vms/linux-arm/ssh/id_vm}"
SSH_PORT="${LINUX_VM_PORT:-2223}"
SSH_HOST="${LINUX_VM_HOST:-dev@127.0.0.1}"
VM_START="${LINUX_VM_START:-$HOME/vms/linux-arm/start.sh}"

SSH_OPTS=(
    -i "$SSH_KEY"
    -p "$SSH_PORT"
    -o StrictHostKeyChecking=no
    -o UserKnownHostsFile=/dev/null
    -o ConnectTimeout=10
    -o BatchMode=yes
)
SCP_OPTS=(
    -i "$SSH_KEY"
    -P "$SSH_PORT"
    -o StrictHostKeyChecking=no
    -o UserKnownHostsFile=/dev/null
    -o ConnectTimeout=10
    -o BatchMode=yes
)

if [ ! -f "$SSH_KEY" ]; then
    echo "error: SSH key not found: $SSH_KEY" >&2
    exit 1
fi

wait_for_ssh() {
    local attempts=60
    local i
    for ((i = 1; i <= attempts; i++)); do
        if ssh "${SSH_OPTS[@]}" "$SSH_HOST" 'true' >/dev/null 2>&1; then
            return 0
        fi
        sleep 2
    done
    return 1
}

if ! ssh "${SSH_OPTS[@]}" "$SSH_HOST" 'true' >/dev/null 2>&1; then
    if [ ! -x "$VM_START" ]; then
        echo "error: SSH unreachable and VM start script not executable: $VM_START" >&2
        exit 1
    fi
    echo "=== booting Linux ARM64 VM via $VM_START ==="
    nohup "$VM_START" </dev/null >/tmp/linux-arm-vm.log 2>&1 &
    if ! wait_for_ssh; then
        echo "error: timed out waiting for SSH on $SSH_HOST:$SSH_PORT" >&2
        exit 1
    fi
    echo "=== Linux ARM64 VM SSH is up ==="
fi

echo "=== syncing sources to $SSH_HOST:$SSH_PORT:/work/math-viz-rust ==="
COPYFILE_DISABLE=1 tar -czf - \
    -C "$REPO_DIR" \
    --exclude='.git' \
    --exclude='target' \
    --exclude='target-*' \
    --exclude='vendor' \
    --exclude='build' \
    --exclude='build-*' \
    --exclude='.local' \
    --exclude='.DS_Store' \
    --exclude='web/dist' \
    --exclude='android/.gradle' \
    --exclude='android/app/build' \
    --exclude='android/app/src/main/jniLibs' \
    --exclude='xcode/*.xcodeproj' \
    . \
    | ssh "${SSH_OPTS[@]}" "$SSH_HOST" \
        'mkdir -p /work/math-viz-rust && tar --warning=no-unknown-keyword -xzf - -C /work/math-viz-rust'

echo "=== building, testing, and capturing screenshot inside Linux ARM64 VM ==="
set +e
ssh "${SSH_OPTS[@]}" "$SSH_HOST" 'bash -s' <<'EOF'
set -euo pipefail
export RUSTUP_HOME=/work/.rustup
export CARGO_HOME=/work/.cargo
export PATH="/work/.cargo/bin:$PATH"
if [ -f /home/dev/.profile ]; then
    # shellcheck disable=SC1091
    source /home/dev/.profile
fi

cd /work/math-viz-rust

cargo build --release --bin math-viz-rust
file /work/math-viz-rust/target/release/math-viz-rust
cargo test
./target/release/math-viz-rust --selftest

SHOT_PATH="/work/math-viz-rust/build/linux-arm.png"
mkdir -p "$(dirname "$SHOT_PATH")"
rm -f "$SHOT_PATH"

if command -v xvfb-run >/dev/null 2>&1; then
    echo "=== attempting shot with xvfb-run + x11 + opengl (llvmpipe) ==="
    if xvfb-run -a -s "-screen 0 2560x1600x24" \
        env SDL_VIDEODRIVER=x11 SDL_VIDEO_DRIVER=x11 SDL_RENDER_DRIVER=opengl LIBGL_ALWAYS_SOFTWARE=1 \
        ./target/release/math-viz-rust --route function-viewer --theme electric-cyan --func x3 --a 0.4 --b 1.5 --h -1 --k 1.5 --p 2 --size 1280x800 --dpr 2 --shot "$SHOT_PATH"; then
        echo "xvfb-run shot succeeded"
    else
        echo "xvfb-run shot failed; falling back to default headless shot"
        rm -f "$SHOT_PATH"
        ./target/release/math-viz-rust --route function-viewer --theme electric-cyan --func x3 --a 0.4 --b 1.5 --h -1 --k 1.5 --p 2 --size 1280x800 --dpr 2 --shot "$SHOT_PATH"
    fi
else
    echo "=== xvfb-run not available; running default headless shot ==="
    ./target/release/math-viz-rust --route function-viewer --theme electric-cyan --func x3 --a 0.4 --b 1.5 --h -1 --k 1.5 --p 2 --size 1280x800 --dpr 2 --shot "$SHOT_PATH"
fi

if [ ! -s "$SHOT_PATH" ]; then
    echo "error: remote screenshot is missing or empty: $SHOT_PATH" >&2
    exit 1
fi
ls -lh "$SHOT_PATH"
EOF
BUILD_RC=$?
set -e
echo "remote build exit code: $BUILD_RC"
if [ "$BUILD_RC" -ne 0 ]; then
    exit "$BUILD_RC"
fi

echo "=== fetching screenshot to $OUT_PNG ==="
mkdir -p "$(dirname "$OUT_PNG")"
scp "${SCP_OPTS[@]}" "$SSH_HOST:/work/math-viz-rust/build/linux-arm.png" "$OUT_PNG"

if [ ! -s "$OUT_PNG" ]; then
    echo "error: downloaded screenshot is missing or empty: $OUT_PNG" >&2
    exit 1
fi

ls -lh "$OUT_PNG"
file "$OUT_PNG"
echo "LINUX BUILD & SHOT OK"
