//! Platform-independent [`SceneList`] IR with structural draw layers, clips, meshes, text, icons, and glows.

use mv_text::FontStyle;
use mv_theme::{Color, IconId};

use crate::types::{Mesh, Rect};

/// Semantic draw layers ordered identically to the MathViz rendering contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawLayer {
    /// Solid window or panel background fill.
    Background,
    /// Procedural Gaussian ellipse backdrop glows (`WelcomePage`).
    BackdropGlow,
    /// Cartesian plane step 1: minor grid lines.
    GridMinor,
    /// Cartesian plane step 2: major grid lines.
    GridMajor,
    /// Cartesian plane step 3: coordinate axes and major tick marks.
    Axes,
    /// Cartesian plane step 4: axis tick labels.
    AxisLabels,
    /// Cartesian plane step 5: dashed base curves.
    CurvesDashed,
    /// Cartesian plane step 6: transform guide lines (arrow, dashed box, measured).
    TransformLines,
    /// Cartesian plane step 7: solid transformed curves.
    CurvesSolid,
    /// Cartesian plane step 8: inactive markers and pill labels.
    InactiveMarkers,
    /// Cartesian plane step 9: shift diamond and scale square handles.
    Handles,
    /// Cartesian plane step 10: active markers, drop lines, guides, and pill labels.
    ActiveMarkers,
    /// Cartesian plane step 11: bottom-right scale legend box.
    ScaleLegend,
    /// General UI controls, cards, text, and icons.
    Ui,
    /// Floating popovers, rulers, tooltips, and modals.
    Overlay,
}

/// Horizontal text alignment relative to [`TextCmd::x`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextAlign {
    /// Left edge of the shaped text run sits at `x`.
    #[default]
    Left,
    /// Horizontal center of the shaped text run sits at `x`.
    Center,
    /// Right edge of the shaped text run sits at `x`.
    Right,
}

/// Vertical text baseline relative to [`TextCmd::y`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextBaseline {
    /// Top of the line box sits at `y`.
    #[default]
    Top,
    /// Vertical center of the line box sits at `y`.
    Middle,
    /// Alphabetic baseline sits at `y`.
    Alphabetic,
}

/// A shaped text draw command referencing `mv_text::FontStyle`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextCmd {
    /// UTF-8 string to shape and render.
    pub text: String,
    /// Horizontal anchor in logical pixels.
    pub x: f32,
    /// Vertical anchor in logical pixels.
    pub y: f32,
    /// Font family, italic, weight, size, and `tnum` specification.
    pub style: FontStyle,
    /// Foreground sRGB color.
    pub color: Color,
    /// Horizontal alignment relative to `x`.
    pub align: TextAlign,
    /// Vertical baseline relative to `y`.
    pub baseline: TextBaseline,
}

impl TextCmd {
    /// Creates a new text command positioned at `pos = [x, y]`.
    #[must_use]
    pub fn new(
        text: impl Into<String>,
        pos: [f32; 2],
        style: FontStyle,
        color: Color,
        align: TextAlign,
        baseline: TextBaseline,
    ) -> Self {
        Self {
            text: text.into(),
            x: pos[0],
            y: pos[1],
            style,
            color,
            align,
            baseline,
        }
    }
}

/// A built-in vector icon command referencing `mv_theme::IconId`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconCmd {
    /// Built-in icon identifier.
    pub icon: IconId,
    /// Destination bounds in logical pixels.
    pub rect: Rect,
    /// Tint color.
    pub color: Color,
}

impl IconCmd {
    /// Creates a new icon command.
    #[must_use]
    pub const fn new(icon: IconId, rect: Rect, color: Color) -> Self {
        Self { icon, rect, color }
    }
}

/// A color stop along a horizontal gradient inside a [`BackdropGlowCmd`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlowStop {
    /// Normalized horizontal position in `[0.0, 1.0]`.
    pub offset: f32,
    /// Stop sRGB color.
    pub color: Color,
}

impl GlowStop {
    /// Creates a new gradient stop.
    #[must_use]
    pub const fn new(offset: f32, color: Color) -> Self {
        Self { offset, color }
    }
}

/// A procedural Gaussian-blurred ellipse glow matching `WelcomePage`'s `light_top` / `light_body`.
#[derive(Debug, Clone, PartialEq)]
pub struct BackdropGlowCmd {
    /// Destination bounding rectangle in logical pixels.
    pub rect: Rect,
    /// Horizontal ellipse radius in destination coordinates.
    pub rx: f32,
    /// Vertical ellipse radius in destination coordinates.
    pub ry: f32,
    /// Gaussian blur standard deviation (`feGaussianBlur stdDeviation`).
    pub std_dev: f32,
    /// Overall opacity multiplier in `[0.0, 1.0]`.
    pub alpha: f32,
    /// Horizontal gradient color stops (single stop produces a solid glow).
    pub stops: Vec<GlowStop>,
}

