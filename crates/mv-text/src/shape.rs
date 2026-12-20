//! Text metrics, shaping, and measurement backed by `swash`.

use std::fmt;

use swash::scale::ScaleContext;
use swash::shape::ShapeContext;
use swash::text::Script;

use crate::fonts::{FaceId, FontStack, FontStyle};

/// Vertical font metrics scaled to a requested `size_px` and `weight`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FontMetrics {
    /// Distance from baseline to top of line box (positive upwards).
    pub ascent: f32,
    /// Distance from baseline to bottom of line box (positive downwards).
    pub descent: f32,
    /// Extra recommended space between lines.
    pub leading: f32,
    /// Total recommended line height (`ascent + descent + leading`).
    pub line_height: f32,
    /// Height of lowercase letters such as `x`.
    pub x_height: f32,
    /// Height of flat uppercase letters such as `H`.
    pub cap_height: f32,
}

/// A single shaped glyph positioned in logical pixels relative to run origin `(0, 0)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedGlyph {
    /// Embedded font face that owns `glyph_id`.
    pub face: FaceId,
    /// Glyph index inside `face`.
    pub glyph_id: u16,
    /// Horizontal pen origin for this glyph (baseline space).
    pub x: f32,
    /// Vertical pen origin for this glyph (baseline space).
    pub y: f32,
    /// Fine horizontal placement offset from shaping.
    pub x_offset: f32,
    /// Fine vertical placement offset from shaping.
    pub y_offset: f32,
    /// Horizontal advance added after this glyph.
    pub advance: f32,
    /// Source cluster byte offset in the shaped string.
    pub cluster: u32,
}

/// Output of shaping a single line of text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShapedText {
    /// Positioned glyphs in visual order.
    pub glyphs: Vec<PositionedGlyph>,
    /// Total horizontal advance width of the shaped string in logical pixels.
    pub width: f32,
    /// Font metrics for the primary face at the requested style.
    pub metrics: FontMetrics,
    /// Requested logical font size in pixels.
    pub size_px: f32,
    /// Requested variable font weight (`wght`).
    pub weight: f32,
    /// Whether `tnum` was enabled during shaping.
    pub tabular_nums: bool,
}

/// Reusable shaping and scaling context owning the embedded [`FontStack`].
pub struct TextEngine {
    fonts: FontStack,
    shape_ctx: ShapeContext,
    scale_ctx: ScaleContext,
}

