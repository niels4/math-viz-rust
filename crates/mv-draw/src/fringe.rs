//! Safe-Rust port of the `fringe` antialiasing vector tessellator (`/opt/dev/agent/src/sdl3-lab/src/vg.c`).

use core::f32::consts::{FRAC_PI_2, PI, TAU};

use mv_theme::{Color, IconId, LineCap, LineJoin};

use crate::fringe_stroke::StrokeSpec;
use crate::icon_tess::tessellate_icon;
use crate::types::{Draw2d, Mesh, Rect, StrokeStyle, Vertex, clamp_color, clamp_unit};

pub(crate) const INSET: f32 = 0.5;
const EPS_SQ: f32 = 1e-8;
const MAX_CORNER_SEGS: usize = 24;
const SHADOW_RINGS: usize = 10;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Edge {
    pub x: f32,
    pub y: f32,
    pub nx: f32,
    pub ny: f32,
    pub io: f32,
}

impl Edge {
    pub const fn new(x: f32, y: f32, nx: f32, ny: f32) -> Self {
        Self {
            x,
            y,
            nx,
            ny,
            io: INSET,
        }
    }
}

/// Safe-Rust antialiased geometry tessellator implementing [`Draw2d`].
#[derive(Debug, Default)]
pub struct FringeTessellator {
    mesh: Mesh,
    pub(crate) edges_l: Vec<Edge>,
    pub(crate) edges_r: Vec<Edge>,
    pub(crate) edges_loop: Vec<Edge>,
    work: Vec<[f32; 2]>,
    pub(crate) chain: Vec<[f32; 2]>,
}

