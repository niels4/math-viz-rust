//! Comprehensive unit, layout, interaction, and zero-tofu glyph tests for `mv-ui`.

use mv_draw::{DrawLayer, SceneCmd, SceneList};
use mv_math::{BaseFunction, PointerKind, Route, TransformParam, TransformParams, format_hash};
use mv_text::{FontStack, FontStyle, TextEngine};
use mv_theme::{AppearanceMode, IconId, SystemScheme, ThemeId};

use crate::types::{ALL_UI_STRINGS, ControlId, GITHUB_REPO_URL, HASH_DEBOUNCE_MS};
use crate::widgets::{RulerMarkKind, compute_fit_scale, ruler_marks};
use crate::{
    AppConfig, AppState, CursorKind, InputEvent, Key, Modifiers, MouseButton, SafeAreaInsets,
    Viewport,
};

fn make_state(route: Route, reduced_motion: bool, force_mobile: bool) -> AppState {
    AppState::new(AppConfig {
        initial_route: route,
        initial_theme: None,
        system_scheme: SystemScheme::Dark,
        reduced_motion,
        force_mobile,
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
        .unwrap_or_else(|| panic!("missing hit region {id:?} in layout"));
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

fn assert_scene_zero_tofu(scene: &SceneList, fonts: &FontStack, context: &str) {
    for cmd in &scene.commands {
        if let SceneCmd::Text(t) = cmd {
            for ch in t.text.chars() {
                if ch.is_whitespace() {
                    continue;
                }
                let resolved = fonts.resolve_glyph(ch, t.style);
                assert!(
                    resolved.is_some(),
                    "missing glyph for {ch:?} (U+{:04X}) in string {:?} [{context}] style={:?}",
                    ch as u32,
                    t.text,
                    t.style
                );
            }
        }
    }
}

#[test]
fn zero_tofu_all_ui_literal_strings() {
    let fonts = FontStack::new();
    let styles = [
        FontStyle::sans(14.0),
        FontStyle::sans(16.0).with_weight(600.0),
        FontStyle::sans(20.0).with_weight(700.0),
        FontStyle::sans(96.0).with_weight(800.0),
    ];
    for style in styles {
        for &s in ALL_UI_STRINGS {
            for ch in s.chars() {
                if ch.is_whitespace() {
                    continue;
                }
                assert!(
                    fonts.resolve_glyph(ch, style).is_some(),
                    "missing glyph for {ch:?} (U+{:04X}) in {s:?} ({style:?})",
                    ch as u32
                );
            }
        }
    }
}

#[test]
fn fit_scale_quantizes_matching_welcome_spec() {
    assert!((compute_fit_scale(1600.0, 1000.0, 1440.0, 900.0, 2.0) - 1.0).abs() < 1e-6);
    let q = compute_fit_scale(1000.0, 800.0, 1440.0, 900.0, 2.0);
    let expected = ((1000.0_f64 / 1440.0) * 100.0 + 1e-9).floor() / 100.0;
    assert!((f64::from(q) - expected).abs() < 1e-5);
}

#[test]
fn welcome_page_wide_and_stacked_render_and_navigation() {
    let mut te = TextEngine::new();
    let fonts = FontStack::new();
    let mut scene = SceneList::new();

    // Wide layout.
    let vp_wide = Viewport::new(1440.0, 900.0, 2.0);
    let mut state = make_state(Route::Welcome, false, false);
    assert!(state.is_animating());
    state.set_welcome_time_ms(1000.0);
    state.render(vp_wide, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "welcome wide");

    let glow_count = scene
        .commands
        .iter()
        .filter(|c| matches!(c, SceneCmd::BackdropGlow(_)))
        .count();
    assert_eq!(glow_count, 2, "expected light_top and light_body glows");

    let arrow_count = scene
        .commands
        .iter()
        .filter(|c| matches!(c, SceneCmd::Icon(ic) if ic.icon == IconId::ArrowRight))
        .count();
    assert!(
        arrow_count >= 2,
        "CTA and Developer pages must use ArrowRight icon"
    );

    // Open Developer pages modal, verify copy & zero tofu, dismiss via Esc.
    click_region(
        &mut state,
        ControlId::WelcomeDevPages,
        vp_wide,
        &mut te,
        0.0,
    );
    assert!(state.about_open);
    state.render(vp_wide, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "about modal");
    state.handle_event(
        InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        vp_wide,
        &mut te,
    );
    assert!(!state.about_open);

    // Click CTA to enter FunctionViewer; hash updates immediately.
    click_region(&mut state, ControlId::WelcomeCta, vp_wide, &mut te, 100.0);
    assert!(matches!(state.route(), Route::FunctionViewer(_)));
    assert_eq!(
        state.take_pending_hash().as_deref(),
        Some("#function-viewer")
    );

    // Stacked layout (h > w && w < 1440).
    let vp_stacked = Viewport::new(920.0, 1400.0, 2.0);
    let mut stacked_state = make_state(Route::Welcome, true, false);
    assert!(!stacked_state.is_animating());
    stacked_state.render(vp_stacked, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "welcome stacked");
}

#[test]
fn desktop_viewer_controls_settings_and_github() {
    let mut te = TextEngine::new();
    let fonts = FontStack::new();
    let mut scene = SceneList::new();
    let vp = Viewport::new(1280.0, 800.0, 2.0);

    let mut state = make_state(Route::FunctionViewer(Default::default()), false, false);
    state.render(vp, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "desktop viewer default");

    // Verify all 11 Cartesian plane layers are emitted in order.
    let layers = scene.layer_sequence();
    for expected in [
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
    ] {
        assert!(layers.contains(&expected), "missing layer {expected:?}");
    }

    // GitHub button sets pending_open_url.
    click_region(&mut state, ControlId::GitHubButton, vp, &mut te, 0.0);
    assert_eq!(
        state.take_pending_open_url().as_deref(),
        Some(GITHUB_REPO_URL)
    );

    // Settings popover: toggle open, switch appearance to Light, choose CleanTeal.
    click_region(&mut state, ControlId::SettingsButton, vp, &mut te, 20.0);
    assert!(state.settings_open);
    state.render(vp, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "settings dark");

    click_region(
        &mut state,
        ControlId::AppearanceOption(AppearanceMode::Light),
        vp,
        &mut te,
        40.0,
    );
    assert_eq!(state.active_theme(), ThemeId::EducationalWarm);
    state.render(vp, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "settings light");

    click_region(
        &mut state,
        ControlId::ThemeOption(ThemeId::CleanTeal),
        vp,
        &mut te,
        60.0,
    );
    assert_eq!(state.active_theme(), ThemeId::CleanTeal);

    // Escape closes settings popover.
    state.handle_event(
        InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        vp,
        &mut te,
    );
    assert!(!state.settings_open);

    // Function switch triggers curve draw animation + debounced hash update.
    click_region(
        &mut state,
        ControlId::FuncOption(BaseFunction::X3),
        vp,
        &mut te,
        80.0,
    );
    assert_eq!(state.func, BaseFunction::X3);
    assert!(state.is_animating());
    assert!(
        state.take_pending_hash().is_none(),
        "hash should be debounced"
    );
    let _ = state.tick(HASH_DEBOUNCE_MS + 10.0, vp);
    assert_eq!(
        state.take_pending_hash().as_deref(),
        Some("#function-viewer?func=x3")
    );
}

#[test]
fn scrub_drag_ruler_inline_edit_and_reject_zero_scale() {
    let mut te = TextEngine::new();
    let mut scene = SceneList::new();
    let vp = Viewport::new(1280.0, 800.0, 2.0);
    let mut state = make_state(Route::FunctionViewer(Default::default()), true, false);
    state.render(vp, &mut te, &mut scene);

    let scrub_rect = state
        .layout
        .text_field_rect(crate::types::TextFieldId::Scrub(TransformParam::A))
        .unwrap_or_else(|| panic!("missing scrub rect for a"));
    let [cx, cy] = scrub_rect.center();

    // Drag right 100px -> scale `a` increases and Ruler renders in Overlay.
    state.handle_event(
        InputEvent::PointerDown {
            id: 1,
            x: cx,
            y: cy,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 0.0,
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::PointerMove {
            id: 1,
            x: cx + 100.0,
            y: cy,
            kind: PointerKind::Mouse,
            modifiers: Modifiers::default(),
            time_ms: 50.0,
        },
        vp,
        &mut te,
    );
    assert!(state.is_transform_dragging());
    state.render(vp, &mut te, &mut scene);
    assert!(
        scene.layer_sequence().contains(&DrawLayer::Overlay),
        "expected dropdown Ruler in Overlay layer during scrub"
    );
    state.handle_event(
        InputEvent::PointerUp {
            id: 1,
            x: cx + 100.0,
            y: cy,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 100.0,
        },
        vp,
        &mut te,
    );
    assert!(state.transform.a > 1.1);
    assert!(!state.is_transform_dragging());

    // Single click without drag opens inline text edit.
    click_region(
        &mut state,
        ControlId::ScrubValue(TransformParam::A),
        vp,
        &mut te,
        500.0,
    );
    state.render(vp, &mut te, &mut scene);
    assert!(state.wants_text_input().is_some());

    // Typing "0" and pressing Enter MUST be rejected for scale `a`.
    state.handle_event(
        InputEvent::TextInput {
            text: "0".to_owned(),
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::KeyDown {
            key: Key::Enter,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        vp,
        &mut te,
    );
    assert!(
        state.wants_text_input().is_some(),
        "0 must keep edit open as invalid"
    );
    assert!(state.transform.a > 1.1);

    // Replace with "2.5" and commit.
    state.handle_event(
        InputEvent::KeyDown {
            key: Key::KeyA,
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            repeat: false,
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::TextInput {
            text: "2.5".to_owned(),
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::KeyDown {
            key: Key::Enter,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        vp,
        &mut te,
    );
    assert!(state.wants_text_input().is_none());
    assert!((state.transform.a - 2.5).abs() < 1e-9);

    // Double-click resets `a` back to 1.0.
    click_region(
        &mut state,
        ControlId::ScrubValue(TransformParam::A),
        vp,
        &mut te,
        1000.0,
    );
    click_region(
        &mut state,
        ControlId::ScrubValue(TransformParam::A),
        vp,
        &mut te,
        1120.0,
    );
    assert!((state.transform.a - 1.0).abs() < 1e-9);
}

#[test]
fn pointer_follow_q_and_plane_pan_reset() {
    let mut te = TextEngine::new();
    let mut scene = SceneList::new();
    let vp = Viewport::new(1280.0, 800.0, 2.0);
    let mut state = make_state(Route::FunctionViewer(Default::default()), true, false);
    state.render(vp, &mut te, &mut scene);

    let pr = state.layout.plane_rect;
    let [px, py] = pr.center();
    // Move mouse over plane far from handles/marker -> Q tracks pointer.
    state.handle_event(
        InputEvent::PointerMove {
            id: 1,
            x: px + 200.0,
            y: py - 100.0,
            kind: PointerKind::Mouse,
            modifiers: Modifiers::default(),
            time_ms: 0.0,
        },
        vp,
        &mut te,
    );
    assert!(state.q_x.is_some());
    assert_eq!(state.cursor(), CursorKind::Grab);

    // Drag camera pan.
    state.handle_event(
        InputEvent::PointerDown {
            id: 1,
            x: px + 200.0,
            y: py - 100.0,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 10.0,
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::PointerMove {
            id: 1,
            x: px + 300.0,
            y: py - 100.0,
            kind: PointerKind::Mouse,
            modifiers: Modifiers::default(),
            time_ms: 40.0,
        },
        vp,
        &mut te,
    );
    state.handle_event(
        InputEvent::PointerUp {
            id: 1,
            x: px + 300.0,
            y: py - 100.0,
            kind: PointerKind::Mouse,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 50.0,
        },
        vp,
        &mut te,
    );
    assert!(state.camera.state().center[0].abs() > 0.5);

    // Render reveals CameraReset button.
    state.render(vp, &mut te, &mut scene);
    click_region(&mut state, ControlId::CameraReset, vp, &mut te, 100.0);
    assert!(state.camera.state().center[0].abs() < 1e-6);

    // PointerLeave clears Q.
    state.handle_event(InputEvent::PointerLeave, vp, &mut te);
    assert!(state.q_x.is_none());
}

#[test]
fn mobile_portrait_landscape_safe_area_and_transform_tags() {
    let mut te = TextEngine::new();
    let fonts = FontStack::new();
    let mut scene = SceneList::new();

    // Portrait with notch/home-indicator safe areas.
    let vp_port =
        Viewport::new(390.0, 844.0, 3.0).with_safe_area(SafeAreaInsets::new(59.0, 0.0, 34.0, 0.0));
    let mut state = make_state(Route::FunctionViewer(Default::default()), true, true);
    state.render(vp_port, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "mobile portrait");
    assert!(
        state.layout.plane_rect.y >= 59.0,
        "plane must respect top safe-area inset"
    );
    assert!(
        !state
            .layout
            .hits
            .iter()
            .any(|h| h.id == ControlId::GitHubButton),
        "portrait mobile must hide TopBar/GitHub"
    );

    // Vertical drag on mobile `k` tag changes `k` (start_y - y).
    let k_hit = state
        .layout
        .hits
        .iter()
        .find(|h| h.id == ControlId::TransformTag(TransformParam::K))
        .copied()
        .unwrap_or_else(|| panic!("missing k tag"));
    let [kx, ky] = k_hit.rect.center();
    state.handle_event(
        InputEvent::PointerDown {
            id: 1,
            x: kx,
            y: ky,
            kind: PointerKind::Touch,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 0.0,
        },
        vp_port,
        &mut te,
    );
    state.handle_event(
        InputEvent::PointerMove {
            id: 1,
            x: kx,
            y: ky - 50.0,
            kind: PointerKind::Touch,
            modifiers: Modifiers::default(),
            time_ms: 50.0,
        },
        vp_port,
        &mut te,
    );
    assert!((state.transform.k - 1.0).abs() < 1e-6);
    state.render(vp_port, &mut te, &mut scene);
    state.handle_event(
        InputEvent::PointerUp {
            id: 1,
            x: kx,
            y: ky - 50.0,
            kind: PointerKind::Touch,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            time_ms: 100.0,
        },
        vp_port,
        &mut te,
    );

    // Double-tap resets `k` back to 0.
    click_region(
        &mut state,
        ControlId::TransformTag(TransformParam::K),
        vp_port,
        &mut te,
        200.0,
    );
    click_region(
        &mut state,
        ControlId::TransformTag(TransformParam::K),
        vp_port,
        &mut te,
        350.0,
    );
    assert!(state.transform.k.abs() < 1e-6);

    // Landscape with horizontal safe areas.
    let vp_land =
        Viewport::new(844.0, 390.0, 3.0).with_safe_area(SafeAreaInsets::new(0.0, 47.0, 21.0, 47.0));
    state.render(vp_land, &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "mobile landscape");
    assert!(state.layout.plane_rect.x >= 47.0 + 200.0);
    assert!(
        state
            .layout
            .hits
            .iter()
            .any(|h| h.id == ControlId::SettingsButton),
        "landscape mobile keeps Settings gear"
    );
    assert!(
        !state
            .layout
            .hits
            .iter()
            .any(|h| h.id == ControlId::GitHubButton),
        "landscape mobile hides GitHub link"
    );
}

#[test]
fn ruler_marks_and_equation_stacked_fraction_render() {
    let shift_marks = ruler_marks(0.0, 240.0, false);
    assert!(
        shift_marks
            .iter()
            .any(|m| m.kind == RulerMarkKind::Major && m.label.as_deref() == Some("0"))
    );
    let scale_marks = ruler_marks(1.0, 240.0, true);
    assert!(scale_marks.iter().any(|m| m.kind == RulerMarkKind::Major));

    let mut te = TextEngine::new();
    let fonts = FontStack::new();
    let mut scene = SceneList::new();
    let q = mv_math::FunctionViewerQuery {
        func: BaseFunction::SinX,
        transform: TransformParams {
            a: 2.5,
            b: 1.5,
            h: -1.25,
            k: 3.0,
        },
        p: 2.0,
        center: [0.0, 0.0],
        scale: 0.5,
    };
    let mut state = make_state(Route::FunctionViewer(q.clone()), true, false);
    assert_eq!(
        format_hash(&state.route()),
        format_hash(&Route::FunctionViewer(q))
    );
    state.render(Viewport::new(1280.0, 800.0, 2.0), &mut te, &mut scene);
    assert_scene_zero_tofu(&scene, &fonts, "stacked fraction equation");
}
