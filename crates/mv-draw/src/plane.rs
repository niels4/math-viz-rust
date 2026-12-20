//! Exact 11-step Cartesian plane renderer emitting a [`SceneList`].
//!
//! Mirrors `/opt/dev/agent/src/math-viz/src/components/views/CartesianPlane/draw/`.

use core::fmt;

use mv_math::{
    GridLayout, LineLook, PLANE_FONT_SIZE, Point, TransformLine, clamp, layout_labels, to_px,
    visible_segment_length,
};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{Color, LineCap, LineJoin, ThemePalette};

use crate::fringe::FringeTessellator;
use crate::plane_overlays::{
    draw_drop_lines, draw_guide, draw_handle, draw_marker, draw_marker_label, draw_scale_legend,
};
use crate::scene::{DrawLayer, SceneList, TextAlign, TextBaseline, TextCmd};
use crate::types::{DashPattern, Draw2d, StrokeStyle};

// Curve looks.
const SOLID_WIDTH: f32 = 3.0;
const DASHED_WIDTH: f32 = 2.0;
const DASHED_SEGMENTS: [f32; 2] = [6.0, 6.0];
const DASHED_OFFSET: f32 = 3.0;
const DASHED_ALPHA: f32 = 0.75;
const OVERSHOOT_PX: f64 = 10_000.0;

// Grid & axes.
const GRID_LINE_WIDTH: f32 = 1.0;
const AXIS_LINE_WIDTH: f32 = 2.0;
const TICK_HALF: f32 = 5.0;

// Transform guide lines.
const ARROW_WIDTH: f32 = 2.5;
const ARROW_START_TICK: f32 = 9.0;
const ARROW_HEAD_LENGTH: f32 = 9.8;
const ARROW_HEAD_HALF: f32 = 4.9;
const GUIDE_DASHED_WIDTH: f32 = 1.5;
const GUIDE_DASHED_SEGMENTS: [f32; 2] = [5.0, 4.0];
const GUIDE_DASHED_OFFSET: f32 = 2.5;
const GUIDE_DASHED_ALPHA: f32 = 0.8;
const MEASURED_WIDTH: f32 = 3.0;
const MEASURED_TICK: f32 = 7.0;
const LINE_TICK_WIDTH: f32 = 2.0;

/// Minimal text width measurement interface for plane layout and tests.
pub trait TextMeasure {
    /// Returns the horizontal advance width of `text` rendered with `style` in logical pixels.
    fn measure_text(&mut self, text: &str, style: FontStyle) -> f32;
}

impl TextMeasure for TextEngine {
    fn measure_text(&mut self, text: &str, style: FontStyle) -> f32 {
        Self::measure_text(self, text, style)
    }
}

/// Plotted curve descriptor (`f(x)` evaluated in math coordinates).
pub struct PlotCurve<'a> {
    /// Function mapping math `x` to math `y`.
    pub func: &'a dyn Fn(f64) -> f64,
    /// Opacity multiplier in `[0.0, 1.0]` (used for cross-fade transitions).
    pub alpha: f32,
    /// Visible-length fraction in `[0.0, 1.0]` (used for function-switch draw animation).
    pub draw_to: f64,
    /// When `true`, renders in step 5 as a muted dashed curve; otherwise step 7 solid.
    pub dashed: bool,
}

impl fmt::Debug for PlotCurve<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlotCurve")
            .field("alpha", &self.alpha)
            .field("draw_to", &self.draw_to)
            .field("dashed", &self.dashed)
            .finish_non_exhaustive()
    }
}

impl<'a> PlotCurve<'a> {
    /// Creates a solid primary curve (`alpha = 1.0`, `draw_to = 1.0`).
    #[must_use]
    pub const fn solid(func: &'a dyn Fn(f64) -> f64) -> Self {
        Self {
            func,
            alpha: 1.0,
            draw_to: 1.0,
            dashed: false,
        }
    }

    /// Creates a dashed muted reference curve (`alpha = 1.0`, `draw_to = 1.0`).
    #[must_use]
    pub const fn dashed(func: &'a dyn Fn(f64) -> f64) -> Self {
        Self {
            func,
            alpha: 1.0,
            draw_to: 1.0,
            dashed: true,
        }
    }