impl FringeTessellator {
    /// Creates an empty tessellator with default scratch capacity.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mesh: Mesh::new(),
            edges_l: Vec::with_capacity(256),
            edges_r: Vec::with_capacity(256),
            edges_loop: Vec::with_capacity(256),
            work: Vec::with_capacity(256),
            chain: Vec::with_capacity(256),
        }
    }

    /// Clears the accumulated mesh while keeping scratch and mesh allocations.
    pub fn begin(&mut self) {
        self.mesh.clear();
    }

    /// Takes the accumulated [`Mesh`], leaving the tessellator empty and ready for reuse.
    #[must_use]
    pub fn take_mesh(&mut self) -> Mesh {
        core::mem::take(&mut self.mesh)
    }

    /// Borrows the currently accumulated [`Mesh`].
    #[must_use]
    pub const fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    /// Computes effective `(half_width, alpha)` applying `epaint` sub-1px thin-line attenuation.
    ///
    /// When `width < 1.0`, clamps stroke geometry to 1px (`half_w = 0.5`) and scales alpha by `width`.
    #[must_use]
    pub fn effective_stroke(width: f32, color: Color) -> (f32, f32) {
        let base_a = clamp_unit(color.a);
        if !width.is_finite() || width <= 0.0 || base_a <= 0.0 {
            return (0.0, 0.0);
        }
        if width < 1.0 {
            (0.5, clamp_unit(base_a * width))
        } else {
            (0.5 * width, base_a)
        }
    }

    pub(crate) fn push_raw_vertex(&mut self, x: f32, y: f32, color: Color) -> Option<u32> {
        self.mesh.push_vertex(Vertex::new(x, y, color))
    }

    pub(crate) fn push_raw_tri(&mut self, a: u32, b: u32, c: u32) -> bool {
        self.mesh.push_tri(a, b, c)
    }

    pub(crate) fn core_quad(&mut self, a: Edge, b: Edge, c: Edge, d: Edge, color: Color) -> bool {
        let (Some(i0), Some(i1), Some(i2), Some(i3)) = (
            self.push_raw_vertex(a.x - a.nx * a.io, a.y - a.ny * a.io, color),
            self.push_raw_vertex(b.x - b.nx * b.io, b.y - b.ny * b.io, color),
            self.push_raw_vertex(c.x - c.nx * c.io, c.y - c.ny * c.io, color),
            self.push_raw_vertex(d.x - d.nx * d.io, d.y - d.ny * d.io, color),
        ) else {
            return false;
        };
        self.push_raw_tri(i0, i1, i2) && self.push_raw_tri(i1, i3, i2)
    }

    pub(crate) fn core_tri(&mut self, a: Edge, b: Edge, c: Edge, color: Color) -> bool {
        let (Some(i0), Some(i1), Some(i2)) = (
            self.push_raw_vertex(a.x - a.nx * a.io, a.y - a.ny * a.io, color),
            self.push_raw_vertex(b.x - b.nx * b.io, b.y - b.ny * b.io, color),
            self.push_raw_vertex(c.x - c.nx * c.io, c.y - c.ny * c.io, color),
        ) else {
            return false;
        };
        self.push_raw_tri(i0, i1, i2)
    }

    pub(crate) fn core_fan(&mut self, center: [f32; 2], arc: &[Edge], color: Color) -> bool {
        if arc.len() < 2 {
            return true;
        }
        let Some(ic) = self.push_raw_vertex(center[0], center[1], color) else {
            return false;
        };
        let mut prev: Option<u32> = None;
        for edge in arc {
            let px = edge.x - edge.nx * edge.io;
            let py = edge.y - edge.ny * edge.io;
            let Some(cur) = self.push_raw_vertex(px, py, color) else {
                return false;
            };
            if let Some(p) = prev
                && !self.push_raw_tri(ic, p, cur)
            {
                return false;
            }
            prev = Some(cur);
        }
        true
    }

    pub(crate) fn emit_loop_buf(&mut self, buf: &mut Vec<Edge>, color: Color) -> bool {
        if buf.len() >= 2 {
            let mut write = 1usize;
            for read in 1..buf.len() {
                if let (Some(&cur), Some(&prev)) = (buf.get(read), buf.get(write - 1)) {
                    let dx = cur.x - prev.x;
                    let dy = cur.y - prev.y;
                    if dx * dx + dy * dy > EPS_SQ {
                        if let Some(slot) = buf.get_mut(write) {
                            *slot = cur;
                        }
                        write += 1;
                    }
                }
            }
            buf.truncate(write);
        }
        self.fringe_loop(buf, color)
    }

    fn fringe_loop(&mut self, loop_edges: &[Edge], color: Color) -> bool {
        let n = loop_edges.len();
        if n < 2 {
            return true;
        }
        let transparent = color.with_alpha(0.0);
        let mut ids: Vec<(u32, u32)> = Vec::with_capacity(n);
        for edge in loop_edges {
            let (Some(ii), Some(io)) = (
                self.push_raw_vertex(
                    edge.x - edge.nx * edge.io,
                    edge.y - edge.ny * edge.io,
                    color,
                ),
                self.push_raw_vertex(
                    edge.x + edge.nx * INSET,
                    edge.y + edge.ny * INSET,
                    transparent,
                ),
            ) else {
                return false;
            };
            ids.push((ii, io));
        }
        for j in 0..n {
            let k = if j + 1 == n { 0 } else { j + 1 };
            let (Some(ej), Some(ek), Some(&(i0, o0)), Some(&(i1, o1))) =
                (loop_edges.get(j), loop_edges.get(k), ids.get(j), ids.get(k))
            else {
                return false;
            };
            let dx = ek.x - ej.x;
            let dy = ek.y - ej.y;
            if dx * dx + dy * dy < 1e-6 {
                continue;
            }
            if !self.push_raw_tri(i0, o0, i1) || !self.push_raw_tri(o0, o1, i1) {
                return false;
            }
        }
        true
    }

    fn fill_fan(&mut self, center: [f32; 2], rim: &[Edge], inset: bool, color: Color) -> bool {
        let n = rim.len();
        if n < 3 {
            return true;
        }
        let Some(ic) = self.push_raw_vertex(center[0], center[1], color) else {
            return false;
        };
        let mut ring: Vec<u32> = Vec::with_capacity(n);
        for edge in rim {
            let x = if inset {
                edge.x - edge.nx * edge.io
            } else {
                edge.x
            };
            let y = if inset {
                edge.y - edge.ny * edge.io
            } else {
                edge.y
            };
            let Some(idx) = self.push_raw_vertex(x, y, color) else {
                return false;
            };
            ring.push(idx);
        }
        for j in 0..n {
            let k = if j + 1 == n { 0 } else { j + 1 };
            if let (Some(&a), Some(&b)) = (ring.get(j), ring.get(k))
                && !self.push_raw_tri(ic, a, b)
            {
                return false;
            }
        }
        true
    }

    fn fill_poly_internal(&mut self, pts: &[[f32; 2]], color: Color) {
        let n = pts.len();
        if n < 3 || color.a <= 0.0 {
            return;
        }
        let inv_n = 1.0 / usize_to_f32(n);
        let mut cx = 0.0_f32;
        let mut cy = 0.0_f32;
        for p in pts {
            cx += p[0];
            cy += p[1];
        }
        cx *= inv_n;
        cy *= inv_n;

        let mut loop_edges = core::mem::take(&mut self.edges_loop);
        loop_edges.clear();
        let mut rmin = f32::MAX;

        for i in 0..n {
            let prev_i = if i == 0 { n - 1 } else { i - 1 };
            let next_i = if i + 1 == n { 0 } else { i + 1 };
            let (Some(&prev), Some(&curr), Some(&next)) =
                (pts.get(prev_i), pts.get(i), pts.get(next_i))
            else {
                break;
            };
            let mut tx = next[0] - prev[0];
            let mut ty = next[1] - prev[1];
            let tl = (tx * tx + ty * ty).sqrt();
            if tl > 0.0 {
                tx /= tl;
                ty /= tl;
            } else {
                tx = 1.0;
                ty = 0.0;
            }
            let mut nx = -ty;
            let mut ny = tx;
            let rx = curr[0] - cx;
            let ry = curr[1] - cy;
            let rl = (rx * rx + ry * ry).sqrt();
            if rl < rmin {
                rmin = rl;
            }
            if nx * rx + ny * ry < 0.0 {
                nx = -nx;
                ny = -ny;
            }
            loop_edges.push(Edge::new(curr[0], curr[1], nx, ny));
        }

        if rmin < 0.55 {
            let _ = self.fill_fan([cx, cy], &loop_edges, false, color);
        } else {
            let _ = self.fill_fan([cx, cy], &loop_edges, true, color);
            let _ = self.emit_loop_buf(&mut loop_edges, color);
        }
        self.edges_loop = loop_edges;
    }
}

