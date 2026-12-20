//! Safe RAII wrappers over `sdl3-sys` handles with strict drop ordering.
//!
//! Drop order for platform resources (from child to owner):
//! 1. Textures (`glyph_atlas`, `glow_cache`, `shot_target`)
//! 2. System cursors (`CursorCache`)
//! 3. `SDL_Renderer`
//! 4. `SDL_Window`
//! 5. `SDL_Quit()` (only when managing shutdown outside `SDL_EnterAppMainCallbacks`).

use std::ffi::{CStr, CString, c_char, c_float, c_int};
use std::fmt;
use std::ptr::NonNull;

use mv_draw::Rect;
use mv_theme::{Color, SystemScheme};
use mv_ui::{CursorKind, SafeAreaInsets};
use sdl3_sys::blendmode::SDL_BLENDMODE_BLEND;
use sdl3_sys::hints::SDL_SetHint;
use sdl3_sys::init::{SDL_INIT_VIDEO, SDL_Init, SDL_Quit};
use sdl3_sys::keyboard::{SDL_SetTextInputArea, SDL_StartTextInput, SDL_StopTextInput};
use sdl3_sys::misc::SDL_OpenURL;
use sdl3_sys::mouse::{
    SDL_CreateSystemCursor, SDL_Cursor, SDL_DestroyCursor, SDL_SYSTEM_CURSOR_DEFAULT,
    SDL_SYSTEM_CURSOR_EW_RESIZE, SDL_SYSTEM_CURSOR_MOVE, SDL_SYSTEM_CURSOR_NS_RESIZE,
    SDL_SYSTEM_CURSOR_POINTER, SDL_SYSTEM_CURSOR_TEXT, SDL_SetCursor,
};
use sdl3_sys::pixels::{SDL_FColor, SDL_PIXELFORMAT_RGBA32};
use sdl3_sys::rect::{SDL_FRect, SDL_Rect};
use sdl3_sys::render::{
    SDL_CreateTexture, SDL_CreateWindowAndRenderer, SDL_DestroyRenderer, SDL_DestroyTexture,
    SDL_GetRendererName, SDL_RenderClear, SDL_RenderGeometry, SDL_RenderPresent,
    SDL_RenderReadPixels, SDL_RenderTexture, SDL_Renderer, SDL_SetRenderClipRect,
    SDL_SetRenderDrawBlendMode, SDL_SetRenderDrawColorFloat, SDL_SetRenderTarget,
    SDL_SetTextureBlendMode, SDL_SetTextureScaleMode, SDL_TEXTUREACCESS_STATIC,
    SDL_TEXTUREACCESS_STREAMING, SDL_TEXTUREACCESS_TARGET, SDL_Texture, SDL_UpdateTexture,
    SDL_Vertex,
};
use sdl3_sys::surface::{
    SDL_ConvertSurface, SDL_DestroySurface, SDL_SCALEMODE_LINEAR, SDL_Surface,
};
use sdl3_sys::timer::SDL_GetTicksNS;
use sdl3_sys::video::{
    SDL_DestroyWindow, SDL_GetSystemTheme, SDL_GetWindowDisplayScale, SDL_GetWindowSafeArea,
    SDL_GetWindowSize, SDL_GetWindowSizeInPixels, SDL_SYSTEM_THEME_LIGHT,
    SDL_WINDOW_HIGH_PIXEL_DENSITY, SDL_WINDOW_RESIZABLE, SDL_Window,
};

#[cfg(target_os = "macos")]
use sdl3_sys::gpu::SDL_GetGPUDeviceDriver;
#[cfg(target_os = "macos")]
use sdl3_sys::render::{SDL_CreateGPURenderer, SDL_GetGPURendererDevice};

/// Returns the latest SDL error message as a UTF-8 string.
#[must_use]
pub fn sdl_error() -> String {
    let ptr = sdl3_sys::error::SDL_GetError();
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: `ptr` is non-null and NUL-terminated per SDL_GetError contract; read immediately before another SDL call.
    let msg = unsafe { CStr::from_ptr(ptr) };
    msg.to_string_lossy().into_owned()
}

/// Sets an SDL configuration hint before initialization (safe alternative to `std::env::set_var`).
pub fn set_hint(name: &CStr, value: &CStr) -> bool {
    // SAFETY: Both `name` and `value` are valid NUL-terminated C strings live for the duration of the call.
    unsafe { SDL_SetHint(name.as_ptr(), value.as_ptr()) }
}

