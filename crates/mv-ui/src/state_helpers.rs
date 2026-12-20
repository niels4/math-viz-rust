//! Pure helper routines for transform parameters, spring interpolation, curves, and layout modes.

use mv_draw::{HandleShape, MarkerInk, MarkerShape, PlotHandle, PlotLabel, PlotMarker};
use mv_math::{
    BaseFunction, CameraState, FunctionViewerQuery, Point, Route, SPRING_DURATION_MS, ScrubMode,
    TransformParam, TransformParams, VisibleRange, format_number, spring_at,
};
use mv_theme::{
    Color, ThemePalette, is_mobile_layout as theme_is_mobile, is_portrait as theme_is_portrait,
};

use crate::types::{MOVED_LINGER_MS, OffSide, ParamJumpEntry, ParamSpring, param_index};
use crate::{AppState, Viewport};

/// Default value for each transform parameter (`a=1, b=1, h=0, k=0`).
#[must_use]
pub const fn default_param_value(param: TransformParam) -> f64 {
    match param {
        TransformParam::A | TransformParam::B => 1.0,
        TransformParam::H | TransformParam::K => 0.0,
    }
}

/// Human-readable label for a transform parameter row/tag.
#[must_use]
pub const fn param_label(param: TransformParam) -> &'static str {
    match param {
        TransformParam::A => "y scale",
        TransformParam::K => "y shift",
        TransformParam::B => "x scale",
        TransformParam::H => "x shift",
    }
}

/// Resolves the semantic parameter ink color from a palette.
#[must_use]
pub const fn param_color(param: TransformParam, palette: &ThemePalette) -> Color {
    match param {
        TransformParam::A => palette.param_a,
        TransformParam::K => palette.param_k,
        TransformParam::B => palette.param_b,
        TransformParam::H => palette.param_h,
    }
}

/// Formats `"(x, y)"` coordinate label matching `Plot.tsx`.
#[must_use]
pub fn format_coords(point: Point) -> String {
    format!("({}, {})", format_number(point.x), format_number(point.y))
}

/// Computes the off-view side for point `P` relative to the visible plane range.
#[must_use]
pub fn off_side(point: Point, range: Option<VisibleRange>) -> Option<OffSide> {
    let r = range?;
    let over_x = if point.x < r.min_x {
        r.min_x - point.x
    } else if point.x > r.max_x {
        point.x - r.max_x
    } else {
        0.0
    };
    let over_y = if point.y < r.min_y {
        r.min_y - point.y
    } else if point.y > r.max_y {
        point.y - r.max_y
    } else {
        0.0
    };
    if over_x <= 0.0 && over_y <= 0.0 {
        return None;
    }
    if over_y >= over_x {
        Some(if point.y > r.max_y {
            OffSide::Above
        } else {
            OffSide::Below
        })
    } else {
        Some(if point.x < r.min_x {
            OffSide::Left
        } else {
            OffSide::Right
        })
    }
}

/// Checks whether a parameter differs from its identity default.
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "Matches exact default comparison in useReset.ts"
)]
pub fn is_param_changed(transform: TransformParams, param: TransformParam) -> bool {
    transform.get(param) != default_param_value(param)
}

/// Returns the active display transform with any spring jump interpolation applied.
#[must_use]
pub fn resolve_shown_transform(
    spring: Option<&ParamSpring>,
    target: TransformParams,
) -> TransformParams {
    let Some(s) = spring else {
        return target;
    };
    let progress = spring_at(s.elapsed_ms);
    let mut next = target;
    for param in TransformParam::ALL {
        if let Some(entry) = s.get(param)
            && (target.get(param) - entry.to).abs() <= 1e-12
        {
            let value = entry.from + (entry.to - entry.from) * progress;
            next = next.with(param, value);
        }
    }
    next
}

/// Merges new parameter jumps into an optional ongoing spring animation.
#[must_use]
pub fn build_param_spring(
    prev: Option<&ParamSpring>,
    jumps: &[(TransformParam, f64, f64)],
    target: TransformParams,
) -> Option<ParamSpring> {
    let progress = prev.map_or(0.0, |p| spring_at(p.elapsed_ms));
    let mut next = ParamSpring {
        a: None,
        b: None,
        h: None,
        k: None,
        elapsed_ms: 0.0,
    };

    if let Some(p) = prev {
        for param in TransformParam::ALL {
            if let Some(entry) = p.get(param)
                && (target.get(param) - entry.to).abs() <= 1e-12
            {
                let cur = entry.from + (entry.to - entry.from) * progress;
                next.set(
                    param,
                    Some(ParamJumpEntry {
                        from: cur,
                        to: entry.to,
                    }),
                );
            }
        }
    }

    for &(param, from, to) in jumps {
        let resolved_from = if let Some(p) = prev
            && let Some(prev_entry) = p.get(param)
            && (prev_entry.to - from).abs() <= 1e-12
        {
            prev_entry.from + (prev_entry.to - prev_entry.from) * progress
        } else {
            from
        };
        if (resolved_from - to).abs() > 1e-12 {
            next.set(
                param,
                Some(ParamJumpEntry {
                    from: resolved_from,
                    to,
                }),
            );
        }
    }

    if next.is_empty() { None } else { Some(next) }
}

