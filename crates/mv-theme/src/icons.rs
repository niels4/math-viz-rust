//! Pure-data vector icon definitions extracted from `/opt/dev/agent/src/math-viz`.

/// Identifiers for every UI vector icon in MathViz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconId {
    /// Coordinate-axes brand logo (`24x24` viewBox, default `28x28`).
    Logo,
    /// Settings gear icon (`24x24` viewBox, default `22x22`).
    Gear,
    /// GitHub mark (`24x24` viewBox, default `20x20`).
    GitHub,
    /// Circular reset arrow (`16x16` viewBox, default `16x16`).
    Reset,
    /// Vertical reflection arrows (`14x14` viewBox, default `14x14`).
    FlipVertical,
    /// Horizontal reflection arrows (`14x14` viewBox, default `14x14`).
    FlipHorizontal,
    /// Right-pointing arrow (`14x14` viewBox, default `14x14`).
    ArrowRight,
    /// Close `×` icon (`14x14` viewBox, default `14x14`).
    Close,
    /// System appearance monitor icon (`16x16` viewBox, default `16x16`).
    System,
    /// Light appearance sun icon (`16x16` viewBox, default `16x16`).
    Light,
    /// Dark appearance moon icon (`16x16` viewBox, default `16x16`).
    Dark,
    /// Checkmark icon (`14x14` viewBox, default `14x14`).
    Check,
    /// Left chevron for ScrubValue (`6x12` viewBox, default `6x12`).
    ChevronLeft,
    /// Right chevron for ScrubValue (`6x12` viewBox, default `6x12`).
    ChevronRight,
}

/// All 14 icon identifiers in stable order.
pub const ALL_ICONS: [IconId; 14] = [
    IconId::Logo,
    IconId::Gear,
    IconId::GitHub,
    IconId::Reset,
    IconId::FlipVertical,
    IconId::FlipHorizontal,
    IconId::ArrowRight,
    IconId::Close,
    IconId::System,
    IconId::Light,
    IconId::Dark,
    IconId::Check,
    IconId::ChevronLeft,
    IconId::ChevronRight,
];

impl IconId {
    /// Returns the static vector definition for this icon.
    #[must_use]
    pub const fn def(self) -> &'static IconDef {
        match self {
            Self::Logo => &ICON_LOGO,
            Self::Gear => &ICON_GEAR,
            Self::GitHub => &ICON_GITHUB,
            Self::Reset => &ICON_RESET,
            Self::FlipVertical => &ICON_FLIP_VERTICAL,
            Self::FlipHorizontal => &ICON_FLIP_HORIZONTAL,
            Self::ArrowRight => &ICON_ARROW_RIGHT,
            Self::Close => &ICON_CLOSE,
            Self::System => &ICON_SYSTEM,
            Self::Light => &ICON_LIGHT,
            Self::Dark => &ICON_DARK,
            Self::Check => &ICON_CHECK,
            Self::ChevronLeft => &ICON_CHEVRON_LEFT,
            Self::ChevronRight => &ICON_CHEVRON_RIGHT,
        }
    }
}

/// A 2D point in icon viewBox coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2 {
    /// X coordinate.
    pub x: f32,
    /// Y coordinate.
    pub y: f32,
}

impl Point2 {
    /// Creates a new point.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Stroke endpoint cap style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineCap {
    /// Flat cap flush with endpoint.
    Butt,
    /// Semicircular cap extending past endpoint.
    Round,
    /// Square cap extending past endpoint.
    Square,
}

/// Stroke corner join style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineJoin {
    /// Sharp miter join.
    Miter,
    /// Rounded join.
    Round,
    /// Beveled join.
    Bevel,
}

/// Stroke styling parameters for a vector primitive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeStyle {
    /// Stroke width in viewBox units.
    pub width: f32,
    /// Endpoint cap style.
    pub cap: LineCap,
    /// Corner join style.
    pub join: LineJoin,
}

impl StrokeStyle {
    /// Creates a new stroke style.
    #[must_use]
    pub const fn new(width: f32, cap: LineCap, join: LineJoin) -> Self {
        Self { width, cap, join }
    }
}

