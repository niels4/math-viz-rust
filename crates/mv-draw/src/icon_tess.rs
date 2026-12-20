//! Vector icon tessellation for `mv_theme::icons::IconDef` (SVG paths, arcs, Beziers, concave fills).

use core::f32::consts::{PI, TAU};

use mv_theme::icons::{IconDef, IconPrimitive, PaintMode, PathCommand, Point2};
use mv_theme::{Color, LineCap, LineJoin};

use crate::fringe::FringeTessellator;
use crate::types::{Draw2d, Rect, StrokeStyle, clamp_color};

const BEZIER_STEPS: usize = 12;
const EPS: f32 = 1e-6;
const INSET: f32 = 0.5;

/// Tessellates `def` into `rect` using `tess`, preserving aspect ratio and centering in `rect`.
pub(crate) fn tessellate_icon(
    tess: &mut FringeTessellator,
    def: &IconDef,
    rect: Rect,
    color: Color,
) {
    let color = clamp_color(color);
    if rect.is_empty() || color.a <= 0.0 {
        return;
    }
    let (vx, vy, vw, vh) = def.view_box;
    if vw <= EPS
        || vh <= EPS
        || !vx.is_finite()
        || !vy.is_finite()
        || !vw.is_finite()
        || !vh.is_finite()
    {
        return;
    }
    let sx = rect.w / vw;
    let sy = rect.h / vh;
    let scale = sx.min(sy);
    if scale <= EPS || !scale.is_finite() {
        return;
    }
    let tx = rect.x + 0.5 * (rect.w - vw * scale) - vx * scale;
    let ty = rect.y + 0.5 * (rect.h - vh * scale) - vy * scale;
    let map = IconTransform { tx, ty, scale };

    for prim in def.primitives {
        match *prim {
            IconPrimitive::Line { from, to, stroke } => {
                let style = map.stroke_style(color, stroke.width, stroke.cap, stroke.join);
                tess.stroke_line(map.point(from), map.point(to), &style);
            }
            IconPrimitive::Circle { cx, cy, r, paint } => {
                let c = map.point(Point2::new(cx, cy));
                let radius = r * map.scale;
                match paint {
                    PaintMode::Fill => tess.fill_circle(c[0], c[1], radius, color),
                    PaintMode::Stroke(s) => {
                        let style = map.stroke_style(color, s.width, s.cap, s.join);
                        tess.stroke_circle(c[0], c[1], radius, &style);
                    }
                    PaintMode::FillAndStroke(s) => {
                        tess.fill_circle(c[0], c[1], radius, color);
                        let style = map.stroke_style(color, s.width, s.cap, s.join);
                        tess.stroke_circle(c[0], c[1], radius, &style);
                    }
                }
            }
            IconPrimitive::Rect {
                x,
                y,
                width,
                height,
                rx,
                paint,
            } => {
                let p0 = map.point(Point2::new(x, y));
                let dst = Rect::new(p0[0], p0[1], width * map.scale, height * map.scale);
                let radius = rx * map.scale;
                match paint {
                    PaintMode::Fill => tess.fill_round_rect(dst, radius, color),
                    PaintMode::Stroke(s) => {
                        let style = map.stroke_style(color, s.width, s.cap, s.join);
                        tess.stroke_round_rect(dst, radius, &style);
                    }
                    PaintMode::FillAndStroke(s) => {
                        tess.fill_round_rect(dst, radius, color);
                        let style = map.stroke_style(color, s.width, s.cap, s.join);
                        tess.stroke_round_rect(dst, radius, &style);
                    }
                }
            }
            IconPrimitive::Polyline {
                points,
                closed,
                paint,
            } => {
                let mapped: Vec<[f32; 2]> =
                    points.iter().copied().map(|pt| map.point(pt)).collect();
                paint_subpath(tess, &mapped, closed, paint, color, map);
            }
            IconPrimitive::Path { commands, paint } => {
                let subpaths = flatten_path(commands, map);
                for sp in subpaths {
                    paint_subpath(tess, &sp.points, sp.closed, paint, color, map);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct IconTransform {
    tx: f32,
    ty: f32,
    scale: f32,
}

impl IconTransform {
    fn point(self, pt: Point2) -> [f32; 2] {
        [self.tx + pt.x * self.scale, self.ty + pt.y * self.scale]
    }

    fn stroke_style(
        self,
        color: Color,
        width: f32,
        cap: LineCap,
        join: LineJoin,
    ) -> StrokeStyle<'static> {
        StrokeStyle::solid(color, width * self.scale)
            .with_cap(cap)
            .with_join(join)
    }
}

struct Subpath {
    points: Vec<[f32; 2]>,
    closed: bool,
}

fn paint_subpath(
    tess: &mut FringeTessellator,
    points: &[[f32; 2]],
    closed: bool,
    paint: PaintMode,
    color: Color,
    map: IconTransform,
) {
    match paint {
        PaintMode::Fill => fill_polygon_aa(tess, points, color),
        PaintMode::Stroke(s) => {
            let style = map.stroke_style(color, s.width, s.cap, s.join);
            tess.stroke_polyline(points, closed, &style);
        }
        PaintMode::FillAndStroke(s) => {
            fill_polygon_aa(tess, points, color);
            let style = map.stroke_style(color, s.width, s.cap, s.join);
            tess.stroke_polyline(points, closed, &style);
        }
    }
}

fn flatten_path(commands: &[PathCommand], map: IconTransform) -> Vec<Subpath> {
    let mut subpaths = Vec::new();
    let mut current: Vec<[f32; 2]> = Vec::new();
    let mut cur_raw = Point2::new(0.0, 0.0);
    let mut start_raw = Point2::new(0.0, 0.0);

    for cmd in commands {
        match *cmd {
            PathCommand::MoveTo(to) => {
                if current.len() >= 2 {
                    subpaths.push(Subpath {
                        points: core::mem::take(&mut current),
                        closed: false,
                    });
                } else {
                    current.clear();
                }
                cur_raw = to;
                start_raw = to;
                current.push(map.point(to));
            }
            PathCommand::LineTo(to) => {
                if current.is_empty() {
                    current.push(map.point(cur_raw));
                }
                current.push(map.point(to));
                cur_raw = to;
            }
            PathCommand::QuadraticTo { c, to } => {
                if current.is_empty() {
                    current.push(map.point(cur_raw));
                }
                for step in 1..=BEZIER_STEPS {
                    let t = usize_to_f32(step) / usize_to_f32(BEZIER_STEPS);
                    let u = 1.0 - t;
                    let x = u * u * cur_raw.x + 2.0 * u * t * c.x + t * t * to.x;
                    let y = u * u * cur_raw.y + 2.0 * u * t * c.y + t * t * to.y;
                    current.push(map.point(Point2::new(x, y)));
                }
                cur_raw = to;
            }
            PathCommand::CubicTo { c1, c2, to } => {
                if current.is_empty() {
                    current.push(map.point(cur_raw));
                }
                for step in 1..=BEZIER_STEPS {
                    let t = usize_to_f32(step) / usize_to_f32(BEZIER_STEPS);
                    let u = 1.0 - t;
                    let x = u * u * u * cur_raw.x
                        + 3.0 * u * u * t * c1.x
                        + 3.0 * u * t * t * c2.x
                        + t * t * t * to.x;
                    let y = u * u * u * cur_raw.y
                        + 3.0 * u * u * t * c1.y
                        + 3.0 * u * t * t * c2.y
                        + t * t * t * to.y;
                    current.push(map.point(Point2::new(x, y)));
                }
                cur_raw = to;
            }
            PathCommand::ArcTo {
                rx,
                ry,
                x_rotation_deg,
                large_arc,
                sweep,
                to,
            } => {
                if current.is_empty() {
                    current.push(map.point(cur_raw));
                }
                flatten_svg_arc(
                    cur_raw,
                    to,
                    rx,
                    ry,
                    x_rotation_deg,
                    large_arc,
                    sweep,
                    map,
                    &mut current,
                );
                cur_raw = to;
            }
            PathCommand::Close => {
                if current.len() >= 2 {
                    subpaths.push(Subpath {
                        points: core::mem::take(&mut current),
                        closed: true,
                    });
                } else {
                    current.clear();
                }
                cur_raw = start_raw;
            }
        }
    }

    if current.len() >= 2 {
        subpaths.push(Subpath {
            points: current,
            closed: false,
        });
    }
    subpaths
}

/// SVG 1.1 Appendix F.6 endpoint-to-center elliptical arc conversion.
#[expect(
    clippy::too_many_arguments,
    reason = "SVG arc parameterization requires endpoint, radii, rotation, flags, transform, and output buffer"
)]
fn flatten_svg_arc(
    from: Point2,
    to: Point2,
    rx_in: f32,
    ry_in: f32,
    x_rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
    map: IconTransform,
    out: &mut Vec<[f32; 2]>,
) {
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    let dx = from.x - to.x;
    let dy = from.y - to.y;
    if dx * dx + dy * dy <= EPS * EPS {
        return;
    }
    if rx <= EPS || ry <= EPS {
        out.push(map.point(to));
        return;
    }

    let phi = x_rotation_deg.to_radians();
    let cos_phi = phi.cos();
    let sin_phi = phi.sin();

    let x1p = cos_phi * (dx * 0.5) + sin_phi * (dy * 0.5);
    let y1p = -sin_phi * (dx * 0.5) + cos_phi * (dy * 0.5);

    let x1p_sq = x1p * x1p;
    let y1p_sq = y1p * y1p;
    let mut rx_sq = rx * rx;
    let mut ry_sq = ry * ry;

    let lambda = x1p_sq / rx_sq + y1p_sq / ry_sq;
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
        rx_sq = rx * rx;
        ry_sq = ry * ry;
    }

    let num = (rx_sq * ry_sq - rx_sq * y1p_sq - ry_sq * x1p_sq).max(0.0);
    let den = (rx_sq * y1p_sq + ry_sq * x1p_sq).max(EPS);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();

    let cxp = coef * ((rx * y1p) / ry);
    let cyp = coef * (-(ry * x1p) / rx);

    let mx = 0.5 * (from.x + to.x);
    let my = 0.5 * (from.y + to.y);
    let cx = cos_phi * cxp - sin_phi * cyp + mx;
    let cy = sin_phi * cxp + cos_phi * cyp + my;

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;

    let theta1 = vec_angle(1.0, 0.0, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += TAU;
    }

    let screen_r = rx.max(ry) * map.scale;
    let arc_len = dtheta.abs() * screen_r;
    let raw_steps = (arc_len / 1.5).ceil();
    let steps = f32_to_usize_clamped(raw_steps, 4, 48);

    for step in 1..=steps {
        let t = usize_to_f32(step) / usize_to_f32(steps);
        let theta = theta1 + dtheta * t;
        let ct = theta.cos();
        let st = theta.sin();
        let x = cos_phi * (rx * ct) - sin_phi * (ry * st) + cx;
        let y = sin_phi * (rx * ct) + cos_phi * (ry * st) + cy;
        out.push(map.point(Point2::new(x, y)));
    }
}

fn vec_angle(ux: f32, uy: f32, vx: f32, vy: f32) -> f32 {
    let dot = ux * vx + uy * vy;
    let cross = ux * vy - uy * vx;
    cross.atan2(dot).clamp(-PI, PI)
}

/// Fills an arbitrary simple polygon (convex or concave) with ear clipping and an AA fringe skirt.
fn fill_polygon_aa(tess: &mut FringeTessellator, raw: &[[f32; 2]], color: Color) {
    let color = clamp_color(color);
    if raw.len() < 3 || color.a <= 0.0 {
        return;
    }

    // Deduplicate consecutive/closing coincident points.
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(raw.len());
    for &p in raw {
        if !p[0].is_finite() || !p[1].is_finite() {
            continue;
        }
        if let Some(prev) = pts.last() {
            let dx = p[0] - prev[0];
            let dy = p[1] - prev[1];
            if dx * dx + dy * dy <= 1e-6 {
                continue;
            }
        }
        pts.push(p);
    }
    if pts.len() >= 2
        && let (Some(first), Some(last)) = (pts.first(), pts.last())
    {
        let dx = last[0] - first[0];
        let dy = last[1] - first[1];
        if dx * dx + dy * dy <= 1e-6 {
            let _ = pts.pop();
        }
    }
    let n = pts.len();
    if n < 3 {
        return;
    }

    let area = signed_area(&pts);
    if area.abs() <= 1e-5 {
        return;
    }
    // Ensure CCW winding in math coords (y-down screen coords: positive area means CW visually).
    if area < 0.0 {
        pts.reverse();
    }

    // Compute outward normals for each vertex (with positive signed_area, right-hand normal points outward).
    let mut normals: Vec<[f32; 2]> = Vec::with_capacity(n);
    for i in 0..n {
        let prev_i = if i == 0 { n - 1 } else { i - 1 };
        let next_i = if i + 1 == n { 0 } else { i + 1 };
        let (Some(&prev), Some(&curr), Some(&next)) =
            (pts.get(prev_i), pts.get(i), pts.get(next_i))
        else {
            return;
        };
        let n0 = edge_outward_normal(prev, curr);
        let n1 = edge_outward_normal(curr, next);
        let bx = n0[0] + n1[0];
        let by = n0[1] + n1[1];
        let bl = (bx * bx + by * by).sqrt();
        if bl > EPS {
            normals.push([bx / bl, by / bl]);
        } else {
            normals.push(n0);
        }
    }

    // Emit inset core vertices for ear clipping and outer fringe vertices.
    let mut inner_ids: Vec<u32> = Vec::with_capacity(n);
    let mut outer_ids: Vec<u32> = Vec::with_capacity(n);
    let transparent = Color::new(color.r, color.g, color.b, 0.0);

    for (p, norm) in pts.iter().zip(normals.iter()) {
        let ip = [p[0] - norm[0] * INSET, p[1] - norm[1] * INSET];
        let op = [p[0] + norm[0] * INSET, p[1] + norm[1] * INSET];
        let (Some(ii), Some(oi)) = (
            tess.push_raw_vertex(ip[0], ip[1], color),
            tess.push_raw_vertex(op[0], op[1], transparent),
        ) else {
            return;
        };
        inner_ids.push(ii);
        outer_ids.push(oi);
    }

    // Triangulate core via ear clipping on original (non-self-intersecting) boundary.
    let tris = ear_clip(&pts);
    for (a, b, c) in tris {
        if let (Some(&ia), Some(&ib), Some(&ic)) =
            (inner_ids.get(a), inner_ids.get(b), inner_ids.get(c))
        {
            tess.push_raw_tri(ia, ib, ic);
        }
    }

    // Outer AA fringe skirt.
    for i in 0..n {
        let j = if i + 1 == n { 0 } else { i + 1 };
        if let (Some(&i0), Some(&o0), Some(&i1), Some(&o1)) = (
            inner_ids.get(i),
            outer_ids.get(i),
            inner_ids.get(j),
            outer_ids.get(j),
        ) {
            tess.push_raw_tri(i0, o0, i1);
            tess.push_raw_tri(o0, o1, i1);
        }
    }
}

fn edge_outward_normal(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = (dx * dx + dy * dy).sqrt();
    if len <= EPS {
        return [0.0, 1.0];
    }
    // For positive signed_area (shoelace sum(x0*y1 - x1*y0)), outward normal is (dy, -dx)/len.
    [dy / len, -dx / len]
}

fn signed_area(pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    let mut sum = 0.0_f32;
    for i in 0..n {
        let j = if i + 1 == n { 0 } else { i + 1 };
        if let (Some(a), Some(b)) = (pts.get(i), pts.get(j)) {
            sum += a[0] * b[1] - b[0] * a[1];
        }
    }
    0.5 * sum
}

fn cross2(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn point_in_triangle(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let c1 = cross2(a, b, p);
    let c2 = cross2(b, c, p);
    let c3 = cross2(c, a, p);
    let has_neg = c1 < -EPS || c2 < -EPS || c3 < -EPS;
    let has_pos = c1 > EPS || c2 > EPS || c3 > EPS;
    !(has_neg && has_pos)
}

/// Simple ear-clipping triangulator for positively oriented simple polygons.
fn ear_clip(pts: &[[f32; 2]]) -> Vec<(usize, usize, usize)> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let mut remaining: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n.saturating_sub(2));
    let mut guard = n.saturating_mul(n).saturating_add(8);

    while remaining.len() > 3 && guard > 0 {
        guard -= 1;
        let len = remaining.len();
        let mut clipped = false;
        for idx in 0..len {
            let prev_idx = if idx == 0 { len - 1 } else { idx - 1 };
            let next_idx = if idx + 1 == len { 0 } else { idx + 1 };
            let (Some(&ip), Some(&ic), Some(&inext)) = (
                remaining.get(prev_idx),
                remaining.get(idx),
                remaining.get(next_idx),
            ) else {
                break;
            };
            let (Some(&a), Some(&b), Some(&c)) = (pts.get(ip), pts.get(ic), pts.get(inext)) else {
                break;
            };
            if cross2(a, b, c) <= EPS {
                continue;
            }
            let mut contains_other = false;
            for &other_i in &remaining {
                if other_i == ip || other_i == ic || other_i == inext {
                    continue;
                }
                if let Some(&p) = pts.get(other_i)
                    && point_in_triangle(p, a, b, c)
                {
                    contains_other = true;
                    break;
                }
            }
            if !contains_other {
                tris.push((ip, ic, inext));
                let _ = remaining.remove(idx);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }

    if remaining.len() == 3
        && let (Some(&a), Some(&b), Some(&c)) =
            (remaining.first(), remaining.get(1), remaining.get(2))
    {
        tris.push((a, b, c));
    } else if remaining.len() > 3
        && let Some(&root) = remaining.first()
    {
        for w in remaining
            .iter()
            .skip(1)
            .copied()
            .collect::<Vec<_>>()
            .windows(2)
        {
            if let (Some(&b), Some(&c)) = (w.first(), w.get(1)) {
                tris.push((root, b, c));
            }
        }
    }
    tris
}

fn usize_to_f32(v: usize) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Curve subdivision step counts are <= 48"
    )]
    {
        v as f32
    }
}

fn f32_to_usize_clamped(v: f32, lo: usize, hi: usize) -> usize {
    if !v.is_finite() {
        return lo;
    }
    let lo_f = usize_to_f32(lo);
    let hi_f = usize_to_f32(hi);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Value is clamped to non-negative [lo, hi] <= 48 before conversion"
    )]
    {
        v.clamp(lo_f, hi_f) as usize
    }
}
