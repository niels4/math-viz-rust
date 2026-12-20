//! Complete sans-IO event dispatch for pointers, touch/pinch, wheel, keyboard, text input, and hash sync.

use mv_math::{
    DEFAULT_CENTER, DEFAULT_SCALE, DRAG_THRESHOLD_PX, HitItem, HitShape, PointerId, PointerKind,
    Route, TransformParam, format_number, from_px, hit_test, quantize, scrub_mode, scrubbed,
};
use mv_text::TextEngine;

use crate::input_keys::{
    check_double_tap, commit_or_revert_text_edit, on_key_down, on_wheel, reset_tap_tracker,
    update_slider_from_x,
};
use crate::types::{ActiveDrag, ControlId, GITHUB_REPO_URL, TextEditState, TextFieldId};
use crate::{AppState, CursorKind, InputEvent, Modifiers, MouseButton, Viewport};

/// Dispatches one platform-independent [`InputEvent`] against `state`.
pub fn dispatch_event(
    state: &mut AppState,
    event: InputEvent,
    viewport: Viewport,
    _text: &mut TextEngine,
) {
    match event {
        InputEvent::SystemSchemeChanged(scheme) => {
            state.system_scheme = scheme;
        }
        InputEvent::ReducedMotionChanged(reduced) => {
            state.reduced_motion = reduced;
            if reduced {
                state.curve_transition = None;
                state.param_spring = None;
            }
        }
        InputEvent::HashChanged(hash) => {
            if !state.force_mobile {
                let parsed = mv_math::parse_hash(&hash);
                match parsed {
                    Route::Welcome => {
                        state.is_welcome = true;
                        state.settings_open = false;
                        state.about_open = false;
                    }
                    Route::FunctionViewer(q) => {
                        state.is_welcome = false;
                        state.apply_query(&q);
                    }
                }
            }
        }
        InputEvent::PointerDown {
            id,
            x,
            y,
            kind,
            button,
            modifiers,
            time_ms,
        } => {
            if button != MouseButton::Left {
                return;
            }
            on_pointer_down(state, id, x, y, kind, modifiers, time_ms, viewport);
        }
        InputEvent::PointerMove {
            id,
            x,
            y,
            kind,
            modifiers,
            time_ms,
        } => {
            on_pointer_move(state, id, x, y, kind, modifiers, time_ms, viewport);
        }
        InputEvent::PointerUp {
            id,
            x,
            y,
            kind: _,
            button,
            modifiers,
            time_ms,
        } => {
            if button != MouseButton::Left {
                return;
            }
            on_pointer_up(state, id, x, y, modifiers, time_ms);
        }
        InputEvent::PointerCancel { id, time_ms } => {
            on_pointer_cancel(state, id, time_ms);
        }
        InputEvent::PointerLeave => {
            state.hovered = None;
            state.param_touch.clear_hover();
            if state.active_drag.is_none() {
                state.q_x = None;
                state.cursor = CursorKind::Default;
            }
        }
        InputEvent::Wheel {
            x,
            y,
            dx: _,
            dy,
            line_mode,
            modifiers,
        } => {
            on_wheel(state, x, y, dy, line_mode, modifiers);
        }
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat: _,
        } => {
            on_key_down(state, key, modifiers);
        }
        InputEvent::KeyUp { .. } => {}
        InputEvent::TextInput { text } => {
            if let Some(ref mut edit) = state.text_edit {
                edit.insert_str(&text);
            }
        }
    }
    state.sync_text_input_rect();
}

