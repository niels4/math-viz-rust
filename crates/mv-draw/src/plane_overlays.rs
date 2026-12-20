//! Cartesian plane handles, markers, drop lines, pill labels, and step-11 scale legend.

use mv_math::{GridLayout, UNSCALED_UNIT_SIZE, clamp, to_px};
use mv_theme::{
    Color, LineCap, LineJoin, SHADOW_BLUR, SHADOW_OFFSET_X, SHADOW_OFFSET_Y, ThemePalette,
};

use crate::fringe::FringeTessellator;
use crate::plane::{
    EdgeDir, HandleShape, MarkerShape, PlotHandle, PlotMarker, TextMeasure, f64_to_f32,
    f64_to_f32_const, label_letter_style, label_number_style, off_edge_dir, plane_mono_style,
};
use crate::scene::{DrawLayer, SceneList, TextAlign, TextBaseline, TextCmd};
use crate::types::{DashPattern, Draw2d, Rect, StrokeStyle};

// Handles.
const DIAMOND_RADIUS: f32 = 10.0;
const SQUARE_SIDE: f32 = 16.0;
const SQUARE_RADIUS: f32 = 3.0;
const HANDLE_STROKE: f32 = 2.5;

// Active marker vertical guide & drop lines.
const GUIDE_WIDTH: f32 = 1.0;
const GUIDE_SEGMENTS: [f32; 2] = [4.0, 6.0];
const GUIDE_OFFSET: f32 = 2.0;
const DROP_WIDTH: f32 = 1.5;
const DROP_SEGMENTS: [f32; 2] = [5.0, 4.0];
const DROP_OFFSET: f32 = 2.5;

// Marker circles.
const MARKER_RADIUS: f32 = 12.0;
const BULLSEYE_RING_WIDTH: f32 = 2.5;
const BULLSEYE_CORE_RADIUS: f32 = 6.0;
const RING_RING_WIDTH: f32 = 3.0;
const RING_CORE_RADIUS: f32 = 3.0;

// Marker pill label.
const LABEL_LETTER_HEIGHT: f32 = 25.0;
const LABEL_LETTER_BASELINE: f32 = 17.74;
const LABEL_NUMBER_HEIGHT: f32 = 22.0;
const LABEL_NUMBER_BASELINE: f32 = 17.81;
const LABEL_ROW: f32 = 25.0;
const LABEL_PAD_X: f32 = 12.0;
const LABEL_PAD_Y: f32 = 6.0;
const LABEL_BORDER: f32 = 2.0;
const LABEL_RUN_GAP: f32 = 6.0;
const LABEL_GAP: f32 = 22.0;
const LABEL_RISE: f32 = 0.6;
const LABEL_EDGE_MARGIN: f32 = 12.0;
const ARROW_BOX: f32 = 12.0;
const ARROW_SIZE: f32 = 10.0;
const ARROW_PAD_LEFT: f32 = 8.0;
const ARROW_GAP: f32 = 8.0;

// Scale legend (step 11).
const SCALE_WINDOW_RIGHT: f32 = 11.0;
const SCALE_WINDOW_BOTTOM: f32 = 11.0;
const SCALE_WINDOW_PAD_X: f32 = 14.0;
const SCALE_WINDOW_PAD_Y: f32 = 8.0;
const SCALE_WINDOW_RADIUS: f32 = 4.0;
const SCALE_LABEL_GAP: f32 = 8.0;
const SCALE_LABEL_LINE_HEIGHT: f32 = 18.0;
const SCALE_LEGEND_HEIGHT: f32 = 5.0;
const SCALE_WINDOW_HEIGHT: f32 = SCALE_LABEL_LINE_HEIGHT + SCALE_WINDOW_PAD_Y * 2.0;

