//! Frozen interface contract between `mv-ui` (pure sans-IO) and `mv-sdl` (platform shell).

use mv_math::{PointerId, PointerKind, Route};
use mv_theme::{SystemScheme, ThemeId};

/// Safe-area insets in logical CSS pixels (non-zero on iOS/Android notch/home-indicator areas).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SafeAreaInsets {
    /// Top inset in logical pixels.
    pub top: f32,
    /// Right inset in logical pixels.
    pub right: f32,
    /// Bottom inset in logical pixels.
    pub bottom: f32,
    /// Left inset in logical pixels.
    pub left: f32,
}

impl SafeAreaInsets {
    /// Zero insets on all four sides.
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    /// Creates a new set of safe-area insets.
    #[must_use]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

/// Logical viewport dimensions, device pixel ratio, and safe-area insets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// Logical width in CSS pixels.
    pub width: f32,
    /// Logical height in CSS pixels.
    pub height: f32,
    /// Device pixel ratio (`physical_px / logical_px`, always `>= 1.0`).
    pub dpr: f32,
    /// Platform safe-area insets in logical pixels.
    pub safe_area: SafeAreaInsets,
}

impl Default for Viewport {
    fn default() -> Self {
        Self::new(1280.0, 800.0, 1.0)
    }
}

impl Viewport {
    /// Creates a viewport with zero safe-area insets.
    #[must_use]
    pub const fn new(width: f32, height: f32, dpr: f32) -> Self {
        Self {
            width,
            height,
            dpr,
            safe_area: SafeAreaInsets::ZERO,
        }
    }

    /// Attaches platform safe-area insets.
    #[must_use]
    pub const fn with_safe_area(mut self, safe_area: SafeAreaInsets) -> Self {
        self.safe_area = safe_area;
        self
    }

    /// Returns a sanitized finite DPR clamped to `>= 1.0`.
    #[must_use]
    pub fn safe_dpr(self) -> f32 {
        if self.dpr.is_finite() && self.dpr >= 1.0 {
            self.dpr
        } else {
            1.0
        }
    }
}

/// Initial configuration passed by the platform shell when constructing [`crate::AppState`].
#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    /// Initial route (`Route::Welcome` on desktop/web, `Route::FunctionViewer` on mobile/CLI).
    pub initial_route: Route,
    /// Optional explicit theme override; when `None`, follows `system_scheme`.
    pub initial_theme: Option<ThemeId>,
    /// Current OS color scheme reported by `SDL_GetSystemTheme()`.
    pub system_scheme: SystemScheme,
    /// Whether reduced motion is active (`prefers-reduced-motion` or static `--shot`).
    pub reduced_motion: bool,
    /// Forces mobile layout regardless of viewport size (`true` on iOS/Android or `--mobile`).
    pub force_mobile: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            initial_route: Route::Welcome,
            initial_theme: None,
            system_scheme: SystemScheme::Dark,
            reduced_motion: false,
            force_mobile: false,
        }
    }
}

/// Keyboard modifier state accompanying pointer, wheel, and key events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers {
    /// Control key held.
    pub ctrl: bool,
    /// Meta / Command / Super key held.
    pub meta: bool,
    /// Shift key held.
    pub shift: bool,
    /// Alt / Option key held.
    pub alt: bool,
}

impl Modifiers {
    /// Returns `true` when snap-scrubbing is requested (`Ctrl` or `Meta`).
    #[must_use]
    pub const fn snap(self) -> bool {
        self.ctrl || self.meta
    }
}

/// Mouse button identifier for pointer press/release events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MouseButton {
    /// Primary (left) mouse button or touch contact.
    #[default]
    Left,
    /// Middle mouse button.
    Middle,
    /// Secondary (right) mouse button.
    Right,
}

/// Logical key identifier for keyboard navigation and inline editing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// Escape key (dismisses popovers/modals or cancels inline editing).
    Escape,
    /// Enter / Return key (commits inline editing or activates focused button).
    Enter,
    /// Backspace key.
    Backspace,
    /// Forward Delete key.
    Delete,
    /// Tab key.
    Tab,
    /// Left arrow key.
    ArrowLeft,
    /// Right arrow key.
    ArrowRight,
    /// Up arrow key.
    ArrowUp,
    /// Down arrow key.
    ArrowDown,
    /// Home key.
    Home,
    /// End key.
    End,
    /// Letter `A` key (used with `Ctrl`/`Meta` for select-all in text fields).
    KeyA,
    /// Space bar.
    Space,
    /// Any other key not specially handled.
    Other,
}

