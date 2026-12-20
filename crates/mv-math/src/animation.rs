//! Spring physics, curve draw-in/fade-out easing, and polyline length utilities.

/// Total duration of a spring transition in milliseconds.
pub const SPRING_DURATION_MS: f64 = 1000.0;

const SPRING_SETTLE_MS: f64 = 702.0;
const STIFFNESS: f64 = 170.0;
const DAMPING: f64 = 26.0;
const DECAY: f64 = DAMPING / 2.0;

/// Duration over which the previous curve fades out during a function switch.
pub const FADE_MS: f64 = 160.0;

/// Duration over which the new curve draws in during a function switch.
pub const DRAW_MS: f64 = 900.0;

/// Evaluates the damped spring progress at `ms` milliseconds (`0.0` at start, `~1.0` at settle).
#[must_use]
pub fn spring_at(ms: f64) -> f64 {
    let ringing = (STIFFNESS - DECAY * DECAY).sqrt();
    let t = ((ms / SPRING_DURATION_MS) * SPRING_SETTLE_MS) / 1000.0;
    1.0 - (-DECAY * t).exp() * ((ringing * t).cos() + (DECAY / ringing) * (ringing * t).sin())
}

/// Cubic ease-in-out curve draw progress (`t` clamped to `[0.0, 1.0]`).
#[must_use]
pub fn ease_draw(t: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    if clamped < 0.5 {
        4.0 * clamped * clamped * clamped
    } else {
        let u = 2.0 - 2.0 * clamped;
        1.0 - (u * u * u) / 2.0
    }
}

/// Opacity and draw-in progress for a function-switch transition at `elapsed_ms`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePhase {
    /// Opacity of the outgoing curve (`0.0` once faded out).
    pub old_alpha: f64,
    /// Fraction `[0.0, 1.0]` of the incoming curve's visible length to draw.
    pub draw_to: f64,
    /// Whether the transition has finished.
    pub done: bool,
}

/// Computes outgoing fade alpha and incoming draw-in fraction for a function switch.
#[must_use]
pub fn curve_transition(elapsed_ms: f64, reduced_motion: bool) -> CurvePhase {
    if reduced_motion || elapsed_ms >= DRAW_MS {
        return CurvePhase {
            old_alpha: 0.0,
            draw_to: 1.0,
            done: true,
        };
    }
    let t = elapsed_ms.max(0.0);
    CurvePhase {
        old_alpha: (1.0 - t / FADE_MS).max(0.0),
        draw_to: ease_draw(t / DRAW_MS),
        done: false,
    }
}

/// Length of a curve segment that contributes to draw-in animation.
///
/// Segments entirely above (`y0 < 0 && y1 < 0`) or entirely below (`y0 > height && y1 > height`)
/// contribute `0.0`.
#[must_use]
pub fn visible_segment_length(x0: f64, y0: f64, x1: f64, y1: f64, height: f64) -> f64 {
    if (y0 < 0.0 && y1 < 0.0) || (y0 > height && y1 > height) {
        return 0.0;
    }
    (x1 - x0).hypot(y1 - y0)
}
