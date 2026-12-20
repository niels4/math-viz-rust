//! Unit and property tests for `FringeTessellator` and vector icon tessellation.

use mv_draw::{
    Color, DashPattern, Draw2d, FringeTessellator, LineCap, LineJoin, Rect, StrokeStyle,
};
use mv_theme::ALL_ICONS;
use proptest::prelude::*;

fn point_strictly_in_tri(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2], eps: f32) -> bool {
    let cross = |u: [f32; 2], v: [f32; 2], w: [f32; 2]| {
        (v[0] - u[0]) * (w[1] - u[1]) - (v[1] - u[1]) * (w[0] - u[0])
    };
    let c1 = cross(a, b, p);
    let c2 = cross(b, c, p);
    let c3 = cross(c, a, p);
    (c1 > eps && c2 > eps && c3 > eps) || (c1 < -eps && c2 < -eps && c3 < -eps)
}

#[test]
fn effective_stroke_attenuates_sub_1px_lines() {
    let opaque = Color::rgb(1.0, 0.5, 0.25);
    assert_eq!(
        FringeTessellator::effective_stroke(0.25, opaque),
        (0.5, 0.25)
    );
    assert_eq!(FringeTessellator::effective_stroke(0.5, opaque), (0.5, 0.5));
    assert_eq!(FringeTessellator::effective_stroke(1.0, opaque), (0.5, 1.0));
    assert_eq!(FringeTessellator::effective_stroke(3.0, opaque), (1.5, 1.0));

    let semi = Color::new(0.2, 0.4, 0.8, 0.6);
    let (hw, alpha) = FringeTessellator::effective_stroke(0.5, semi);
    assert!((hw - 0.5).abs() < 1e-6);
    assert!((alpha - 0.3).abs() < 1e-6);

    assert_eq!(FringeTessellator::effective_stroke(0.0, opaque), (0.0, 0.0));
    assert_eq!(
        FringeTessellator::effective_stroke(-2.0, opaque),
        (0.0, 0.0)
    );
    assert_eq!(
        FringeTessellator::effective_stroke(f32::NAN, opaque),
        (0.0, 0.0)
    );
}

#[test]
fn sub_1px_stroke_emits_1px_geometry_with_attenuated_alpha() {
    let mut tess = FringeTessellator::new();
    let style = StrokeStyle::solid(Color::new(1.0, 0.0, 0.0, 0.8), 0.25);
    tess.stroke_line([10.0, 20.0], [50.0, 20.0], &style);
    let mesh = tess.take_mesh();

    assert!(mesh.is_valid());
    assert!(!mesh.is_empty());

    let max_alpha = mesh
        .vertices
        .iter()
        .map(|v| v.color.a)
        .fold(0.0_f32, f32::max);
    assert!(
        (max_alpha - 0.2).abs() < 1e-5,
        "expected max alpha 0.2 (0.8 * 0.25), got {max_alpha}"
    );

    let min_y = mesh.vertices.iter().map(|v| v.y).fold(f32::MAX, f32::min);
    let max_y = mesh.vertices.iter().map(|v| v.y).fold(f32::MIN, f32::max);
    assert!(
        (max_y - min_y - 2.0).abs() < 1e-3,
        "expected 1px core + 0.5px fringe each side = 2.0px span, got {}",
        max_y - min_y
    );
}

#[test]
fn translucent_stroke_joins_do_not_overlap_or_double_alpha() {
    let color = Color::new(0.2, 0.8, 0.6, 0.45);
    for join in [LineJoin::Round, LineJoin::Miter, LineJoin::Bevel] {
        let mut tess = FringeTessellator::new();
        let style = StrokeStyle::solid(color, 10.0)
            .with_cap(LineCap::Butt)
            .with_join(join);
        tess.stroke_polyline(&[[0.0, 0.0], [60.0, 0.0], [60.0, 60.0]], false, &style);
        let mesh = tess.take_mesh();
        assert!(mesh.is_valid(), "invalid mesh for join {join:?}");

        let max_alpha = mesh
            .vertices
            .iter()
            .map(|v| v.color.a)
            .fold(0.0_f32, f32::max);
        assert!(
            max_alpha <= color.a + 1e-6,
            "alpha exceeded {0}: {max_alpha} for {join:?}",
            color.a
        );

        // Collect strictly opaque-core triangles (all three vertices at full stroke alpha).
        let core_tris: Vec<[[f32; 2]; 3]> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|&[ia, ib, ic]| {
                let va = mesh.vertices.get(usize::try_from(ia).ok()?)?;
                let vb = mesh.vertices.get(usize::try_from(ib).ok()?)?;
                let vc = mesh.vertices.get(usize::try_from(ic).ok()?)?;
                if va.color.a > 0.0 && vb.color.a > 0.0 && vc.color.a > 0.0 {
                    Some([[va.x, va.y], [vb.x, vb.y], [vc.x, vc.y]])
                } else {
                    None
                }
            })
            .collect();

        assert!(
            !core_tris.is_empty(),
            "expected core triangles for {join:?}"
        );
        for (i, ta) in core_tris.iter().enumerate() {
            let centroid = [
                (ta[0][0] + ta[1][0] + ta[2][0]) / 3.0,
                (ta[0][1] + ta[1][1] + ta[2][1]) / 3.0,
            ];
            for (j, tb) in core_tris.iter().enumerate() {
                if i == j {
                    continue;
                }
                assert!(
                    !point_strictly_in_tri(centroid, tb[0], tb[1], tb[2], 1e-2),
                    "overlapping core triangles detected for {join:?}: {i} inside {j} at {centroid:?}"
                );
            }
        }
    }
}

