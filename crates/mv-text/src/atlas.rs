//! CPU alpha glyph atlas with shelf packing, dirty-rect tracking, growth, and eviction.

use std::collections::HashMap;

use swash::scale::{Render, Source};

use crate::fonts::{FaceId, FontStyle};
use crate::shape::{PositionedGlyph, TextEngine};

/// Sub-pixel quantization factor for glyph atlas keys (`1/16` px).
const SIZE_KEY_SCALE: f32 = 16.0;
/// Weight quantization factor for glyph atlas keys (`0.1` weight units).
const WEIGHT_KEY_SCALE: f32 = 10.0;
/// Default glyph cell border padding in pixels to avoid texture bleed.
const DEFAULT_PADDING: u32 = 1;
/// Default initial atlas edge length in pixels.
pub const DEFAULT_ATLAS_SIZE: u32 = 512;
/// Default maximum atlas edge length in pixels before eviction/reset.
pub const DEFAULT_MAX_ATLAS_SIZE: u32 = 2048;

/// Hashable cache key uniquely identifying a rasterized glyph bitmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    /// Embedded font face.
    pub face: FaceId,
    /// Glyph index in `face`.
    pub glyph_id: u16,
    /// Quantized font size (`round(size_px * 16.0)`).
    pub size_subpx: u32,
    /// Quantized variable weight (`round(weight * 10.0)`).
    pub weight_key: u32,
}

impl GlyphKey {
    /// Build a cache key from a face, glyph ID, logical size, and variable weight.
    #[must_use]
    pub fn new(face: FaceId, glyph_id: u16, size_px: f32, weight: f32) -> Self {
        let clamped_size = if size_px.is_finite() && size_px > 0.0 {
            size_px
        } else {
            0.0
        };
        let clamped_weight = face.clamp_weight(weight);
        Self {
            face,
            glyph_id,
            size_subpx: quantize_to_u32(clamped_size * SIZE_KEY_SCALE),
            weight_key: quantize_to_u32(clamped_weight * WEIGHT_KEY_SCALE),
        }
    }

    /// Build a cache key from a shaped [`PositionedGlyph`] and its [`FontStyle`].
    #[must_use]
    pub fn from_positioned(glyph: &PositionedGlyph, style: FontStyle) -> Self {
        Self::new(
            glyph.face,
            glyph.glyph_id,
            style.safe_size_px(),
            style.safe_weight(),
        )
    }

    /// Recover the quantized pixel size represented by this key.
    #[must_use]
    pub fn size_px(self) -> f32 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "subpixel key stays well within f32 exact mantissa range"
        )]
        {
            (self.size_subpx as f32) / SIZE_KEY_SCALE
        }
    }

    /// Recover the quantized variable weight (`wght`) represented by this key.
    #[must_use]
    pub fn weight(self) -> f32 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "weight key is <= 9000, exact in f32"
        )]
        {
            (self.weight_key as f32) / WEIGHT_KEY_SCALE
        }
    }
}

/// Integer pixel rectangle inside the atlas buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AtlasRect {
    /// Left pixel coordinate.
    pub x: u32,
    /// Top pixel coordinate.
    pub y: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

impl AtlasRect {
    /// Return the bounding union of `self` and `other`.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = self
            .x
            .saturating_add(self.width)
            .max(other.x.saturating_add(other.width));
        let y1 = self
            .y
            .saturating_add(self.height)
            .max(other.y.saturating_add(other.height));
        Self {
            x: x0,
            y: y0,
            width: x1.saturating_sub(x0),
            height: y1.saturating_sub(y0),
        }
    }

    /// Return `true` if `self` and `other` share any pixels.
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        let ax1 = self.x.saturating_add(self.width);
        let ay1 = self.y.saturating_add(self.height);
        let bx1 = other.x.saturating_add(other.width);
        let by1 = other.y.saturating_add(other.height);
        self.x < bx1 && other.x < ax1 && self.y < by1 && other.y < ay1
    }
}

/// Borrowed single-channel alpha glyph bitmap passed into [`GlyphAtlas::insert_alpha_bitmap`].
#[derive(Debug, Clone, Copy)]
pub struct GlyphBitmap<'a> {
    /// Bitmap width in pixels.
    pub width: u32,
    /// Bitmap height in pixels.
    pub height: u32,
    /// Horizontal bearing offset from pen origin to left bitmap edge (pixels).
    pub left: i32,
    /// Vertical bearing offset from baseline to top bitmap edge (positive upwards).
    pub top: i32,
    /// Row-major 8-bit alpha coverage pixels (`width * height`).
    pub alpha: &'a [u8],
}