/// How an icon primitive should be painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaintMode {
    /// Stroke only.
    Stroke(StrokeStyle),
    /// Fill only.
    Fill,
    /// Fill first, then stroke.
    FillAndStroke(StrokeStyle),
}

/// Absolute SVG-equivalent path commands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCommand {
    /// Start a new subpath at `to`.
    MoveTo(Point2),
    /// Straight line segment to `to`.
    LineTo(Point2),
    /// Cubic Bezier curve to `to` with control points `c1` and `c2`.
    CubicTo {
        /// First control point.
        c1: Point2,
        /// Second control point.
        c2: Point2,
        /// End point.
        to: Point2,
    },
    /// Quadratic Bezier curve to `to` with control point `c`.
    QuadraticTo {
        /// Control point.
        c: Point2,
        /// End point.
        to: Point2,
    },
    /// Elliptical arc to `to`.
    ArcTo {
        /// X radius.
        rx: f32,
        /// Y radius.
        ry: f32,
        /// X-axis rotation in degrees.
        x_rotation_deg: f32,
        /// Large-arc flag.
        large_arc: bool,
        /// Sweep direction flag (positive angle).
        sweep: bool,
        /// End point.
        to: Point2,
    },
    /// Close the current subpath.
    Close,
}

/// A single geometric primitive inside an icon definition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IconPrimitive {
    /// A vector path made of commands.
    Path {
        /// Path commands.
        commands: &'static [PathCommand],
        /// Paint mode.
        paint: PaintMode,
    },
    /// A circle primitive.
    Circle {
        /// Center X.
        cx: f32,
        /// Center Y.
        cy: f32,
        /// Radius.
        r: f32,
        /// Paint mode.
        paint: PaintMode,
    },
    /// A (possibly rounded) rectangle primitive.
    Rect {
        /// Left X.
        x: f32,
        /// Top Y.
        y: f32,
        /// Width.
        width: f32,
        /// Height.
        height: f32,
        /// Corner radius.
        rx: f32,
        /// Paint mode.
        paint: PaintMode,
    },
    /// A straight stroked line segment.
    Line {
        /// Start point.
        from: Point2,
        /// End point.
        to: Point2,
        /// Stroke style.
        stroke: StrokeStyle,
    },
    /// A polyline or closed polygon.
    Polyline {
        /// Vertices.
        points: &'static [Point2],
        /// Whether to close the loop.
        closed: bool,
        /// Paint mode.
        paint: PaintMode,
    },
}

/// Complete pure-data definition of a vector icon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconDef {
    /// Icon identifier.
    pub id: IconId,
    /// SVG viewBox `(min_x, min_y, width, height)`.
    pub view_box: (f32, f32, f32, f32),
    /// Default rendered size `(width, height)` in logical pixels.
    pub default_size: (f32, f32),
    /// Vector primitives in draw order.
    pub primitives: &'static [IconPrimitive],
}

const fn p(x: f32, y: f32) -> Point2 {
    Point2::new(x, y)
}

const STROKE_LOGO: StrokeStyle = StrokeStyle::new(1.8, LineCap::Round, LineJoin::Miter);
const STROKE_GEAR: StrokeStyle = StrokeStyle::new(1.8, LineCap::Round, LineJoin::Round);
const STROKE_RESET: StrokeStyle = StrokeStyle::new(1.75, LineCap::Round, LineJoin::Miter);
const STROKE_FLIP: StrokeStyle = StrokeStyle::new(1.6, LineCap::Round, LineJoin::Miter);
const STROKE_ARROW: StrokeStyle = StrokeStyle::new(1.4, LineCap::Round, LineJoin::Round);
const STROKE_CLOSE: StrokeStyle = StrokeStyle::new(1.6, LineCap::Round, LineJoin::Miter);
const STROKE_APPEARANCE: StrokeStyle = StrokeStyle::new(1.6, LineCap::Round, LineJoin::Round);
const STROKE_CHECK: StrokeStyle = StrokeStyle::new(2.0, LineCap::Round, LineJoin::Round);
const STROKE_CHEVRON: StrokeStyle = StrokeStyle::new(1.6, LineCap::Round, LineJoin::Round);

