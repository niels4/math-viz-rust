//! Camera physics: wheel anchor zoom, 1-pointer pan with flick inertia, 2-finger pinch, and spring reset.

use crate::animation::{SPRING_DURATION_MS, spring_at};
use crate::grid::{DEFAULT_CENTER, DEFAULT_SCALE, UNSCALED_UNIT_SIZE, clamp_scale};

const SCALE_SPEED: f64 = 0.001;
const ZOOM_RATE: f64 = 0.012;
const SCALE_EPSILON: f64 = 0.001;
const MIN_FLICK_SPEED: f64 = 0.15;
const FRICTION: f64 = 0.0045;
const STOP_SPEED: f64 = 0.02;
const FLICK_WINDOW_MS: f64 = 80.0;
const MAX_FRAME_DT_MS: f64 = 50.0;

/// Identifier for an active touch or mouse pointer.
pub type PointerId = u64;

/// Snapshot of the camera center and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraState {
    pub center: [f64; 2],
    pub scale: f64,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            center: DEFAULT_CENTER,
            scale: DEFAULT_SCALE,
        }
    }
}

/// Active spring reset animation state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResetAnimation {
    pub from_center: [f64; 2],
    pub to_center: [f64; 2],
    pub from_scale: f64,
    pub to_scale: f64,
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone, Copy)]
struct VelocitySample {
    time_ms: f64,
    at: [f64; 2],
}

/// Pure sans-IO camera controller matching `useCamera.ts`.
#[derive(Debug, Clone)]
pub struct CameraPhysics {
    cur: CameraState,
    target_scale: f64,
    anchor: [f64; 2],
    glide: Option<[f64; 2]>,
    reset_anim: Option<ResetAnimation>,
    pointers: Vec<(PointerId, [f64; 2])>,
    samples: Vec<VelocitySample>,
}

impl Default for CameraPhysics {
    fn default() -> Self {
        Self::new(DEFAULT_CENTER, DEFAULT_SCALE)
    }
}

impl CameraPhysics {
    /// Creates a new camera controller at the given center and scale.
    #[must_use]
    pub fn new(center: [f64; 2], scale: f64) -> Self {
        let clamped = clamp_scale(scale);
        Self {
            cur: CameraState {
                center,
                scale: clamped,
            },
            target_scale: clamped,
            anchor: [0.0, 0.0],
            glide: None,
            reset_anim: None,
            pointers: Vec::new(),
            samples: Vec::new(),
        }
    }

    /// Current camera state.
    #[must_use]
    pub const fn state(&self) -> CameraState {
        self.cur
    }

    /// Target scale for ongoing wheel zoom smoothing.
    #[must_use]
    pub const fn target_scale(&self) -> f64 {
        self.target_scale
    }

    /// Current glide velocity in px/ms, if coasting after a flick.
    #[must_use]
    pub const fn glide_velocity(&self) -> Option<[f64; 2]> {
        self.glide
    }

    /// Returns `true` when at least one pointer is panning or pinching.
    #[must_use]
    pub fn is_panning(&self) -> bool {
        !self.pointers.is_empty()
    }

    /// Returns `true` when the camera is actively animating zoom, flick glide, or reset.
    #[must_use]
    pub fn is_animating(&self) -> bool {
        self.glide.is_some() || self.is_zooming() || self.reset_anim.is_some()
    }

