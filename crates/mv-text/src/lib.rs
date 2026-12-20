#![doc = "Pure sans-IO embedded font stack, swash shaping/rasterization, and CPU glyph atlas."]

mod atlas;
mod fonts;
mod shape;

#[cfg(test)]
mod tests;

pub use atlas::{
    AtlasRect, DEFAULT_ATLAS_SIZE, DEFAULT_MAX_ATLAS_SIZE, GlyphAtlas, GlyphBitmap, GlyphEntry,
    GlyphKey,
};
pub use fonts::{APPROX_CHAR, FaceId, FontFamily, FontStack, FontStyle};
pub use shape::{FontMetrics, PositionedGlyph, ShapedText, TextEngine};
