//! Mobile Portrait & Mobile Landscape `FunctionViewer` layouts and on-plane `TransformTags`.

use mv_draw::{
    Draw2d, DrawLayer, FringeTessellator, IconCmd, Rect, SceneList, StrokeStyle, TextAlign,
    TextBaseline, TextCmd,
};
use mv_math::{LABEL_MARGIN, TransformParam, compute_visible_range, format_number, layout_grid};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{
    CARD_PADDING_BOTTOM, CARD_PADDING_TOP, FUNCTION_READOUT_MIN_HEIGHT, ICON_BUTTON_SIZE, IconId,
    MOBILE_LANDSCAPE_SIDEBAR_WIDTH, MOBILE_TAG_WIDTH, RADIUS_CARD, TOPBAR_HEIGHT, ThemePalette,
};

use crate::state_helpers::param_color;
use crate::types::{ControlId, HIT_LAYER_CONTROL, HIT_LAYER_OVERLAY};
use crate::viewer::{
    draw_function_card, draw_plane_card, draw_points_card, draw_round_icon_button,
};
use crate::widgets::{
    draw_chip, draw_focus_ring, draw_shadow_only, draw_tape, flush_mesh, usize_to_f32,
};
use crate::{AppState, CursorKind, Viewport};

/// Renders `FunctionViewer` in Mobile Portrait or Mobile Landscape layout,
/// padded by `viewport.safe_area` insets while filling the entire window with `palette.background`.
pub fn render_viewer_mobile(
    state: &mut AppState,
    viewport: Viewport,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
) {
    let w = viewport.width.max(1.0);
    let h = viewport.height.max(1.0);
    let sa = viewport.safe_area;
    let safe_x = sa.left.max(0.0);
    let safe_y = sa.top.max(0.0);
    let safe_w = (w - sa.left.max(0.0) - sa.right.max(0.0)).max(1.0);
    let safe_h = (h - sa.top.max(0.0) - sa.bottom.max(0.0)).max(1.0);
    let content = Rect::new(safe_x, safe_y, safe_w, safe_h);

    let portrait = state.is_portrait(viewport);

    // Fill full window (including notch/home-indicator safe areas) with background.
    let mut tess = FringeTessellator::new();
    scene.push_layer(DrawLayer::Background);
    tess.fill_rect(Rect::new(0.0, 0.0, w, h), palette.background);
    scene.push_mesh(tess.take_mesh());

    if portrait {
        render_mobile_portrait(state, content, palette, te, scene);
    } else {
        render_mobile_landscape(state, content, palette, te, scene);
    }
}

/// Mobile Portrait: vertical stack `plane (1fr)` / `function` (equation + 4x1 buttons) / `points`.
fn render_mobile_portrait(
    state: &mut AppState,
    content: Rect,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
) {
    let func_h = CARD_PADDING_TOP + FUNCTION_READOUT_MIN_HEIGHT + 4.0 + 38.0 + CARD_PADDING_BOTTOM;
    let points_h = CARD_PADDING_TOP + 56.0 + CARD_PADDING_BOTTOM;
    let plane_h = (content.h - func_h - points_h).max(120.0);

    let plane_rect = Rect::new(content.x, content.y, content.w, plane_h);
    let func_rect = Rect::new(content.x, plane_rect.bottom(), content.w, func_h);
    let points_rect = Rect::new(content.x, func_rect.bottom(), content.w, points_h);

    let cam = state.camera.state();
    let grid = layout_grid(
        f64::from(plane_rect.w),
        f64::from(plane_rect.h),
        cam.center,
        cam.scale,
        LABEL_MARGIN,
    );
    let range = compute_visible_range(
        f64::from(plane_rect.w),
        f64::from(plane_rect.h),
        cam.center,
        cam.scale,
    );
    state.layout.plane_rect = plane_rect;
    state.layout.grid = Some(grid.clone());

    draw_plane_card(state, plane_rect, &grid, palette, te, scene);
    draw_transform_tags(state, plane_rect, palette, te, scene);

    scene.push_layer(DrawLayer::Ui);
    let mut tess = FringeTessellator::new();
    draw_function_card(state, func_rect, true, false, palette, te, scene, &mut tess);
    draw_points_card(
        state,
        points_rect,
        true,
        range,
        palette,
        te,
        scene,
        &mut tess,
    );
    scene.push_mesh(tess.take_mesh());
}

