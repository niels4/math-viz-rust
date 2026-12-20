//! Unit and behavioral tests for `mv-math`.

use core::f64::consts::FRAC_PI_2;

use mv_math::{
    BaseFunction, CameraPhysics, DEFAULT_CENTER, DEFAULT_SCALE, DoubleTapTracker,
    FunctionViewerQuery, GridAxis, HitItem, HitShape, LOOP_MS, LineLook, MAX_SCALE, MIN_SCALE,
    MINUS, NumberParts, PLANE_FONT_SIZE, Point, PointerKind, Route, ScrubMode, TransformParam,
    TransformParams, WELCOME_STILL, compute_visible_range, curve_transition, ease_draw,
    format_change, format_hash, format_number, from_px, hit_test, layout_grid, layout_labels,
    loop_at, nudged, number_parts, parse_hash, parse_nonzero_number, parse_number, quantize,
    scrub_mode, scrubbed, spring_at, step125, to_px, transform_lines, visible_segment_length,
    wheel_dx,
};

#[test]
fn base_functions_metadata_and_eval() {
    assert_eq!(BaseFunction::default(), BaseFunction::SinX);
    assert_eq!(
        BaseFunction::ALL.map(BaseFunction::slug),
        ["x1", "x2", "x3", "sinx"]
    );
    assert_eq!(
        BaseFunction::ALL.map(BaseFunction::button_label),
        ["x", "x²", "x³", "sin x"]
    );
    for func in BaseFunction::ALL {
        assert_eq!(BaseFunction::from_slug(func.slug()), Some(func));
        assert!((func.eval(func.unit_x()) - func.unit_y()).abs() < 1e-12);
        assert!(func.general_form().contains(MINUS));
    }
    assert_eq!(BaseFunction::from_slug("cos"), None);
    assert!((BaseFunction::SinX.unit_x() - FRAC_PI_2).abs() < 1e-12);
}

#[test]
fn transform_eval_anchors_and_zero_b() {
    let t = TransformParams {
        a: 2.5,
        b: -1.5,
        h: 3.0,
        k: -2.0,
    };
    assert!(!t.is_identity());
    assert!(TransformParams::IDENTITY.is_identity());

    for func in BaseFunction::ALL {
        let u = func.unit_x();
        let unit = t.unit_point(func);
        let y_at_unit = t.eval(func, unit.x);
        assert!((y_at_unit - unit.y).abs() < 1e-9);
        assert!((unit.x - (t.h + t.b * u)).abs() < 1e-12);
        assert_eq!(t.corner_point(func), Point::new(unit.x, t.k));
        assert_eq!(t.y_corner_point(func), Point::new(t.h, unit.y));
        assert_eq!(t.shift_point(), Point::new(t.h, t.k));
    }

    let bad = TransformParams {
        b: 0.0,
        ..TransformParams::IDENTITY
    };
    assert!(bad.eval(BaseFunction::SinX, 1.0).is_nan());
}

#[test]
fn transform_lines_match_lit_params() {
    let t = TransformParams {
        a: 2.0,
        b: 3.0,
        h: 1.0,
        k: -1.0,
    };
    assert!(transform_lines(&[], BaseFunction::X2, t).is_empty());

    let a_lines = transform_lines(&[TransformParam::A], BaseFunction::X2, t);
    assert_eq!(a_lines.len(), 5);
    assert_eq!(
        a_lines
            .iter()
            .filter(|l| l.look == LineLook::Dashed)
            .count(),
        4
    );
    assert_eq!(
        a_lines
            .iter()
            .filter(|l| l.look == LineLook::Measured)
            .count(),
        1
    );

    let b_lines = transform_lines(&[TransformParam::B], BaseFunction::X2, t);
    assert_eq!(b_lines.len(), 5);
    assert_eq!(
        b_lines
            .iter()
            .filter(|l| l.look == LineLook::Dashed)
            .count(),
        4
    );

    let hk_lines = transform_lines(&[TransformParam::H, TransformParam::K], BaseFunction::X2, t);
    assert_eq!(hk_lines.len(), 2);
    assert!(hk_lines.iter().all(|l| l.look == LineLook::Arrow));
}

