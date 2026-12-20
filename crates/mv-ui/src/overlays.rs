//! `SettingsMenu` popover and `"About MathViz"` modal rendered in `DrawLayer::Overlay`.

use mv_draw::{
    Draw2d, DrawLayer, FringeTessellator, IconCmd, Rect, SceneList, StrokeStyle, TextAlign,
    TextBaseline, TextCmd,
};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{
    AppearanceMode, DARK_THEMES, IconId, LIGHT_THEMES, RADIUS_CARD, SETTINGS_MENU_WIDTH,
    SystemScheme, ThemePalette,
};

use crate::CursorKind;
use crate::types::{ControlId, HIT_LAYER_MODAL, HIT_LAYER_OVERLAY};
use crate::widgets::{
    draw_card, draw_shadow_only, draw_theme_swatch, flush_mesh, tint_alpha, wrap_lines,
};
use crate::{AppState, Viewport};

const APPEARANCE_OPTIONS: [(AppearanceMode, &str, IconId); 3] = [
    (AppearanceMode::System, "System", IconId::System),
    (AppearanceMode::Dark, "Dark", IconId::Dark),
    (AppearanceMode::Light, "Light", IconId::Light),
];

/// Renders the `SettingsMenu` popover (`304px` wide) when `state.settings_open` is `true`.
pub fn render_settings_menu(
    state: &mut AppState,
    viewport: Viewport,
    palette: &ThemePalette,
    scene: &mut SceneList,
) {
    if !state.settings_open {
        return;
    }

    let menu_w = SETTINGS_MENU_WIDTH;
    let pad = 12.0_f32;
    let gap = 12.0_f32;
    let row_h = 36.0_f32;
    let menu_h =
        pad + 18.0 + 8.0 + 36.0 + 12.0 + 18.0 + 8.0 + 18.0 + 6.0 + row_h * 3.0 + 10.0 + row_h + pad;

    let anchor = state
        .layout
        .settings_button_rect
        .unwrap_or_else(|| Rect::new(viewport.width - 56.0, 16.0, 40.0, 40.0));
    let mobile_landscape = state.is_mobile(viewport) && !state.is_portrait(viewport);
    let raw_x = if mobile_landscape {
        anchor.x
    } else {
        anchor.right() - menu_w
    };
    let x = raw_x.clamp(8.0, (viewport.width - menu_w - 8.0).max(8.0));
    let y = (anchor.bottom() + 8.0).clamp(8.0, (viewport.height - menu_h - 8.0).max(8.0));
    let rect = Rect::new(x, y, menu_w, menu_h);

    scene.push_layer(DrawLayer::Overlay);
    let mut tess = FringeTessellator::new();
    draw_card(&mut tess, rect, palette.card, palette);
    flush_mesh(scene, &mut tess);
    state.layout.push_hit(
        rect,
        ControlId::SettingsPopover,
        CursorKind::Default,
        HIT_LAYER_OVERLAY,
    );

    let inner_x = rect.x + pad;
    let inner_w = rect.w - 2.0 * pad;
    let mut cy = rect.y + pad;

    // Appearance section label.
    let label_style = FontStyle::sans(12.0).with_weight(800.0);
    scene.push_text(TextCmd::new(
        "APPEARANCE",
        [inner_x + 12.0, cy + 9.0],
        label_style,
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    cy += 18.0 + 8.0;

    // Segmented Appearance control (`System` / `Dark` / `Light`).
    let seg_rect = Rect::new(inner_x, cy, inner_w, 36.0);
    tess.stroke_round_rect(
        seg_rect.inset(0.5),
        RADIUS_CARD - 0.5,
        &StrokeStyle::solid(palette.border, 1.0),
    );
    let seg_w = inner_w / 3.0;
    let opt_style = FontStyle::sans(14.0).with_weight(600.0);
    for (idx, &(mode, label, icon)) in APPEARANCE_OPTIONS.iter().enumerate() {
        let sx = inner_x + crate::widgets::usize_to_f32(idx) * seg_w;
        let btn = Rect::new(sx, cy, seg_w, 36.0);
        let selected = state.prefs.appearance == mode;
        let hovered = state.hovered == Some(ControlId::AppearanceOption(mode));
        if selected {
            tess.fill_rect(btn.inset(1.0), palette.primary);
        } else if hovered {
            tess.fill_rect(btn.inset(1.0), palette.secondary);
        }
        if idx > 0 {
            tess.stroke_line(
                [sx, cy],
                [sx, cy + 36.0],
                &StrokeStyle::solid(palette.border, 1.0),
            );
        }
        flush_mesh(scene, &mut tess);
        let fg = if selected {
            palette.primary_foreground
        } else {
            palette.foreground
        };
        let icon_s = 15.0_f32;
        scene.push_icon(IconCmd::new(
            icon,
            Rect::new(btn.x + 10.0, btn.y + 0.5 * (btn.h - icon_s), icon_s, icon_s),
            fg,
        ));
        scene.push_text(TextCmd::new(
            label,
            [btn.x + 30.0, btn.y + 0.5 * btn.h],
            opt_style,
            fg,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
        state.layout.push_hit(
            btn,
            ControlId::AppearanceOption(mode),
            CursorKind::Pointer,
            HIT_LAYER_OVERLAY,
        );
    }
    cy += 36.0 + gap;

    // Status message.
    let resolved = state.prefs.resolved_scheme(state.system_scheme);
    let status = match state.prefs.appearance {
        AppearanceMode::System => match state.system_scheme {
            SystemScheme::Dark => "Your system is dark right now.",
            SystemScheme::Light => "Your system is light right now.",
        },
        AppearanceMode::Dark => "Always dark.",
        AppearanceMode::Light => "Always light.",
    };
    scene.push_text(TextCmd::new(
        status,
        [inner_x + 12.0, cy + 9.0],
        FontStyle::sans(13.0).with_weight(400.0),
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    cy += 18.0 + 8.0;

    // Theme list legend: "DARK THEME" / "LIGHT THEME".
    let (section_title, themes) = match resolved {
        SystemScheme::Dark => ("DARK THEME", DARK_THEMES),
        SystemScheme::Light => ("LIGHT THEME", LIGHT_THEMES),
    };
    scene.push_text(TextCmd::new(
        section_title,
        [inner_x + 12.0, cy + 9.0],
        label_style,
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    cy += 18.0 + 6.0;

    let active_theme = state.active_theme();
    for theme in themes {
        let row = Rect::new(inner_x, cy, inner_w, row_h);
        let selected = theme == active_theme;
        let hovered = state.hovered == Some(ControlId::ThemeOption(theme));
        if hovered {
            tess.fill_rect(row, palette.secondary);
        }
        draw_theme_swatch(
            &mut tess,
            Rect::new(row.x + 12.0, row.y + 8.0, 30.0, 20.0),
            theme,
        );
        flush_mesh(scene, &mut tess);
        let name_style = FontStyle::sans(16.0).with_weight(if selected { 600.0 } else { 400.0 });
        scene.push_text(TextCmd::new(
            theme.display_name(),
            [row.x + 50.0, row.y + 0.5 * row.h],
            name_style,
            palette.foreground,
            TextAlign::Left,
            TextBaseline::Middle,
        ));
        if selected {
            scene.push_icon(IconCmd::new(
                IconId::Check,
                Rect::new(row.right() - 26.0, row.y + 0.5 * (row.h - 14.0), 14.0, 14.0),
                palette.primary,
            ));
        }
        state.layout.push_hit(
            row,
            ControlId::ThemeOption(theme),
            CursorKind::Pointer,
            HIT_LAYER_OVERLAY,
        );
        cy += row_h;
    }

    // Divider + "Developer pages" footer row.
    cy += 6.0;
    tess.stroke_line(
        [inner_x, cy],
        [inner_x + inner_w, cy],
        &StrokeStyle::solid(palette.border, 1.0),
    );
    cy += 4.0;
    let dev_row = Rect::new(inner_x, cy, inner_w, row_h);
    if state.hovered == Some(ControlId::SettingsDevPages) {
        tess.fill_rect(dev_row, palette.secondary);
    }
    flush_mesh(scene, &mut tess);
    scene.push_text(TextCmd::new(
        "Developer pages",
        [dev_row.x + 12.0, dev_row.y + 0.5 * dev_row.h],
        FontStyle::sans(16.0).with_weight(400.0),
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    state.layout.push_hit(
        dev_row,
        ControlId::SettingsDevPages,
        CursorKind::Pointer,
        HIT_LAYER_OVERLAY,
    );

    scene.push_mesh(tess.take_mesh());
}

/// Renders the dismissible `"About MathViz"` modal when `state.about_open` is `true`.
pub fn render_about_modal(
    state: &mut AppState,
    viewport: Viewport,
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
) {
    if !state.about_open {
        return;
    }

    let w = viewport.width.max(1.0);
    let h = viewport.height.max(1.0);
    let modal_w = (w - 32.0).clamp(240.0, 440.0);
    let modal_h = 248.0_f32;
    let rect = Rect::new(0.5 * (w - modal_w), 0.5 * (h - modal_h), modal_w, modal_h);
    state.layout.modal_card_rect = Some(rect);

    scene.push_layer(DrawLayer::Overlay);
    let mut tess = FringeTessellator::new();

    // Dimmed backdrop catching outside clicks.
    let backdrop = Rect::new(0.0, 0.0, w, h);
    tess.fill_rect(backdrop, tint_alpha(palette.background, 0.65));
    state.layout.push_hit(
        backdrop,
        ControlId::ModalBackdrop,
        CursorKind::Default,
        HIT_LAYER_MODAL,
    );

    // Card surface.
    draw_shadow_only(&mut tess, rect, RADIUS_CARD, palette);
    tess.fill_round_rect(rect, RADIUS_CARD, palette.card);
    tess.stroke_round_rect(
        rect.inset(0.5),
        RADIUS_CARD - 0.5,
        &StrokeStyle::solid(palette.border, 1.0),
    );
    state.layout.push_hit(
        rect,
        ControlId::ModalCard,
        CursorKind::Default,
        HIT_LAYER_MODAL,
    );
    flush_mesh(scene, &mut tess);

    // Header: Logo + "About MathViz" + Close button (`IconId::Close`).
    let pad = 20.0_f32;
    scene.push_icon(IconCmd::new(
        IconId::Logo,
        Rect::new(rect.x + pad, rect.y + pad, 22.0, 22.0),
        palette.primary,
    ));
    scene.push_text(TextCmd::new(
        "About MathViz",
        [rect.x + pad + 30.0, rect.y + pad + 11.0],
        FontStyle::sans(20.0).with_weight(700.0),
        palette.foreground,
        TextAlign::Left,
        TextBaseline::Middle,
    ));

    let close_rect = Rect::new(rect.right() - pad - 28.0, rect.y + pad - 3.0, 28.0, 28.0);
    if state.hovered == Some(ControlId::ModalClose) {
        tess.fill_round_rect(close_rect, RADIUS_CARD, palette.secondary);
    }
    flush_mesh(scene, &mut tess);
    scene.push_icon(IconCmd::new(
        IconId::Close,
        Rect::new(close_rect.x + 7.0, close_rect.y + 7.0, 14.0, 14.0),
        palette.foreground_muted,
    ));
    state.layout.push_hit(
        close_rect,
        ControlId::ModalClose,
        CursorKind::Pointer,
        HIT_LAYER_MODAL,
    );

    // Body copy (verified WorkSans glyphs only).
    let mut cy = rect.y + pad + 42.0;
    let body_style = FontStyle::sans(15.0).with_weight(400.0);
    let body_w = rect.w - 2.0 * pad;
    let p1 = "Interactive mathematics visualization ported to Rust and SDL3.";
    for line in wrap_lines(p1, body_w, body_style, te) {
        scene.push_text(TextCmd::new(
            line,
            [rect.x + pad, cy],
            body_style,
            palette.foreground,
            TextAlign::Left,
            TextBaseline::Top,
        ));
        cy += 22.0;
    }
    cy += 8.0;
    let p2 = "Built with pure sans-IO layout, swash text shaping, and fringe vector tessellation.";
    for line in wrap_lines(p2, body_w, body_style, te) {
        scene.push_text(TextCmd::new(
            line,
            [rect.x + pad, cy],
            body_style,
            palette.foreground_muted,
            TextAlign::Left,
            TextBaseline::Top,
        ));
        cy += 21.0;
    }

    // Divider + Footer row: Version & Esc hint.
    let foot_y = rect.bottom() - 48.0;
    tess.stroke_line(
        [rect.x + pad, foot_y],
        [rect.right() - pad, foot_y],
        &StrokeStyle::solid(palette.border, 1.0),
    );
    flush_mesh(scene, &mut tess);
    scene.push_text(TextCmd::new(
        "Version 0.1.0",
        [rect.x + pad, foot_y + 22.0],
        FontStyle::sans(13.0).with_weight(600.0),
        palette.foreground_muted,
        TextAlign::Left,
        TextBaseline::Middle,
    ));
    scene.push_text(TextCmd::new(
        "Press Esc or click outside to close.",
        [rect.right() - pad, foot_y + 22.0],
        FontStyle::sans(13.0).with_weight(400.0),
        palette.foreground_muted,
        TextAlign::Right,
        TextBaseline::Middle,
    ));

    scene.push_mesh(tess.take_mesh());
}
