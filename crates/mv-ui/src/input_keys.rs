//! Wheel, keyboard, inline text-field commit/revert, slider mapping, and double-tap helpers.

use mv_math::{
    CameraPhysics, TransformParam, compute_visible_range, format_number, nudged,
    parse_nonzero_number, parse_number, quantize, scrub_mode, scrubbed, wheel_dx,
};

use crate::points::{SLIDER_MIN_WIDTH, SLIDER_PAD};
use crate::types::{ControlId, TextEditState, TextFieldId, param_index};
use crate::{AppState, CursorKind, Key, Modifiers};

pub(crate) fn on_wheel(
    state: &mut AppState,
    x: f32,
    y: f32,
    dy: f32,
    line_mode: bool,
    modifiers: Modifiers,
) {
    if state.is_welcome || state.about_open {
        return;
    }
    let delta = if line_mode {
        f64::from(dy) * 16.0
    } else {
        f64::from(dy)
    };
    let hit = state
        .layout
        .hit_test_active(x, y, state.about_open, state.settings_open);
    if let Some(region) = hit {
        match region.id {
            ControlId::ScrubValue(param) | ControlId::TransformTag(param) => {
                // Block wheel scrubbing while this field is actively inline-editing.
                if state
                    .text_edit
                    .as_ref()
                    .is_some_and(|e| e.field == TextFieldId::Scrub(param))
                {
                    return;
                }
                let dx = wheel_dx(f64::from(dy), line_mode);
                let mode = scrub_mode(modifiers.ctrl, modifiers.meta);
                let next = scrubbed(state.transform.get(param), dx, param.is_scale(), mode);
                state.set_param(param, next, false);
                return;
            }
            ControlId::PlaneCanvas => {
                let pr = state.layout.plane_rect;
                let anchor = CameraPhysics::offset_from_center(
                    [f64::from(x - pr.x), f64::from(y - pr.y)],
                    f64::from(pr.w),
                    f64::from(pr.h),
                );
                state.camera.wheel_zoom(delta, anchor);
                state.mark_hash_dirty(false);
                return;
            }
            _ => {}
        }
    }
    // Fallback wheel zoom when pointer is inside plane rect.
    if state.layout.plane_rect.contains(x, y) {
        let pr = state.layout.plane_rect;
        let anchor = CameraPhysics::offset_from_center(
            [f64::from(x - pr.x), f64::from(y - pr.y)],
            f64::from(pr.w),
            f64::from(pr.h),
        );
        state.camera.wheel_zoom(delta, anchor);
        state.mark_hash_dirty(false);
    }
}

pub(crate) fn on_key_down(state: &mut AppState, key: Key, modifiers: Modifiers) {
    // Modal and SettingsMenu Escape dismissal.
    if key == Key::Escape {
        if state.about_open {
            state.about_open = false;
            return;
        }
        if state.settings_open {
            state.settings_open = false;
            return;
        }
        if state.text_edit.is_some() {
            commit_or_revert_text_edit(state, true);
            return;
        }
    }

    // Active text field editing.
    if state.text_edit.is_some() {
        match key {
            Key::Enter => {
                let ok = commit_or_revert_text_edit(state, false);
                if !ok {
                    return;
                }
            }
            Key::Backspace => {
                if let Some(ref mut edit) = state.text_edit {
                    edit.backspace();
                }
            }
            Key::Delete => {
                if let Some(ref mut edit) = state.text_edit {
                    edit.delete();
                }
            }
            Key::ArrowLeft => {
                if let Some(ref mut edit) = state.text_edit {
                    edit.move_left();
                }
            }
            Key::ArrowRight => {
                if let Some(ref mut edit) = state.text_edit {
                    edit.move_right();
                }
            }
            Key::Home => {
                if let Some(ref mut edit) = state.text_edit {
                    edit.move_home();
                }
            }
            Key::End => {
                if let Some(ref mut edit) = state.text_edit {
                    edit.move_end();
                }
            }
            Key::KeyA if modifiers.ctrl || modifiers.meta => {
                if let Some(ref mut edit) = state.text_edit {
                    edit.select_all();
                }
            }
            Key::ArrowUp | Key::ArrowDown => {
                let dir = if key == Key::ArrowUp { 1.0 } else { -1.0 };
                let Some(field) = state.text_edit.as_ref().map(|e| e.field) else {
                    return;
                };
                match field {
                    TextFieldId::PointP => {
                        let base = state
                            .text_edit
                            .as_ref()
                            .and_then(|e| parse_number(&e.draft))
                            .unwrap_or(state.p_x);
                        let next = quantize(base + dir * 0.01);
                        state.set_p(next, false);
                        if let Some(ref mut edit) = state.text_edit {
                            edit.set_draft(format_number(next));
                        }
                    }
                    TextFieldId::Scrub(param) => {
                        let base = state
                            .text_edit
                            .as_ref()
                            .and_then(|e| {
                                if param.is_scale() {
                                    parse_nonzero_number(&e.draft)
                                } else {
                                    parse_number(&e.draft)
                                }
                            })
                            .unwrap_or_else(|| state.transform.get(param));
                        let step = if modifiers.shift { 0.01 } else { 0.1 };
                        let next = nudged(base, param.is_scale(), dir * step);
                        state.set_param(param, next, false);
                        if let Some(ref mut edit) = state.text_edit {
                            edit.set_draft(format_number(next));
                        }
                    }
                }
            }
            _ => {}
        }
        return;
    }

    // Focused slider / tag / button keyboard controls.
    match state.focused {
        Some(ControlId::PointSlider) => {
            let step = if modifiers.shift { 1.0 } else { 0.1 };
            match key {
                Key::ArrowRight | Key::ArrowUp => state.set_p(quantize(state.p_x + step), false),
                Key::ArrowLeft | Key::ArrowDown => state.set_p(quantize(state.p_x - step), false),
                Key::Home => {
                    if let Some(ref grid) = state.layout.grid {
                        let cam = state.camera.state();
                        if let Some(r) =
                            compute_visible_range(grid.width, grid.height, cam.center, cam.scale)
                        {
                            let (lo, _) = slider_bounds(r.min_x, r.max_x);
                            state.set_p(lo, false);
                        }
                    }
                }
                Key::End => {
                    if let Some(ref grid) = state.layout.grid {
                        let cam = state.camera.state();
                        if let Some(r) =
                            compute_visible_range(grid.width, grid.height, cam.center, cam.scale)
                        {
                            let (_, hi) = slider_bounds(r.min_x, r.max_x);
                            state.set_p(hi, false);
                        }
                    }
                }
                Key::Enter => {
                    let start = state.p_x;
                    state.text_edit = Some(TextEditState::new(
                        TextFieldId::PointP,
                        format_number(start),
                        start,
                    ));
                    state.focused = Some(ControlId::PointPField);
                }
                _ => {}
            }
        }
        Some(ControlId::TransformTag(param) | ControlId::ScrubValue(param)) => match key {
            Key::ArrowRight | Key::ArrowUp => {
                let next = nudged(state.transform.get(param), param.is_scale(), 0.1);
                state.set_param(param, next, true);
            }
            Key::ArrowLeft | Key::ArrowDown => {
                let next = nudged(state.transform.get(param), param.is_scale(), -0.1);
                state.set_param(param, next, true);
            }
            Key::Enter => {
                let cur = state.transform.get(param);
                state.text_edit = Some(TextEditState::new(
                    TextFieldId::Scrub(param),
                    format_number(cur),
                    cur,
                ));
            }
            _ => {}
        },
        Some(ControlId::WelcomeCta) if matches!(key, Key::Enter | Key::Space) => {
            state.enter_viewer();
        }
        _ => {}
    }
}