/// Queries the OS color scheme via `SDL_GetSystemTheme`.
#[must_use]
pub fn system_theme() -> SystemScheme {
    // SAFETY: SDL_GetSystemTheme takes no pointers and is safe to call on the main thread after video init.
    let theme = unsafe { SDL_GetSystemTheme() };
    if theme == SDL_SYSTEM_THEME_LIGHT {
        SystemScheme::Light
    } else {
        SystemScheme::Dark
    }
}

/// Opens an external URL via the platform browser handler (`SDL_OpenURL`).
pub fn open_url(url: &str) -> Result<(), String> {
    let c_url = CString::new(url).map_err(|e| format!("URL contains interior NUL byte: {e}"))?;
    // SAFETY: `c_url` is a valid NUL-terminated UTF-8 C string live for the duration of the call.
    let ok = unsafe { SDL_OpenURL(c_url.as_ptr()) };
    if ok { Ok(()) } else { Err(sdl_error()) }
}

/// Returns a monotonic timestamp in nanoseconds from `SDL_GetTicksNS`.
#[must_use]
pub fn ticks_ns() -> u64 {
    // SAFETY: SDL_GetTicksNS takes no pointers and has no thread-safety restrictions.
    unsafe { SDL_GetTicksNS() }
}

/// RAII guard for standalone `SDL_Init(SDL_INIT_VIDEO)` / `SDL_Quit()` lifetimes.
///
/// Do NOT construct this inside `SDL_EnterAppMainCallbacks`, where SDL owns init/quit.
pub struct SdlContext {
    _private: (),
}

impl fmt::Debug for SdlContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdlContext").finish()
    }
}

impl SdlContext {
    /// Initializes SDL3 video subsystem.
    pub fn init_video() -> Result<Self, String> {
        // SAFETY: Called on the main thread during startup before any SDL video objects exist.
        let ok = unsafe { SDL_Init(SDL_INIT_VIDEO) };
        if ok {
            Ok(Self { _private: () })
        } else {
            Err(format!("SDL_Init(SDL_INIT_VIDEO) failed: {}", sdl_error()))
        }
    }
}

impl Drop for SdlContext {
    fn drop(&mut self) {
        // SAFETY: All child textures, cursors, renderers, and windows must be dropped before `SdlContext`.
        unsafe { SDL_Quit() };
    }
}

/// RAII wrapper over a non-null `SDL_Window`.
pub struct SdlWindow {
    ptr: NonNull<SDL_Window>,
}

impl fmt::Debug for SdlWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdlWindow").field("ptr", &self.ptr).finish()
    }
}

impl SdlWindow {
    /// Creates a resizable, high-pixel-density window together with its `SDL_Renderer`.
    pub fn create_with_renderer(
        title: &CStr,
        width: c_int,
        height: c_int,
    ) -> Result<(Self, SdlRenderer), String> {
        let flags = SDL_WINDOW_HIGH_PIXEL_DENSITY | SDL_WINDOW_RESIZABLE;
        let mut raw_win: *mut SDL_Window = std::ptr::null_mut();
        let mut raw_ren: *mut SDL_Renderer = std::ptr::null_mut();
        // SAFETY: `title` is a valid NUL-terminated C string; `raw_win` and `raw_ren` are valid writable out-pointers on the main thread.
        let ok = unsafe {
            SDL_CreateWindowAndRenderer(
                title.as_ptr(),
                width,
                height,
                flags,
                &raw mut raw_win,
                &raw mut raw_ren,
            )
        };
        if !ok {
            return Err(format!(
                "SDL_CreateWindowAndRenderer failed: {}",
                sdl_error()
            ));
        }
        let win = NonNull::new(raw_win)
            .ok_or_else(|| "SDL_CreateWindowAndRenderer returned null window".to_owned())?;
        let ren = match NonNull::new(raw_ren) {
            Some(ptr) => ptr,
            None => {
                // SAFETY: `win` is an owned non-null SDL_Window created above; clean it up before returning error.
                unsafe { SDL_DestroyWindow(win.as_ptr()) };
                return Err("SDL_CreateWindowAndRenderer returned null renderer".to_owned());
            }
        };
        let win = SdlWindow { ptr: win };
        let renderer = SdlRenderer { ptr: ren };
        renderer.set_draw_blend_mode_blend()?;
        Ok((win, renderer))
    }

