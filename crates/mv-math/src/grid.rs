//! Cartesian plane grid layout, axis/tick label placement, coordinate transforms, and hit testing.

use crate::format::clean_precision12;
use crate::functions::Point;

/// Screen pixels per math unit when `scale == 1.0`.
pub const UNSCALED_UNIT_SIZE: f64 = 25.0;

/// Default camera center `[cx, cy]`.
pub const DEFAULT_CENTER: [f64; 2] = [0.0, 0.0];

/// Default camera scale (`50 px/unit`).
pub const DEFAULT_SCALE: f64 = 0.5;

/// Minimum allowed camera scale.
pub const MIN_SCALE: f64 = 0.01;

/// Maximum allowed camera scale.
pub const MAX_SCALE: f64 = 100.0;

/// Extra margin (px) around the viewport for grid/origin layout.
pub const LABEL_MARGIN: f64 = 64.0;

/// Font size (px) used for axis tick labels.
pub const PLANE_FONT_SIZE: f64 = 14.0;

/// Shift-handle diamond radius (px).
pub const DIAMOND_RADIUS: f64 = 10.0;

/// Scale-handle square outer side length (px).
pub const SQUARE_SIDE: f64 = 16.0;

/// Marker hit-box side length (px) (also used for all touch targets).
pub const MARKER_HIT_BOX: f64 = 48.0;

const MIN_GRID_PX: f64 = 20.0;
const MIN_LABEL_GAP: f64 = 12.0;
const LABEL_GAP_X: f64 = 6.0;
const LABEL_GAP_Y: f64 = 6.0;
const LABEL_EDGE_PAD: f64 = 8.0;
const EPS: f64 = 1e-9;
const ON_STEP_TOLERANCE: f64 = 1e-6;

/// Clamps `v` into `[lo, hi]`.
#[must_use]
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

/// Clamps a camera scale into `[MIN_SCALE, MAX_SCALE]`.
#[must_use]
pub fn clamp_scale(scale: f64) -> f64 {
    clamp(scale, MIN_SCALE, MAX_SCALE)
}

/// Minor and major grid step sizes in math units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSteps {
    pub minor: f64,
    pub major: f64,
}

/// A single grid line in both math units and screen pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLine {
    pub unit: f64,
    pub px: f64,
}

/// Complete layout for a Cartesian grid viewport.
#[derive(Debug, Clone, PartialEq)]
pub struct GridLayout {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub steps: GridSteps,
    pub px_per_unit: f64,
    pub minor_x: Vec<GridLine>,
    pub major_x: Vec<GridLine>,
    pub minor_y: Vec<GridLine>,
    pub major_y: Vec<GridLine>,
    pub x_origin: Option<f64>,
    pub y_origin: Option<f64>,
    pub origin: [f64; 2],
}

/// Which axis a tick label belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GridAxis {
    X,
    Y,
}

/// Positioned axis tick label (right-aligned, top-baseline).
#[derive(Debug, Clone, PartialEq)]
pub struct GridLabel {
    pub axis: GridAxis,
    pub text: String,
    pub right: f64,
    pub top: f64,
}

/// Visible math coordinate bounds of the viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisibleRange {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

/// Computes the visible math coordinate bounds for the given viewport and camera.
#[must_use]
pub fn compute_visible_range(
    width: f64,
    height: f64,
    center: [f64; 2],
    scale: f64,
) -> Option<VisibleRange> {
    if width <= 0.0 || height <= 0.0 || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let px_per_unit = UNSCALED_UNIT_SIZE / scale;
    let center_x = (width / 2.0).floor();
    let center_y = (height / 2.0).floor();
    Some(VisibleRange {
        min_x: center[0] - center_x / px_per_unit,
        max_x: center[0] + (width - center_x) / px_per_unit,
        min_y: center[1] - (height - center_y) / px_per_unit,
        max_y: center[1] + center_y / px_per_unit,
    })
}

/// Smallest step of the form `{1, 2, 5, 10} * 10^n` that is `>= min`.
#[must_use]
pub fn step125(min: f64) -> f64 {
    if !min.is_finite() || min <= 0.0 {
        return 1.0;
    }
    let power = 10.0_f64.powf(min.log10().floor());
    for factor in [1.0_f64, 2.0, 5.0, 10.0] {
        let candidate = factor * power;
        if candidate >= min * (1.0 - EPS) {
            return clean_precision12(candidate);
        }
    }
    clean_precision12(10.0 * power)
}