    /// Returns `true` when no pointers are held and no animation is running.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.pointers.is_empty() && !self.is_animating()
    }

    fn is_zooming(&self) -> bool {
        (self.target_scale - self.cur.scale).abs() > 0.0
    }

    /// Returns `true` when the camera has moved away from the given defaults.
    #[must_use]
    pub fn is_moved(&self, default_center: [f64; 2], default_scale: f64) -> bool {
        (self.cur.center[0] - default_center[0]).abs() > 0.0
            || (self.cur.center[1] - default_center[1]).abs() > 0.0
            || (self.cur.scale - default_scale).abs() > 0.0
    }

    /// Computes pointer offset from the viewport center `(floor(w/2), floor(h/2))`.
    #[must_use]
    pub fn offset_from_center(pos: [f64; 2], width: f64, height: f64) -> [f64; 2] {
        [
            pos[0] - (width / 2.0).floor(),
            pos[1] - (height / 2.0).floor(),
        ]
    }

    /// Applies a mouse wheel zoom delta anchored at `anchor_offset` from viewport center.
    pub fn wheel_zoom(&mut self, delta_y: f64, anchor_offset: [f64; 2]) {
        if self.reset_anim.is_some() {
            self.reset_anim = None;
            self.target_scale = self.cur.scale;
        }
        self.anchor = anchor_offset;
        self.target_scale = clamp_scale(self.target_scale * (delta_y * SCALE_SPEED).exp());
    }

    /// Pans the camera directly by screen pixel delta `(dx, dy)`.
    pub fn pan_by(&mut self, dx: f64, dy: f64) {
        self.cur.center = [
            self.cur.center[0] - (dx * self.cur.scale) / UNSCALED_UNIT_SIZE,
            self.cur.center[1] + (dy * self.cur.scale) / UNSCALED_UNIT_SIZE,
        ];
    }

    fn pointer_pos(&self, id: PointerId) -> Option<[f64; 2]> {
        self.pointers
            .iter()
            .find(|(pid, _)| *pid == id)
            .map(|(_, p)| *p)
    }

    fn set_pointer(&mut self, id: PointerId, pos: [f64; 2]) {
        if let Some((_, existing)) = self.pointers.iter_mut().find(|(pid, _)| *pid == id) {
            *existing = pos;
        } else {
            self.pointers.push((id, pos));
        }
    }

    fn remove_pointer(&mut self, id: PointerId) -> bool {
        if let Some(idx) = self.pointers.iter().position(|(pid, _)| *pid == id) {
            let _ = self.pointers.remove(idx);
            true
        } else {
            false
        }
    }

    /// Records a pointer down event (screen coordinates relative to the canvas).
    pub fn pointer_down(&mut self, id: PointerId, pos: [f64; 2], time_ms: f64) {
        self.glide = None;
        if self.reset_anim.is_some() {
            self.reset_anim = None;
            self.target_scale = self.cur.scale;
        }
        self.set_pointer(id, pos);
        if self.pointers.len() == 1 {
            self.samples.clear();
            self.samples.push(VelocitySample { time_ms, at: pos });
        } else {
            self.samples.clear();
        }
    }

    /// Handles a pointer move event (1-pointer pan or 2-finger pinch).
    pub fn pointer_move(&mut self, id: PointerId, pos: [f64; 2], time_ms: f64, viewport: [f64; 2]) {
        let Some(prev) = self.pointer_pos(id) else {
            return;
        };
        if self.pointers.len() == 1 {
            self.set_pointer(id, pos);
            self.pan_by(pos[0] - prev[0], pos[1] - prev[1]);
            self.samples.push(VelocitySample { time_ms, at: pos });
            self.trim_samples(time_ms);
            return;
        }
        let (Some(&(first_id, a0)), Some(&(second_id, b0))) =
            (self.pointers.first(), self.pointers.get(1))
        else {
            self.set_pointer(id, pos);
            return;
        };
        self.set_pointer(id, pos);
        if id != first_id && id != second_id {
            return;
        }
        let (Some(a1), Some(b1)) = (self.pointer_pos(first_id), self.pointer_pos(second_id)) else {
            return;
        };
        self.pinch(a0, b0, a1, b1, viewport);
    }

    /// Applies a 2-finger pinch gesture anchoring the midpoint.
    pub fn pinch(
        &mut self,
        a0: [f64; 2],
        b0: [f64; 2],
        a1: [f64; 2],
        b1: [f64; 2],
        viewport: [f64; 2],
    ) {
        let spread_before = (b0[0] - a0[0]).hypot(b0[1] - a0[1]);
        let spread_after = (b1[0] - a1[0]).hypot(b1[1] - a1[1]);
        if spread_before == 0.0 || spread_after == 0.0 {
            return;
        }
        let [x0, y0] = Self::offset_from_center(
            [(a0[0] + b0[0]) / 2.0, (a0[1] + b0[1]) / 2.0],
            viewport[0],
            viewport[1],
        );
        let [x1, y1] = Self::offset_from_center(
            [(a1[0] + b1[0]) / 2.0, (a1[1] + b1[1]) / 2.0],
            viewport[0],
            viewport[1],
        );
        let old_scale = self.cur.scale;
        let new_scale = clamp_scale((old_scale * spread_before) / spread_after);
        self.cur = CameraState {
            center: [
                self.cur.center[0] + (x0 * old_scale - x1 * new_scale) / UNSCALED_UNIT_SIZE,
                self.cur.center[1] - (y0 * old_scale - y1 * new_scale) / UNSCALED_UNIT_SIZE,
            ],
            scale: new_scale,
        };
        self.target_scale = new_scale;
    }

    /// Handles pointer up or cancel, launching flick inertia if speed exceeds threshold.
    pub fn pointer_up(&mut self, id: PointerId, time_ms: f64) {
        if !self.remove_pointer(id) {
            return;
        }
        if !self.pointers.is_empty() {
            self.samples.clear();
            return;
        }
        let vel = self.release_velocity(time_ms);
        self.samples.clear();
        if let Some(v) = vel
            && v[0].hypot(v[1]) >= MIN_FLICK_SPEED
        {
            self.glide = Some(v);
        }
    }

    /// Starts an animated spring reset (or snaps immediately if `reduced_motion` is `true`).
    pub fn animate_to(&mut self, center: [f64; 2], scale: f64, reduced_motion: bool) {
        let clamped_scale = clamp_scale(scale);
        if let Some(anim) = self.reset_anim
            && (anim.to_center[0] - center[0]).abs() == 0.0
            && (anim.to_center[1] - center[1]).abs() == 0.0
            && (anim.to_scale - clamped_scale).abs() == 0.0
        {
            return;
        }
        self.glide = None;
        self.reset_anim = None;
        self.target_scale = self.cur.scale;
        if (self.cur.center[0] - center[0]).abs() == 0.0
            && (self.cur.center[1] - center[1]).abs() == 0.0
            && (self.cur.scale - clamped_scale).abs() == 0.0
        {
            return;
        }
        if reduced_motion {
            self.cur = CameraState {
                center,
                scale: clamped_scale,
            };
            self.target_scale = clamped_scale;
            return;
        }
        self.reset_anim = Some(ResetAnimation {
            from_center: self.cur.center,
            to_center: center,
            from_scale: self.cur.scale,
            to_scale: clamped_scale,
            elapsed_ms: 0.0,
        });
    }

    /// Adopts an external state change only when completely idle.
    pub fn adopt_if_idle(&mut self, center: [f64; 2], scale: f64) {
        if !self.is_idle() {
            return;
        }
        let clamped = clamp_scale(scale);
        self.cur = CameraState {
            center,
            scale: clamped,
        };
        self.target_scale = clamped;
    }

    /// Advances wheel smoothing, flick inertia, or spring reset by `dt_ms` (clamped to `50ms`).
    ///
    /// Returns `true` if the camera state changed or is still animating.
    pub fn step(&mut self, dt_ms: f64) -> bool {
        let dt = dt_ms.clamp(0.0, MAX_FRAME_DT_MS);
        let was_active = self.is_animating();

        if let Some(mut anim) = self.reset_anim {
            let elapsed = anim.elapsed_ms + dt;
            if elapsed >= SPRING_DURATION_MS {
                self.cur = CameraState {
                    center: anim.to_center,
                    scale: anim.to_scale,
                };
                self.target_scale = anim.to_scale;
                self.reset_anim = None;
            } else {
                anim.elapsed_ms = elapsed;
                self.reset_anim = Some(anim);
                let p = spring_at(elapsed);
                let same_scale = (anim.from_scale - anim.to_scale).abs() == 0.0;
                let next_scale = if same_scale {
                    anim.to_scale
                } else {
                    anim.from_scale * (anim.to_scale / anim.from_scale).powf(p)
                };
                let w = if same_scale {
                    p
                } else {
                    (next_scale - anim.from_scale) / (anim.to_scale - anim.from_scale)
                };
                self.cur = CameraState {
                    center: [
                        anim.from_center[0] + (anim.to_center[0] - anim.from_center[0]) * w,
                        anim.from_center[1] + (anim.to_center[1] - anim.from_center[1]) * w,
                    ],
                    scale: next_scale,
                };
                self.target_scale = next_scale;
            }
            return true;
        }

        if self.is_zooming() {
            let prev_scale = self.cur.scale;
            let mut next_scale =
                prev_scale + (self.target_scale - prev_scale) * (1.0 - (-ZOOM_RATE * dt).exp());
            if (self.target_scale - next_scale).abs() < SCALE_EPSILON * self.target_scale {
                next_scale = self.target_scale;
            }
            let d = (prev_scale - next_scale) / UNSCALED_UNIT_SIZE;
            self.cur = CameraState {
                center: [
                    self.cur.center[0] + self.anchor[0] * d,
                    self.cur.center[1] - self.anchor[1] * d,
                ],
                scale: next_scale,
            };
        }

        if let Some([vx, vy]) = self.glide {
            let decay = (-FRICTION * dt).exp();
            let nvx = vx * decay;
            let nvy = vy * decay;
            if nvx.hypot(nvy) < STOP_SPEED {
                self.glide = None;
            } else {
                self.glide = Some([nvx, nvy]);
                self.pan_by(nvx * dt, nvy * dt);
            }
        }

        was_active || self.is_animating()
    }

    fn trim_samples(&mut self, now_ms: f64) {
        while self.samples.len() > 1 {
            let Some(second) = self.samples.get(1) else {
                break;
            };
            if now_ms - second.time_ms < FLICK_WINDOW_MS {
                break;
            }
            let _ = self.samples.remove(0);
        }
    }

    fn release_velocity(&mut self, now_ms: f64) -> Option<[f64; 2]> {
        self.trim_samples(now_ms);
        let first = self.samples.first()?;
        let last = self.samples.last()?;
        let dt = now_ms - first.time_ms;
        if dt <= 0.0 {
            return None;
        }
        Some([
            (last.at[0] - first.at[0]) / dt,
            (last.at[1] - first.at[1]) / dt,
        ])
    }
}
