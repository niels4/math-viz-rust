//! Desktop `FunctionViewer` Taffy layout and rendering (`TopBar`, 3 sidebar cards, `CartesianPlane`).

use mv_draw::{
    Draw2d, DrawLayer, FringeTessellator, IconCmd, PlotCurve, Rect, SceneList, StrokeStyle,
    TextAlign, TextBaseline, TextCmd, draw_cartesian_plane,
};
use mv_math::{
    BaseFunction, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN, TransformParam, VisibleRange,
    compute_visible_range, curve_transition, layout_grid, transform_lines,
};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{
    CARD_GAP, CARD_PADDING_BOTTOM, CARD_PADDING_TOP, CARD_PADDING_X, FUNCTION_READOUT_MIN_HEIGHT,
    ICON_BUTTON_SIZE, IconId, RADIUS_CARD, RULER_HEIGHT, SIDEBAR_WIDTH, TOPBAR_HEIGHT,
    TRANSFORM_ROW_HEIGHT, ThemePalette, VIEWER_GAP, VIEWER_PADDING,
};
use taffy::{
    AvailableSpace, Dimension, Display, FlexDirection, GridPlacement, GridTemplateComponent,
    LengthPercentage, MaxTrackSizingFunction, MinTrackSizingFunction, Size, Style, TaffyTree,
    TrackSizingFunction,
};

use crate::equation::{draw_form_equation, draw_live_equation};
use crate::points::{draw_p_row, draw_q_row};
use crate::state_helpers::{build_plot_handles, build_plot_markers, param_color};
use crate::transform::draw_transform_card;
use crate::types::{ControlId, HIT_LAYER_CONTROL, HIT_LAYER_PLANE};
use crate::widgets::{
    draw_card, draw_focus_ring, draw_shadow_only, draw_tape, draw_tooltip, f64_to_f32, flush_mesh,
    taffy_rect, usize_to_f32,
};
use crate::{AppState, CursorKind, Viewport};
use taffy::prelude::TaffyGridLine;