impl Draw2d for FringeTessellator {
    fn fill_convex_poly(&mut self, pts: &[[f32; 2]], color: Color) {
        let color = clamp_color(color);
        if pts.len() < 3 || color.a <= 0.0 {
            return;
        }
        let mut work = core::mem::take(&mut self.work);
        dedup_points(pts, &mut work, true);
        if work.len() >= 3 {
            self.fill_poly_internal(&work, color);
        }
        self.work = work;
    }

    fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        let color = clamp_color(color);
        if rect.is_empty() || color.a <= 0.0 {
            return;
        }
        let mut work = core::mem::take(&mut self.work);
        let segs = corner_segments(radius.clamp(0.0, 0.5 * rect.w.min(rect.h)));
        build_round_rect_pts(rect, radius, segs, &mut work);
        if work.len() >= 3 {
            self.fill_poly_internal(&work, color);
        }
        self.work = work;
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Color) {
        let color = clamp_color(color);
        if !cx.is_finite()
            || !cy.is_finite()
            || !radius.is_finite()
            || radius <= 0.0
            || color.a <= 0.0
        {
            return;
        }
        let segs = circle_segments(radius);
        let mut work = core::mem::take(&mut self.work);
        work.clear();
        let inv = TAU / usize_to_f32(segs);
        for i in 0..segs {
            let ang = inv * usize_to_f32(i);
            work.push([cx + radius * ang.cos(), cy + radius * ang.sin()]);
        }
        self.fill_poly_internal(&work, color);
        self.work = work;
    }

    fn fill_diamond(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Color) {
        let color = clamp_color(color);
        if !cx.is_finite()
            || !cy.is_finite()
            || !rx.is_finite()
            || !ry.is_finite()
            || rx <= 0.0
            || ry <= 0.0
            || color.a <= 0.0
        {
            return;
        }
        let pts = [[cx, cy - ry], [cx + rx, cy], [cx, cy + ry], [cx - rx, cy]];
        self.fill_convex_poly(&pts, color);
    }

    fn stroke_polyline(&mut self, pts: &[[f32; 2]], closed: bool, style: &StrokeStyle<'_>) {
        if let Some(dash) = style.dash {
            if closed {
                let mut closed_pts = Vec::with_capacity(pts.len() + 1);
                closed_pts.extend_from_slice(pts);
                if let Some(&first) = pts.first() {
                    closed_pts.push(first);
                }
                self.stroke_dashed(&closed_pts, style, dash);
            } else {
                self.stroke_dashed(pts, style, dash);
            }
            return;
        }

        let color = clamp_color(style.color);
        let (half_w, alpha) = Self::effective_stroke(style.width, color);
        if alpha <= 0.0 || pts.len() < 2 {
            return;
        }
        let mut work = core::mem::take(&mut self.work);
        dedup_points(pts, &mut work, closed);
        let enough = if closed {
            work.len() >= 3
        } else {
            work.len() >= 2
        };
        if enough {
            self.stroke_internal(
                &work,
                StrokeSpec::from_style(style, half_w, color, alpha, closed),
            );
        }
        self.work = work;
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, style: &StrokeStyle<'_>) {
        if !cx.is_finite() || !cy.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return;
        }
        let segs = circle_segments(radius);
        let mut work = core::mem::take(&mut self.work);
        work.clear();
        let inv = TAU / usize_to_f32(segs);
        for i in 0..segs {
            let ang = inv * usize_to_f32(i);
            work.push([cx + radius * ang.cos(), cy + radius * ang.sin()]);
        }
        let color = clamp_color(style.color);
        let (half_w, alpha) = Self::effective_stroke(style.width, color);
        if alpha > 0.0 {
            if let Some(dash) = style.dash {
                if let Some(&first) = work.first() {
                    work.push(first);
                }
                self.stroke_dashed(&work, style, dash);
            } else {
                self.stroke_internal(
                    &work,
                    StrokeSpec {
                        half_w,
                        color: color.with_alpha(alpha),
                        cap: LineCap::Butt,
                        join: LineJoin::Round,
                        miter_limit: style.miter_limit,
                        closed: true,
                    },
                );
            }
        }
        self.work = work;
    }

    fn stroke_round_rect(&mut self, rect: Rect, radius: f32, style: &StrokeStyle<'_>) {
        if rect.is_empty() {
            return;
        }
        let mut work = core::mem::take(&mut self.work);
        let segs = corner_segments(radius.clamp(0.0, 0.5 * rect.w.min(rect.h)));
        build_round_rect_pts(rect, radius, segs, &mut work);
        if work.len() >= 3 {
            if let Some(dash) = style.dash {
                if let Some(&first) = work.first() {
                    work.push(first);
                }
                self.stroke_dashed(&work, style, dash);
            } else {
                let color = clamp_color(style.color);
                let (half_w, alpha) = Self::effective_stroke(style.width, color);
                if alpha > 0.0 {
                    self.stroke_internal(
                        &work,
                        StrokeSpec {
                            half_w,
                            color: color.with_alpha(alpha),
                            cap: LineCap::Butt,
                            join: style.join,
                            miter_limit: style.miter_limit,
                            closed: true,
                        },
                    );
                }
            }
        }
        self.work = work;
    }

    fn fill_round_rect_shadow(
        &mut self,
        rect: Rect,
        radius: f32,
        offset: [f32; 2],
        blur: f32,
        color: Color,
    ) {
        let color = clamp_color(color);
        if rect.is_empty() || color.a <= 0.0 || !offset[0].is_finite() || !offset[1].is_finite() {
            return;
        }
        let shifted = Rect::new(rect.x + offset[0], rect.y + offset[1], rect.w, rect.h);
        if !blur.is_finite() || blur <= 0.01 {
            self.fill_round_rect(shifted, radius, color);
            return;
        }

        // CSS box-shadow Gaussian sigma is half of the blur radius.
        let sigma = 0.5 * blur;
        let max_inner = 0.45 * shifted.w.min(shifted.h);
        let d_start = -(1.5 * sigma).min(max_inner);
        let d_end = 1.5 * blur;
        let segs = corner_segments((radius.max(0.0) + d_end).max(0.0));
        let ring_len = 4 * (segs + 1);
        let [cx, cy] = shifted.center();

        let mut prev_ring: Vec<u32> = Vec::with_capacity(ring_len);
        let mut curr_ring: Vec<u32> = Vec::with_capacity(ring_len);
        let mut ring_pts: Vec<[f32; 2]> = Vec::with_capacity(ring_len);

        for step in 0..=SHADOW_RINGS {
            let t = usize_to_f32(step) / usize_to_f32(SHADOW_RINGS);
            let d = d_start + (d_end - d_start) * t;
            let ring_rect = Rect::new(
                shifted.x - d,
                shifted.y - d,
                (shifted.w + 2.0 * d).max(0.0),
                (shifted.h + 2.0 * d).max(0.0),
            );
            let ring_r = (radius.max(0.0) + d).max(0.0);
            let alpha = if step == SHADOW_RINGS {
                0.0
            } else {
                clamp_unit(color.a * gaussian_edge_alpha(d, sigma))
            };
            let ring_color = color.with_alpha(alpha);
            build_round_rect_pts(ring_rect, ring_r, segs, &mut ring_pts);
            if ring_pts.len() != ring_len {
                return;
            }
            curr_ring.clear();
            for p in &ring_pts {
                let Some(vid) = self.push_raw_vertex(p[0], p[1], ring_color) else {
                    return;
                };
                curr_ring.push(vid);
            }

            if step == 0 {
                let Some(center_id) = self.push_raw_vertex(cx, cy, color) else {
                    return;
                };
                for i in 0..ring_len {
                    let j = if i + 1 == ring_len { 0 } else { i + 1 };
                    if let (Some(&a), Some(&b)) = (curr_ring.get(i), curr_ring.get(j)) {
                        let _ = self.push_raw_tri(center_id, a, b);
                    }
                }
            } else {
                for i in 0..ring_len {
                    let j = if i + 1 == ring_len { 0 } else { i + 1 };
                    if let (Some(&p0), Some(&p1), Some(&c0), Some(&c1)) = (
                        prev_ring.get(i),
                        prev_ring.get(j),
                        curr_ring.get(i),
                        curr_ring.get(j),
                    ) {
                        let _ = self.push_raw_tri(p0, c0, p1);
                        let _ = self.push_raw_tri(p1, c0, c1);
                    }
                }
            }

            core::mem::swap(&mut prev_ring, &mut curr_ring);
        }
    }

    fn draw_icon(&mut self, icon: IconId, rect: Rect, color: Color) {
        tessellate_icon(self, icon.def(), rect, color);
    }
}

