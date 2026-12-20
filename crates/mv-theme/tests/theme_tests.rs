//! Integration and property-based tests for `mv-theme`.

use mv_theme::{
    ALL_ICONS, ALL_THEMES, AppearanceMode, Color, DARK_THEMES, IconPrimitive, LIGHT_THEMES, Oklch,
    PathCommand, SystemScheme, ThemeId, ThemePreferences, color_mix_oklch, is_mobile_layout,
    is_portrait, is_welcome_stacked,
};
use proptest::prelude::*;

fn assert_finite_unit(v: f32, label: &str) {
    assert!(v.is_finite(), "{label} must be finite, got {v}");
    assert!(
        (0.0..=1.0).contains(&v),
        "{label} must be in [0, 1], got {v}"
    );
}

#[test]
fn oklch_known_endpoints_map_accurately() {
    let white = Oklch::opaque(1.0, 0.0, 0.0).to_srgb();
    assert_eq!(white.to_rgba8(), [255, 255, 255, 255]);

    let black = Oklch::opaque(0.0, 0.0, 0.0).to_srgb();
    assert_eq!(black.to_rgba8(), [0, 0, 0, 255]);

    let white_p3 = Oklch::opaque(1.0, 0.0, 123.0).to_display_p3();
    assert_eq!(white_p3.to_rgba8(), [255, 255, 255, 255]);

    let black_p3 = Oklch::opaque(0.0, 0.4, 240.0).to_display_p3();
    assert_eq!(black_p3.to_rgba8(), [0, 0, 0, 255]);

    let translucent = Oklch::new(0.5, 0.1, 180.0, 0.4).to_srgb();
    assert!((translucent.a - 0.4).abs() < 1e-6);
}

#[test]
fn out_of_gamut_oklch_preserves_display_p3_headroom_over_srgb() {
    // High-chroma green sits outside sRGB while staying inside/near Display-P3.
    let vivid_green = Oklch::opaque(0.75, 0.28, 145.0);
    let srgb = vivid_green.to_srgb();
    let p3 = vivid_green.to_display_p3();
    assert_finite_unit(srgb.r, "srgb.r");
    assert_finite_unit(srgb.g, "srgb.g");
    assert_finite_unit(srgb.b, "srgb.b");
    assert_finite_unit(p3.r, "p3.r");
    assert_finite_unit(p3.g, "p3.g");
    assert_finite_unit(p3.b, "p3.b");
    // Green channel remains dominant in both gamuts.
    assert!(srgb.g > srgb.r && srgb.g > srgb.b);
    assert!(p3.g > p3.r && p3.g > p3.b);
}

#[test]
fn slightly_out_of_gamut_within_jnd_returns_clipped_directly() {
    // ElectricCyan primary/chart_line: slightly outside sRGB, within CSS Color 4 JND (0.02).
    let cyan = Oklch::opaque(0.8442, 0.1457, 209.29);
    let mapped = cyan.to_srgb();

    // Direct clip(origin) in linear sRGB (CSS Color 4 matrices) for (0.8442, 0.1457, 209.29).
    let h = 209.29_f64.to_radians();
    let l = 0.8442_f64;
    let a = 0.1457_f64 * h.cos();
    let b = 0.1457_f64 * h.sin();
    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548_0 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let raw_r = 4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3;
    let raw_g = -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3;
    let raw_b = -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3;
    assert!(
        raw_r < 0.0,
        "expected ElectricCyan raw red out of gamut: {raw_r}"
    );
    let encode = |c: f64| {
        let clamped = c.clamp(0.0, 1.0);
        if clamped <= 0.003_130_8 {
            12.92 * clamped
        } else {
            1.055 * clamped.powf(1.0 / 2.4) - 0.055
        }
    };
    let (er, eg, eb) = (encode(raw_r), encode(raw_g), encode(raw_b));
    assert!(
        (f64::from(mapped.r) - er).abs() < 1e-6,
        "r: {} vs {er}",
        mapped.r
    );
    assert!(
        (f64::from(mapped.g) - eg).abs() < 1e-6,
        "g: {} vs {eg}",
        mapped.g
    );
    assert!(
        (f64::from(mapped.b) - eb).abs() < 1e-6,
        "b: {} vs {eb}",
        mapped.b
    );
}

