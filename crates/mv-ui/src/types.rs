//! Internal types, control IDs, hit regions, and UI string inventory for `mv-ui`.

use mv_draw::{DrawLayer, Rect};
use mv_math::{BaseFunction, GridLayout, Point, PointerId, PointerKind, TransformParam};
use mv_theme::{AppearanceMode, ThemeId};

use crate::CursorKind;

/// External GitHub repository URL opened by the TopBar GitHub button.
pub const GITHUB_REPO_URL: &str = "https://github.com/niels4/math-viz";

/// Default x-coordinate for point `P`.
pub const DEFAULT_P: f64 = 2.0;

/// Debounce delay in milliseconds before flushing query-param URL hash updates.
pub const HASH_DEBOUNCE_MS: f64 = 200.0;

/// Duration in milliseconds that the `moved` badge lingers after a transform drag ends.
pub const MOVED_LINGER_MS: f64 = 600.0;

/// Off-view direction for point `P` relative to the visible plane range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OffSide {
    Above,
    Below,
    Left,
    Right,
}

impl OffSide {
    /// Human-readable status label matching `PRow.tsx`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Above => "above the view",
            Self::Below => "below the view",
            Self::Left => "left of the view",
            Self::Right => "right of the view",
        }
    }
}

/// Identifies which inline text field is currently being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextFieldId {
    /// `ScrubValue` inline numeric field for a transform parameter.
    Scrub(TransformParam),
    /// `XField` inline numeric field for `P.x`.
    PointP,
}

/// Active inline text editing state.
#[derive(Debug, Clone, PartialEq)]
pub struct TextEditState {
    pub field: TextFieldId,
    pub draft: String,
    pub cursor: usize,
    pub select_all: bool,
    pub invalid: bool,
    pub start_value: f64,
}

impl TextEditState {
    /// Creates a new editing session with the draft fully selected.
    #[must_use]
    pub fn new(field: TextFieldId, draft: String, start_value: f64) -> Self {
        let cursor = draft.chars().count();
        Self {
            field,
            draft,
            cursor,
            select_all: true,
            invalid: false,
            start_value,
        }
    }

    /// Replaces the draft contents and moves the caret to the end.
    pub fn set_draft(&mut self, draft: String) {
        self.cursor = draft.chars().count();
        self.draft = draft;
        self.select_all = false;
        self.invalid = false;
    }

    /// Inserts UTF-8 text at the current character index (replacing selection when active).
    pub fn insert_str(&mut self, text: &str) {
        let filtered: String = text.chars().filter(|c| !c.is_control()).collect();
        if filtered.is_empty() {
            return;
        }
        if self.select_all {
            self.draft = filtered;
            self.cursor = self.draft.chars().count();
            self.select_all = false;
        } else {
            let mut chars: Vec<char> = self.draft.chars().collect();
            let pos = self.cursor.min(chars.len());
            let inserted: Vec<char> = filtered.chars().collect();
            let count = inserted.len();
            let mut next = Vec::with_capacity(chars.len().saturating_add(count));
            next.extend(chars.drain(..pos));
            next.extend(inserted);
            next.extend(chars);
            self.draft = next.into_iter().collect();
            self.cursor = pos.saturating_add(count);
        }
        self.invalid = false;
    }

