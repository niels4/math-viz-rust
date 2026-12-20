//! Stroke geometry generation (caps, joins, miter limits, arcs, and dashing) for [`FringeTessellator`].

use core::f32::consts::PI;

use mv_theme::{Color, LineCap, LineJoin};

use crate::fringe::{
    Edge, FringeTessellator, INSET, f32_to_usize_clamped, f64_to_f32, usize_to_f32,
};
use crate::types::{DashPattern, Draw2d, StrokeStyle, clamp_color};

const MAX_ARC_SEGS: usize = 24;
const MAX_DASH_EMITTED: usize = 50_000;

/// Resolved stroke parameters passed into the ribbon/fringe builder.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StrokeSpec {
    pub half_w: f32,
    pub color: Color,
    pub cap: LineCap,
    pub join: LineJoin,
    pub miter_limit: f32,
    pub closed: bool,
}

impl StrokeSpec {
    pub const fn from_style(
        style: &StrokeStyle<'_>,
        half_w: f32,
        color: Color,
        alpha: f32,
        closed: bool,
    ) -> Self {
        Self {
            half_w,
            color: color.with_alpha(alpha),
            cap: style.cap,
            join: style.join,
            miter_limit: style.miter_limit,
            closed,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CornerQuery {
    p: [f32; 2],
    h: f32,
    na: [f32; 2],
    nb: [f32; 2],
    d0: [f32; 2],
    d1: [f32; 2],
    miter_limit: f32,
}

impl FringeTessellator {
    pub(crate) fn stroke_internal(&mut self, pts: &[[f32; 2]], spec: StrokeSpec) {
        let n = pts.len();
        if n < 2 || (spec.closed && n < 3) {
            return;
        }
        let h = spec.half_w;
        let color = spec.color;
        let core = (h - INSET) > 0.001;
        let cap_round = !spec.closed && matches!(spec.cap, LineCap::Round);
        let cap_square = !spec.closed && matches!(spec.cap, LineCap::Square);
        let safe_miter = if spec.miter_limit.is_finite() && spec.miter_limit >= 1.0 {
            spec.miter_limit
        } else {
            StrokeStyle::DEFAULT_MITER_LIMIT
        };

        let mut edges_l = core::mem::take(&mut self.edges_l);
        let mut edges_r = core::mem::take(&mut self.edges_r);
        let mut edges_loop = core::mem::take(&mut self.edges_loop);
        edges_l.clear();
        edges_r.clear();
        edges_loop.clear();

        let mut cap_start: Vec<Edge> = Vec::new();
        let mut cap_end: Vec<Edge> = Vec::new();
        let mut prev_l: Option<Edge> = None;
        let mut prev_r: Option<Edge> = None;
        let mut first_l: Option<Edge> = None;
        let mut first_r: Option<Edge> = None;

        for i in 0..n {
            let is_start = !spec.closed && i == 0;
            let is_end = !spec.closed && i + 1 == n;
            let iprev = if spec.closed {
                if i == 0 { n - 1 } else { i - 1 }
            } else {
                i.saturating_sub(1)
            };
            let inext = if spec.closed {
                if i + 1 == n { 0 } else { i + 1 }
            } else {
                (i + 1).min(n - 1)
            };
            let Some(&p) = pts.get(i) else {
                break;
            };
            let mut px = p[0];
            let mut py = p[1];

            let (dix, diy) = if !is_start {
                pts.get(iprev)
                    .map_or((1.0, 0.0), |&prev_p| leg_dir(prev_p, p))
            } else {
                (0.0, 0.0)
            };
            let (dox, doy) = if !is_end {
                pts.get(inext)
                    .map_or((1.0, 0.0), |&next_p| leg_dir(p, next_p))
            } else {
                (0.0, 0.0)
            };

            let e_l: Edge;
            let e_r: Edge;
            let x_l: Edge;
            let x_r: Edge;
            let mut spike = false;
            let mut bevel_tri: Option<(Edge, Edge, Edge)> = None;
            let mut fan_range: Option<(bool, usize, usize)> = None;

            if is_start || is_end {
                let (dx, dy) = if is_start { (dox, doy) } else { (dix, diy) };
                if cap_square {
                    if is_start {
                        px -= dx * h;
                        py -= dy * h;
                    } else {
                        px += dx * h;
                        py += dy * h;
                    }
                }
                let qx = -dy;
                let qy = dx;
                e_l = Edge::new(px + qx * h, py + qy * h, qx, qy);
                e_r = Edge::new(px - qx * h, py - qy * h, -qx, -qy);
                edges_l.push(e_l);
                edges_r.push(e_r);
                x_l = e_l;
                x_r = e_r;
                if cap_round {
                    if is_start {
                        cap_start = build_cap([px, py], h, [-qx, -qy], [-dx, -dy]);
                    } else {
                        cap_end = build_cap([px, py], h, [qx, qy], [dx, dy]);
                    }
                }
            } else {
                let q0 = [-diy, dix];
                let q1 = [-doy, dox];
                let turn = dix * doy - diy * dox;
                let dot = dix * dox + diy * doy;

                if dot > 0.999_999_5 {
                    e_l = Edge::new(px + q0[0] * h, py + q0[1] * h, q0[0], q0[1]);
                    e_r = Edge::new(px - q0[0] * h, py - q0[1] * h, -q0[0], -q0[1]);
                    edges_l.push(e_l);
                    edges_r.push(e_r);
                    x_l = e_l;
                    x_r = e_r;
                } else if dot < -0.999_999_5 {
                    e_l = Edge::new(px + q0[0] * h, py + q0[1] * h, q0[0], q0[1]);
                    x_l = Edge::new(px + q1[0] * h, py + q1[1] * h, q1[0], q1[1]);
                    e_r = Edge::new(px - q0[0] * h, py - q0[1] * h, -q0[0], -q0[1]);
                    x_r = Edge::new(px - q1[0] * h, py - q1[1] * h, -q1[0], -q1[1]);
                    edges_l.push(e_l);
                    edges_l.push(x_l);
                    edges_r.push(e_r);
                    edges_r.push(x_r);
                    spike = true;
                } else if turn > 0.0 {
                    let inner = miter_edge(CornerQuery {
                        p: [px, py],
                        h,
                        na: q0,
                        nb: q1,
                        d0: [dix, diy],
                        d1: [dox, doy],
                        miter_limit: StrokeStyle::DEFAULT_MITER_LIMIT,
                    });
                    edges_l.push(inner);
                    e_l = inner;
                    x_l = inner;
                    let outer_q = CornerQuery {
                        p: [px, py],
                        h,
                        na: [-q0[0], -q0[1]],
                        nb: [-q1[0], -q1[1]],
                        d0: [dix, diy],
                        d1: [dox, doy],
                        miter_limit: safe_miter,
                    };
                    match spec.join {
                        LineJoin::Round => {
                            let sweep = (q0[0] * q1[1] - q0[1] * q1[0])
                                .atan2(q0[0] * q1[0] + q0[1] * q1[1]);
                            let (a0, a1) =
                                arc_append(&mut edges_r, [px, py], h, [-q0[0], -q0[1]], sweep);
                            e_r = edges_r.get(a0).copied().unwrap_or(inner);
                            x_r = edges_r.get(a1).copied().unwrap_or(inner);
                            fan_range = Some((false, a0, a1));
                        }
                        LineJoin::Miter => {
                            if let Some(m) = try_miter_outer(outer_q) {
                                edges_r.push(m);
                                e_r = m;
                                x_r = m;
                            } else {
                                e_r = Edge::new(px - q0[0] * h, py - q0[1] * h, -q0[0], -q0[1]);
                                x_r = Edge::new(px - q1[0] * h, py - q1[1] * h, -q1[0], -q1[1]);
                                edges_r.push(e_r);
                                edges_r.push(x_r);
                                bevel_tri = Some((e_l, e_r, x_r));
                            }
                        }
                        LineJoin::Bevel => {
                            e_r = Edge::new(px - q0[0] * h, py - q0[1] * h, -q0[0], -q0[1]);
                            x_r = Edge::new(px - q1[0] * h, py - q1[1] * h, -q1[0], -q1[1]);
                            edges_r.push(e_r);
                            edges_r.push(x_r);
                            bevel_tri = Some((e_l, e_r, x_r));
                        }
                    }
                } else {
                    let inner = miter_edge(CornerQuery {
                        p: [px, py],
                        h,
                        na: [-q0[0], -q0[1]],
                        nb: [-q1[0], -q1[1]],
                        d0: [dix, diy],
                        d1: [dox, doy],
                        miter_limit: StrokeStyle::DEFAULT_MITER_LIMIT,
                    });
                    edges_r.push(inner);
                    e_r = inner;
                    x_r = inner;
                    let outer_q = CornerQuery {
                        p: [px, py],
                        h,
                        na: q0,
                        nb: q1,
                        d0: [dix, diy],
                        d1: [dox, doy],
                        miter_limit: safe_miter,
                    };
                    match spec.join {
                        LineJoin::Round => {
                            let sweep = (q0[0] * q1[1] - q0[1] * q1[0])
                                .atan2(q0[0] * q1[0] + q0[1] * q1[1]);
                            let (a0, a1) = arc_append(&mut edges_l, [px, py], h, q0, sweep);
                            e_l = edges_l.get(a0).copied().unwrap_or(inner);
                            x_l = edges_l.get(a1).copied().unwrap_or(inner);
                            fan_range = Some((true, a0, a1));
                        }
                        LineJoin::Miter => {
                            if let Some(m) = try_miter_outer(outer_q) {
                                edges_l.push(m);
                                e_l = m;
                                x_l = m;
                            } else {
                                e_l = Edge::new(px + q0[0] * h, py + q0[1] * h, q0[0], q0[1]);
                                x_l = Edge::new(px + q1[0] * h, py + q1[1] * h, q1[0], q1[1]);
                                edges_l.push(e_l);
                                edges_l.push(x_l);
                                bevel_tri = Some((e_l, e_r, x_l));
                            }
                        }
                        LineJoin::Bevel => {
                            e_l = Edge::new(px + q0[0] * h, py + q0[1] * h, q0[0], q0[1]);
                            x_l = Edge::new(px + q1[0] * h, py + q1[1] * h, q1[0], q1[1]);
                            edges_l.push(e_l);
                            edges_l.push(x_l);
                            bevel_tri = Some((e_l, e_r, x_l));
                        }
                    }
                }
            }

            if i == 0 {
                first_l = Some(e_l);
                first_r = Some(e_r);
            } else if core && let (Some(pl), Some(pr)) = (prev_l, prev_r) {
                let _ = self.core_quad(pl, pr, e_l, e_r, color);
            }

            if core && !is_start && !is_end {
                if spike {
                    let _ = self.core_quad(e_l, e_r, x_l, x_r, color);
                } else if let Some((a, b, c)) = bevel_tri {
                    let _ = self.core_tri(a, b, c, color);
                } else if let Some((fan_l, a0, a1)) = fan_range {
                    let slice = if fan_l {
                        edges_l.get(a0..=a1)
                    } else {
                        edges_r.get(a0..=a1)
                    };
                    if let Some(arc) = slice {
                        let inner_tri = if fan_l {
                            arc.first().zip(arc.last()).map(|(&s, &e)| [s, e_r, e])
                        } else {
                            arc.first().zip(arc.last()).map(|(&s, &e)| [s, e_l, e])
                        };
                        let _ = self.core_fan([px, py], arc, color);
                        if let Some(tri) = inner_tri {
                            let _ = self.core_fan([px, py], &tri, color);
                        }
                    }
                }
            }

            prev_l = Some(x_l);
            prev_r = Some(x_r);
        }

        if spec.closed {
            if core
                && let (Some(pl), Some(pr), Some(fl), Some(fr)) = (prev_l, prev_r, first_l, first_r)
            {
                let _ = self.core_quad(pl, pr, fl, fr, color);
            }
            let _ = self.emit_loop_buf(&mut edges_l, color);
            let _ = self.emit_loop_buf(&mut edges_r, color);
        } else {
            if core && cap_round {
                if cap_start.len() > 1
                    && let Some(&p0) = pts.first()
                {
                    let _ = self.core_fan(p0, &cap_start, color);
                }
                if cap_end.len() > 1
                    && let Some(&pn) = pts.last()
                {
                    let _ = self.core_fan(pn, &cap_end, color);
                }
            }

            edges_loop.extend_from_slice(&edges_l);
            if !cap_end.is_empty() {
                edges_loop.extend(cap_end.iter().skip(1).copied());
                edges_loop.extend(edges_r.iter().rev().skip(1).copied());
            } else {
                edges_loop.extend(edges_r.iter().rev().copied());
            }
            if !cap_start.is_empty() {
                edges_loop.extend(cap_start.iter().skip(1).copied());
            }
            let _ = self.emit_loop_buf(&mut edges_loop, color);
        }

        self.edges_l = edges_l;
        self.edges_r = edges_r;
        self.edges_loop = edges_loop;
    }

    pub(crate) fn stroke_dashed(
        &mut self,
        pts: &[[f32; 2]],
        style: &StrokeStyle<'_>,
        dash: DashPattern<'_>,
    ) {
        let color = clamp_color(style.color);
        let (half_w, alpha) = Self::effective_stroke(style.width, color);
        if alpha <= 0.0 || pts.len() < 2 {
            return;
        }
        let segs = dash.segments;
        if segs.is_empty() {
            let mut solid = *style;
            solid.dash = None;
            self.stroke_polyline(pts, false, &solid);
            return;
        }

        let mut period = 0.0_f64;
        for &d in segs {
            if d.is_finite() && d > 0.0 {
                period += f64::from(d);
            }
        }
        if period <= 1e-6 {
            let mut solid = *style;
            solid.dash = None;
            self.stroke_polyline(pts, false, &solid);
            return;
        }

        let cycle_len = if segs.len().is_multiple_of(2) {
            segs.len()
        } else {
            period *= 2.0;
            segs.len() * 2
        };

        let raw_off = if dash.offset.is_finite() {
            f64::from(dash.offset)
        } else {
            0.0
        };
        let mut offset = raw_off % period;
        if offset < 0.0 {
            offset += period;
        }
        let mut dash_idx = 0usize;
        let mut rem = seg_len_at(segs, 0);
        let mut wrap_guard = cycle_len.saturating_add(4);
        while offset >= rem && rem >= 0.0 && wrap_guard > 0 {
            wrap_guard -= 1;
            offset -= rem;
            dash_idx = (dash_idx + 1) % cycle_len;
            rem = seg_len_at(segs, dash_idx % segs.len());
        }
        rem -= offset;

        let spec = StrokeSpec::from_style(style, half_w, color, alpha, false);
        let cap_round = matches!(style.cap, LineCap::Round);
        let mut chain = core::mem::take(&mut self.chain);
        chain.clear();
        let mut emitted = 0usize;

        for pair in pts.windows(2) {
            if emitted >= MAX_DASH_EMITTED {
                break;
            }
            let (Some(&p0), Some(&p1)) = (pair.first(), pair.get(1)) else {
                continue;
            };
            if !p0[0].is_finite() || !p0[1].is_finite() || !p1[0].is_finite() || !p1[1].is_finite()
            {
                if !cap_round && chain.len() >= 2 {
                    self.stroke_internal(&chain, spec);
                    chain.clear();
                }
                continue;
            }
            let dx = f64::from(p1[0]) - f64::from(p0[0]);
            let dy = f64::from(p1[1]) - f64::from(p0[1]);
            let seg_len = dx.hypot(dy);
            if seg_len <= 1e-6 || !seg_len.is_finite() {
                continue;
            }
            let mut pos = 0.0_f64;
            while pos < seg_len - 1e-6 && emitted < MAX_DASH_EMITTED {
                let step = rem.max(0.0).min(seg_len - pos);
                let t0 = pos / seg_len;
                let t1 = (pos + step) / seg_len;
                let a = [p0[0] + f64_to_f32(t0 * dx), p0[1] + f64_to_f32(t0 * dy)];
                let b = [p0[0] + f64_to_f32(t1 * dx), p0[1] + f64_to_f32(t1 * dy)];
                if dash_idx.is_multiple_of(2) && step > 1e-4 {
                    if cap_round {
                        self.stroke_internal(&[a, b], spec);
                        emitted += 1;
                    } else {
                        if let Some(&last) = chain.last() {
                            let ex = a[0] - last[0];
                            let ey = a[1] - last[1];
                            if ex * ex + ey * ey > 1e-6 {
                                if chain.len() >= 2 {
                                    self.stroke_internal(&chain, spec);
                                    emitted += 1;
                                }
                                chain.clear();
                            }
                        }
                        if chain.is_empty() {
                            chain.push(a);
                        }
                        chain.push(b);
                    }
                } else if !cap_round && chain.len() >= 2 {
                    self.stroke_internal(&chain, spec);
                    chain.clear();
                    emitted += 1;
                }
                pos += step;
                rem -= step;
                let mut adv_guard = cycle_len.saturating_add(4);
                while rem <= 1e-6 && adv_guard > 0 {
                    adv_guard -= 1;
                    dash_idx = (dash_idx + 1) % cycle_len;
                    rem += seg_len_at(segs, dash_idx % segs.len()).max(0.0);
                }
                if step <= 1e-9 && rem <= 1e-6 {
                    break;
                }
            }
        }
        if !cap_round && chain.len() >= 2 {
            self.stroke_internal(&chain, spec);
        }
        self.chain = chain;
    }
}

fn seg_len_at(segs: &[f32], idx: usize) -> f64 {
    segs.get(idx)
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .map_or(0.0, f64::from)
}

fn leg_dir(a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let vx = b[0] - a[0];
    let vy = b[1] - a[1];
    let len = (vx * vx + vy * vy).sqrt();
    if len > 0.0 && len.is_finite() {
        (vx / len, vy / len)
    } else {
        (1.0, 0.0)
    }
}

fn intersect(a: [f32; 2], d0: [f32; 2], b: [f32; 2], d1: [f32; 2]) -> Option<[f32; 2]> {
    let den = d0[0] * d1[1] - d0[1] * d1[0];
    if den.abs() < 1e-6 || !den.is_finite() {
        return None;
    }
    let ex = b[0] - a[0];
    let ey = b[1] - a[1];
    let t = (ex * d1[1] - ey * d1[0]) / den;
    let ox = a[0] + d0[0] * t;
    let oy = a[1] + d0[1] * t;
    if ox.is_finite() && oy.is_finite() {
        Some([ox, oy])
    } else {
        None
    }
}

fn miter_edge(q: CornerQuery) -> Edge {
    if let Some(m) = try_miter_outer(q) {
        return m;
    }
    let mut bx = q.na[0] + q.nb[0];
    let mut by = q.na[1] + q.nb[1];
    let bl = (bx * bx + by * by).sqrt();
    if bl > 1e-6 {
        bx /= bl;
        by /= bl;
    } else {
        bx = q.na[0];
        by = q.na[1];
    }
    Edge::new(q.p[0] + bx * q.h, q.p[1] + by * q.h, bx, by)
}

fn try_miter_outer(q: CornerQuery) -> Option<Edge> {
    let pa = [q.p[0] + q.na[0] * q.h, q.p[1] + q.na[1] * q.h];
    let pb = [q.p[0] + q.nb[0] * q.h, q.p[1] + q.nb[1] * q.h];
    let m = intersect(pa, q.d0, pb, q.d1)?;
    let rx = m[0] - q.p[0];
    let ry = m[1] - q.p[1];
    let limit = q.miter_limit * q.h;
    if rx * rx + ry * ry <= limit * limit {
        let bx = q.na[0] + q.nb[0];
        let by = q.na[1] + q.nb[1];
        let bl = (bx * bx + by * by).sqrt();
        if bl > 1e-6 {
            return Some(Edge::new(m[0], m[1], bx / bl, by / bl));
        }
    }
    None
}

fn arc_append(
    buf: &mut Vec<Edge>,
    center: [f32; 2],
    h: f32,
    q: [f32; 2],
    sweep: f32,
) -> (usize, usize) {
    let k = f32_to_usize_clamped((sweep.abs() * h / 0.35).ceil(), 1, MAX_ARC_SEGS);
    let base = q[1].atan2(q[0]);
    let first = buf.len();
    let inv_k = 1.0 / usize_to_f32(k);
    for j in 0..=k {
        let ang = base + sweep * usize_to_f32(j) * inv_k;
        let ca = ang.cos();
        let sa = ang.sin();
        buf.push(Edge::new(center[0] + h * ca, center[1] + h * sa, ca, sa));
    }
    (first, buf.len().saturating_sub(1))
}

fn build_cap(center: [f32; 2], h: f32, start_n: [f32; 2], back_dir: [f32; 2]) -> Vec<Edge> {
    let k = f32_to_usize_clamped((h * PI / 0.35).ceil(), 4, MAX_ARC_SEGS);
    let a0 = start_n[1].atan2(start_n[0]);
    let ab = back_dir[1].atan2(back_dir[0]);
    let mut ccw = ab - a0;
    while ccw < 0.0 {
        ccw += core::f32::consts::TAU;
    }
    while ccw >= core::f32::consts::TAU {
        ccw -= core::f32::consts::TAU;
    }
    let dir = if ccw < PI { 1.0 } else { -1.0 };
    let inv_k = 1.0 / usize_to_f32(k);
    let mut out = Vec::with_capacity(k + 1);
    for j in 0..=k {
        let ang = a0 + dir * PI * usize_to_f32(j) * inv_k;
        let ca = ang.cos();
        let sa = ang.sin();
        out.push(Edge::new(center[0] + h * ca, center[1] + h * sa, ca, sa));
    }
    out
}