#[test]
fn caps_extend_expected_horizontal_bounds() {
    let measure_x = |cap: LineCap| -> (f32, f32) {
        let mut tess = FringeTessellator::new();
        let style = StrokeStyle::solid(Color::WHITE, 10.0).with_cap(cap);
        tess.stroke_line([20.0, 20.0], [60.0, 20.0], &style);
        let mesh = tess.take_mesh();
        assert!(mesh.is_valid());
        let min_x = mesh.vertices.iter().map(|v| v.x).fold(f32::MAX, f32::min);
        let max_x = mesh.vertices.iter().map(|v| v.x).fold(f32::MIN, f32::max);
        (min_x, max_x)
    };

    let (butt_min, butt_max) = measure_x(LineCap::Butt);
    let (round_min, round_max) = measure_x(LineCap::Round);
    let (sq_min, sq_max) = measure_x(LineCap::Square);

    // Butt ends flush at x=20 and x=60 (fringe normal is perpendicular to the segment).
    assert!(
        (butt_min - 20.0).abs() < 1e-3 && (butt_max - 60.0).abs() < 1e-3,
        "expected butt bounds [20, 60], got [{butt_min}, {butt_max}]"
    );
    // Round extends by half_w=5 plus 0.5px radial fringe to [14.5, 65.5].
    assert!(
        round_min < 15.0 && round_max > 65.0,
        "expected round bounds past [15, 65], got [{round_min}, {round_max}]"
    );
    // Square extends endpoints by half_w=5 to exact [15, 65].
    assert!(
        (sq_min - 15.0).abs() < 1e-3 && (sq_max - 65.0).abs() < 1e-3,
        "expected square bounds [15, 65], got [{sq_min}, {sq_max}]"
    );
}

#[test]
fn miter_limit_caps_acute_spike_with_bevel() {
    let acute = [[0.0, 0.0], [80.0, 0.0], [2.0, 4.0]];
    let mut tess_miter = FringeTessellator::new();
    let style_capped = StrokeStyle::solid(Color::WHITE, 10.0)
        .with_join(LineJoin::Miter)
        .with_miter_limit(2.0);
    tess_miter.stroke_polyline(&acute, false, &style_capped);
    let mesh = tess_miter.take_mesh();
    assert!(mesh.is_valid());
    let max_x = mesh.vertices.iter().map(|v| v.x).fold(f32::MIN, f32::max);
    // An uncapped miter on this near-180-degree reversal would shoot past x = 250.
    assert!(
        max_x < 100.0,
        "expected miter limit to bevel spike, got max_x={max_x}"
    );
}

#[test]
fn dashed_polyline_supports_even_odd_and_offset() {
    let mut tess = FringeTessellator::new();
    let even = StrokeStyle::solid(Color::WHITE, 2.0).with_dash(DashPattern::new(&[6.0, 6.0], 3.0));
    tess.stroke_polyline(&[[0.0, 0.0], [100.0, 0.0]], false, &even);
    let m_even = tess.take_mesh();
    assert!(m_even.is_valid());
    assert!(!m_even.is_empty());

    let mut tess2 = FringeTessellator::new();
    let odd = StrokeStyle::solid(Color::WHITE, 2.0)
        .with_cap(LineCap::Round)
        .with_dash(DashPattern::new(&[8.0, 4.0, 2.0], -1.5));
    tess2.stroke_polyline(&[[0.0, 0.0], [120.0, 30.0]], false, &odd);
    let m_odd = tess2.take_mesh();
    assert!(m_odd.is_valid());
    assert!(!m_odd.is_empty());
}

