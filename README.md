# MathViz Rust (`math-viz-rust`)

Multi-platform interactive mathematics visualization app built with Rust and SDL3 (`SDL_Renderer`, `taffy`, `swash`, and a safe-Rust `fringe` antialiased vector tessellator). A faithful port of [math-viz](https://github.com/niels4/math-viz) targeting macOS, Web (Emscripten/WASM), Linux ARM64, Windows ARM64, iOS, and Android.

## Quick start

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run
cargo deny check
cargo machete
cargo run --bin math-viz-rust
```

## Headless verification & cross-platform builds

```sh
cargo run --bin math-viz-rust -- --selftest
cargo run --bin math-viz-rust -- --shot /opt/dev/tmp/math-viz-rust/macos.png --size 1280x800 --scale 2
scripts/build-web.sh
scripts/build-linux.sh
scripts/build-windows.sh
scripts/build-ios.sh
scripts/build-android.sh
```

## License

Licensed under the [MIT License](LICENSE).
