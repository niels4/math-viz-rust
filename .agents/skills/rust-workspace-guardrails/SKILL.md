---
name: rust-workspace-guardrails
description: Configures and audits Cargo workspace guardrails, pinned toolchains, selective [workspace.lints], clippy.toml bans, deny.toml supply-chain policy, cargo-machete, fast dev profiles, and the lint-check verification crate. Use when adding crates, changing Cargo.toml or dependencies, or auditing workspace health. Don't use for FFI/unsafe code audits (use rust-ffi-unsafe-audit) or visual testing (use rust-verification-testing).
---

# Rust Workspace Guardrails

## Required invariants

1. **Pinned toolchain:** Keep `rust-toolchain.toml` pinned (`channel = "1.99.1"` with `clippy`, `rustfmt`) so Clippy rule changes never break autonomous runs mid-milestone.
2. **Workspace lint inheritance:** Every member crate's `Cargo.toml` must declare `[lints] workspace = true`. Only `crates/mv-sdl` overrides `unsafe_code = "allow"` (with `undocumented_unsafe_blocks = "deny"` and `unsafe_op_in_unsafe_fn = "deny"`).
3. **Self-expiring suppressions:** Never write `#[allow(...)]`. Use narrow `#[expect(clippy::..., reason = "...")]` so `unfulfilled_lint_expectations = "deny"` fails compilation once the suppression is obsolete.
4. **Verify lints actually fire:** `crates/lint-check` stays inside workspace `members` with `[lints] workspace = true` and exercises each banned lint behind `#[expect(clippy::..., reason = "verify workspace lint fires")]`. If a workspace lint is accidentally loosened, `cargo clippy --workspace` fails immediately.
5. **Banned crates (`deny.toml`):** `wasm-bindgen`, `web-sys`, `js-sys`, `wgpu`, and `tokio` are banned because `wasm32-unknown-emscripten` + `SDL_Renderer` is incompatible with them. Never add them or weaken `deny.toml`.
6. **Dependency hygiene:** Run `cargo deny check` and `cargo machete` after any dependency change. Keep `Cargo.lock` committed and run parallel workers with `--locked` once fetched.
7. **Parallel worktrees & fast dev builds:** Never set `build.target-dir` in `.cargo/config.toml` and never share `CARGO_TARGET_DIR` across concurrent worktrees or cross-targets (`Cargo#16804`). Seed new worktree `target/` directories on macOS APFS via `scripts/seed-worktree-target.sh`. Keep `[profile.dev] debug = "line-tables-only"` and `[profile.dev.package."*"] debug = false`.
8. **Build scripts:** Emit explicit `cargo::rerun-if-changed=...` lines in every `build.rs` so Cargo never reruns `build.rs` on unrelated edits.
