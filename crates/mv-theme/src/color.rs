//! Pure sans-IO color types, OKLCH conversions, CSS Color 4 gamut mapping, and mixing.

/// A perceptual-gamma sRGB color in `[0.0, 1.0]` for `SDL_COLORSPACE_SRGB`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Red channel in `[0.0, 1.0]`.
    pub r: f32,
    /// Green channel in `[0.0, 1.0]`.
    pub g: f32,
    /// Blue channel in `[0.0, 1.0]`.
    pub b: f32,
    /// Alpha channel in `[0.0, 1.0]`.
    pub a: f32,
}

impl Color {
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    /// Opaque sRGB white.
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    /// Opaque sRGB black.
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);

    /// Creates a new sRGB color.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates an opaque sRGB color.
    #[must_use]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::new(r, g, b, 1.0)
    }

    /// Returns a copy of this color with its alpha replaced (clamped to `[0.0, 1.0]`).
    #[must_use]
    pub const fn with_alpha(self, a: f32) -> Self {
        let clamped = if a < 0.0 {
            0.0
        } else if a > 1.0 {
            1.0
        } else {
            a
        };
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a: clamped,
        }
    }

    /// Converts this color to 8-bit unorm RGBA bytes, rounding to nearest integer.
    #[must_use]
    pub fn to_rgba8(self) -> [u8; 4] {
        [
            channel_to_u8(self.r),
            channel_to_u8(self.g),
            channel_to_u8(self.b),
            channel_to_u8(self.a),
        ]
    }

    /// Linearly interpolates between `self` and `other` in sRGB transfer space.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let u = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * u,
            g: self.g + (other.g - self.g) * u,
            b: self.b + (other.b - self.b) * u,
            a: self.a + (other.a - self.a) * u,
        }
    }

    /// Converts this sRGB color to Display-P3 transfer space.
    #[must_use]
    pub fn to_display_p3(self) -> ColorP3 {
        let lr = srgb_to_linear(f64::from(self.r.clamp(0.0, 1.0)));
        let lg = srgb_to_linear(f64::from(self.g.clamp(0.0, 1.0)));
        let lb = srgb_to_linear(f64::from(self.b.clamp(0.0, 1.0)));
        let [pr, pg, pb] = linear_srgb_to_linear_p3([lr, lg, lb]);
        ColorP3 {
            r: to_f32(linear_to_srgb(pr.clamp(0.0, 1.0))),
            g: to_f32(linear_to_srgb(pg.clamp(0.0, 1.0))),
            b: to_f32(linear_to_srgb(pb.clamp(0.0, 1.0))),
            a: self.a.clamp(0.0, 1.0),
        }
    }

    /// Computes WCAG 2.x relative luminance in linear sRGB.
    #[must_use]
    pub fn relative_luminance(self) -> f32 {
        let lr = srgb_to_linear(f64::from(self.r.clamp(0.0, 1.0)));
        let lg = srgb_to_linear(f64::from(self.g.clamp(0.0, 1.0)));
        let lb = srgb_to_linear(f64::from(self.b.clamp(0.0, 1.0)));
        to_f32(0.2126 * lr + 0.7152 * lg + 0.0722 * lb)
    }

    /// Computes the WCAG 2.x contrast ratio between `self` and `other` (`>= 1.0`).
    #[must_use]
    pub fn contrast_ratio(self, other: Self) -> f32 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }
}

/// A Display-P3 color in transfer space `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorP3 {
    /// Red channel in `[0.0, 1.0]`.
    pub r: f32,
    /// Green channel in `[0.0, 1.0]`.
    pub g: f32,
    /// Blue channel in `[0.0, 1.0]`.
    pub b: f32,
    /// Alpha channel in `[0.0, 1.0]`.
    pub a: f32,
}

impl ColorP3 {
    /// Creates a new Display-P3 color.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Returns a copy with its alpha replaced (clamped to `[0.0, 1.0]`).
    #[must_use]
    pub const fn with_alpha(self, a: f32) -> Self {
        let clamped = if a < 0.0 {
            0.0
        } else if a > 1.0 {
            1.0
        } else {
            a
        };
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a: clamped,
        }
    }

    /// Converts this Display-P3 color to 8-bit unorm RGBA bytes.
    #[must_use]
    pub fn to_rgba8(self) -> [u8; 4] {
        [
            channel_to_u8(self.r),
            channel_to_u8(self.g),
            channel_to_u8(self.b),
            channel_to_u8(self.a),
        ]
    }
}

