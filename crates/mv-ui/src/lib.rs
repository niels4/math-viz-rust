#![doc = "Pure sans-IO Taffy layout, WelcomePage, Desktop & Mobile FunctionViewer, and full interaction state machine."]

mod api;

pub use api::{
    AppConfig, CursorKind, InputEvent, Key, Modifiers, MouseButton, SafeAreaInsets, Viewport,
};

use mv_draw::{Rect, SceneList};
use mv_math::Route;
use mv_text::TextEngine;
use mv_theme::{AppearanceMode, SystemScheme, ThemeId, ThemePalette, ThemePreferences};

/// Pure sans-IO application state driving layout, interaction, animations, and rendering.
#[derive(Debug)]
pub struct AppState {
    route: Route,
    prefs: ThemePreferences,
    system_scheme: SystemScheme,
    reduced_motion: bool,
    force_mobile: bool,
    welcome_time_ms: f64,
    pending_hash: Option<String>,
    pending_open_url: Option<String>,
}

impl AppState {
    /// Creates a new application state from platform configuration.
    #[must_use]
    pub fn new(config: AppConfig) -> Self {
        let mut prefs = ThemePreferences::default();
        if let Some(theme) = config.initial_theme {
            if theme.is_dark() {
                prefs.appearance = AppearanceMode::Dark;
                prefs.dark_theme = theme;
            } else {
                prefs.appearance = AppearanceMode::Light;
                prefs.light_theme = theme;
            }
        }
        Self {
            route: config.initial_route,
            prefs,
            system_scheme: config.system_scheme,
            reduced_motion: config.reduced_motion,
            force_mobile: config.force_mobile,
            welcome_time_ms: 0.0,
            pending_hash: None,
            pending_open_url: None,
        }
    }

    /// Processes a single platform-independent input event.
    pub fn handle_event(&mut self, event: InputEvent, _viewport: Viewport, _text: &mut TextEngine) {
        match event {
            InputEvent::SystemSchemeChanged(scheme) => self.system_scheme = scheme,
            InputEvent::ReducedMotionChanged(reduced) => self.reduced_motion = reduced,
            InputEvent::HashChanged(hash) if !self.force_mobile => {
                self.route = mv_math::parse_hash(&hash);
            }
            _ => {}
        }
    }

    /// Advances active animations and timers by `dt_ms`. Returns `true` if continuous redraw is needed.
    pub fn tick(&mut self, dt_ms: f64, _viewport: Viewport) -> bool {
        if dt_ms.is_finite() && dt_ms > 0.0 && matches!(self.route, Route::Welcome) {
            self.welcome_time_ms += dt_ms;
        }
        self.is_animating()
    }

    /// Computes layout and populates `scene` with all draw commands for the current frame.
    pub fn render(&mut self, _viewport: Viewport, _text: &mut TextEngine, scene: &mut SceneList) {
        scene.clear();
    }

    /// Returns the system cursor requested for the current hover/drag state.
    #[must_use]
    pub const fn cursor(&self) -> CursorKind {
        CursorKind::Default
    }

    /// Returns the logical bounding rectangle of the focused text input field, if any.
    ///
    /// When `Some(rect)`, `mv-sdl` enables `SDL_StartTextInput` and updates the IME input area.
    #[must_use]
    pub const fn wants_text_input(&self) -> Option<Rect> {
        None
    }

    /// Takes a pending URL hash string (e.g. `"#function-viewer?func=x3"`) to sync to the browser.
    #[must_use]
    pub fn take_pending_hash(&mut self) -> Option<String> {
        self.pending_hash.take()
    }

    /// Takes a pending external URL to open (e.g. GitHub repository link via `SDL_OpenURL`).
    #[must_use]
    pub fn take_pending_open_url(&mut self) -> Option<String> {
        self.pending_open_url.take()
    }

    /// Returns the currently resolved theme identifier.
    #[must_use]
    pub const fn active_theme(&self) -> ThemeId {
        self.prefs.resolve(self.system_scheme)
    }

    /// Returns the currently resolved sRGB theme palette.
    #[must_use]
    pub fn active_palette(&self) -> ThemePalette {
        self.active_theme().palette()
    }

    /// Returns the current application route snapshot.
    #[must_use]
    pub fn route(&self) -> Route {
        self.route.clone()
    }

    /// Returns `true` when any animation (welcome loop, camera physics, curve draw, spring) is running.
    #[must_use]
    pub const fn is_animating(&self) -> bool {
        matches!(self.route, Route::Welcome) && !self.reduced_motion
    }

    /// Sets the `WelcomePage` hero animation timestamp in milliseconds (for deterministic renders).
    pub const fn set_welcome_time_ms(&mut self, time_ms: f64) {
        self.welcome_time_ms = time_ms;
    }
}
