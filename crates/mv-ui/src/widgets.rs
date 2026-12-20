//! Shared UI drawing primitives, Taffy helpers, `ruler_marks`, `Tape`, `Ruler`, and `ThemeSwatch`.

use mv_draw::{
    Color, Draw2d, FringeTessellator, LineCap, LineJoin, Rect, SceneList, StrokeStyle, TextAlign,
    TextBaseline, TextCmd,
};
use mv_math::{MINUS, SCALE_PER_PX, SHIFT_PER_PX, ScrubMode};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{RADIUS_CARD, SHADOW_BLUR, SHADOW_OFFSET_X, SHADOW_OFFSET_Y, ThemeId, ThemePalette};
use taffy::{NodeId, TaffyTree};

use crate::types::OffSide;

/// Safe conversion from `f64` to `f32` for screen-space coordinates and sizes.
#[must_use]
pub fn f64_to_f32(v: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Screen-space coordinates and dimensions fit cleanly in f32"
    )]
    {
        v as f32
    }
}

/// Safe conversion from `usize` to `f32` for small UI counts/indices.
#[must_use]
pub fn usize_to_f32(v: usize) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Small UI element counts fit exactly in f32"
    )]
    {
        v as f32
    }
}

/// Computes the WelcomePage quantized fit scale matching `WelcomePage.tsx`:
/// `floor(min(1, w/dw, h/dh) * 50 * dpr + 1e-9) / (50 * dpr)`.
#[must_use]
pub fn compute_fit_scale(width: f32, height: f32, design_w: f32, design_h: f32, dpr: f32) -> f32 {
    if width <= 0.0 || height <= 0.0 || design_w <= 0.0 || design_h <= 0.0 {
        return 1.0;
    }
    let fitted = (width / design_w).min(height / design_h).min(1.0);
    if fitted >= 1.0 {
        return 1.0;
    }
    let step_px = 50.0_f64 * f64::from(dpr.max(1.0));
    let q = (f64::from(fitted) * step_px + 1e-9).floor() / step_px;
    f64_to_f32(q.max(0.05))
}

/// Computes an alpha-blended tint matching CSS `color-mix(in oklch, fg alpha, transparent)`.
#[must_use]
pub fn tint_alpha(color: Color, alpha: f32) -> Color {
    color.with_alpha((color.a * alpha).clamp(0.0, 1.0))
}

/// Resolves a Taffy node's final axis-aligned rectangle shifted by `(ox, oy)`.
#[must_use]
pub fn taffy_rect(tree: &TaffyTree<()>, node: NodeId, ox: f32, oy: f32) -> Rect {
    let Ok(layout) = tree.layout(node) else {
        return Rect::ZERO;
    };
    Rect::new(
        ox + layout.location.x,
        oy + layout.location.y,
        layout.size.width,
        layout.size.height,
    )
}

/// Draws a standard card background with light-theme drop shadow (`0 6px 18px`) and `1px` border.
pub fn draw_card(tess: &mut FringeTessellator, rect: Rect, bg: Color, palette: &ThemePalette) {
    if palette.shadow_color.a > 0.0 {
        tess.fill_round_rect_shadow(
            rect,
            RADIUS_CARD,
            [SHADOW_OFFSET_X, SHADOW_OFFSET_Y],
            SHADOW_BLUR,
            palette.shadow_color,
        );
    }
    tess.fill_round_rect(rect, RADIUS_CARD, bg);
    tess.stroke_round_rect(
        rect.inset(0.5),
        (RADIUS_CARD - 0.5).max(0.0),
        &StrokeStyle::solid(palette.border, 1.0),
    );
}

/// Draws a subtle shadow for floating controls/popovers on light themes.
pub fn draw_shadow_only(
    tess: &mut FringeTessellator,
    rect: Rect,
    radius: f32,
    palette: &ThemePalette,
) {
    if palette.shadow_color.a > 0.0 {
        tess.fill_round_rect_shadow(
            rect,
            radius,
            [SHADOW_OFFSET_X, SHADOW_OFFSET_Y],
            SHADOW_BLUR,
            palette.shadow_color,
        );
    }
}