    /// Sets the opacity multiplier.
    #[must_use]
    pub const fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    /// Sets the visible-length draw fraction.
    #[must_use]
    pub const fn with_draw_to(mut self, draw_to: f64) -> Self {
        self.draw_to = draw_to;
        self
    }
}

/// Interactive handle geometry shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandleShape {
    /// Shift handle diamond at `(h, k)` (`r = 10`).
    Diamond,
    /// Scale handle rounded square at `unit` (outer side `16`, inset `13.5`, radius `3`).
    Square,
}

/// A draggable transformation handle rendered in step 9.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotHandle {
    /// Math coordinate of the handle center.
    pub point: Point,
    /// Handle shape (`Diamond` or `Square`).
    pub shape: HandleShape,
}

impl PlotHandle {
    /// Creates a new handle.
    #[must_use]
    pub const fn new(point: Point, shape: HandleShape) -> Self {
        Self { point, shape }
    }
}

/// Point marker visual style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MarkerShape {
    /// Point `P`: `2.5px` `foreground` ring + `r = 6` `ink` core.
    #[default]
    Bullseye,
    /// Point `Q`: `3.0px` `ink` ring + `r = 3` `foreground` core.
    Ring,
}

/// Semantic ink color for a marker, its drop lines, pill border, and directional arrow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkerInk {
    /// Marker `P` (`palette.p_ink`, `ordinal_05`).
    P,
    /// Marker `Q` (`palette.q_ink`, `ordinal_02`).
    Q,
    /// Explicit sRGB color.
    Color(Color),
}

impl MarkerInk {
    /// Resolves this ink against `palette`.
    #[must_use]
    pub const fn resolve(self, palette: &ThemePalette) -> Color {
        match self {
            Self::P => palette.p_ink,
            Self::Q => palette.q_ink,
            Self::Color(c) => c,
        }
    }
}

/// Pill label content attached to a [`PlotMarker`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlotLabel {
    /// Single-letter math name rendered in italic `STIX Two Text` `20px` (e.g. `"P"`, `"Q"`).
    pub name: String,
    /// Coordinate readout rendered in `Roboto Mono` `500` `17px`.
    pub coords: String,
}

impl PlotLabel {
    /// Creates a new marker pill label.
    #[must_use]
    pub fn new(name: impl Into<String>, coords: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            coords: coords.into(),
        }
    }
}

/// A point marker (`P` or `Q`) with optional drop lines, vertical guide, and pill label.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotMarker {
    /// Math coordinate of the marker center.
    pub point: Point,
    /// Semantic ink color.
    pub ink: MarkerInk,
    /// Visual shape (`Bullseye` for `P`, `Ring` for `Q`).
    pub shape: MarkerShape,
    /// Optional pill label.
    pub label: Option<PlotLabel>,
    /// Draws dashed X/Y axis drop lines and promotes the marker to step 10.
    pub drop_lines: bool,
    /// Draws a full-height vertical guide line and promotes the marker to step 10.
    pub guide: bool,
}

impl PlotMarker {
    /// Returns `true` when the marker renders in step 10 (`ActiveMarkers`) rather than step 8.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.drop_lines || self.guide
    }
}

/// Edge direction arrow shown inside a clamped pill label when a marker is off-screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EdgeDir {
    Up,
    Down,
    Left,
    Right,
}

/// Computes the off-edge direction indicator matching `offEdge` in `drawCartesianPlane.ts`.
#[must_use]
pub fn off_edge_dir(px: f64, py: f64, width: f64, height: f64) -> Option<EdgeDir> {
    let over_left = if px < 0.0 { -px } else { 0.0 };
    let over_right = if px > width { px - width } else { 0.0 };
    let over_top = if py < 0.0 { -py } else { 0.0 };
    let over_bottom = if py > height { py - height } else { 0.0 };
    let over_x = over_left.max(over_right);
    let over_y = over_top.max(over_bottom);
    if over_x <= 0.0 && over_y <= 0.0 {
        return None;
    }
    if over_y >= over_x {
        Some(if over_top > 0.0 {
            EdgeDir::Up
        } else {
            EdgeDir::Down
        })
    } else {
        Some(if over_left > 0.0 {
            EdgeDir::Left
        } else {
            EdgeDir::Right
        })
    }
}

