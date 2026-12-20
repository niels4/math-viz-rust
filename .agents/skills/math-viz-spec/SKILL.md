---
name: math-viz-spec
description: Complete authoritative behavioral, mathematical, theme, typography, icon, and responsive layout specification for porting /opt/dev/agent/src/math-viz to Rust + SDL3. Read before implementing or verifying any crate in math-viz-rust. Don't use for generic Rust toolchain questions (use rust-workspace-guardrails).
---

# MathViz Specification (`math-viz` -> `math-viz-rust`)

Authoritative reference extracted from `/opt/dev/agent/src/math-viz` (`main` @ `fe67675`) plus finalized cross-platform design rulings.

- Read [references/core-plane.md](./references/core-plane.md) for base functions, transform math (`a * g((x - h) / b) + k`), Cartesian plane grid/axes/labels, exact 11-step draw order, scale legend, handles, markers, camera physics, scrubbing, spring/draw animations, and URL hash parameters.
- Read [references/ui-themes.md](./references/ui-themes.md) for all 6 themes (exact `oklch(...)` tokens), bundled subsetted `.ttf` font rules, SVG icons, WelcomePage hero glow/grid layout, Desktop FunctionViewer layout, Mobile Portrait and Mobile Landscape layouts, safe-area rules, text input, and the `"Developer pages"` modal.

## Platform scope summary

- **Desktop (macOS, Linux, Windows) & Web (Emscripten/WASM):** Full interactive app — `WelcomePage` (`#`) and `FunctionViewer` (`#function-viewer?...`), TopBar + SettingsMenu (6 themes, System/Dark/Light), desktop layout AND live responsive switching into mobile portrait/landscape when resized.
- **iOS & Android (`target_os = "ios"` / `"android"`):** Boot directly into `FunctionViewer` with `force_mobile = true` (switching between Mobile Portrait and Mobile Landscape by screen aspect ratio), padded by `SDL_GetWindowSafeArea()` while filling the full window with `--background`, and synced to OS dark/light mode via `SDL_GetSystemTheme()` / `SDL_EVENT_SYSTEM_THEME_CHANGED`.
- **"Developer pages" control:** Kept visually intact on `WelcomePage` footer and `SettingsMenu` footer; clicking opens a dismissible (`Esc` / click outside) `"About MathViz"` modal card using verified `WorkSans` glyphs only.