/// Draws a focus outline (`2px` primary ring offset outside `rect`).
pub fn draw_focus_ring(tess: &mut FringeTessellator, rect: Rect, radius: f32, primary: Color) {
    let outer = Rect::new(rect.x - 1.5, rect.y - 1.5, rect.w + 3.0, rect.h + 3.0);
    tess.stroke_round_rect(
        outer,
        radius + 1.5,
        &StrokeStyle::solid(tint_alpha(primary, 0.35), 3.0),
    );
}

/// Flushes any buffered geometry from `tess` into `scene` immediately so subsequent
/// `TextCmd` / `IconCmd` / overlapping elements obey painter's order.
pub fn flush_mesh(scene: &mut SceneList, tess: &mut FringeTessellator) {
    let mesh = tess.take_mesh();
    if !mesh.is_empty() {
        scene.push_mesh(mesh);
    }
    tess.begin();
}

/// Draws a colored parameter letter chip (`a`, `k`, `b`, `h`).
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless helper mirroring CSS .chip rule"
)]
pub fn draw_chip(
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    rect: Rect,
    letter: &str,
    bg: Color,
    fg: Color,
    font_size: f32,
    radius: f32,
) {
    tess.fill_round_rect(rect, radius, bg);
    flush_mesh(scene, tess);
    let [cx, cy] = rect.center();
    scene.push_text(TextCmd::new(
        letter,
        [cx, cy - 0.5],
        FontStyle::math(font_size)
            .with_italic(true)
            .with_weight(400.0),
        fg,
        TextAlign::Center,
        TextBaseline::Middle,
    ));
}

/// Draws a `18x18` scaled point mark (`bullseye` for `P`, `ring` for `Q`, or parked outline).
pub fn draw_point_mark(
    tess: &mut FringeTessellator,
    cx: f32,
    cy: f32,
    is_ring: bool,
    parked: bool,
    palette: &ThemePalette,
) {
    if parked {
        tess.stroke_circle(cx, cy, 8.0, &StrokeStyle::solid(palette.p_ink, 2.0));
    } else if is_ring {
        tess.stroke_circle(cx, cy, 7.75, &StrokeStyle::solid(palette.q_ink, 2.5));
        tess.fill_circle(cx, cy, 2.25, palette.foreground);
    } else {
        tess.stroke_circle(cx, cy, 8.0, &StrokeStyle::solid(palette.foreground, 2.0));
        tess.fill_circle(cx, cy, 4.5, palette.p_ink);
    }
}

/// Draws the directional warning triangle indicating an off-view point `P`.
pub fn draw_off_arrow(tess: &mut FringeTessellator, cx: f32, cy: f32, side: OffSide, color: Color) {
    match side {
        OffSide::Above => {
            tess.fill_triangle(
                [cx, cy - 4.5],
                [cx + 5.0, cy + 4.5],
                [cx - 5.0, cy + 4.5],
                color,
            );
        }
        OffSide::Below => {
            tess.fill_triangle(
                [cx - 5.0, cy - 4.5],
                [cx + 5.0, cy - 4.5],
                [cx, cy + 4.5],
                color,
            );
        }
        OffSide::Left => {
            tess.fill_triangle(
                [cx + 4.5, cy - 5.0],
                [cx + 4.5, cy + 5.0],
                [cx - 4.5, cy],
                color,
            );
        }
        OffSide::Right => {
            tess.fill_triangle(
                [cx - 4.5, cy - 5.0],
                [cx + 4.5, cy],
                [cx - 4.5, cy + 5.0],
                color,
            );
        }
    }
}

