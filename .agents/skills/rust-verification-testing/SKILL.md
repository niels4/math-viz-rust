---
name: rust-verification-testing
description: Runs tiered Rust verification (check, fmt, clippy -D warnings, nextest, proptest, structural SceneList snapshots, headless Metal --shot visual checks, cargo-deny, cargo-machete) while preventing tautological tests and oracle tampering. Use when authoring tests, validating crates, or verifying multi-platform builds. Don't use for FFI pointer reviews (use rust-ffi-unsafe-audit).
---

# Rust Verification & Testing Ladder

## Latency tiers

- **Tier 0 (inner edit loop, <5s):** `cargo check -p <crate> --all-targets` and `cargo fmt --check`.
- **Tier 1 (crate / milestone gate):**
  ```bash
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo nextest run --no-fail-fast
  ```
- **Tier 2 (pre-merge / release gate):**
  ```bash
  cargo deny check
  cargo machete
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
  cargo run --bin math-viz-rust -- --selftest
  ```
- **Tier 3 (visual & multi-platform gate):** Capture deterministic PNGs via `--shot` on macOS (Metal GPU), Linux (Xvfb + llvmpipe OpenGL), Windows (D3D11/WARP), Playwright Chromium (WebGL2), iOS Simulator (`xcrun simctl`), and Android Emulator (`adb screencap`), and visually inspect every image against `/opt/dev/agent/src/math-viz` reference renders.

## Test quality rules

1. **No tautological tests (`M-TAUTOLOGICAL-TESTS`):** Never test a function by duplicating its implementation constants or asserting `foo(x) == foo(x)`. Test independent mathematical identities, edge cases, and behavioral invariants:
   - `transformed(g, {a, b, h, k}, h + b * u) == a * g(u) + k` (exact anchor invariant for all `baseFunctions`).
   - `proptest` invariants: `format_number` never returns `"-0.00"` and always uses `−` (`U+2212`); `parse_number(&format_number(x))` round-trips within `0.01`; `quantize` is idempotent; `FringeTessellator` emits finite coordinates, alpha in `[0, 1]`, and valid indices `< verts.len()`; OKLCH gamut mapping produces finite channels in `[0, 1]`.
   - **Glyph coverage test:** Assert every literal string used across `WelcomePage`, `FunctionViewer`, `SettingsMenu`, `TransformSection`, `PointsSection`, `About` modal, and formatted readouts resolves to `glyph_id != 0` in `mv-text`'s `FontStack` (zero `.notdef` tofu).
   - **Interaction regression tests:** Dragging handles blocks camera pan; double-clicking/double-tapping resets to default with spring animation; `a=0` or `b=0` input is rejected; pinch zoom anchors midpoint; URL hash round-trips and omits defaults.
2. **Filtered test floor check:** Whenever running a filtered `cargo nextest run -E ...`, confirm at least 1 test executed (a typo in a filter that runs `0 tests` is a failure).
3. **Oracle protection:** Never delete failing assertions, weaken tolerances, or overwrite golden files to turn a failing build green.