// Logo: `<path d="M12 2v20M3.3 7l17.4 10M20.7 7L3.3 17" />`
//       `<path d="M12 2l-2 2.5M12 2l2 2.5M12 22l-2-2.5M12 22l2-2.5" />`
static LOGO_PRIMITIVES: [IconPrimitive; 7] = [
    IconPrimitive::Line {
        from: p(12.0, 2.0),
        to: p(12.0, 22.0),
        stroke: STROKE_LOGO,
    },
    IconPrimitive::Line {
        from: p(3.3, 7.0),
        to: p(20.7, 17.0),
        stroke: STROKE_LOGO,
    },
    IconPrimitive::Line {
        from: p(20.7, 7.0),
        to: p(3.3, 17.0),
        stroke: STROKE_LOGO,
    },
    IconPrimitive::Line {
        from: p(12.0, 2.0),
        to: p(10.0, 4.5),
        stroke: STROKE_LOGO,
    },
    IconPrimitive::Line {
        from: p(12.0, 2.0),
        to: p(14.0, 4.5),
        stroke: STROKE_LOGO,
    },
    IconPrimitive::Line {
        from: p(12.0, 22.0),
        to: p(10.0, 19.5),
        stroke: STROKE_LOGO,
    },
    IconPrimitive::Line {
        from: p(12.0, 22.0),
        to: p(14.0, 19.5),
        stroke: STROKE_LOGO,
    },
];

static ICON_LOGO: IconDef = IconDef {
    id: IconId::Logo,
    view_box: (0.0, 0.0, 24.0, 24.0),
    default_size: (28.0, 28.0),
    primitives: &LOGO_PRIMITIVES,
};

// Gear: circle(12,12,3.2) + outer teeth path.
static GEAR_PATH: [PathCommand; 27] = [
    PathCommand::MoveTo(p(19.4, 13.5)),
    PathCommand::ArcTo {
        rx: 7.5,
        ry: 7.5,
        x_rotation_deg: 0.0,
        large_arc: false,
        sweep: false,
        to: p(19.4, 10.5),
    },
    PathCommand::LineTo(p(21.4, 9.0)),
    PathCommand::LineTo(p(19.4, 5.6)),
    PathCommand::LineTo(p(17.1, 6.6)),
    PathCommand::ArcTo {
        rx: 7.6,
        ry: 7.6,
        x_rotation_deg: 0.0,
        large_arc: false,
        sweep: false,
        to: p(14.5, 5.1),
    },
    PathCommand::LineTo(p(14.0, 2.0)),
    PathCommand::LineTo(p(10.0, 2.0)),
    PathCommand::LineTo(p(9.5, 4.6)),
    PathCommand::ArcTo {
        rx: 7.6,
        ry: 7.6,
        x_rotation_deg: 0.0,
        large_arc: false,
        sweep: false,
        to: p(6.9, 6.1),
    },
    PathCommand::LineTo(p(4.6, 5.1)),
    PathCommand::LineTo(p(2.6, 8.5)),
    PathCommand::LineTo(p(4.6, 10.0)),
    PathCommand::ArcTo {
        rx: 7.5,
        ry: 7.5,
        x_rotation_deg: 0.0,
        large_arc: false,
        sweep: false,
        to: p(4.6, 13.0),
    },
    PathCommand::LineTo(p(2.6, 14.5)),
    PathCommand::LineTo(p(4.6, 17.9)),
    PathCommand::LineTo(p(6.9, 16.9)),
    PathCommand::ArcTo {
        rx: 7.6,
        ry: 7.6,
        x_rotation_deg: 0.0,
        large_arc: false,
        sweep: false,
        to: p(9.5, 18.4),
    },
    PathCommand::LineTo(p(10.0, 22.0)),
    PathCommand::LineTo(p(14.0, 22.0)),
    PathCommand::LineTo(p(14.5, 19.4)),
    PathCommand::ArcTo {
        rx: 7.6,
        ry: 7.6,
        x_rotation_deg: 0.0,
        large_arc: false,
        sweep: false,
        to: p(17.1, 17.9),
    },
    PathCommand::LineTo(p(19.4, 18.9)),
    PathCommand::LineTo(p(21.4, 15.5)),
    PathCommand::LineTo(p(19.4, 14.0)),
    PathCommand::LineTo(p(19.4, 13.5)),
    PathCommand::Close,
];

