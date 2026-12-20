//! GPU texture upload and physical-pixel quad emission for `mv_text::GlyphAtlas`.

use std::ffi::c_int;

use mv_draw::{TextAlign, TextBaseline, TextCmd};
use mv_text::{GlyphAtlas, GlyphKey, TextEngine};
use sdl3_sys::rect::{SDL_FPoint, SDL_Rect};
use sdl3_sys::render::SDL_Vertex;

use crate::raii::{SdlRenderer, SdlTexture, to_sdl_fcolor};

/// Manages the CPU [`GlyphAtlas`] and its synchronized streaming `SDL_Texture`.
///
/// Glyphs are rasterized at `style.size_px * dpr` so Retina/HiDPI displays stay crisp,
/// and emitted directly in physical pixel coordinates.
#[derive(Debug)]
pub struct GlyphAtlasTex {
    atlas: GlyphAtlas,
    texture: Option<SdlTexture>,
    scratch_rgba: Vec<u8>,
}

impl Default for GlyphAtlasTex {
    fn default() -> Self {
        Self::new()
    }
}

/// Output buffers populated with textured glyph triangles for a single text run.
pub(crate) struct TextGeomBuf<'a> {
    pub(crate) verts: &'a mut Vec<SDL_Vertex>,
    pub(crate) indices: &'a mut Vec<c_int>,
}

impl GlyphAtlasTex {
    /// Creates an empty glyph atlas texture manager.
    #[must_use]
    pub fn new() -> Self {
        Self {
            atlas: GlyphAtlas::default(),
            texture: None,
            scratch_rgba: Vec::new(),
        }
    }

    /// Explicitly drops the GPU texture before the owning `SDL_Renderer` is destroyed.
    pub fn clear_gpu(&mut self) {
        self.texture = None;
    }

    /// Shapes, rasterizes (at `style.size_px * dpr`), uploads dirty rects, and appends
    /// textured triangle geometry for `cmd` into `out`.
    pub(crate) fn emit_text_cmd(
        &mut self,
        renderer: &SdlRenderer,
        text: &mut TextEngine,
        cmd: &TextCmd,
        dpr: f32,
        out: &mut TextGeomBuf<'_>,
    ) -> Result<(), String> {
        if cmd.text.is_empty() || cmd.color.a <= 0.0 {
            return Ok(());
        }
        let safe_dpr = if dpr.is_finite() && dpr >= 1.0 {
            dpr
        } else {
            1.0
        };
        let phys_size = cmd.style.safe_size_px() * safe_dpr;
        if phys_size <= 0.0 {
            return Ok(());
        }
        let phys_style = cmd.style.with_size(phys_size);
        let shaped = text.shape_text(&cmd.text, phys_style);
        if shaped.glyphs.is_empty() {
            return Ok(());
        }

        let origin_x = match cmd.align {
            TextAlign::Left => cmd.x * safe_dpr,
            TextAlign::Center => cmd.x * safe_dpr - 0.5 * shaped.width,
            TextAlign::Right => cmd.x * safe_dpr - shaped.width,
        };
        let baseline_y = match cmd.baseline {
            TextBaseline::Alphabetic => cmd.y * safe_dpr,
            TextBaseline::Top => cmd.y * safe_dpr + shaped.metrics.ascent,
            TextBaseline::Middle => {
                cmd.y * safe_dpr + 0.5 * (shaped.metrics.ascent - shaped.metrics.descent)
            }
        };

        let mut placements = Vec::with_capacity(shaped.glyphs.len());
        for glyph in &shaped.glyphs {
            let key = GlyphKey::from_positioned(glyph, phys_style);
            let Some(entry) = self.atlas.get_or_insert(text, key) else {
                continue;
            };
            if entry.width == 0 || entry.height == 0 {
                continue;
            }
            placements.push((entry, glyph.x + glyph.x_offset, glyph.y - glyph.y_offset));
        }

        if placements.is_empty() {
            return Ok(());
        }

        self.sync_texture(renderer)?;
        let atlas_w = self.atlas.width();
        let atlas_h = self.atlas.height();
        let color = to_sdl_fcolor(cmd.color);

        for (entry, gx, gy) in placements {
            let x0 = (origin_x + gx + i32_to_f32(entry.left)).round();
            let y0 = (baseline_y + gy - i32_to_f32(entry.top)).round();
            let x1 = x0 + u32_to_f32(entry.width);
            let y1 = y0 + u32_to_f32(entry.height);
            let [u0, v0, u1, v1] = entry.uv(atlas_w, atlas_h);

            let Ok(base) = c_int::try_from(out.verts.len()) else {
                return Err("glyph vertex buffer overflow".to_owned());
            };
            out.verts.push(SDL_Vertex {
                position: SDL_FPoint { x: x0, y: y0 },
                color,
                tex_coord: SDL_FPoint { x: u0, y: v0 },
            });
            out.verts.push(SDL_Vertex {
                position: SDL_FPoint { x: x1, y: y0 },
                color,
                tex_coord: SDL_FPoint { x: u1, y: v0 },
            });
            out.verts.push(SDL_Vertex {
                position: SDL_FPoint { x: x1, y: y1 },
                color,
                tex_coord: SDL_FPoint { x: u1, y: v1 },
            });
            out.verts.push(SDL_Vertex {
                position: SDL_FPoint { x: x0, y: y1 },
                color,
                tex_coord: SDL_FPoint { x: u0, y: v1 },
            });

            out.indices.push(base);
            out.indices.push(base + 1);
            out.indices.push(base + 2);
            out.indices.push(base);
            out.indices.push(base + 2);
            out.indices.push(base + 3);
        }

        Ok(())
    }