impl BackdropGlowCmd {
    /// Creates a new solid Gaussian ellipse glow command.
    #[must_use]
    pub fn solid(rect: Rect, rx: f32, ry: f32, std_dev: f32, alpha: f32, color: Color) -> Self {
        Self {
            rect,
            rx,
            ry,
            std_dev,
            alpha,
            stops: vec![GlowStop::new(0.0, color)],
        }
    }

    /// Creates a new horizontal-gradient Gaussian ellipse glow command.
    #[must_use]
    pub fn gradient(
        rect: Rect,
        rx: f32,
        ry: f32,
        std_dev: f32,
        alpha: f32,
        stops: Vec<GlowStop>,
    ) -> Self {
        Self {
            rect,
            rx,
            ry,
            std_dev,
            alpha,
            stops,
        }
    }
}

/// A single command in a [`SceneList`].
#[derive(Debug, Clone, PartialEq)]
pub enum SceneCmd {
    /// Semantic layer boundary marker for structural verification and debugging.
    Layer(DrawLayer),
    /// Pushes a clip rectangle (intersected with the active clip stack by the backend).
    PushClip(Rect),
    /// Pops the most recently pushed clip rectangle.
    PopClip,
    /// Draws an indexed triangle mesh in `SDL_COLORSPACE_SRGB`.
    Mesh(Mesh),
    /// Draws a shaped text run.
    Text(TextCmd),
    /// Draws a vector icon (tessellated by `FringeTessellator` or cached by the backend).
    Icon(IconCmd),
    /// Draws a procedural Gaussian-blurred ellipse backdrop glow.
    BackdropGlow(BackdropGlowCmd),
}

/// Ordered, pure sans-IO render IR emitted per frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneList {
    /// Recorded commands in exact painter's order.
    pub commands: Vec<SceneCmd>,
}

impl SceneList {
    /// Creates an empty scene list.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    /// Clears all recorded commands while retaining allocated capacity.
    pub fn clear(&mut self) {
        self.commands.clear();
    }

    /// Returns `true` if no commands have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Records a semantic [`DrawLayer`] marker.
    pub fn push_layer(&mut self, layer: DrawLayer) {
        self.commands.push(SceneCmd::Layer(layer));
    }

    /// Pushes a clip rectangle onto the scene clip stack.
    pub fn push_clip(&mut self, rect: Rect) {
        self.commands.push(SceneCmd::PushClip(rect));
    }

    /// Pops a clip rectangle from the scene clip stack.
    pub fn pop_clip(&mut self) {
        self.commands.push(SceneCmd::PopClip);
    }

    /// Appends a non-empty mesh, coalescing with the immediately preceding `Mesh` command
    /// when within the same layer and clip state.
    pub fn push_mesh(&mut self, mesh: Mesh) {
        if mesh.is_empty() {
            return;
        }
        if let Some(SceneCmd::Mesh(prev)) = self.commands.last_mut()
            && prev.append(&mesh)
        {
            return;
        }
        self.commands.push(SceneCmd::Mesh(mesh));
    }

    /// Records a text draw command.
    pub fn push_text(&mut self, cmd: TextCmd) {
        self.commands.push(SceneCmd::Text(cmd));
    }

    /// Records a vector icon draw command.
    pub fn push_icon(&mut self, cmd: IconCmd) {
        self.commands.push(SceneCmd::Icon(cmd));
    }

    /// Records a procedural backdrop glow command.
    pub fn push_backdrop_glow(&mut self, cmd: BackdropGlowCmd) {
        self.commands.push(SceneCmd::BackdropGlow(cmd));
    }

    /// Returns all [`DrawLayer`] markers recorded in order.
    #[must_use]
    pub fn layer_sequence(&self) -> Vec<DrawLayer> {
        self.commands
            .iter()
            .filter_map(|cmd| match cmd {
                SceneCmd::Layer(layer) => Some(*layer),
                _ => None,
            })
            .collect()
    }

    /// Collects all commands emitted under `target_layer` (between that marker and the next layer marker).
    #[must_use]
    pub fn commands_in_layer(&self, target_layer: DrawLayer) -> Vec<&SceneCmd> {
        let mut active = false;
        let mut out = Vec::new();
        for cmd in &self.commands {
            if let SceneCmd::Layer(layer) = cmd {
                active = *layer == target_layer;
                continue;
            }
            if active {
                out.push(cmd);
            }
        }
        out
    }
}