/// Returns the `Roboto Mono` 500 14px style used for axis ticks and the scale legend.
#[must_use]
pub const fn plane_mono_style() -> FontStyle {
    FontStyle::mono(f64_to_f32_const(PLANE_FONT_SIZE)).with_weight(500.0)
}

/// Returns the `STIX Two Text` italic 400 20px style used for marker pill letters.
#[must_use]
pub const fn label_letter_style() -> FontStyle {
    FontStyle::math(20.0).with_italic(true).with_weight(400.0)
}

/// Returns the `Roboto Mono` 500 17px style used for marker pill coordinates.
#[must_use]
pub const fn label_number_style() -> FontStyle {
    FontStyle::mono(17.0).with_weight(500.0)
}

/// Runs the complete 11-step Cartesian plane renderer (including step 11 [`draw_scale_legend`]).
#[expect(
    clippy::too_many_arguments,
    reason = "Matches the direct stateless render signature of drawCartesianPlane.ts"
)]
pub fn draw_cartesian_plane(
    scene: &mut SceneList,
    grid: &GridLayout,
    palette: &ThemePalette,
    text: Option<&mut dyn TextMeasure>,
    curves: &[PlotCurve<'_>],
    handles: &[PlotHandle],
    lines: &[TransformLine],
    markers: &[PlotMarker],
) {
    match text {
        Some(measurer) => {
            draw_cartesian_plane_content(
                scene,
                grid,
                palette,
                Some(measurer),
                curves,
                handles,
                lines,
                markers,
            );
            draw_scale_legend(scene, grid, palette, measurer);
        }
        None => {
            draw_cartesian_plane_content(
                scene, grid, palette, None, curves, handles, lines, markers,
            );
        }
    }
}

/// Runs steps 1–10 of the Cartesian plane renderer without the scale legend (e.g. `HeroPlane`).
#[expect(
    clippy::too_many_arguments,
    reason = "Matches the direct stateless render signature of drawCartesianPlane.ts"
)]
pub fn draw_cartesian_plane_content(
    scene: &mut SceneList,
    grid: &GridLayout,
    palette: &ThemePalette,
    mut text: Option<&mut dyn TextMeasure>,
    curves: &[PlotCurve<'_>],
    handles: &[PlotHandle],
    lines: &[TransformLine],
    markers: &[PlotMarker],
) {
    let mut tess = FringeTessellator::new();

    // 1. Minor grid (chart_grid, 1px).
    scene.push_layer(DrawLayer::GridMinor);
    tess.begin();
    draw_grid_lines(
        &mut tess,
        &grid.minor_x,
        &grid.minor_y,
        f64_to_f32(grid.width),
        f64_to_f32(grid.height),
        palette.chart_grid,
    );
    scene.push_mesh(tess.take_mesh());

    // 2. Major grid (chart_grid_major, 1px).
    scene.push_layer(DrawLayer::GridMajor);
    tess.begin();
    draw_grid_lines(
        &mut tess,
        &grid.major_x,
        &grid.major_y,
        f64_to_f32(grid.width),
        f64_to_f32(grid.height),
        palette.chart_grid_major,
    );
    scene.push_mesh(tess.take_mesh());

    // 3. Axes & major tick marks (chart_axis, 2px, tick_half = 5).
    scene.push_layer(DrawLayer::Axes);
    tess.begin();
    draw_axes(&mut tess, grid, palette.chart_axis);
    scene.push_mesh(tess.take_mesh());

    // 4. Axis tick labels (Roboto Mono 500 14px foreground_muted).
    if let Some(measurer) = text.as_deref_mut() {
        scene.push_layer(DrawLayer::AxisLabels);
        let style = plane_mono_style();
        let labels = layout_labels(grid, PLANE_FONT_SIZE, |s| {
            f64::from(measurer.measure_text(s, style))
        });
        for label in labels {
            scene.push_text(TextCmd::new(
                label.text,
                [f64_to_f32(label.right), f64_to_f32(label.top)],
                style,
                palette.foreground_muted,
                TextAlign::Right,
                TextBaseline::Top,
            ));
        }
    }

    // 5. Dashed curves (foreground_muted, w=2.0, round cap/join, [6,6] offset 3, alpha=0.75).
    scene.push_layer(DrawLayer::CurvesDashed);
    tess.begin();
    for curve in curves {
        if curve.dashed {
            draw_curve(&mut tess, grid, palette, curve);
        }
    }
    scene.push_mesh(tess.take_mesh());

    // 6. Transform guide lines (primary, butt cap).
    scene.push_layer(DrawLayer::TransformLines);
    tess.begin();
    for line in lines {
        draw_transform_line(&mut tess, grid, palette.primary, line);
    }
    scene.push_mesh(tess.take_mesh());

    // 7. Solid curves (chart_line, w=3.0, butt cap, round join, alpha=1.0).
    scene.push_layer(DrawLayer::CurvesSolid);
    tess.begin();
    for curve in curves {
        if !curve.dashed {
            draw_curve(&mut tess, grid, palette, curve);
        }
    }
    scene.push_mesh(tess.take_mesh());

    // 8. Inactive markers (P when not dragging) + pill label.
    scene.push_layer(DrawLayer::InactiveMarkers);
    for marker in markers {
        if marker.is_active() {
            continue;
        }
        tess.begin();
        draw_marker(&mut tess, grid, palette, marker);
        scene.push_mesh(tess.take_mesh());
        if let Some(measurer) = text.as_deref_mut() {
            draw_marker_label(scene, &mut tess, grid, palette, marker, measurer);
        }
    }

    // 9. Handles (shift diamond & scale square).
    scene.push_layer(DrawLayer::Handles);
    tess.begin();
    for handle in handles {
        draw_handle(&mut tess, grid, palette, handle);
    }
    scene.push_mesh(tess.take_mesh());

    // 10. Active markers (Q always; P while dragging): drop lines, guide, marker, pill label.
    scene.push_layer(DrawLayer::ActiveMarkers);
    for marker in markers {
        if !marker.is_active() {
            continue;
        }
        tess.begin();
        if marker.drop_lines {
            draw_drop_lines(&mut tess, grid, palette, marker);
        }
        if marker.guide {
            draw_guide(&mut tess, grid, palette, marker);
        }
        draw_marker(&mut tess, grid, palette, marker);
        scene.push_mesh(tess.take_mesh());
        if let Some(measurer) = text.as_deref_mut() {
            draw_marker_label(scene, &mut tess, grid, palette, marker, measurer);
        }
    }
}

fn draw_grid_lines(
    tess: &mut FringeTessellator,
    lines_x: &[mv_math::GridLine],
    lines_y: &[mv_math::GridLine],
    width: f32,
    height: f32,
    color: Color,
) {
    if lines_x.is_empty() && lines_y.is_empty() {
        return;
    }
    let style = StrokeStyle::solid(color, GRID_LINE_WIDTH).with_cap(LineCap::Butt);
    for line in lines_x {
        let px = f64_to_f32(line.px);
        tess.stroke_line([px, 0.0], [px, height], &style);
    }
    for line in lines_y {
        let py = f64_to_f32(line.px);
        tess.stroke_line([0.0, py], [width, py], &style);
    }
}

fn draw_axes(tess: &mut FringeTessellator, grid: &GridLayout, color: Color) {
    if grid.x_origin.is_none() && grid.y_origin.is_none() {
        return;
    }
    let width = f64_to_f32(grid.width);
    let height = f64_to_f32(grid.height);
    let style = StrokeStyle::solid(color, AXIS_LINE_WIDTH).with_cap(LineCap::Butt);

    if let Some(yo) = grid.y_origin {
        let y = f64_to_f32(yo);
        tess.stroke_line([0.0, y], [width, y], &style);
        for line in &grid.major_x {
            let x = f64_to_f32(line.px);
            tess.stroke_line([x, y - TICK_HALF], [x, y + TICK_HALF], &style);
        }
    }
    if let Some(xo) = grid.x_origin {
        let x = f64_to_f32(xo);
        tess.stroke_line([x, 0.0], [x, height], &style);
        for line in &grid.major_y {
            let y = f64_to_f32(line.px);
            tess.stroke_line([x - TICK_HALF, y], [x + TICK_HALF, y], &style);
        }
    }
}

fn draw_curve(
    tess: &mut FringeTessellator,
    grid: &GridLayout,
    palette: &ThemePalette,
    curve: &PlotCurve<'_>,
) {
    if !curve.alpha.is_finite()
        || !curve.draw_to.is_finite()
        || curve.alpha <= 0.0
        || curve.draw_to <= 0.0
    {
        return;
    }
    if !grid.width.is_finite()
        || grid.width <= 0.0
        || !grid.px_per_unit.is_finite()
        || grid.px_per_unit <= 0.0
    {
        return;
    }

    let [origin_x, origin_y] = grid.origin;
    let max_px = ceil_to_usize(grid.width);
    let mut samples: Vec<Option<[f64; 2]>> = Vec::with_capacity(max_px.saturating_add(1));

    for px in 0..=max_px {
        let px_f = usize_to_f64(px);
        let x = (px_f - origin_x) / grid.px_per_unit;
        let y_val = (curve.func)(x);
        if !y_val.is_finite() {
            samples.push(None);
            continue;
        }
        let py = clamp(
            origin_y - y_val * grid.px_per_unit,
            -OVERSHOOT_PX,
            grid.height + OVERSHOOT_PX,
        );
        samples.push(Some([px_f, py]));
    }

    let (base_color, width, cap, alpha_mult, dash) = if curve.dashed {
        (
            palette.foreground_muted,
            DASHED_WIDTH,
            LineCap::Round,
            DASHED_ALPHA,
            Some(DashPattern::new(&DASHED_SEGMENTS, DASHED_OFFSET)),
        )
    } else {
        (palette.chart_line, SOLID_WIDTH, LineCap::Butt, 1.0, None)
    };
    let color = base_color.with_alpha(base_color.a * alpha_mult * curve.alpha.clamp(0.0, 1.0));
    let mut style = StrokeStyle::solid(color, width)
        .with_cap(cap)
        .with_join(LineJoin::Round);
    if let Some(pattern) = dash {
        style = style.with_dash(pattern);
    }

    let mut run: Vec<[f32; 2]> = Vec::new();
    if curve.draw_to >= 1.0 {
        for sample in samples {
            match sample {
                Some(pt) => run.push([f64_to_f32(pt[0]), f64_to_f32(pt[1])]),
                None => flush_run(tess, &mut run, &style),
            }
        }
        flush_run(tess, &mut run, &style);
        return;
    }

    let mut total_visible = 0.0_f64;
    for pair in samples.windows(2) {
        if let (Some(Some(prev)), Some(Some(curr))) = (pair.first(), pair.get(1)) {
            total_visible +=
                visible_segment_length(prev[0], prev[1], curr[0], curr[1], grid.height);
        }
    }
    let target = total_visible * curve.draw_to;
    if target <= 0.0 {
        return;
    }

    let mut drawn = 0.0_f64;
    let mut prev_opt: Option<[f64; 2]> = None;
    for sample in samples {
        let Some(curr) = sample else {
            flush_run(tess, &mut run, &style);
            prev_opt = None;
            continue;
        };
        let Some(prev) = prev_opt else {
            flush_run(tess, &mut run, &style);
            run.push([f64_to_f32(curr[0]), f64_to_f32(curr[1])]);
            prev_opt = Some(curr);
            continue;
        };
        let vis = visible_segment_length(prev[0], prev[1], curr[0], curr[1], grid.height);
        if drawn + vis >= target && vis > 0.0 {
            let t = (target - drawn) / vis;
            let ex = prev[0] + t * (curr[0] - prev[0]);
            let ey = prev[1] + t * (curr[1] - prev[1]);
            run.push([f64_to_f32(ex), f64_to_f32(ey)]);
            break;
        }
        run.push([f64_to_f32(curr[0]), f64_to_f32(curr[1])]);
        drawn += vis;
        prev_opt = Some(curr);
    }
    flush_run(tess, &mut run, &style);
}

fn flush_run(tess: &mut FringeTessellator, run: &mut Vec<[f32; 2]>, style: &StrokeStyle<'_>) {
    if run.len() >= 2 {
        tess.stroke_polyline(run, false, style);
    }
    run.clear();
}

fn draw_transform_line(
    tess: &mut FringeTessellator,
    grid: &GridLayout,
    primary: Color,
    line: &TransformLine,
) {
    let p1 = to_px(grid, line.from);
    let p2 = to_px(grid, line.to);
    let x1 = f64_to_f32(p1[0]);
    let y1 = f64_to_f32(p1[1]);
    let x2 = f64_to_f32(p2[0]);
    let y2 = f64_to_f32(p2[1]);
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = dx.hypot(dy);
    if len <= 0.0 || !len.is_finite() {
        return;
    }

    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;

    let (width, alpha, start_tick, end_tick, arrow_head, dash) = match line.look {
        LineLook::Arrow => (ARROW_WIDTH, 1.0, ARROW_START_TICK, 0.0, true, None),
        LineLook::Dashed => (
            GUIDE_DASHED_WIDTH,
            GUIDE_DASHED_ALPHA,
            0.0,
            0.0,
            false,
            Some(DashPattern::new(
                &GUIDE_DASHED_SEGMENTS,
                GUIDE_DASHED_OFFSET,
            )),
        ),
        LineLook::Measured => (
            MEASURED_WIDTH,
            1.0,
            MEASURED_TICK,
            MEASURED_TICK,
            false,
            None,
        ),
    };

    let color = primary.with_alpha(primary.a * alpha);
    let trim = if arrow_head { len.min(width) } else { 0.0 };
    let end_x = x2 - ux * trim;
    let end_y = y2 - uy * trim;

    let mut shaft_style = StrokeStyle::solid(color, width).with_cap(LineCap::Butt);
    if let Some(pattern) = dash {
        shaft_style = shaft_style.with_dash(pattern);
    }
    tess.stroke_line([x1, y1], [end_x, end_y], &shaft_style);

    if start_tick > 0.0 || end_tick > 0.0 {
        let tick_style = StrokeStyle::solid(color, LINE_TICK_WIDTH).with_cap(LineCap::Butt);
        if start_tick > 0.0 {
            tess.stroke_line(
                [x1 - px * start_tick, y1 - py * start_tick],
                [x1 + px * start_tick, y1 + py * start_tick],
                &tick_style,
            );
        }
        if end_tick > 0.0 {
            tess.stroke_line(
                [x2 - px * end_tick, y2 - py * end_tick],
                [x2 + px * end_tick, y2 + py * end_tick],
                &tick_style,
            );
        }
    }

    if arrow_head {
        let bx = x2 - ux * ARROW_HEAD_LENGTH;
        let by = y2 - uy * ARROW_HEAD_LENGTH;
        tess.fill_triangle(
            [x2, y2],
            [bx + px * ARROW_HEAD_HALF, by + py * ARROW_HEAD_HALF],
            [bx - px * ARROW_HEAD_HALF, by - py * ARROW_HEAD_HALF],
            color,
        );
    }
}

pub(crate) const fn f64_to_f32_const(v: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Constant screen-space dimensions are exact in f32"
    )]
    {
        v as f32
    }
}

pub(crate) fn f64_to_f32(v: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Screen-space coordinates and grid positions fit cleanly in f32"
    )]
    {
        v as f32
    }
}

fn usize_to_f64(v: usize) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Pixel column indices are small viewport widths well within f64 exact range"
    )]
    {
        v as f64
    }
}

fn ceil_to_usize(v: f64) -> usize {
    if !v.is_finite() || v <= 0.0 {
        return 0;
    }
    let clamped = v.ceil().clamp(0.0, 16_384.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Viewport width is clamped to [0, 16384] before conversion"
    )]
    {
        clamped as usize
    }
}
