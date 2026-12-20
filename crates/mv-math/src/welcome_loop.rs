//! Exact 24fps keyframed hero animation loop for `WelcomePage`.

use crate::functions::{BaseFunction, TransformParam, TransformParams};
use crate::scrub::{SCALE_PER_PX, SHIFT_PER_PX, ScrubMode, scrubbed};

const FPS: f64 = 24.0;

/// Combined base function and transform parameters at a point in the welcome loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopState {
    pub func: BaseFunction,
    pub transform: TransformParams,
}

/// Static fallback state for reduced-motion mode (`{ SinX, a: 3, k: 0, b: 1.48, h: 1 }`).
pub const WELCOME_STILL: LoopState = LoopState {
    func: BaseFunction::SinX,
    transform: TransformParams {
        a: 3.0,
        b: 1.48,
        h: 1.0,
        k: 0.0,
    },
};

const INITIAL: LoopState = LoopState {
    func: BaseFunction::X2,
    transform: TransformParams::IDENTITY,
};

#[derive(Debug, Clone, Copy)]
enum Step {
    Hold {
        frames: u32,
    },
    Switch {
        func: BaseFunction,
        frames: u32,
    },
    Drag {
        param: TransformParam,
        to: f64,
        frames: u32,
    },
}

const STEPS: [Step; 22] = [
    Step::Hold { frames: 29 },
    Step::Drag {
        param: TransformParam::K,
        to: -1.5,
        frames: 29,
    },
    Step::Hold { frames: 10 },
    Step::Drag {
        param: TransformParam::H,
        to: 1.0,
        frames: 24,
    },
    Step::Hold { frames: 14 },
    Step::Switch {
        func: BaseFunction::SinX,
        frames: 26,
    },
    Step::Hold { frames: 14 },
    Step::Drag {
        param: TransformParam::A,
        to: 3.0,
        frames: 34,
    },
    Step::Hold { frames: 10 },
    Step::Drag {
        param: TransformParam::K,
        to: 0.0,
        frames: 29,
    },
    Step::Hold { frames: 10 },
    Step::Drag {
        param: TransformParam::B,
        to: 2.0,
        frames: 29,
    },
    Step::Hold { frames: 14 },
    Step::Switch {
        func: BaseFunction::X3,
        frames: 26,
    },
    Step::Hold { frames: 14 },
    Step::Drag {
        param: TransformParam::H,
        to: 0.0,
        frames: 24,
    },
    Step::Hold { frames: 14 },
    Step::Switch {
        func: BaseFunction::X2,
        frames: 26,
    },
    Step::Hold { frames: 10 },
    Step::Drag {
        param: TransformParam::A,
        to: 1.0,
        frames: 29,
    },
    Step::Hold { frames: 7 },
    Step::Drag {
        param: TransformParam::B,
        to: 1.0,
        frames: 29,
    },
];

/// Total duration of one complete welcome loop cycle in milliseconds (`451 / 24 * 1000`).
pub const LOOP_MS: f64 = 451.0 * 1000.0 / FPS;

fn bezier(t: f64, p1: f64, p2: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
}

fn ease_drag(x: f64) -> f64 {
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if bezier(mid, 0.4, 0.2) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier((lo + hi) / 2.0, 0.0, 1.0)
}

fn drag_at(from: f64, to: f64, param: TransformParam, progress: f64) -> f64 {
    if progress >= 1.0 {
        return to;
    }
    let is_scale = param.is_scale();
    let travel = if is_scale {
        (to / from).ln() / (1.0 + SCALE_PER_PX).ln()
    } else {
        (to - from) / SHIFT_PER_PX
    };
    scrubbed(
        from,
        ease_drag(progress) * travel,
        is_scale,
        ScrubMode::Coarse,
    )
}

/// Evaluates the welcome hero loop state at `ms` milliseconds (wraps modulo `LOOP_MS`).
#[must_use]
pub fn loop_at(ms: f64) -> LoopState {
    let wrapped = ms.rem_euclid(LOOP_MS);
    let mut frame = (wrapped * FPS) / 1000.0;
    let mut state = INITIAL;
    for step in STEPS {
        let (frames, is_switch, is_drag) = match step {
            Step::Hold { frames } => (f64::from(frames), None, None),
            Step::Switch { func, frames } => (f64::from(frames), Some(func), None),
            Step::Drag { param, to, frames } => (f64::from(frames), None, Some((param, to))),
        };
        if frame < frames {
            if let Some(func) = is_switch {
                state.func = func;
            } else if let Some((param, to)) = is_drag {
                let next = drag_at(state.transform.get(param), to, param, frame / frames);
                state.transform = state.transform.with(param, next);
            }
            return state;
        }
        if let Some(func) = is_switch {
            state.func = func;
        } else if let Some((param, to)) = is_drag {
            state.transform = state.transform.with(param, to);
        }
        frame -= frames;
    }
    state
}