#[test]
fn format_and_parse_edge_cases() {
    assert_eq!(format_number(-0.0), "0.00");
    assert_eq!(format_number(-0.001), "0.00");
    assert_eq!(format_number(-0.005), format!("{MINUS}0.01"));
    assert_eq!(format_number(1.234), "1.23");
    assert_eq!(format_change(2.5), "+2.50");
    assert_eq!(format_change(0.0), "0.00");
    assert_eq!(format_change(-1.0), format!("{MINUS}1.00"));

    assert_eq!(parse_number("-3.5"), Some(-3.5));
    assert_eq!(parse_number(&format!("{MINUS}3.5")), Some(-3.5));
    assert_eq!(parse_number("1.25e-2"), Some(0.0125));
    assert_eq!(parse_number("abc"), None);
    assert_eq!(parse_number("NaN"), None);
    assert_eq!(parse_number("Infinity"), None);
    assert_eq!(parse_nonzero_number("0"), None);
    assert_eq!(parse_nonzero_number("-0.0"), None);
    assert_eq!(parse_nonzero_number("2.5"), Some(2.5));

    assert_eq!(quantize(-0.001).to_bits(), 0.0_f64.to_bits());
    assert_eq!(
        number_parts(1.0),
        NumberParts::Fixed {
            text: "1.00".to_owned(),
            exact: true
        }
    );
    assert_eq!(
        number_parts(1.234),
        NumberParts::Fixed {
            text: "1.23".to_owned(),
            exact: false
        }
    );
    assert_eq!(
        number_parts(1.23e6),
        NumberParts::Sci {
            mantissa: "1.23".to_owned(),
            exponent: "6".to_owned(),
            exact: true
        }
    );
}

#[test]
fn grid_layout_labels_and_hit_testing() {
    assert!((step125(0.4) - 0.5).abs() < 1e-12);
    assert!((step125(1.0) - 1.0).abs() < 1e-12);
    assert!((step125(1.5) - 2.0).abs() < 1e-12);
    assert!((step125(3.0) - 5.0).abs() < 1e-12);

    let grid = layout_grid(800.0, 600.0, DEFAULT_CENTER, DEFAULT_SCALE, 64.0);
    assert!((grid.px_per_unit - 50.0).abs() < 1e-12);
    assert_eq!(grid.origin, [400.0, 300.0]);
    assert_eq!(grid.x_origin, Some(400.0));
    assert_eq!(grid.y_origin, Some(300.0));

    let range = compute_visible_range(800.0, 600.0, DEFAULT_CENTER, DEFAULT_SCALE);
    assert!(range.is_some());

    let p = Point::new(2.5, -1.5);
    let back = from_px(&grid, to_px(&grid, p));
    assert!((back.x - p.x).abs() < 1e-12);
    assert!((back.y - p.y).abs() < 1e-12);

    let labels = layout_labels(&grid, PLANE_FONT_SIZE, |t| t.len() as f64 * 8.0);
    assert!(
        labels
            .iter()
            .any(|l| l.axis == GridAxis::X && l.text == "0")
    );
    assert!(labels.iter().any(|l| l.axis == GridAxis::Y));

    // Wide labels trigger 2*major thinning on X axis.
    let wide_labels = layout_labels(&grid, PLANE_FONT_SIZE, |_| 100.0);
    let x_count_normal = labels.iter().filter(|l| l.axis == GridAxis::X).count();
    let x_count_wide = wide_labels.iter().filter(|l| l.axis == GridAxis::X).count();
    assert!(x_count_wide < x_count_normal);

    // Hit testing: markers win over handles in reverse order, touch uses 24px box.
    let items = [
        HitItem {
            point: Point::new(0.0, 0.0),
            shape: HitShape::Diamond,
            interactive: true,
        },
        HitItem {
            point: Point::new(0.0, 0.0),
            shape: HitShape::Marker,
            interactive: true,
        },
    ];
    assert_eq!(
        hit_test(&grid, &items, [400.0, 300.0], PointerKind::Mouse),
        Some(1)
    );
    assert_eq!(
        hit_test(&grid, &items[..1], [408.0, 308.0], PointerKind::Mouse),
        None
    );
    assert_eq!(
        hit_test(&grid, &items[..1], [408.0, 308.0], PointerKind::Touch),
        Some(0)
    );
    assert_eq!(
        hit_test(&grid, &items[..1], [405.0, 305.0], PointerKind::Mouse),
        Some(0)
    );
}