static GEAR_PRIMITIVES: [IconPrimitive; 2] = [
    IconPrimitive::Circle {
        cx: 12.0,
        cy: 12.0,
        r: 3.2,
        paint: PaintMode::Stroke(STROKE_GEAR),
    },
    IconPrimitive::Path {
        commands: &GEAR_PATH,
        paint: PaintMode::Stroke(STROKE_GEAR),
    },
];

static ICON_GEAR: IconDef = IconDef {
    id: IconId::Gear,
    view_box: (0.0, 0.0, 24.0, 24.0),
    default_size: (22.0, 22.0),
    primitives: &GEAR_PRIMITIVES,
};

// GitHub Octocat mark (`24x24` viewBox, filled).
static GITHUB_PATH: [PathCommand; 27] = [
    PathCommand::MoveTo(p(12.0, 0.297)),
    PathCommand::CubicTo {
        c1: p(5.37, 0.297),
        c2: p(0.0, 5.67),
        to: p(0.0, 12.297),
    },
    PathCommand::CubicTo {
        c1: p(0.0, 17.6),
        c2: p(3.438, 22.097),
        to: p(8.205, 23.682),
    },
    PathCommand::CubicTo {
        c1: p(8.805, 23.795),
        c2: p(9.025, 23.424),
        to: p(9.025, 23.105),
    },
    PathCommand::CubicTo {
        c1: p(9.025, 22.82),
        c2: p(9.015, 22.065),
        to: p(9.01, 21.065),
    },
    PathCommand::CubicTo {
        c1: p(5.672, 21.789),
        c2: p(4.968, 19.455),
        to: p(4.968, 19.455),
    },
    PathCommand::CubicTo {
        c1: p(4.422, 18.07),
        c2: p(3.633, 17.7),
        to: p(3.633, 17.7),
    },
    PathCommand::CubicTo {
        c1: p(2.546, 16.956),
        c2: p(3.717, 16.971),
        to: p(3.717, 16.971),
    },
    PathCommand::CubicTo {
        c1: p(4.922, 17.055),
        c2: p(5.555, 18.207),
        to: p(5.555, 18.207),
    },
    PathCommand::CubicTo {
        c1: p(6.625, 20.042),
        c2: p(8.364, 19.512),
        to: p(9.05, 19.205),
    },
    PathCommand::CubicTo {
        c1: p(9.158, 18.429),
        c2: p(9.467, 17.9),
        to: p(9.81, 17.6),
    },
    PathCommand::CubicTo {
        c1: p(7.145, 17.3),
        c2: p(4.344, 16.268),
        to: p(4.344, 11.67),
    },
    PathCommand::CubicTo {
        c1: p(4.344, 10.36),
        c2: p(4.809, 9.29),
        to: p(5.579, 8.45),
    },
    PathCommand::CubicTo {
        c1: p(5.444, 8.147),
        c2: p(5.039, 6.927),
        to: p(5.684, 5.274),
    },
    PathCommand::CubicTo {
        c1: p(5.684, 5.274),
        c2: p(6.689, 4.952),
        to: p(8.984, 6.504),
    },
    PathCommand::CubicTo {
        c1: p(9.944, 6.237),
        c2: p(10.964, 6.105),
        to: p(11.984, 6.099),
    },
    PathCommand::CubicTo {
        c1: p(13.004, 6.105),
        c2: p(14.024, 6.237),
        to: p(14.984, 6.504),
    },
    PathCommand::CubicTo {
        c1: p(17.264, 4.952),
        c2: p(18.269, 5.274),
        to: p(18.269, 5.274),
    },
    PathCommand::CubicTo {
        c1: p(18.914, 6.927),
        c2: p(18.509, 8.147),
        to: p(18.389, 8.45),
    },
    PathCommand::CubicTo {
        c1: p(19.154, 9.29),
        c2: p(19.619, 10.36),
        to: p(19.619, 11.67),
    },
    PathCommand::CubicTo {
        c1: p(19.619, 16.28),
        c2: p(16.814, 17.295),
        to: p(14.144, 17.59),
    },
    PathCommand::CubicTo {
        c1: p(14.564, 17.95),
        c2: p(14.954, 18.686),
        to: p(14.954, 19.81),
    },
    PathCommand::CubicTo {
        c1: p(14.954, 21.416),
        c2: p(14.939, 22.706),
        to: p(14.939, 23.096),
    },
    PathCommand::CubicTo {
        c1: p(14.939, 23.411),
        c2: p(15.149, 23.786),
        to: p(15.764, 23.666),
    },
    PathCommand::CubicTo {
        c1: p(20.565, 22.092),
        c2: p(24.0, 17.592),
        to: p(24.0, 12.297),
    },
    PathCommand::CubicTo {
        c1: p(24.0, 5.67),
        c2: p(18.627, 0.297),
        to: p(12.0, 0.297),
    },
    PathCommand::Close,
];