/// Builds interactive plot handles (`diamond` shift handle, `square` scale handle).
#[must_use]
pub fn build_plot_handles(func: BaseFunction, shown: TransformParams) -> [PlotHandle; 2] {
    [
        PlotHandle::new(shown.shift_point(), HandleShape::Diamond),
        PlotHandle::new(shown.unit_point(func), HandleShape::Square),
    ]
}

/// Builds point markers (`P` always; `Q` when pointer is hovering the plane).
#[must_use]
pub fn build_plot_markers(
    func: BaseFunction,
    shown: TransformParams,
    p_x: f64,
    p_dragging: bool,
    q_x: Option<f64>,
) -> Vec<PlotMarker> {
    let p_pt = Point::new(p_x, shown.eval(func, p_x));
    let mut markers = vec![PlotMarker {
        point: p_pt,
        ink: MarkerInk::P,
        shape: MarkerShape::Bullseye,
        label: Some(PlotLabel::new("P", format_coords(p_pt))),
        drop_lines: p_dragging,
        guide: false,
    }];
    if let Some(qx) = q_x {
        let q_pt = Point::new(qx, shown.eval(func, qx));
        markers.push(PlotMarker {
            point: q_pt,
            ink: MarkerInk::Q,
            shape: MarkerShape::Ring,
            label: Some(PlotLabel::new("Q", format_coords(q_pt))),
            drop_lines: true,
            guide: true,
        });
    }
    markers
}

impl AppState {
    /// Returns `true` when the viewport is portrait (`height >= width`).
    #[must_use]
    pub const fn is_portrait(&self, viewport: Viewport) -> bool {
        theme_is_portrait(viewport.width, viewport.height)
    }

    /// Returns `true` when `FunctionViewer` should render the mobile layout.
    #[must_use]
    pub const fn is_mobile(&self, viewport: Viewport) -> bool {
        self.force_mobile || theme_is_mobile(viewport.width, viewport.height)
    }

    /// Returns the currently displayed transform (with spring interpolation).
    #[must_use]
    pub fn shown_transform(&self) -> TransformParams {
        resolve_shown_transform(self.param_spring.as_ref(), self.transform)
    }

    /// Returns `true` if any scrub control or mobile tag is actively scrubbing a parameter.
    #[must_use]
    pub fn is_transform_dragging(&self) -> bool {
        self.scrub_modes.iter().any(Option::is_some)
    }

    /// Returns the scrub mode of `param`, if actively scrubbing.
    #[must_use]
    pub fn scrub_mode_of(&self, param: TransformParam) -> Option<ScrubMode> {
        self.scrub_modes.get(param_index(param)).copied().flatten()
    }

    /// Sets the scrub mode for `param`.
    pub fn set_scrub_mode(&mut self, param: TransformParam, mode: Option<ScrubMode>) {
        if let Some(slot) = self.scrub_modes.get_mut(param_index(param)) {
            *slot = mode;
        }
    }

    /// Clears all parameter scrub modes.
    pub fn clear_scrub_modes(&mut self) {
        self.scrub_modes = [None; 4];
    }

    /// Returns the currently lit transform parameter set (active scrub overrides hover/focus).
    #[must_use]
    pub fn lit_params(&self) -> Vec<TransformParam> {
        let scrubbed: Vec<TransformParam> = TransformParam::ALL
            .into_iter()
            .filter(|&p| self.scrub_mode_of(p).is_some())
            .collect();
        if !scrubbed.is_empty() {
            return scrubbed;
        }
        self.param_touch.active().to_vec()
    }

    /// Returns `true` if `param` is currently lit.
    #[must_use]
    pub fn is_param_lit(&self, param: TransformParam) -> bool {
        if self.scrub_mode_of(param).is_some() {
            return true;
        }
        if self.is_transform_dragging() {
            return false;
        }
        self.param_touch.active().contains(&param)
    }