/// Placement and bearing metadata for a rasterized glyph stored in [`GlyphAtlas`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlyphEntry {
    /// Pixel rectangle occupied by the glyph bitmap inside the atlas.
    pub rect: AtlasRect,
    /// Horizontal bearing offset from pen origin to left bitmap edge (pixels).
    pub left: i32,
    /// Vertical bearing offset from baseline to top bitmap edge (positive upwards).
    pub top: i32,
    /// Glyph bitmap width in pixels.
    pub width: u32,
    /// Glyph bitmap height in pixels.
    pub height: u32,
}

impl GlyphEntry {
    /// Normalized texture coordinates `[u0, v0, u1, v1]` for an atlas of `(atlas_w, atlas_h)`.
    #[must_use]
    pub fn uv(self, atlas_w: u32, atlas_h: u32) -> [f32; 4] {
        if atlas_w == 0 || atlas_h == 0 {
            return [0.0, 0.0, 0.0, 0.0];
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "atlas dimensions are bounded by max_dimension (<= 4096)"
        )]
        let (aw, ah) = (atlas_w as f32, atlas_h as f32);
        #[expect(
            clippy::cast_precision_loss,
            reason = "atlas pixel coordinates are bounded by max_dimension"
        )]
        {
            [
                self.rect.x as f32 / aw,
                self.rect.y as f32 / ah,
                self.rect.x.saturating_add(self.rect.width) as f32 / aw,
                self.rect.y.saturating_add(self.rect.height) as f32 / ah,
            ]
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Shelf {
    y: u32,
    height: u32,
    cursor_x: u32,
}

/// CPU-side single-channel alpha glyph atlas using shelf packing and dirty-rect tracking.
#[derive(Debug, Clone)]
pub struct GlyphAtlas {
    width: u32,
    height: u32,
    max_dimension: u32,
    padding: u32,
    pixels: Vec<u8>,
    shelves: Vec<Shelf>,
    entries: HashMap<GlyphKey, GlyphEntry>,
    dirty_rect: Option<AtlasRect>,
    dirty_rects: Vec<AtlasRect>,
    eviction_count: u64,
    growth_count: u64,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new(DEFAULT_ATLAS_SIZE, DEFAULT_ATLAS_SIZE)
    }
}