#[expect(
    clippy::too_many_arguments,
    reason = "Direct event handler unpacking InputEvent::PointerDown fields"
)]
fn on_pointer_down(
    state: &mut AppState,
    id: PointerId,
    x: f32,
    y: f32,
    kind: PointerKind,
    modifiers: Modifiers,
    time_ms: f64,
    viewport: Viewport,
) {
    let _ = (modifiers, viewport);
    let hit = state
        .layout
        .hit_test_active(x, y, state.about_open, state.settings_open);

    // Ignore secondary non-pinch pointer presses while another drag is active so
    // scrub_modes / p_dragging / active_drag cannot leak or be overwritten.
    if let Some(ref drag) = state.active_drag {
        let same_pointer = active_drag_pointer_id(drag) == id;
        if !same_pointer {
            return;
        }
    }

    // About modal intercepts everything while open.
    if state.about_open {
        match hit.map(|h| h.id) {
            Some(ControlId::ModalClose | ControlId::ModalBackdrop) | None => {
                state.about_open = false;
            }
            Some(ControlId::ModalCard) => {}
            _ => {
                state.about_open = false;
            }
        }
        return;
    }

    // Settings menu dismissal when clicking outside popover and settings button.
    if state.settings_open {
        let inside_settings = matches!(
            hit.map(|h| h.id),
            Some(
                ControlId::SettingsPopover
                    | ControlId::AppearanceOption(_)
                    | ControlId::ThemeOption(_)
                    | ControlId::SettingsDevPages
                    | ControlId::SettingsButton
            )
        );
        if !inside_settings {
            state.settings_open = false;
        }
    }

    // Clicking outside an active text edit commits it.
    if let Some(active) = state.text_edit.clone() {
        let clicked_same = matches!(
            (active.field, hit.map(|h| h.id)),
            (TextFieldId::PointP, Some(ControlId::PointPField))
        ) || matches!(
            (active.field, hit.map(|h| h.id)),
            (TextFieldId::Scrub(p1), Some(ControlId::ScrubValue(p2))) if p1 == p2
        );
        if !clicked_same {
            commit_or_revert_text_edit(state, false);
        }
    }

    let Some(region) = hit else {
        state.focused = None;
        return;
    };

    match region.id {
        ControlId::WelcomeCta | ControlId::WelcomeHeroPlane => {
            state.enter_viewer();
        }
        ControlId::WelcomeDevPages => {
            state.about_open = true;
        }
        ControlId::HomeWordmark => {
            if !state.force_mobile {
                state.navigate(Route::Welcome);
            }
        }
        ControlId::GitHubButton => {
            state.pending_open_url = Some(GITHUB_REPO_URL.to_owned());
        }
        ControlId::SettingsButton => {
            state.settings_open = !state.settings_open;
        }
        ControlId::AppearanceOption(mode) => {
            state.prefs.appearance = mode;
        }
        ControlId::ThemeOption(theme) => {
            state.prefs.set_theme(theme, state.system_scheme);
        }
        ControlId::SettingsDevPages => {
            state.settings_open = false;
            state.about_open = true;
        }
        ControlId::ModalClose | ControlId::ModalBackdrop => {
            state.about_open = false;
        }
        ControlId::ModalCard | ControlId::SettingsPopover => {}
        ControlId::FuncOption(func) => {
            state.focused = Some(ControlId::FuncOption(func));
            state.set_function(func);
        }
        ControlId::EquationTerm(param) => {
            state.param_touch.set_hover(vec![param]);
        }
        ControlId::ResetAll => {
            state.reset_all_transforms();
        }
        ControlId::TransformFlip(param) => {
            state.flip_param(param);
        }
        ControlId::TransformReset(param) => {
            state.reset_param(param);
        }
        ControlId::ScrubValue(param) => {
            state.focused = Some(ControlId::ScrubValue(param));
            let already_editing = state
                .text_edit
                .as_ref()
                .is_some_and(|e| e.field == TextFieldId::Scrub(param));
            if already_editing {
                if check_double_tap(state, param, [f64::from(x), f64::from(y)], time_ms) {
                    state.text_edit = None;
                    state.reset_param(param);
                    state.cursor = CursorKind::EwResize;
                }
                return;
            }
            let from = state.transform.get(param);
            state.active_drag = Some(ActiveDrag::Scrub {
                pointer_id: id,
                param,
                start_x: x,
                start_y: y,
                from,
                dragging: false,
                kind,
            });
            state.cursor = CursorKind::EwResize;
        }
        ControlId::TransformTag(param) => {
            state.focused = Some(ControlId::TransformTag(param));
            let vertical = matches!(param, TransformParam::A | TransformParam::K);
            let from = state.transform.get(param);
            state.active_drag = Some(ActiveDrag::Tag {
                pointer_id: id,
                param,
                vertical,
                start_x: x,
                start_y: y,
                from,
                dragging: false,
            });
            state.cursor = if vertical {
                CursorKind::NsResize
            } else {
                CursorKind::EwResize
            };
        }
        ControlId::PointPField => {
            if !state
                .text_edit
                .as_ref()
                .is_some_and(|e| e.field == TextFieldId::PointP)
            {
                let start = state.p_x;
                state.text_edit = Some(TextEditState::new(
                    TextFieldId::PointP,
                    format_number(start),
                    start,
                ));
                state.focused = Some(ControlId::PointPField);
                state.cursor = CursorKind::Text;
            }
        }
        ControlId::PointSlider => {
            state.focused = Some(ControlId::PointSlider);
            state.active_drag = Some(ActiveDrag::Slider { pointer_id: id });
            state.p_dragging = true;
            update_slider_from_x(state, x);
        }
        ControlId::CameraReset => {
            state
                .camera
                .animate_to(DEFAULT_CENTER, DEFAULT_SCALE, state.reduced_motion);
            state.mark_hash_dirty(false);
        }
        ControlId::TransformRow(_) => {}
        ControlId::PlaneCanvas => {
            on_plane_pointer_down(state, id, x, y, kind, time_ms);
        }
    }
}