    /// Deletes the selection or the character before the caret.
    pub fn backspace(&mut self) {
        if self.select_all {
            self.draft.clear();
            self.cursor = 0;
            self.select_all = false;
            self.invalid = false;
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let mut chars: Vec<char> = self.draft.chars().collect();
        let remove_idx = self.cursor.saturating_sub(1);
        if remove_idx < chars.len() {
            let _ = chars.remove(remove_idx);
            self.draft = chars.into_iter().collect();
            self.cursor = remove_idx;
            self.invalid = false;
        }
    }

    /// Deletes the selection or the character after the caret.
    pub fn delete(&mut self) {
        if self.select_all {
            self.draft.clear();
            self.cursor = 0;
            self.select_all = false;
            self.invalid = false;
            return;
        }
        let mut chars: Vec<char> = self.draft.chars().collect();
        if self.cursor < chars.len() {
            let _ = chars.remove(self.cursor);
            self.draft = chars.into_iter().collect();
            self.invalid = false;
        }
    }

    /// Moves the caret left by one character.
    pub fn move_left(&mut self) {
        if self.select_all {
            self.cursor = 0;
            self.select_all = false;
        } else {
            self.cursor = self.cursor.saturating_sub(1);
        }
    }

    /// Moves the caret right by one character.
    pub fn move_right(&mut self) {
        let len = self.draft.chars().count();
        if self.select_all {
            self.cursor = len;
            self.select_all = false;
        } else {
            self.cursor = (self.cursor.saturating_add(1)).min(len);
        }
    }

    /// Moves the caret to the start of the draft.
    pub fn move_home(&mut self) {
        self.cursor = 0;
        self.select_all = false;
    }

    /// Moves the caret to the end of the draft.
    pub fn move_end(&mut self) {
        self.cursor = self.draft.chars().count();
        self.select_all = false;
    }

    /// Selects the entire draft text.
    pub fn select_all(&mut self) {
        self.select_all = true;
        self.cursor = self.draft.chars().count();
    }
}

/// Identifies every interactive control inside `mv-ui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlId {
    // WelcomePage
    WelcomeCta,
    WelcomeHeroPlane,
    WelcomeDevPages,

    // TopBar
    HomeWordmark,
    GitHubButton,
    SettingsButton,

    // SettingsMenu popover
    SettingsPopover,
    AppearanceOption(AppearanceMode),
    ThemeOption(ThemeId),
    SettingsDevPages,

    // About MathViz modal
    ModalBackdrop,
    ModalCard,
    ModalClose,

    // Function selector & equation terms
    FuncOption(BaseFunction),
    EquationTerm(TransformParam),

    // Transform section
    ResetAll,
    TransformRow(TransformParam),
    TransformFlip(TransformParam),
    TransformReset(TransformParam),
    ScrubValue(TransformParam),

    // Mobile on-plane transform tags
    TransformTag(TransformParam),

    // Points section
    PointPField,
    PointSlider,

    // Plane
    PlaneCanvas,
    CameraReset,
}

/// Z-ordered hit-testing layer precedence (higher wins).
pub const HIT_LAYER_PLANE: u8 = 1;
pub const HIT_LAYER_UI: u8 = 2;
pub const HIT_LAYER_CONTROL: u8 = 3;
pub const HIT_LAYER_OVERLAY: u8 = 4;
pub const HIT_LAYER_MODAL: u8 = 5;

/// A recorded interactive bounding rectangle from the latest layout pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitRegion {
    pub rect: Rect,
    pub id: ControlId,
    pub cursor: CursorKind,
    pub layer: u8,
}

impl HitRegion {
    /// Creates a new hit region.
    #[must_use]
    pub const fn new(rect: Rect, id: ControlId, cursor: CursorKind, layer: u8) -> Self {
        Self {
            rect,
            id,
            cursor,
            layer,
        }
    }
}

/// Active pointer gesture targeting a non-camera UI element.
#[derive(Debug, Clone, PartialEq)]
pub enum ActiveDrag {
    /// Scrubbing a desktop `ScrubValue` control horizontally.
    Scrub {
        pointer_id: PointerId,
        param: TransformParam,
        start_x: f32,
        start_y: f32,
        from: f64,
        dragging: bool,
        kind: PointerKind,
    },
    /// Scrubbing a mobile on-plane `TransformTag` vertically (`k`, `a`) or horizontally (`h`, `b`).
    Tag {
        pointer_id: PointerId,
        param: TransformParam,
        vertical: bool,
        start_x: f32,
        start_y: f32,
        from: f64,
        dragging: bool,
    },
    /// Dragging the `PointSlider` thumb along the horizontal track.
    Slider { pointer_id: PointerId },
    /// Dragging the shift diamond handle `(h, k)` on the plane.
    ShiftHandle { pointer_id: PointerId, grab: Point },
    /// Dragging the scale square handle `unit` on the plane.
    ScaleHandle { pointer_id: PointerId, grab: Point },
    /// Dragging point marker `P` on the plane.
    MarkerP { pointer_id: PointerId, grab_x: f64 },
}

/// Active spring jump animation entry for one transform parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamJumpEntry {
    pub from: f64,
    pub to: f64,
}

