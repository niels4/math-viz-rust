# MathViz Rust (`math-viz-rust`)

Multi-platform interactive mathematics visualization app built in Rust (edition 2024, `rustc 1.99.1`) over `SDL_Renderer` (`sdl3-sys`), `taffy`, `swash`, and a safe-Rust `fringe` tessellator. Faithful port of `/opt/dev/agent/src/math-viz` across macOS ARM64, Web (`wasm32-unknown-emscripten`), Linux ARM64, Windows ARM64, iOS Simulator (mobile layout), and Android Emulator (mobile layout).

## Commands

| Command | Purpose |
|---|---|
| `cargo check -p <crate> --all-targets` | Fast inner-loop edit check (<5s, no linking) |
| `cargo fmt --check` | Verify formatting |
| `cargo clippy --workspace --all-targets -- -D warnings` | Enforced selective lints + `lint-check` verification |
| `cargo nextest run` | Isolated process-per-test suite |
| `cargo deny check` | Advisories, licenses, and banned-crate gate (`wasm-bindgen`, `wgpu`, `tokio`) |
| `cargo machete` | Unused dependency check |
| `cargo run --bin math-viz-rust -- --selftest` | Headless renderer + layout + state self-test |
| `cargo run --bin math-viz-rust -- --shot /opt/dev/tmp/math-viz-rust/out.png --size 1280x800 --scale 2` | Headless Metal GPU screenshot (macOS) |
| `scripts/build-{web,linux,windows,ios,android}.sh` | Per-platform cross-build and screenshot capture |

## Workspace architecture and boundaries

- **Pure sans-IO core (`unsafe_code = "forbid"`):** `mv-math`, `mv-theme`, `mv-draw`, `mv-text`, and `mv-ui` never touch `sdl3-sys`, threads, or OS I/O. Every frame is `(AppState, InputEvents, dt_ms, Viewport) -> (AppState, SceneList)`.
- **Thin FFI shell (`crates/mv-sdl`):** Confine all `unsafe` blocks here (`undocumented_unsafe_blocks = "deny"`, `unsafe_op_in_unsafe_fn = "deny"`). Every `extern "C"` callback catches panics with `std::panic::catch_unwind` and calls `std::process::abort()` on unwind. Use `SDL_SetHint` (never `std::env::set_var`).
- **Colorspace:** Default `SDL_COLORSPACE_SRGB` everywhere (including `--shot`) so `fringe` AA, `swash` glyphs, and translucent curves blend in perceptual gamma space matching Canvas2D/CSS.
- **File size:** Keep every hand-written `.rs` file at or under 1,000 lines; split modules before growing past 800 lines.
- **Suppressions:** Never use `#[allow(...)]`; use `#[expect(clippy::..., reason = "...")]` so obsolete suppressions fail to compile.

## Oracle protection and verification

- Never delete, weaken, or skip existing tests to make CI pass.
- Never overwrite golden snapshots (`tests/goldens/**`, `INSTA_UPDATE=always`, `TWENTY_TWENTY=overwrite`) without explicit user approval.
- After filtered `nextest` runs, verify the executed test count is `> 0`.

## Parallel Cargo worktrees

- Never share `CARGO_TARGET_DIR` across concurrent worktrees or concurrent host cross-builds (`Cargo#16804`).
- Never set `build.target-dir` in `.cargo/config.toml`; keep worktrees sibling to the repo so each isolates its own `<worktree>/target` (seed immutable third-party deps via `scripts/seed-worktree-target.sh`).
- Platform build scripts isolate `target-web`, `target-ios`, and `target-android`.

## Skills and Git

- Read `.agents/skills/` before specialized work: `rust-workspace-guardrails`, `rust-idiomatic-core`, `rust-ffi-unsafe-audit`, `rust-verification-testing`, `rust-review-and-refactor`, and `math-viz-spec`.
- If `.local/briefs/build-math-viz-rust.md` and `.local/features.json` exist, check them at session start for current milestone contracts.
- End every commit message with `Co-Authored-By: Gemini <noreply@google.com>`.