static GITHUB_PRIMITIVES: [IconPrimitive; 1] = [IconPrimitive::Path {
    commands: &GITHUB_PATH,
    paint: PaintMode::Fill,
}];

static ICON_GITHUB: IconDef = IconDef {
    id: IconId::GitHub,
    view_box: (0.0, 0.0, 24.0, 24.0),
    default_size: (20.0, 20.0),
    primitives: &GITHUB_PRIMITIVES,
};

// ResetIcon: arc + triangular arrowhead.
static RESET_ARC: [PathCommand; 2] = [
    PathCommand::MoveTo(p(12.213, 4.465)),
    PathCommand::ArcTo {
        rx: 5.5,
        ry: 5.5,
        x_rotation_deg: 0.0,
        large_arc: true,
        sweep: true,
        to: p(4.465, 3.787),
    },
];

static RESET_HEAD: [Point2; 3] = [p(9.013, 0.865), p(14.813, 2.065), p(11.813, 6.865)];

static RESET_PRIMITIVES: [IconPrimitive; 2] = [
    IconPrimitive::Path {
        commands: &RESET_ARC,
        paint: PaintMode::Stroke(STROKE_RESET),
    },
    IconPrimitive::Polyline {
        points: &RESET_HEAD,
        closed: true,
        paint: PaintMode::Fill,
    },
];

static ICON_RESET: IconDef = IconDef {
    id: IconId::Reset,
    view_box: (0.0, 0.0, 16.0, 16.0),
    default_size: (16.0, 16.0),
    primitives: &RESET_PRIMITIVES,
};

// FlipVertical: horizontal axis line + top/bottom triangles.
static FLIP_V_TOP: [Point2; 3] = [p(3.5, 5.0), p(7.0, 0.5), p(10.5, 5.0)];
static FLIP_V_BOTTOM: [Point2; 3] = [p(3.5, 9.0), p(7.0, 13.5), p(10.5, 9.0)];

static FLIP_V_PRIMITIVES: [IconPrimitive; 3] = [
    IconPrimitive::Line {
        from: p(7.0, 2.0),
        to: p(7.0, 12.0),
        stroke: STROKE_FLIP,
    },
    IconPrimitive::Polyline {
        points: &FLIP_V_TOP,
        closed: true,
        paint: PaintMode::Fill,
    },
    IconPrimitive::Polyline {
        points: &FLIP_V_BOTTOM,
        closed: true,
        paint: PaintMode::Fill,
    },
];

static ICON_FLIP_VERTICAL: IconDef = IconDef {
    id: IconId::FlipVertical,
    view_box: (0.0, 0.0, 14.0, 14.0),
    default_size: (14.0, 14.0),
    primitives: &FLIP_V_PRIMITIVES,
};

// FlipHorizontal: horizontal axis line + left/right triangles.
static FLIP_H_LEFT: [Point2; 3] = [p(5.0, 3.5), p(0.5, 7.0), p(5.0, 10.5)];
static FLIP_H_RIGHT: [Point2; 3] = [p(9.0, 3.5), p(13.5, 7.0), p(9.0, 10.5)];

