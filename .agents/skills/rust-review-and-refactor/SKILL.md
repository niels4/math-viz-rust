---
name: rust-review-and-refactor
description: Performs adversarial diff review ordered by evidence-discarding severity (panics, silent errors, unsafe/FFI bugs, clone bloat, test weakening) and runs scheduled structural refactoring passes (file-size caps, clippy timings, unused deps). Use before merging worker branches or at the end of a milestone. Don't use for initial feature scaffolding (use rust-idiomatic-core).
---

# Rust Review & Refactoring Hygiene

## Review severity order (highest first)

1. **Oracle tampering / test weakening:** Deleted tests, loosened assertions, skipped checks, or tautological tests.
2. **Unsound `unsafe` / FFI lifecycle bugs:** Unchecked null pointers, missing `// SAFETY:` proofs, missing `catch_unwind` -> `abort()` on `extern "C"`, inverted SDL3 drop order, `std::env::set_var`.
3. **Evidence-discarding code:** `#[allow(...)]` (forbidden), unreasoned or growing `#[expect(...)]`, `let _ = fallible()`, `.ok()` dropping errors, `match _ => {}` swallowing `Err`, leftover `todo!()`.
4. **Runtime panic hazards:** `.unwrap()`, `.expect()`, unchecked `[i]` indexing, byte-offset string slicing `&s[..n]`, division by `b == 0.0`, non-finite `NaN`/`Inf` propagation into vertex buffers.
5. **Clone tax & architecture drift:** `.clone()` inside per-frame loops where borrowing works, `Arc<Mutex<T>>` in single-threaded code, SDL types leaking into pure core crates, duplicate re-exports (`M-SINGLE-ITEM-PATH`).

## Pre-merge grep audit

Run on the branch diff before integrating into `main`:
```bash
git diff main...HEAD -- '*.rs' | grep -nE 'unwrap\(|expect\(|unsafe |#\[allow|let _ =|todo!|unimplemented!|Arc<Mutex|\.clone\(\)' || true
wc -l crates/*/src/**/*.rs crates/*/src/*.rs 2>/dev/null | sort -n | tail -n 15
```

## Refactoring triggers (separate from feature commits)

- Split any `.rs` file approaching 800-1,000 lines into cohesive submodules.
- Run `cargo machete` and `cargo deny check` at every milestone boundary.
- Inspect `cargo build --timings` if incremental rebuilds regress and split any monolithic crate exceeding 25% of critical-path build time.
