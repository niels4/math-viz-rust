//! Shared `Points` card widgets (`PRow`, `QRow`, `PointReadout`, `XField`, `PointSlider`).

use mv_draw::{
    Draw2d, FringeTessellator, IconCmd, LineCap, Rect, SceneList, StrokeStyle, TextAlign,
    TextBaseline, TextCmd,
};
use mv_math::{
    NumberParts, VisibleRange, format_change, format_number, number_parts, readout_slots,
};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{IconId, RADIUS_CARD, ThemePalette};

use crate::state_helpers::{is_param_changed, off_side};
use crate::types::{ControlId, HIT_LAYER_CONTROL, TextFieldId};
use crate::widgets::{
    draw_focus_ring, draw_off_arrow, draw_point_mark, draw_tooltip, f64_to_f32, flush_mesh,
    tint_alpha,
};
use crate::{AppState, CursorKind};

/// Slider geometry constants matching `PointSlider.tsx`.
pub const SLIDER_PAD: f32 = 9.0;
pub const SLIDER_MIN_WIDTH: f32 = SLIDER_PAD * 2.0;

/// Returns `true` if any transform parameter differs from identity.
#[must_use]
pub fn any_transform_changed(state: &AppState) -> bool {
    mv_math::TransformParam::ALL
        .into_iter()
        .any(|p| is_param_changed(state.transform, p))
}