/// A color in the CSS Color 4 OKLCH cylindrical perceptual space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklch {
    /// Perceptual lightness in `[0.0, 1.0]`.
    pub l: f32,
    /// Chroma `>= 0.0`.
    pub c: f32,
    /// Hue angle in degrees.
    pub h: f32,
    /// Alpha channel in `[0.0, 1.0]`.
    pub a: f32,
}

impl Oklch {
    /// Creates a new OKLCH color with explicit alpha.
    #[must_use]
    pub const fn new(l: f32, c: f32, h: f32, a: f32) -> Self {
        Self { l, c, h, a }
    }

    /// Creates an opaque OKLCH color (`a = 1.0`).
    #[must_use]
    pub const fn opaque(l: f32, c: f32, h: f32) -> Self {
        Self::new(l, c, h, 1.0)
    }

    /// Returns a copy with its alpha replaced (clamped to `[0.0, 1.0]`).
    #[must_use]
    pub const fn with_alpha(self, a: f32) -> Self {
        let clamped = if a < 0.0 {
            0.0
        } else if a > 1.0 {
            1.0
        } else {
            a
        };
        Self {
            l: self.l,
            c: self.c,
            h: self.h,
            a: clamped,
        }
    }

    /// Converts this OKLCH color to sRGB using exact CSS Color 4 chroma-reduction gamut mapping.
    #[must_use]
    pub fn to_srgb(self) -> Color {
        let [r, g, b] = gamut_map_oklch(self, Gamut::Srgb);
        Color {
            r: to_f32(r),
            g: to_f32(g),
            b: to_f32(b),
            a: to_f32(sanitize_unit(f64::from(self.a))),
        }
    }

    /// Converts this OKLCH color to Display-P3 using exact CSS Color 4 chroma-reduction gamut mapping.
    #[must_use]
    pub fn to_display_p3(self) -> ColorP3 {
        let [r, g, b] = gamut_map_oklch(self, Gamut::DisplayP3);
        ColorP3 {
            r: to_f32(r),
            g: to_f32(g),
            b: to_f32(b),
            a: to_f32(sanitize_unit(f64::from(self.a))),
        }
    }

    /// Mixes `self` (weight `p1` in `[0.0, 1.0]`) with `other` (weight `1.0 - p1`) in OKLCH space.
    #[must_use]
    pub fn mix(self, p1: f32, other: Self) -> Self {
        color_mix_oklch(self, p1, other)
    }
}

/// Mixes two OKLCH colors matching CSS `color-mix(in oklch, c1 (p1 * 100)%, c2)`.
///
/// Uses shorter-arc hue interpolation, handles achromatic hues as powerless,
/// and interpolates channels premultiplied by alpha.
#[must_use]
pub fn color_mix_oklch(c1: Oklch, p1: f32, c2: Oklch) -> Oklch {
    let w1 = sanitize_unit(f64::from(p1));
    let w2 = 1.0 - w1;

    let l1 = sanitize_unit(f64::from(c1.l));
    let l2 = sanitize_unit(f64::from(c2.l));
    let ch1 = sanitize_non_negative(f64::from(c1.c));
    let ch2 = sanitize_non_negative(f64::from(c2.c));
    let a1 = sanitize_unit(f64::from(c1.a));
    let a2 = sanitize_unit(f64::from(c2.a));

    let alpha = (w1 * a1 + w2 * a2).clamp(0.0, 1.0);
    let (l, c) = if alpha <= f64::EPSILON {
        (w1 * l1 + w2 * l2, w1 * ch1 + w2 * ch2)
    } else {
        (
            (w1 * l1 * a1 + w2 * l2 * a2) / alpha,
            (w1 * ch1 * a1 + w2 * ch2 * a2) / alpha,
        )
    };

    let h1_powerless = ch1 <= ACHROMATIC_EPS || !c1.h.is_finite();
    let h2_powerless = ch2 <= ACHROMATIC_EPS || !c2.h.is_finite();

    let h = match (h1_powerless, h2_powerless) {
        (true, true) => 0.0,
        (true, false) => normalize_hue(f64::from(c2.h)),
        (false, true) => normalize_hue(f64::from(c1.h)),
        (false, false) => {
            let nh1 = normalize_hue(f64::from(c1.h));
            let nh2 = normalize_hue(f64::from(c2.h));
            let mut delta = nh2 - nh1;
            if delta > 180.0 {
                delta -= 360.0;
            } else if delta < -180.0 {
                delta += 360.0;
            }
            normalize_hue(nh1 + delta * w2)
        }
    };

    Oklch {
        l: to_f32(l.clamp(0.0, 1.0)),
        c: to_f32(c.max(0.0)),
        h: to_f32(h),
        a: to_f32(alpha),
    }
}

