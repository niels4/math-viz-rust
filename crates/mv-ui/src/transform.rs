//! Desktop `Transform` card (`a`, `k`, divider, `b`, `h`, flip/reset buttons, `ScrubValue`).

use mv_draw::{
    Draw2d, FringeTessellator, IconCmd, Rect, SceneList, StrokeStyle, TextAlign, TextBaseline,
    TextCmd,
};
use mv_math::{TransformParam, format_number};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{
    CARD_GAP, CARD_PADDING_TOP, CARD_PADDING_X, CHIP_SIZE, IconId, RADIUS_CARD, SCRUB_VALUE_HEIGHT,
    SCRUB_VALUE_WIDTH, TRANSFORM_ROW_HEIGHT, ThemePalette,
};

use crate::points::any_transform_changed;
use crate::state_helpers::{is_param_changed, param_color, param_label};
use crate::types::{ControlId, HIT_LAYER_CONTROL, HIT_LAYER_UI, TextFieldId};
use crate::widgets::{draw_card, draw_chip, draw_focus_ring, draw_tooltip, flush_mesh, tint_alpha};
use crate::{AppState, CursorKind};

/// Renders the desktop `Transform` card and records `(row_rect, param)` when scrubbing so the
/// caller can draw the dropdown `Ruler` in `DrawLayer::Overlay`.
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer for the desktop Transform card"
)]
pub fn draw_transform_card(
    state: &mut AppState,
    rect: Rect,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    ruler_overlay: &mut Option<(Rect, TransformParam)>,
) {
    draw_card(tess, rect, palette.section, palette);
    flush_mesh(scene, tess);
    let inner_x = rect.x + CARD_PADDING_X;
    let inner_w = rect.w - 2.0 * CARD_PADDING_X;
    let mut cy = rect.y + CARD_PADDING_TOP;

    scene.push_text(TextCmd::new(
        "Transform",
        [inner_x, cy + 14.0],
        FontStyle::sans(17.0).with_weight(700.0),
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));

    if any_transform_changed(state) {
        let style = FontStyle::sans(13.0).with_weight(600.0);
        let label = "Reset all";
        let lw = te.measure_text(label, style);
        let btn_w = 4.0 + 13.0 + 5.0 + lw + 4.0;
        let btn = Rect::new(inner_x + inner_w - btn_w, cy + 4.0, btn_w, 22.0);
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
            Rect::new(btn.x + 4.0, btn.y + 4.5, 13.0, 13.0),
            fg,
        ));
        scene.push_text(TextCmd::new(
            label,
            [btn.right() - 4.0, btn.y + 11.0],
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
    }
    cy += 28.0 + CARD_GAP;

    let rows = [
        TransformParam::A,
        TransformParam::K,
        TransformParam::B,
        TransformParam::H,
    ];
    for (idx, param) in rows.into_iter().enumerate() {
        if idx == 2 {
            // 1px horizontal divider between vertical (a, k) and horizontal (b, h).
            let div_y = cy + 8.0;
            tess.stroke_line(
                [inner_x + 8.0, div_y],
                [inner_x + inner_w - 8.0, div_y],
                &StrokeStyle::solid(palette.background_muted, 1.0),
            );
            flush_mesh(scene, tess);
            cy += 17.0;
        }
        let row_rect = Rect::new(inner_x, cy, inner_w, TRANSFORM_ROW_HEIGHT);
        draw_transform_row(state, row_rect, param, palette, te, scene, tess);
        if state.scrub_mode_of(param).is_some() {
            *ruler_overlay = Some((row_rect, param));
        }
        cy += TRANSFORM_ROW_HEIGHT;
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer for one desktop TransformRow"
)]
fn draw_transform_row(
    state: &mut AppState,
    rect: Rect,
    param: TransformParam,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    let ink = param_color(param, palette);
    let lit = state.is_param_lit(param);
    let scrub_mode = state.scrub_mode_of(param);
    let value = state.transform.get(param);
    let changed = is_param_changed(state.transform, param);

    if lit {
        tess.fill_round_rect(rect, RADIUS_CARD, tint_alpha(ink, 0.18));
        flush_mesh(scene, tess);
    }
    state.layout.push_hit(
        rect,
        ControlId::TransformRow(param),
        CursorKind::Default,
        HIT_LAYER_UI,
    );

    let cy = rect.y + 0.5 * rect.h;
    let chip_rect = Rect::new(rect.x + 8.0, cy - 0.5 * CHIP_SIZE, CHIP_SIZE, CHIP_SIZE);
    draw_chip(
        scene,
        tess,
        chip_rect,
        param.as_str(),
        ink,
        palette.background,
        19.0,
        RADIUS_CARD,
    );

    // Label (`y scale`, `y shift`, `x scale`, `x shift`).
    scene.push_text(TextCmd::new(
        param_label(param),
        [chip_rect.right() + 12.0, cy],
        FontStyle::sans(15.0).with_weight(600.0),
        if lit {
            palette.foreground
        } else {
            palette.foreground_muted
        },
        TextAlign::Left,
        TextBaseline::Middle,
    ));

    // Right side: ScrubValue (107x32) | reset slot (24x24) | optional Flip button (24x24).
    let scrub_rect = Rect::new(
        rect.right() - 6.0 - SCRUB_VALUE_WIDTH,
        cy - 0.5 * SCRUB_VALUE_HEIGHT,
        SCRUB_VALUE_WIDTH,
        SCRUB_VALUE_HEIGHT,
    );
    state.layout.set_scrub_rect(param, scrub_rect);

    let reset_rect = Rect::new(scrub_rect.x - 12.0 - 24.0, cy - 12.0, 24.0, 24.0);
    if changed && scrub_mode.is_none() {
        let hovered = state.hovered == Some(ControlId::TransformReset(param));
        if hovered {
            tess.fill_round_rect(reset_rect, RADIUS_CARD, palette.secondary);
        }
        flush_mesh(scene, tess);
        scene.push_icon(IconCmd::new(
            IconId::Reset,
            Rect::new(reset_rect.x + 4.0, reset_rect.y + 4.0, 16.0, 16.0),
            if hovered {
                palette.foreground
            } else {
                palette.foreground_muted
            },
        ));
        state.layout.push_hit(
            reset_rect,
            ControlId::TransformReset(param),
            CursorKind::Pointer,
            HIT_LAYER_CONTROL,
        );
    }

    if param.is_scale() {
        let flip_rect = Rect::new(reset_rect.x - 12.0 - 24.0, cy - 12.0, 24.0, 24.0);
        let pressed = value < 0.0;
        let hovered = state.hovered == Some(ControlId::TransformFlip(param));
        let bg = if pressed {
            ink
        } else if hovered {
            palette.secondary
        } else {
            palette.background_muted
        };
        tess.fill_round_rect(flip_rect, RADIUS_CARD, bg);
        if state.focused == Some(ControlId::TransformFlip(param)) {
            draw_focus_ring(tess, flip_rect, RADIUS_CARD, palette.primary);
        }
        flush_mesh(scene, tess);
        let icon = if param == TransformParam::A {
            IconId::FlipVertical
        } else {
            IconId::FlipHorizontal
        };
        scene.push_icon(IconCmd::new(
            icon,
            Rect::new(flip_rect.x + 5.0, flip_rect.y + 5.0, 14.0, 14.0),
            if pressed { palette.background } else { ink },
        ));
        state.layout.push_hit(
            flip_rect,
            ControlId::TransformFlip(param),
            CursorKind::Pointer,
            HIT_LAYER_CONTROL,
        );
    }

    // ScrubValue box.
    let active_edit = state
        .text_edit
        .as_ref()
        .filter(|e| e.field == TextFieldId::Scrub(param))
        .cloned();
    let is_snap = matches!(scrub_mode, Some(mv_math::ScrubMode::Snap));
    let bg = if scrub_mode.is_some() {
        tint_alpha(ink, 0.18)
    } else {
        palette.background_muted
    };
    let border = if let Some(ref e) = active_edit
        && e.invalid
    {
        palette.destructive
    } else if is_snap {
        palette.warning
    } else {
        ink
    };
    let border_w = if lit || scrub_mode.is_some() || active_edit.is_some() {
        2.0
    } else {
        1.5
    };
    tess.fill_round_rect(scrub_rect, RADIUS_CARD, bg);
    tess.stroke_round_rect(
        scrub_rect.inset(0.5 * border_w),
        (RADIUS_CARD - 0.5 * border_w).max(0.0),
        &StrokeStyle::solid(border, border_w),
    );
    if state.focused == Some(ControlId::ScrubValue(param)) && active_edit.is_none() {
        draw_focus_ring(tess, scrub_rect, RADIUS_CARD, palette.primary);
    }

    // Chevrons.
    let chev_color = if active_edit.is_some() { ink } else { border };
    flush_mesh(scene, tess);
    scene.push_icon(IconCmd::new(
        IconId::ChevronLeft,
        Rect::new(scrub_rect.x + 9.0, cy - 6.0, 6.0, 12.0),
        chev_color,
    ));
    scene.push_icon(IconCmd::new(
        IconId::ChevronRight,
        Rect::new(scrub_rect.right() - 15.0, cy - 6.0, 6.0, 12.0),
        chev_color,
    ));

    // Value or text-edit draft.
    let num_style = FontStyle::mono(17.0)
        .with_weight(500.0)
        .with_tabular_nums(true);
    let display = active_edit
        .as_ref()
        .map_or_else(|| format_number(value), |e| e.draft.clone());
    let text_color = if active_edit.is_some() {
        palette.foreground
    } else {
        ink
    };
    let text_right = scrub_rect.right() - 21.0;
    let text_w = te.measure_text(&display, num_style);
    if let Some(ref edit) = active_edit {
        if edit.select_all && !edit.draft.is_empty() {
            let sel_w = text_w.min(scrub_rect.w - 40.0);
            tess.fill_rect(
                Rect::new(
                    text_right - sel_w,
                    scrub_rect.y + 5.0,
                    sel_w,
                    scrub_rect.h - 10.0,
                ),
                tint_alpha(palette.primary, 0.28),
            );
        } else {
            let pre: String = edit.draft.chars().take(edit.cursor).collect();
            let pre_w = te.measure_text(&pre, num_style);
            let caret_x = (text_right - text_w + pre_w).clamp(scrub_rect.x + 19.0, text_right);
            tess.stroke_line(
                [caret_x, scrub_rect.y + 6.0],
                [caret_x, scrub_rect.bottom() - 6.0],
                &StrokeStyle::solid(palette.foreground, 1.5),
            );
        }
        flush_mesh(scene, tess);
    }
    scene.push_text(TextCmd::new(
        display,
        [text_right, cy],
        num_style,
        text_color,
        TextAlign::Right,
        TextBaseline::Middle,
    ));

    state.layout.push_hit(
        scrub_rect,
        ControlId::ScrubValue(param),
        if active_edit.is_some() {
            CursorKind::Text
        } else {
            CursorKind::EwResize
        },
        HIT_LAYER_CONTROL,
    );

    // Tooltip when editing (error restores start_value) or hovered (not scrubbing).
    if let Some(ref edit) = active_edit {
        let msg = if edit.invalid {
            format!(
                "Type a number · Esc puts back {}",
                format_number(edit.start_value)
            )
        } else {
            "Enter apply · Esc cancel · nudge 0.1".to_owned()
        };
        draw_tooltip(
            scene,
            tess,
            te,
            &msg,
            scrub_rect.right(),
            scrub_rect.bottom() + 4.0,
            true,
            edit.invalid,
            palette,
        );
    } else if scrub_mode.is_none() && state.hovered == Some(ControlId::ScrubValue(param)) {
        let msg = format!(
            "Drag sideways · double-click: back to {}",
            if param.is_scale() { "1" } else { "0" }
        );
        draw_tooltip(
            scene,
            tess,
            te,
            &msg,
            scrub_rect.right(),
            scrub_rect.bottom() + 4.0,
            true,
            false,
            palette,
        );
    }
}
