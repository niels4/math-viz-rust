//! Core 2D geometry types, stroke styling, meshes, and the narrow [`Draw2d`] trait.

pub use mv_theme::{Color, LineCap, LineJoin};

use mv_theme::IconId;

/// An axis-aligned rectangle in logical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Left edge X coordinate.
    pub x: f32,
    /// Top edge Y coordinate.
    pub y: f32,
    /// Width (non-negative for non-empty rectangles).
    pub w: f32,
    /// Height (non-negative for non-empty rectangles).
    pub h: f32,
}

impl Rect {
    /// Zero-sized rectangle at the origin.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    /// Creates a new rectangle from origin and dimensions.
    #[must_use]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Creates a rectangle from corner coordinates `[x0, y0]` and `[x1, y1]`.
    #[must_use]
    pub fn from_min_max(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0.0),
            h: (y1 - y0).max(0.0),
        }
    }

    /// Right edge X coordinate (`x + w`).
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    /// Bottom edge Y coordinate (`y + h`).
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    /// Center point `[cx, cy]`.
    #[must_use]
    pub fn center(self) -> [f32; 2] {
        [self.x + 0.5 * self.w, self.y + 0.5 * self.h]
    }

    /// Returns `true` if either dimension is non-positive or non-finite.
    #[must_use]
    pub fn is_empty(self) -> bool {
        !self.x.is_finite()
            || !self.y.is_finite()
            || !self.w.is_finite()
            || !self.h.is_finite()
            || self.w <= 0.0
            || self.h <= 0.0
    }

    /// Shrinks the rectangle inward on all sides by `amount` (clamping size at `0.0`).
    #[must_use]
    pub fn inset(self, amount: f32) -> Self {
        let w = (self.w - 2.0 * amount).max(0.0);
        let h = (self.h - 2.0 * amount).max(0.0);
        Self {
            x: self.x + amount,
            y: self.y + amount,
            w,
            h,
        }
    }

    /// Returns the intersection of two rectangles, or `None` if disjoint.
    #[must_use]
    pub fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 > x0 && y1 > y0 {
            Some(Self::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    /// Returns `true` if `[px, py]` lies inside `[x, right] × [y, bottom]`.
    #[must_use]
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

/// A single triangle vertex ready for `SDL_RenderGeometry`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    /// Logical X coordinate.
    pub x: f32,
    /// Logical Y coordinate.
    pub y: f32,
    /// Horizontal texture coordinate (0.0 for untextured solid/AA meshes).
    pub u: f32,
    /// Vertical texture coordinate (0.0 for untextured solid/AA meshes).
    pub v: f32,
    /// Perceptual-gamma sRGB color with channels and alpha in `[0.0, 1.0]`.
    pub color: Color,
}

impl Vertex {
    /// Creates an untextured vertex with color clamped to `[0.0, 1.0]`.
    #[must_use]
    pub fn new(x: f32, y: f32, color: Color) -> Self {
        Self {
            x,
            y,
            u: 0.0,
            v: 0.0,
            color: clamp_color(color),
        }
    }

    /// Creates a textured vertex with UV coordinates and clamped color.
    #[must_use]
    pub fn textured(x: f32, y: f32, u: f32, v: f32, color: Color) -> Self {
        Self {
            x,
            y,
            u,
            v,
            color: clamp_color(color),
        }
    }
}

/// Clamps all RGBA channels to `[0.0, 1.0]`, replacing non-finite values with `0.0`.
#[must_use]
pub(crate) fn clamp_color(color: Color) -> Color {
    Color {
        r: clamp_unit(color.r),
        g: clamp_unit(color.g),
        b: clamp_unit(color.b),
        a: clamp_unit(color.a),
    }
}

/// Clamps a single channel into `[0.0, 1.0]`, mapping NaN/Inf safely to `0.0`.
#[must_use]
pub(crate) fn clamp_unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Indexed triangle list emitted by [`crate::FringeTessellator`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    /// Triangle vertices.
    pub vertices: Vec<Vertex>,
    /// Triangle indices (length is always a multiple of 3).
    pub indices: Vec<u32>,
}

impl Mesh {
    /// Creates an empty mesh.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    /// Creates an empty mesh with pre-allocated capacity.
    #[must_use]
    pub fn with_capacity(vertices: usize, indices: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(vertices),
            indices: Vec::with_capacity(indices),
        }
    }

    /// Returns `true` when there are no triangle indices to draw.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Number of triangles in this mesh.
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Clears vertices and indices while keeping allocated capacity.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    /// Appends a vertex and returns its `u32` index, or `None` if `u32` capacity is exceeded.
    pub fn push_vertex(&mut self, vertex: Vertex) -> Option<u32> {
        if !vertex.x.is_finite() || !vertex.y.is_finite() {
            return None;
        }
        let idx = u32::try_from(self.vertices.len()).ok()?;
        self.vertices.push(vertex);
        Some(idx)
    }

    /// Appends a triangle `(a, b, c)` if all indices are in bounds.
    pub fn push_tri(&mut self, a: u32, b: u32, c: u32) -> bool {
        let len = self.vertices.len();
        let ok = usize::try_from(a).is_ok_and(|i| i < len)
            && usize::try_from(b).is_ok_and(|i| i < len)
            && usize::try_from(c).is_ok_and(|i| i < len);
        if ok {
            self.indices.push(a);
            self.indices.push(b);
            self.indices.push(c);
        }
        ok
    }

    /// Appends all geometry from `other`, rebasing indices safely.
    pub fn append(&mut self, other: &Self) -> bool {
        if other.indices.is_empty() {
            return true;
        }
        let Ok(base) = u32::try_from(self.vertices.len()) else {
            return false;
        };
        if self
            .vertices
            .len()
            .checked_add(other.vertices.len())
            .is_none()
            || u32::try_from(self.vertices.len() + other.vertices.len()).is_err()
        {
            return false;
        }
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.reserve(other.indices.len());
        for &idx in &other.indices {
            if let Some(rebased) = base.checked_add(idx) {
                self.indices.push(rebased);
            } else {
                return false;
            }
        }
        true
    }

    /// Validates all structural invariants: finite coordinates, channels in `[0, 1]`,
    /// index count divisible by 3, and every index `< vertices.len()`.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        if !self.indices.len().is_multiple_of(3) {
            return false;
        }
        let vlen = self.vertices.len();
        let verts_ok = self.vertices.iter().all(|v| {
            v.x.is_finite()
                && v.y.is_finite()
                && v.u.is_finite()
                && v.v.is_finite()
                && (0.0..=1.0).contains(&v.color.r)
                && (0.0..=1.0).contains(&v.color.g)
                && (0.0..=1.0).contains(&v.color.b)
                && (0.0..=1.0).contains(&v.color.a)
        });
        if !verts_ok {
            return false;
        }
        self.indices
            .iter()
            .all(|&idx| usize::try_from(idx).is_ok_and(|i| i < vlen))
    }
}

