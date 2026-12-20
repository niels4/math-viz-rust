//! Headless offscreen screenshot rendering (`--shot`) and PNG export.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use mv_draw::SceneList;
use mv_text::TextEngine;
use mv_theme::Color;
use mv_ui::{AppState, Viewport};

use crate::cli::CliArgs;
use crate::raii::{SdlContext, SdlRenderer, SdlWindow, set_hint, system_theme};
use crate::render::SceneRenderer;

/// Owns headless rendering resources with strict drop order:
/// `scene_renderer` (textures) -> `renderer` -> `_window` -> `_ctx` (`SDL_Quit`).
pub(crate) struct HeadlessTarget {
    pub(crate) scene_renderer: SceneRenderer,
    pub(crate) renderer: SdlRenderer,
    _window: Option<SdlWindow>,
    _ctx: SdlContext,
}

impl HeadlessTarget {
    pub(crate) fn new(width: u32, height: u32) -> Result<Self, String> {
        #[cfg(target_os = "macos")]
        {
            // SDL3's Metal GPU backend checks `video_device->Metal_CreateView != NULL`,
            // which is populated by Cocoa (not the `dummy` video driver). Initializing
            // video without `dummy` and calling `SDL_CreateGPURenderer(null, null)` opens
            // a headless Metal device with zero windows.
            if let Ok(ctx) = SdlContext::init_video() {
                match SdlRenderer::create_headless_gpu() {
                    Ok(renderer) => {
                        return Ok(Self {
                            scene_renderer: SceneRenderer::new(),
                            renderer,
                            _window: None,
                            _ctx: ctx,
                        });
                    }
                    Err(err) => {
                        eprintln!(
                            "math-viz-rust: headless Metal GPU renderer unavailable ({err}), falling back to dummy/software"
                        );
                        drop(ctx);
                    }
                }
            }
        }

        if !set_hint(c"SDL_VIDEO_DRIVER", c"dummy") {
            eprintln!("math-viz-rust: failed to set SDL_VIDEO_DRIVER=dummy");
        }
        let ctx = SdlContext::init_video()?;
        let w = i32::try_from(width.clamp(1, 8192)).map_err(|e| format!("width overflow: {e}"))?;
        let h =
            i32::try_from(height.clamp(1, 8192)).map_err(|e| format!("height overflow: {e}"))?;
        let (window, renderer) = SdlWindow::create_with_renderer(c"math-viz-rust-headless", w, h)?;
        Ok(Self {
            scene_renderer: SceneRenderer::new(),
            renderer,
            _window: Some(window),
            _ctx: ctx,
        })
    }

    /// Renders `scene` into an offscreen `RGBA32` `SDL_TEXTUREACCESS_TARGET` texture and returns packed pixels.
    pub(crate) fn render_to_rgba(
        &mut self,
        text: &mut TextEngine,
        scene: &SceneList,
        viewport: Viewport,
        bg: Color,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        let dpr = viewport.safe_dpr();
        let phys_w = f32_to_u32_rounded((viewport.width * dpr).max(1.0));
        let phys_h = f32_to_u32_rounded((viewport.height * dpr).max(1.0));

        let target = self.renderer.create_target_rgba32(phys_w, phys_h)?;
        self.renderer.set_target(Some(&target))?;
        let render_res =
            self.scene_renderer
                .render_scene(&self.renderer, text, scene, viewport, bg);
        let read_res = match render_res {
            Ok(()) => self
                .renderer
                .read_pixels(None)
                .and_then(|s| s.copy_rgba32()),
            Err(err) => Err(err),
        };
        if let Err(err) = self.renderer.set_target(None) {
            eprintln!("math-viz-rust: failed to reset render target: {err}");
        }
        drop(target);
        read_res
    }
}

impl Drop for HeadlessTarget {
    fn drop(&mut self) {
        self.scene_renderer.clear_gpu();
    }
}

/// Renders a single deterministic frame (`reduced_motion: true`) and writes a PNG to `out_path`.
pub fn run_shot(args: &CliArgs, out_path: &Path) -> Result<(), String> {
    let viewport = args.to_viewport();
    let mut target = HeadlessTarget::new(args.width, args.height)?;
    let driver = target.renderer.driver_label();
    eprintln!("math-viz-rust --shot: renderer={driver}");

    let mut text = TextEngine::new();
    let config = args.to_app_config(system_theme(), true);
    let mut app = AppState::new(config);
    let mut scene = SceneList::new();
    app.render(viewport, &mut text, &mut scene);
    let bg = app.active_palette().background;

    let (w, h, rgba) = target.render_to_rgba(&mut text, &scene, viewport, bg)?;
    write_png(out_path, w, h, &rgba)?;
    eprintln!(
        "math-viz-rust --shot: wrote {w}x{h} PNG to {}",
        out_path.display()
    );
    Ok(())
}

/// Writes tightly-packed RGBA8 pixel data to a PNG file (creating parent directories if needed).
pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create directory {}: {e}", parent.display()))?;
    }
    let file =
        File::create(path).map_err(|e| format!("failed to create PNG {}: {e}", path.display()))?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder
        .write_header()
        .map_err(|e| format!("failed to write PNG header: {e}"))?;
    png_writer
        .write_image_data(rgba)
        .map_err(|e| format!("failed to write PNG data: {e}"))?;
    Ok(())
}

fn f32_to_u32_rounded(v: f32) -> u32 {
    if !v.is_finite() || v <= 1.0 {
        return 1;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Value is clamped to [1.0, 16384.0]"
    )]
    {
        v.round().clamp(1.0, 16_384.0) as u32
    }
}