    /// Returns a reference to the backing GPU texture, if created.
    #[must_use]
    pub const fn texture(&self) -> Option<&SdlTexture> {
        self.texture.as_ref()
    }

    fn sync_texture(&mut self, renderer: &SdlRenderer) -> Result<(), String> {
        let atlas_w = self.atlas.width();
        let atlas_h = self.atlas.height();
        let recreated = match &self.texture {
            Some(tex) => tex.width() != atlas_w || tex.height() != atlas_h,
            None => true,
        };
        if recreated {
            let tex = renderer.create_streaming_rgba32(atlas_w, atlas_h)?;
            self.texture = Some(tex);
            // Upload full atlas immediately after creation/growth.
            let _ = self.atlas.take_dirty_rects();
            self.upload_rect(0, 0, atlas_w, atlas_h)?;
            return Ok(());
        }

        let dirty = self.atlas.take_dirty_rects();
        for rect in dirty {
            self.upload_rect(rect.x, rect.y, rect.width, rect.height)?;
        }
        Ok(())
    }

    fn upload_rect(&mut self, rx: u32, ry: u32, rw: u32, rh: u32) -> Result<(), String> {
        if rw == 0 || rh == 0 {
            return Ok(());
        }
        let Some(tex) = &self.texture else {
            return Ok(());
        };
        let atlas_w = self.atlas.width() as usize;
        let alpha = self.atlas.pixels();
        let row_bytes = (rw as usize)
            .checked_mul(4)
            .ok_or_else(|| "atlas dirty row overflow".to_owned())?;
        let needed = row_bytes
            .checked_mul(rh as usize)
            .ok_or_else(|| "atlas dirty buffer overflow".to_owned())?;
        self.scratch_rgba.resize(needed, 255);

        for row in 0..(rh as usize) {
            let src_start = (ry as usize)
                .saturating_add(row)
                .saturating_mul(atlas_w)
                .saturating_add(rx as usize);
            let src_end = src_start.saturating_add(rw as usize);
            let dst_start = row.saturating_mul(row_bytes);
            let dst_end = dst_start.saturating_add(row_bytes);
            let (Some(src_row), Some(dst_row)) = (
                alpha.get(src_start..src_end),
                self.scratch_rgba.get_mut(dst_start..dst_end),
            ) else {
                continue;
            };
            let (dst_pixels, _) = dst_row.as_chunks_mut::<4>();
            for ([r, g, b, alpha_out], &a) in dst_pixels.iter_mut().zip(src_row.iter()) {
                *r = 255;
                *g = 255;
                *b = 255;
                *alpha_out = a;
            }
        }

        let sdl_rect = SDL_Rect {
            x: u32_to_i32(rx)?,
            y: u32_to_i32(ry)?,
            w: u32_to_i32(rw)?,
            h: u32_to_i32(rh)?,
        };
        tex.update_rgba32(Some(sdl_rect), &self.scratch_rgba, row_bytes)
    }
}

fn i32_to_f32(v: i32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Glyph bearings are small pixel offsets exact in f32"
    )]
    {
        v as f32
    }
}

fn u32_to_f32(v: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Glyph dimensions are bounded by max atlas dimension (<= 2048)"
    )]
    {
        v as f32
    }
}

fn u32_to_i32(v: u32) -> Result<c_int, String> {
    c_int::try_from(v).map_err(|e| format!("atlas coordinate exceeds c_int: {e}"))
}
