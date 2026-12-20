//! Procedural 8x-downsampled Gaussian-blurred ellipse textures for `SceneCmd::BackdropGlow`.

use mv_draw::{BackdropGlowCmd, GlowStop};
use mv_theme::Color;

use crate::raii::{SdlRenderer, SdlTexture};

const MAX_CACHED_GLOWS: usize = 16;
const DOWNSAMPLE: f32 = 8.0;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct GlowKey {
    tex_w: u32,
    tex_h: u32,
    rx_q: u32,
    ry_q: u32,
    std_dev_q: u32,
    alpha_q: u32,
    stops: Vec<(u32, u8, u8, u8, u8)>,
}

impl GlowKey {
    fn from_cmd(cmd: &BackdropGlowCmd) -> Self {
        let tex_w = f32_to_u32_clamped((cmd.rect.w / DOWNSAMPLE).round(), 16, 512);
        let tex_h = f32_to_u32_clamped((cmd.rect.h / DOWNSAMPLE).round(), 16, 512);
        let stops = cmd
            .stops
            .iter()
            .map(|s| {
                (
                    quantize_u8_scaled(s.offset, 1000.0),
                    to_u8(s.color.r),
                    to_u8(s.color.g),
                    to_u8(s.color.b),
                    to_u8(s.color.a),
                )
            })
            .collect();
        Self {
            tex_w,
            tex_h,
            rx_q: quantize_u8_scaled(cmd.rx / DOWNSAMPLE, 10.0),
            ry_q: quantize_u8_scaled(cmd.ry / DOWNSAMPLE, 10.0),
            std_dev_q: quantize_u8_scaled(cmd.std_dev / DOWNSAMPLE, 10.0),
            alpha_q: quantize_u8_scaled(cmd.alpha, 1000.0),
            stops,
        }
    }
}

/// Caches procedural Gaussian ellipse glow textures upscaled with `SDL_SCALEMODE_LINEAR`.
#[derive(Debug, Default)]
pub struct GlowCache {
    entries: Vec<(GlowKey, SdlTexture)>,
}

impl GlowCache {
    /// Creates an empty glow texture cache.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Drops all cached GPU textures before the owning `SDL_Renderer` is destroyed.
    pub fn clear_gpu(&mut self) {
        self.entries.clear();
    }

    /// Returns a cached (or freshly generated) Gaussian ellipse glow texture for `cmd`.
    pub fn get_or_create(
        &mut self,
        renderer: &SdlRenderer,
        cmd: &BackdropGlowCmd,
    ) -> Result<&SdlTexture, String> {
        let key = GlowKey::from_cmd(cmd);
        let existing_pos = self.entries.iter().position(|(k, _)| *k == key);
        if let Some(pos) = existing_pos {
            return self
                .entries
                .get(pos)
                .map(|(_, tex)| tex)
                .ok_or_else(|| "glow cache index out of bounds".to_owned());
        }

        if self.entries.len() >= MAX_CACHED_GLOWS {
            self.entries.clear();
        }

        let rgba = rasterize_glow(&GlowParams {
            width: key.tex_w,
            height: key.tex_h,
            rx: cmd.rx / DOWNSAMPLE,
            ry: cmd.ry / DOWNSAMPLE,
            sigma: cmd.std_dev / DOWNSAMPLE,
            overall_alpha: cmd.alpha,
            stops: &cmd.stops,
        });
        let tex = renderer.create_static_rgba32(key.tex_w, key.tex_h)?;
        let pitch = (key.tex_w as usize).saturating_mul(4);
        tex.update_rgba32(None, &rgba, pitch)?;
        self.entries.push((key, tex));
        self.entries
            .last()
            .map(|(_, t)| t)
            .ok_or_else(|| "glow cache unexpectedly empty".to_owned())
    }
}