    /// Queries the window size in SDL window coordinates (points on macOS, pixels on HiDPI Win/X11/Android).
    #[must_use]
    pub fn size_in_window_coords(&self) -> (i32, i32) {
        let mut w: c_int = 0;
        let mut h: c_int = 0;
        // SAFETY: `self.ptr` is a live SDL_Window owned on the main thread; `w` and `h` are valid writable out-pointers.
        let ok = unsafe { SDL_GetWindowSize(self.ptr.as_ptr(), &raw mut w, &raw mut h) };
        if ok && w > 0 && h > 0 { (w, h) } else { (1, 1) }
    }

    /// Computes `(sx, sy)` scale factors converting SDL window coordinates into logical CSS pixels.
    #[must_use]
    pub fn window_to_logical_scale(&self, dpr: f32) -> (f32, f32) {
        let safe_dpr = if dpr.is_finite() && dpr >= 1.0 {
            dpr
        } else {
            1.0
        };
        let (pw, ph) = self.size_in_pixels();
        let (ww, wh) = self.size_in_window_coords();
        let lw = (int_to_f32(pw) / safe_dpr).max(1.0);
        let lh = (int_to_f32(ph) / safe_dpr).max(1.0);
        (lw / int_to_f32(ww.max(1)), lh / int_to_f32(wh.max(1)))
    }

    /// Queries the drawable window size in physical pixels.
    #[must_use]
    pub fn size_in_pixels(&self) -> (i32, i32) {
        let mut w: c_int = 0;
        let mut h: c_int = 0;
        // SAFETY: `self.ptr` is a live SDL_Window owned on the main thread; `w` and `h` are valid writable out-pointers.
        let ok = unsafe { SDL_GetWindowSizeInPixels(self.ptr.as_ptr(), &raw mut w, &raw mut h) };
        if ok && w > 0 && h > 0 { (w, h) } else { (1, 1) }
    }

    /// Queries the window display scale (`>= 1.0`).
    #[must_use]
    pub fn display_scale(&self) -> f32 {
        // SAFETY: `self.ptr` is a live SDL_Window owned on the main thread.
        let scale = unsafe { SDL_GetWindowDisplayScale(self.ptr.as_ptr()) };
        if scale.is_finite() && scale >= 1.0 {
            scale
        } else {
            1.0
        }
    }

    /// Queries the platform safe-area insets converted from SDL window coordinates into logical pixels.
    #[must_use]
    pub fn safe_area_logical(&self, dpr: f32) -> SafeAreaInsets {
        let mut safe = SDL_Rect {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        };
        // SAFETY: `self.ptr` is a live SDL_Window on the main thread; `safe` is a valid writable out-pointer.
        let ok = unsafe { SDL_GetWindowSafeArea(self.ptr.as_ptr(), &raw mut safe) };
        if !ok || safe.w <= 0 || safe.h <= 0 {
            return SafeAreaInsets::ZERO;
        }
        let (ww, wh) = self.size_in_window_coords();
        let (sx, sy) = self.window_to_logical_scale(dpr);
        let top = (int_to_f32(safe.y) * sy).max(0.0);
        let left = (int_to_f32(safe.x) * sx).max(0.0);
        let right = (int_to_f32(ww.saturating_sub(safe.x.saturating_add(safe.w))) * sx).max(0.0);
        let bottom = (int_to_f32(wh.saturating_sub(safe.y.saturating_add(safe.h))) * sy).max(0.0);
        SafeAreaInsets::new(top, right, bottom, left)
    }

    /// Enables OS/IME text input for this window.
    pub fn start_text_input(&self) {
        // SAFETY: `self.ptr` is a live SDL_Window on the main thread.
        if !unsafe { SDL_StartTextInput(self.ptr.as_ptr()) } {
            eprintln!("math-viz-rust: SDL_StartTextInput failed: {}", sdl_error());
        }
    }

    /// Disables OS/IME text input for this window.
    pub fn stop_text_input(&self) {
        // SAFETY: `self.ptr` is a live SDL_Window on the main thread.
        if !unsafe { SDL_StopTextInput(self.ptr.as_ptr()) } {
            eprintln!("math-viz-rust: SDL_StopTextInput failed: {}", sdl_error());
        }
    }