#[test]
fn translucent_round_capped_dashed_curve_does_not_overlap_or_double_alpha() {
    // Mirrors PlotCurve::dashed: 1px-sampled polyline, width=2.0, Round cap, [6,6] offset 3, alpha=0.75.
    let pts: Vec<[f32; 2]> = (0_u16..=60)
        .map(|i| {
            let x = f32::from(i);
            let y = 30.0 + 10.0 * (x / 18.0).sin();
            [x, y]
        })
        .collect();
    let color = Color::new(0.2, 0.8, 0.9, 0.75);
    let style = StrokeStyle::solid(color, 2.0)
        .with_cap(LineCap::Round)
        .with_join(LineJoin::Round)
        .with_dash(DashPattern::new(&[6.0, 6.0], 3.0));

    let mut tess = FringeTessellator::new();
    tess.stroke_polyline(&pts, false, &style);
    let mesh = tess.take_mesh();

    assert!(mesh.is_valid());
    assert!(!mesh.is_empty());

    let max_alpha = mesh
        .vertices
        .iter()
        .map(|v| v.color.a)
        .fold(0.0_f32, f32::max);
    assert!(
        max_alpha <= color.a + 1e-6,
        "alpha exceeded {}: {max_alpha}",
        color.a
    );

    // Compare against a Butt-capped run of the same curve: accumulating chains should only add
    // two round-cap fans per dash, nowhere near the ~6x pill explosion of per-segment emission.
    let mut tess_butt = FringeTessellator::new();
    let butt_style = style.with_cap(LineCap::Butt);
    tess_butt.stroke_polyline(&pts, false, &butt_style);
    let butt_mesh = tess_butt.take_mesh();
    assert!(
        mesh.vertices.len() < butt_mesh.vertices.len() * 3,
        "round dashed vertex count {} blew up relative to butt {}",
        mesh.vertices.len(),
        butt_mesh.vertices.len()
    );

    // Verify no core triangle centroid lies strictly inside another core triangle.
    let core_tris: Vec<[[f32; 2]; 3]> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|&[ia, ib, ic]| {
            let va = mesh.vertices.get(usize::try_from(ia).ok()?)?;
            let vb = mesh.vertices.get(usize::try_from(ib).ok()?)?;
            let vc = mesh.vertices.get(usize::try_from(ic).ok()?)?;
            if va.color.a > 0.0 && vb.color.a > 0.0 && vc.color.a > 0.0 {
                Some([[va.x, va.y], [vb.x, vb.y], [vc.x, vc.y]])
            } else {
                None
            }
        })
        .collect();
    assert!(!core_tris.is_empty(), "expected core triangles");
    for (i, ta) in core_tris.iter().enumerate() {
        let centroid = [
            (ta[0][0] + ta[1][0] + ta[2][0]) / 3.0,
            (ta[0][1] + ta[1][1] + ta[2][1]) / 3.0,
        ];
        for (j, tb) in core_tris.iter().enumerate() {
            if i == j {
                continue;
            }
            assert!(
                !point_strictly_in_tri(centroid, tb[0], tb[1], tb[2], 1e-3),
                "overlapping core triangles in round dashed curve: {i} inside {j} at {centroid:?}"
            );
        }
    }
}

#[test]
fn round_rect_shadow_feathers_to_zero_and_respects_offset() {
    let mut tess = FringeTessellator::new();
    let rect = Rect::new(100.0, 100.0, 80.0, 34.0);
    let color = Color::new(0.1, 0.1, 0.2, 0.12);
    tess.fill_round_rect_shadow(rect, 4.0, [0.0, 6.0], 18.0, color);
    let mesh = tess.take_mesh();

    assert!(mesh.is_valid());
    assert!(!mesh.is_empty());
    let max_alpha = mesh
        .vertices
        .iter()
        .map(|v| v.color.a)
        .fold(0.0_f32, f32::max);
    let min_alpha = mesh
        .vertices
        .iter()
        .map(|v| v.color.a)
        .fold(1.0_f32, f32::min);
    assert!(max_alpha <= color.a + 1e-6);
    assert!(
        min_alpha.abs() < 1e-6,
        "outer shadow ring must fade to alpha 0"
    );

    let min_y = mesh.vertices.iter().map(|v| v.y).fold(f32::MAX, f32::min);
    let max_y = mesh.vertices.iter().map(|v| v.y).fold(f32::MIN, f32::max);
    let shadow_mid_y = 0.5 * (min_y + max_y);
    // Shifted downward by +6px relative to rect center y = 117.
    assert!(
        (shadow_mid_y - 123.0).abs() < 1.0,
        "expected shadow center y ~123, got {shadow_mid_y}"
    );
}