/// Renders the `P` row (`desktop` includes `PointReadout` + editable `XField`; `mobile` includes compact `"Reset all"`).
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer for PRow shared between desktop and mobile"
)]
pub fn draw_p_row(
    state: &mut AppState,
    rect: Rect,
    mobile: bool,
    range: Option<VisibleRange>,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    let head = Rect::new(rect.x, rect.y, rect.w, 30.0);
    let slider_rect = Rect::new(rect.x, rect.y + 36.0, rect.w, 20.0);

    let p_x = state.p_x;
    let p_y = state.transform.eval(state.func, p_x);
    let side = off_side(mv_math::Point::new(p_x, p_y), range);

    // Bullseye mark + italic P.
    let mut cx = head.x + 9.0;
    let cy = head.y + 15.0;
    draw_point_mark(tess, cx, cy, false, false, palette);
    flush_mesh(scene, tess);
    cx += 17.0;
    scene.push_text(TextCmd::new(
        "P",
        [cx, cy],
        FontStyle::math(20.0).with_italic(true).with_weight(400.0),
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    cx += te.measure_text(
        "P",
        FontStyle::math(20.0).with_italic(true).with_weight(400.0),
    ) + 8.0;

    // Off-view warning directional arrow.
    if let Some(off) = side {
        draw_off_arrow(tess, cx + 5.0, cy, off, palette.warning);
        cx += 18.0;
    }

    // Reserve right edge for PointReadout (desktop) or compact Reset all (mobile).
    let right_reserved = if mobile {
        if any_transform_changed(state) {
            draw_compact_reset_all(state, head, palette, te, scene, tess) + 8.0
        } else {
            0.0
        }
    } else {
        draw_point_readout(
            state,
            head,
            Some(p_x),
            Some(p_y),
            range,
            true,
            palette,
            te,
            scene,
            tess,
        ) + 6.0
    };

    // Role / moved badge inside remaining slot.
    let slot_right = (head.right() - right_reserved).max(cx);
    if let Some(delta) = state.moved_tracker.delta {
        let label_s = FontStyle::sans(13.0).with_weight(600.0);
        let val_s = FontStyle::mono(14.0)
            .with_weight(500.0)
            .with_tabular_nums(true);
        let delta_str = format_change(delta);
        let badge_w = 8.0
            + te.measure_text("moved", label_s)
            + 6.0
            + te.measure_text(&delta_str, val_s)
            + 8.0;
        if cx + badge_w <= slot_right {
            let badge = Rect::new(cx, cy - 12.0, badge_w, 24.0);
            tess.fill_round_rect(badge, 6.0, tint_alpha(palette.primary, 0.26));
            tess.stroke_round_rect(
                badge.inset(0.5),
                5.5,
                &StrokeStyle::solid(palette.primary, 1.0),
            );
            flush_mesh(scene, tess);
            scene.push_text(TextCmd::new(
                "moved",
                [badge.x + 8.0, cy],
                label_s,
                palette.foreground,
                TextAlign::Left,
                TextBaseline::Middle,
            ));
            scene.push_text(TextCmd::new(
                delta_str,
                [badge.right() - 8.0, cy],
                val_s,
                palette.foreground,
                TextAlign::Right,
                TextBaseline::Middle,
            ));
            cx += badge_w + 8.0;
        }
    }

    let role_text = side.map_or("pinned", crate::types::OffSide::label);
    let role_style = FontStyle::sans(13.0).with_weight(500.0);
    let role_color = if side.is_some() {
        palette.foreground
    } else {
        palette.foreground_muted
    };
    if cx + te.measure_text(role_text, role_style) <= slot_right + 2.0 {
        scene.push_text(TextCmd::new(
            role_text,
            [cx, cy],
            role_style,
            role_color,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
    }

    // PointSlider below head row.
    draw_point_slider(state, slider_rect, range, palette, te, scene, tess);

    // Inline XField editing helper tip (desktop only).
    if !mobile
        && let Some(ref edit) = state.text_edit
        && edit.field == TextFieldId::PointP
    {
        let clean_tip = if edit.invalid {
            format!(
                "Type a number such as 1.5 · Esc puts back {}",
                format_number(edit.start_value)
            )
        } else {
            "Enter apply · nudge 0.01".to_owned()
        };
        draw_tooltip(
            scene,
            tess,
            te,
            &clean_tip,
            head.right(),
            head.bottom() + 4.0,
            true,
            edit.invalid,
            palette,
        );
    }
}

/// Renders the `Q` row (ring mark, italic `Q`, status text, `PointReadout`).
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer for QRow"
)]
pub fn draw_q_row(
    state: &mut AppState,
    rect: Rect,
    range: Option<VisibleRange>,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    let head = Rect::new(rect.x, rect.y, rect.w, 30.0);
    let mut cx = head.x + 9.0;
    let cy = head.y + 15.0;
    draw_point_mark(tess, cx, cy, true, false, palette);
    flush_mesh(scene, tess);
    cx += 17.0;
    let q_style = FontStyle::math(20.0).with_italic(true).with_weight(400.0);
    scene.push_text(TextCmd::new(
        "Q",
        [cx, cy],
        q_style,
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    cx += te.measure_text("Q", q_style) + 8.0;

    let q_x = state.q_x;
    let q_y = q_x.map(|qx| state.transform.eval(state.func, qx));
    let right_w = draw_point_readout(
        state, head, q_x, q_y, range, false, palette, te, scene, tess,
    );
    let role_text = if q_x.is_some() {
        "follows your pointer"
    } else {
        "point at the plane"
    };
    let role_style = FontStyle::sans(13.0).with_weight(500.0);
    let available = head.right() - right_w - 6.0 - cx;
    if te.measure_text(role_text, role_style) <= available + 2.0 {
        scene.push_text(TextCmd::new(
            role_text,
            [cx, cy],
            role_style,
            palette.foreground_muted,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
    }
}

fn draw_compact_reset_all(
    state: &mut AppState,
    head: Rect,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) -> f32 {
    let style = FontStyle::sans(13.0).with_weight(600.0);
    let label = "Reset all";
    let lw = te.measure_text(label, style);
    let icon_s = 13.0_f32;
    let btn_w = 4.0 + icon_s + 5.0 + lw + 4.0;
    let btn = Rect::new(head.right() - btn_w, head.y + 4.0, btn_w, 22.0);
    let hovered = state.hovered == Some(ControlId::ResetAll);
    if hovered {
        tess.fill_round_rect(btn, RADIUS_CARD, palette.secondary);
    }
    flush_mesh(scene, tess);
    let fg = if hovered {
        palette.foreground
    } else {
        palette.foreground_muted
    };
    scene.push_icon(IconCmd::new(
        IconId::Reset,
        Rect::new(btn.x + 4.0, btn.y + 0.5 * (btn.h - icon_s), icon_s, icon_s),
        fg,
    ));
    scene.push_text(TextCmd::new(
        label,
        [btn.right() - 4.0, btn.y + 0.5 * btn.h],
        style,
        fg,
        TextAlign::Right,
        TextBaseline::Middle,
    ));
    state.layout.push_hit(
        btn,
        ControlId::ResetAll,
        CursorKind::Pointer,
        HIT_LAYER_CONTROL,
    );
    btn_w
}

/// Renders `f(x) = y` / `f(x) ≈ m×10^e` right-aligned inside `head`, returning total width used.
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer for both PRow (with editable XField) and QRow"
)]
fn draw_point_readout(
    state: &mut AppState,
    head: Rect,
    x_opt: Option<f64>,
    y_opt: Option<f64>,
    range: Option<VisibleRange>,
    editable_x: bool,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) -> f32 {
    let empty = x_opt.is_none() || y_opt.is_none();
    let base_color = if empty {
        palette.foreground_muted
    } else {
        palette.foreground
    };
    let math_s = FontStyle::math(20.0).with_weight(400.0);
    let math_italic = FontStyle::math(20.0).with_italic(true).with_weight(400.0);
    let num_s = FontStyle::mono(18.0)
        .with_weight(500.0)
        .with_tabular_nums(true);
    let exp_s = FontStyle::mono(11.0)
        .with_weight(500.0)
        .with_tabular_nums(true);
    let ch_w = te.measure_text("0", num_s).max(10.0);
    let slots = readout_slots(range);
    let cy = head.y + 15.0;
    let baseline = cy + 6.5;

    let parts = y_opt.map(number_parts);
    let exact = parts.as_ref().is_none_or(|p| match p {
        NumberParts::Fixed { exact, .. } | NumberParts::Sci { exact, .. } => *exact,
    });
    let rel = if exact { " = " } else { " ≈ " };

    // Measure Y display right-to-left.
    let y_w = match &parts {
        None => ch_w,
        Some(NumberParts::Fixed { text, .. }) => {
            let slot_chars = slots.map_or(0, |s| s.y);
            let slot_w = crate::widgets::usize_to_f32(slot_chars) * ch_w;
            te.measure_text(text, num_s).max(slot_w)
        }
        Some(NumberParts::Sci {
            mantissa, exponent, ..
        }) => {
            let base = format!("{mantissa}×10");
            te.measure_text(&base, num_s) + te.measure_text(exponent, exp_s)
        }
    };

    let rel_w = te.measure_text(rel, math_s);
    let close_w = te.measure_text(")", math_s);

    // X field or formatted X text.
    let active_edit = if editable_x {
        state
            .text_edit
            .as_ref()
            .filter(|e| e.field == TextFieldId::PointP)
            .cloned()
    } else {
        None
    };
    let x_text = match (&active_edit, x_opt) {
        (Some(edit), _) => edit.draft.clone(),
        (None, Some(x)) => format_number(x),
        (None, None) => "–".to_owned(),
    };
    let x_text_w = te.measure_text(&x_text, num_s);
    let x_min_w = if empty {
        ch_w
    } else {
        slots.map_or(0.0, |s| crate::widgets::usize_to_f32(s.x) * ch_w)
    };
    let x_box_w = if editable_x {
        (x_text_w + 10.0).max(x_min_w + 8.0)
    } else {
        x_text_w.max(x_min_w)
    };
    let open_w = te.measure_text("f(", math_italic);
    let total_w = open_w + x_box_w + close_w + rel_w + y_w;

    let mut rx = head.right();

    // Draw Y on shared alphabetic baseline so STIX Two Text and Roboto Mono align.
    match &parts {
        None => {
            scene.push_text(TextCmd::new(
                "–",
                [rx, baseline],
                num_s,
                base_color,
                TextAlign::Right,
                TextBaseline::Alphabetic,
            ));
        }
        Some(NumberParts::Fixed { text, .. }) => {
            scene.push_text(TextCmd::new(
                text.clone(),
                [rx, baseline],
                num_s,
                base_color,
                TextAlign::Right,
                TextBaseline::Alphabetic,
            ));
        }
        Some(NumberParts::Sci {
            mantissa, exponent, ..
        }) => {
            let exp_w = te.measure_text(exponent, exp_s);
            scene.push_text(TextCmd::new(
                exponent.clone(),
                [rx, baseline - 7.0],
                exp_s,
                base_color,
                TextAlign::Right,
                TextBaseline::Alphabetic,
            ));
            scene.push_text(TextCmd::new(
                format!("{mantissa}×10"),
                [rx - exp_w, baseline],
                num_s,
                base_color,
                TextAlign::Right,
                TextBaseline::Alphabetic,
            ));
        }
    }
    rx -= y_w;

    // Relation ` = ` or ` ≈ `.
    scene.push_text(TextCmd::new(
        rel,
        [rx, baseline],
        math_s,
        base_color,
        TextAlign::Right,
        TextBaseline::Alphabetic,
    ));
    rx -= rel_w;

    // Closing `)`.
    scene.push_text(TextCmd::new(
        ")",
        [rx, baseline],
        math_s,
        base_color,
        TextAlign::Right,
        TextBaseline::Alphabetic,
    ));
    rx -= close_w;

    // X value (editable XField on P).
    let x_rect = Rect::new(rx - x_box_w, cy - 12.0, x_box_w, 24.0);
    if editable_x {
        state.layout.p_field_rect = Some(x_rect);
        if let Some(ref edit) = active_edit {
            let border = if edit.invalid {
                palette.destructive
            } else {
                palette.primary
            };
            tess.fill_round_rect(x_rect, RADIUS_CARD, palette.card);
            tess.stroke_round_rect(
                x_rect.inset(0.5),
                RADIUS_CARD - 0.5,
                &StrokeStyle::solid(border, 1.5),
            );
            if edit.select_all && !edit.draft.is_empty() {
                let sel_w = x_text_w.min(x_rect.w - 6.0);
                tess.fill_rect(
                    Rect::new(
                        x_rect.right() - 4.0 - sel_w,
                        x_rect.y + 3.0,
                        sel_w,
                        x_rect.h - 6.0,
                    ),
                    tint_alpha(palette.primary, 0.28),
                );
            } else {
                let prefix: String = edit.draft.chars().take(edit.cursor).collect();
                let pre_w = te.measure_text(&prefix, num_s);
                let caret_x = (x_rect.right() - 4.0 - x_text_w + pre_w)
                    .clamp(x_rect.x + 2.0, x_rect.right() - 2.0);
                tess.stroke_line(
                    [caret_x, x_rect.y + 4.0],
                    [caret_x, x_rect.bottom() - 4.0],
                    &StrokeStyle::solid(palette.foreground, 1.5),
                );
            }
            flush_mesh(scene, tess);
        } else if state.hovered == Some(ControlId::PointPField) {
            tess.fill_round_rect(x_rect, RADIUS_CARD, palette.secondary);
            flush_mesh(scene, tess);
        }
        state.layout.push_hit(
            x_rect,
            ControlId::PointPField,
            CursorKind::Text,
            HIT_LAYER_CONTROL,
        );
    }

    let x_draw_x = if editable_x { x_rect.right() - 4.0 } else { rx };
    scene.push_text(TextCmd::new(
        x_text,
        [x_draw_x, baseline],
        num_s,
        base_color,
        TextAlign::Right,
        TextBaseline::Alphabetic,
    ));
    rx -= x_box_w;

    // Opening `f(`.
    scene.push_text(TextCmd::new(
        "(",
        [rx, baseline],
        math_s,
        base_color,
        TextAlign::Right,
        TextBaseline::Alphabetic,
    ));
    let paren_w = te.measure_text("(", math_s);
    scene.push_text(TextCmd::new(
        "f",
        [rx - paren_w, baseline],
        math_italic,
        base_color,
        TextAlign::Right,
        TextBaseline::Alphabetic,
    ));

    total_w
}

/// Renders the `PointSlider` track, zero tick, bullseye thumb, and floating `x = ...` tip.
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer for PointSlider track, thumb, and tip"
)]
fn draw_point_slider(
    state: &mut AppState,
    rect: Rect,
    range: Option<VisibleRange>,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    state.layout.slider_rect = Some(rect);
    state.layout.push_hit(
        rect,
        ControlId::PointSlider,
        CursorKind::Pointer,
        HIT_LAYER_CONTROL,
    );

    let track_y = rect.y + 10.0;
    let width = rect.w;
    if width <= SLIDER_MIN_WIDTH {
        return;
    }

    let line_style = StrokeStyle::solid(palette.foreground_muted, 2.0).with_cap(LineCap::Butt);
    tess.stroke_line(
        [rect.x + SLIDER_PAD, track_y],
        [rect.right() - SLIDER_PAD, track_y],
        &line_style,
    );

    let value = state.p_x;
    let (thumb_x, parked_left, parked_right) = if let Some(r) = range
        && r.max_x > r.min_x
    {
        let span = r.max_x - r.min_x;
        let run = f64::from(width - SLIDER_MIN_WIDTH);
        if r.min_x <= 0.0 && r.max_x >= 0.0 {
            let zx = rect.x + SLIDER_PAD + f64_to_f32((-r.min_x / span) * run);
            tess.stroke_line(
                [zx, rect.y + 5.0],
                [zx, rect.y + 15.0],
                &StrokeStyle::solid(palette.foreground_muted, 1.5),
            );
        }
        let clamped = value.clamp(r.min_x, r.max_x);
        let tx = rect.x + SLIDER_PAD + f64_to_f32(((clamped - r.min_x) / span) * run);
        (tx, value < r.min_x, value > r.max_x)
    } else {
        (rect.x + SLIDER_PAD, false, false)
    };

    let parked = parked_left || parked_right;
    let focused = state.focused == Some(ControlId::PointSlider);
    let hovered = state.hovered == Some(ControlId::PointSlider);
    let dragging = state.p_dragging;

    if dragging {
        tess.fill_circle(thumb_x, track_y, 17.0, tint_alpha(palette.primary, 0.26));
    } else if focused {
        draw_focus_ring(
            tess,
            Rect::new(thumb_x - 9.0, track_y - 9.0, 18.0, 18.0),
            9.0,
            palette.primary,
        );
    }
    draw_point_mark(tess, thumb_x, track_y, false, parked, palette);

    // Floating tip `x = <value>` while hovered, focused, or dragging.
    if hovered || focused || dragging {
        let var_s = FontStyle::math(14.0).with_italic(true).with_weight(400.0);
        let val_s = FontStyle::mono(13.0)
            .with_weight(500.0)
            .with_tabular_nums(true);
        let val_str = format!("= {}", format_number(value));
        let arrow_w = if parked { 11.0 } else { 0.0 };
        let tip_w =
            14.0 + te.measure_text("x", var_s) + 4.0 + te.measure_text(&val_str, val_s) + arrow_w;
        let tip_h = 22.0_f32;
        let tip_x = (thumb_x - 0.5 * tip_w).clamp(rect.x, (rect.right() - tip_w).max(rect.x));
        let tip_rect = Rect::new(tip_x, rect.y - tip_h - 4.0, tip_w, tip_h);
        tess.fill_round_rect(tip_rect, 5.0, palette.foreground);

        let mut tx = tip_rect.x + 7.0;
        let ty = tip_rect.y + 0.5 * tip_h;
        if parked_left {
            tess.fill_triangle(
                [tx + 7.0, ty - 5.0],
                [tx + 7.0, ty + 5.0],
                [tx, ty],
                palette.background,
            );
            tx += 11.0;
        }
        flush_mesh(scene, tess);
        scene.push_text(TextCmd::new(
            "x",
            [tx, ty],
            var_s,
            palette.background,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
        tx += te.measure_text("x", var_s) + 4.0;
        scene.push_text(TextCmd::new(
            val_str,
            [tx, ty],
            val_s,
            palette.background,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
        if parked_right {
            let ax = tip_rect.right() - 14.0;
            tess.fill_triangle(
                [ax, ty - 5.0],
                [ax + 7.0, ty],
                [ax, ty + 5.0],
                palette.background,
            );
        }
        flush_mesh(scene, tess);
    }
}