    /// Updates the IME candidate rectangle by converting logical pixels into SDL window coordinates.
    pub fn set_text_input_area(&self, rect: Rect, win_to_logical: (f32, f32)) {
        let inv_x = if win_to_logical.0.is_finite() && win_to_logical.0 > 0.0 {
            1.0 / win_to_logical.0
        } else {
            1.0
        };
        let inv_y = if win_to_logical.1.is_finite() && win_to_logical.1 > 0.0 {
            1.0 / win_to_logical.1
        } else {
            1.0
        };
        let sdl_rect = SDL_Rect {
            x: f32_to_i32_floor(rect.x * inv_x),
            y: f32_to_i32_floor(rect.y * inv_y),
            w: f32_to_i32_ceil(rect.w * inv_x).max(1),
            h: f32_to_i32_ceil(rect.h * inv_y).max(1),
        };
        // SAFETY: `self.ptr` is a live SDL_Window on the main thread; `sdl_rect` lives for the duration of the call.
        if !unsafe { SDL_SetTextInputArea(self.ptr.as_ptr(), &raw const sdl_rect, 0) } {
            eprintln!(
                "math-viz-rust: SDL_SetTextInputArea failed: {}",
                sdl_error()
            );
        }
    }
}

impl Drop for SdlWindow {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` is uniquely owned by this wrapper and must be destroyed after any attached `SDL_Renderer`.
        unsafe { SDL_DestroyWindow(self.ptr.as_ptr()) };
    }
}

/// RAII wrapper over a non-null `SDL_Renderer`.
pub struct SdlRenderer {
    ptr: NonNull<SDL_Renderer>,
}

impl fmt::Debug for SdlRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdlRenderer")
            .field("ptr", &self.ptr)
            .finish()
    }
}

impl SdlRenderer {
    /// Creates a headless GPU renderer (Metal on macOS) configured with `SDL_BLENDMODE_BLEND`.
    #[cfg(target_os = "macos")]
    pub fn create_headless_gpu() -> Result<Self, String> {
        // SAFETY: Passing null device and null window asks SDL3 to create a headless GPU renderer on the main thread.
        let raw = unsafe { SDL_CreateGPURenderer(std::ptr::null_mut(), std::ptr::null_mut()) };
        let renderer = NonNull::new(raw)
            .map(|ptr| Self { ptr })
            .ok_or_else(|| format!("SDL_CreateGPURenderer failed: {}", sdl_error()))?;
        renderer.set_draw_blend_mode_blend()?;
        Ok(renderer)
    }

    /// Enables alpha blending for untextured draw calls including `SDL_RenderGeometry`.
    pub fn set_draw_blend_mode_blend(&self) -> Result<(), String> {
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread.
        let ok = unsafe { SDL_SetRenderDrawBlendMode(self.ptr.as_ptr(), SDL_BLENDMODE_BLEND) };
        if ok {
            Ok(())
        } else {
            Err(format!(
                "SDL_SetRenderDrawBlendMode failed: {}",
                sdl_error()
            ))
        }
    }

    /// Queries the active renderer driver name (e.g. `"gpu"`, `"metal"`, `"software"`).
    #[must_use]
    pub fn name(&self) -> String {
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread.
        let ptr: *const c_char = unsafe { SDL_GetRendererName(self.ptr.as_ptr()) };
        if ptr.is_null() {
            return "unknown".to_owned();
        }
        // SAFETY: `ptr` is a valid NUL-terminated static string returned by SDL_GetRendererName.
        let cstr = unsafe { CStr::from_ptr(ptr) };
        cstr.to_string_lossy().into_owned()
    }

    /// Queries the underlying `SDL_GPUDevice` driver name when backed by `SDL_GPURenderer`.
    #[must_use]
    pub fn gpu_driver_name(&self) -> Option<String> {
        #[cfg(target_os = "macos")]
        {
            // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread.
            let dev = unsafe { SDL_GetGPURendererDevice(self.ptr.as_ptr()) };
            if dev.is_null() {
                return None;
            }
            // SAFETY: `dev` is a live SDL_GPUDevice owned by `self.ptr` on the main thread.
            let ptr: *const c_char = unsafe { SDL_GetGPUDeviceDriver(dev) };
            if ptr.is_null() {
                return None;
            }
            // SAFETY: `ptr` is a valid NUL-terminated static string returned by SDL_GetGPUDeviceDriver.
            let cstr = unsafe { CStr::from_ptr(ptr) };
            Some(cstr.to_string_lossy().into_owned())
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }

    /// Returns a formatted driver description such as `"gpu (metal)"` or `"software"`.
    #[must_use]
    pub fn driver_label(&self) -> String {
        let name = self.name();
        match self.gpu_driver_name() {
            Some(gpu) => format!("{name} ({gpu})"),
            None => name,
        }
    }

    /// Sets the active draw/clear color in sRGB floats.
    pub fn set_draw_color(&self, color: Color) {
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread.
        if !unsafe {
            SDL_SetRenderDrawColorFloat(
                self.ptr.as_ptr(),
                color.r as c_float,
                color.g as c_float,
                color.b as c_float,
                color.a as c_float,
            )
        } {
            eprintln!(
                "math-viz-rust: SDL_SetRenderDrawColorFloat failed: {}",
                sdl_error()
            );
        }
    }

    /// Clears the current render target using the active draw color.
    pub fn clear(&self) -> Result<(), String> {
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread.
        let ok = unsafe { SDL_RenderClear(self.ptr.as_ptr()) };
        if ok {
            Ok(())
        } else {
            Err(format!("SDL_RenderClear failed: {}", sdl_error()))
        }
    }

    /// Presents the rendered backbuffer.
    pub fn present(&self) {
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread.
        if !unsafe { SDL_RenderPresent(self.ptr.as_ptr()) } {
            eprintln!("math-viz-rust: SDL_RenderPresent failed: {}", sdl_error());
        }
    }

    /// Sets or clears the physical-pixel clip rectangle.
    pub fn set_clip_rect(&self, rect: Option<SDL_Rect>) {
        let ptr = rect.as_ref().map_or(std::ptr::null(), |r| &raw const *r);
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread; `ptr` is null or points to a stack SDL_Rect live for the call.
        if !unsafe { SDL_SetRenderClipRect(self.ptr.as_ptr(), ptr) } {
            eprintln!(
                "math-viz-rust: SDL_SetRenderClipRect failed: {}",
                sdl_error()
            );
        }
    }

    /// Sets or resets the current render target texture (`None` restores the window backbuffer).
    pub fn set_target(&self, texture: Option<&SdlTexture>) -> Result<(), String> {
        let ptr = texture.map_or(std::ptr::null_mut(), SdlTexture::as_ptr);
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread; `ptr` is null or a live target texture created by this renderer.
        let ok = unsafe { SDL_SetRenderTarget(self.ptr.as_ptr(), ptr) };
        if ok {
            Ok(())
        } else {
            Err(format!("SDL_SetRenderTarget failed: {}", sdl_error()))
        }
    }

    /// Draws indexed triangle geometry with optional texture in `SDL_COLORSPACE_SRGB`.
    pub fn render_geometry(
        &self,
        texture: Option<&SdlTexture>,
        vertices: &[SDL_Vertex],
        indices: &[c_int],
    ) -> Result<(), String> {
        if vertices.is_empty() || indices.is_empty() {
            return Ok(());
        }
        let num_verts = c_int::try_from(vertices.len())
            .map_err(|e| format!("vertex count exceeds c_int::MAX: {e}"))?;
        let num_indices = c_int::try_from(indices.len())
            .map_err(|e| format!("index count exceeds c_int::MAX: {e}"))?;
        let tex_ptr = texture.map_or(std::ptr::null_mut(), SdlTexture::as_ptr);
        // SAFETY: `self.ptr` is live; `tex_ptr` is null or owned by this renderer; `vertices` and `indices` slices match `num_verts`/`num_indices`.
        let ok = unsafe {
            SDL_RenderGeometry(
                self.ptr.as_ptr(),
                tex_ptr,
                vertices.as_ptr(),
                num_verts,
                indices.as_ptr(),
                num_indices,
            )
        };
        if ok {
            Ok(())
        } else {
            Err(format!("SDL_RenderGeometry failed: {}", sdl_error()))
        }
    }

    /// Draws an entire texture stretched into `dst`.
    pub fn render_texture(&self, texture: &SdlTexture, dst: SDL_FRect) -> Result<(), String> {
        // SAFETY: `self.ptr` and `texture.as_ptr()` are live on the main thread; `dst` lives for the call.
        let ok = unsafe {
            SDL_RenderTexture(
                self.ptr.as_ptr(),
                texture.as_ptr(),
                std::ptr::null(),
                &raw const dst,
            )
        };
        if ok {
            Ok(())
        } else {
            Err(format!("SDL_RenderTexture failed: {}", sdl_error()))
        }
    }

    /// Reads pixels from the current render target into a managed [`SdlSurface`].
    pub fn read_pixels(&self, rect: Option<SDL_Rect>) -> Result<SdlSurface, String> {
        let ptr = rect.as_ref().map_or(std::ptr::null(), |r| &raw const *r);
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread; `ptr` is null or points to a valid SDL_Rect.
        let raw = unsafe { SDL_RenderReadPixels(self.ptr.as_ptr(), ptr) };
        NonNull::new(raw)
            .map(|p| SdlSurface { ptr: p })
            .ok_or_else(|| format!("SDL_RenderReadPixels failed: {}", sdl_error()))
    }

    /// Creates a streaming RGBA32 texture for dynamic dirty-rect uploads (e.g. glyph atlas).
    pub fn create_streaming_rgba32(&self, width: u32, height: u32) -> Result<SdlTexture, String> {
        self.create_texture(SDL_TEXTUREACCESS_STREAMING, width, height)
    }

    /// Creates a static RGBA32 texture (e.g. procedural backdrop glow).
    pub fn create_static_rgba32(&self, width: u32, height: u32) -> Result<SdlTexture, String> {
        self.create_texture(SDL_TEXTUREACCESS_STATIC, width, height)
    }

    /// Creates a render-target RGBA32 texture (e.g. headless `--shot` output).
    pub fn create_target_rgba32(&self, width: u32, height: u32) -> Result<SdlTexture, String> {
        self.create_texture(SDL_TEXTUREACCESS_TARGET, width, height)
    }

    fn create_texture(
        &self,
        access: sdl3_sys::render::SDL_TextureAccess,
        width: u32,
        height: u32,
    ) -> Result<SdlTexture, String> {
        let w =
            c_int::try_from(width.max(1)).map_err(|e| format!("texture width overflow: {e}"))?;
        let h =
            c_int::try_from(height.max(1)).map_err(|e| format!("texture height overflow: {e}"))?;
        // SAFETY: `self.ptr` is a live SDL_Renderer on the main thread; dimensions are strictly positive.
        let raw =
            unsafe { SDL_CreateTexture(self.ptr.as_ptr(), SDL_PIXELFORMAT_RGBA32, access, w, h) };
        let ptr = NonNull::new(raw)
            .ok_or_else(|| format!("SDL_CreateTexture failed: {}", sdl_error()))?;
        let tex = SdlTexture {
            ptr,
            width: width.max(1),
            height: height.max(1),
        };
        tex.set_blend_mode_blend()?;
        tex.set_scale_mode_linear()?;
        Ok(tex)
    }
}

impl Drop for SdlRenderer {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` is uniquely owned and must be dropped after all child textures and before `SdlWindow`.
        unsafe { SDL_DestroyRenderer(self.ptr.as_ptr()) };
    }
}