impl fmt::Debug for TextEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextEngine")
            .field("fonts", &self.fonts)
            .finish_non_exhaustive()
    }
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine {
    /// Create a new `TextEngine` with all 9 embedded MathViz fonts.
    #[must_use]
    pub fn new() -> Self {
        Self {
            fonts: FontStack::new(),
            shape_ctx: ShapeContext::new(),
            scale_ctx: ScaleContext::with_max_entries(16),
        }
    }

    /// Borrow the underlying [`FontStack`].
    #[must_use]
    pub const fn fonts(&self) -> &FontStack {
        &self.fonts
    }

    /// Borrow the mutable `swash::scale::ScaleContext` (used by [`crate::GlyphAtlas`]).
    pub(crate) fn scale_context_mut(&mut self) -> &mut ScaleContext {
        &mut self.scale_ctx
    }

    /// Compute scaled vertical metrics for `style`.
    ///
    /// Passes the identical `wght` variation as shaping and rasterization.
    #[must_use]
    pub fn font_metrics(&self, style: FontStyle) -> FontMetrics {
        let face = style.primary_face();
        let Some(font) = self.fonts.font_ref(face) else {
            return FontMetrics::default();
        };
        let size_px = style.safe_size_px();
        let weight = face.clamp_weight(style.safe_weight());
        let coords: Vec<swash::NormalizedCoord> = font
            .variations()
            .into_iter()
            .map(|axis| {
                if axis.tag() == swash::tag_from_bytes(b"wght") {
                    axis.normalize(weight)
                } else {
                    0
                }
            })
            .collect();
        let m = font.metrics(&coords).scale(size_px);
        FontMetrics {
            ascent: m.ascent,
            descent: m.descent,
            leading: m.leading,
            line_height: m.ascent + m.descent + m.leading,
            x_height: m.x_height,
            cap_height: m.cap_height,
        }
    }

    /// Shape a single line of text with explicit fallback routing (`U+2248` and missing glyphs).
    ///
    /// Always applies matching `variations(&[("wght", weight)])` and optional `tnum` feature.
    pub fn shape_text(&mut self, text: &str, style: FontStyle) -> ShapedText {
        let metrics = self.font_metrics(style);
        let size_px = style.safe_size_px();
        let weight = style.safe_weight();
        let mut shaped = ShapedText {
            glyphs: Vec::new(),
            width: 0.0,
            metrics,
            size_px,
            weight,
            tabular_nums: style.tabular_nums,
        };

        if text.is_empty() || size_px <= 0.0 {
            return shaped;
        }

        let mut run_text = String::new();
        let mut run_face: Option<FaceId> = None;
        let mut run_byte_offset: u32 = 0;
        let mut pen_x: f32 = 0.0;

        for (byte_idx, ch) in text.char_indices() {
            let target_face = self
                .fonts
                .resolve_glyph(ch, style)
                .map_or_else(|| style.primary_face(), |(face, _)| face);

            if let Some(current) = run_face
                && current != target_face
            {
                self.flush_run(
                    ShapeRun {
                        face: current,
                        text: &run_text,
                        byte_offset: run_byte_offset,
                        style,
                    },
                    &mut pen_x,
                    &mut shaped.glyphs,
                );
                run_text.clear();
                run_byte_offset = u32::try_from(byte_idx).unwrap_or(u32::MAX);
                run_face = Some(target_face);
            } else if run_face.is_none() {
                run_byte_offset = u32::try_from(byte_idx).unwrap_or(u32::MAX);
                run_face = Some(target_face);
            }

            run_text.push(ch);
        }

        if let Some(current) = run_face
            && !run_text.is_empty()
        {
            self.flush_run(
                ShapeRun {
                    face: current,
                    text: &run_text,
                    byte_offset: run_byte_offset,
                    style,
                },
                &mut pen_x,
                &mut shaped.glyphs,
            );
        }

        shaped.width = pen_x;
        shaped
    }

    /// Measure the total horizontal advance width of `text` in logical pixels.
    pub fn measure_text(&mut self, text: &str, style: FontStyle) -> f32 {
        self.shape_text(text, style).width
    }

    /// Resolve a character to `(FaceId, glyph_id)` using the stack's fallback rules.
    #[must_use]
    pub fn resolve_glyph(&self, ch: char, style: FontStyle) -> Option<(FaceId, u16)> {
        self.fonts.resolve_glyph(ch, style)
    }

    fn flush_run(&mut self, run: ShapeRun<'_>, pen_x: &mut f32, out: &mut Vec<PositionedGlyph>) {
        let Some(font) = self.fonts.font_ref(run.face) else {
            return;
        };
        let size_px = run.style.safe_size_px();
        let weight = run.face.clamp_weight(run.style.safe_weight());
        let variations = [("wght", weight)];
        let features: &[(&str, u16)] = if run.style.tabular_nums {
            &[("tnum", 1)]
        } else {
            &[]
        };

        let mut shaper = self
            .shape_ctx
            .builder(font)
            .script(Script::Latin)
            .size(size_px)
            .variations(&variations)
            .features(features)
            .build();

        shaper.add_str(run.text);

        shaper.shape_with(|cluster| {
            let cluster_offset = run.byte_offset.saturating_add(cluster.source.start);
            for glyph in cluster.glyphs {
                out.push(PositionedGlyph {
                    face: run.face,
                    glyph_id: glyph.id,
                    x: *pen_x,
                    y: 0.0,
                    x_offset: glyph.x,
                    y_offset: glyph.y,
                    advance: glyph.advance,
                    cluster: cluster_offset,
                });
                *pen_x += glyph.advance;
            }
        });
    }
}

struct ShapeRun<'a> {
    face: FaceId,
    text: &'a str,
    byte_offset: u32,
    style: FontStyle,
}