/// Coordinated spring animation across one or more transform parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpring {
    pub a: Option<ParamJumpEntry>,
    pub b: Option<ParamJumpEntry>,
    pub h: Option<ParamJumpEntry>,
    pub k: Option<ParamJumpEntry>,
    pub elapsed_ms: f64,
}

impl ParamSpring {
    /// Returns the entry for `param`, if animating.
    #[must_use]
    pub const fn get(&self, param: TransformParam) -> Option<ParamJumpEntry> {
        match param {
            TransformParam::A => self.a,
            TransformParam::B => self.b,
            TransformParam::H => self.h,
            TransformParam::K => self.k,
        }
    }

    /// Sets the entry for `param`.
    pub const fn set(&mut self, param: TransformParam, entry: Option<ParamJumpEntry>) {
        match param {
            TransformParam::A => self.a = entry,
            TransformParam::B => self.b = entry,
            TransformParam::H => self.h = entry,
            TransformParam::K => self.k = entry,
        }
    }

    /// Returns `true` if no parameter has an active jump entry.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.a.is_none() && self.b.is_none() && self.h.is_none() && self.k.is_none()
    }
}

/// Active function-switch cross-fade / draw-in transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveTransition {
    pub prev_func: BaseFunction,
    pub elapsed_ms: f64,
}

/// Tracks the `moved` delta badge on `PRow` during and briefly after transform drags.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovedTracker {
    pub prev_p: f64,
    pub prev_y: f64,
    pub start_y: f64,
    pub was_dragging: bool,
    pub moved: bool,
    pub delta: Option<f64>,
    pub linger_ms: f64,
}

impl Default for MovedTracker {
    fn default() -> Self {
        Self {
            prev_p: DEFAULT_P,
            prev_y: 0.0,
            start_y: 0.0,
            was_dragging: false,
            moved: false,
            delta: None,
            linger_ms: 0.0,
        }
    }
}

/// Hover/focus lead source matching `touchAtom` in `state.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TouchLead {
    #[default]
    Hover,
}

/// Hover/focus highlight tracking for transform parameters.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParamTouchState {
    pub hover: Vec<TransformParam>,
    pub focus: Vec<TransformParam>,
    pub lead: TouchLead,
}

impl ParamTouchState {
    /// Updates hovered parameter set.
    pub fn set_hover(&mut self, params: Vec<TransformParam>) {
        if !params.is_empty() {
            self.lead = TouchLead::Hover;
        }
        self.hover = params;
    }

    /// Clears hover state.
    pub fn clear_hover(&mut self) {
        self.hover.clear();
    }

    /// Returns the currently highlighted parameter set (hover/focus only).
    #[must_use]
    pub fn active(&self) -> &[TransformParam] {
        if !self.hover.is_empty() {
            &self.hover
        } else {
            &self.focus
        }
    }
}

/// Layout output cached from the most recent frame for accurate hit testing and IME positioning.
#[derive(Debug, Clone, Default)]
pub struct LayoutCache {
    pub hits: Vec<HitRegion>,
    pub plane_rect: Rect,
    pub grid: Option<GridLayout>,
    pub slider_rect: Option<Rect>,
    pub settings_button_rect: Option<Rect>,
    pub p_field_rect: Option<Rect>,
    pub scrub_rects: [Option<Rect>; 4],
    pub modal_card_rect: Option<Rect>,
    pub last_layer: Option<DrawLayer>,
}

impl LayoutCache {
    /// Clears per-frame transient hit regions while preserving retained allocations.
    pub fn begin_frame(&mut self) {
        self.hits.clear();
        self.plane_rect = Rect::ZERO;
        self.grid = None;
        self.slider_rect = None;
        self.settings_button_rect = None;
        self.p_field_rect = None;
        self.scrub_rects = [None; 4];
        self.modal_card_rect = None;
        self.last_layer = None;
    }

    /// Registers a clickable/hoverable hit region.
    pub fn push_hit(&mut self, rect: Rect, id: ControlId, cursor: CursorKind, layer: u8) {
        if !rect.is_empty() {
            self.hits.push(HitRegion::new(rect, id, cursor, layer));
        }
    }

