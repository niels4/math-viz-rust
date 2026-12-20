#![doc = "Application entrypoints for desktop, web, iOS staticlib, and Android cdylib."]

/// Run the desktop/CLI application entrypoint.
#[must_use]
pub fn run_cli() -> std::process::ExitCode {
    mv_sdl::run_cli()
}

/// Android entrypoint invoked by SDL3's `SDLActivity`.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn SDL_main(
    _argc: core::ffi::c_int,
    _argv: *mut *mut core::ffi::c_char,
) -> core::ffi::c_int {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let args = mv_sdl::CliArgs::default();
        match mv_sdl::run_interactive(args) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("math-viz-rust android error: {err}");
                1
            }
        }
    }));
    match result {
        Ok(code) => code,
        Err(_) => std::process::abort(),
    }
}

/// iOS entrypoint invoked from `ios/main.c`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mv_ios_main(
    _argc: core::ffi::c_int,
    _argv: *mut *mut core::ffi::c_char,
) -> core::ffi::c_int {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let args = mv_sdl::CliArgs::default();
        match mv_sdl::run_interactive(args) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("math-viz-rust ios error: {err}");
                1
            }
        }
    }));
    match result {
        Ok(code) => code,
        Err(_) => std::process::abort(),
    }
}

/// Emscripten callback invoked when `window.location.hash` changes.
///
/// # Safety
/// `ptr` must be null or point to a valid NUL-terminated UTF-8 C string for the duration of the call.
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mv_on_hash_change(ptr: *const core::ffi::c_char) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if ptr.is_null() {
            return;
        }
        // SAFETY: Caller (`web/bridge.js`) guarantees `ptr` is non-null and NUL-terminated for this call.
        let hash = unsafe { std::ffi::CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        mv_sdl::push_hash_change(hash);
    }));
    if result.is_err() {
        std::process::abort();
    }
}

/// Emscripten callback invoked when `prefers-color-scheme` changes (`1` = dark, `0` = light).
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mv_on_color_scheme(is_dark: core::ffi::c_int) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        mv_sdl::push_color_scheme(is_dark != 0);
    }));
    if result.is_err() {
        std::process::abort();
    }
}

/// Emscripten callback invoked when `prefers-reduced-motion` changes (`1` = reduced, `0` = full).
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mv_on_reduced_motion(reduced: core::ffi::c_int) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        mv_sdl::push_reduced_motion(reduced != 0);
    }));
    if result.is_err() {
        std::process::abort();
    }
}