fn on_plane_pointer_down(
    state: &mut AppState,
    id: PointerId,
    x: f32,
    y: f32,
    kind: PointerKind,
    time_ms: f64,
) {
    let plane_rect = state.layout.plane_rect;
    let Some(grid) = state.layout.grid.clone() else {
        return;
    };
    let lx = f64::from(x - plane_rect.x);
    let ly = f64::from(y - plane_rect.y);

    // If a second finger lands while dragging a handle/marker, cancel handle drag and switch to pinch.
    if state.active_drag.is_some() {
        return;
    }

    let shown = state.shown_transform();
    let p_pt = mv_math::Point::new(state.p_x, shown.eval(state.func, state.p_x));
    let items = [
        HitItem {
            point: shown.shift_point(),
            shape: HitShape::Diamond,
            interactive: true,
        },
        HitItem {
            point: shown.unit_point(state.func),
            shape: HitShape::Square,
            interactive: true,
        },
        HitItem {
            point: p_pt,
            shape: HitShape::Marker,
            interactive: true,
        },
    ];

    if let Some(hit_idx) = hit_test(&grid, &items, [lx, ly], kind) {
        let math_pt = from_px(&grid, [lx, ly]);
        state.cursor = CursorKind::Grabbing;
        match hit_idx {
            0 => {
                // Shift diamond handle -> (h, k)
                state.active_drag = Some(ActiveDrag::ShiftHandle {
                    pointer_id: id,
                    grab: mv_math::Point::new(
                        state.transform.h - math_pt.x,
                        state.transform.k - math_pt.y,
                    ),
                });
                state.set_scrub_mode(TransformParam::H, Some(mv_math::ScrubMode::Coarse));
                state.set_scrub_mode(TransformParam::K, Some(mv_math::ScrubMode::Coarse));
                state.update_moved_tracker();
            }
            1 => {
                // Scale square handle -> (a, b)
                let real_unit = state.transform.unit_point(state.func);
                state.active_drag = Some(ActiveDrag::ScaleHandle {
                    pointer_id: id,
                    grab: mv_math::Point::new(real_unit.x - math_pt.x, real_unit.y - math_pt.y),
                });
                state.set_scrub_mode(TransformParam::A, Some(mv_math::ScrubMode::Coarse));
                state.set_scrub_mode(TransformParam::B, Some(mv_math::ScrubMode::Coarse));
                state.update_moved_tracker();
            }
            _ => {
                // Marker P
                state.active_drag = Some(ActiveDrag::MarkerP {
                    pointer_id: id,
                    grab_x: state.p_x - math_pt.x,
                });
                state.p_dragging = true;
            }
        }
        return;
    }

    // No handle or marker hit: pan/pinch the camera.
    state.camera.pointer_down(id, [lx, ly], time_ms);
    state.cursor = CursorKind::Grabbing;
}