    /// Returns the current `FunctionViewerQuery` snapshot.
    #[must_use]
    pub fn current_query(&self) -> FunctionViewerQuery {
        let cam: CameraState = self.camera.state();
        FunctionViewerQuery {
            func: self.func,
            transform: self.transform,
            p: self.p_x,
            center: cam.center,
            scale: cam.scale,
        }
    }

    /// Schedules a debounced URL hash update (or flushes immediately when `immediate` is `true`).
    pub fn mark_hash_dirty(&mut self, immediate: bool) {
        if self.force_mobile {
            return;
        }
        if immediate {
            self.hash_debounce_ms = None;
            self.pending_hash = Some(mv_math::format_hash(&self.route()));
        } else {
            self.hash_debounce_ms = Some(crate::types::HASH_DEBOUNCE_MS);
        }
    }

    /// Navigates to a route and queues an immediate URL hash update.
    pub fn navigate(&mut self, route: Route) {
        match route {
            Route::Welcome => {
                self.is_welcome = true;
                self.settings_open = false;
                self.text_edit = None;
                self.active_drag = None;
                self.q_x = None;
                self.p_dragging = false;
                self.clear_scrub_modes();
                self.sync_text_input_rect();
            }
            Route::FunctionViewer(query) => {
                self.is_welcome = false;
                self.about_open = false;
                self.settings_open = false;
                self.apply_query(&query);
            }
        }
        self.mark_hash_dirty(true);
    }

    /// Navigates from `WelcomePage` into `FunctionViewer`, preserving the current query state.
    pub fn enter_viewer(&mut self) {
        self.is_welcome = false;
        self.about_open = false;
        self.settings_open = false;
        self.mark_hash_dirty(true);
    }

    /// Applies a parsed `FunctionViewerQuery` to live state.
    pub fn apply_query(&mut self, query: &FunctionViewerQuery) {
        self.func = query.func;
        self.transform = query.transform;
        self.p_x = query.p;
        self.camera.adopt_if_idle(query.center, query.scale);
        self.curve_transition = None;
        self.param_spring = None;
    }

    /// Switches the active base function and triggers the draw-in/fade-out curve transition.
    pub fn set_function(&mut self, next: BaseFunction) {
        if self.func == next {
            return;
        }
        let prev = self.func;
        self.func = next;
        if self.reduced_motion {
            self.curve_transition = None;
        } else {
            self.curve_transition = Some(crate::types::CurveTransition {
                prev_func: prev,
                elapsed_ms: 0.0,
            });
        }
        self.update_moved_tracker();
        self.mark_hash_dirty(false);
    }

    /// Sets a transform parameter value (rejecting non-finite values and `0.0` for `a`/`b`).
    pub fn set_param(&mut self, param: TransformParam, value: f64, immediate_hash: bool) {
        if !value.is_finite() {
            return;
        }
        if param.is_scale() && value == 0.0 {
            return;
        }
        self.transform = self.transform.with(param, value);
        self.update_moved_tracker();
        self.mark_hash_dirty(immediate_hash);
    }

    /// Starts a spring jump animation for the given `(param, from, to)` tuples.
    pub fn trigger_jumps(&mut self, jumps: &[(TransformParam, f64, f64)]) {
        if self.reduced_motion {
            self.param_spring = None;
            return;
        }
        self.param_spring = build_param_spring(self.param_spring.as_ref(), jumps, self.transform);
    }

    /// Resets a single transform parameter to its default with spring animation.
    pub fn reset_param(&mut self, param: TransformParam) {
        let from = self.transform.get(param);
        let to = default_param_value(param);
        if (from - to).abs() <= 1e-12 {
            return;
        }
        self.trigger_jumps(&[(param, from, to)]);
        self.set_param(param, to, true);
    }

    /// Resets all four transform parameters to identity with spring animation.
    pub fn reset_all_transforms(&mut self) {
        let jumps: Vec<(TransformParam, f64, f64)> = TransformParam::ALL
            .into_iter()
            .filter_map(|p| {
                let from = self.transform.get(p);
                let to = default_param_value(p);
                ((from - to).abs() > 1e-12).then_some((p, from, to))
            })
            .collect();
        if jumps.is_empty() {
            return;
        }
        self.trigger_jumps(&jumps);
        self.transform = TransformParams::IDENTITY;
        self.update_moved_tracker();
        self.mark_hash_dirty(true);
    }