/// Draws the live `30x20` theme swatch mini-curve + accent dot matching `SettingsMenu.tsx`.
pub fn draw_theme_swatch(tess: &mut FringeTessellator, rect: Rect, theme: ThemeId) {
    let p = theme.palette();
    tess.fill_round_rect(rect, 5.0, p.background);
    tess.stroke_round_rect(rect, 5.0, &StrokeStyle::solid(p.border, 1.0));

    let sx = rect.w / 30.0;
    let sy = rect.h / 20.0;
    // Quadratic Bezier: M6 4.63 Q15 25.37 24 4.63
    const SEGMENTS: usize = 18;
    let mut pts = Vec::with_capacity(SEGMENTS + 1);
    for i in 0..=SEGMENTS {
        let t = usize_to_f32(i) / usize_to_f32(SEGMENTS);
        let u = 1.0 - t;
        let x = u * u * 6.0 + 2.0 * u * t * 15.0 + t * t * 24.0;
        let y = u * u * 4.63 + 2.0 * u * t * 25.37 + t * t * 4.63;
        pts.push([rect.x + x * sx, rect.y + y * sy]);
    }
    tess.stroke_polyline(
        &pts,
        false,
        &StrokeStyle::solid(p.chart_line, 1.75)
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Round),
    );
    tess.fill_circle(
        rect.x + 21.0 * sx,
        rect.y + 10.39 * sy,
        2.25 * sx.min(sy),
        p.chart_accent,
    );
}

/// Visual tick kind inside a `Ruler` / `Tape`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulerMarkKind {
    Minor,
    Mid,
    Major,
}

/// Single tick/label mark generated by [`ruler_marks`].
#[derive(Debug, Clone, PartialEq)]
pub struct RulerMark {
    pub x: f64,
    pub kind: RulerMarkKind,
    pub label: Option<String>,
}

fn nice_step(min: f64) -> f64 {
    if !min.is_finite() || min <= 0.0 {
        return 1.0;
    }
    let pow = 10.0_f64.powf(min.log10().floor());
    for mult in [1.0_f64, 2.0, 5.0, 10.0] {
        if mult * pow >= min {
            return mult * pow;
        }
    }
    10.0 * pow
}

/// Exact port of `rulerMarks.ts`: generates ticks and labels along a scrubbing tape.
#[must_use]
pub fn ruler_marks(value: f64, width: f64, is_scale: bool) -> Vec<RulerMark> {
    const TICK_GAP: f64 = 3.5;
    const LABEL_GAP: f64 = 38.0;

    if width <= 0.0 || !value.is_finite() {
        return Vec::new();
    }
    let px_per_e = 1.0 / SCALE_PER_PX.ln_1p();
    let c = width / 2.0;

    let (lo, hi, px_per_unit, scale_size) = if is_scale {
        let size = value.abs();
        if size <= 0.0 {
            return Vec::new();
        }
        let lo = size * (-c / px_per_e).exp();
        let hi = size * (c / px_per_e).exp();
        (lo, hi, px_per_e / hi, Some(size))
    } else {
        let ppu = 1.0 / SHIFT_PER_PX;
        (
            value - c * SHIFT_PER_PX,
            value + c * SHIFT_PER_PX,
            ppu,
            None,
        )
    };

    let step = nice_step(TICK_GAP / px_per_unit);
    let label_step = nice_step(LABEL_GAP / px_per_unit);
    let decimals = (-label_step.log10().floor()).max(0.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Decimal precision for ruler labels is clamped to [0, 6]"
    )]
    let dec = decimals.clamp(0.0, 6.0) as usize;

    let start_f = (lo / step).ceil();
    let end_f = (hi / step).floor();
    if !start_f.is_finite() || !end_f.is_finite() || end_f - start_f > 2000.0 {
        return Vec::new();
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Tick count is guarded to <= 2000"
    )]
    let start = start_f as i64;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Tick count is guarded to <= 2000"
    )]
    let end = end_f as i64;

    let mut marks = Vec::new();
    for n in start..=end {
        #[expect(
            clippy::cast_precision_loss,
            reason = "Small integer tick indices fit exactly in f64"
        )]
        let u = (n as f64) * step;
        if is_scale && u <= 0.0 {
            continue;
        }
        let x = match scale_size {
            Some(size) => c + px_per_e * (u / size).ln(),
            None => c + (u - value) / SHIFT_PER_PX,
        };
        if x < 0.0 || x > width {
            continue;
        }
        let ratio = u / label_step;
        if (ratio - ratio.round()).abs() < 1e-6 {
            let formatted = format!("{u:.dec$}");
            let trimmed = if formatted.contains('.') {
                formatted.trim_end_matches('0').trim_end_matches('.')
            } else {
                formatted.as_str()
            };
            let label = if trimmed == "-0" || trimmed.is_empty() {
                "0".to_owned()
            } else {
                trimmed.replace('-', &MINUS.to_string())
            };
            marks.push(RulerMark {
                x,
                kind: RulerMarkKind::Major,
                label: Some(label),
            });
        } else if n % 5 == 0 {
            marks.push(RulerMark {
                x,
                kind: RulerMarkKind::Mid,
                label: None,
            });
        } else {
            marks.push(RulerMark {
                x,
                kind: RulerMarkKind::Minor,
                label: None,
            });
        }
    }
    marks
}

