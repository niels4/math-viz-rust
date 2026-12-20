//! Unit tests for font loading, zero-tofu coverage, variations, `tnum`, and glyph atlas.

use crate::{
    APPROX_CHAR, AtlasRect, FaceId, FontFamily, FontStack, FontStyle, GlyphAtlas, GlyphBitmap,
    GlyphKey, TextEngine,
};

#[test]
fn all_nine_embedded_fonts_parse_cleanly() {
    let stack = FontStack::new();
    for face in FaceId::ALL {
        let font = stack.font_ref(face);
        assert!(
            font.is_some(),
            "embedded font {} failed to parse",
            face.file_name()
        );
        assert!(
            !face.as_bytes().is_empty(),
            "embedded font {} has empty bytes",
            face.file_name()
        );
    }
}

#[test]
fn zero_tofu_ui_strings_in_work_sans() {
    let stack = FontStack::new();
    let styles = [
        FontStyle::sans(16.0),
        FontStyle::sans(16.0).with_weight(600.0),
        FontStyle::sans(16.0).with_weight(700.0),
        FontStyle::sans(16.0).with_weight(800.0),
        FontStyle::sans(16.0).with_italic(true),
    ];

    let ui_strings = [
        // WelcomePage
        "MathViz",
        "A demonstration of interactive UI elements with plotted functions that you can drag and stretch.",
        "Open the Function Viewer",
        "Pick a function, then change",
        "to apply shifting and scaling transforms",
        "Developer pages",
        // About MathViz modal
        "About MathViz",
        "Interactive mathematics visualization ported to Rust and SDL3.",
        "Close",
        "Version 0.1.0",
        "Press Esc or click outside to close.",
        // TopBar
        "MathViz home",
        "Function Viewer",
        "Functions · Transformations",
        "FUNCTIONS · TRANSFORMATIONS",
        "Settings",
        "GitHub",
        "GitHub repository",
        "Reset view to origin",
        "–",
        // SettingsMenu & Theme names
        "Appearance",
        "System",
        "Dark",
        "Light",
        "Your system is dark right now.",
        "Your system is light right now.",
        "Always dark.",
        "Always light.",
        "dark theme",
        "light theme",
        "Arctic Ice",
        "Electric Cyan",
        "Midnight Violet",
        "Educational Warm",
        "Clean Teal",
        "Sage Editorial",
        // FunctionSelector card
        "Function",
        "x",
        "x²",
        "x³",
        "sin x",
        // TransformSection card
        "Transform",
        "Reset all",
        "y scale",
        "y shift",
        "x scale",
        "x shift",
        "Flip upside down",
        "Mirror left to right",
        "Drag sideways · double-click: back to 1",
        "Enter",
        "apply ·",
        "Esc",
        "cancel ·",
        "nudge 0.1",
        // PointsSection card
        "Points",
        "P",
        "Q",
        "pinned",
        "moved",
        "above the view",
        "below the view",
        "left of the view",
        "right of the view",
        "point at the plane",
        "follows your pointer",
        "Type a number such as 1.5 ·",
        "puts back −1.00",
        "nudge 0.01",
    ];

    for style in styles {
        for text in ui_strings {
            for ch in text.chars() {
                let resolved = stack.resolve_glyph(ch, style);
                assert!(
                    resolved.is_some(),
                    "missing glyph U+{:04X} ({ch:?}) in {text:?} for {style:?}",
                    ch as u32
                );
                // Ensure Work Sans itself covers standard UI copy without falling back to symbols.
                let direct = stack.face_glyph_id(style.primary_face(), ch);
                assert_ne!(
                    direct,
                    0,
                    "WorkSans {} missing direct glyph U+{:04X} ({ch:?}) in {text:?}",
                    style.primary_face().file_name(),
                    ch as u32
                );
            }
        }
    }
}