    /// Flips a scale parameter (`a` or `b`) by negating it with spring animation.
    pub fn flip_param(&mut self, param: TransformParam) {
        if !param.is_scale() {
            return;
        }
        let from = self.transform.get(param);
        let to = -from;
        self.trigger_jumps(&[(param, from, to)]);
        self.set_param(param, to, true);
    }

    /// Sets `P.x` and updates the moved tracker.
    pub fn set_p(&mut self, next_p: f64, immediate_hash: bool) {
        if !next_p.is_finite() {
            return;
        }
        self.p_x = next_p;
        self.update_moved_tracker();
        self.mark_hash_dirty(immediate_hash);
    }

    /// Updates the `PRow` `moved` delta tracker matching `useMovedBy.ts`.
    pub fn update_moved_tracker(&mut self) {
        const EPS: f64 = 1e-9;
        let x = self.p_x;
        let y = self.transform.eval(self.func, x);
        let dragging = self.is_transform_dragging();
        let m = &mut self.moved_tracker;

        let x_changed = (x - m.prev_p).abs() > 0.0;
        let y_changed = (y - m.prev_y).abs() > 0.0;
        let was_dragging = m.was_dragging;

        if x_changed {
            m.start_y = y;
            m.moved = false;
            m.delta = None;
            m.linger_ms = 0.0;
        } else if dragging {
            if !was_dragging {
                m.start_y = m.prev_y;
                m.moved = false;
                m.delta = None;
                m.linger_ms = 0.0;
            }
            let diff = y - m.start_y;
            if diff.is_finite() && diff.abs() > EPS {
                m.moved = true;
            }
            if m.moved {
                m.delta = Some(diff);
            }
        } else if was_dragging {
            if m.moved {
                m.delta = Some(y - m.start_y);
                m.linger_ms = MOVED_LINGER_MS;
            } else {
                m.delta = None;
                m.linger_ms = 0.0;
            }
        } else if y_changed {
            m.moved = false;
            m.delta = None;
            m.linger_ms = 0.0;
        }

        m.was_dragging = dragging;
        m.prev_p = x;
        m.prev_y = y;
    }

    /// Advances all animations (welcome loop, camera, curve transition, springs, timers).
    pub(crate) fn step_animations(&mut self, dt_ms: f64) {
        let dt = if dt_ms.is_finite() && dt_ms > 0.0 {
            dt_ms
        } else {
            0.0
        };

        if self.is_welcome {
            if !self.reduced_motion {
                self.welcome_time_ms += dt;
            }
        } else {
            let cam_changed = self.camera.step(dt);
            if cam_changed && !self.camera.is_animating() {
                self.mark_hash_dirty(false);
            }

            if let Some(mut tr) = self.curve_transition {
                tr.elapsed_ms += dt;
                if self.reduced_motion || tr.elapsed_ms >= mv_math::DRAW_MS {
                    self.curve_transition = None;
                } else {
                    self.curve_transition = Some(tr);
                }
            }

            if let Some(mut sp) = self.param_spring.take() {
                sp.elapsed_ms += dt;
                if !self.reduced_motion && sp.elapsed_ms < SPRING_DURATION_MS {
                    self.param_spring = Some(sp);
                }
            }

            if self.moved_tracker.linger_ms > 0.0 {
                self.moved_tracker.linger_ms = (self.moved_tracker.linger_ms - dt).max(0.0);
                if self.moved_tracker.linger_ms <= 0.0 {
                    self.moved_tracker.moved = false;
                    self.moved_tracker.delta = None;
                }
            }
        }

        if let Some(rem) = self.hash_debounce_ms {
            let next = rem - dt;
            if next <= 0.0 {
                self.hash_debounce_ms = None;
                self.pending_hash = Some(mv_math::format_hash(&self.route()));
            } else {
                self.hash_debounce_ms = Some(next);
            }
        }
    }

    /// Refreshes the cached `text_input_rect` so `wants_text_input()` stays `const fn`.
    pub(crate) fn sync_text_input_rect(&mut self) {
        self.text_input_rect = self
            .text_edit
            .as_ref()
            .and_then(|edit| self.layout.text_field_rect(edit.field));
    }

    /// Returns `true` when any animation or timer requires continuous redraw.
    pub(crate) fn compute_is_animating(&self) -> bool {
        if self.is_welcome {
            return !self.reduced_motion;
        }
        self.camera.is_animating()
            || self.curve_transition.is_some()
            || self.param_spring.is_some()
            || self.moved_tracker.linger_ms > 0.0
            || self.hash_debounce_ms.is_some()
    }
}
