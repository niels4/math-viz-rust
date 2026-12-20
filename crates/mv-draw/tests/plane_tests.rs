//! Structural SceneList tests for the 11-step Cartesian plane and scale legend renderer.

use mv_draw::{
    BackdropGlowCmd, Color, DrawLayer, EdgeDir, GlowStop, HandleShape, IconCmd, MarkerInk,
    MarkerShape, PlotCurve, PlotHandle, PlotLabel, PlotMarker, Rect, SceneCmd, SceneList,
    TextMeasure, draw_cartesian_plane, draw_scale_legend, off_edge_dir,
};
use mv_math::{
    BaseFunction, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN, Point, TransformParam,
    TransformParams, layout_grid, transform_lines,
};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{IconId, ThemeId};

struct FixedMeasure;

impl TextMeasure for FixedMeasure {
    fn measure_text(&mut self, text: &str, style: FontStyle) -> f32 {
        let char_count = text.chars().count();
        #[expect(
            clippy::cast_precision_loss,
            reason = "Short test label lengths fit exactly in f32"
        )]
        {
            char_count as f32 * style.size_px * 0.6
        }
    }
}

fn sample_markers(p_active: bool) -> Vec<PlotMarker> {
    vec![
        PlotMarker {
            point: Point::new(1.0, 0.5),
            ink: MarkerInk::P,
            shape: MarkerShape::Bullseye,
            label: Some(PlotLabel::new("P", "(1.00, 0.50)")),
            drop_lines: p_active,
            guide: p_active,
        },
        PlotMarker {
            point: Point::new(2.0, 1.0),
            ink: MarkerInk::Q,
            shape: MarkerShape::Ring,
            label: Some(PlotLabel::new("Q", "(2.00, 1.00)")),
            drop_lines: true,
            guide: true,
        },
    ]
}

fn mesh_count(cmds: &[&SceneCmd]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, SceneCmd::Mesh(m) if !m.is_empty()))
        .count()
}

fn text_cmds<'a>(cmds: &'a [&'a SceneCmd]) -> Vec<&'a mv_draw::TextCmd> {
    cmds.iter()
        .filter_map(|c| match c {
            SceneCmd::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

#[test]
fn cartesian_plane_emits_exact_11_step_layer_order() {
    let grid = layout_grid(800.0, 600.0, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN);
    let palette = ThemeId::ArcticIce.palette();
    let params = TransformParams {
        a: 2.0,
        b: 1.5,
        h: 1.0,
        k: 0.5,
    };
    let base_fn = |x: f64| BaseFunction::SinX.eval(x);
    let xform_fn = |x: f64| params.eval(BaseFunction::SinX, x);
    let curves = [PlotCurve::dashed(&base_fn), PlotCurve::solid(&xform_fn)];
    let handles = [
        PlotHandle::new(params.shift_point(), HandleShape::Diamond),
        PlotHandle::new(params.unit_point(BaseFunction::SinX), HandleShape::Square),
    ];
    let lines = transform_lines(
        &[TransformParam::A, TransformParam::K],
        BaseFunction::SinX,
        params,
    );
    let markers = sample_markers(false);

    let mut scene = SceneList::new();
    let mut measurer = FixedMeasure;
    draw_cartesian_plane(
        &mut scene,
        &grid,
        &palette,
        Some(&mut measurer),
        &curves,
        &handles,
        &lines,
        &markers,
    );

    assert_eq!(
        scene.layer_sequence(),
        vec![
            DrawLayer::GridMinor,
            DrawLayer::GridMajor,
            DrawLayer::Axes,
            DrawLayer::AxisLabels,
            DrawLayer::CurvesDashed,
            DrawLayer::TransformLines,
            DrawLayer::CurvesSolid,
            DrawLayer::InactiveMarkers,
            DrawLayer::Handles,
            DrawLayer::ActiveMarkers,
            DrawLayer::ScaleLegend,
        ]
    );

    // Every layer mesh is valid and non-empty in this full scene.
    for cmd in &scene.commands {
        if let SceneCmd::Mesh(mesh) = cmd {
            assert!(mesh.is_valid());
        }
    }
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::GridMinor)) > 0);
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::GridMajor)) > 0);
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::Axes)) > 0);
    assert!(!text_cmds(&scene.commands_in_layer(DrawLayer::AxisLabels)).is_empty());
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::CurvesDashed)) > 0);
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::TransformLines)) > 0);
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::CurvesSolid)) > 0);
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::Handles)) > 0);
    assert!(mesh_count(&scene.commands_in_layer(DrawLayer::ScaleLegend)) > 0);
}