impl GlyphAtlas {
    /// Create an empty alpha atlas with initial `(width, height)` dimensions.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self::with_max_dimension(width, height, DEFAULT_MAX_ATLAS_SIZE)
    }

    /// Create an empty alpha atlas with an explicit maximum edge dimension.
    #[must_use]
    pub fn with_max_dimension(width: u32, height: u32, max_dimension: u32) -> Self {
        let max_dim = max_dimension.max(1);
        let w = width.clamp(1, max_dim);
        let h = height.clamp(1, max_dim);
        let len = (w as usize).saturating_mul(h as usize);
        Self {
            width: w,
            height: h,
            max_dimension: max_dim,
            padding: DEFAULT_PADDING,
            pixels: vec![0; len],
            shelves: Vec::new(),
            entries: HashMap::new(),
            dirty_rect: None,
            dirty_rects: Vec::new(),
            eviction_count: 0,
            growth_count: 0,
        }
    }

    /// Current atlas width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Current atlas height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Maximum allowed atlas edge dimension in pixels.
    #[must_use]
    pub const fn max_dimension(&self) -> u32 {
        self.max_dimension
    }

    /// Single-channel 8-bit alpha coverage pixels (`width * height`).
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Number of cached glyphs currently stored in the atlas.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Return `true` if no glyphs are currently cached.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of times the atlas grew to fit new glyphs.
    #[must_use]
    pub const fn growth_count(&self) -> u64 {
        self.growth_count
    }

    /// Number of times the atlas evicted/reset at `max_dimension`.
    #[must_use]
    pub const fn eviction_count(&self) -> u64 {
        self.eviction_count
    }

    /// Look up an already-cached glyph entry without rasterizing.
    #[must_use]
    pub fn get(&self, key: &GlyphKey) -> Option<GlyphEntry> {
        self.entries.get(key).copied()
    }

    /// Inspect the current union dirty rect without clearing it.
    #[must_use]
    pub const fn dirty_rect(&self) -> Option<AtlasRect> {
        self.dirty_rect
    }

    /// Inspect individual dirty rects recorded since the last take/clear.
    #[must_use]
    pub fn dirty_rects(&self) -> &[AtlasRect] {
        &self.dirty_rects
    }

    /// Take and clear the union dirty rect (and granular list).
    pub fn take_dirty_rect(&mut self) -> Option<AtlasRect> {
        self.dirty_rects.clear();
        self.dirty_rect.take()
    }

    /// Take and clear the list of individual dirty rects (and union rect).
    pub fn take_dirty_rects(&mut self) -> Vec<AtlasRect> {
        self.dirty_rect = None;
        std::mem::take(&mut self.dirty_rects)
    }

    /// Clear all cached glyphs, shelves, and alpha pixels, marking the full atlas dirty.
    pub fn clear(&mut self) {
        self.pixels.fill(0);
        self.shelves.clear();
        self.entries.clear();
        self.dirty_rects.clear();
        self.dirty_rect = None;
        self.mark_dirty(AtlasRect {
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
        });
    }

    /// Rasterize (if not cached) and insert a glyph into the atlas.
    ///
    /// Always passes matching `variations(&[("wght", weight)])` to `swash::scale::ScaleContext`.
    pub fn get_or_insert(&mut self, engine: &mut TextEngine, key: GlyphKey) -> Option<GlyphEntry> {
        if let Some(entry) = self.entries.get(&key).copied() {
            return Some(entry);
        }

        let font = engine.fonts().font_ref(key.face)?;
        let size_px = key.size_px();
        let weight = key.face.clamp_weight(key.weight());
        let variations = [("wght", weight)];

        let mut scaler = engine
            .scale_context_mut()
            .builder(font)
            .size(size_px)
            .hint(true)
            .variations(&variations)
            .build();

        let image = Render::new(&[Source::Outline])
            .format(swash::zeno::Format::Alpha)
            .render(&mut scaler, key.glyph_id)?;

        let bitmap = GlyphBitmap {
            width: image.placement.width,
            height: image.placement.height,
            left: image.placement.left,
            top: image.placement.top,
            alpha: &image.data,
        };

        let entry = self.insert_alpha_bitmap(key, bitmap)?;
        Some(entry)
    }

    /// Insert a pre-rasterized alpha bitmap into the atlas (useful for tests and custom glyphs).
    pub fn insert_alpha_bitmap(
        &mut self,
        key: GlyphKey,
        bitmap: GlyphBitmap<'_>,
    ) -> Option<GlyphEntry> {
        let GlyphBitmap {
            width: gw,
            height: gh,
            left,
            top,
            alpha,
        } = bitmap;
        if let Some(existing) = self.entries.get(&key).copied() {
            return Some(existing);
        }

        if gw == 0 || gh == 0 {
            let entry = GlyphEntry {
                rect: AtlasRect::default(),
                left,
                top,
                width: 0,
                height: 0,
            };
            self.entries.insert(key, entry);
            return Some(entry);
        }

        let rect = self.allocate_with_growth_or_evict(gw, gh)?;
        self.blit_alpha(rect, alpha);

        let entry = GlyphEntry {
            rect,
            left,
            top,
            width: gw,
            height: gh,
        };
        self.entries.insert(key, entry);
        self.mark_dirty(rect);
        Some(entry)
    }

    fn allocate_with_growth_or_evict(&mut self, gw: u32, gh: u32) -> Option<AtlasRect> {
        if let Some(rect) = self.try_allocate(gw, gh) {
            return Some(rect);
        }

        let needed_w = gw.saturating_add(self.padding.saturating_mul(2));
        let needed_h = gh.saturating_add(self.padding.saturating_mul(2));
        if needed_w > self.max_dimension || needed_h > self.max_dimension {
            return None;
        }

        while self.width < self.max_dimension || self.height < self.max_dimension {
            if !self.grow() {
                break;
            }
            if let Some(rect) = self.try_allocate(gw, gh) {
                return Some(rect);
            }
        }

        // Already at max dimension: evict/reset and retry cleanly.
        self.clear();
        self.eviction_count = self.eviction_count.saturating_add(1);
        self.try_allocate(gw, gh)
    }

    fn try_allocate(&mut self, gw: u32, gh: u32) -> Option<AtlasRect> {
        let padded_w = gw.saturating_add(self.padding);
        let padded_h = gh.saturating_add(self.padding);

        // Try existing shelves first (tight vertical fit).
        let mut best_shelf: Option<(usize, u32)> = None;
        for (idx, shelf) in self.shelves.iter().enumerate() {
            if shelf.height >= padded_h && shelf.cursor_x.saturating_add(padded_w) <= self.width {
                let waste = shelf.height.saturating_sub(padded_h);
                if best_shelf.is_none_or(|(_, best_waste)| waste < best_waste) {
                    best_shelf = Some((idx, waste));
                }
            }
        }

        if let Some((idx, _)) = best_shelf
            && let Some(shelf) = self.shelves.get_mut(idx)
        {
            let x = shelf.cursor_x;
            let y = shelf.y;
            shelf.cursor_x = shelf.cursor_x.saturating_add(padded_w);
            return Some(AtlasRect {
                x,
                y,
                width: gw,
                height: gh,
            });
        }

        // Open a new shelf below the last one.
        let next_y = self
            .shelves
            .last()
            .map_or(self.padding, |last| last.y.saturating_add(last.height));

        if next_y.saturating_add(padded_h) <= self.height
            && self.padding.saturating_add(padded_w) <= self.width
        {
            let x = self.padding;
            let y = next_y;
            self.shelves.push(Shelf {
                y,
                height: padded_h,
                cursor_x: x.saturating_add(padded_w),
            });
            return Some(AtlasRect {
                x,
                y,
                width: gw,
                height: gh,
            });
        }

        None
    }

    fn grow(&mut self) -> bool {
        let (new_w, new_h) = if self.height <= self.width && self.height < self.max_dimension {
            (
                self.width,
                self.height.saturating_mul(2).min(self.max_dimension),
            )
        } else if self.width < self.max_dimension {
            (
                self.width.saturating_mul(2).min(self.max_dimension),
                self.height,
            )
        } else if self.height < self.max_dimension {
            (
                self.width,
                self.height.saturating_mul(2).min(self.max_dimension),
            )
        } else {
            return false;
        };

        if new_w == self.width && new_h == self.height {
            return false;
        }

        let old_w = self.width as usize;
        let old_h = self.height as usize;
        let new_len = (new_w as usize).saturating_mul(new_h as usize);
        let mut new_pixels = vec![0u8; new_len];

        for row in 0..old_h {
            let src_start = row.saturating_mul(old_w);
            let src_end = src_start.saturating_add(old_w);
            let dst_start = row.saturating_mul(new_w as usize);
            let dst_end = dst_start.saturating_add(old_w);
            if let (Some(src), Some(dst)) = (
                self.pixels.get(src_start..src_end),
                new_pixels.get_mut(dst_start..dst_end),
            ) {
                dst.copy_from_slice(src);
            }
        }

        self.width = new_w;
        self.height = new_h;
        self.pixels = new_pixels;
        self.growth_count = self.growth_count.saturating_add(1);
        self.dirty_rects.clear();
        self.dirty_rect = None;
        self.mark_dirty(AtlasRect {
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
        });
        true
    }

    fn blit_alpha(&mut self, rect: AtlasRect, alpha: &[u8]) {
        let row_w = rect.width as usize;
        let atlas_w = self.width as usize;
        for row in 0..(rect.height as usize) {
            let src_start = row.saturating_mul(row_w);
            let src_end = src_start.saturating_add(row_w);
            let dst_y = (rect.y as usize).saturating_add(row);
            let dst_start = dst_y
                .saturating_mul(atlas_w)
                .saturating_add(rect.x as usize);
            let dst_end = dst_start.saturating_add(row_w);
            if let (Some(src), Some(dst)) = (
                alpha.get(src_start..src_end),
                self.pixels.get_mut(dst_start..dst_end),
            ) {
                dst.copy_from_slice(src);
            }
        }
    }

    fn mark_dirty(&mut self, rect: AtlasRect) {
        if rect.width == 0 || rect.height == 0 {
            return;
        }
        self.dirty_rect = Some(match self.dirty_rect {
            Some(existing) => existing.union(rect),
            None => rect,
        });
        self.dirty_rects.push(rect);
    }
}

fn quantize_to_u32(v: f32) -> u32 {
    if !v.is_finite() || v <= 0.0 {
        return 0;
    }
    let rounded = v.round();
    #[expect(
        clippy::cast_precision_loss,
        reason = "u32::MAX bound check prevents overflow before conversion"
    )]
    let max_f = u32::MAX as f32;
    if rounded >= max_f {
        u32::MAX
    } else {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded is guaranteed finite, >= 0.0, and < u32::MAX as f32"
        )]
        {
            rounded as u32
        }
    }
}