#[expect(
    clippy::too_many_arguments,
    reason = "Direct event handler unpacking InputEvent::PointerMove fields"
)]
fn on_pointer_move(
    state: &mut AppState,
    id: PointerId,
    x: f32,
    y: f32,
    kind: PointerKind,
    modifiers: Modifiers,
    time_ms: f64,
    _viewport: Viewport,
) {
    // Handle active UI/handle drags first.
    if let Some(drag) = state.active_drag.clone() {
        match drag {
            ActiveDrag::Scrub {
                pointer_id,
                param,
                start_x,
                start_y,
                from,
                dragging,
                kind: dkind,
            } if pointer_id == id => {
                let dx = f64::from(x - start_x);
                if !dragging {
                    if dx.abs() < DRAG_THRESHOLD_PX {
                        return;
                    }
                    state.active_drag = Some(ActiveDrag::Scrub {
                        pointer_id,
                        param,
                        start_x,
                        start_y,
                        from,
                        dragging: true,
                        kind: dkind,
                    });
                }
                let mode = scrub_mode(modifiers.ctrl, modifiers.meta);
                state.set_scrub_mode(param, Some(mode));
                let next = scrubbed(from, dx, param.is_scale(), mode);
                state.set_param(param, next, false);
                state.cursor = CursorKind::EwResize;
                return;
            }
            ActiveDrag::Tag {
                pointer_id,
                param,
                vertical,
                start_x,
                start_y,
                from,
                dragging,
            } if pointer_id == id => {
                let along = if vertical {
                    f64::from(start_y - y)
                } else {
                    f64::from(x - start_x)
                };
                if !dragging {
                    if along.abs() < DRAG_THRESHOLD_PX {
                        return;
                    }
                    state.active_drag = Some(ActiveDrag::Tag {
                        pointer_id,
                        param,
                        vertical,
                        start_x,
                        start_y,
                        from,
                        dragging: true,
                    });
                }
                let mode = scrub_mode(modifiers.ctrl, modifiers.meta);
                state.set_scrub_mode(param, Some(mode));
                let next = scrubbed(from, along, param.is_scale(), mode);
                state.set_param(param, next, false);
                state.cursor = CursorKind::Grabbing;
                return;
            }
            ActiveDrag::Slider { pointer_id } if pointer_id == id => {
                update_slider_from_x(state, x);
                return;
            }
            ActiveDrag::ShiftHandle { pointer_id, grab } if pointer_id == id => {
                if let Some(grid) = state.layout.grid.clone() {
                    let pr = state.layout.plane_rect;
                    let pt = from_px(&grid, [f64::from(x - pr.x), f64::from(y - pr.y)]);
                    state.set_param(TransformParam::H, pt.x + grab.x, false);
                    state.set_param(TransformParam::K, pt.y + grab.y, false);
                }
                return;
            }
            ActiveDrag::ScaleHandle { pointer_id, grab } if pointer_id == id => {
                if let Some(grid) = state.layout.grid.clone() {
                    let pr = state.layout.plane_rect;
                    let pt = from_px(&grid, [f64::from(x - pr.x), f64::from(y - pr.y)]);
                    let u = state.func.unit_x();
                    let next_b = (pt.x + grab.x - state.transform.h) / u;
                    let next_a = (pt.y + grab.y - state.transform.k) / state.func.unit_y();
                    if next_b.is_finite() && next_b.abs() > 1e-4 {
                        state.set_param(TransformParam::B, next_b, false);
                    }
                    if next_a.is_finite() && next_a.abs() > 1e-4 {
                        state.set_param(TransformParam::A, next_a, false);
                    }
                }
                return;
            }
            ActiveDrag::MarkerP { pointer_id, grab_x } if pointer_id == id => {
                if let Some(grid) = state.layout.grid.clone() {
                    let pr = state.layout.plane_rect;
                    let pt = from_px(&grid, [f64::from(x - pr.x), f64::from(y - pr.y)]);
                    state.set_p(quantize(pt.x + grab_x), false);
                }
                return;
            }
            _ => {}
        }
    }

    // Active camera pan or 2-finger pinch.
    if state.camera.is_panning() {
        let pr = state.layout.plane_rect;
        state.camera.pointer_move(
            id,
            [f64::from(x - pr.x), f64::from(y - pr.y)],
            time_ms,
            [f64::from(pr.w), f64::from(pr.h)],
        );
        return;
    }

    // Hover tracking when no drag is active.
    let hit = state
        .layout
        .hit_test_active(x, y, state.about_open, state.settings_open);

    // Ignore secondary non-pinch pointer presses while another drag is active so
    // scrub_modes / p_dragging / active_drag cannot leak or be overwritten.
    if let Some(ref drag) = state.active_drag {
        let same_pointer = active_drag_pointer_id(drag) == id;
        if !same_pointer {
            return;
        }
    }
    state.hovered = hit.map(|h| h.id);
    state.cursor = hit.map_or(CursorKind::Default, |h| h.cursor);

    // Parameter hover highlights from equation terms, transform rows, or mobile tags.
    match hit.map(|h| h.id) {
        Some(
            ControlId::EquationTerm(p)
            | ControlId::TransformRow(p)
            | ControlId::TransformFlip(p)
            | ControlId::TransformReset(p)
            | ControlId::ScrubValue(p)
            | ControlId::TransformTag(p),
        ) => {
            state.param_touch.set_hover(vec![p]);
            state.q_x = None;
        }
        Some(ControlId::PlaneCanvas) => {
            if let Some(grid) = state.layout.grid.clone() {
                let pr = state.layout.plane_rect;
                let lx = f64::from(x - pr.x);
                let ly = f64::from(y - pr.y);
                let shown = state.shown_transform();
                let p_pt = mv_math::Point::new(state.p_x, shown.eval(state.func, state.p_x));
                let items = [
                    HitItem {
                        point: shown.shift_point(),
                        shape: HitShape::Diamond,
                        interactive: true,
                    },
                    HitItem {
                        point: shown.unit_point(state.func),
                        shape: HitShape::Square,
                        interactive: true,
                    },
                    HitItem {
                        point: p_pt,
                        shape: HitShape::Marker,
                        interactive: true,
                    },
                ];
                match hit_test(&grid, &items, [lx, ly], kind) {
                    Some(0) => {
                        state
                            .param_touch
                            .set_hover(vec![TransformParam::H, TransformParam::K]);
                        state.cursor = CursorKind::Grab;
                    }
                    Some(1) => {
                        state
                            .param_touch
                            .set_hover(vec![TransformParam::A, TransformParam::B]);
                        state.cursor = CursorKind::Grab;
                    }
                    Some(_) => {
                        state.param_touch.clear_hover();
                        state.cursor = CursorKind::Grab;
                    }
                    None => {
                        state.param_touch.clear_hover();
                        state.cursor = CursorKind::Grab;
                    }
                }
                if kind == PointerKind::Mouse {
                    let pt = from_px(&grid, [lx, ly]);
                    state.q_x = Some(quantize(pt.x));
                }
            }
        }
        _ => {
            state.param_touch.clear_hover();
            state.q_x = None;
        }
    }
}

