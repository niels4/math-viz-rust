//! Base functions, affine transforms, anchor points, and transform guide lines.

use core::f64::consts::FRAC_PI_2;

/// A 2D point in Cartesian math coordinates (or screen pixels when noted).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// Creates a new point.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Supported base functions `g(x)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BaseFunction {
    /// Linear `g(x) = x`.
    X1,
    /// Quadratic `g(x) = x²`.
    X2,
    /// Cubic `g(x) = x³`.
    X3,
    /// Sine `g(x) = sin(x)` (default).
    #[default]
    SinX,
}

impl BaseFunction {
    /// All supported base functions in canonical selector order.
    pub const ALL: [Self; 4] = [Self::X1, Self::X2, Self::X3, Self::SinX];

    /// URL slug for this base function (`"x1"`, `"x2"`, `"x3"`, `"sinx"`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::X1 => "x1",
            Self::X2 => "x2",
            Self::X3 => "x3",
            Self::SinX => "sinx",
        }
    }

    /// Parses a base function from its URL slug.
    #[must_use]
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw {
            "x1" => Some(Self::X1),
            "x2" => Some(Self::X2),
            "x3" => Some(Self::X3),
            "sinx" => Some(Self::SinX),
            _ => None,
        }
    }

    /// Selector button label (`"x"`, `"x²"`, `"x³"`, `"sin x"`).
    #[must_use]
    pub const fn button_label(self) -> &'static str {
        match self {
            Self::X1 => "x",
            Self::X2 => "x²",
            Self::X3 => "x³",
            Self::SinX => "sin x",
        }
    }

    /// General transformed formula display string using Unicode minus (`U+2212`).
    #[must_use]
    pub const fn general_form(self) -> &'static str {
        match self {
            Self::X1 => "f(x) = a((x − h) / b) + k",
            Self::X2 => "f(x) = a((x − h) / b)² + k",
            Self::X3 => "f(x) = a((x − h) / b)³ + k",
            Self::SinX => "f(x) = a sin((x − h) / b) + k",
        }
    }

    /// Characteristic `unit_x` (`u`) such that `g(u) = 1.0`.
    #[must_use]
    pub const fn unit_x(self) -> f64 {
        match self {
            Self::X1 | Self::X2 | Self::X3 => 1.0,
            Self::SinX => FRAC_PI_2,
        }
    }

    /// Characteristic `unit_y = g(unit_x)`.
    #[must_use]
    pub const fn unit_y(self) -> f64 {
        1.0
    }

    /// Evaluates the untransformed base function `g(x)`.
    #[must_use]
    pub fn eval(self, x: f64) -> f64 {
        match self {
            Self::X1 => x,
            Self::X2 => x * x,
            Self::X3 => x * x * x,
            Self::SinX => x.sin(),
        }
    }
}

/// Identifies one of the four transformation parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransformParam {
    /// Vertical scale `a`.
    A,
    /// Horizontal scale `b`.
    B,
    /// Horizontal shift `h`.
    H,
    /// Vertical shift `k`.
    K,
}

impl TransformParam {
    /// All parameters in canonical order.
    pub const ALL: [Self; 4] = [Self::A, Self::B, Self::H, Self::K];

    /// Whether this parameter is a scale (`a` or `b`) rather than a shift (`h` or `k`).
    #[must_use]
    pub const fn is_scale(self) -> bool {
        matches!(self, Self::A | Self::B)
    }

    /// Single-letter lowercase parameter name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::H => "h",
            Self::K => "k",
        }
    }
}

/// Transformation parameters for `f(x) = a * g((x - h) / b) + k`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformParams {
    /// Vertical scale (default `1.0`).
    pub a: f64,
    /// Horizontal scale (default `1.0`).
    pub b: f64,
    /// Horizontal shift (default `0.0`).
    pub h: f64,
    /// Vertical shift (default `0.0`).
    pub k: f64,
}

impl Default for TransformParams {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl TransformParams {
    /// Identity transform `{ a: 1.0, b: 1.0, h: 0.0, k: 0.0 }`.
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 1.0,
        h: 0.0,
        k: 0.0,
    };

    /// Returns the value of the requested parameter.
    #[must_use]
    pub const fn get(self, param: TransformParam) -> f64 {
        match param {
            TransformParam::A => self.a,
            TransformParam::B => self.b,
            TransformParam::H => self.h,
            TransformParam::K => self.k,
        }
    }

