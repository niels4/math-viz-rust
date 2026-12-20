#!/usr/bin/env bash
# APFS zero-copy seed of immutable third-party Cargo dependency artifacts
# from main's target/ into a new sibling worktree's target/.
set -euo pipefail

MAIN_REPO="${1:-/opt/dev/agent/src/math-viz-rust}"
WT_DIR="${2:-$(pwd)}"

if [[ ! -d "$MAIN_REPO/target" ]]; then
    echo "main target/ not found at $MAIN_REPO/target; skipping seed"
    exit 0
fi
if [[ "$(cd "$MAIN_REPO" && pwd)" == "$(cd "$WT_DIR" && pwd)" ]]; then
    echo "target worktree is main itself; skipping seed"
    exit 0
fi

mkdir -p "$WT_DIR/target"
if [[ -d "$MAIN_REPO/target/debug/deps" && ! -d "$WT_DIR/target/debug/deps" ]]; then
    mkdir -p "$WT_DIR/target/debug"
    cp -cR "$MAIN_REPO/target/debug/deps" "$WT_DIR/target/debug/deps"
    if [[ -d "$MAIN_REPO/target/debug/build" ]]; then
        cp -cR "$MAIN_REPO/target/debug/build" "$WT_DIR/target/debug/build"
    fi
    # Remove mutable workspace crate artifacts so Cargo rebuilds workspace code cleanly.
    rm -rf "$WT_DIR/target/debug/deps"/libmv_* \
           "$WT_DIR/target/debug/deps"/mv_* \
           "$WT_DIR/target/debug/deps"/liblint_check* \
           "$WT_DIR/target/debug/deps"/lint_check* \
           "$WT_DIR/target/debug/deps"/math_viz_rust*
    echo "Seeded APFS third-party debug deps into $WT_DIR/target/debug"
fi
