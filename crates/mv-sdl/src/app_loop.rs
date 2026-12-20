//! Interactive 4-callback SDL3 lifecycle (`SDL_EnterAppMainCallbacks`).

use std::ffi::{c_char, c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use mv_draw::SceneList;
use mv_text::TextEngine;
use mv_ui::{AppState, Viewport};
use sdl3_sys::events::{SDL_EVENT_QUIT, SDL_Event, SDL_EventType};
use sdl3_sys::init::{SDL_APP_CONTINUE, SDL_APP_FAILURE, SDL_APP_SUCCESS, SDL_AppResult};
use sdl3_sys::main::SDL_EnterAppMainCallbacks;

use crate::cli::CliArgs;
use crate::events::translate_event;
use crate::raii::{
    CursorCache, SdlRenderer, SdlWindow, open_url, set_hint, system_theme, ticks_ns,
};
use crate::render::SceneRenderer;
use crate::web::{drain_web_events, init_web_bridge, open_browser_url, set_browser_hash};

static STARTUP_ARGS: Mutex<Option<CliArgs>> = Mutex::new(None);

/// Runtime state stored behind SDL's opaque `appstate` pointer.
///
/// Field drop order enforces strict SDL3 resource destruction:
/// `scene_renderer` (textures) -> `cursors` -> `renderer` -> `window`.
struct AppLoopState {
    app: AppState,
    text: TextEngine,
    scene: SceneList,
    text_input_active: bool,
    last_frame_ns: u64,
    scene_renderer: SceneRenderer,
    cursors: CursorCache,
    renderer: SdlRenderer,
    window: SdlWindow,
}

impl Drop for AppLoopState {
    fn drop(&mut self) {
        self.scene_renderer.clear_gpu();
    }
}

/// Launches the interactive app using SDL3's 4-callback lifecycle.
pub fn run_interactive(args: CliArgs) -> Result<(), String> {
    if let Ok(mut slot) = STARTUP_ARGS.lock() {
        *slot = Some(args);
    }
    // SAFETY: Callback pointers are valid `extern "C"` functions that never unwind across FFI.
    let rc = unsafe {
        SDL_EnterAppMainCallbacks(
            0,
            std::ptr::null_mut(),
            Some(app_init),
            Some(app_iterate),
            Some(app_event),
            Some(app_quit),
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(format!("SDL_EnterAppMainCallbacks exited with status {rc}"))
    }
}

unsafe extern "C" fn app_init(
    appstate: *mut *mut c_void,
    _argc: c_int,
    _argv: *mut *mut c_char,
) -> SDL_AppResult {
    let result = catch_unwind(AssertUnwindSafe(|| init_inner(appstate)));
    match result {
        Ok(res) => res,
        Err(_) => std::process::abort(),
    }
}

fn init_inner(appstate: *mut *mut c_void) -> SDL_AppResult {
    let args = STARTUP_ARGS
        .lock()
        .ok()
        .and_then(|mut s| s.take())
        .unwrap_or_default();

    // Prevent SDL from synthesizing duplicate mouse events from touch fingers.
    if !set_hint(c"SDL_TOUCH_MOUSE_EVENTS", c"0") {
        eprintln!("math-viz-rust: failed to set SDL_TOUCH_MOUSE_EVENTS=0");
    }

    let w = i32::try_from(args.width.clamp(1, 8192)).unwrap_or(1280);
    let h = i32::try_from(args.height.clamp(1, 8192)).unwrap_or(800);
    let (window, renderer) = match SdlWindow::create_with_renderer(c"MathViz", w, h) {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!("math-viz-rust: {err}");
            return SDL_APP_FAILURE;
        }
    };

    init_web_bridge();

    let config = args.to_app_config(system_theme(), false);
    let state = Box::new(AppLoopState {
        app: AppState::new(config),
        text: TextEngine::new(),
        scene: SceneList::new(),
        text_input_active: false,
        last_frame_ns: ticks_ns(),
        scene_renderer: SceneRenderer::new(),
        cursors: CursorCache::new(),
        renderer,
        window,
    });

    if appstate.is_null() {
        drop(state);
        return SDL_APP_FAILURE;
    }
    let raw = Box::into_raw(state).cast::<c_void>();
    // SAFETY: `appstate` is verified non-null and points to SDL's writable slot on the main thread.
    unsafe { *appstate = raw };
    SDL_APP_CONTINUE
}

unsafe extern "C" fn app_iterate(appstate: *mut c_void) -> SDL_AppResult {
    let result = catch_unwind(AssertUnwindSafe(|| iterate_inner(appstate)));
    match result {
        Ok(res) => res,
        Err(_) => std::process::abort(),
    }
}

fn iterate_inner(appstate: *mut c_void) -> SDL_AppResult {
    if appstate.is_null() {
        return SDL_APP_FAILURE;
    }
    // SAFETY: `appstate` was allocated via `Box::into_raw` in `app_init` and is accessed exclusively on the main thread.
    let state = unsafe { &mut *appstate.cast::<AppLoopState>() };
    let viewport = current_viewport(&state.window);

    for ev in drain_web_events() {
        state.app.handle_event(ev, viewport, &mut state.text);
    }

    let now_ns = ticks_ns();
    let dt_ns = now_ns.saturating_sub(state.last_frame_ns);
    state.last_frame_ns = now_ns;
    let dt_ms = ns_to_ms(dt_ns).clamp(0.0, 100.0);
    let _animating = state.app.tick(dt_ms, viewport);

    sync_platform_effects(state);

    state.scene.clear();
    state
        .app
        .render(viewport, &mut state.text, &mut state.scene);
    let bg = state.app.active_palette().background;
    if let Err(err) = state.scene_renderer.render_scene(
        &state.renderer,
        &mut state.text,
        &state.scene,
        viewport,
        bg,
    ) {
        eprintln!("math-viz-rust render error: {err}");
        return SDL_APP_FAILURE;
    }
    state.renderer.present();
    SDL_APP_CONTINUE
}

unsafe extern "C" fn app_event(appstate: *mut c_void, event: *mut SDL_Event) -> SDL_AppResult {
    let result = catch_unwind(AssertUnwindSafe(|| event_inner(appstate, event)));
    match result {
        Ok(res) => res,
        Err(_) => std::process::abort(),
    }
}

fn event_inner(appstate: *mut c_void, event: *mut SDL_Event) -> SDL_AppResult {
    if event.is_null() || appstate.is_null() {
        return SDL_APP_CONTINUE;
    }
    // SAFETY: `event` is verified non-null and valid for the duration of `app_event`.
    let ev = unsafe { &*event };
    // SAFETY: `event.r#type` is the common leading discriminant field across all `SDL_Event` variants.
    let ev_type = SDL_EventType(unsafe { ev.r#type });
    if ev_type == SDL_EVENT_QUIT {
        return SDL_APP_SUCCESS;
    }

    // SAFETY: `appstate` was allocated via `Box::into_raw` in `app_init` and is accessed exclusively on the main thread.
    let state = unsafe { &mut *appstate.cast::<AppLoopState>() };
    let viewport = current_viewport(&state.window);
    let win_to_logical = state.window.window_to_logical_scale(viewport.dpr);
    if let Some(input) = translate_event(ev, viewport, win_to_logical) {
        state.app.handle_event(input, viewport, &mut state.text);
        sync_platform_effects(state);
    }
    SDL_APP_CONTINUE
}

unsafe extern "C" fn app_quit(appstate: *mut c_void, _result: SDL_AppResult) {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if appstate.is_null() {
            return;
        }
        // SAFETY: `appstate` was created by `Box::into_raw` in `app_init` and is reclaimed exactly once here.
        let boxed = unsafe { Box::from_raw(appstate.cast::<AppLoopState>()) };
        drop(boxed);
    }));
    if result.is_err() {
        std::process::abort();
    }
}