const ACHROMATIC_EPS: f64 = 1e-6;
const CSS_JND: f64 = 0.02;
const CSS_EPSILON: f64 = 0.0001;

#[derive(Clone, Copy)]
enum Gamut {
    Srgb,
    DisplayP3,
}

fn sanitize_unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_non_negative(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

fn normalize_hue(h: f64) -> f64 {
    if !h.is_finite() {
        return 0.0;
    }
    h.rem_euclid(360.0)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "intentional f64 intermediate -> f32 color channel narrowing"
)]
const fn to_f32(v: f64) -> f32 {
    v as f32
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to [0.0, 1.0] before scaling to [0, 255] and rounding"
)]
fn channel_to_u8(v: f32) -> u8 {
    let clamped = if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (clamped * 255.0).round() as u8
}

/// Converts OKLCH (`l`, `c`, `h` in degrees) to OKLab `[L, a, b]`.
fn oklch_to_oklab(l: f64, c: f64, h_deg: f64) -> [f64; 3] {
    let rad = h_deg.to_radians();
    [l, c * rad.cos(), c * rad.sin()]
}

/// Converts OKLab `[L, a, b]` to linear sRGB `[r, g, b]` using exact CSS Color 4 matrices.
fn oklab_to_linear_srgb(lab: [f64; 3]) -> [f64; 3] {
    let [l, a, b] = lab;
    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548_0 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    [
        4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3,
        -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3,
    ]
}

/// Converts linear sRGB `[r, g, b]` to OKLab `[L, a, b]`.
fn linear_srgb_to_oklab(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb;
    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    [
        0.210_454_255_3 * l_ + 0.793_617_785_0 * m_ - 0.004_072_046_8 * s_,
        1.977_998_495_1 * l_ - 2.428_592_205_0 * m_ + 0.450_593_709_9 * s_,
        0.025_904_037_1 * l_ + 0.782_771_766_2 * m_ - 0.808_675_766_0 * s_,
    ]
}

/// Converts linear sRGB to linear Display-P3 via XYZ D65.
fn linear_srgb_to_linear_p3(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb;
    // Linear sRGB -> XYZ D65 (CSS Color 4)
    let x = 0.412_390_799_3 * r + 0.357_584_339_4 * g + 0.180_480_788_4 * b;
    let y = 0.212_639_005_9 * r + 0.715_168_678_8 * g + 0.072_192_315_4 * b;
    let z = 0.019_330_818_7 * r + 0.119_194_779_8 * g + 0.950_532_152_2 * b;
    // XYZ D65 -> Linear Display-P3 (CSS Color 4)
    [
        2.493_496_911_9 * x - 0.931_383_617_9 * y - 0.402_710_784_5 * z,
        -0.829_488_969_6 * x + 1.762_664_060_3 * y + 0.023_624_685_8 * z,
        0.035_845_830_2 * x - 0.076_172_389_3 * y + 0.956_884_524_0 * z,
    ]
}

/// Converts linear Display-P3 back to linear sRGB via XYZ D65.
fn linear_p3_to_linear_srgb(p3: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = p3;
    // Linear Display-P3 -> XYZ D65 (CSS Color 4)
    let x = 0.486_570_948_6 * r + 0.265_667_693_2 * g + 0.198_217_285_2 * b;
    let y = 0.228_974_564_1 * r + 0.691_738_521_8 * g + 0.079_286_914_1 * b;
    let z = 0.000_000_000_0 * r + 0.045_113_381_9 * g + 1.043_944_368_9 * b;
    // XYZ D65 -> Linear sRGB (CSS Color 4)
    [
        3.240_969_941_9 * x - 1.537_383_177_6 * y - 0.498_610_760_3 * z,
        -0.969_243_636_3 * x + 1.875_967_501_5 * y + 0.041_555_057_4 * z,
        0.055_630_079_7 * x - 0.203_976_958_9 * y + 1.056_971_514_2 * z,
    ]
}