    /// Stores the logical rect for a `ScrubValue` field.
    pub fn set_scrub_rect(&mut self, param: TransformParam, rect: Rect) {
        if let Some(slot) = self.scrub_rects.get_mut(param_index(param)) {
            *slot = Some(rect);
        }
    }

    /// Retrieves the logical rect for a `TextFieldId`.
    #[must_use]
    pub fn text_field_rect(&self, field: TextFieldId) -> Option<Rect> {
        match field {
            TextFieldId::PointP => self.p_field_rect,
            TextFieldId::Scrub(param) => {
                self.scrub_rects.get(param_index(param)).copied().flatten()
            }
        }
    }

    /// Hit-tests `(x, y)` against recorded regions, returning the highest-layer topmost match.
    ///
    /// Ignores stale modal/popover hit regions when their overlays are closed (e.g. between
    /// a keyboard `Esc` dismissal and the next `render()` pass).
    #[must_use]
    pub fn hit_test_active(
        &self,
        x: f32,
        y: f32,
        about_open: bool,
        settings_open: bool,
    ) -> Option<HitRegion> {
        let mut best: Option<HitRegion> = None;
        for &region in &self.hits {
            if !about_open
                && matches!(
                    region.id,
                    ControlId::ModalBackdrop | ControlId::ModalCard | ControlId::ModalClose
                )
            {
                continue;
            }
            if !settings_open
                && matches!(
                    region.id,
                    ControlId::SettingsPopover
                        | ControlId::AppearanceOption(_)
                        | ControlId::ThemeOption(_)
                        | ControlId::SettingsDevPages
                )
            {
                continue;
            }
            if !region.rect.contains(x, y) {
                continue;
            }
            match best {
                None => best = Some(region),
                Some(prev) if region.layer >= prev.layer => best = Some(region),
                Some(_) => {}
            }
        }
        best
    }
}

/// Stable index for `TransformParam` in fixed 4-element arrays (`[a, b, h, k]`).
#[must_use]
pub const fn param_index(param: TransformParam) -> usize {
    match param {
        TransformParam::A => 0,
        TransformParam::B => 1,
        TransformParam::H => 2,
        TransformParam::K => 3,
    }
}

/// Canonical literal UI strings emitted by `mv-ui`, verified for zero-tofu coverage in tests.
#[cfg(test)]
pub const ALL_UI_STRINGS: &[&str] = &[
    // WelcomePage
    "MathViz",
    "A demonstration of interactive UI elements with plotted functions that you can drag and stretch.",
    "Open the Function Viewer",
    "Pick a function, then change",
    "to apply shifting and scaling transforms",
    "Developer pages",
    // About MathViz modal
    "About MathViz",
    "Interactive mathematics visualization ported to Rust and SDL3.",
    "Built with pure sans-IO layout, swash text shaping, and fringe vector tessellation.",
    "Version 0.1.0",
    "Press Esc or click outside to close.",
    "Close",
    // TopBar
    "Function Viewer",
    "FUNCTIONS · TRANSFORMATIONS",
    "GitHub repository",
    "Reset view to origin",
    // SettingsMenu
    "Appearance",
    "System",
    "Dark",
    "Light",
    "Your system is dark right now.",
    "Your system is light right now.",
    "Always dark.",
    "Always light.",
    "DARK THEME",
    "LIGHT THEME",
    "Arctic Ice",
    "Electric Cyan",
    "Midnight Violet",
    "Educational Warm",
    "Clean Teal",
    "Sage Editorial",
    // Function card
    "Function",
    "x",
    "x²",
    "x³",
    "sin x",
    // Transform card
    "Transform",
    "Reset all",
    "a",
    "k",
    "b",
    "h",
    "y scale",
    "y shift",
    "x scale",
    "x shift",
    "Drag sideways · double-click: back to 1",
    "Drag sideways · double-click: back to 0",
    // Points card
    "Points",
    "P",
    "Q",
    "pinned",
    "moved",
    "above the view",
    "below the view",
    "left of the view",
    "right of the view",
    "point at the plane",
    "follows your pointer",
    "–",
    "Enter",
    "apply ·",
    "Esc",
    "puts back",
    "Type a number such as 1.5 ·",
    "nudge 0.01",
    "nudge 0.1",
];
