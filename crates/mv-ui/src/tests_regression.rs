//! Painter's-order, WelcomePage hero/stacked, handle-vs-pan, and scrub regression tests.

use mv_draw::{DrawLayer, SceneCmd, SceneList};
use mv_math::{PointerKind, Route, TransformParam};
use mv_text::TextEngine;
use mv_theme::SystemScheme;

use crate::types::ControlId;
use crate::widgets::f64_to_f32;
use crate::{AppConfig, AppState, InputEvent, Key, Modifiers, MouseButton, Viewport};

fn make_state(route: Route) -> AppState {
    AppState::new(AppConfig {
        initial_route: route,
        initial_theme: None,
        system_scheme: SystemScheme::Dark,
        reduced_motion: true,
        force_mobile: false,
    })
}

fn click_region(
    state: &mut AppState,
    id: ControlId,
    viewport: Viewport,
    te: &mut TextEngine,
    time_ms: f64,
) {
    let hit = state
        .layout
        .hits
        .iter()
        .find(|h| h.id == id)
        .copied()
        .unwrap_or_else(|| panic!("missing hit region {id:?}"));
    let [cx, cy] = hit.rect.center();
    state.handle_event(
        InputEvent::PointerDown {
            id: 1,
            x: cx,
            y: cy,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms,
        },
        viewport,
        te,
    );
    state.handle_event(
        InputEvent::PointerUp {
            id: 1,
            x: cx,
            y: cy,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: time_ms + 10.0,
        },
        viewport,
        te,
    );
}