/// Converts a linear light component `[0, 1]` to sRGB / Display-P3 transfer space.
fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Converts an sRGB transfer-space component `[0, 1]` to linear light.
fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn oklch_to_linear_target(l: f64, c: f64, h_deg: f64, gamut: Gamut) -> [f64; 3] {
    let srgb = oklab_to_linear_srgb(oklch_to_oklab(l, c, h_deg));
    match gamut {
        Gamut::Srgb => srgb,
        Gamut::DisplayP3 => linear_srgb_to_linear_p3(srgb),
    }
}

fn linear_target_to_oklab(rgb: [f64; 3], gamut: Gamut) -> [f64; 3] {
    let srgb = match gamut {
        Gamut::Srgb => rgb,
        Gamut::DisplayP3 => linear_p3_to_linear_srgb(rgb),
    };
    linear_srgb_to_oklab(srgb)
}

fn in_gamut(rgb: [f64; 3]) -> bool {
    rgb[0] >= 0.0
        && rgb[0] <= 1.0
        && rgb[1] >= 0.0
        && rgb[1] <= 1.0
        && rgb[2] >= 0.0
        && rgb[2] <= 1.0
}

fn clip(rgb: [f64; 3]) -> [f64; 3] {
    [
        rgb[0].clamp(0.0, 1.0),
        rgb[1].clamp(0.0, 1.0),
        rgb[2].clamp(0.0, 1.0),
    ]
}

fn delta_e_ok(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dl = a[0] - b[0];
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    (dl * dl + da * da + db * db).sqrt()
}

/// Exact CSS Color 4 OKLCH binary-search chroma-reduction gamut mapping.
///
/// Returns transfer-encoded `[r, g, b]` guaranteed finite and inside `[0.0, 1.0]`.
fn gamut_map_oklch(origin: Oklch, gamut: Gamut) -> [f64; 3] {
    let l = sanitize_unit(f64::from(origin.l));
    if l >= 1.0 {
        return [1.0, 1.0, 1.0];
    }
    if l <= 0.0 {
        return [0.0, 0.0, 0.0];
    }

    let c_orig = sanitize_non_negative(f64::from(origin.c));
    let h = normalize_hue(f64::from(origin.h));

    let raw = oklch_to_linear_target(l, c_orig, h, gamut);
    if in_gamut(raw) {
        return [
            linear_to_srgb(raw[0]).clamp(0.0, 1.0),
            linear_to_srgb(raw[1]).clamp(0.0, 1.0),
            linear_to_srgb(raw[2]).clamp(0.0, 1.0),
        ];
    }

    let mut clipped = clip(raw);
    let origin_lab = oklch_to_oklab(l, c_orig, h);
    // W3C CSS Color 4 §13.2 Step 8: return clip(origin) immediately when within JND.
    if delta_e_ok(linear_target_to_oklab(clipped, gamut), origin_lab) < CSS_JND {
        return [
            linear_to_srgb(clipped[0]).clamp(0.0, 1.0),
            linear_to_srgb(clipped[1]).clamp(0.0, 1.0),
            linear_to_srgb(clipped[2]).clamp(0.0, 1.0),
        ];
    }

    let mut min_c = 0.0_f64;
    let mut max_c = c_orig;
    let mut min_in_gamut = true;

    // Bounded iteration count guarantees termination even for extreme f32 chroma values.
    for _ in 0..64 {
        if max_c - min_c <= CSS_EPSILON {
            break;
        }
        let mid_c = 0.5 * (min_c + max_c);
        let current = oklch_to_linear_target(l, mid_c, h, gamut);

        if min_in_gamut && in_gamut(current) {
            min_c = mid_c;
            continue;
        }

        clipped = clip(current);
        let cur_lab = oklch_to_oklab(l, mid_c, h);
        let clip_lab = linear_target_to_oklab(clipped, gamut);
        let e = delta_e_ok(clip_lab, cur_lab);

        if e < CSS_JND {
            if CSS_JND - e < CSS_EPSILON {
                break;
            }
            min_in_gamut = false;
            min_c = mid_c;
        } else {
            max_c = mid_c;
        }
    }

    [
        linear_to_srgb(clipped[0]).clamp(0.0, 1.0),
        linear_to_srgb(clipped[1]).clamp(0.0, 1.0),
        linear_to_srgb(clipped[2]).clamp(0.0, 1.0),
    ]
}