/// Renders the desktop `FunctionViewer` into `scene` and populates `state.layout`.
pub fn render_viewer_desktop(
    state: &mut AppState,
    viewport: Viewport,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
) {
    let w = viewport.width.max(1.0);
    let h = viewport.height.max(1.0);

    let (topbar_rect, sidebar_rect, plane_rect) = compute_desktop_grid(w, h);

    // Background fill.
    let mut tess = FringeTessellator::new();
    scene.push_layer(DrawLayer::Background);
    tess.fill_rect(Rect::new(0.0, 0.0, w, h), palette.background);
    scene.push_mesh(tess.take_mesh());

    // Render CartesianPlane first so its GridLayout & VisibleRange feed the sidebar Points card.
    let cam = state.camera.state();
    let grid = layout_grid(
        f64::from(plane_rect.w),
        f64::from(plane_rect.h),
        cam.center,
        cam.scale,
        LABEL_MARGIN,
    );
    let visible_range = compute_visible_range(
        f64::from(plane_rect.w),
        f64::from(plane_rect.h),
        cam.center,
        cam.scale,
    );
    state.layout.plane_rect = plane_rect;
    state.layout.grid = Some(grid.clone());

    draw_plane_card(state, plane_rect, &grid, palette, te, scene);

    // UI Layer: TopBar + 3 sidebar cards.
    scene.push_layer(DrawLayer::Ui);
    tess.begin();
    draw_topbar_desktop(state, topbar_rect, palette, te, scene, &mut tess);

    // Sidebar cards (`Function`, `Transform`, `Points`).
    let mut sy = sidebar_rect.y;
    let sw = sidebar_rect.w;

    // 1. Function card.
    let func_h = CARD_PADDING_TOP
        + 28.0
        + CARD_GAP
        + FUNCTION_READOUT_MIN_HEIGHT
        + 4.0
        + 30.0
        + 8.0
        + 38.0
        + CARD_PADDING_BOTTOM;
    let func_rect = Rect::new(sidebar_rect.x, sy, sw, func_h);
    draw_function_card(
        state, func_rect, false, false, palette, te, scene, &mut tess,
    );
    sy += func_h + VIEWER_GAP;

    // 2. Transform card.
    let transform_h = CARD_PADDING_TOP
        + 28.0
        + CARD_GAP
        + TRANSFORM_ROW_HEIGHT * 4.0
        + 17.0
        + CARD_PADDING_BOTTOM;
    let transform_rect = Rect::new(sidebar_rect.x, sy, sw, transform_h);
    let mut ruler_overlay: Option<(Rect, TransformParam)> = None;
    draw_transform_card(
        state,
        transform_rect,
        palette,
        te,
        scene,
        &mut tess,
        &mut ruler_overlay,
    );
    sy += transform_h + VIEWER_GAP;

    // 3. Points card.
    let points_h = CARD_PADDING_TOP + 28.0 + CARD_GAP + 56.0 + 16.0 + 30.0 + CARD_PADDING_BOTTOM;
    let points_rect = Rect::new(sidebar_rect.x, sy, sw, points_h);
    draw_points_card(
        state,
        points_rect,
        false,
        visible_range,
        palette,
        te,
        scene,
        &mut tess,
    );

    scene.push_mesh(tess.take_mesh());

    // Overlay layer: dropdown Ruler when scrubbing a desktop ScrubValue.
    if let Some((row_rect, param)) = ruler_overlay
        && let Some(mode) = state.scrub_mode_of(param)
    {
        scene.push_layer(DrawLayer::Overlay);
        tess.begin();
        let pad = 8.0_f32;
        let card_rect = Rect::new(
            row_rect.x,
            row_rect.bottom() + 4.0,
            row_rect.w,
            RULER_HEIGHT + 2.0 * pad,
        );
        draw_shadow_only(&mut tess, card_rect, RADIUS_CARD, palette);
        tess.fill_round_rect(card_rect, RADIUS_CARD, palette.card);
        tess.stroke_round_rect(
            card_rect.inset(0.5),
            RADIUS_CARD - 0.5,
            &StrokeStyle::solid(palette.border, 1.0),
        );
        draw_tape(
            scene,
            &mut tess,
            card_rect.inset(pad),
            state.transform.get(param),
            param.is_scale(),
            mode,
            false,
            param_color(param, palette),
            palette,
        );
        scene.push_mesh(tess.take_mesh());
    }
}

