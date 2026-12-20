---
name: rust-ffi-unsafe-audit
description: Enforces FFI soundness, minimal unsafe surface, single-operation SAFETY comments, panic-abort guards across extern C callbacks, SDL3 handle drop ordering, and Miri/ASan/careful audits in crates/mv-sdl and crates/mv-app. Use when writing, modifying, or reviewing sdl3-sys calls, platform entrypoints, or Emscripten JS bridges. Don't use for pure domain crates (use rust-idiomatic-core).
---

# Rust FFI & Unsafe Audit (`sdl3-sys`)

## Containment and invariants

1. **Confined unsafe surface:** Only `crates/mv-sdl` (and the tiny platform entrypoint shims in `crates/mv-app`) may use `unsafe`. Keep `undocumented_unsafe_blocks = "deny"` and `unsafe_op_in_unsafe_fn = "deny"` active.
2. **One operation per `unsafe` block:** Never wrap whole functions in `unsafe { ... }`. Each `unsafe` block guards one FFI call or pointer dereference with a concrete `// SAFETY:` comment stating the exact pointer non-nullness, lifetime, thread-affinity, and aliasing invariants.
3. **Never unwind across `extern "C"`:** Every SDL3 callback (`app_init`, `app_iterate`, `app_event`, `app_quit`), Emscripten JS callback (`mv_on_hash_change`, `mv_on_color_scheme`, `mv_on_reduced_motion`), and Android/iOS entrypoint wraps Rust code in `std::panic::catch_unwind(AssertUnwindSafe(|| ...))` and calls `std::process::abort()` on `Err(_)`.
4. **Deterministic drop order:** Destroy child SDL3 resources strictly before their owners:
   1. Textures (`glyph_atlas`, `icon_atlas`, `shadow_9grid`, `glow_top`, `glow_body`, `shot_target`)
   2. `SDL_Renderer`
   3. `SDL_Window`
   4. `SDL_Quit()` (only when managing shutdown outside `SDL_EnterAppMainCallbacks`).
   Store them in a wrapper struct whose field order or explicit `Drop` enforces this order so double-free and use-after-destroy are impossible.
5. **Edition 2024 rules:** Use `#[unsafe(no_mangle)]` and `unsafe extern "C"`. Never call `std::env::set_var` (unsafe in Edition 2024); use `SDL_SetHint` with C-string literals (`c"dummy"`) before `SDL_Init`.
6. **SDL3 platform rules:**
   - **Touch/mouse separation:** Set `SDL_HINT_TOUCH_MOUSE_EVENTS` to `c"0"` so finger events never double-fire mouse handlers.
   - **Text input:** Call `SDL_StartTextInput(window)` when an editable field (`XField`, `ScrubValue`) gains focus and `SDL_StopTextInput(window)` on blur.
   - **Headless macOS `--shot`:** Set `SDL_SetHint(SDL_HINT_VIDEO_DRIVER, c"dummy")` before `SDL_Init(SDL_INIT_VIDEO)`, create `SDL_CreateGPURenderer(null, null)`, bind an `SDL_PIXELFORMAT_RGBA32` `SDL_TEXTUREACCESS_TARGET` texture, render, and save via `SDL_RenderReadPixels` + `png` / `SDL_SavePNG`.
   - **Colorspace:** Default `SDL_COLORSPACE_SRGB` everywhere (never feed linear floats to `SDL_RenderGeometry` under `SDL_COLORSPACE_SRGB_LINEAR`).
   - **Entrypoints:** Gate `SDL_main` strictly to `#[cfg(target_os = "android")]` (dynamically linked to `libSDL3.so`). On iOS, export `mv_ios_main` called from `ios/main.c`.

## Verification checklist

- Audit every `unsafe` block and `Drop` impl before merging `mv-sdl` changes.
- Verify zero raw pointer leaks across `SDL_EnterAppMainCallbacks` `appstate` (`Box::into_raw` on init, `Box::from_raw` on quit).
- Run `--selftest` and `--shot` on desktop and confirm clean exit code `0` with zero SDL error logs.
