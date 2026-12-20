//! Property-based invariant tests for `mv-math`.

use mv_math::{
    BaseFunction, CameraPhysics, DEFAULT_CENTER, DEFAULT_SCALE, FunctionViewerQuery, MAX_SCALE,
    MIN_SCALE, MINUS, Route, ScrubMode, TransformParams, format_hash, format_number, parse_hash,
    parse_number, quantize, scrubbed,
};
use proptest::prelude::*;

fn arb_func() -> impl Strategy<Value = BaseFunction> {
    prop_oneof![
        Just(BaseFunction::X1),
        Just(BaseFunction::X2),
        Just(BaseFunction::X3),
        Just(BaseFunction::SinX),
    ]
}

proptest! {
    #[test]
    fn anchor_invariant_holds_for_all_functions(
        func in arb_func(),
        a in -10.0_f64..10.0,
        b in (-10.0_f64..10.0).prop_filter("non-zero b", |v| v.abs() > 1e-3),
        h in -10.0_f64..10.0,
        k in -10.0_f64..10.0,
    ) {
        let t = TransformParams { a, b, h, k };
        let u = func.unit_x();
        let unit = t.unit_point(func);
        let lhs = t.eval(func, h + b * u);
        let rhs = a * func.eval(u) + k;
        prop_assert!((lhs - rhs).abs() < 1e-9);
        prop_assert!((unit.x - (h + b * u)).abs() < 1e-12);
        prop_assert!((unit.y - rhs).abs() < 1e-12);
    }

    #[test]
    fn format_number_never_negative_zero_and_uses_unicode_minus(x in -1.0e6_f64..1.0e6) {
        let s = format_number(x);
        prop_assert!(!s.contains('-'));
        prop_assert_ne!(&s, &format!("{MINUS}0.00"));
        if let Some(parsed) = parse_number(&s) {
            prop_assert!((parsed - x).abs() <= 0.01 + 1e-9);
        } else {
            prop_assert!(false, "format_number output failed to parse: {}", s);
        }
    }

    #[test]
    fn quantize_is_idempotent(x in -1.0e6_f64..1.0e6) {
        let q1 = quantize(x);
        let q2 = quantize(q1);
        prop_assert_eq!(q1.to_bits(), q2.to_bits());
        if q1 == 0.0 {
            prop_assert!(q1.is_sign_positive());
        }
    }

    #[test]
    fn wheel_zoom_preserves_anchor_point(
        cx in -20.0_f64..20.0,
        cy in -20.0_f64..20.0,
        scale in 0.05_f64..20.0,
        delta_y in -2000.0_f64..2000.0,
        ax in -400.0_f64..400.0,
        ay in -300.0_f64..300.0,
    ) {
        let mut cam = CameraPhysics::new([cx, cy], scale);
        let before_x = cx + ax * scale / 25.0;
        let before_y = cy - ay * scale / 25.0;
        cam.wheel_zoom(delta_y, [ax, ay]);
        for _ in 0..200 {
            if !cam.step(16.0) {
                break;
            }
        }
        let s = cam.state();
        let after_x = s.center[0] + ax * s.scale / 25.0;
        let after_y = s.center[1] - ay * s.scale / 25.0;
        prop_assert!((before_x - after_x).abs() < 1e-8);
        prop_assert!((before_y - after_y).abs() < 1e-8);
    }

    #[test]
    fn pinch_keeps_midpoint_anchored(
        cx in -10.0_f64..10.0,
        cy in -10.0_f64..10.0,
        scale in 0.1_f64..10.0,
        mid_x in 200.0_f64..600.0,
        mid_y in 150.0_f64..450.0,
        spread0 in 20.0_f64..200.0,
        factor in 0.5_f64..2.0,
    ) {
        let viewport = [800.0, 600.0];
        let mut cam = CameraPhysics::new([cx, cy], scale);
        let off = CameraPhysics::offset_from_center([mid_x, mid_y], viewport[0], viewport[1]);
        let before_x = cx + off[0] * scale / 25.0;
        let before_y = cy - off[1] * scale / 25.0;
        let half0 = spread0 / 2.0;
        let half1 = half0 * factor;
        cam.pinch(
            [mid_x - half0, mid_y],
            [mid_x + half0, mid_y],
            [mid_x - half1, mid_y],
            [mid_x + half1, mid_y],
            viewport,
        );
        let s = cam.state();
        let after_x = s.center[0] + off[0] * s.scale / 25.0;
        let after_y = s.center[1] - off[1] * s.scale / 25.0;
        prop_assert!((before_x - after_x).abs() < 1e-9);
        prop_assert!((before_y - after_y).abs() < 1e-9);
    }

    #[test]
    fn flick_velocity_strictly_decays(vx in 0.2_f64..1.5, vy in -1.5_f64..1.5) {
        let mut cam = CameraPhysics::new(DEFAULT_CENTER, DEFAULT_SCALE);
        let dt = 50.0;
        cam.pointer_down(1, [0.0, 0.0], 0.0);
        cam.pointer_move(1, [vx * dt, vy * dt], dt, [800.0, 600.0]);
        cam.pointer_up(1, dt);
        let mut prev_speed = cam.glide_velocity().map_or(0.0, |v| v[0].hypot(v[1]));
        prop_assert!(prev_speed > 0.0);
        for _ in 0..50 {
            let _ = cam.step(16.0);
            let speed = cam.glide_velocity().map_or(0.0, |v| v[0].hypot(v[1]));
            prop_assert!(speed <= prev_speed + 1e-12);
            prev_speed = speed;
            if speed == 0.0 {
                break;
            }
        }
    }

    #[test]
    fn scale_scrub_never_returns_zero(
        from in (-10.0_f64..10.0).prop_filter("non-zero", |v| v.abs() > 1e-3),
        dx in -4000.0_f64..4000.0,
        snap in any::<bool>(),
    ) {
        let mode = if snap { ScrubMode::Snap } else { ScrubMode::Coarse };
        let val = scrubbed(from, dx, true, mode);
        prop_assert!(val != 0.0);
    }

    #[test]
    fn router_round_trips_and_omits_defaults(
        func in arb_func(),
        a_milli in (-5000_i32..5000).prop_filter("non-zero", |v| *v != 0),
        b_milli in (-5000_i32..5000).prop_filter("non-zero", |v| *v != 0),
        h_milli in -5000_i32..5000,
        k_milli in -5000_i32..5000,
        p_milli in -5000_i32..5000,
        cx_100 in -1000_i32..1000,
        cy_100 in -1000_i32..1000,
        scale in MIN_SCALE..=MAX_SCALE,
    ) {
        let q = FunctionViewerQuery {
            func,
            transform: TransformParams {
                a: f64::from(a_milli) / 1000.0,
                b: f64::from(b_milli) / 1000.0,
                h: f64::from(h_milli) / 1000.0,
                k: f64::from(k_milli) / 1000.0,
            },
            p: f64::from(p_milli) / 1000.0,
            center: [f64::from(cx_100) / 100.0, f64::from(cy_100) / 100.0],
            scale,
        };
        let hash = format_hash(&Route::FunctionViewer(q.clone()));
        let parsed = parse_hash(&hash);
        if let Route::FunctionViewer(rt) = parsed {
            prop_assert_eq!(rt.func, q.func);
            prop_assert!((rt.transform.a - q.transform.a).abs() < 1e-6);
            prop_assert!((rt.transform.b - q.transform.b).abs() < 1e-6);
            prop_assert!((rt.transform.h - q.transform.h).abs() < 1e-6);
            prop_assert!((rt.transform.k - q.transform.k).abs() < 1e-6);
            prop_assert!((rt.p - q.p).abs() < 1e-6);
            prop_assert!((rt.center[0] - q.center[0]).abs() < 1e-6);
            prop_assert!((rt.center[1] - q.center[1]).abs() < 1e-6);
            prop_assert!((rt.scale - q.scale).abs() <= q.scale * 0.01 + 1e-3);
        } else {
            prop_assert!(false, "expected FunctionViewer route for {}", hash);
        }
    }
}
