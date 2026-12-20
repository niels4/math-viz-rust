#![doc = "Thin safe SDL3 FFI shell confining all unsafe sdl3-sys interactions."]

/// Verify SDL3 runtime linkage compiles and returns a valid non-zero version.
#[must_use]
pub fn sdl_compiled_version() -> i32 {
    sdl3_sys::version::SDL_GetVersion()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdl3_version_is_at_least_3_4() {
        assert!(sdl_compiled_version() >= 3_004_000);
    }
}
