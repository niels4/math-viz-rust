# MathViz Rust (`math-viz-rust`)

A portfolio project by Niels Nielsen ([niels4.dev](https://niels4.dev)). Interactive mathematics visualization app built in Rust and SDL3 (`SDL_Renderer`, `taffy` layout, `swash` variable-font shaping and glyph atlas, and a safe-Rust `fringe` antialiased vector tessellator) as a faithful multi-platform port of [math-viz](https://github.com/niels4/math-viz).

One shared Cargo workspace ships native builds for macOS, Windows, Linux, iOS, and Android alongside a WebAssembly build for the browser. Desktop and web targets run the full Welcome page, Function Viewer, six OKLCH color themes, and responsive mobile breakpoints; iOS and Android boot directly into the dedicated mobile layout view with hardware safe-area insets and OS light/dark theme sync.

- **[Open the Rust + WebAssembly app](https://niels4.github.io/math-viz-rust/)** ([Function Viewer](https://niels4.github.io/math-viz-rust/#function-viewer))
- **[Read how it was built](https://niels4.github.io/math-viz/#dev/native)** ([Developer pages](https://niels4.github.io/math-viz/#dev))
- **[Visit portfolio](https://niels4.dev)**
- **[Original React + TypeScript web app](https://niels4.github.io/math-viz/)** ([GitHub](https://github.com/niels4/math-viz))
- **[View the design spec in Figma](https://www.figma.com/design/yj7gdCaBuQw4X2806iUHRc/MathViz?node-id=616-27218&p=f)**

## Platforms

| Platform | Target | Packaging & Backend |
|---|---|---|
| macOS | `aarch64-apple-darwin` | Static SDL3 (`Metal`) |
| Web (WASM) | `wasm32-unknown-emscripten` | Emscripten + WebGL2 + JS URL/theme bridge (`docs/`) |
| Linux | `aarch64-unknown-linux-gnu` | Static SDL3 (`OpenGL`) |
| Windows | `aarch64-pc-windows-gnullvm` | Static SDL3 (`D3D11` / `WARP`) |
| iOS | `aarch64-apple-ios-sim` | Rust `staticlib` + XcodeGen (`Metal`, mobile layout) |
| Android | `aarch64-linux-android` | Rust `cdylib` (`cargo-ndk`, 16 KB aligned) + `libSDL3.so` (`SDLActivity`, mobile layout) |

## Quick start

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run
cargo deny check
cargo machete
cargo run --bin math-viz-rust
```

## Headless verification and cross-platform builds

```sh
cargo run --bin math-viz-rust -- --selftest
cargo run --bin math-viz-rust -- --shot /opt/dev/tmp/math-viz-rust/macos.png --size 1280x800 --dpr 2
scripts/build-web.sh
scripts/build-linux.sh
scripts/build-windows.sh
scripts/build-ios.sh
scripts/build-android.sh
```

## License

Licensed under the [MIT License](LICENSE).
