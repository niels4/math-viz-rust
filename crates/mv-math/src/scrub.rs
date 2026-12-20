//! Parameter scrubbing math, wheel deltas, keyboard nudging, and double-tap/click detection.

/// Shift parameter change per dragged pixel.
pub const SHIFT_PER_PX: f64 = 0.02;

/// Multiplicative scale parameter change rate per dragged pixel (`(1 + 0.002)^dx`).
pub const SCALE_PER_PX: f64 = 0.002;

/// Minimum pointer drag distance (px) before scrubbing activates.
pub const DRAG_THRESHOLD_PX: f64 = 3.0;

/// Equivalent pixels per line for line-mode wheel events.
pub const LINE_PX: f64 = 16.0;

/// Equivalent pixels per 100-unit wheel scroll notch.
pub const WHEEL_PX: f64 = 15.0;

/// Maximum interval (ms) between taps/clicks to qualify as a double-tap/click.
pub const DOUBLE_CLICK_MS: f64 = 350.0;

/// Maximum distance (px) between taps/clicks to qualify as a double-tap/click.
pub const DOUBLE_CLICK_DIST_PX: f64 = 12.0;

/// Scrubbing quantization mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScrubMode {
    /// Fine/coarse step (`0.01`).
    #[default]
    Coarse,
    /// Modifier-held snap step (`0.25` for scale, `1.0` for shift).
    Snap,
}

impl ScrubMode {
    /// Step size for the given parameter kind.
    #[must_use]
    pub const fn step(self, is_scale: bool) -> f64 {
        match (self, is_scale) {
            (Self::Snap, true) => 0.25,
            (Self::Snap, false) => 1.0,
            (Self::Coarse, _) => 0.01,
        }
    }
}

/// Determines scrub mode from modifier keys (`Ctrl` or `Meta` / `Cmd`).
#[must_use]
pub const fn scrub_mode(ctrl_key: bool, meta_key: bool) -> ScrubMode {
    if ctrl_key || meta_key {
        ScrubMode::Snap
    } else {
        ScrubMode::Coarse
    }
}

fn round_to(v: f64, step: f64) -> f64 {
    let raw = (v / step).round() * step;
    let formatted = format!("{raw:.6}");
    let rounded = formatted.parse::<f64>().unwrap_or(raw);
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// Computes the scrubbed parameter value starting from `from` after dragging `dx` pixels.
///
/// Scale parameters (`a`, `b`) never snap to `0.0`; they clamp to `sign(from) * step`.
#[must_use]
pub fn scrubbed(from: f64, dx: f64, is_scale: bool, mode: ScrubMode) -> f64 {
    let step = mode.step(is_scale);
    let raw = if is_scale {
        from * (1.0 + SCALE_PER_PX).powf(dx)
    } else {
        from + dx * SHIFT_PER_PX
    };
    let snapped = round_to(raw, step);
    if is_scale && snapped == 0.0 {
        return if from < 0.0 { -step } else { step };
    }
    snapped
}

/// Nudges a parameter value by `delta`, rounding to `0.001` and keeping scale non-zero.
#[must_use]
pub fn nudged(value: f64, is_scale: bool, delta: f64) -> f64 {
    if !is_scale {
        return round_to(value + delta, 0.001);
    }
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let mag = value.abs();
    let floor = mag.min(0.01);
    round_to(sign * floor.max(mag + delta), 0.001)
}

/// Converts a wheel scroll delta into effective horizontal scrub pixels.
#[must_use]
pub fn wheel_dx(delta_y: f64, line_mode: bool) -> f64 {
    let dy = if line_mode {
        delta_y * LINE_PX
    } else {
        delta_y
    };
    (-dy / 100.0) * WHEEL_PX
}

/// Tracks click/tap timing and position to recognize double-click / double-tap reset gestures.
#[derive(Debug, Clone, Copy, Default)]
pub struct DoubleTapTracker {
    last: Option<(f64, [f64; 2])>,
}

impl DoubleTapTracker {
    /// Creates an empty tracker.
    #[must_use]
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// Registers a tap at `(pos, time_ms)` and returns `true` if it completes a double-tap.
    pub fn tap(&mut self, pos: [f64; 2], time_ms: f64) -> bool {
        if let Some((prev_time, prev_pos)) = self.last {
            let dt = time_ms - prev_time;
            let dist = (pos[0] - prev_pos[0]).hypot(pos[1] - prev_pos[1]);
            if (0.0..=DOUBLE_CLICK_MS).contains(&dt) && dist <= DOUBLE_CLICK_DIST_PX {
                self.last = None;
                return true;
            }
        }
        self.last = Some((time_ms, pos));
        false
    }

    /// Clears any pending first tap.
    pub const fn reset(&mut self) {
        self.last = None;
    }
}