#[test]
fn color_mix_oklch_uses_shorter_hue_arc_and_handles_achromatic() {
    // 350° and 10° wrap across 0°, so the midpoint must be 0° (not 180°).
    let a = Oklch::opaque(0.6, 0.15, 350.0);
    let b = Oklch::opaque(0.6, 0.15, 10.0);
    let mid = color_mix_oklch(a, 0.5, b);
    let dist_to_zero = mid.h.min(360.0 - mid.h);
    assert!(
        dist_to_zero < 1e-3,
        "expected shorter-arc hue near 0°, got {}",
        mid.h
    );

    // Achromatic color has powerless hue: must adopt the chromatic color's hue.
    let gray = Oklch::opaque(0.2, 0.0, 42.0);
    let cyan = Oklch::opaque(0.8, 0.12, 200.0);
    let mixed = color_mix_oklch(gray, 0.5, cyan);
    assert!((mixed.h - 200.0).abs() < 1e-3, "got hue {}", mixed.h);
    assert!((mixed.l - 0.5).abs() < 1e-5);
    assert!((mixed.c - 0.06).abs() < 1e-5);

    // Endpoints return matching lightness/chroma.
    let end1 = color_mix_oklch(a, 1.0, b);
    let end0 = color_mix_oklch(a, 0.0, b);
    assert!((end1.h - 350.0).abs() < 1e-3);
    assert!((end0.h - 10.0).abs() < 1e-3);
}

#[test]
fn all_six_themes_have_valid_contrast_polarity_and_derived_tokens() {
    assert_eq!(DARK_THEMES.len(), 3);
    assert_eq!(LIGHT_THEMES.len(), 3);

    for id in ALL_THEMES {
        let p = id.palette();
        assert_eq!(ThemeId::from_slug(id.slug()), Some(id));
        assert!(!id.display_name().is_empty());

        let bg_lum = p.background.relative_luminance();
        let fg_lum = p.foreground.relative_luminance();
        if id.is_dark() {
            assert!(p.is_dark);
            assert!(
                bg_lum < 0.1,
                "{}: dark background luminance too high: {bg_lum}",
                id.slug()
            );
            assert!(
                fg_lum > 0.7,
                "{}: dark foreground luminance too low: {fg_lum}",
                id.slug()
            );
            assert_eq!(p.shadow_color, Color::TRANSPARENT);
            assert_ne!(p.section, p.card);
        } else {
            assert!(!p.is_dark);
            assert!(
                bg_lum > 0.8,
                "{}: light background luminance too low: {bg_lum}",
                id.slug()
            );
            assert!(
                fg_lum < 0.15,
                "{}: light foreground luminance too high: {fg_lum}",
                id.slug()
            );
            assert!((p.shadow_color.a - 0.12).abs() < 1e-6);
            assert_eq!(p.section, p.card);
        }

        // WCAG AA minimum text contrast (4.5:1) holds for foreground and foreground_muted.
        assert!(
            p.foreground.contrast_ratio(p.background) >= 7.0,
            "{}: foreground contrast too low",
            id.slug()
        );
        assert!(
            p.foreground_muted.contrast_ratio(p.background) >= 4.5,
            "{}: foreground_muted contrast too low",
            id.slug()
        );

        // Semantic aliases match the spec.
        assert_eq!(p.param_a, p.ordinal_03);
        assert_eq!(p.param_k, p.ordinal_07);
        assert_eq!(p.param_b, p.ordinal_06);
        assert_eq!(p.param_h, p.ordinal_08);
        assert_eq!(p.p_ink, p.ordinal_05);
        assert_eq!(p.q_ink, p.ordinal_02);
        assert!((p.chart_glow.a - 0.4).abs() < 1e-6);
    }
}

#[test]
fn theme_preferences_resolve_defaults_and_respect_polarity() {
    let mut prefs = ThemePreferences::default();
    assert_eq!(prefs.resolve(SystemScheme::Dark), ThemeId::ArcticIce);
    assert_eq!(prefs.resolve(SystemScheme::Light), ThemeId::EducationalWarm);

    prefs = prefs.with_appearance(AppearanceMode::Dark);
    assert_eq!(prefs.resolve(SystemScheme::Light), ThemeId::ArcticIce);

    // Wrong polarity update is ignored.
    prefs.set_theme(ThemeId::CleanTeal, SystemScheme::Dark);
    assert_eq!(prefs.dark_theme, ThemeId::ArcticIce);

    prefs.set_theme(ThemeId::MidnightViolet, SystemScheme::Dark);
    assert_eq!(prefs.resolve(SystemScheme::Dark), ThemeId::MidnightViolet);

    prefs = prefs.with_appearance(AppearanceMode::Light);
    prefs.set_theme(ThemeId::SageEditorial, SystemScheme::Dark);
    assert_eq!(prefs.resolve(SystemScheme::Dark), ThemeId::SageEditorial);
}

