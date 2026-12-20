#![doc = "Pure sans-IO Taffy layout, WelcomePage, Desktop & Mobile FunctionViewer, and full interaction state machine."]

mod api;
mod equation;
mod input;
mod input_keys;
mod mobile;
mod overlays;
mod points;
mod state_helpers;
mod transform;
mod types;
mod viewer;
mod welcome;
mod widgets;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regression;

pub use api::{
    AppConfig, CursorKind, InputEvent, Key, Modifiers, MouseButton, SafeAreaInsets, Viewport,
};

use mv_draw::{Rect, SceneList};
use mv_math::{BaseFunction, CameraPhysics, DoubleTapTracker, Route, ScrubMode, TransformParams};
use mv_text::TextEngine;
use mv_theme::{AppearanceMode, SystemScheme, ThemeId, ThemePalette, ThemePreferences};

use crate::types::{
    ActiveDrag, ControlId, CurveTransition, DEFAULT_P, LayoutCache, MovedTracker, ParamSpring,
    ParamTouchState, TextEditState,
};

/// Pure sans-IO application state driving layout, interaction, animations, and rendering.
#[derive(Debug)]
pub struct AppState {
    pub(crate) is_welcome: bool,
    pub(crate) func: BaseFunction,
    pub(crate) transform: TransformParams,
    pub(crate) p_x: f64,
    pub(crate) q_x: Option<f64>,
    pub(crate) p_dragging: bool,
    pub(crate) camera: CameraPhysics,
    pub(crate) prefs: ThemePreferences,
    pub(crate) system_scheme: SystemScheme,
    pub(crate) reduced_motion: bool,
    pub(crate) force_mobile: bool,
    pub(crate) welcome_time_ms: f64,
    pub(crate) pending_hash: Option<String>,
    pub(crate) pending_open_url: Option<String>,
    pub(crate) hash_debounce_ms: Option<f64>,

    // Overlays & modals
    pub(crate) settings_open: bool,
    pub(crate) about_open: bool,

    // Interactive states
    pub(crate) hovered: Option<ControlId>,
    pub(crate) focused: Option<ControlId>,
    pub(crate) active_drag: Option<ActiveDrag>,
    pub(crate) text_edit: Option<TextEditState>,
    pub(crate) text_input_rect: Option<Rect>,
    pub(crate) scrub_modes: [Option<ScrubMode>; 4],
    pub(crate) param_touch: ParamTouchState,
    pub(crate) tap_trackers: [DoubleTapTracker; 4],
    pub(crate) cursor: CursorKind,

    // Animations
    pub(crate) curve_transition: Option<CurveTransition>,
    pub(crate) param_spring: Option<ParamSpring>,
    pub(crate) moved_tracker: MovedTracker,
    pub(crate) animating_flag: bool,

    // Cached layout for hit testing
    pub(crate) layout: LayoutCache,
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
        let (is_welcome, func, transform, p_x, camera) = match config.initial_route {
            Route::Welcome => (
                true,
                BaseFunction::default(),
                TransformParams::IDENTITY,
                DEFAULT_P,
                CameraPhysics::default(),
            ),
            Route::FunctionViewer(q) => (
                false,
                q.func,
                q.transform,
                q.p,
                CameraPhysics::new(q.center, q.scale),
            ),
        };
        let initial_y = transform.eval(func, p_x);
        let animating_flag = is_welcome && !config.reduced_motion;

        Self {
            is_welcome,
            func,
            transform,
            p_x,
            q_x: None,
            p_dragging: false,
            camera,
            prefs,
            system_scheme: config.system_scheme,
            reduced_motion: config.reduced_motion,
            force_mobile: config.force_mobile,
            welcome_time_ms: 0.0,
            pending_hash: None,
            pending_open_url: None,
            hash_debounce_ms: None,
            settings_open: false,
            about_open: false,
            hovered: None,
            focused: None,
            active_drag: None,
            text_edit: None,
            text_input_rect: None,
            scrub_modes: [None; 4],
            param_touch: ParamTouchState::default(),
            tap_trackers: [DoubleTapTracker::new(); 4],
            cursor: CursorKind::Default,
            curve_transition: None,
            param_spring: None,
            moved_tracker: MovedTracker {
                prev_p: p_x,
                prev_y: initial_y,
                start_y: initial_y,
                ..MovedTracker::default()
            },
            animating_flag,
            layout: LayoutCache::default(),
        }
    }

    /// Processes a single platform-independent input event.
    pub fn handle_event(&mut self, event: InputEvent, viewport: Viewport, text: &mut TextEngine) {
        input::dispatch_event(self, event, viewport, text);
        self.animating_flag = self.compute_is_animating();
    }

    /// Advances active animations and timers by `dt_ms`. Returns `true` if continuous redraw is needed.
    pub fn tick(&mut self, dt_ms: f64, _viewport: Viewport) -> bool {
        self.step_animations(dt_ms);
        self.animating_flag = self.compute_is_animating();
        self.animating_flag
    }

    /// Computes layout and populates `scene` with all draw commands for the current frame.
    pub fn render(&mut self, viewport: Viewport, text: &mut TextEngine, scene: &mut SceneList) {
        scene.clear();
        self.layout.begin_frame();
        let palette = self.active_palette();

        if self.is_welcome {
            welcome::render_welcome(self, viewport, &palette, text, scene);
        } else if self.is_mobile(viewport) {
            mobile::render_viewer_mobile(self, viewport, &palette, text, scene);
        } else {
            viewer::render_viewer_desktop(self, viewport, &palette, text, scene);
        }

        overlays::render_settings_menu(self, viewport, &palette, scene);
        overlays::render_about_modal(self, viewport, &palette, text, scene);

        self.sync_text_input_rect();
        self.animating_flag = self.compute_is_animating();
    }

    /// Returns the system cursor requested for the current hover/drag state.
    #[must_use]
    pub const fn cursor(&self) -> CursorKind {
        self.cursor
    }

    /// Returns the logical bounding rectangle of the focused text input field, if any.
    ///
    /// When `Some(rect)`, `mv-sdl` enables `SDL_StartTextInput` and updates the IME input area.
    #[must_use]
    pub const fn wants_text_input(&self) -> Option<Rect> {
        self.text_input_rect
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
        if self.is_welcome {
            Route::Welcome
        } else {
            Route::FunctionViewer(self.current_query())
        }
    }

    /// Returns `true` when any animation (welcome loop, camera physics, curve draw, spring) is running.
    #[must_use]
    pub const fn is_animating(&self) -> bool {
        self.animating_flag
    }

    /// Sets the `WelcomePage` hero animation timestamp in milliseconds (for deterministic renders).
    pub const fn set_welcome_time_ms(&mut self, time_ms: f64) {
        self.welcome_time_ms = time_ms;
    }
}