/// RAII wrapper over a non-null `SDL_Texture`.
pub struct SdlTexture {
    ptr: NonNull<SDL_Texture>,
    width: u32,
    height: u32,
}

impl fmt::Debug for SdlTexture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdlTexture")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

impl SdlTexture {
    /// Returns the raw `SDL_Texture` pointer.
    #[must_use]
    pub const fn as_ptr(&self) -> *mut SDL_Texture {
        self.ptr.as_ptr()
    }

    /// Texture width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Texture height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Enables standard alpha blending (`SDL_BLENDMODE_BLEND`).
    pub fn set_blend_mode_blend(&self) -> Result<(), String> {
        // SAFETY: `self.ptr` is a live SDL_Texture on the main thread.
        let ok = unsafe { SDL_SetTextureBlendMode(self.ptr.as_ptr(), SDL_BLENDMODE_BLEND) };
        if ok {
            Ok(())
        } else {
            Err(format!("SDL_SetTextureBlendMode failed: {}", sdl_error()))
        }
    }

    /// Enables linear filtering (`SDL_SCALEMODE_LINEAR`).
    pub fn set_scale_mode_linear(&self) -> Result<(), String> {
        // SAFETY: `self.ptr` is a live SDL_Texture on the main thread.
        let ok = unsafe { SDL_SetTextureScaleMode(self.ptr.as_ptr(), SDL_SCALEMODE_LINEAR) };
        if ok {
            Ok(())
        } else {
            Err(format!("SDL_SetTextureScaleMode failed: {}", sdl_error()))
        }
    }