/// Mobile Landscape: `260px` left column (Logo+MathViz+Settings, equation, 2x2 buttons, P+Reset+Slider) + `1fr` right plane.
fn render_mobile_landscape(
    state: &mut AppState,
    content: Rect,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
) {
    let sidebar_w = MOBILE_LANDSCAPE_SIDEBAR_WIDTH.min(content.w * 0.45);
    let plane_rect = Rect::new(
        content.x + sidebar_w,
        content.y,
        (content.w - sidebar_w).max(120.0),
        content.h,
    );
    let sidebar_rect = Rect::new(content.x, content.y, sidebar_w, content.h);

    let cam = state.camera.state();
    let grid = layout_grid(
        f64::from(plane_rect.w),
        f64::from(plane_rect.h),
        cam.center,
        cam.scale,
        LABEL_MARGIN,
    );
    let range = compute_visible_range(
        f64::from(plane_rect.w),
        f64::from(plane_rect.h),
        cam.center,
        cam.scale,
    );
    state.layout.plane_rect = plane_rect;
    state.layout.grid = Some(grid.clone());

    draw_plane_card(state, plane_rect, &grid, palette, te, scene);
    draw_transform_tags(state, plane_rect, palette, te, scene);

    scene.push_layer(DrawLayer::Ui);
    let mut tess = FringeTessellator::new();

    // Compact TopBar: Logo + MathViz + Settings gear only (no GitHub button).
    let header_rect = Rect::new(
        sidebar_rect.x,
        sidebar_rect.y,
        sidebar_rect.w,
        TOPBAR_HEIGHT,
    );
    let cy = header_rect.y + 0.5 * header_rect.h;
    let wm_x = header_rect.x + 12.0;
    let wm_style = FontStyle::sans(24.0).with_weight(700.0);
    let wm_w = 28.0 + 8.0 + te.measure_text("MathViz", wm_style);
    scene.push_icon(IconCmd::new(
        IconId::Logo,
        Rect::new(wm_x, cy - 14.0, 28.0, 28.0),
        palette.foreground,
    ));
    scene.push_text(TextCmd::new(
        "MathViz",
        [wm_x + 36.0, cy],
        wm_style,
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    state.layout.push_hit(
        Rect::new(wm_x, cy - 20.0, wm_w, 40.0),
        ControlId::HomeWordmark,
        CursorKind::Pointer,
        HIT_LAYER_CONTROL,
    );

    let settings_btn = Rect::new(
        header_rect.right() - 12.0 - ICON_BUTTON_SIZE,
        cy - 0.5 * ICON_BUTTON_SIZE,
        ICON_BUTTON_SIZE,
        ICON_BUTTON_SIZE,
    );
    draw_round_icon_button(
        state,
        settings_btn,
        IconId::Gear,
        22.0,
        ControlId::SettingsButton,
        state.settings_open,
        palette,
        scene,
        &mut tess,
    );
    state.layout.settings_button_rect = Some(settings_btn);

    // Function card with 2x2 button grid.
    let func_h = CARD_PADDING_TOP
        + FUNCTION_READOUT_MIN_HEIGHT
        + 4.0
        + 38.0 * 2.0
        + 4.0
        + CARD_PADDING_BOTTOM;
    let func_rect = Rect::new(sidebar_rect.x, header_rect.bottom(), sidebar_rect.w, func_h);
    draw_function_card(state, func_rect, true, true, palette, te, scene, &mut tess);

    // Points section (P only + compact Reset all + PointSlider).
    let points_rect = Rect::new(sidebar_rect.x, func_rect.bottom(), sidebar_rect.w, 84.0);
    draw_points_card(
        state,
        points_rect,
        true,
        range,
        palette,
        te,
        scene,
        &mut tess,
    );
    scene.push_mesh(tess.take_mesh());
}

/// Renders mobile on-plane `TransformTags`:
/// - Left edge vertical group: `[k, a]` (`gap: 70px`, `52px` wide, upright `40x160` Tape `5px` right)
/// - Bottom edge horizontal group: `[h, b]` (`gap: 68px`, `52px` wide, horizontal `240x32` Tape `12px` above)
fn draw_transform_tags(
    state: &mut AppState,
    plane_rect: Rect,
    palette: &ThemePalette,
    _te: &mut TextEngine,
    scene: &mut SceneList,
) {
    scene.push_layer(DrawLayer::Overlay);
    let mut tess = FringeTessellator::new();

    let tag_w = MOBILE_TAG_WIDTH;
    let tag_h = 48.0_f32;
    let inset = 12.0_f32;

    // Left edge vertical group: k above a, centered vertically, gap 70px.
    let v_gap = 70.0_f32;
    let v_total = tag_h * 2.0 + v_gap;
    let v_top = plane_rect.y + 0.5 * (plane_rect.h - v_total);
    let v_x = plane_rect.x + inset;
    for (idx, param) in [TransformParam::K, TransformParam::A]
        .into_iter()
        .enumerate()
    {
        let rect = Rect::new(
            v_x,
            v_top + usize_to_f32(idx) * (tag_h + v_gap),
            tag_w,
            tag_h,
        );
        draw_single_tag(state, rect, param, true, palette, scene, &mut tess);
    }

    // Bottom edge horizontal group: h left of b, centered horizontally, gap 68px.
    let h_gap = 68.0_f32;
    let h_total = tag_w * 2.0 + h_gap;
    let h_left = plane_rect.x + 0.5 * (plane_rect.w - h_total);
    let h_y = plane_rect.bottom() - inset - tag_h;
    for (idx, param) in [TransformParam::H, TransformParam::B]
        .into_iter()
        .enumerate()
    {
        let rect = Rect::new(
            h_left + usize_to_f32(idx) * (tag_w + h_gap),
            h_y,
            tag_w,
            tag_h,
        );
        draw_single_tag(state, rect, param, false, palette, scene, &mut tess);
    }

    scene.push_mesh(tess.take_mesh());
}

#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer for one mobile TransformTag card"
)]
fn draw_single_tag(
    state: &mut AppState,
    rect: Rect,
    param: TransformParam,
    vertical: bool,
    palette: &ThemePalette,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    let ink = param_color(param, palette);
    let lit = state.is_param_lit(param);
    let mode = state.scrub_mode_of(param);
    let value = state.transform.get(param);

    draw_shadow_only(tess, rect, RADIUS_CARD, palette);
    tess.fill_round_rect(rect, RADIUS_CARD, palette.card);
    let border = if lit { ink } else { palette.border };
    tess.stroke_round_rect(
        rect.inset(0.5),
        RADIUS_CARD - 0.5,
        &StrokeStyle::solid(border, 1.0),
    );
    if state.focused == Some(ControlId::TransformTag(param)) {
        draw_focus_ring(tess, rect, RADIUS_CARD, palette.primary);
    }
    flush_mesh(scene, tess);

    // 20x20 colored letter chip.
    let chip = Rect::new(rect.x + 0.5 * (rect.w - 20.0), rect.y + 5.0, 20.0, 20.0);
    draw_chip(
        scene,
        tess,
        chip,
        param.as_str(),
        ink,
        palette.background,
        15.0,
        5.0,
    );

    // 13px tabular mono value.
    scene.push_text(TextCmd::new(
        format_number(value),
        [rect.x + 0.5 * rect.w, rect.bottom() - 12.0],
        FontStyle::mono(13.0)
            .with_weight(500.0)
            .with_tabular_nums(true),
        if lit { ink } else { palette.foreground },
        TextAlign::Center,
        TextBaseline::Middle,
    ));

    state.layout.push_hit(
        rect,
        ControlId::TransformTag(param),
        if mode.is_some() {
            CursorKind::Grabbing
        } else if vertical {
            CursorKind::NsResize
        } else {
            CursorKind::EwResize
        },
        HIT_LAYER_OVERLAY,
    );

    // Show Tape while scrubbing this tag.
    if let Some(active_mode) = mode {
        let tape_rect = if vertical {
            Rect::new(rect.right() + 5.0, rect.center()[1] - 80.0, 40.0, 160.0)
        } else {
            Rect::new(rect.center()[0] - 120.0, rect.y - 12.0 - 32.0, 240.0, 32.0)
        };
        draw_tape(
            scene,
            tess,
            tape_rect,
            value,
            param.is_scale(),
            active_mode,
            vertical,
            ink,
            palette,
        );
    }
}