#[test]
fn marker_p_moves_from_step_8_to_step_10_when_dragging() {
    let grid = layout_grid(800.0, 600.0, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN);
    let palette = ThemeId::ArcticIce.palette();
    let f = |x: f64| x;
    let curves = [PlotCurve::solid(&f)];

    // Idle: P is in step 8 (InactiveMarkers), Q is in step 10 (ActiveMarkers).
    let mut idle_scene = SceneList::new();
    let mut measurer = FixedMeasure;
    draw_cartesian_plane(
        &mut idle_scene,
        &grid,
        &palette,
        Some(&mut measurer),
        &curves,
        &[],
        &[],
        &sample_markers(false),
    );
    let idle_step8_cmds = idle_scene.commands_in_layer(DrawLayer::InactiveMarkers);
    let idle_step10_cmds = idle_scene.commands_in_layer(DrawLayer::ActiveMarkers);
    let idle_step8_texts = text_cmds(&idle_step8_cmds);
    let idle_step10_texts = text_cmds(&idle_step10_cmds);
    assert!(idle_step8_texts.iter().any(|t| t.text == "P"));
    assert!(!idle_step8_texts.iter().any(|t| t.text == "Q"));
    assert!(idle_step10_texts.iter().any(|t| t.text == "Q"));
    assert!(!idle_step10_texts.iter().any(|t| t.text == "P"));

    // Dragging: P moves into step 10 alongside Q; step 8 is empty.
    let mut drag_scene = SceneList::new();
    draw_cartesian_plane(
        &mut drag_scene,
        &grid,
        &palette,
        Some(&mut measurer),
        &curves,
        &[],
        &[],
        &sample_markers(true),
    );
    let drag_step8 = drag_scene.commands_in_layer(DrawLayer::InactiveMarkers);
    let drag_step10_cmds = drag_scene.commands_in_layer(DrawLayer::ActiveMarkers);
    let drag_step10_texts = text_cmds(&drag_step10_cmds);
    assert!(drag_step8.is_empty());
    assert!(drag_step10_texts.iter().any(|t| t.text == "P"));
    assert!(drag_step10_texts.iter().any(|t| t.text == "Q"));
}

#[test]
fn dashed_curve_absent_when_not_provided_and_present_when_non_identity() {
    let grid = layout_grid(640.0, 480.0, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN);
    let palette = ThemeId::ArcticIce.palette();
    let f = |x: f64| x.sin();

    let mut id_scene = SceneList::new();
    draw_cartesian_plane(
        &mut id_scene,
        &grid,
        &palette,
        None,
        &[PlotCurve::solid(&f)],
        &[],
        &[],
        &[],
    );
    assert_eq!(
        mesh_count(&id_scene.commands_in_layer(DrawLayer::CurvesDashed)),
        0
    );
    assert!(mesh_count(&id_scene.commands_in_layer(DrawLayer::CurvesSolid)) > 0);

    let g = |x: f64| 2.0 * x.sin();
    let mut xform_scene = SceneList::new();
    draw_cartesian_plane(
        &mut xform_scene,
        &grid,
        &palette,
        None,
        &[PlotCurve::dashed(&f), PlotCurve::solid(&g)],
        &[],
        &[],
        &[],
    );
    assert!(mesh_count(&xform_scene.commands_in_layer(DrawLayer::CurvesDashed)) > 0);
}