fn on_step(unit: f64, step: f64) -> bool {
    (unit / step - (unit / step).round()).abs() < ON_STEP_TOLERANCE
}

/// Formats a grid tick unit similarly to JavaScript `String(unit)`.
fn format_grid_unit(unit: f64) -> String {
    let cleaned = clean_precision12(unit);
    if cleaned == 0.0 {
        "0".to_owned()
    } else {
        format!("{cleaned}")
    }
}

/// Lays out minor/major grid lines and axis origin positions for a viewport.
#[must_use]
pub fn layout_grid(
    width: f64,
    height: f64,
    center: [f64; 2],
    scale: f64,
    margin: f64,
) -> GridLayout {
    let safe_scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        DEFAULT_SCALE
    };
    let px_per_unit = UNSCALED_UNIT_SIZE / safe_scale;
    let minor = step125(MIN_GRID_PX / px_per_unit);
    let major = step125(minor * 1.5);
    let [cx, cy] = center;
    let center_x = (width / 2.0).floor();
    let center_y = (height / 2.0).floor();
    let screen_x = |u: f64| center_x + (u - cx) * px_per_unit;
    let screen_y = |u: f64| center_y - (u - cy) * px_per_unit;
    let origin = [screen_x(0.0), screen_y(0.0)];
    let x_origin = (origin[0] >= -margin && origin[0] <= width + margin).then_some(origin[0]);
    let y_origin = (origin[1] >= -margin && origin[1] <= height + margin).then_some(origin[1]);

    let mut minor_x = Vec::new();
    let mut major_x = Vec::new();
    let min_x = cx + (-margin - center_x) / px_per_unit;
    let max_x = cx + (width + margin - center_x) / px_per_unit;
    let i_min_x = float_to_i64_saturating((min_x / minor - EPS).ceil());
    let i_max_x = float_to_i64_saturating((max_x / minor + EPS).floor());
    for i in i_min_x..=i_max_x {
        if i == 0 {
            continue;
        }
        let unit = clean_precision12(i as f64 * minor);
        let line = GridLine {
            unit,
            px: screen_x(unit),
        };
        if on_step(unit, major) {
            major_x.push(line);
        } else {
            minor_x.push(line);
        }
    }

    let mut minor_y = Vec::new();
    let mut major_y = Vec::new();
    let min_y = cy - (height + margin - center_y) / px_per_unit;
    let max_y = cy - (-margin - center_y) / px_per_unit;
    let i_min_y = float_to_i64_saturating((min_y / minor - EPS).ceil());
    let i_max_y = float_to_i64_saturating((max_y / minor + EPS).floor());
    for i in i_min_y..=i_max_y {
        if i == 0 {
            continue;
        }
        let unit = clean_precision12(i as f64 * minor);
        let line = GridLine {
            unit,
            px: screen_y(unit),
        };
        if on_step(unit, major) {
            major_y.push(line);
        } else {
            minor_y.push(line);
        }
    }

    GridLayout {
        width,
        height,
        scale: safe_scale,
        steps: GridSteps { minor, major },
        px_per_unit,
        minor_x,
        major_x,
        minor_y,
        major_y,
        x_origin,
        y_origin,
        origin,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Grid index bounds are clamped well within i64 range before conversion"
)]
fn float_to_i64_saturating(v: f64) -> i64 {
    if !v.is_finite() {
        return 0;
    }
    v.clamp(-1.0e9, 1.0e9) as i64
}