/// Dash pattern matching Canvas2D `setLineDash` + `lineDashOffset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DashPattern<'a> {
    /// Alternating on/off lengths in logical pixels.
    pub segments: &'a [f32],
    /// Starting phase offset into the pattern.
    pub offset: f32,
}

impl<'a> DashPattern<'a> {
    /// Creates a new dash pattern.
    #[must_use]
    pub const fn new(segments: &'a [f32], offset: f32) -> Self {
        Self { segments, offset }
    }
}

/// Complete stroke styling parameters for [`Draw2d`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeStyle<'a> {
    /// Stroke sRGB color (alpha attenuated automatically when `width < 1.0`).
    pub color: Color,
    /// Stroke width in logical pixels.
    pub width: f32,
    /// Endpoint cap style for open strokes.
    pub cap: LineCap,
    /// Corner join style between consecutive segments.
    pub join: LineJoin,
    /// Maximum miter ratio relative to half-width (`miter_len / half_w`).
    pub miter_limit: f32,
    /// Optional dash pattern.
    pub dash: Option<DashPattern<'a>>,
}

impl<'a> StrokeStyle<'a> {
    /// Default miter limit matching `vg.c` (`sqrt(16) = 4.0`).
    pub const DEFAULT_MITER_LIMIT: f32 = 4.0;

    /// Creates a solid stroke with butt caps and round joins.
    #[must_use]
    pub const fn solid(color: Color, width: f32) -> Self {
        Self {
            color,
            width,
            cap: LineCap::Butt,
            join: LineJoin::Round,
            miter_limit: Self::DEFAULT_MITER_LIMIT,
            dash: None,
        }
    }

    /// Sets the endpoint cap style.
    #[must_use]
    pub const fn with_cap(mut self, cap: LineCap) -> Self {
        self.cap = cap;
        self
    }

    /// Sets the corner join style.
    #[must_use]
    pub const fn with_join(mut self, join: LineJoin) -> Self {
        self.join = join;
        self
    }

    /// Sets the miter limit ratio.
    #[must_use]
    pub const fn with_miter_limit(mut self, miter_limit: f32) -> Self {
        self.miter_limit = miter_limit;
        self
    }

    /// Sets an optional dash pattern.
    #[must_use]
    pub const fn with_dash(mut self, dash: DashPattern<'a>) -> Self {
        self.dash = Some(dash);
        self
    }
}

/// Narrow pure sans-IO 2D vector drawing interface.
pub trait Draw2d {
    /// Fills a convex polygon with an antialiased outer fringe.
    fn fill_convex_poly(&mut self, pts: &[[f32; 2]], color: Color);

    /// Fills an axis-aligned rectangle with an antialiased outer fringe.
    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.fill_round_rect(rect, 0.0, color);
    }

    /// Fills a rounded rectangle with an antialiased outer fringe.
    fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color);

    /// Fills a circle with an antialiased outer fringe.
    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Color);

    /// Fills an axis-aligned diamond centered at `(cx, cy)` with radii `(rx, ry)`.
    fn fill_diamond(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Color);

    /// Fills a triangle with an antialiased outer fringe.
    fn fill_triangle(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], color: Color) {
        self.fill_convex_poly(&[a, b, c], color);
    }

    /// Strokes a single line segment.
    fn stroke_line(&mut self, p0: [f32; 2], p1: [f32; 2], style: &StrokeStyle<'_>) {
        self.stroke_polyline(&[p0, p1], false, style);
    }

    /// Strokes an open or closed polyline (honoring `style.dash` when present).
    fn stroke_polyline(&mut self, pts: &[[f32; 2]], closed: bool, style: &StrokeStyle<'_>);

    /// Strokes a circle outline.
    fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, style: &StrokeStyle<'_>);

    /// Strokes a rounded rectangle outline.
    fn stroke_round_rect(&mut self, rect: Rect, radius: f32, style: &StrokeStyle<'_>);

    /// Draws a wide-feather blurred drop shadow under a rounded rectangle (e.g. `0 6px 18px`).
    fn fill_round_rect_shadow(
        &mut self,
        rect: Rect,
        radius: f32,
        offset: [f32; 2],
        blur: f32,
        color: Color,
    );

    /// Tessellates a built-in vector icon from `mv-theme` into `rect`.
    fn draw_icon(&mut self, icon: IconId, rect: Rect, color: Color);
}