#[test]
fn draw_to_truncates_curve_and_non_finite_lifts_pen() {
    let grid = layout_grid(600.0, 400.0, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN);
    let palette = ThemeId::ArcticIce.palette();
    let f = |x: f64| x.sin();

    let render_solid = |draw_to: f64| -> usize {
        let mut scene = SceneList::new();
        draw_cartesian_plane(
            &mut scene,
            &grid,
            &palette,
            None,
            &[PlotCurve::solid(&f).with_draw_to(draw_to)],
            &[],
            &[],
            &[],
        );
        scene
            .commands_in_layer(DrawLayer::CurvesSolid)
            .iter()
            .filter_map(|c| match c {
                SceneCmd::Mesh(m) => Some(m.triangle_count()),
                _ => None,
            })
            .sum()
    };

    assert_eq!(render_solid(0.0), 0);
    let half = render_solid(0.5);
    let full = render_solid(1.0);
    assert!(half > 0 && half < full, "expected 0 < {half} < {full}");

    // Gap with NaN lifts pen and never produces NaN vertices; huge y clamps to [-10_000, height + 10_000].
    let gap_fn = |x: f64| {
        if x.abs() < 0.5 {
            f64::NAN
        } else if x > 2.0 {
            1.0e9
        } else {
            0.0
        }
    };
    let mut scene = SceneList::new();
    draw_cartesian_plane(
        &mut scene,
        &grid,
        &palette,
        None,
        &[PlotCurve::solid(&gap_fn)],
        &[],
        &[],
        &[],
    );
    for cmd in scene.commands_in_layer(DrawLayer::CurvesSolid) {
        if let SceneCmd::Mesh(mesh) = cmd {
            assert!(mesh.is_valid());
            for v in &mesh.vertices {
                assert!(
                    v.y >= -10_005.0 && v.y <= 10_405.0,
                    "unclamped curve y={}",
                    v.y
                );
            }
        }
    }
}

#[test]
fn off_edge_clamped_pill_adds_directional_arrow_and_stays_in_margin() {
    assert_eq!(off_edge_dir(100.0, 100.0, 800.0, 600.0), None);
    assert_eq!(off_edge_dir(100.0, -50.0, 800.0, 600.0), Some(EdgeDir::Up));
    assert_eq!(
        off_edge_dir(100.0, 650.0, 800.0, 600.0),
        Some(EdgeDir::Down)
    );
    assert_eq!(
        off_edge_dir(-80.0, 200.0, 800.0, 600.0),
        Some(EdgeDir::Left)
    );
    assert_eq!(
        off_edge_dir(900.0, 200.0, 800.0, 600.0),
        Some(EdgeDir::Right)
    );

    let grid = layout_grid(800.0, 600.0, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN);
    let palette = ThemeId::ArcticIce.palette();
    let mut measurer = FixedMeasure;

    let mut render_marker = |pt: Point| -> (usize, f32, f32) {
        let mut scene = SceneList::new();
        let marker = PlotMarker {
            point: pt,
            ink: MarkerInk::P,
            shape: MarkerShape::Bullseye,
            label: Some(PlotLabel::new("P", "(99.00, 99.00)")),
            drop_lines: false,
            guide: false,
        };
        draw_cartesian_plane(
            &mut scene,
            &grid,
            &palette,
            Some(&mut measurer),
            &[],
            &[],
            &[],
            &[marker],
        );
        let cmds = scene.commands_in_layer(DrawLayer::InactiveMarkers);
        let tris: usize = cmds
            .iter()
            .filter_map(|c| match c {
                SceneCmd::Mesh(m) => Some(m.triangle_count()),
                _ => None,
            })
            .sum();
        let first_text = text_cmds(&cmds)
            .into_iter()
            .find(|t| t.text == "P")
            .map_or((0.0, 0.0), |t| (t.x, t.y));
        (tris, first_text.0, first_text.1)
    };

    let (tris_inside, _, _) = render_marker(Point::new(0.0, 0.0));
    let (tris_off_right, tx, ty) = render_marker(Point::new(50.0, 0.0));
    assert!(
        tris_off_right > tris_inside,
        "expected directional arrow triangles off-edge ({tris_off_right} vs {tris_inside})"
    );
    assert!(
        (12.0..=800.0 - 12.0).contains(&tx),
        "pill x escaped margin: {tx}"
    );
    assert!(
        (12.0..=600.0 - 12.0).contains(&ty),
        "pill y escaped margin: {ty}"
    );
}