/// Draws a scrubbing `Tape` (horizontal for desktop ruler & mobile `h`/`b`; upright for mobile `k`/`a`).
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless rendering matching Ruler.tsx Tape props"
)]
pub fn draw_tape(
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    rect: Rect,
    value: f64,
    is_scale: bool,
    mode: ScrubMode,
    upright: bool,
    ink: Color,
    palette: &ThemePalette,
) {
    let border_color = match mode {
        ScrubMode::Snap => palette.warning,
        ScrubMode::Coarse => ink,
    };
    tess.fill_round_rect(rect, RADIUS_CARD, tint_alpha(ink, 0.18));
    tess.stroke_round_rect(
        rect.inset(1.0),
        (RADIUS_CARD - 1.0).max(0.0),
        &StrokeStyle::solid(border_color, 2.0),
    );
    scene.push_mesh(tess.take_mesh());

    scene.push_clip(rect.inset(2.0));
    tess.begin();

    let length = f64::from(if upright { rect.h } else { rect.w });
    let depth = if upright { rect.w } else { rect.h };
    let marks = ruler_marks(value, length, is_scale);
    let label_style = FontStyle::mono(12.0).with_weight(500.0);

    for mark in &marks {
        let len_tick = match mark.kind {
            RulerMarkKind::Minor => 3.0,
            RulerMarkKind::Mid => 6.0,
            RulerMarkKind::Major => 9.0,
        };
        let tick_w = if mark.kind == RulerMarkKind::Major {
            1.5
        } else {
            1.0
        };
        let style = StrokeStyle::solid(palette.foreground, tick_w).with_cap(LineCap::Butt);
        let pos = f64_to_f32(mark.x);
        if upright {
            let y = rect.bottom() - pos;
            tess.stroke_line([rect.x, y], [rect.x + len_tick, y], &style);
            if let Some(ref text) = mark.label {
                scene.push_text(TextCmd::new(
                    text.clone(),
                    [rect.x + 13.0, y],
                    label_style,
                    palette.foreground,
                    TextAlign::Left,
                    TextBaseline::Middle,
                ));
            }
        } else {
            let x = rect.x + pos;
            tess.stroke_line([x, rect.y], [x, rect.y + len_tick], &style);
            if let Some(ref text) = mark.label {
                scene.push_text(TextCmd::new(
                    text.clone(),
                    [x, rect.bottom() - 3.0],
                    label_style,
                    palette.foreground,
                    TextAlign::Center,
                    TextBaseline::Alphabetic,
                ));
            }
        }
    }

    // Center index bar and pointer triangle.
    let mid = rect.x + 0.5 * rect.w;
    let mid_y = rect.y + 0.5 * rect.h;
    if upright {
        tess.fill_rect(Rect::new(rect.x, mid_y - 1.5, rect.w, 3.0), ink);
        tess.fill_triangle(
            [rect.right(), mid_y - 4.3],
            [rect.right(), mid_y + 4.3],
            [rect.right() - 5.0, mid_y],
            ink,
        );
        // Top/bottom chevrons.
        let chev = StrokeStyle::solid(palette.foreground, 2.0)
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Round);
        let cx = rect.x + 0.5 * depth;
        tess.stroke_polyline(
            &[
                [cx - 5.0, rect.y + 11.0],
                [cx, rect.y + 6.0],
                [cx + 5.0, rect.y + 11.0],
            ],
            false,
            &chev,
        );
        tess.stroke_polyline(
            &[
                [cx - 5.0, rect.bottom() - 11.0],
                [cx, rect.bottom() - 6.0],
                [cx + 5.0, rect.bottom() - 11.0],
            ],
            false,
            &chev,
        );
    } else {
        tess.fill_rect(Rect::new(mid - 1.5, rect.y, 3.0, rect.h), ink);
        tess.fill_triangle(
            [mid - 4.3, rect.bottom()],
            [mid + 4.3, rect.bottom()],
            [mid, rect.bottom() - 5.0],
            ink,
        );
        let chev = StrokeStyle::solid(palette.foreground, 2.0)
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Round);
        let cy = rect.y + 0.5 * depth;
        tess.stroke_polyline(
            &[
                [rect.x + 11.0, cy - 5.0],
                [rect.x + 6.0, cy],
                [rect.x + 11.0, cy + 5.0],
            ],
            false,
            &chev,
        );
        tess.stroke_polyline(
            &[
                [rect.right() - 11.0, cy - 5.0],
                [rect.right() - 6.0, cy],
                [rect.right() - 11.0, cy + 5.0],
            ],
            false,
            &chev,
        );
    }
    scene.push_mesh(tess.take_mesh());
    scene.pop_clip();
    tess.begin();
}