/// Platform-independent input events translated by `mv-sdl` and consumed by `mv-ui`.
#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    /// Mouse button press or touch finger down in logical viewport coordinates.
    PointerDown {
        /// Unique pointer/finger identifier.
        id: PointerId,
        /// Logical X coordinate.
        x: f32,
        /// Logical Y coordinate.
        y: f32,
        /// Mouse vs touch pointer kind.
        kind: PointerKind,
        /// Mouse button (always `Left` for touch).
        button: MouseButton,
        /// Active keyboard modifiers.
        modifiers: Modifiers,
        /// Monotonic event timestamp in milliseconds.
        time_ms: f64,
    },
    /// Mouse cursor movement or touch finger motion in logical viewport coordinates.
    PointerMove {
        /// Unique pointer/finger identifier.
        id: PointerId,
        /// Logical X coordinate.
        x: f32,
        /// Logical Y coordinate.
        y: f32,
        /// Mouse vs touch pointer kind.
        kind: PointerKind,
        /// Active keyboard modifiers.
        modifiers: Modifiers,
        /// Monotonic event timestamp in milliseconds.
        time_ms: f64,
    },
    /// Mouse button release or touch finger up in logical viewport coordinates.
    PointerUp {
        /// Unique pointer/finger identifier.
        id: PointerId,
        /// Logical X coordinate.
        x: f32,
        /// Logical Y coordinate.
        y: f32,
        /// Mouse vs touch pointer kind.
        kind: PointerKind,
        /// Mouse button (always `Left` for touch).
        button: MouseButton,
        /// Active keyboard modifiers.
        modifiers: Modifiers,
        /// Monotonic event timestamp in milliseconds.
        time_ms: f64,
    },
    /// Touch or pointer interaction cancelled by the OS.
    PointerCancel {
        /// Unique pointer/finger identifier.
        id: PointerId,
        /// Monotonic event timestamp in milliseconds.
        time_ms: f64,
    },
    /// Mouse pointer exited the window bounds (clears hover state).
    PointerLeave,
    /// Mouse wheel or trackpad scroll event at `(x, y)`.
    Wheel {
        /// Pointer logical X coordinate.
        x: f32,
        /// Pointer logical Y coordinate.
        y: f32,
        /// Horizontal scroll delta (CSS-normalized pixels, or lines when `line_mode` is `true`).
        dx: f32,
        /// Vertical scroll delta (positive = scroll down / zoom out, CSS convention).
        dy: f32,
        /// `true` when `dx`/`dy` are in discrete line units rather than pixels.
        line_mode: bool,
        /// Active keyboard modifiers.
        modifiers: Modifiers,
    },
    /// Physical/logical key press.
    KeyDown {
        /// Logical key.
        key: Key,
        /// Active keyboard modifiers.
        modifiers: Modifiers,
        /// `true` if generated by OS key repeat.
        repeat: bool,
    },
    /// Physical/logical key release.
    KeyUp {
        /// Logical key.
        key: Key,
        /// Active keyboard modifiers.
        modifiers: Modifiers,
    },
    /// UTF-8 text committed while text input is active (`SDL_EVENT_TEXT_INPUT`).
    TextInput {
        /// UTF-8 text fragment to insert at the active text caret.
        text: String,
    },
    /// OS dark/light theme preference changed (`SDL_EVENT_SYSTEM_THEME_CHANGED` / `prefers-color-scheme`).
    SystemSchemeChanged(SystemScheme),
    /// Reduced-motion accessibility preference changed.
    ReducedMotionChanged(bool),
    /// External browser URL hash navigation (`window.location.hash` / `hashchange`).
    HashChanged(String),
}

/// System cursor shape requested by `mv-ui` for the current pointer position and drag state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CursorKind {
    /// Standard arrow cursor.
    #[default]
    Default,
    /// Pointing hand cursor for buttons and links.
    Pointer,
    /// Open hand cursor over draggable plane or handles.
    Grab,
    /// Closed hand cursor while dragging plane or handles.
    Grabbing,
    /// Horizontal resize / scrub cursor (`ScrubValue`, horizontal `TransformTag`).
    EwResize,
    /// Vertical resize / scrub cursor (vertical `TransformTag`).
    NsResize,
    /// Text I-beam cursor over editable fields (`XField`, focused `ScrubValue`).
    Text,
}
