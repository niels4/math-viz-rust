//! Headless renderer, layout, and state verification (`--selftest`).

use mv_draw::{
    BackdropGlowCmd, Draw2d, FringeTessellator, GlowStop, IconCmd, Rect, SceneList, TextAlign,
    TextBaseline, TextCmd,
};
use mv_math::{FunctionViewerQuery, Route};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{Color, IconId, SystemScheme, ThemeId};
use mv_ui::{AppConfig, AppState, Viewport};

use crate::shot::HeadlessTarget;

/// Executes headless checks across WelcomePage, FunctionViewer desktop, and mobile portrait/landscape.
pub fn run_selftest() -> Result<(), String> {
    let mut target = HeadlessTarget::new(1280, 800)?;
    let driver = target.renderer.driver_label();
    eprintln!("math-viz-rust --selftest: renderer={driver}");

    let mut text = TextEngine::new();
    let mut scene = SceneList::new();

    let cases: [(&str, AppConfig, Viewport); 5] = [
        (
            "welcome-desktop-dark",
            AppConfig {
                initial_route: Route::Welcome,
                initial_theme: Some(ThemeId::ArcticIce),
                system_scheme: SystemScheme::Dark,
                reduced_motion: true,
                force_mobile: false,
            },
            Viewport::new(1280.0, 800.0, 1.0),
        ),
        (
            "fv-desktop-dark",
            AppConfig {
                initial_route: Route::FunctionViewer(FunctionViewerQuery::default()),
                initial_theme: Some(ThemeId::ArcticIce),
                system_scheme: SystemScheme::Dark,
                reduced_motion: true,
                force_mobile: false,
            },
            Viewport::new(1280.0, 800.0, 1.0),
        ),
        (
            "fv-desktop-light",
            AppConfig {
                initial_route: Route::FunctionViewer(FunctionViewerQuery::default()),
                initial_theme: Some(ThemeId::EducationalWarm),
                system_scheme: SystemScheme::Light,
                reduced_motion: true,
                force_mobile: false,
            },
            Viewport::new(1280.0, 800.0, 1.0),
        ),
        (
            "fv-mobile-portrait",
            AppConfig {
                initial_route: Route::FunctionViewer(FunctionViewerQuery::default()),
                initial_theme: Some(ThemeId::ArcticIce),
                system_scheme: SystemScheme::Dark,
                reduced_motion: true,
                force_mobile: true,
            },
            Viewport::new(390.0, 844.0, 1.0),
        ),
        (
            "fv-mobile-landscape",
            AppConfig {
                initial_route: Route::FunctionViewer(FunctionViewerQuery::default()),
                initial_theme: Some(ThemeId::ElectricCyan),
                system_scheme: SystemScheme::Dark,
                reduced_motion: true,
                force_mobile: true,
            },
            Viewport::new(844.0, 390.0, 1.0),
        ),
    ];

    for (label, config, viewport) in cases {
        let mut app = AppState::new(config);
        let _ = app.tick(16.0, viewport);
        scene.clear();
        app.render(viewport, &mut text, &mut scene);
        let bg = app.active_palette().background;
        let (w, h, rgba) = target.render_to_rgba(&mut text, &scene, viewport, bg)?;
        if w == 0 || h == 0 || rgba.is_empty() {
            return Err(format!("selftest '{label}' returned empty framebuffer"));
        }
        if !all_pixels_opaque(&rgba) {
            return Err(format!(
                "selftest '{label}' produced non-opaque pixels (alpha < 255)"
            ));
        }
        if !scene.commands.is_empty() && !has_color_variation(&rgba) {
            return Err(format!(
                "selftest '{label}' produced uniform image despite {} commands",
                scene.commands.len()
            ));
        }
        eprintln!("  ok {label}: {w}x{h} ({} cmds)", scene.commands.len());
    }

    // Exercise every SceneCmd variant (BackdropGlow, Mesh, Icon, Text, PushClip/PopClip).
    let synth_vp = Viewport::new(320.0, 200.0, 2.0);
    let synth_scene = build_synthetic_scene();
    let (sw, sh, srgba) = target.render_to_rgba(
        &mut text,
        &synth_scene,
        synth_vp,
        ThemeId::ArcticIce.palette().background,
    )?;
    if sw != 640 || sh != 400 {
        return Err(format!("synthetic selftest unexpected size {sw}x{sh}"));
    }
    if !all_pixels_opaque(&srgba) {
        return Err("synthetic selftest produced non-opaque pixels (alpha < 255)".to_owned());
    }
    if !has_color_variation(&srgba) {
        return Err("synthetic selftest produced uniform image (commands did not draw)".to_owned());
    }
    eprintln!("  ok synthetic-scene: {sw}x{sh} (all SceneCmd variants rendered)");

    Ok(())
}

fn build_synthetic_scene() -> SceneList {
    let mut scene = SceneList::new();
    let mut tess = FringeTessellator::new();

    scene.push_backdrop_glow(BackdropGlowCmd::gradient(
        Rect::new(0.0, 0.0, 320.0, 200.0),
        120.0,
        70.0,
        24.0,
        0.5,
        vec![
            GlowStop::new(0.0, Color::new(0.9, 0.4, 0.3, 1.0)),
            GlowStop::new(1.0, Color::new(0.3, 0.6, 0.95, 1.0)),
        ],
    ));

    scene.push_clip(Rect::new(16.0, 16.0, 288.0, 168.0));
    tess.begin();
    tess.fill_round_rect(
        Rect::new(24.0, 24.0, 120.0, 60.0),
        8.0,
        Color::new(0.2, 0.75, 0.65, 1.0),
    );
    scene.push_mesh(tess.take_mesh());

    scene.push_icon(IconCmd::new(
        IconId::Logo,
        Rect::new(160.0, 28.0, 32.0, 32.0),
        Color::new(0.95, 0.95, 0.98, 1.0),
    ));

    scene.push_text(TextCmd::new(
        "MathViz",
        [36.0, 44.0],
        FontStyle::sans(20.0).with_weight(700.0),
        Color::new(0.08, 0.1, 0.12, 1.0),
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    scene.pop_clip();
    scene
}

fn all_pixels_opaque(rgba: &[u8]) -> bool {
    let (pixels, rem) = rgba.as_chunks::<4>();
    !pixels.is_empty() && rem.is_empty() && pixels.iter().all(|px| px[3] == 255)
}

fn has_color_variation(rgba: &[u8]) -> bool {
    let (pixels, _) = rgba.as_chunks::<4>();
    let Some(first) = pixels.first() else {
        return false;
    };
    pixels.iter().any(|px| px != first)
}