#[test]
fn all_fourteen_icons_have_non_empty_finite_geometry() {
    assert_eq!(ALL_ICONS.len(), 14);
    for icon_id in ALL_ICONS {
        let def = icon_id.def();
        assert_eq!(def.id, icon_id);
        let (vx, vy, vw, vh) = def.view_box;
        assert!(vx.is_finite() && vy.is_finite() && vw > 0.0 && vh > 0.0);
        let (dw, dh) = def.default_size;
        assert!(dw > 0.0 && dh > 0.0);
        assert!(
            !def.primitives.is_empty(),
            "{icon_id:?} must contain geometry"
        );

        for prim in def.primitives {
            match *prim {
                IconPrimitive::Path { commands, .. } => {
                    assert!(!commands.is_empty(), "{icon_id:?} has empty path");
                    for cmd in commands {
                        match *cmd {
                            PathCommand::MoveTo(pt) | PathCommand::LineTo(pt) => {
                                assert!(pt.x.is_finite() && pt.y.is_finite());
                            }
                            PathCommand::CubicTo { c1, c2, to } => {
                                assert!(c1.x.is_finite() && c1.y.is_finite());
                                assert!(c2.x.is_finite() && c2.y.is_finite());
                                assert!(to.x.is_finite() && to.y.is_finite());
                            }
                            PathCommand::QuadraticTo { c, to } => {
                                assert!(c.x.is_finite() && c.y.is_finite());
                                assert!(to.x.is_finite() && to.y.is_finite());
                            }
                            PathCommand::ArcTo { rx, ry, to, .. } => {
                                assert!(rx > 0.0 && ry > 0.0);
                                assert!(to.x.is_finite() && to.y.is_finite());
                            }
                            PathCommand::Close => {}
                        }
                    }
                }
                IconPrimitive::Circle { cx, cy, r, .. } => {
                    assert!(cx.is_finite() && cy.is_finite() && r > 0.0);
                }
                IconPrimitive::Rect {
                    x,
                    y,
                    width,
                    height,
                    rx,
                    ..
                } => {
                    assert!(x.is_finite() && y.is_finite());
                    assert!(width > 0.0 && height > 0.0 && rx >= 0.0);
                }
                IconPrimitive::Line { from, to, stroke } => {
                    assert!(from.x.is_finite() && from.y.is_finite());
                    assert!(to.x.is_finite() && to.y.is_finite());
                    assert!(stroke.width > 0.0);
                }
                IconPrimitive::Polyline { points, .. } => {
                    assert!(points.len() >= 2);
                    for pt in points {
                        assert!(pt.x.is_finite() && pt.y.is_finite());
                    }
                }
            }
        }
    }
}

#[test]
fn responsive_breakpoint_helpers_match_spec() {
    assert!(is_portrait(390.0, 844.0));
    assert!(is_mobile_layout(390.0, 844.0));
    assert!(!is_mobile_layout(1280.0, 800.0));
    assert!(is_mobile_layout(844.0, 390.0));
    assert!(!is_portrait(844.0, 390.0));
    assert!(is_welcome_stacked(900.0, 1200.0));
    assert!(!is_welcome_stacked(1440.0, 900.0));
}

proptest! {
    #[test]
    fn oklch_to_srgb_and_p3_always_finite_unit(
        l in -1.0_f32..2.0,
        c in -0.5_f32..1.5,
        h in -720.0_f32..720.0,
        a in -0.5_f32..1.5,
    ) {
        let ok = Oklch::new(l, c, h, a);
        let srgb = ok.to_srgb();
        assert_finite_unit(srgb.r, "srgb.r");
        assert_finite_unit(srgb.g, "srgb.g");
        assert_finite_unit(srgb.b, "srgb.b");
        assert_finite_unit(srgb.a, "srgb.a");

        let p3 = ok.to_display_p3();
        assert_finite_unit(p3.r, "p3.r");
        assert_finite_unit(p3.g, "p3.g");
        assert_finite_unit(p3.b, "p3.b");
        assert_finite_unit(p3.a, "p3.a");
    }

    #[test]
    fn color_mix_oklch_invariants(
        l1 in 0.0_f32..1.0,
        c1 in 0.0_f32..0.4,
        h1 in 0.0_f32..360.0,
        a1 in 0.0_f32..1.0,
        l2 in 0.0_f32..1.0,
        c2 in 0.0_f32..0.4,
        h2 in 0.0_f32..360.0,
        a2 in 0.0_f32..1.0,
        p in 0.0_f32..1.0,
    ) {
        let col1 = Oklch::new(l1, c1, h1, a1);
        let col2 = Oklch::new(l2, c2, h2, a2);
        let mixed = color_mix_oklch(col1, p, col2);

        assert_finite_unit(mixed.l, "mixed.l");
        assert_finite_unit(mixed.a, "mixed.a");
        prop_assert!(mixed.c.is_finite() && mixed.c >= 0.0);
        prop_assert!(mixed.h.is_finite() && (0.0..360.0).contains(&mixed.h));

        // Alpha blends linearly in premultiplied color-mix.
        let expected_a = p * a1 + (1.0 - p) * a2;
        prop_assert!((mixed.a - expected_a).abs() < 1e-4);

        // Symmetry: mix(c1, p, c2) == mix(c2, 1-p, c1) in L, C, and A.
        let swapped = color_mix_oklch(col2, 1.0 - p, col1);
        prop_assert!((mixed.l - swapped.l).abs() < 1e-4);
        prop_assert!((mixed.c - swapped.c).abs() < 1e-4);
        prop_assert!((mixed.a - swapped.a).abs() < 1e-4);
    }
}
