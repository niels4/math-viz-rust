//! `WelcomePage` Taffy layout and rendering (wide `1440x900` and stacked `920x1500`).

use mv_draw::{
    BackdropGlowCmd, Draw2d, DrawLayer, FringeTessellator, GlowStop, IconCmd, LineCap, Rect,
    SceneList, StrokeStyle, TextAlign, TextBaseline, TextCmd, draw_cartesian_plane_content,
};
use mv_math::{
    DEFAULT_CENTER, DEFAULT_SCALE, LABEL_MARGIN, TransformParam, WELCOME_STILL, layout_grid,
    loop_at,
};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{
    IconId, RADIUS_CARD, ThemePalette, WELCOME_HERO_HEIGHT, WELCOME_LEFT_WIDTH,
    WELCOME_RIGHT_WIDTH, WELCOME_STACKED_HEIGHT, WELCOME_STACKED_WIDTH, WELCOME_WIDE_HEIGHT,
    WELCOME_WIDE_WIDTH, is_welcome_stacked,
};
use taffy::{
    AvailableSpace, Dimension, Display, FlexDirection, JustifyContent, LengthPercentage,
    LengthPercentageAuto, Size, Style, TaffyTree,
};

use crate::state_helpers::param_color;
use crate::types::{ControlId, HIT_LAYER_CONTROL, HIT_LAYER_UI};
use crate::viewer::offset_scene_commands;
use crate::widgets::{
    compute_fit_scale, draw_chip, draw_focus_ring, flush_mesh, taffy_rect, wrap_lines,
};
use crate::{AppState, CursorKind, Viewport};

const HINT_PARAMS: [TransformParam; 4] = [
    TransformParam::A,
    TransformParam::K,
    TransformParam::B,
    TransformParam::H,
];

/// Paper grid fade stops matching `WelcomePage.module.css`.
const PAPER_X_STOPS: [(f32, f32); 18] = [
    (0.0, 0.0),
    (50.0, 0.08),
    (100.0, 0.14),
    (250.0, 0.28),
    (300.0, 0.31),
    (350.0, 0.35),
    (450.0, 0.41),
    (600.0, 0.47),
    (750.0, 0.50),
    (850.0, 0.50),
    (1000.0, 0.47),
    (1150.0, 0.41),
    (1250.0, 0.35),
    (1300.0, 0.31),
    (1350.0, 0.28),
    (1500.0, 0.14),
    (1550.0, 0.08),
    (1600.0, 0.0),
];

const PAPER_Y_STOPS: [(f32, f32); 12] = [
    (0.0, 0.0),
    (50.0, 0.10),
    (100.0, 0.18),
    (250.0, 0.36),
    (350.0, 0.44),
    (500.0, 0.50),
    (600.0, 0.50),
    (750.0, 0.44),
    (850.0, 0.36),
    (1000.0, 0.18),
    (1050.0, 0.10),
    (1100.0, 0.0),
];

fn sample_stops(pos: f32, stops: &[(f32, f32)]) -> f32 {
    let Some(&(first_x, first_a)) = stops.first() else {
        return 0.0;
    };
    if pos <= first_x {
        return first_a;
    }
    for pair in stops.windows(2) {
        if let (Some(&(x0, a0)), Some(&(x1, a1))) = (pair.first(), pair.get(1))
            && pos <= x1
        {
            let span = (x1 - x0).max(1e-6);
            let t = (pos - x0) / span;
            return a0 + (a1 - a0) * t;
        }
    }
    stops.last().map_or(0.0, |&(_, a)| a)
}