fn circle_segments(radius: f32) -> usize {
    f32_to_usize_clamped((radius * 0.75).ceil(), 16, 96)
}

fn corner_segments(radius: f32) -> usize {
    f32_to_usize_clamped((radius * 0.75).ceil(), 8, MAX_CORNER_SEGS)
}

fn dedup_points(src: &[[f32; 2]], dst: &mut Vec<[f32; 2]>, closed: bool) {
    dst.clear();
    for &pt in src {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            continue;
        }
        if let Some(&prev) = dst.last() {
            let dx = pt[0] - prev[0];
            let dy = pt[1] - prev[1];
            if dx * dx + dy * dy <= EPS_SQ {
                continue;
            }
        }
        dst.push(pt);
    }
    if closed
        && dst.len() > 1
        && let (Some(&first), Some(&last)) = (dst.first(), dst.last())
    {
        let dx = last[0] - first[0];
        let dy = last[1] - first[1];
        if dx * dx + dy * dy <= EPS_SQ {
            let _ = dst.pop();
        }
    }
}

fn build_round_rect_pts(rect: Rect, radius: f32, segs: usize, out: &mut Vec<[f32; 2]>) {
    out.clear();
    if rect.is_empty() {
        return;
    }
    let max_r = 0.5 * rect.w.min(rect.h);
    let r = if radius.is_finite() {
        radius.clamp(0.0, max_r)
    } else {
        0.0
    };
    let cxs = [
        rect.x + rect.w - r,
        rect.x + rect.w - r,
        rect.x + r,
        rect.x + r,
    ];
    let cys = [
        rect.y + r,
        rect.y + rect.h - r,
        rect.y + rect.h - r,
        rect.y + r,
    ];
    let start_angles = [-FRAC_PI_2, 0.0, FRAC_PI_2, PI];
    let inv_s = 1.0 / usize_to_f32(segs);
    for corner in 0..4 {
        let (Some(&cx), Some(&cy), Some(&a0)) =
            (cxs.get(corner), cys.get(corner), start_angles.get(corner))
        else {
            return;
        };
        for j in 0..=segs {
            let ang = a0 + FRAC_PI_2 * usize_to_f32(j) * inv_s;
            out.push([cx + r * ang.cos(), cy + r * ang.sin()]);
        }
    }
}

