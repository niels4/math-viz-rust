#![doc = "Pure sans-IO Draw2d trait, safe-Rust fringe tessellator, SceneList IR, and CartesianPlane drawing."]

mod fringe;
mod fringe_stroke;
mod icon_tess;
mod plane;
mod plane_overlays;
mod scene;
mod types;

pub use fringe::FringeTessellator;
pub use plane::{
    EdgeDir, HandleShape, MarkerInk, MarkerShape, PlotCurve, PlotHandle, PlotLabel, PlotMarker,
    TextMeasure, draw_cartesian_plane, draw_cartesian_plane_content, label_letter_style,
    label_number_style, off_edge_dir, plane_mono_style,
};
pub use plane_overlays::draw_scale_legend;
pub use scene::{
    BackdropGlowCmd, DrawLayer, GlowStop, IconCmd, SceneCmd, SceneList, TextAlign, TextBaseline,
    TextCmd,
};
pub use types::{Color, DashPattern, Draw2d, LineCap, LineJoin, Mesh, Rect, StrokeStyle, Vertex};