/// Computes positioned axis tick labels using a caller-supplied text-width closure.
pub fn layout_labels<F>(grid: &GridLayout, font_size: f64, mut measure_width: F) -> Vec<GridLabel>
where
    F: FnMut(&str) -> f64,
{
    let mut labels = Vec::new();
    let [origin_x, origin_y] = grid.origin;
    let below = origin_y + LABEL_GAP_Y;
    let above = origin_y - LABEL_GAP_Y - font_size;
    let max_top = (grid.height - LABEL_EDGE_PAD - font_size).max(LABEL_EDGE_PAD);
    let x_top = clamp(
        if below + font_size <= grid.height - LABEL_EDGE_PAD {
            below
        } else {
            above
        },
        LABEL_EDGE_PAD,
        max_top,
    );

    let spacing = grid.steps.major * grid.px_per_unit;
    let mut widest_x = 0.0_f64;
    for line in &grid.major_x {
        if line.px >= 0.0 && line.px <= grid.width {
            let text = format_grid_unit(line.unit);
            widest_x = widest_x.max(measure_width(&text));
        }
    }
    let thin_x = widest_x + MIN_LABEL_GAP > spacing;

    for line in &grid.major_x {
        if thin_x && !on_step(line.unit, grid.steps.major * 2.0) {
            continue;
        }
        labels.push(GridLabel {
            axis: GridAxis::X,
            text: format_grid_unit(line.unit),
            right: line.px - LABEL_GAP_X,
            top: x_top,
        });
    }

    if let Some(x_origin) = grid.x_origin {
        labels.push(GridLabel {
            axis: GridAxis::X,
            text: "0".to_owned(),
            right: x_origin - LABEL_GAP_X,
            top: x_top,
        });
    }

    let mut widest_y = 0.0_f64;
    let y_entries: Vec<(GridLine, String, f64)> = grid
        .major_y
        .iter()
        .map(|line| {
            let text = format_grid_unit(line.unit);
            let width = measure_width(&text);
            widest_y = widest_y.max(width);
            (*line, text, width)
        })
        .collect();
    let room_left = origin_x - LABEL_GAP_X - widest_y >= LABEL_EDGE_PAD;

    for (line, text, width) in y_entries {
        let top = line.px + LABEL_GAP_Y;
        if (top - x_top).abs() < font_size {
            continue;
        }
        let right = if room_left {
            (origin_x - LABEL_GAP_X).min(grid.width - LABEL_EDGE_PAD)
        } else {
            let max_left = (grid.width - LABEL_EDGE_PAD - width).max(LABEL_EDGE_PAD);
            clamp(origin_x + LABEL_GAP_X, LABEL_EDGE_PAD, max_left) + width
        };
        labels.push(GridLabel {
            axis: GridAxis::Y,
            text,
            right,
            top,
        });
    }

    labels
}

/// Converts a math-space point into screen pixels.
#[must_use]
pub fn to_px(grid: &GridLayout, point: Point) -> [f64; 2] {
    [
        grid.origin[0] + point.x * grid.px_per_unit,
        grid.origin[1] - point.y * grid.px_per_unit,
    ]
}

/// Converts a screen-pixel coordinate into math space.
#[must_use]
pub fn from_px(grid: &GridLayout, px: [f64; 2]) -> Point {
    Point::new(
        (px[0] - grid.origin[0]) / grid.px_per_unit,
        (grid.origin[1] - px[1]) / grid.px_per_unit,
    )
}

/// Shape of an interactive handle or marker for hit testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitShape {
    /// Shift handle diamond (`|dx| + |dy| <= 10` for mouse).
    Diamond,
    /// Scale handle square (`max(|dx|, |dy|) <= 8` for mouse).
    Square,
    /// Curve point marker (`max(|dx|, |dy|) <= 24` for mouse and touch).
    Marker,
}

/// Pointer modality affecting hit-test radii.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PointerKind {
    #[default]
    Mouse,
    Touch,
}

/// An interactive item tested against pointer coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitItem {
    pub point: Point,
    pub shape: HitShape,
    pub interactive: bool,
}

/// Tests `items` in reverse order so later items (markers after handles) win.
#[must_use]
pub fn hit_test(
    grid: &GridLayout,
    items: &[HitItem],
    px: [f64; 2],
    pointer: PointerKind,
) -> Option<usize> {
    let half_marker = MARKER_HIT_BOX / 2.0;
    let half_square = SQUARE_SIDE / 2.0;
    for (idx, item) in items.iter().enumerate().rev() {
        if !item.interactive {
            continue;
        }
        let [hx, hy] = to_px(grid, item.point);
        let dx = (px[0] - hx).abs();
        let dy = (px[1] - hy).abs();
        let hit = match (pointer, item.shape) {
            (PointerKind::Touch, _) | (PointerKind::Mouse, HitShape::Marker) => {
                dx.max(dy) <= half_marker
            }
            (PointerKind::Mouse, HitShape::Diamond) => dx + dy <= DIAMOND_RADIUS,
            (PointerKind::Mouse, HitShape::Square) => dx.max(dy) <= half_square,
        };
        if hit {
            return Some(idx);
        }
    }
    None
}