/// Computes Taffy grid layout for desktop `FunctionViewer`:
/// `padding: 16`, `gap: 12`, columns `360px 1fr`, rows `64px 1fr`.
fn compute_desktop_grid(w: f32, h: f32) -> (Rect, Rect, Rect) {
    let mut tree: TaffyTree<()> = TaffyTree::new();
    let root_style = Style {
        display: Display::Grid,
        size: Size {
            width: Dimension::length(w),
            height: Dimension::length(h),
        },
        padding: taffy::Rect {
            left: LengthPercentage::length(VIEWER_PADDING),
            right: LengthPercentage::length(VIEWER_PADDING),
            top: LengthPercentage::length(VIEWER_PADDING),
            bottom: LengthPercentage::length(VIEWER_PADDING),
        },
        gap: Size {
            width: LengthPercentage::length(VIEWER_GAP),
            height: LengthPercentage::length(VIEWER_GAP),
        },
        grid_template_columns: vec![
            GridTemplateComponent::Single(TrackSizingFunction {
                min: MinTrackSizingFunction::length(SIDEBAR_WIDTH),
                max: MaxTrackSizingFunction::length(SIDEBAR_WIDTH),
            }),
            GridTemplateComponent::Single(TrackSizingFunction {
                min: MinTrackSizingFunction::length(0.0),
                max: MaxTrackSizingFunction::fr(1.0),
            }),
        ],
        grid_template_rows: vec![
            GridTemplateComponent::Single(TrackSizingFunction {
                min: MinTrackSizingFunction::length(TOPBAR_HEIGHT),
                max: MaxTrackSizingFunction::length(TOPBAR_HEIGHT),
            }),
            GridTemplateComponent::Single(TrackSizingFunction {
                min: MinTrackSizingFunction::length(0.0),
                max: MaxTrackSizingFunction::fr(1.0),
            }),
        ],
        ..Style::default()
    };

    let Ok(topbar) = tree.new_leaf(Style {
        grid_column: taffy::Line {
            start: GridPlacement::from_line_index(1),
            end: GridPlacement::from_line_index(3),
        },
        grid_row: taffy::Line {
            start: GridPlacement::from_line_index(1),
            end: GridPlacement::from_line_index(2),
        },
        ..Style::default()
    }) else {
        return fallback_desktop_rects(w, h);
    };
    let Ok(sidebar) = tree.new_leaf(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        grid_column: taffy::Line {
            start: GridPlacement::from_line_index(1),
            end: GridPlacement::from_line_index(2),
        },
        grid_row: taffy::Line {
            start: GridPlacement::from_line_index(2),
            end: GridPlacement::from_line_index(3),
        },
        ..Style::default()
    }) else {
        return fallback_desktop_rects(w, h);
    };
    let Ok(plane) = tree.new_leaf(Style {
        grid_column: taffy::Line {
            start: GridPlacement::from_line_index(2),
            end: GridPlacement::from_line_index(3),
        },
        grid_row: taffy::Line {
            start: GridPlacement::from_line_index(2),
            end: GridPlacement::from_line_index(3),
        },
        ..Style::default()
    }) else {
        return fallback_desktop_rects(w, h);
    };
    let Ok(root) = tree.new_with_children(root_style, &[topbar, sidebar, plane]) else {
        return fallback_desktop_rects(w, h);
    };
    if tree
        .compute_layout(
            root,
            Size {
                width: AvailableSpace::Definite(w),
                height: AvailableSpace::Definite(h),
            },
        )
        .is_err()
    {
        return fallback_desktop_rects(w, h);
    }
    (
        taffy_rect(&tree, topbar, 0.0, 0.0),
        taffy_rect(&tree, sidebar, 0.0, 0.0),
        taffy_rect(&tree, plane, 0.0, 0.0),
    )
}

fn fallback_desktop_rects(w: f32, h: f32) -> (Rect, Rect, Rect) {
    let topbar = Rect::new(
        VIEWER_PADDING,
        VIEWER_PADDING,
        (w - 2.0 * VIEWER_PADDING).max(0.0),
        TOPBAR_HEIGHT,
    );
    let body_y = topbar.bottom() + VIEWER_GAP;
    let body_h = (h - body_y - VIEWER_PADDING).max(0.0);
    let sidebar = Rect::new(VIEWER_PADDING, body_y, SIDEBAR_WIDTH, body_h);
    let plane_x = sidebar.right() + VIEWER_GAP;
    let plane = Rect::new(
        plane_x,
        body_y,
        (w - plane_x - VIEWER_PADDING).max(0.0),
        body_h,
    );
    (topbar, sidebar, plane)
}