#[test]
fn zero_tofu_math_and_mono_readouts() {
    let stack = FontStack::new();
    let math_samples = [
        "f(x) = sin(x)",
        "f(x) = x²",
        "f(x) = x³",
        "f(x) = a sin((x − h) / b) + k",
        "a · b × c − d + e = 0.00",
        "≈ 3.14",
        "−12.34",
        // Scientific notation exponents are rendered as raised ASCII digits in EquationLayout / PointReadout.
        "1.23 × 10",
        "0123456789.,−+()/",
    ];
    for italic in [false, true] {
        let style = FontStyle::math(20.0).with_italic(italic);
        for sample in math_samples {
            for ch in sample.chars() {
                assert!(
                    stack.resolve_glyph(ch, style).is_some(),
                    "missing math glyph U+{:04X} ({ch:?}) in {sample:?} (italic={italic})",
                    ch as u32
                );
            }
        }
    }

    let mono_samples = [
        "−123.45",
        "+0.00",
        "≈ 1.00",
        "0123456789.,−+",
        "a b h k P Q",
        "x² x³ sin x",
    ];
    for italic in [false, true] {
        let style = FontStyle::mono(14.0).with_italic(italic);
        for sample in mono_samples {
            for ch in sample.chars() {
                assert!(
                    stack.resolve_glyph(ch, style).is_some(),
                    "missing mono glyph U+{:04X} ({ch:?}) in {sample:?} (italic={italic})",
                    ch as u32
                );
            }
        }
    }
}

#[test]
fn approx_char_routes_to_symbol_fallbacks() {
    let stack = FontStack::new();

    let math_upright = stack.resolve_glyph(APPROX_CHAR, FontStyle::math(16.0));
    assert_eq!(
        math_upright.map(|(face, _)| face),
        Some(FaceId::StixTwoMathSymbols)
    );
    assert_ne!(math_upright.map_or(0, |(_, gid)| gid), 0);

    let math_italic = stack.resolve_glyph(APPROX_CHAR, FontStyle::math(16.0).with_italic(true));
    assert_eq!(
        math_italic.map(|(face, _)| face),
        Some(FaceId::StixTwoMathSymbols)
    );

    let mono_upright = stack.resolve_glyph(APPROX_CHAR, FontStyle::mono(16.0));
    assert_eq!(
        mono_upright.map(|(face, _)| face),
        Some(FaceId::RobotoMonoSymbols)
    );
    assert_ne!(mono_upright.map_or(0, |(_, gid)| gid), 0);

    let mono_italic = stack.resolve_glyph(APPROX_CHAR, FontStyle::mono(16.0).with_italic(true));
    assert_eq!(
        mono_italic.map(|(face, _)| face),
        Some(FaceId::RobotoMonoItalicSymbols)
    );
    assert_ne!(mono_italic.map_or(0, |(_, gid)| gid), 0);
}

#[test]
fn approx_char_rasterizes_across_all_three_symbol_fallbacks() {
    let mut engine = TextEngine::new();
    let mut atlas = GlyphAtlas::new(256, 256);
    let cases = [
        (FontStyle::math(24.0), FaceId::StixTwoMathSymbols),
        (FontStyle::mono(24.0), FaceId::RobotoMonoSymbols),
        (
            FontStyle::mono(24.0).with_italic(true),
            FaceId::RobotoMonoItalicSymbols,
        ),
    ];

    for (style, expected_face) in cases {
        let Some((face, gid)) = engine.resolve_glyph(APPROX_CHAR, style) else {
            panic!("failed to resolve U+2248 for {expected_face:?}");
        };
        assert_eq!(face, expected_face);
        assert_ne!(gid, 0);

        let key = GlyphKey::new(face, gid, style.size_px, style.weight);
        let Some(entry) = atlas.get_or_insert(&mut engine, key) else {
            panic!("failed to rasterize U+2248 from {expected_face:?}");
        };
        assert!(entry.rect.width > 0 && entry.rect.height > 0);
        assert!(
            sum_rect_alpha(&atlas, entry.rect) > 0,
            "expected non-empty ink for U+2248 in {expected_face:?}"
        );
    }
}