fn on_pointer_up(
    state: &mut AppState,
    id: PointerId,
    x: f32,
    y: f32,
    modifiers: Modifiers,
    time_ms: f64,
) {
    if let Some(drag) = state.active_drag.take() {
        match drag {
            ActiveDrag::Scrub {
                pointer_id,
                param,
                start_x,
                from,
                dragging,
                ..
            } if pointer_id == id => {
                if dragging {
                    let mode = scrub_mode(modifiers.ctrl, modifiers.meta);
                    let next = scrubbed(from, f64::from(x - start_x), param.is_scale(), mode);
                    state.set_param(param, next, true);
                    state.set_scrub_mode(param, None);
                    state.update_moved_tracker();
                    reset_tap_tracker(state, param);
                } else if check_double_tap(state, param, [f64::from(x), f64::from(y)], time_ms) {
                    state.reset_param(param);
                } else {
                    // Single click without drag focuses inline text edit.
                    let cur = state.transform.get(param);
                    state.text_edit = Some(TextEditState::new(
                        TextFieldId::Scrub(param),
                        format_number(cur),
                        cur,
                    ));
                    state.focused = Some(ControlId::ScrubValue(param));
                    state.cursor = CursorKind::Text;
                }
                return;
            }
            ActiveDrag::Tag {
                pointer_id,
                param,
                vertical,
                start_x,
                start_y,
                from,
                dragging,
            } if pointer_id == id => {
                if dragging {
                    let along = if vertical {
                        f64::from(start_y - y)
                    } else {
                        f64::from(x - start_x)
                    };
                    let mode = scrub_mode(modifiers.ctrl, modifiers.meta);
                    let next = scrubbed(from, along, param.is_scale(), mode);
                    state.set_param(param, next, true);
                    state.set_scrub_mode(param, None);
                    state.update_moved_tracker();
                    reset_tap_tracker(state, param);
                } else if check_double_tap(state, param, [f64::from(x), f64::from(y)], time_ms) {
                    state.reset_param(param);
                }
                return;
            }
            ActiveDrag::Slider { pointer_id } if pointer_id == id => {
                state.p_dragging = false;
                state.mark_hash_dirty(true);
                return;
            }
            ActiveDrag::ShiftHandle { pointer_id, .. } if pointer_id == id => {
                state.set_scrub_mode(TransformParam::H, None);
                state.set_scrub_mode(TransformParam::K, None);
                state.update_moved_tracker();
                state.mark_hash_dirty(true);
                state.cursor = CursorKind::Grab;
                return;
            }
            ActiveDrag::ScaleHandle { pointer_id, .. } if pointer_id == id => {
                state.set_scrub_mode(TransformParam::A, None);
                state.set_scrub_mode(TransformParam::B, None);
                state.update_moved_tracker();
                state.mark_hash_dirty(true);
                state.cursor = CursorKind::Grab;
                return;
            }
            ActiveDrag::MarkerP { pointer_id, .. } if pointer_id == id => {
                state.p_dragging = false;
                state.mark_hash_dirty(true);
                state.cursor = CursorKind::Grab;
                return;
            }
            other => {
                state.active_drag = Some(other);
            }
        }
    }

    if state.camera.is_panning() {
        state.camera.pointer_up(id, time_ms);
        if !state.camera.is_panning() {
            state.mark_hash_dirty(false);
            state.cursor = CursorKind::Grab;
        }
    }
}

fn on_pointer_cancel(state: &mut AppState, id: PointerId, time_ms: f64) {
    if state
        .active_drag
        .as_ref()
        .is_some_and(|drag| active_drag_pointer_id(drag) == id)
    {
        state.active_drag = None;
        state.p_dragging = false;
        state.clear_scrub_modes();
        state.update_moved_tracker();
    }
    state.camera.pointer_up(id, time_ms);
}

const fn active_drag_pointer_id(drag: &ActiveDrag) -> PointerId {
    match drag {
        ActiveDrag::Scrub { pointer_id, .. }
        | ActiveDrag::Tag { pointer_id, .. }
        | ActiveDrag::Slider { pointer_id }
        | ActiveDrag::ShiftHandle { pointer_id, .. }
        | ActiveDrag::ScaleHandle { pointer_id, .. }
        | ActiveDrag::MarkerP { pointer_id, .. } => *pointer_id,
    }
}