    /// Uploads tightly-packed RGBA32 pixel bytes into `rect` (or the full texture if `None`).
    pub fn update_rgba32(
        &self,
        rect: Option<SDL_Rect>,
        pixels: &[u8],
        pitch_bytes: usize,
    ) -> Result<(), String> {
        let pitch =
            c_int::try_from(pitch_bytes).map_err(|e| format!("pitch exceeds c_int: {e}"))?;
        let rect_ptr = rect.as_ref().map_or(std::ptr::null(), |r| &raw const *r);
        let required_rows =
            rect.map_or(self.height as usize, |r| usize::try_from(r.h).unwrap_or(0));
        let min_len = pitch_bytes.saturating_mul(required_rows);
        if pixels.len() < min_len {
            return Err("RGBA32 upload buffer smaller than rect * pitch".to_owned());
        }
        // SAFETY: `self.ptr` is live; `pixels` contains at least `required_rows * pitch_bytes` bytes; `rect_ptr` is null or valid.
        let ok = unsafe {
            SDL_UpdateTexture(self.ptr.as_ptr(), rect_ptr, pixels.as_ptr().cast(), pitch)
        };
        if ok {
            Ok(())
        } else {
            Err(format!("SDL_UpdateTexture failed: {}", sdl_error()))
        }
    }
}