/// Parameters for procedural Gaussian-blurred ellipse glow generation.
#[derive(Debug, Clone, Copy)]
pub struct GlowParams<'a> {
    /// Output texture width in pixels.
    pub width: u32,
    /// Output texture height in pixels.
    pub height: u32,
    /// Horizontal ellipse radius in texture pixels.
    pub rx: f32,
    /// Vertical ellipse radius in texture pixels.
    pub ry: f32,
    /// Separable 1D Gaussian blur standard deviation in texture pixels.
    pub sigma: f32,
    /// Overall opacity multiplier in `[0.0, 1.0]`.
    pub overall_alpha: f32,
    /// Horizontal gradient color stops.
    pub stops: &'a [GlowStop],
}

/// Renders an analytical ellipse mask with horizontal gradient stops blurred by a separable 1D Gaussian.
#[must_use]
pub fn rasterize_glow(params: &GlowParams<'_>) -> Vec<u8> {
    let w = params.width.max(1) as usize;
    let h = params.height.max(1) as usize;
    let len = w.saturating_mul(h);
    let mut src = vec![[0.0_f32; 4]; len];

    let cx = 0.5 * usize_to_f32(w);
    let cy = 0.5 * usize_to_f32(h);
    let safe_rx = if params.rx.is_finite() && params.rx > 0.5 {
        params.rx
    } else {
        0.35 * usize_to_f32(w)
    };
    let safe_ry = if params.ry.is_finite() && params.ry > 0.5 {
        params.ry
    } else {
        0.35 * usize_to_f32(h)
    };
    let safe_alpha = if params.overall_alpha.is_finite() {
        params.overall_alpha.clamp(0.0, 1.0)
    } else {
        0.0
    };

    for y in 0..h {
        let dy = (usize_to_f32(y) + 0.5 - cy) / safe_ry;
        for x in 0..w {
            let fx = usize_to_f32(x) + 0.5;
            let dx = (fx - cx) / safe_rx;
            let dist = (dx * dx + dy * dy).sqrt();
            // Smooth analytical anti-aliased edge on the ellipse mask.
            let mask = (1.0 - dist).mul_add(16.0, 0.5).clamp(0.0, 1.0);
            if mask <= 0.0 {
                continue;
            }
            let t = (fx / usize_to_f32(w)).clamp(0.0, 1.0);
            let c = sample_stops(params.stops, t);
            let a = (c.a * mask * safe_alpha).clamp(0.0, 1.0);
            let idx = y.saturating_mul(w).saturating_add(x);
            if let Some(px) = src.get_mut(idx) {
                // Store premultiplied RGB during Gaussian blur to prevent dark fringing.
                *px = [c.r * a, c.g * a, c.b * a, a];
            }
        }
    }

    let safe_sigma = if params.sigma.is_finite() && params.sigma > 0.1 {
        params.sigma.min(48.0)
    } else {
        0.0
    };
    let blurred = if safe_sigma > 0.1 {
        let kernel = gaussian_kernel(safe_sigma);
        let tmp = blur_horizontal(&src, w, h, &kernel);
        blur_vertical(&tmp, w, h, &kernel)
    } else {
        src
    };

    let mut rgba = vec![0u8; len.saturating_mul(4)];
    for (i, px) in blurred.iter().enumerate() {
        let a = px[3].clamp(0.0, 1.0);
        let (r, g, b) = if a > 1e-4 {
            (
                (px[0] / a).clamp(0.0, 1.0),
                (px[1] / a).clamp(0.0, 1.0),
                (px[2] / a).clamp(0.0, 1.0),
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        let base = i.saturating_mul(4);
        if let Some(dst) = rgba.get_mut(base..base.saturating_add(4))
            && let [dr, dg, db, da] = dst
        {
            *dr = to_u8(r);
            *dg = to_u8(g);
            *db = to_u8(b);
            *da = to_u8(a);
        }
    }
    rgba
}

fn sample_stops(stops: &[GlowStop], t: f32) -> Color {
    let Some(first) = stops.first() else {
        return Color::TRANSPARENT;
    };
    if stops.len() == 1 || t <= first.offset {
        return first.color;
    }
    let Some(last) = stops.last() else {
        return first.color;
    };
    if t >= last.offset {
        return last.color;
    }
    for pair in stops.windows(2) {
        if let [a, b] = pair
            && t >= a.offset
            && t <= b.offset
        {
            let span = b.offset - a.offset;
            let f = if span > 1e-6 {
                ((t - a.offset) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return Color {
                r: a.color.r + (b.color.r - a.color.r) * f,
                g: a.color.g + (b.color.g - a.color.g) * f,
                b: a.color.b + (b.color.b - a.color.b) * f,
                a: a.color.a + (b.color.a - a.color.a) * f,
            };
        }
    }
    last.color
}

fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let radius = f32_to_usize_clamped((sigma * 3.0).ceil(), 1, 64);
    let mut k = Vec::with_capacity(radius * 2 + 1);
    let denom = 2.0 * sigma * sigma;
    let mut sum = 0.0_f32;
    for i in 0..=(radius * 2) {
        let d = usize_to_f32(i) - usize_to_f32(radius);
        let w = (-(d * d) / denom).exp();
        k.push(w);
        sum += w;
    }
    if sum > 0.0 {
        for w in &mut k {
            *w /= sum;
        }
    }
    k
}

fn blur_horizontal(src: &[[f32; 4]], w: usize, h: usize, kernel: &[f32]) -> Vec<[f32; 4]> {
    let radius = kernel.len() / 2;
    let mut out = vec![[0.0_f32; 4]; src.len()];
    for y in 0..h {
        let row = y.saturating_mul(w);
        for x in 0..w {
            let mut acc = [0.0_f32; 4];
            for (ki, &kw) in kernel.iter().enumerate() {
                let cx = x
                    .saturating_add(ki)
                    .saturating_sub(radius)
                    .min(w.saturating_sub(1));
                if let Some(px) = src.get(row.saturating_add(cx)) {
                    acc[0] += px[0] * kw;
                    acc[1] += px[1] * kw;
                    acc[2] += px[2] * kw;
                    acc[3] += px[3] * kw;
                }
            }
            if let Some(dst) = out.get_mut(row.saturating_add(x)) {
                *dst = acc;
            }
        }
    }
    out
}

fn blur_vertical(src: &[[f32; 4]], w: usize, h: usize, kernel: &[f32]) -> Vec<[f32; 4]> {
    let radius = kernel.len() / 2;
    let mut out = vec![[0.0_f32; 4]; src.len()];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0_f32; 4];
            for (ki, &kw) in kernel.iter().enumerate() {
                let cy = y
                    .saturating_add(ki)
                    .saturating_sub(radius)
                    .min(h.saturating_sub(1));
                if let Some(px) = src.get(cy.saturating_mul(w).saturating_add(x)) {
                    acc[0] += px[0] * kw;
                    acc[1] += px[1] * kw;
                    acc[2] += px[2] * kw;
                    acc[3] += px[3] * kw;
                }
            }
            if let Some(dst) = out.get_mut(y.saturating_mul(w).saturating_add(x)) {
                *dst = acc;
            }
        }
    }
    out
}

fn to_u8(v: f32) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Value is clamped to [0.0, 255.0]"
    )]
    {
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    }
}

fn quantize_u8_scaled(v: f32, scale: f32) -> u32 {
    if !v.is_finite() || v <= 0.0 {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Value is clamped to [0.0, 1_000_000.0]"
    )]
    {
        (v * scale).round().clamp(0.0, 1_000_000.0) as u32
    }
}

fn usize_to_f32(v: usize) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Glow texture dimensions are <= 512"
    )]
    {
        v as f32
    }
}

fn f32_to_u32_clamped(v: f32, lo: u32, hi: u32) -> u32 {
    if !v.is_finite() {
        return lo;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "Clamped to positive [lo, hi] <= 512"
    )]
    {
        v.clamp(lo as f32, hi as f32) as u32
    }
}

fn f32_to_usize_clamped(v: f32, lo: usize, hi: usize) -> usize {
    if !v.is_finite() {
        return lo;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Clamped to positive [lo, hi] <= 64"
    )]
    {
        v.clamp(usize_to_f32(lo), usize_to_f32(hi)) as usize
    }
}