/// Renders `WelcomePage` (wide or stacked) into `scene` and updates `state.layout`.
pub fn render_welcome(
    state: &mut AppState,
    viewport: Viewport,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
) {
    let w = viewport.width.max(1.0);
    let h = viewport.height.max(1.0);
    let dpr = viewport.safe_dpr();
    let stacked = is_welcome_stacked(w, h);
    let (design_w, design_h) = if stacked {
        (WELCOME_STACKED_WIDTH, WELCOME_STACKED_HEIGHT)
    } else {
        (WELCOME_WIDE_WIDTH, WELCOME_WIDE_HEIGHT)
    };
    let fit = compute_fit_scale(w, h, design_w, design_h, dpr);
    let vw = w / fit;
    let vh = h / fit;

    // Full-window background fill.
    let mut tess = FringeTessellator::new();
    scene.push_layer(DrawLayer::Background);
    tess.fill_rect(Rect::new(0.0, 0.0, w, h), palette.background);
    scene.push_mesh(tess.take_mesh());

    // Pre-measure wrapped description so stacked mode places HeroPlane strictly below it.
    let zoom = if stacked { 1.8 } else { 1.0 };
    let desc_style_design = FontStyle::sans(22.0 * zoom).with_weight(400.0);
    let desc_max_w = if stacked {
        WELCOME_RIGHT_WIDTH
    } else {
        WELCOME_LEFT_WIDTH
    };
    let desc_lines_count = wrap_lines(
        "A demonstration of interactive UI elements with plotted functions that you can drag and stretch.",
        desc_max_w,
        desc_style_design,
        te,
    )
    .len();
    #[expect(
        clippy::cast_precision_loss,
        reason = "Description wraps to at most a handful of lines"
    )]
    let left_h_design = 96.0 * zoom + 28.0 * zoom + (desc_lines_count as f32) * (22.0 * zoom * 1.5);

    // Build layout in virtual design-space coordinates (scaled by `fit` to screen space).
    let (left_col_rect, hero_rect) = compute_welcome_layout(vw, vh, stacked, left_h_design);
    let scale_rect = |r: Rect| Rect::new(r.x * fit, r.y * fit, r.w * fit, r.h * fit);
    let hero_screen = scale_rect(hero_rect);

    // Backdrop glows (`light_top` + `light_body`).
    scene.push_layer(DrawLayer::BackdropGlow);
    let light_top_rect = scale_rect(Rect::new(
        hero_rect.x - 240.0,
        hero_rect.y - 300.0,
        1320.0,
        640.0,
    ));
    scene.push_backdrop_glow(BackdropGlowCmd::gradient(
        light_top_rect,
        480.0 * fit,
        140.0 * fit,
        60.0 * fit,
        0.30,
        vec![
            GlowStop::new(180.0 / 1320.0, palette.param_a),
            GlowStop::new(708.0 / 1320.0, palette.param_b),
            GlowStop::new(1140.0 / 1320.0, palette.param_h),
        ],
    ));
    let light_body_rect = scale_rect(Rect::new(
        hero_rect.x - 380.0,
        hero_rect.y - 300.0,
        1600.0,
        1240.0,
    ));
    scene.push_backdrop_glow(BackdropGlowCmd::solid(
        light_body_rect,
        540.0 * fit,
        360.0 * fit,
        85.0 * fit,
        0.35,
        palette.chart_glow.with_alpha(1.0),
    ));

    // Faded 50px paper grid behind hero.
    tess.begin();
    let paper_x_left = hero_rect.x + 0.5 * hero_rect.w - 800.0;
    let step = 50.0_f32;
    let mut gx = 0.0_f32;
    while gx <= 1600.0 {
        let alpha = sample_stops(gx, &PAPER_X_STOPS);
        if alpha > 0.005 {
            let sx = (paper_x_left + gx) * fit;
            let color = palette.chart_grid.with_alpha(palette.chart_grid.a * alpha);
            tess.stroke_line(
                [sx, 0.0],
                [sx, h],
                &StrokeStyle::solid(color, fit).with_cap(LineCap::Butt),
            );
        }
        gx += step;
    }
    let paper_y_top = hero_rect.y + 0.5 * hero_rect.h - 550.0;
    let mut gy = 0.0_f32;
    while gy <= 1100.0 {
        let alpha = sample_stops(gy, &PAPER_Y_STOPS);
        if alpha > 0.005 {
            let sy = (paper_y_top + gy) * fit;
            let color = palette.chart_grid.with_alpha(palette.chart_grid.a * alpha);
            tess.stroke_line(
                [0.0, sy],
                [w, sy],
                &StrokeStyle::solid(color, fit).with_cap(LineCap::Butt),
            );
        }
        gy += step;
    }
    scene.push_mesh(tess.take_mesh());

    // HeroPlane background + border + clipped Cartesian plane content (steps 1–10).
    scene.push_layer(DrawLayer::Ui);
    tess.begin();
    tess.fill_round_rect(hero_screen, RADIUS_CARD * fit, palette.background);
    scene.push_mesh(tess.take_mesh());

    scene.push_clip(hero_screen.inset(1.0 * fit));
    let hero_state = if state.reduced_motion {
        WELCOME_STILL
    } else {
        loop_at(state.welcome_time_ms)
    };
    let grid = layout_grid(
        f64::from(hero_screen.w),
        f64::from(hero_screen.h),
        DEFAULT_CENTER,
        DEFAULT_SCALE / f64::from(fit),
        LABEL_MARGIN,
    );
    let shown = hero_state.transform;
    let base_fn = hero_state.func;
    let dashed_eval = |x: f64| base_fn.eval(x);
    let solid_eval = |x: f64| shown.eval(base_fn, x);
    let mut curves = Vec::with_capacity(2);
    if !shown.is_identity() {
        curves.push(mv_draw::PlotCurve::dashed(&dashed_eval));
    }
    curves.push(mv_draw::PlotCurve::solid(&solid_eval));

    // Render hero plane into a local SceneList and offset into hero_screen coordinates.
    let mut local = SceneList::new();
    draw_cartesian_plane_content(&mut local, &grid, palette, Some(te), &curves, &[], &[], &[]);
    offset_scene_commands(&mut local, hero_screen.x, hero_screen.y);
    scene.commands.append(&mut local.commands);
    scene.pop_clip();

    // Hero plane border and hit region.
    scene.push_layer(DrawLayer::Ui);
    tess.begin();
    tess.stroke_round_rect(
        hero_screen.inset(0.5),
        (RADIUS_CARD * fit - 0.5).max(0.0),
        &StrokeStyle::solid(palette.border, 1.0),
    );
    flush_mesh(scene, &mut tess);
    state.layout.push_hit(
        hero_screen,
        ControlId::WelcomeHeroPlane,
        CursorKind::Pointer,
        HIT_LAYER_UI,
    );

    // Left / text column elements.
    let text_scale = fit * zoom;
    let col_x = left_col_rect.x * fit;
    let col_w = left_col_rect.w * fit;
    let mut cursor_y = left_col_rect.y * fit;

    // Wordmark: "MathViz" (96px/800 primary).
    let title_size = 96.0 * text_scale;
    let title_style = FontStyle::sans(title_size).with_weight(800.0);
    scene.push_text(TextCmd::new(
        "MathViz",
        [col_x, cursor_y],
        title_style,
        palette.primary,
        TextAlign::Left,
        TextBaseline::Top,
    ));
    cursor_y += title_size + 28.0 * text_scale;

    // Description (22px foreground_muted, line-height 1.5).
    let desc_size = 22.0 * text_scale;
    let desc_style = FontStyle::sans(desc_size).with_weight(400.0);
    let desc_lines = wrap_lines(
        "A demonstration of interactive UI elements with plotted functions that you can drag and stretch.",
        col_w,
        desc_style,
        te,
    );
    let desc_lh = desc_size * 1.5;
    for line in desc_lines {
        scene.push_text(TextCmd::new(
            line,
            [col_x, cursor_y],
            desc_style,
            palette.foreground_muted,
            TextAlign::Left,
            TextBaseline::Top,
        ));
        cursor_y += desc_lh;
    }

    // In stacked mode, hero sits between description and actions.
    if stacked {
        cursor_y = (hero_rect.bottom() + 60.0) * fit;
    } else {
        cursor_y += 28.0 * text_scale;
    }

    // Accent CTA button: "Open the Function Viewer" + IconId::ArrowRight.
    let cta_font = FontStyle::sans(18.0 * text_scale).with_weight(600.0);
    let cta_label = "Open the Function Viewer";
    let label_w = te.measure_text(cta_label, cta_font);
    let arrow_size = 14.0 * text_scale;
    let cta_h = 54.0 * text_scale;
    let cta_w = 26.0 * text_scale + label_w + 12.0 * text_scale + arrow_size + 24.0 * text_scale;
    let cta_rect = Rect::new(col_x, cursor_y, cta_w, cta_h);
    let cta_hovered = state.hovered == Some(ControlId::WelcomeCta);
    let cta_bg = if cta_hovered {
        palette.accent.with_alpha(0.92)
    } else {
        palette.accent
    };
    tess.fill_round_rect(cta_rect, RADIUS_CARD * text_scale, cta_bg);
    if state.focused == Some(ControlId::WelcomeCta) {
        draw_focus_ring(
            &mut tess,
            cta_rect,
            RADIUS_CARD * text_scale,
            palette.primary,
        );
    }
    flush_mesh(scene, &mut tess);
    scene.push_text(TextCmd::new(
        cta_label,
        [
            cta_rect.x + 26.0 * text_scale,
            cta_rect.y + 0.5 * cta_rect.h,
        ],
        cta_font,
        palette.accent_foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    scene.push_icon(IconCmd::new(
        IconId::ArrowRight,
        Rect::new(
            cta_rect.right() - 24.0 * text_scale - arrow_size,
            cta_rect.y + 0.5 * (cta_rect.h - arrow_size),
            arrow_size,
            arrow_size,
        ),
        palette.accent_foreground,
    ));
    state.layout.push_hit(
        cta_rect,
        ControlId::WelcomeCta,
        CursorKind::Pointer,
        HIT_LAYER_CONTROL,
    );
    cursor_y += cta_h + 18.0 * text_scale;

    // Hint line with 4 colored 26x26 parameter chips: a, k, b, h.
    let hint_style = FontStyle::sans(16.0 * text_scale).with_weight(400.0);
    let chip_size = 26.0 * text_scale;
    let chip_gap = 8.0 * text_scale;
    let hint_prefix = "Pick a function, then change";
    let mut hx = col_x;
    scene.push_text(TextCmd::new(
        hint_prefix,
        [hx, cursor_y + 0.5 * chip_size],
        hint_style,
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    hx += te.measure_text(hint_prefix, hint_style) + chip_gap;

    for param in HINT_PARAMS {
        let chip_rect = Rect::new(hx, cursor_y, chip_size, chip_size);
        draw_chip(
            scene,
            &mut tess,
            chip_rect,
            param.as_str(),
            param_color(param, palette),
            palette.background,
            19.0 * text_scale,
            RADIUS_CARD * text_scale,
        );
        hx += chip_size + chip_gap;
    }
    scene.push_text(TextCmd::new(
        "to apply shifting and scaling transforms",
        [col_x, cursor_y + chip_size + 10.0 * text_scale],
        hint_style,
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Top,
    ));

    // Footer link: "Developer pages" + IconId::ArrowRight.
    let dev_style = FontStyle::sans(12.0).with_weight(600.0);
    let dev_label = "Developer pages";
    let dev_w = te.measure_text(dev_label, dev_style);
    let dev_arrow = 12.0_f32;
    let dev_gap = 8.0_f32;
    let total_dev_w = dev_w + dev_gap + dev_arrow;
    let dev_y = (h - 40.0).max(cursor_y + 44.0 * text_scale);
    let dev_rect = Rect::new(0.5 * (w - total_dev_w), dev_y - 12.0, total_dev_w, 24.0);
    let dev_color = if state.hovered == Some(ControlId::WelcomeDevPages) {
        palette.foreground
    } else {
        palette.foreground_muted
    };
    scene.push_text(TextCmd::new(
        dev_label,
        [dev_rect.x, dev_rect.y + 0.5 * dev_rect.h],
        dev_style,
        dev_color,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    scene.push_icon(IconCmd::new(
        IconId::ArrowRight,
        Rect::new(
            dev_rect.right() - dev_arrow,
            dev_rect.y + 0.5 * (dev_rect.h - dev_arrow),
            dev_arrow,
            dev_arrow,
        ),
        dev_color,
    ));
    state.layout.push_hit(
        dev_rect.inset(-4.0),
        ControlId::WelcomeDevPages,
        CursorKind::Pointer,
        HIT_LAYER_CONTROL,
    );

    scene.push_mesh(tess.take_mesh());
}

/// Computes Taffy-backed design-space rects for `(left_text_col, hero_plane)`.
fn compute_welcome_layout(vw: f32, vh: f32, stacked: bool, left_h_measured: f32) -> (Rect, Rect) {
    let mut tree: TaffyTree<()> = TaffyTree::new();

    let (left_node, hero_node, root_style) = if stacked {
        let content_w = WELCOME_RIGHT_WIDTH;
        let left_h = left_h_measured.max(340.0);
        let Ok(left) = tree.new_leaf(Style {
            size: Size {
                width: Dimension::length(content_w),
                height: Dimension::length(left_h),
            },
            ..Style::default()
        }) else {
            return (
                Rect::new(40.0, 60.0, content_w, left_h),
                Rect::new(40.0, 460.0, WELCOME_RIGHT_WIDTH, WELCOME_HERO_HEIGHT),
            );
        };
        let Ok(hero) = tree.new_leaf(Style {
            size: Size {
                width: Dimension::length(WELCOME_RIGHT_WIDTH),
                height: Dimension::length(WELCOME_HERO_HEIGHT),
            },
            ..Style::default()
        }) else {
            return (
                Rect::new(40.0, 60.0, content_w, left_h),
                Rect::new(40.0, 460.0, WELCOME_RIGHT_WIDTH, WELCOME_HERO_HEIGHT),
            );
        };
        let root_s = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: taffy::AlignItems::CENTER,
            justify_content: JustifyContent::START,
            padding: taffy::Rect {
                left: LengthPercentage::length(0.0),
                right: LengthPercentage::length(0.0),
                top: LengthPercentage::length(60.0),
                bottom: LengthPercentage::length(0.0),
            },
            gap: Size {
                width: LengthPercentage::length(0.0),
                height: LengthPercentage::length(60.0),
            },
            size: Size {
                width: Dimension::length(vw),
                height: Dimension::length(vh),
            },
            ..Style::default()
        };
        (left, hero, root_s)
    } else {
        let Ok(left) = tree.new_leaf(Style {
            size: Size {
                width: Dimension::length(WELCOME_LEFT_WIDTH),
                height: Dimension::length(460.0),
            },
            ..Style::default()
        }) else {
            return (
                Rect::new(80.0, 200.0, WELCOME_LEFT_WIDTH, 460.0),
                Rect::new(520.0, 190.0, WELCOME_RIGHT_WIDTH, WELCOME_HERO_HEIGHT),
            );
        };
        let Ok(hero) = tree.new_leaf(Style {
            size: Size {
                width: Dimension::length(WELCOME_RIGHT_WIDTH),
                height: Dimension::length(WELCOME_HERO_HEIGHT),
            },
            margin: taffy::Rect {
                left: LengthPercentageAuto::length(60.0),
                right: LengthPercentageAuto::length(0.0),
                top: LengthPercentageAuto::length(0.0),
                bottom: LengthPercentageAuto::length(0.0),
            },
            ..Style::default()
        }) else {
            return (
                Rect::new(80.0, 200.0, WELCOME_LEFT_WIDTH, 460.0),
                Rect::new(520.0, 190.0, WELCOME_RIGHT_WIDTH, WELCOME_HERO_HEIGHT),
            );
        };
        let root_s = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: taffy::AlignItems::CENTER,
            justify_content: JustifyContent::CENTER,
            size: Size {
                width: Dimension::length(vw),
                height: Dimension::length(vh),
            },
            ..Style::default()
        };
        (left, hero, root_s)
    };

    let Ok(root) = tree.new_with_children(root_style, &[left_node, hero_node]) else {
        return (
            Rect::new(80.0, 200.0, WELCOME_LEFT_WIDTH, 460.0),
            Rect::new(520.0, 190.0, WELCOME_RIGHT_WIDTH, WELCOME_HERO_HEIGHT),
        );
    };
    if tree
        .compute_layout(
            root,
            Size {
                width: AvailableSpace::Definite(vw),
                height: AvailableSpace::Definite(vh),
            },
        )
        .is_err()
    {
        return (
            Rect::new(80.0, 200.0, WELCOME_LEFT_WIDTH, 460.0),
            Rect::new(520.0, 190.0, WELCOME_RIGHT_WIDTH, WELCOME_HERO_HEIGHT),
        );
    }
    let left_r = taffy_rect(&tree, left_node, 0.0, 0.0);
    let hero_r = taffy_rect(&tree, hero_node, 0.0, 0.0);
    (left_r, hero_r)
}