/// Attempts to commit the active text field (or revert if `revert` is `true`).
/// Returns `true` when editing ended cleanly, or `false` when validation failed.
pub(crate) fn commit_or_revert_text_edit(state: &mut AppState, revert: bool) -> bool {
    let Some(edit) = state.text_edit.clone() else {
        return true;
    };
    if revert {
        match edit.field {
            TextFieldId::PointP => state.set_p(edit.start_value, true),
            TextFieldId::Scrub(param) => state.set_param(param, edit.start_value, true),
        }
        state.text_edit = None;
        state.cursor = CursorKind::Default;
        return true;
    }

    let parsed = match edit.field {
        TextFieldId::PointP => parse_number(&edit.draft),
        TextFieldId::Scrub(param) => {
            if param.is_scale() {
                parse_nonzero_number(&edit.draft)
            } else {
                parse_number(&edit.draft)
            }
        }
    };

    let Some(value) = parsed else {
        if let Some(ref mut active) = state.text_edit {
            active.invalid = true;
        }
        return false;
    };

    match edit.field {
        TextFieldId::PointP => {
            state.set_p(value, true);
            state.focused = Some(ControlId::PointSlider);
        }
        TextFieldId::Scrub(param) => {
            state.set_param(param, value, true);
            state.focused = Some(ControlId::ScrubValue(param));
        }
    }
    state.text_edit = None;
    state.cursor = CursorKind::Default;
    true
}

/// Computes in-view quantized slider bounds matching `PointSlider.tsx:58-59`.
pub(crate) fn slider_bounds(min_x: f64, max_x: f64) -> (f64, f64) {
    let lo = quantize(((min_x - 1e-9) / 0.01).ceil() * 0.01);
    let hi = quantize(((max_x + 1e-9) / 0.01).floor() * 0.01);
    (lo.min(hi), lo.max(hi))
}

pub(crate) fn update_slider_from_x(state: &mut AppState, x: f32) {
    let (Some(rect), Some(grid)) = (state.layout.slider_rect, state.layout.grid.as_ref()) else {
        return;
    };
    if rect.w <= SLIDER_MIN_WIDTH {
        return;
    }
    let cam = state.camera.state();
    let Some(range) = compute_visible_range(grid.width, grid.height, cam.center, cam.scale) else {
        return;
    };
    let span = range.max_x - range.min_x;
    if span <= 0.0 {
        return;
    }
    let t = f64::from(((x - rect.x - SLIDER_PAD) / (rect.w - SLIDER_MIN_WIDTH)).clamp(0.0, 1.0));
    let raw = range.min_x + t * span;
    let (lo, hi) = slider_bounds(range.min_x, range.max_x);
    let next = quantize(raw.clamp(lo, hi));
    state.set_p(next, false);
}

pub(crate) fn check_double_tap(
    state: &mut AppState,
    param: TransformParam,
    pos: [f64; 2],
    time_ms: f64,
) -> bool {
    state
        .tap_trackers
        .get_mut(param_index(param))
        .is_some_and(|tracker| tracker.tap(pos, time_ms))
}

pub(crate) fn reset_tap_tracker(state: &mut AppState, param: TransformParam) {
    if let Some(tracker) = state.tap_trackers.get_mut(param_index(param)) {
        tracker.reset();
    }
}