#[test]
fn shaping_splits_approx_run_across_faces() {
    let mut engine = TextEngine::new();
    let style = FontStyle::mono(16.0);
    let shaped = engine.shape_text("x≈1.50", style);
    assert!(!shaped.glyphs.is_empty());
    assert!(shaped.width > 0.0);

    let has_mono = shaped.glyphs.iter().any(|g| g.face == FaceId::RobotoMono);
    let has_symbol = shaped
        .glyphs
        .iter()
        .any(|g| g.face == FaceId::RobotoMonoSymbols);
    assert!(has_mono, "expected primary RobotoMono glyph run");
    assert!(has_symbol, "expected RobotoMonoSymbols run for U+2248");

    // Ensure pen x advances monotonically across face boundaries.
    let mut prev_x = -1.0_f32;
    for glyph in &shaped.glyphs {
        assert!(glyph.x >= prev_x, "glyph x moved backwards: {glyph:?}");
        prev_x = glyph.x;
    }
}

#[test]
fn wght_variation_affects_both_shaping_and_rasterization() {
    let mut engine = TextEngine::new();
    let light_style = FontStyle::sans(48.0).with_weight(300.0);
    let bold_style = FontStyle::sans(48.0).with_weight(800.0);

    let sample = "MathViz";
    let light_shaped = engine.shape_text(sample, light_style);
    let bold_shaped = engine.shape_text(sample, bold_style);

    assert!(
        bold_shaped.width > light_shaped.width,
        "expected bold width ({}) > light width ({})",
        bold_shaped.width,
        light_shaped.width
    );

    let (face, gid) = match engine.resolve_glyph('M', light_style) {
        Some(pair) => pair,
        None => panic!("WorkSans must contain 'M'"),
    };

    let mut atlas = GlyphAtlas::new(256, 256);
    let light_key = GlyphKey::new(face, gid, 48.0, 300.0);
    let bold_key = GlyphKey::new(face, gid, 48.0, 800.0);

    let light_entry = match atlas.get_or_insert(&mut engine, light_key) {
        Some(e) => e,
        None => panic!("light glyph failed to rasterize"),
    };
    let bold_entry = match atlas.get_or_insert(&mut engine, bold_key) {
        Some(e) => e,
        None => panic!("bold glyph failed to rasterize"),
    };

    let light_ink = sum_rect_alpha(&atlas, light_entry.rect);
    let bold_ink = sum_rect_alpha(&atlas, bold_entry.rect);
    assert!(
        bold_ink > light_ink,
        "expected bold ink coverage ({bold_ink}) > light ink coverage ({light_ink})"
    );
}

#[test]
fn tabular_nums_produce_equal_digit_advances() {
    let mut engine = TextEngine::new();
    let cases = [
        FontStyle::sans(18.0).with_tabular_nums(true),
        FontStyle::mono(18.0).with_tabular_nums(true),
        FontStyle::math(18.0).with_tabular_nums(true),
    ];

    for style in cases {
        let mut advances = Vec::new();
        for d in '0'..='9' {
            let mut buf = [0u8; 4];
            let s = d.encode_utf8(&mut buf);
            let width = engine.measure_text(s, style);
            advances.push((d, width));
        }

        let first = match advances.first() {
            Some((_, w)) => *w,
            None => 0.0,
        };
        assert!(first > 0.0, "expected positive digit advance for {style:?}");
        for (d, w) in advances {
            assert!(
                (w - first).abs() < 0.05,
                "expected equal tnum advance for {style:?}: digit {d} had {w}, expected {first}"
            );
        }
    }
}

#[test]
fn font_metrics_are_positive_and_scale_with_size() {
    let engine = TextEngine::new();
    let small = engine.font_metrics(FontStyle::sans(12.0));
    let large = engine.font_metrics(FontStyle::sans(36.0));
    assert!(small.ascent > 0.0);
    assert!(small.descent > 0.0);
    assert!(small.line_height >= small.ascent + small.descent);
    let ratio = large.line_height / small.line_height;
    assert!(
        (ratio - 3.0).abs() < 0.05,
        "expected ~3x metric scaling, got {ratio}"
    );
}