    /// Returns a copy with the requested parameter updated.
    #[must_use]
    pub const fn with(mut self, param: TransformParam, value: f64) -> Self {
        match param {
            TransformParam::A => self.a = value,
            TransformParam::B => self.b = value,
            TransformParam::H => self.h = value,
            TransformParam::K => self.k = value,
        }
        self
    }

    /// Returns `true` when all parameters equal the identity transform.
    #[must_use]
    #[expect(
        clippy::float_cmp,
        reason = "Identity check matches exact IEEE defaults a=1, b=1, h=0, k=0"
    )]
    pub fn is_identity(self) -> bool {
        self.a == 1.0 && self.b == 1.0 && self.h == 0.0 && self.k == 0.0
    }

    /// Evaluates `f(x) = a * g((x - h) / b) + k`.
    ///
    /// Divides by `b`; returns `f64::NAN` if `b == 0.0` (never panics).
    #[must_use]
    pub fn eval(self, func: BaseFunction, x: f64) -> f64 {
        if self.b == 0.0 {
            return f64::NAN;
        }
        self.a * func.eval((x - self.h) / self.b) + self.k
    }

    /// The shift handle anchor `(h, k)`.
    #[must_use]
    pub const fn shift_point(self) -> Point {
        Point::new(self.h, self.k)
    }

    /// The scale handle anchor `(h + b * u, a * g(u) + k)`.
    #[must_use]
    pub fn unit_point(self, func: BaseFunction) -> Point {
        let u = func.unit_x();
        Point::new(self.h + self.b * u, self.a * func.eval(u) + self.k)
    }

    /// The rectangle corner `(unit.x, k)`.
    #[must_use]
    pub fn corner_point(self, func: BaseFunction) -> Point {
        Point::new(self.unit_point(func).x, self.k)
    }

    /// The rectangle Y corner `(h, unit.y)`.
    #[must_use]
    pub fn y_corner_point(self, func: BaseFunction) -> Point {
        Point::new(self.h, self.unit_point(func).y)
    }
}

/// Visual style of a transform guide line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineLook {
    /// Solid line with start tick and arrowhead (used for `h` and `k` shifts).
    Arrow,
    /// Dashed rectangle edge (used for `a` and `b` scaling frame).
    Dashed,
    /// Thick solid measured segment with ticks at both ends (used for `a` and `b`).
    Measured,
}

/// A guide line segment in math coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformLine {
    pub from: Point,
    pub to: Point,
    pub look: LineLook,
}

/// Emits transform guide lines for the currently lit parameter set.
#[must_use]
pub fn transform_lines(
    lit: &[TransformParam],
    func: BaseFunction,
    transform: TransformParams,
) -> Vec<TransformLine> {
    let shift = transform.shift_point();
    let unit = transform.unit_point(func);
    let corner = Point::new(unit.x, transform.k);
    let y_corner = Point::new(transform.h, unit.y);
    let has_a = lit.contains(&TransformParam::A);
    let has_b = lit.contains(&TransformParam::B);
    let has_h = lit.contains(&TransformParam::H);
    let has_k = lit.contains(&TransformParam::K);

    let mut lines = Vec::new();
    if has_a || has_b {
        lines.push(TransformLine {
            from: shift,
            to: corner,
            look: LineLook::Dashed,
        });
        lines.push(TransformLine {
            from: corner,
            to: unit,
            look: LineLook::Dashed,
        });
        lines.push(TransformLine {
            from: unit,
            to: y_corner,
            look: LineLook::Dashed,
        });
        lines.push(TransformLine {
            from: y_corner,
            to: shift,
            look: LineLook::Dashed,
        });
    }
    if has_k {
        lines.push(TransformLine {
            from: Point::new(transform.h, 0.0),
            to: shift,
            look: LineLook::Arrow,
        });
    }
    if has_h {
        lines.push(TransformLine {
            from: Point::new(0.0, transform.k),
            to: shift,
            look: LineLook::Arrow,
        });
    }
    if has_a {
        lines.push(TransformLine {
            from: corner,
            to: unit,
            look: LineLook::Measured,
        });
    }
    if has_b {
        lines.push(TransformLine {
            from: shift,
            to: corner,
            look: LineLook::Measured,
        });
    }
    lines
}
