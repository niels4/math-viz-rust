#![doc = "Application entrypoints for desktop, web, iOS staticlib, and Android cdylib."]

/// Run the desktop/CLI application entrypoint.
#[must_use]
pub fn run_cli() -> std::process::ExitCode {
    let ver = mv_sdl::sdl_compiled_version();
    if ver > 0 {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}
