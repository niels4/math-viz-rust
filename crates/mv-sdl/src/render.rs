//! `SceneList` -> `SDL_Renderer` backend rendering in physical pixels (`logical * dpr`).

use std::ffi::c_int;

use mv_draw::{Draw2d, FringeTessellator, Mesh, Rect, SceneCmd, SceneList};
use mv_text::TextEngine;
use mv_theme::Color;
use mv_ui::Viewport;
use sdl3_sys::rect::{SDL_FPoint, SDL_FRect, SDL_Rect};
use sdl3_sys::render::SDL_Vertex;

use crate::atlas_tex::{GlyphAtlasTex, TextGeomBuf};
use crate::glow::GlowCache;
use crate::raii::{SdlRenderer, f32_to_i32_ceil, f32_to_i32_floor, to_sdl_fcolor};

/// Renders platform-independent [`SceneList`] commands onto an [`SdlRenderer`].
///
/// All commands are scaled into physical pixel coordinates (`logical * dpr`) so
/// `SDL_SetRenderClipRect` and Retina/HiDPI glyph bitmaps remain pixel-exact.
#[derive(Default)]
pub struct SceneRenderer {
    glyphs: GlyphAtlasTex,
    glows: GlowCache,
    tess: FringeTessellator,
    clip_stack: Vec<Rect>,
    scratch_verts: Vec<SDL_Vertex>,
    scratch_indices: Vec<c_int>,
}

impl std::fmt::Debug for SceneRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SceneRenderer")
            .field("glyphs", &self.glyphs)
            .field("glows", &self.glows)
            .field("clip_depth", &self.clip_stack.len())
            .finish_non_exhaustive()
    }
}

impl SceneRenderer {
    /// Creates a new reusable scene renderer.
    #[must_use]
    pub fn new() -> Self {
        Self {
            glyphs: GlyphAtlasTex::new(),
            glows: GlowCache::new(),
            tess: FringeTessellator::new(),
            clip_stack: Vec::new(),
            scratch_verts: Vec::with_capacity(1024),
            scratch_indices: Vec::with_capacity(2048),
        }
    }

    /// Drops all cached GPU textures strictly before the owning `SDL_Renderer` is destroyed.
    pub fn clear_gpu(&mut self) {
        self.glyphs.clear_gpu();
        self.glows.clear_gpu();
    }

    /// Clears with `bg` and draws every command in `scene` in exact painter's order.
    pub fn render_scene(
        &mut self,
        renderer: &SdlRenderer,
        text: &mut TextEngine,
        scene: &SceneList,
        viewport: Viewport,
        bg: Color,
    ) -> Result<(), String> {
        let dpr = viewport.safe_dpr();
        let bounds = Rect::new(0.0, 0.0, viewport.width, viewport.height);
        self.clip_stack.clear();
        renderer.set_clip_rect(None);
        renderer.set_draw_color(bg);
        renderer.clear()?;

        for cmd in &scene.commands {
            match cmd {
                SceneCmd::Layer(_) => {}
                SceneCmd::PushClip(rect) => {
                    let parent = self.clip_stack.last().copied().unwrap_or(bounds);
                    let clipped = parent.intersect(*rect).unwrap_or(Rect::ZERO);
                    self.clip_stack.push(clipped);
                    renderer.set_clip_rect(Some(to_phys_rect(clipped, dpr)));
                }
                SceneCmd::PopClip => {
                    let _ = self.clip_stack.pop();
                    let next = self
                        .clip_stack
                        .last()
                        .copied()
                        .map(|r| to_phys_rect(r, dpr));
                    renderer.set_clip_rect(next);
                }
                SceneCmd::Mesh(mesh) => {
                    self.draw_mesh(renderer, mesh, dpr)?;
                }
                SceneCmd::Icon(icon_cmd) => {
                    self.tess.begin();
                    self.tess
                        .draw_icon(icon_cmd.icon, icon_cmd.rect, icon_cmd.color);
                    let mesh = self.tess.take_mesh();
                    self.draw_mesh(renderer, &mesh, dpr)?;
                }
                SceneCmd::Text(text_cmd) => {
                    self.scratch_verts.clear();
                    self.scratch_indices.clear();
                    let mut buf = TextGeomBuf {
                        verts: &mut self.scratch_verts,
                        indices: &mut self.scratch_indices,
                    };
                    self.glyphs
                        .emit_text_cmd(renderer, text, text_cmd, dpr, &mut buf)?;
                    if !self.scratch_indices.is_empty()
                        && let Some(tex) = self.glyphs.texture()
                    {
                        renderer.render_geometry(
                            Some(tex),
                            &self.scratch_verts,
                            &self.scratch_indices,
                        )?;
                    }
                }
                SceneCmd::BackdropGlow(glow_cmd) => {
                    if glow_cmd.rect.is_empty() || glow_cmd.alpha <= 0.0 {
                        continue;
                    }
                    let tex = self.glows.get_or_create(renderer, glow_cmd)?;
                    let dst = SDL_FRect {
                        x: glow_cmd.rect.x * dpr,
                        y: glow_cmd.rect.y * dpr,
                        w: glow_cmd.rect.w * dpr,
                        h: glow_cmd.rect.h * dpr,
                    };
                    renderer.render_texture(tex, dst)?;
                }
            }
        }

        renderer.set_clip_rect(None);
        self.clip_stack.clear();
        Ok(())
    }

    fn draw_mesh(&mut self, renderer: &SdlRenderer, mesh: &Mesh, dpr: f32) -> Result<(), String> {
        if mesh.is_empty() {
            return Ok(());
        }
        self.scratch_verts.clear();
        self.scratch_indices.clear();
        self.scratch_verts.reserve(mesh.vertices.len());
        self.scratch_indices.reserve(mesh.indices.len());

        for v in &mesh.vertices {
            self.scratch_verts.push(SDL_Vertex {
                position: SDL_FPoint {
                    x: v.x * dpr,
                    y: v.y * dpr,
                },
                color: to_sdl_fcolor(v.color),
                tex_coord: SDL_FPoint { x: v.u, y: v.v },
            });
        }
        for &idx in &mesh.indices {
            let ci = c_int::try_from(idx).map_err(|e| format!("mesh index exceeds c_int: {e}"))?;
            self.scratch_indices.push(ci);
        }
        renderer.render_geometry(None, &self.scratch_verts, &self.scratch_indices)
    }
}

fn to_phys_rect(rect: Rect, dpr: f32) -> SDL_Rect {
    let x0 = f32_to_i32_floor(rect.x * dpr);
    let y0 = f32_to_i32_floor(rect.y * dpr);
    let x1 = f32_to_i32_ceil(rect.right() * dpr);
    let y1 = f32_to_i32_ceil(rect.bottom() * dpr);
    SDL_Rect {
        x: x0,
        y: y0,
        w: x1.saturating_sub(x0).max(0),
        h: y1.saturating_sub(y0).max(0),
    }
}