/// Renders the `CartesianPlane` card (clipped 11-step plot + border + optional camera reset button).
pub fn draw_plane_card(
    state: &mut AppState,
    rect: Rect,
    grid: &mv_math::GridLayout,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
) {
    let mut tess = FringeTessellator::new();
    scene.push_layer(DrawLayer::Ui);
    draw_card(&mut tess, rect, palette.background, palette);
    scene.push_mesh(tess.take_mesh());

    // Push plane hit region behind overlay controls.
    state.layout.push_hit(
        rect,
        ControlId::PlaneCanvas,
        if state.camera.is_panning() {
            CursorKind::Grabbing
        } else {
            CursorKind::Grab
        },
        HIT_LAYER_PLANE,
    );

    // Clip to inner plane rect and translate scene coordinates.
    let inner = rect.inset(1.0);
    scene.push_clip(inner);

    let shown = state.shown_transform();
    let func = state.func;
    let lit = state.lit_params();
    let handles = build_plot_handles(func, shown);
    let markers = build_plot_markers(func, shown, state.p_x, state.p_dragging, state.q_x);
    let lines = transform_lines(&lit, func, shown);

    let base_eval = |x: f64| func.eval(x);
    let trans_eval = |x: f64| shown.eval(func, x);

    let prev_tr = state.curve_transition.map(|tr| {
        (
            tr.prev_func,
            curve_transition(tr.elapsed_ms, state.reduced_motion),
        )
    });
    let prev_eval = |x: f64| prev_tr.map_or(f64::NAN, |(pf, _)| shown.eval(pf, x));

    let mut curves = Vec::with_capacity(3);
    if !shown.is_identity() {
        curves.push(PlotCurve::dashed(&base_eval));
    }
    if let Some((_, phase)) = prev_tr
        && phase.old_alpha > 0.0
    {
        curves.push(PlotCurve::solid(&prev_eval).with_alpha(f64_to_f32(phase.old_alpha)));
    }
    let draw_to = prev_tr.map_or(1.0, |(_, phase)| phase.draw_to);
    curves.push(PlotCurve::solid(&trans_eval).with_draw_to(draw_to));

    // Render into a temporary SceneList so coordinates shift by `(rect.x, rect.y)`.
    let mut local = SceneList::new();
    draw_cartesian_plane(
        &mut local,
        grid,
        palette,
        Some(te),
        &curves,
        &handles,
        &lines,
        &markers,
    );
    offset_scene_commands(&mut local, rect.x, rect.y);
    scene.commands.append(&mut local.commands);
    scene.pop_clip();

    // Floating camera reset button (`36x36`, bottom-right above scale legend) when moved.
    if state.camera.is_moved(DEFAULT_CENTER, DEFAULT_SCALE) {
        scene.push_layer(DrawLayer::Ui);
        let btn = Rect::new(
            rect.right() - 12.0 - 36.0,
            rect.bottom() - 12.0 - 34.0 - 8.0 - 36.0,
            36.0,
            36.0,
        );
        tess.begin();
        draw_shadow_only(&mut tess, btn, RADIUS_CARD, palette);
        let bg = if state.hovered == Some(ControlId::CameraReset) {
            palette.secondary
        } else {
            palette.card
        };
        tess.fill_round_rect(btn, RADIUS_CARD, bg);
        tess.stroke_round_rect(
            btn.inset(0.5),
            RADIUS_CARD - 0.5,
            &StrokeStyle::solid(palette.border, 1.0),
        );
        if state.focused == Some(ControlId::CameraReset) {
            draw_focus_ring(&mut tess, btn, RADIUS_CARD, palette.primary);
        }
        flush_mesh(scene, &mut tess);
        scene.push_icon(IconCmd::new(
            IconId::Reset,
            Rect::new(btn.x + 10.0, btn.y + 10.0, 16.0, 16.0),
            palette.foreground,
        ));
        if state.hovered == Some(ControlId::CameraReset) {
            draw_tooltip(
                scene,
                &mut tess,
                te,
                "Reset view to origin",
                btn.x - 8.0,
                btn.y + 6.0,
                true,
                false,
                palette,
            );
        }
        scene.push_mesh(tess.take_mesh());
        state.layout.push_hit(
            btn,
            ControlId::CameraReset,
            CursorKind::Pointer,
            HIT_LAYER_CONTROL,
        );
    }
}

