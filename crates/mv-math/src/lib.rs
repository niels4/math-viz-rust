#![doc = "Pure sans-IO math, Cartesian plane grid, camera physics, animations, scrubbing, and URL routing."]

pub mod animation;
pub mod camera;
pub mod format;
pub mod functions;
pub mod grid;
pub mod router;
pub mod scrub;
pub mod welcome_loop;

pub use animation::{
    CurvePhase, DRAW_MS, FADE_MS, SPRING_DURATION_MS, curve_transition, ease_draw, spring_at,
    visible_segment_length,
};
pub use camera::{CameraPhysics, CameraState, PointerId, ResetAnimation};
pub use format::{
    APPROX, EXACT_EPS, MINUS, NumberParts, QUANTUM, ReadoutSlots, SCI_THRESHOLD, format_change,
    format_fixed, format_number, number_parts, parse_nonzero_number, parse_number, quantize,
    readout_slots,
};
pub use functions::{
    BaseFunction, LineLook, Point, TransformLine, TransformParam, TransformParams, transform_lines,
};
pub use grid::{
    DEFAULT_CENTER, DEFAULT_SCALE, DIAMOND_RADIUS, GridAxis, GridLabel, GridLayout, GridLine,
    GridSteps, HitItem, HitShape, LABEL_MARGIN, MARKER_HIT_BOX, MAX_SCALE, MIN_SCALE,
    PLANE_FONT_SIZE, PointerKind, SQUARE_SIDE, UNSCALED_UNIT_SIZE, VisibleRange, clamp,
    clamp_scale, compute_visible_range, from_px, hit_test, layout_grid, layout_labels, step125,
    to_px,
};
pub use router::{
    DEFAULT_P, FunctionViewerQuery, Route, create_full_hash, format_hash, format_query, parse_hash,
    split_route_and_search, trim_slashes, unescape_param,
};
pub use scrub::{
    DOUBLE_CLICK_DIST_PX, DOUBLE_CLICK_MS, DRAG_THRESHOLD_PX, DoubleTapTracker, LINE_PX,
    SCALE_PER_PX, SHIFT_PER_PX, ScrubMode, WHEEL_PX, nudged, scrub_mode, scrubbed, wheel_dx,
};
pub use welcome_loop::{LOOP_MS, LoopState, WELCOME_STILL, loop_at};