#[test]
fn atlas_shelf_packing_dirty_rects_and_no_overlap() {
    let mut atlas = GlyphAtlas::new(64, 64);
    assert!(atlas.is_empty());
    assert!(atlas.dirty_rect().is_none());

    let mut rects: Vec<AtlasRect> = Vec::new();
    let bitmap = [200u8; 16 * 12];
    let bm = GlyphBitmap {
        width: 16,
        height: 12,
        left: 0,
        top: 12,
        alpha: &bitmap,
    };
    for id in 1u16..=6 {
        let key = GlyphKey::new(FaceId::WorkSans, id, 16.0, 400.0);
        let entry = match atlas.insert_alpha_bitmap(key, bm) {
            Some(e) => e,
            None => panic!("expected insert {id} to succeed"),
        };
        for prev in &rects {
            assert!(
                !entry.rect.intersects(*prev),
                "rects overlap: {:?} vs {:?}",
                entry.rect,
                prev
            );
        }
        rects.push(entry.rect);
    }

    assert_eq!(atlas.len(), 6);
    assert_eq!(atlas.dirty_rects().len(), 6);
    let dirty = atlas.take_dirty_rect();
    assert!(dirty.is_some());
    assert!(atlas.dirty_rect().is_none());
    assert!(atlas.dirty_rects().is_empty());

    // Cache hit does not mark dirty again.
    let cached_key = GlyphKey::new(FaceId::WorkSans, 1, 16.0, 400.0);
    let cached = atlas.insert_alpha_bitmap(cached_key, bm);
    assert!(cached.is_some());
    assert!(atlas.dirty_rect().is_none());
}

#[test]
fn atlas_grows_and_evicts_gracefully_without_panicking() {
    let mut atlas = GlyphAtlas::with_max_dimension(32, 32, 64);
    let bitmap = [255u8; 20 * 20];
    let bm = GlyphBitmap {
        width: 20,
        height: 20,
        left: 0,
        top: 20,
        alpha: &bitmap,
    };

    // First 20x20 glyph fits in 32x32.
    let k1 = GlyphKey::new(FaceId::WorkSans, 1, 20.0, 400.0);
    assert!(atlas.insert_alpha_bitmap(k1, bm).is_some());
    assert_eq!(atlas.width(), 32);
    assert_eq!(atlas.height(), 32);

    // Additional glyphs trigger growth up to 64x64.
    let k2 = GlyphKey::new(FaceId::WorkSans, 2, 20.0, 400.0);
    let k3 = GlyphKey::new(FaceId::WorkSans, 3, 20.0, 400.0);
    let k4 = GlyphKey::new(FaceId::WorkSans, 4, 20.0, 400.0);
    assert!(atlas.insert_alpha_bitmap(k2, bm).is_some());
    assert!(atlas.insert_alpha_bitmap(k3, bm).is_some());
    assert!(atlas.insert_alpha_bitmap(k4, bm).is_some());
    assert!(atlas.growth_count() > 0);
    assert_eq!(atlas.width(), 64);
    assert_eq!(atlas.height(), 64);

    // Filling past 64x64 triggers graceful eviction rather than panicking.
    for id in 5u16..=12 {
        let key = GlyphKey::new(FaceId::WorkSans, id, 20.0, 400.0);
        assert!(atlas.insert_alpha_bitmap(key, bm).is_some());
    }
    assert!(atlas.eviction_count() > 0);

    // Oversized glyph larger than max_dimension returns None gracefully.
    let too_big = vec![255u8; 80 * 80];
    let k_big = GlyphKey::new(FaceId::WorkSans, 99, 80.0, 400.0);
    let big_bm = GlyphBitmap {
        width: 80,
        height: 80,
        left: 0,
        top: 80,
        alpha: &too_big,
    };
    assert!(atlas.insert_alpha_bitmap(k_big, big_bm).is_none());
}

#[test]
fn font_family_default_is_sans() {
    assert_eq!(FontFamily::default(), FontFamily::Sans);
}

fn sum_rect_alpha(atlas: &GlyphAtlas, rect: AtlasRect) -> u64 {
    let atlas_w = atlas.width() as usize;
    let pixels = atlas.pixels();
    let mut sum = 0u64;
    for row in 0..(rect.height as usize) {
        let y = (rect.y as usize).saturating_add(row);
        for col in 0..(rect.width as usize) {
            let x = (rect.x as usize).saturating_add(col);
            let idx = y.saturating_mul(atlas_w).saturating_add(x);
            if let Some(alpha) = pixels.get(idx) {
                sum = sum.saturating_add(u64::from(*alpha));
            }
        }
    }
    sum
}