/// Shifts every coordinate inside a local `SceneList` by `(dx, dy)`.
pub fn offset_scene_commands(scene: &mut SceneList, dx: f32, dy: f32) {
    use mv_draw::SceneCmd;
    for cmd in &mut scene.commands {
        match cmd {
            SceneCmd::PushClip(r) => {
                r.x += dx;
                r.y += dy;
            }
            SceneCmd::Mesh(mesh) => {
                for v in &mut mesh.vertices {
                    v.x += dx;
                    v.y += dy;
                }
            }
            SceneCmd::Text(t) => {
                t.x += dx;
                t.y += dy;
            }
            SceneCmd::Icon(ic) => {
                ic.rect.x += dx;
                ic.rect.y += dy;
            }
            SceneCmd::BackdropGlow(g) => {
                g.rect.x += dx;
                g.rect.y += dy;
            }
            SceneCmd::Layer(_) | SceneCmd::PopClip => {}
        }
    }
}

fn draw_topbar_desktop(
    state: &mut AppState,
    rect: Rect,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    draw_card(tess, rect, palette.background_muted, palette);
    flush_mesh(scene, tess);

    let cy = rect.y + 0.5 * rect.h;
    let mut cx = rect.x + 20.0;

    // Wordmark button: Logo (28x28) + "MathViz" (24px/700).
    let wm_style = FontStyle::sans(24.0).with_weight(700.0);
    let wm_w = 28.0 + 8.0 + te.measure_text("MathViz", wm_style);
    let wm_rect = Rect::new(cx, cy - 20.0, wm_w, 40.0);
    scene.push_icon(IconCmd::new(
        IconId::Logo,
        Rect::new(cx, cy - 14.0, 28.0, 28.0),
        palette.foreground,
    ));
    scene.push_text(TextCmd::new(
        "MathViz",
        [cx + 36.0, cy],
        wm_style,
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    state.layout.push_hit(
        wm_rect,
        ControlId::HomeWordmark,
        CursorKind::Pointer,
        HIT_LAYER_CONTROL,
    );
    cx += wm_w + 20.0;

    // 28px vertical divider.
    tess.stroke_line(
        [cx, cy - 14.0],
        [cx, cy + 14.0],
        &StrokeStyle::solid(palette.border, 1.0),
    );
    cx += 20.0;

    // Heading: "Function Viewer" + "FUNCTIONS · TRANSFORMATIONS".
    scene.push_text(TextCmd::new(
        "Function Viewer",
        [cx, cy - 8.0],
        FontStyle::sans(20.0).with_weight(700.0),
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    scene.push_text(TextCmd::new(
        "FUNCTIONS · TRANSFORMATIONS",
        [cx, cy + 12.0],
        FontStyle::sans(12.0).with_weight(600.0),
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Middle,
    ));

    // Right circular icon buttons: GitHub (40x40) + Settings gear (40x40).
    let settings_btn = Rect::new(
        rect.right() - 20.0 - ICON_BUTTON_SIZE,
        cy - 0.5 * ICON_BUTTON_SIZE,
        ICON_BUTTON_SIZE,
        ICON_BUTTON_SIZE,
    );
    let github_btn = Rect::new(
        settings_btn.x - 12.0 - ICON_BUTTON_SIZE,
        settings_btn.y,
        ICON_BUTTON_SIZE,
        ICON_BUTTON_SIZE,
    );
    draw_round_icon_button(
        state,
        github_btn,
        IconId::GitHub,
        20.0,
        ControlId::GitHubButton,
        false,
        palette,
        scene,
        tess,
    );
    if state.hovered == Some(ControlId::GitHubButton) {
        draw_tooltip(
            scene,
            tess,
            te,
            "GitHub repository",
            github_btn.center()[0] + 54.0,
            github_btn.bottom() + 8.0,
            true,
            false,
            palette,
        );
    }
    draw_round_icon_button(
        state,
        settings_btn,
        IconId::Gear,
        22.0,
        ControlId::SettingsButton,
        state.settings_open,
        palette,
        scene,
        tess,
    );
    state.layout.settings_button_rect = Some(settings_btn);
}

/// Draws a circular `40x40` icon button used in TopBar.
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer matching TopBarActions.module.css"
)]
pub fn draw_round_icon_button(
    state: &mut AppState,
    rect: Rect,
    icon: IconId,
    icon_size: f32,
    id: ControlId,
    active: bool,
    palette: &ThemePalette,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    let [cx, cy] = rect.center();
    let r = 0.5 * rect.w;
    let hovered = state.hovered == Some(id);
    tess.fill_circle(cx, cy, r, palette.secondary);
    let border = if hovered || active {
        palette.primary
    } else {
        palette.border
    };
    tess.stroke_circle(cx, cy, r - 0.5, &StrokeStyle::solid(border, 1.0));
    if state.focused == Some(id) {
        draw_focus_ring(tess, rect, r, palette.primary);
    }
    flush_mesh(scene, tess);
    scene.push_icon(IconCmd::new(
        icon,
        Rect::new(
            cx - 0.5 * icon_size,
            cy - 0.5 * icon_size,
            icon_size,
            icon_size,
        ),
        palette.foreground,
    ));
    state
        .layout
        .push_hit(rect, id, CursorKind::Pointer, HIT_LAYER_CONTROL);
}

/// Renders the `Function` card (shared across desktop and mobile portrait/landscape).
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer supporting desktop, portrait, and landscape variants"
)]
pub fn draw_function_card(
    state: &mut AppState,
    rect: Rect,
    mobile: bool,
    landscape_2x2: bool,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    let inner_x = rect.x + CARD_PADDING_X;
    let inner_w = rect.w - 2.0 * CARD_PADDING_X;
    let mut cy = rect.y + CARD_PADDING_TOP;

    if !mobile {
        draw_card(tess, rect, palette.section, palette);
        flush_mesh(scene, tess);
        scene.push_text(TextCmd::new(
            "Function",
            [inner_x, cy + 14.0],
            FontStyle::sans(17.0).with_weight(700.0),
            palette.foreground,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
        cy += 28.0 + CARD_GAP;
    }

    let lit = state.lit_params();
    let shown = state.shown_transform();
    let live_rect = Rect::new(inner_x, cy, inner_w, FUNCTION_READOUT_MIN_HEIGHT);
    draw_live_equation(
        live_rect,
        state.func,
        shown,
        &lit,
        palette,
        te,
        scene,
        tess,
        &mut state.layout,
    );
    cy += FUNCTION_READOUT_MIN_HEIGHT + 4.0;

    if !mobile {
        let form_rect = Rect::new(inner_x, cy, inner_w, 30.0);
        draw_form_equation(
            form_rect,
            state.func,
            &lit,
            palette,
            te,
            scene,
            tess,
            &mut state.layout,
        );
        cy += 30.0 + 8.0;
    }

    // Function selector buttons: 4x1 (desktop & mobile portrait) or 2x2 (mobile landscape).
    let gap = 4.0_f32;
    let btn_h = 38.0_f32;
    let (cols, rows) = if landscape_2x2 {
        (2_usize, 2_usize)
    } else {
        (4_usize, 1_usize)
    };
    let btn_w = (inner_w - usize_to_f32(cols - 1) * gap) / usize_to_f32(cols);
    let label_style = FontStyle::math(20.0).with_weight(400.0);

    for (idx, func) in BaseFunction::ALL.into_iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let bx = inner_x + usize_to_f32(col) * (btn_w + gap);
        let by = cy + usize_to_f32(row) * (btn_h + gap);
        let btn = Rect::new(bx, by, btn_w, btn_h);
        let selected = state.func == func;
        let hovered = state.hovered == Some(ControlId::FuncOption(func));
        let bg = if selected {
            palette.primary
        } else if hovered {
            palette.secondary
        } else {
            palette.card
        };
        tess.fill_round_rect(btn, RADIUS_CARD, bg);
        tess.stroke_round_rect(
            btn.inset(0.5),
            RADIUS_CARD - 0.5,
            &StrokeStyle::solid(palette.border, 1.0),
        );
        if state.focused == Some(ControlId::FuncOption(func)) {
            draw_focus_ring(tess, btn, RADIUS_CARD, palette.primary);
        }
        flush_mesh(scene, tess);
        let fg = if selected {
            palette.primary_foreground
        } else {
            palette.foreground
        };
        let [cx, btn_cy] = btn.center();
        match func {
            BaseFunction::X1 => {
                scene.push_text(TextCmd::new(
                    "x",
                    [cx, btn_cy],
                    label_style.with_italic(true),
                    fg,
                    TextAlign::Center,
                    TextBaseline::Middle,
                ));
            }
            BaseFunction::X2 | BaseFunction::X3 => {
                let exp = if func == BaseFunction::X2 { "2" } else { "3" };
                let x_s = label_style.with_italic(true);
                let e_s = FontStyle::math(13.0).with_weight(400.0);
                let xw = te.measure_text("x", x_s);
                let ew = te.measure_text(exp, e_s);
                let start = cx - 0.5 * (xw + ew);
                scene.push_text(TextCmd::new(
                    "x",
                    [start, btn_cy],
                    x_s,
                    fg,
                    TextAlign::Left,
                    TextBaseline::Middle,
                ));
                scene.push_text(TextCmd::new(
                    exp,
                    [start + xw + 0.5, btn_cy - 6.0],
                    e_s,
                    fg,
                    TextAlign::Left,
                    TextBaseline::Middle,
                ));
            }
            BaseFunction::SinX => {
                let sin_w = te.measure_text("sin ", label_style);
                let x_s = label_style.with_italic(true);
                let x_w = te.measure_text("x", x_s);
                let start = cx - 0.5 * (sin_w + x_w);
                scene.push_text(TextCmd::new(
                    "sin ",
                    [start, btn_cy],
                    label_style,
                    fg,
                    TextAlign::Left,
                    TextBaseline::Middle,
                ));
                scene.push_text(TextCmd::new(
                    "x",
                    [start + sin_w, btn_cy],
                    x_s,
                    fg,
                    TextAlign::Left,
                    TextBaseline::Middle,
                ));
            }
        }
        state.layout.push_hit(
            btn,
            ControlId::FuncOption(func),
            CursorKind::Pointer,
            HIT_LAYER_CONTROL,
        );
    }
    let _ = rows;
}

/// Renders the `Points` card (`PRow` on all layouts, `QRow` on desktop).
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless renderer shared across desktop and mobile layouts"
)]
pub fn draw_points_card(
    state: &mut AppState,
    rect: Rect,
    mobile: bool,
    range: Option<VisibleRange>,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
) {
    let inner_x = rect.x + CARD_PADDING_X;
    let inner_w = rect.w - 2.0 * CARD_PADDING_X;
    let mut cy = rect.y + CARD_PADDING_TOP;

    if !mobile {
        draw_card(tess, rect, palette.section, palette);
        flush_mesh(scene, tess);
        scene.push_text(TextCmd::new(
            "Points",
            [inner_x, cy + 14.0],
            FontStyle::sans(17.0).with_weight(700.0),
            palette.foreground,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
        cy += 28.0 + CARD_GAP;
    }

    draw_p_row(
        state,
        Rect::new(inner_x, cy, inner_w, 56.0),
        mobile,
        range,
        palette,
        te,
        scene,
        tess,
    );
    cy += 56.0 + 16.0;

    if !mobile {
        draw_q_row(
            state,
            Rect::new(inner_x, cy, inner_w, 30.0),
            range,
            palette,
            te,
            scene,
            tess,
        );
    }
}