fn point_in_tri(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let cross = |o: [f32; 2], u: [f32; 2], v: [f32; 2]| {
        (u[0] - o[0]) * (v[1] - o[1]) - (u[1] - o[1]) * (v[0] - o[0])
    };
    let d1 = cross(p, a, b);
    let d2 = cross(p, b, c);
    let d3 = cross(p, c, a);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

fn text_center(t: &mv_draw::TextCmd, te: &mut TextEngine) -> [f32; 2] {
    let w = te.measure_text(&t.text, t.style);
    let cx = match t.align {
        mv_draw::TextAlign::Left => t.x + 0.5 * w,
        mv_draw::TextAlign::Center => t.x,
        mv_draw::TextAlign::Right => t.x - 0.5 * w,
    };
    let cy = match t.baseline {
        mv_draw::TextBaseline::Top => t.y + 0.5 * t.style.size_px,
        mv_draw::TextBaseline::Middle => t.y,
        mv_draw::TextBaseline::Alphabetic => t.y - 0.35 * t.style.size_px,
    };
    [cx, cy]
}

fn assert_no_opaque_mesh_occludes_layer_items(
    scene: &SceneList,
    layer: DrawLayer,
    te: &mut TextEngine,
    context: &str,
) {
    let cmds = scene.commands_in_layer(layer);
    let mut items: Vec<(String, [f32; 2], usize)> = Vec::new();
    for (idx, cmd) in cmds.iter().enumerate() {
        match cmd {
            SceneCmd::Text(t) if !t.text.trim().is_empty() => {
                items.push((t.text.clone(), text_center(t, te), idx));
            }
            SceneCmd::Icon(ic) => {
                items.push((format!("{:?}", ic.icon), ic.rect.center(), idx));
            }
            _ => {}
        }
    }
    for (label, center, item_idx) in items {
        for (mesh_idx, cmd) in cmds.iter().enumerate() {
            if mesh_idx <= item_idx {
                continue;
            }
            let SceneCmd::Mesh(mesh) = cmd else {
                continue;
            };
            let (tris, _) = mesh.indices.as_chunks::<3>();
            for &[i0, i1, i2] in tris {
                let (Some(v0), Some(v1), Some(v2)) = (
                    mesh.vertices.get(i0 as usize),
                    mesh.vertices.get(i1 as usize),
                    mesh.vertices.get(i2 as usize),
                ) else {
                    continue;
                };
                if v0.color.a > 0.85
                    && v1.color.a > 0.85
                    && v2.color.a > 0.85
                    && point_in_tri(center, [v0.x, v0.y], [v1.x, v1.y], [v2.x, v2.y])
                {
                    panic!(
                        "opaque mesh occluded {label:?} at {center:?} in {layer:?} [{context}] (item cmd {item_idx} vs mesh cmd {mesh_idx})"
                    );
                }
            }
        }
    }
}

#[test]
fn painters_order_no_opaque_mesh_occludes_text_or_icon() {
    let mut te = TextEngine::new();
    let mut scene = SceneList::new();

    // WelcomePage wide + stacked
    let mut w = make_state(Route::Welcome);
    w.render(Viewport::new(1440.0, 900.0, 2.0), &mut te, &mut scene);
    assert_no_opaque_mesh_occludes_layer_items(&scene, DrawLayer::Ui, &mut te, "welcome wide");

    w.render(Viewport::new(920.0, 1400.0, 2.0), &mut te, &mut scene);
    assert_no_opaque_mesh_occludes_layer_items(&scene, DrawLayer::Ui, &mut te, "welcome stacked");

    // Desktop FunctionViewer default + settings + about modal
    let vp = Viewport::new(1280.0, 800.0, 2.0);
    let mut fv = make_state(Route::FunctionViewer(Default::default()));
    fv.render(vp, &mut te, &mut scene);
    assert_no_opaque_mesh_occludes_layer_items(&scene, DrawLayer::Ui, &mut te, "fv desktop");

    fv.settings_open = true;
    fv.render(vp, &mut te, &mut scene);
    assert_no_opaque_mesh_occludes_layer_items(&scene, DrawLayer::Overlay, &mut te, "settings");
    fv.settings_open = false;

    fv.about_open = true;
    fv.render(vp, &mut te, &mut scene);
    assert_no_opaque_mesh_occludes_layer_items(&scene, DrawLayer::Overlay, &mut te, "about modal");
    fv.about_open = false;

    // Mobile portrait & landscape
    let mut mob = AppState::new(AppConfig {
        initial_route: Route::FunctionViewer(Default::default()),
        initial_theme: None,
        system_scheme: SystemScheme::Dark,
        reduced_motion: true,
        force_mobile: true,
    });
    mob.render(Viewport::new(390.0, 844.0, 3.0), &mut te, &mut scene);
    assert_no_opaque_mesh_occludes_layer_items(
        &scene,
        DrawLayer::Ui,
        &mut te,
        "mobile portrait ui",
    );
    assert_no_opaque_mesh_occludes_layer_items(
        &scene,
        DrawLayer::Overlay,
        &mut te,
        "mobile portrait tags",
    );

    mob.render(Viewport::new(844.0, 390.0, 3.0), &mut te, &mut scene);
    assert_no_opaque_mesh_occludes_layer_items(&scene, DrawLayer::Ui, &mut te, "mobile land ui");
    assert_no_opaque_mesh_occludes_layer_items(
        &scene,
        DrawLayer::Overlay,
        &mut te,
        "mobile land tags",
    );
}

#[test]
fn welcome_hero_plane_translated_and_stacked_has_gap() {
    let mut te = TextEngine::new();
    let mut scene = SceneList::new();

    // Wide hero curve must span both halves of the hero frame (not stuck at window origin).
    let mut state = make_state(Route::Welcome);
    state.render(Viewport::new(1440.0, 900.0, 2.0), &mut te, &mut scene);
    let hero = state
        .layout
        .hits
        .iter()
        .find(|h| h.id == ControlId::WelcomeHeroPlane)
        .copied()
        .unwrap_or_else(|| panic!("missing WelcomeHeroPlane hit"));
    let [hcx, _] = hero.rect.center();
    let mut saw_left = false;
    let mut saw_right = false;
    for cmd in scene.commands_in_layer(DrawLayer::CurvesSolid) {
        if let SceneCmd::Mesh(mesh) = cmd {
            for v in &mesh.vertices {
                if v.x >= hero.rect.x && v.x < hcx {
                    saw_left = true;
                }
                if v.x > hcx && v.x <= hero.rect.right() {
                    saw_right = true;
                }
            }
        }
    }
    assert!(
        saw_left && saw_right,
        "HeroPlane curve must span left and right halves of hero rect"
    );

    // Stacked mode: every description line must sit strictly above hero_rect.y.
    state.render(Viewport::new(920.0, 1400.0, 2.0), &mut te, &mut scene);
    let stacked_hero = state
        .layout
        .hits
        .iter()
        .find(|h| h.id == ControlId::WelcomeHeroPlane)
        .copied()
        .unwrap_or_else(|| panic!("missing stacked WelcomeHeroPlane hit"));
    for cmd in scene.commands_in_layer(DrawLayer::Ui) {
        if let SceneCmd::Text(t) = cmd
            && (t.text.contains("demonstration")
                || t.text.contains("interactive")
                || t.text.contains("stretch"))
        {
            let bottom = t.y + t.style.size_px * 1.5;
            assert!(
                bottom <= stacked_hero.rect.y + 1.0,
                "description line {:?} bottom={bottom} overlaps hero top={}",
                t.text,
                stacked_hero.rect.y
            );
        }
    }
}

#[test]
fn handle_drag_blocks_camera_pan_and_secondary_pointer_safe() {
    let mut te = TextEngine::new();
    let mut scene = SceneList::new();
    let vp = Viewport::new(1280.0, 800.0, 2.0);
    let mut state = make_state(Route::FunctionViewer(Default::default()));
    state.render(vp, &mut te, &mut scene);
    let grid = state
        .layout
        .grid
        .clone()
        .unwrap_or_else(|| panic!("missing grid"));
    let pr = state.layout.plane_rect;

    // Drag shift diamond (0, 0) -> (1, 1); camera center must stay [0, 0].
    let [dx, dy] = mv_math::to_px(&grid, state.transform.shift_point());
    let sx = pr.x + f64_to_f32(dx);
    let sy = pr.y + f64_to_f32(dy);
    state.handle_event(
        InputEvent::PointerDown {
            id: 1,
            x: sx,
            y: sy,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 0.0,
        },
        vp,
        &mut te,
    );
    // Cancelling an unrelated pointer id 2 must NOT abort pointer 1's handle drag.
    state.handle_event(
        InputEvent::PointerCancel {
            id: 2,
            time_ms: 10.0,
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::PointerMove {
            id: 1,
            x: sx + 50.0,
            y: sy - 50.0,
            kind: PointerKind::Mouse,
            modifiers: Modifiers::default(),
            time_ms: 20.0,
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::PointerUp {
            id: 1,
            x: sx + 50.0,
            y: sy - 50.0,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 30.0,
        },
        vp,
        &mut te,
    );
    assert!((state.transform.h - 1.0).abs() < 1e-6);
    assert!((state.transform.k - 1.0).abs() < 1e-6);
    assert!(
        state.camera.state().center[0].abs() < 1e-9 && state.camera.state().center[1].abs() < 1e-9,
        "dragging shift handle must block camera pan"
    );
}

#[test]
fn point_slider_bounds_and_scrub_wheel_edit_guards() {
    let (lo, hi) = crate::input_keys::slider_bounds(-5.004, 5.004);
    assert!(
        lo >= -5.004 && hi <= 5.004,
        "bounds ({lo}, {hi}) must stay in view"
    );
    assert!((lo - -5.0).abs() < 1e-9);
    assert!((hi - 5.0).abs() < 1e-9);

    let mut te = TextEngine::new();
    let mut scene = SceneList::new();
    let vp = Viewport::new(1280.0, 800.0, 2.0);
    let mut state = make_state(Route::FunctionViewer(Default::default()));
    state.render(vp, &mut te, &mut scene);

    let scrub_rect = state
        .layout
        .text_field_rect(crate::types::TextFieldId::Scrub(TransformParam::K))
        .unwrap_or_else(|| panic!("missing scrub k rect"));
    let [cx, cy] = scrub_rect.center();

    // Ctrl+Wheel snaps shift `k` to integer step.
    state.handle_event(
        InputEvent::Wheel {
            x: cx,
            y: cy,
            dx: 0.0,
            dy: -100.0,
            line_mode: false,
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        },
        vp,
        &mut te,
    );
    assert!(
        (state.transform.k - state.transform.k.round()).abs() < 1e-9,
        "Ctrl+Wheel must snap shift k"
    );

    // Open inline edit on `k`: wheel must be ignored, Shift+ArrowUp nudges by 0.01.
    let k_before = state.transform.k;
    click_region(
        &mut state,
        ControlId::ScrubValue(TransformParam::K),
        vp,
        &mut te,
        100.0,
    );
    state.handle_event(
        InputEvent::Wheel {
            x: cx,
            y: cy,
            dx: 0.0,
            dy: -200.0,
            line_mode: false,
            modifiers: Modifiers::default(),
        },
        vp,
        &mut te,
    );
    assert!(
        (state.transform.k - k_before).abs() < 1e-9,
        "wheel must not scrub while inline editing"
    );
    state.handle_event(
        InputEvent::KeyDown {
            key: Key::ArrowUp,
            modifiers: Modifiers {
                shift: true,
                ..Modifiers::default()
            },
            repeat: false,
        },
        vp,
        &mut te,
    );
    assert!(
        (state.transform.k - (k_before + 0.01)).abs() < 1e-9,
        "Shift+ArrowUp while editing ScrubValue must nudge by 0.01"
    );
}