/// Step 11: renders the bottom-right scale legend box (`right: 11, bottom: 11, h: 34`).
pub fn draw_scale_legend(
    scene: &mut SceneList,
    grid: &GridLayout,
    palette: &ThemePalette,
    text: &mut dyn TextMeasure,
) {
    scene.push_layer(DrawLayer::ScaleLegend);

    let style = plane_mono_style();
    let label = format!("{:.2} u", grid.scale);
    let text_width = text.measure_text(&label, style);
    let unit_w = f64_to_f32_const(UNSCALED_UNIT_SIZE);
    let box_width = SCALE_WINDOW_PAD_X * 2.0 + unit_w + SCALE_LABEL_GAP + text_width;
    let x = f64_to_f32(grid.width) - SCALE_WINDOW_RIGHT - box_width;
    let y = f64_to_f32(grid.height) - SCALE_WINDOW_BOTTOM - SCALE_WINDOW_HEIGHT;
    let rect = Rect::new(x, y, box_width, SCALE_WINDOW_HEIGHT);

    let mut tess = FringeTessellator::new();

    // Light themes only: shadow_color is TRANSPARENT on dark themes.
    if palette.shadow_color.a > 0.0 {
        tess.fill_round_rect_shadow(
            rect,
            SCALE_WINDOW_RADIUS,
            [SHADOW_OFFSET_X, SHADOW_OFFSET_Y],
            SHADOW_BLUR,
            palette.shadow_color,
        );
    }

    tess.fill_round_rect(rect, SCALE_WINDOW_RADIUS, palette.background);
    let border_style = StrokeStyle::solid(palette.chart_grid, 1.0).with_join(LineJoin::Round);
    tess.stroke_round_rect(rect, SCALE_WINDOW_RADIUS, &border_style);

    let bracket_x = x + SCALE_WINDOW_PAD_X;
    let bracket_top = y + 0.5 * (SCALE_WINDOW_HEIGHT - SCALE_LEGEND_HEIGHT);
    let bracket_bottom = bracket_top + SCALE_LEGEND_HEIGHT;
    let bracket_style = StrokeStyle::solid(palette.foreground, 2.0)
        .with_cap(LineCap::Butt)
        .with_join(LineJoin::Miter);
    tess.stroke_polyline(
        &[
            [bracket_x, bracket_top],
            [bracket_x, bracket_bottom],
            [bracket_x + unit_w, bracket_bottom],
            [bracket_x + unit_w, bracket_top],
        ],
        false,
        &bracket_style,
    );
    scene.push_mesh(tess.take_mesh());

    scene.push_text(TextCmd::new(
        label,
        [
            bracket_x + unit_w + SCALE_LABEL_GAP,
            y + 0.5 * SCALE_WINDOW_HEIGHT,
        ],
        style,
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
}

pub(crate) fn draw_handle(
    tess: &mut FringeTessellator,
    grid: &GridLayout,
    palette: &ThemePalette,
    handle: &PlotHandle,
) {
    let pt = to_px(grid, handle.point);
    let px = f64_to_f32(pt[0]);
    let py = f64_to_f32(pt[1]);
    let stroke = StrokeStyle::solid(palette.primary, HANDLE_STROKE).with_join(LineJoin::Round);

    match handle.shape {
        HandleShape::Diamond => {
            let verts = [
                [px, py - DIAMOND_RADIUS],
                [px + DIAMOND_RADIUS, py],
                [px, py + DIAMOND_RADIUS],
                [px - DIAMOND_RADIUS, py],
            ];
            tess.fill_convex_poly(&verts, palette.background);
            tess.stroke_polyline(&verts, true, &stroke);
        }
        HandleShape::Square => {
            let size = SQUARE_SIDE - HANDLE_STROKE;
            let rect = Rect::new(px - 0.5 * size, py - 0.5 * size, size, size);
            tess.fill_round_rect(rect, SQUARE_RADIUS, palette.background);
            tess.stroke_round_rect(rect, SQUARE_RADIUS, &stroke);
        }
    }
}

pub(crate) fn draw_guide(
    tess: &mut FringeTessellator,
    grid: &GridLayout,
    palette: &ThemePalette,
    marker: &PlotMarker,
) {
    let pt = to_px(grid, marker.point);
    if pt[0] < 0.0 || pt[0] > grid.width {
        return;
    }
    let px = f64_to_f32(pt[0]);
    let style = StrokeStyle::solid(palette.foreground_muted, GUIDE_WIDTH)
        .with_cap(LineCap::Butt)
        .with_dash(DashPattern::new(&GUIDE_SEGMENTS, GUIDE_OFFSET));
    tess.stroke_line([px, 0.0], [px, f64_to_f32(grid.height)], &style);
}

pub(crate) fn draw_drop_lines(
    tess: &mut FringeTessellator,
    grid: &GridLayout,
    palette: &ThemePalette,
    marker: &PlotMarker,
) {
    let pt = to_px(grid, marker.point);
    let draw_vertical = pt[0] >= 0.0 && pt[0] <= grid.width;
    let draw_horizontal = pt[1] >= 0.0 && pt[1] <= grid.height;
    if !draw_vertical && !draw_horizontal {
        return;
    }
    let style = StrokeStyle::solid(marker.ink.resolve(palette), DROP_WIDTH)
        .with_cap(LineCap::Butt)
        .with_dash(DashPattern::new(&DROP_SEGMENTS, DROP_OFFSET));

    if draw_vertical {
        let px = f64_to_f32(pt[0]);
        let y0 = f64_to_f32(clamp(pt[1], 0.0, grid.height));
        let y1 = f64_to_f32(clamp(grid.origin[1], 0.0, grid.height));
        tess.stroke_line([px, y0], [px, y1], &style);
    }
    if draw_horizontal {
        let py = f64_to_f32(pt[1]);
        let x0 = f64_to_f32(clamp(pt[0], 0.0, grid.width));
        let x1 = f64_to_f32(clamp(grid.origin[0], 0.0, grid.width));
        tess.stroke_line([x0, py], [x1, py], &style);
    }
}

pub(crate) fn draw_marker(
    tess: &mut FringeTessellator,
    grid: &GridLayout,
    palette: &ThemePalette,
    marker: &PlotMarker,
) {
    let pt = to_px(grid, marker.point);
    let px = f64_to_f32(pt[0]);
    let py = f64_to_f32(pt[1]);
    let ink = marker.ink.resolve(palette);
    let (ring_width, core_radius, ring_color, core_color) = match marker.shape {
        MarkerShape::Bullseye => (
            BULLSEYE_RING_WIDTH,
            BULLSEYE_CORE_RADIUS,
            palette.foreground,
            ink,
        ),
        MarkerShape::Ring => (RING_RING_WIDTH, RING_CORE_RADIUS, ink, palette.foreground),
    };

    tess.fill_circle(px, py, MARKER_RADIUS, palette.background);
    let ring_style = StrokeStyle::solid(ring_color, ring_width);
    tess.stroke_circle(px, py, MARKER_RADIUS - 0.5 * ring_width, &ring_style);
    tess.fill_circle(px, py, core_radius, core_color);
}

pub(crate) fn draw_marker_label(
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    grid: &GridLayout,
    palette: &ThemePalette,
    marker: &PlotMarker,
    measurer: &mut dyn TextMeasure,
) {
    let Some(label) = &marker.label else {
        return;
    };
    let pt = to_px(grid, marker.point);
    let dir = off_edge_dir(pt[0], pt[1], grid.width, grid.height);
    let lead = if dir.is_some() {
        ARROW_PAD_LEFT + ARROW_BOX + ARROW_GAP - LABEL_PAD_X
    } else {
        0.0
    };

    let letter_style = label_letter_style();
    let number_style = label_number_style();
    let name_width = measurer.measure_text(&label.name, letter_style).ceil();
    let coords_width = measurer.measure_text(&label.coords, number_style).ceil();

    let w = (LABEL_BORDER + LABEL_PAD_X) * 2.0 + lead + name_width + LABEL_RUN_GAP + coords_width;
    let h = (LABEL_BORDER + LABEL_PAD_Y) * 2.0 + LABEL_ROW;
    let view_w = f64_to_f32(grid.width);
    let view_h = f64_to_f32(grid.height);
    let max_x = (view_w - LABEL_EDGE_MARGIN - w).max(LABEL_EDGE_MARGIN);
    let max_y = (view_h - LABEL_EDGE_MARGIN - h).max(LABEL_EDGE_MARGIN);
    let x = (f64_to_f32(pt[0]) + LABEL_GAP).clamp(LABEL_EDGE_MARGIN, max_x);
    let y = (f64_to_f32(pt[1]) - LABEL_GAP * LABEL_RISE - h).clamp(LABEL_EDGE_MARGIN, max_y);

    let ink = marker.ink.resolve(palette);
    let pill_rect = Rect::new(
        x + 0.5 * LABEL_BORDER,
        y + 0.5 * LABEL_BORDER,
        w - LABEL_BORDER,
        h - LABEL_BORDER,
    );
    let radius = 0.5 * (h - LABEL_BORDER);

    tess.begin();
    tess.fill_round_rect(pill_rect, radius, palette.card);
    let border_style = StrokeStyle::solid(ink, LABEL_BORDER).with_join(LineJoin::Round);
    tess.stroke_round_rect(pill_rect, radius, &border_style);

    if let Some(edge_dir) = dir {
        draw_edge_arrow(
            tess,
            x + LABEL_BORDER + ARROW_PAD_LEFT + 0.5 * ARROW_BOX,
            y + 0.5 * h,
            edge_dir,
            ink,
        );
    }
    scene.push_mesh(tess.take_mesh());

    let content_top = y + LABEL_BORDER + LABEL_PAD_Y;
    let text_x = x + LABEL_BORDER + LABEL_PAD_X + lead;
    scene.push_text(TextCmd::new(
        label.name.clone(),
        [
            text_x,
            content_top + 0.5 * (LABEL_ROW - LABEL_LETTER_HEIGHT) + LABEL_LETTER_BASELINE,
        ],
        letter_style,
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Alphabetic,
    ));
    scene.push_text(TextCmd::new(
        label.coords.clone(),
        [
            text_x + name_width + LABEL_RUN_GAP,
            content_top + 0.5 * (LABEL_ROW - LABEL_NUMBER_HEIGHT) + LABEL_NUMBER_BASELINE,
        ],
        number_style,
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Alphabetic,
    ));
}

fn draw_edge_arrow(tess: &mut FringeTessellator, cx: f32, cy: f32, dir: EdgeDir, color: Color) {
    let half = 0.5 * ARROW_SIZE;
    let (a, b, c) = match dir {
        EdgeDir::Up => (
            [cx, cy - half],
            [cx + half, cy + half],
            [cx - half, cy + half],
        ),
        EdgeDir::Down => (
            [cx, cy + half],
            [cx + half, cy - half],
            [cx - half, cy - half],
        ),
        EdgeDir::Left => (
            [cx - half, cy],
            [cx + half, cy - half],
            [cx + half, cy + half],
        ),
        EdgeDir::Right => (
            [cx + half, cy],
            [cx - half, cy - half],
            [cx - half, cy + half],
        ),
    };
    tess.fill_triangle(a, b, c, color);
}