impl Drop for SdlTexture {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` is uniquely owned and must be destroyed before its owning `SDL_Renderer`.
        unsafe { SDL_DestroyTexture(self.ptr.as_ptr()) };
    }
}

/// RAII wrapper over a non-null `SDL_Surface`.
pub struct SdlSurface {
    ptr: NonNull<SDL_Surface>,
}

impl fmt::Debug for SdlSurface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SdlSurface")
            .field("ptr", &self.ptr)
            .finish()
    }
}

impl SdlSurface {
    /// Copies RGBA32 pixels row-by-row respecting `surface.pitch`, converting format if needed.
    ///
    /// Returns `(width, height, packed_rgba)`.
    pub fn copy_rgba32(&self) -> Result<(u32, u32, Vec<u8>), String> {
        // SAFETY: `self.ptr` is a uniquely owned valid `SDL_Surface` returned by SDL_RenderReadPixels.
        let raw_format = unsafe { self.ptr.as_ref().format };
        if raw_format != SDL_PIXELFORMAT_RGBA32 {
            // SAFETY: `self.ptr` is a live valid `SDL_Surface`; SDL_ConvertSurface allocates a new owned surface.
            let conv_raw = unsafe { SDL_ConvertSurface(self.ptr.as_ptr(), SDL_PIXELFORMAT_RGBA32) };
            let conv_ptr = NonNull::new(conv_raw)
                .ok_or_else(|| format!("SDL_ConvertSurface failed: {}", sdl_error()))?;
            let converted = Self { ptr: conv_ptr };
            return converted.copy_rgba32_packed();
        }
        self.copy_rgba32_packed()
    }

    fn copy_rgba32_packed(&self) -> Result<(u32, u32, Vec<u8>), String> {
        // SAFETY: `self.ptr` is a uniquely owned valid `SDL_Surface` verified to be `SDL_PIXELFORMAT_RGBA32`.
        let surf = unsafe { self.ptr.as_ref() };
        let w = u32::try_from(surf.w).map_err(|e| format!("negative surface width: {e}"))?;
        let h = u32::try_from(surf.h).map_err(|e| format!("negative surface height: {e}"))?;
        let pitch =
            usize::try_from(surf.pitch).map_err(|e| format!("negative surface pitch: {e}"))?;
        if surf.pixels.is_null() {
            return Err("SDL_Surface pixel buffer is null".to_owned());
        }
        let row_bytes = (w as usize)
            .checked_mul(4)
            .ok_or_else(|| "surface row byte count overflow".to_owned())?;
        if pitch < row_bytes {
            return Err("surface pitch smaller than RGBA row width".to_owned());
        }
        let total_src = pitch
            .checked_mul(h as usize)
            .ok_or_else(|| "surface buffer size overflow".to_owned())?;
        // SAFETY: `surf.pixels` is non-null and holds at least `pitch * h` readable bytes while `self` is alive.
        let src = unsafe { std::slice::from_raw_parts(surf.pixels.cast::<u8>(), total_src) };

        let total_dst = row_bytes
            .checked_mul(h as usize)
            .ok_or_else(|| "destination buffer overflow".to_owned())?;
        let mut out = vec![0u8; total_dst];
        for row in 0..(h as usize) {
            let s0 = row.saturating_mul(pitch);
            let s1 = s0.saturating_add(row_bytes);
            let d0 = row.saturating_mul(row_bytes);
            let d1 = d0.saturating_add(row_bytes);
            if let (Some(src_row), Some(dst_row)) = (src.get(s0..s1), out.get_mut(d0..d1)) {
                dst_row.copy_from_slice(src_row);
            }
        }
        Ok((w, h, out))
    }
}

impl Drop for SdlSurface {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` is uniquely owned by this wrapper.
        unsafe { SDL_DestroySurface(self.ptr.as_ptr()) };
    }
}