/// Gaussian CDF shadow edge falloff `0.5 * (1 - erf(d / (sigma * sqrt(2))))`.
fn gaussian_edge_alpha(d: f32, sigma: f32) -> f32 {
    let x = d / (sigma * core::f32::consts::SQRT_2);
    0.5 * (1.0 - erf_approx(x))
}

/// Abramowitz & Stegun 7.1.26 error function approximation (max error ~1.5e-7).
fn erf_approx(x: f32) -> f32 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * ax);
    let poly = (((((1.061_405_4 * t - 1.453_152) * t) + 1.421_413_7) * t - 0.284_496_72) * t
        + 0.254_829_6)
        * t;
    sign * (1.0 - poly * (-ax * ax).exp())
}

pub(crate) fn usize_to_f32(v: usize) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Vertex counts and segment indices in tessellation are small screen-space counts"
    )]
    {
        v as f32
    }
}

pub(crate) fn f64_to_f32(v: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Interpolated screen-space coordinates fit cleanly in f32"
    )]
    {
        v as f32
    }
}

pub(crate) fn f32_to_usize_clamped(v: f32, lo: usize, hi: usize) -> usize {
    if !v.is_finite() {
        return lo;
    }
    let lo_f = usize_to_f32(lo);
    let hi_f = usize_to_f32(hi);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Value is clamped to non-negative [lo, hi] before conversion"
    )]
    {
        v.clamp(lo_f, hi_f) as usize
    }
}