#[test]
fn scale_legend_renders_shadow_on_light_themes_only() {
    let grid = layout_grid(800.0, 600.0, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN);
    let mut measurer = FixedMeasure;

    let mut legend_info = |theme: ThemeId| -> (usize, String, f32, f32) {
        let palette = theme.palette();
        let mut scene = SceneList::new();
        draw_scale_legend(&mut scene, &grid, &palette, &mut measurer);
        let cmds = scene.commands_in_layer(DrawLayer::ScaleLegend);
        let tris = cmds
            .iter()
            .filter_map(|c| match c {
                SceneCmd::Mesh(m) => {
                    assert!(m.is_valid());
                    Some(m.triangle_count())
                }
                _ => None,
            })
            .sum();
        let txt = text_cmds(&cmds).into_iter().next();
        match txt {
            Some(t) => (tris, t.text.clone(), t.x, t.y),
            None => (tris, String::new(), 0.0, 0.0),
        }
    };

    let (dark_tris, dark_label, _, dark_y) = legend_info(ThemeId::ArcticIce);
    let (light_tris, light_label, _, light_y) = legend_info(ThemeId::EducationalWarm);

    assert_eq!(dark_label, "0.50 u");
    assert_eq!(light_label, "0.50 u");
    // Bottom-right box: bottom=11, height=34 => center y = 600 - 11 - 17 = 572.
    assert!((dark_y - 572.0).abs() < 1e-3);
    assert!((light_y - 572.0).abs() < 1e-3);
    assert!(
        light_tris > dark_tris,
        "expected light theme scale legend to include drop shadow triangles ({light_tris} vs {dark_tris})"
    );
}

#[test]
fn real_text_engine_integrates_across_all_themes() {
    let mut engine = TextEngine::new();
    let grid = layout_grid(1024.0, 720.0, DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN);
    let f = |x: f64| x.sin();
    let markers = sample_markers(false);

    for theme in mv_theme::ALL_THEMES {
        let palette = theme.palette();
        let mut scene = SceneList::new();
        draw_cartesian_plane(
            &mut scene,
            &grid,
            &palette,
            Some(&mut engine),
            &[PlotCurve::solid(&f)],
            &[],
            &[],
            &markers,
        );
        assert_eq!(scene.layer_sequence().len(), 11);
        for cmd in &scene.commands {
            if let SceneCmd::Mesh(m) = cmd {
                assert!(m.is_valid(), "invalid mesh for theme {theme:?}");
            }
        }
    }
}

#[test]
fn scene_list_supports_clips_icons_and_backdrop_glows() {
    let mut scene = SceneList::new();
    scene.push_layer(DrawLayer::BackdropGlow);
    scene.push_backdrop_glow(BackdropGlowCmd::gradient(
        Rect::new(0.0, 0.0, 1320.0, 640.0),
        480.0,
        140.0,
        60.0,
        0.3,
        vec![
            GlowStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)),
            GlowStop::new(0.5, Color::rgb(0.0, 1.0, 0.0)),
            GlowStop::new(1.0, Color::rgb(0.0, 0.0, 1.0)),
        ],
    ));
    scene.push_layer(DrawLayer::Ui);
    scene.push_clip(Rect::new(10.0, 10.0, 100.0, 100.0));
    scene.push_icon(IconCmd::new(
        IconId::ArrowRight,
        Rect::new(20.0, 20.0, 14.0, 14.0),
        Color::WHITE,
    ));
    scene.pop_clip();

    assert_eq!(
        scene.layer_sequence(),
        vec![DrawLayer::BackdropGlow, DrawLayer::Ui]
    );
    assert_eq!(scene.commands_in_layer(DrawLayer::BackdropGlow).len(), 1);
    assert_eq!(scene.commands_in_layer(DrawLayer::Ui).len(), 3);
}