/// RAII cache of system cursor handles mapped from [`CursorKind`].
pub struct CursorCache {
    current: CursorKind,
    default: Option<NonNull<SDL_Cursor>>,
    pointer: Option<NonNull<SDL_Cursor>>,
    grab: Option<NonNull<SDL_Cursor>>,
    ew_resize: Option<NonNull<SDL_Cursor>>,
    ns_resize: Option<NonNull<SDL_Cursor>>,
    text: Option<NonNull<SDL_Cursor>>,
}

impl fmt::Debug for CursorCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CursorCache")
            .field("current", &self.current)
            .finish_non_exhaustive()
    }
}

impl Default for CursorCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CursorCache {
    /// Creates an empty cursor cache; handles are allocated lazily on first use.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            current: CursorKind::Default,
            default: None,
            pointer: None,
            grab: None,
            ew_resize: None,
            ns_resize: None,
            text: None,
        }
    }

    /// Updates the OS cursor only when `kind` changes.
    pub fn apply(&mut self, kind: CursorKind) {
        if kind == self.current {
            return;
        }
        let cursor = match kind {
            CursorKind::Default => {
                Self::get_or_create(&mut self.default, SDL_SYSTEM_CURSOR_DEFAULT)
            }
            CursorKind::Pointer => {
                Self::get_or_create(&mut self.pointer, SDL_SYSTEM_CURSOR_POINTER)
            }
            CursorKind::Grab | CursorKind::Grabbing => {
                Self::get_or_create(&mut self.grab, SDL_SYSTEM_CURSOR_MOVE)
            }
            CursorKind::EwResize => {
                Self::get_or_create(&mut self.ew_resize, SDL_SYSTEM_CURSOR_EW_RESIZE)
            }
            CursorKind::NsResize => {
                Self::get_or_create(&mut self.ns_resize, SDL_SYSTEM_CURSOR_NS_RESIZE)
            }
            CursorKind::Text => Self::get_or_create(&mut self.text, SDL_SYSTEM_CURSOR_TEXT),
        };
        if let Some(ptr) = cursor {
            // SAFETY: `ptr` is a live `SDL_Cursor` owned by `self` on the main thread.
            if unsafe { SDL_SetCursor(ptr.as_ptr()) } {
                self.current = kind;
            } else {
                eprintln!("math-viz-rust: SDL_SetCursor failed: {}", sdl_error());
            }
        }
    }

    fn get_or_create(
        slot: &mut Option<NonNull<SDL_Cursor>>,
        id: sdl3_sys::mouse::SDL_SystemCursor,
    ) -> Option<NonNull<SDL_Cursor>> {
        if let Some(ptr) = *slot {
            return Some(ptr);
        }
        // SAFETY: Called on the main thread while SDL video is active.
        let raw = unsafe { SDL_CreateSystemCursor(id) };
        *slot = NonNull::new(raw);
        *slot
    }

    fn destroy_slot(slot: &mut Option<NonNull<SDL_Cursor>>) {
        if let Some(ptr) = slot.take() {
            // SAFETY: `ptr` is uniquely owned by this cache and destroyed before `SDL_Quit`.
            unsafe { SDL_DestroyCursor(ptr.as_ptr()) };
        }
    }
}

impl Drop for CursorCache {
    fn drop(&mut self) {
        Self::destroy_slot(&mut self.default);
        Self::destroy_slot(&mut self.pointer);
        Self::destroy_slot(&mut self.grab);
        Self::destroy_slot(&mut self.ew_resize);
        Self::destroy_slot(&mut self.ns_resize);
        Self::destroy_slot(&mut self.text);
    }
}

/// Converts a `mv_theme::Color` into an `SDL_FColor` in `SDL_COLORSPACE_SRGB`.
#[must_use]
pub const fn to_sdl_fcolor(c: Color) -> SDL_FColor {
    SDL_FColor {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn int_to_f32(v: i32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Window safe-area pixel coordinates are small screen integers"
    )]
    {
        v as f32
    }
}

/// Floors a finite `f32` coordinate into `i32`.
#[must_use]
pub fn f32_to_i32_floor(v: f32) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Value is clamped to a safe screen-coordinate range"
    )]
    {
        v.floor().clamp(-1_000_000.0, 1_000_000.0) as i32
    }
}

/// Ceils a finite `f32` dimension into `i32`.
#[must_use]
pub fn f32_to_i32_ceil(v: f32) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Value is clamped to a safe screen-coordinate range"
    )]
    {
        v.ceil().clamp(-1_000_000.0, 1_000_000.0) as i32
    }
}