/// Draws a floating tooltip bubble (`Tip.tsx` style).
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless tooltip helper passing shared render context"
)]
pub fn draw_tooltip(
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    text_engine: &mut TextEngine,
    text: &str,
    anchor_x: f32,
    anchor_y: f32,
    align_right: bool,
    error: bool,
    palette: &ThemePalette,
) {
    let style = FontStyle::sans(12.0).with_weight(500.0);
    let tw = text_engine.measure_text(text, style);
    let w = tw + 16.0;
    let h = 24.0;
    let x = if align_right { anchor_x - w } else { anchor_x };
    let rect = Rect::new(x, anchor_y, w, h);
    let border = if error {
        palette.destructive
    } else {
        palette.border
    };
    let fg = if error {
        palette.destructive
    } else {
        palette.foreground
    };
    flush_mesh(scene, tess);
    draw_shadow_only(tess, rect, RADIUS_CARD, palette);
    tess.fill_round_rect(rect, RADIUS_CARD, palette.card);
    tess.stroke_round_rect(
        rect.inset(0.5),
        RADIUS_CARD - 0.5,
        &StrokeStyle::solid(border, 1.0),
    );
    flush_mesh(scene, tess);
    scene.push_text(TextCmd::new(
        text,
        [rect.x + 8.0, rect.y + 0.5 * rect.h],
        style,
        fg,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
}

/// Word-wraps `text` into lines that fit within `max_width` using `text_engine`.
#[must_use]
pub fn wrap_lines(
    text: &str,
    max_width: f32,
    style: FontStyle,
    text_engine: &mut TextEngine,
) -> Vec<String> {
    if max_width <= 0.0 || text.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if !current.is_empty() && text_engine.measure_text(&candidate, style) > max_width {
            lines.push(current);
            current = word.to_owned();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}