static FLIP_H_PRIMITIVES: [IconPrimitive; 3] = [
    IconPrimitive::Line {
        from: p(2.0, 7.0),
        to: p(12.0, 7.0),
        stroke: STROKE_FLIP,
    },
    IconPrimitive::Polyline {
        points: &FLIP_H_LEFT,
        closed: true,
        paint: PaintMode::Fill,
    },
    IconPrimitive::Polyline {
        points: &FLIP_H_RIGHT,
        closed: true,
        paint: PaintMode::Fill,
    },
];

static ICON_FLIP_HORIZONTAL: IconDef = IconDef {
    id: IconId::FlipHorizontal,
    view_box: (0.0, 0.0, 14.0, 14.0),
    default_size: (14.0, 14.0),
    primitives: &FLIP_H_PRIMITIVES,
};

// ArrowRight: `<path d="M2 7h9.5M8 3.5 11.5 7 8 10.5" />`
static ARROW_RIGHT_HEAD: [Point2; 3] = [p(8.0, 3.5), p(11.5, 7.0), p(8.0, 10.5)];

static ARROW_RIGHT_PRIMITIVES: [IconPrimitive; 2] = [
    IconPrimitive::Line {
        from: p(2.0, 7.0),
        to: p(11.5, 7.0),
        stroke: STROKE_ARROW,
    },
    IconPrimitive::Polyline {
        points: &ARROW_RIGHT_HEAD,
        closed: false,
        paint: PaintMode::Stroke(STROKE_ARROW),
    },
];

static ICON_ARROW_RIGHT: IconDef = IconDef {
    id: IconId::ArrowRight,
    view_box: (0.0, 0.0, 14.0, 14.0),
    default_size: (14.0, 14.0),
    primitives: &ARROW_RIGHT_PRIMITIVES,
};

// Close: `<path d="M3 3l8 8M11 3l-8 8" />`
static CLOSE_PRIMITIVES: [IconPrimitive; 2] = [
    IconPrimitive::Line {
        from: p(3.0, 3.0),
        to: p(11.0, 11.0),
        stroke: STROKE_CLOSE,
    },
    IconPrimitive::Line {
        from: p(11.0, 3.0),
        to: p(3.0, 11.0),
        stroke: STROKE_CLOSE,
    },
];

static ICON_CLOSE: IconDef = IconDef {
    id: IconId::Close,
    view_box: (0.0, 0.0, 14.0, 14.0),
    default_size: (14.0, 14.0),
    primitives: &CLOSE_PRIMITIVES,
};

// System: monitor rect + stand.
static SYSTEM_PRIMITIVES: [IconPrimitive; 3] = [
    IconPrimitive::Rect {
        x: 1.8,
        y: 2.5,
        width: 12.4,
        height: 8.5,
        rx: 1.6,
        paint: PaintMode::Stroke(STROKE_APPEARANCE),
    },
    IconPrimitive::Line {
        from: p(8.0, 11.0),
        to: p(8.0, 13.75),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(5.25, 13.75),
        to: p(10.75, 13.75),
        stroke: STROKE_APPEARANCE,
    },
];

static ICON_SYSTEM: IconDef = IconDef {
    id: IconId::System,
    view_box: (0.0, 0.0, 16.0, 16.0),
    default_size: (16.0, 16.0),
    primitives: &SYSTEM_PRIMITIVES,
};

// Light: central circle + 8 rays.
static LIGHT_PRIMITIVES: [IconPrimitive; 9] = [
    IconPrimitive::Circle {
        cx: 8.0,
        cy: 8.0,
        r: 3.0,
        paint: PaintMode::Stroke(STROKE_APPEARANCE),
    },
    IconPrimitive::Line {
        from: p(13.2, 8.0),
        to: p(14.8, 8.0),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(11.68, 11.68),
        to: p(12.81, 12.81),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(8.0, 13.2),
        to: p(8.0, 14.8),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(4.32, 11.68),
        to: p(3.19, 12.81),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(2.8, 8.0),
        to: p(1.2, 8.0),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(4.32, 4.32),
        to: p(3.19, 3.19),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(8.0, 2.8),
        to: p(8.0, 1.2),
        stroke: STROKE_APPEARANCE,
    },
    IconPrimitive::Line {
        from: p(11.68, 4.32),
        to: p(12.81, 3.19),
        stroke: STROKE_APPEARANCE,
    },
];

