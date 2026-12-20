#![doc = "Thin safe SDL3 FFI shell confining all unsafe sdl3-sys interactions."]

mod app_loop;
mod atlas_tex;
mod cli;
mod events;
mod glow;
mod raii;
mod render;
mod selftest;
mod shot;
mod web;

pub use app_loop::run_interactive;
pub use cli::{CliArgs, parse_cli_args};
pub use glow::{GlowParams, rasterize_glow};
pub use selftest::run_selftest;
pub use shot::{run_shot, write_png};
pub use web::{push_color_scheme, push_hash_change, push_reduced_motion};

/// Verify SDL3 runtime linkage compiles and returns a valid non-zero version.
#[must_use]
pub fn sdl_compiled_version() -> i32 {
    sdl3_sys::version::SDL_GetVersion()
}

/// Parses process CLI arguments and dispatches to `--selftest`, `--shot`, or interactive mode.
#[must_use]
pub fn run_cli() -> std::process::ExitCode {
    let args = match parse_cli_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(err) => {
            eprintln!("math-viz-rust: {err}");
            return std::process::ExitCode::FAILURE;
        }
    };

    let result = if args.selftest {
        run_selftest()
    } else if let Some(out_path) = args.shot.clone() {
        run_shot(&args, &out_path)
    } else {
        run_interactive(args)
    };

    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("math-viz-rust: {err}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_draw::GlowStop;
    use mv_theme::Color;

    #[test]
    fn sdl3_version_is_at_least_3_4() {
        assert!(sdl_compiled_version() >= 3_004_000);
    }

    #[test]
    fn procedural_glow_produces_soft_centered_alpha() {
        let stops = [
            GlowStop::new(0.0, Color::new(1.0, 0.2, 0.2, 1.0)),
            GlowStop::new(1.0, Color::new(0.2, 0.4, 1.0, 1.0)),
        ];
        let rgba = rasterize_glow(&GlowParams {
            width: 64,
            height: 32,
            rx: 22.0,
            ry: 10.0,
            sigma: 3.0,
            overall_alpha: 0.5,
            stops: &stops,
        });
        assert_eq!(rgba.len(), 64 * 32 * 4);
        // Center pixel alpha should be strictly greater than corner pixel alpha.
        let center_idx = (16 * 64 + 32) * 4 + 3;
        let corner_idx = 3;
        let center_a = rgba.get(center_idx).copied().unwrap_or(0);
        let corner_a = rgba.get(corner_idx).copied().unwrap_or(255);
        assert!(center_a > corner_a);
        assert!(center_a > 40);
    }
}