#[test]
fn all_14_icons_tessellate_to_valid_non_empty_meshes() {
    assert_eq!(ALL_ICONS.len(), 14);
    for icon in ALL_ICONS {
        let mut tess = FringeTessellator::new();
        let rect = Rect::new(10.0, 20.0, 24.0, 24.0);
        tess.draw_icon(icon, rect, Color::rgb(0.9, 0.95, 1.0));
        let mesh = tess.take_mesh();
        assert!(mesh.is_valid(), "icon {icon:?} produced invalid mesh");
        assert!(!mesh.is_empty(), "icon {icon:?} produced empty mesh");

        // Verify all icon vertices stay reasonably close to the destination rect (+ stroke/fringe margin).
        for v in &mesh.vertices {
            assert!(
                v.x >= rect.x - 6.0 && v.x <= rect.right() + 6.0,
                "icon {icon:?} vertex x={} escaped rect {rect:?}",
                v.x
            );
            assert!(
                v.y >= rect.y - 6.0 && v.y <= rect.bottom() + 6.0,
                "icon {icon:?} vertex y={} escaped rect {rect:?}",
                v.y
            );
        }
    }
}

fn arb_coord() -> impl Strategy<Value = f32> {
    -2000.0_f32..=2000.0_f32
}

fn arb_color() -> impl Strategy<Value = Color> {
    (
        -0.5_f32..=1.5_f32,
        -0.5_f32..=1.5_f32,
        -0.5_f32..=1.5_f32,
        -0.5_f32..=1.5_f32,
    )
        .prop_map(|(r, g, b, a)| Color::new(r, g, b, a))
}

fn arb_cap() -> impl Strategy<Value = LineCap> {
    prop_oneof![
        Just(LineCap::Butt),
        Just(LineCap::Round),
        Just(LineCap::Square),
    ]
}

fn arb_join() -> impl Strategy<Value = LineJoin> {
    prop_oneof![
        Just(LineJoin::Miter),
        Just(LineJoin::Round),
        Just(LineJoin::Bevel),
    ]
}

proptest! {
    #[test]
    fn prop_strokes_always_emit_valid_meshes(
        pts in prop::collection::vec((arb_coord(), arb_coord()), 0..16),
        width in -2.0_f32..=40.0_f32,
        closed in any::<bool>(),
        cap in arb_cap(),
        join in arb_join(),
        miter_limit in -1.0_f32..=10.0_f32,
        color in arb_color(),
    ) {
        let poly: Vec<[f32; 2]> = pts.into_iter().map(|(x, y)| [x, y]).collect();
        let mut tess = FringeTessellator::new();
        let style = StrokeStyle::solid(color, width)
            .with_cap(cap)
            .with_join(join)
            .with_miter_limit(miter_limit);
        tess.stroke_polyline(&poly, closed, &style);
        let mesh = tess.take_mesh();
        prop_assert!(mesh.is_valid());
    }

    #[test]
    fn prop_dashed_strokes_always_emit_valid_meshes(
        pts in prop::collection::vec((arb_coord(), arb_coord()), 2..8),
        dashes in prop::collection::vec(-2.0_f32..=20.0_f32, 0..6),
        offset in -50.0_f32..=50.0_f32,
        width in 0.05_f32..=12.0_f32,
        cap in arb_cap(),
        color in arb_color(),
    ) {
        let poly: Vec<[f32; 2]> = pts.into_iter().map(|(x, y)| [x, y]).collect();
        let mut tess = FringeTessellator::new();
        let style = StrokeStyle::solid(color, width)
            .with_cap(cap)
            .with_dash(DashPattern::new(&dashes, offset));
        tess.stroke_polyline(&poly, false, &style);
        let mesh = tess.take_mesh();
        prop_assert!(mesh.is_valid());
    }

    #[test]
    fn prop_fills_rects_circles_and_shadows_always_valid(
        x in arb_coord(),
        y in arb_coord(),
        w in -10.0_f32..=400.0_f32,
        h in -10.0_f32..=400.0_f32,
        radius in -5.0_f32..=100.0_f32,
        blur in -2.0_f32..=36.0_f32,
        ox in -20.0_f32..=20.0_f32,
        oy in -20.0_f32..=20.0_f32,
        color in arb_color(),
    ) {
        let rect = Rect::new(x, y, w, h);
        let mut tess = FringeTessellator::new();
        tess.fill_round_rect(rect, radius, color);
        tess.stroke_round_rect(rect, radius, &StrokeStyle::solid(color, 2.0));
        tess.fill_circle(x, y, radius, color);
        tess.stroke_circle(x, y, radius, &StrokeStyle::solid(color, 1.5));
        tess.fill_diamond(x, y, w.abs(), h.abs(), color);
        tess.fill_round_rect_shadow(rect, radius, [ox, oy], blur, color);
        let mesh = tess.take_mesh();
        prop_assert!(mesh.is_valid());
    }
}