#[test]
fn camera_wheel_flick_pinch_and_reset() {
    let mut cam = CameraPhysics::new([0.0, 0.0], 0.5);
    assert!(cam.is_idle());

    // Wheel anchor zoom converges and keeps anchor world coordinate fixed.
    let anchor = [120.0, -80.0];
    let world_before = [
        cam.state().center[0] + anchor[0] * cam.state().scale / 25.0,
        cam.state().center[1] - anchor[1] * cam.state().scale / 25.0,
    ];
    cam.wheel_zoom(-200.0, anchor);
    for _ in 0..100 {
        if !cam.step(16.0) {
            break;
        }
    }
    let world_after = [
        cam.state().center[0] + anchor[0] * cam.state().scale / 25.0,
        cam.state().center[1] - anchor[1] * cam.state().scale / 25.0,
    ];
    assert!((world_before[0] - world_after[0]).abs() < 1e-9);
    assert!((world_before[1] - world_after[1]).abs() < 1e-9);

    // Pan + flick decays to stop.
    cam.pointer_down(1, [100.0, 100.0], 0.0);
    cam.pointer_move(1, [200.0, 100.0], 50.0, [800.0, 600.0]);
    cam.pointer_up(1, 50.0);
    assert!(cam.glide_velocity().is_some());
    for _ in 0..200 {
        if !cam.step(16.0) {
            break;
        }
    }
    assert!(cam.glide_velocity().is_none());

    // Scale clamps at bounds.
    cam.wheel_zoom(-100_000.0, [0.0, 0.0]);
    assert!((cam.target_scale() - MIN_SCALE).abs() < 1e-12);
    cam.wheel_zoom(100_000.0, [0.0, 0.0]);
    assert!((cam.target_scale() - MAX_SCALE).abs() < 1e-12);

    // Spring reset returns to default.
    let mut cam2 = CameraPhysics::new([4.0, -3.0], 2.0);
    cam2.animate_to(DEFAULT_CENTER, DEFAULT_SCALE, false);
    for _ in 0..70 {
        cam2.step(16.0);
    }
    assert_eq!(cam2.state().center, DEFAULT_CENTER);
    assert!((cam2.state().scale - DEFAULT_SCALE).abs() < 1e-12);

    // Reduced motion resets immediately.
    let mut cam3 = CameraPhysics::new([4.0, -3.0], 2.0);
    cam3.animate_to(DEFAULT_CENTER, DEFAULT_SCALE, true);
    assert_eq!(cam3.state().center, DEFAULT_CENTER);
    assert!((cam3.state().scale - DEFAULT_SCALE).abs() < 1e-12);
}

#[test]
fn animations_scrub_welcome_and_router() {
    assert!((spring_at(0.0)).abs() < 1e-12);
    assert!((spring_at(1000.0) - 1.0).abs() < 0.01);
    assert!((ease_draw(0.0)).abs() < 1e-12);
    assert!((ease_draw(0.5) - 0.5).abs() < 1e-12);
    assert!((ease_draw(1.0) - 1.0).abs() < 1e-12);

    let mid = curve_transition(80.0, false);
    assert!((mid.old_alpha - 0.5).abs() < 1e-9);
    assert!(!mid.done);
    assert!(curve_transition(10.0, true).done);
    assert_eq!(visible_segment_length(0.0, -10.0, 5.0, -1.0, 100.0), 0.0);
    assert_eq!(visible_segment_length(0.0, 101.0, 5.0, 120.0, 100.0), 0.0);
    assert!((visible_segment_length(0.0, 0.0, 3.0, 4.0, 100.0) - 5.0).abs() < 1e-12);

    assert_eq!(scrub_mode(false, false), ScrubMode::Coarse);
    assert_eq!(scrub_mode(true, false), ScrubMode::Snap);
    assert_eq!(scrub_mode(false, true), ScrubMode::Snap);
    assert_eq!(scrubbed(0.01, -5000.0, true, ScrubMode::Coarse), 0.01);
    assert_eq!(scrubbed(-0.25, -5000.0, true, ScrubMode::Snap), -0.25);
    assert_eq!(nudged(0.01, true, -1.0), 0.01);
    assert!((wheel_dx(-100.0, false) - 15.0).abs() < 1e-12);

    let mut taps = DoubleTapTracker::new();
    assert!(!taps.tap([10.0, 10.0], 100.0));
    assert!(taps.tap([15.0, 14.0], 300.0));
    assert!(!taps.tap([15.0, 14.0], 350.0));

    assert_eq!(WELCOME_STILL.func, BaseFunction::SinX);
    assert_eq!(loop_at(0.0).func, BaseFunction::X2);
    assert_eq!(loop_at(LOOP_MS), loop_at(0.0));

    assert_eq!(parse_hash(""), Route::Welcome);
    assert_eq!(parse_hash("#"), Route::Welcome);
    assert_eq!(
        format_hash(&Route::FunctionViewer(FunctionViewerQuery::default())),
        "#function-viewer"
    );
    let parsed = parse_hash("#function-viewer?func=x3&a=0&b=2&center=1.5%2C-2.5&scale=1.25");
    let Route::FunctionViewer(q) = parsed else {
        panic_free_fail("expected FunctionViewer route");
        return;
    };
    assert_eq!(q.func, BaseFunction::X3);
    // a=0 is rejected so default 1.0 stays.
    assert!((q.transform.a - 1.0).abs() < 1e-12);
    assert!((q.transform.b - 2.0).abs() < 1e-12);
    assert_eq!(q.center, [1.5, -2.5]);
    assert!((q.scale - 1.25).abs() < 1e-12);
}

fn panic_free_fail(msg: &str) {
    assert_eq!(msg, "");
}