static ICON_LIGHT: IconDef = IconDef {
    id: IconId::Light,
    view_box: (0.0, 0.0, 16.0, 16.0),
    default_size: (16.0, 16.0),
    primitives: &LIGHT_PRIMITIVES,
};

// Dark: crescent moon `<path d="M13.6 8.54A6 6 0 1 1 7.46 2.4 4.6 4.6 0 0 0 13.6 8.54Z" />`
static DARK_PATH: [PathCommand; 4] = [
    PathCommand::MoveTo(p(13.6, 8.54)),
    PathCommand::ArcTo {
        rx: 6.0,
        ry: 6.0,
        x_rotation_deg: 0.0,
        large_arc: true,
        sweep: true,
        to: p(7.46, 2.4),
    },
    PathCommand::ArcTo {
        rx: 4.6,
        ry: 4.6,
        x_rotation_deg: 0.0,
        large_arc: false,
        sweep: false,
        to: p(13.6, 8.54),
    },
    PathCommand::Close,
];

static DARK_PRIMITIVES: [IconPrimitive; 1] = [IconPrimitive::Path {
    commands: &DARK_PATH,
    paint: PaintMode::Stroke(STROKE_APPEARANCE),
}];

static ICON_DARK: IconDef = IconDef {
    id: IconId::Dark,
    view_box: (0.0, 0.0, 16.0, 16.0),
    default_size: (16.0, 16.0),
    primitives: &DARK_PRIMITIVES,
};

// Check: `<path d="M2.5 7.5L5.5 10.5L11.5 3.5" />`
static CHECK_POINTS: [Point2; 3] = [p(2.5, 7.5), p(5.5, 10.5), p(11.5, 3.5)];

static CHECK_PRIMITIVES: [IconPrimitive; 1] = [IconPrimitive::Polyline {
    points: &CHECK_POINTS,
    closed: false,
    paint: PaintMode::Stroke(STROKE_CHECK),
}];

static ICON_CHECK: IconDef = IconDef {
    id: IconId::Check,
    view_box: (0.0, 0.0, 14.0, 14.0),
    default_size: (14.0, 14.0),
    primitives: &CHECK_PRIMITIVES,
};

// ChevronLeft: `<path d="M5 2L1 6L5 10" />`
static CHEVRON_LEFT_POINTS: [Point2; 3] = [p(5.0, 2.0), p(1.0, 6.0), p(5.0, 10.0)];

static CHEVRON_LEFT_PRIMITIVES: [IconPrimitive; 1] = [IconPrimitive::Polyline {
    points: &CHEVRON_LEFT_POINTS,
    closed: false,
    paint: PaintMode::Stroke(STROKE_CHEVRON),
}];

static ICON_CHEVRON_LEFT: IconDef = IconDef {
    id: IconId::ChevronLeft,
    view_box: (0.0, 0.0, 6.0, 12.0),
    default_size: (6.0, 12.0),
    primitives: &CHEVRON_LEFT_PRIMITIVES,
};

// ChevronRight: `<path d="M1 2L5 6L1 10" />`
static CHEVRON_RIGHT_POINTS: [Point2; 3] = [p(1.0, 2.0), p(5.0, 6.0), p(1.0, 10.0)];

static CHEVRON_RIGHT_PRIMITIVES: [IconPrimitive; 1] = [IconPrimitive::Polyline {
    points: &CHEVRON_RIGHT_POINTS,
    closed: false,
    paint: PaintMode::Stroke(STROKE_CHEVRON),
}];

static ICON_CHEVRON_RIGHT: IconDef = IconDef {
    id: IconId::ChevronRight,
    view_box: (0.0, 0.0, 6.0, 12.0),
    default_size: (6.0, 12.0),
    primitives: &CHEVRON_RIGHT_PRIMITIVES,
};
