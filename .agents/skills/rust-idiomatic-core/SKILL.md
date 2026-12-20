---
name: rust-idiomatic-core
description: Guides sans-IO pure-Rust architecture, flat arenas and newtypes, borrowing over cloning, panic-free error and UTF-8 handling, and numeric safety across core crates (mv-math, mv-theme, mv-draw, mv-text, mv-ui). Use when designing or implementing pure Rust modules. Don't use for SDL3 FFI wrappers (use rust-ffi-unsafe-audit) or workspace manifest changes (use rust-workspace-guardrails).
---

# Idiomatic Sans-IO Rust Core

## Architectural rules

1. **Sans-IO purity (`unsafe_code = "forbid"`):** `mv-math`, `mv-theme`, `mv-draw`, `mv-text`, and `mv-ui` never touch `sdl3-sys`, wall-clock time (`Instant::now`), filesystem I/O, or OS threads. Accept explicit `dt_ms`, `Viewport`, and `InputEvent` values and return updated state plus a `SceneList`.
2. **Flat data over pointer graphs:** Represent handles, markers, layout nodes, and vertex buffers in flat `Vec<T>` / indexed arenas (`usize` / newtype IDs) with free functions taking disjoint slices (`fn step(grid: &Grid, state: &mut State)`). Never reach for `Arc<Mutex<T>>`, `Rc<RefCell<T>>`, or `Box::leak` to appease the borrow checker.
3. **Borrow before cloning:** Pass `&str`, `&[T]`, and `&Theme` instead of `.clone()` on hot paths (especially per-frame draw and layout loops).
4. **Private-field newtypes for units:** Distinguish world coordinates, CSS logical pixels, and physical device pixels with explicit types or clear struct fields (`WorldPt`, `CssPx`, `PhysPx`) so DPI and coordinate-space bugs fail at compile time.
5. **Zero panics in production code:**
   - Never use `.unwrap()`, `.expect()`, unchecked `slice[i]`, or byte slicing `&s[a..b]` (multibyte UTF-8 characters like Unicode minus `−` `U+2212` and `≈` `U+2248` panic on byte slicing).
   - Use `.get(i)`, `.chars()`, `.char_indices()`, `Option`/`Result` combinators, and typed error enums in library crates.
6. **Numeric & float hygiene:** Guard division by zero (`b != 0.0`), check `.is_finite()` on math outputs before plotting, normalize `-0.0` to `0.0`, and prefer explicit checked conversions or bounded helper functions over bare `as` casts.
7. **Single canonical import path (`M-SINGLE-ITEM-PATH`):** Avoid duplicate re-exports of the same type across multiple paths after refactors.
8. **File size cap:** Keep every hand-written `.rs` file at or under 1,000 lines; split by responsibility before reaching 800 lines.