fn sync_platform_effects(state: &mut AppLoopState) {
    state.cursors.apply(state.app.cursor());

    match state.app.wants_text_input() {
        Some(rect) => {
            if !state.text_input_active {
                state.window.start_text_input();
                state.text_input_active = true;
            }
            let dpr = state.window.display_scale();
            let win_to_logical = state.window.window_to_logical_scale(dpr);
            state.window.set_text_input_area(rect, win_to_logical);
        }
        None => {
            if state.text_input_active {
                state.window.stop_text_input();
                state.text_input_active = false;
            }
        }
    }

    if let Some(hash) = state.app.take_pending_hash() {
        set_browser_hash(&hash);
    }

    if let Some(url) = state.app.take_pending_open_url()
        && !open_browser_url(&url)
        && let Err(err) = open_url(&url)
    {
        eprintln!("math-viz-rust: failed to open URL {url}: {err}");
    }
}

fn current_viewport(window: &SdlWindow) -> Viewport {
    let (pw, ph) = window.size_in_pixels();
    let dpr = window.display_scale();
    let lw = (int_to_f32(pw) / dpr).max(1.0);
    let lh = (int_to_f32(ph) / dpr).max(1.0);
    let safe_area = window.safe_area_logical(dpr);
    Viewport::new(lw, lh, dpr).with_safe_area(safe_area)
}

fn int_to_f32(v: i32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Window pixel dimensions are small screen integers"
    )]
    {
        v as f32
    }
}

fn ns_to_ms(ns: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Frame delta in nanoseconds fits cleanly in f64"
    )]
    {
        (ns as f64) * 1e-6
    }
}
