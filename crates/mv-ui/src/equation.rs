//! Inline-math `EquationLayout` box tree mirroring `FunctionReadout.tsx`.

use mv_draw::{
    Color, Draw2d, FringeTessellator, Rect, SceneList, TextAlign, TextBaseline, TextCmd,
};
use mv_math::{BaseFunction, MINUS, TransformParam, TransformParams, format_number};
use mv_text::{FontStyle, TextEngine};
use mv_theme::{RADIUS_CARD, ThemePalette};

use crate::CursorKind;
use crate::state_helpers::param_color;
use crate::types::{ControlId, HIT_LAYER_CONTROL, LayoutCache};
use crate::widgets::{flush_mesh, tint_alpha};

/// Font style for math variables (`f`, `x`, `a`, `b`, `h`, `k`).
fn math_var(size: f32) -> FontStyle {
    FontStyle::math(size).with_italic(true).with_weight(400.0)
}

/// Font style for upright math text (`sin`, `(`, `)`, `=`, `+`, `−`).
fn math_upright(size: f32) -> FontStyle {
    FontStyle::math(size).with_weight(400.0)
}

/// Font style for tabular numeric terms inside the equation.
fn math_num(size: f32) -> FontStyle {
    FontStyle::math(size)
        .with_weight(400.0)
        .with_tabular_nums(true)
}

/// Measured inline box inside an equation tree.
#[derive(Debug, Clone)]
enum EqNode {
    Text {
        text: String,
        style: FontStyle,
        width: f32,
        height: f32,
    },
    Row {
        children: Vec<EqNode>,
        width: f32,
        height: f32,
    },
    Term {
        param: TransformParam,
        child: Box<EqNode>,
        width: f32,
        height: f32,
    },
    Fraction {
        num: Box<EqNode>,
        den: Box<EqNode>,
        bar_h: f32,
        gap: f32,
        width: f32,
        height: f32,
    },
    Superscript {
        text: String,
        style: FontStyle,
        raise: f32,
        width: f32,
        height: f32,
    },
}

impl EqNode {
    fn width(&self) -> f32 {
        match self {
            Self::Text { width, .. }
            | Self::Row { width, .. }
            | Self::Term { width, .. }
            | Self::Fraction { width, .. }
            | Self::Superscript { width, .. } => *width,
        }
    }

    fn height(&self) -> f32 {
        match self {
            Self::Text { height, .. }
            | Self::Row { height, .. }
            | Self::Term { height, .. }
            | Self::Fraction { height, .. }
            | Self::Superscript { height, .. } => *height,
        }
    }
}

fn text_node(text: impl Into<String>, style: FontStyle, te: &mut TextEngine) -> EqNode {
    let s = text.into();
    let width = te.measure_text(&s, style);
    let height = (style.size_px * 1.25).ceil();
    EqNode::Text {
        text: s,
        style,
        width,
        height,
    }
}

fn row_node(children: Vec<EqNode>) -> EqNode {
    let mut width = 0.0_f32;
    let mut height = 0.0_f32;
    for child in &children {
        width += child.width();
        height = height.max(child.height());
    }
    EqNode::Row {
        children,
        width,
        height,
    }
}

fn term_node(param: TransformParam, child: EqNode) -> EqNode {
    let width = child.width() + 6.0;
    let height = child.height() + 2.0;
    EqNode::Term {
        param,
        child: Box::new(child),
        width,
        height,
    }
}

fn frac_node(num: EqNode, den: EqNode, font_size: f32) -> EqNode {
    let inner_pad = 8.0_f32;
    let outer_pad = (font_size * 0.15).round() * 2.0;
    let bar_h = (font_size * 0.06875).max(1.5);
    let gap = 2.0_f32;
    let content_w = (num.width() + inner_pad).max(den.width() + inner_pad);
    let width = content_w + outer_pad;
    let height = num.height() + gap + bar_h + gap + den.height();
    EqNode::Fraction {
        num: Box::new(num),
        den: Box::new(den),
        bar_h,
        gap,
        width,
        height,
    }
}

fn sup_node(text: &str, base_size: f32, te: &mut TextEngine) -> EqNode {
    let sup_size = (base_size * 0.68).round().max(9.0);
    let style = math_upright(sup_size);
    let width = te.measure_text(text, style) + 1.0;
    let raise = base_size * 0.34;
    EqNode::Superscript {
        text: text.to_owned(),
        style,
        raise,
        width,
        height: (base_size * 1.25).ceil(),
    }
}

fn signed_term(v: f64, flip_sign: bool) -> String {
    let positive = if flip_sign { v < 0.0 } else { v >= 0.0 };
    let sign = if positive { "+" } else { "−" };
    format!("{sign} {}", format_number(v.abs()))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Direct recursive box-tree builder mirroring Equation component"
)]
fn build_equation(
    func: BaseFunction,
    base_size: f32,
    a_term: Option<EqNode>,
    b_term: Option<EqNode>,
    h_term: Option<EqNode>,
    k_term: Option<EqNode>,
    te: &mut TextEngine,
) -> EqNode {
    let bare = h_term.is_none() && b_term.is_none();
    let stacked = b_term.is_some();
    let has_a = a_term.is_some();

    let shifted = match h_term {
        None => text_node("x", math_var(base_size), te),
        Some(h) => row_node(vec![
            text_node("x", math_var(base_size), te),
            text_node(" ", math_upright(base_size), te),
            h,
        ]),
    };

    let inner = match b_term {
        Some(b) => {
            let frac_size = (base_size * 0.8).round().max(11.0);
            let num_rescaled = rescale_node(shifted, frac_size / base_size, te);
            let den_rescaled = rescale_node(b, frac_size / base_size, te);
            frac_node(num_rescaled, den_rescaled, base_size)
        }
        None => shifted,
    };

    let paren_size = if stacked {
        (base_size * 1.42).round()
    } else {
        base_size
    };
    let wrapped = row_node(vec![
        text_node("(", math_upright(paren_size), te),
        inner,
        text_node(")", math_upright(paren_size), te),
    ]);

    let body = match func {
        BaseFunction::SinX => {
            row_node(vec![text_node("sin", math_upright(base_size), te), wrapped])
        }
        BaseFunction::X1 => {
            if has_a && !bare {
                wrapped
            } else {
                // Re-extract inner when unwrapped for bare or a == 1.
                match wrapped {
                    EqNode::Row { mut children, .. } if children.len() == 3 => {
                        let _ = children.pop();
                        let inner_opt = children.pop();
                        inner_opt.unwrap_or_else(|| text_node("x", math_var(base_size), te))
                    }
                    other => other,
                }
            }
        }
        BaseFunction::X2 => {
            let base = if bare {
                text_node("x", math_var(base_size), te)
            } else {
                wrapped
            };
            row_node(vec![base, sup_node("2", base_size, te)])
        }
        BaseFunction::X3 => {
            let base = if bare {
                text_node("x", math_var(base_size), te)
            } else {
                wrapped
            };
            row_node(vec![base, sup_node("3", base_size, te)])
        }
    };

    let mut parts = vec![
        text_node("f", math_var(base_size), te),
        text_node("(", math_upright(base_size), te),
        text_node("x", math_var(base_size), te),
        text_node(") = ", math_upright(base_size), te),
    ];
    if let Some(a) = a_term {
        parts.push(a);
        if func == BaseFunction::SinX {
            parts.push(text_node(" ", math_upright(base_size), te));
        }
    }
    parts.push(body);
    if let Some(k) = k_term {
        parts.push(text_node(" ", math_upright(base_size), te));
        parts.push(k);
    }
    row_node(parts)
}

fn rescale_node(node: EqNode, scale: f32, te: &mut TextEngine) -> EqNode {
    match node {
        EqNode::Text { text, style, .. } => {
            let next_style = style.with_size((style.size_px * scale).max(8.0));
            text_node(text, next_style, te)
        }
        EqNode::Row { children, .. } => {
            let scaled = children
                .into_iter()
                .map(|c| rescale_node(c, scale, te))
                .collect();
            row_node(scaled)
        }
        EqNode::Term { param, child, .. } => term_node(param, rescale_node(*child, scale, te)),
        EqNode::Fraction {
            num,
            den,
            bar_h,
            gap,
            ..
        } => {
            let n = rescale_node(*num, scale, te);
            let d = rescale_node(*den, scale, te);
            let w = n.width().max(d.width()) + 6.0;
            let h = n.height() + gap * scale + bar_h * scale + gap * scale + d.height();
            EqNode::Fraction {
                num: Box::new(n),
                den: Box::new(d),
                bar_h: (bar_h * scale).max(1.0),
                gap: gap * scale,
                width: w,
                height: h,
            }
        }
        EqNode::Superscript {
            text, style, raise, ..
        } => {
            let next_style = style.with_size((style.size_px * scale).max(8.0));
            let width = te.measure_text(&text, next_style) + 1.0;
            EqNode::Superscript {
                text,
                style: next_style,
                raise: raise * scale,
                width,
                height: (next_style.size_px * 1.25).ceil(),
            }
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Recursive renderer passing shared draw context without heap boxing"
)]
fn render_node(
    node: &EqNode,
    x: f32,
    center_y: f32,
    scale: f32,
    color: Color,
    lit: &[TransformParam],
    palette: &ThemePalette,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    layout: &mut LayoutCache,
    interactive: bool,
) {
    match node {
        EqNode::Text { text, style, .. } => {
            let scaled_style = style.with_size((style.size_px * scale).max(8.0));
            scene.push_text(TextCmd::new(
                text.clone(),
                [x, center_y],
                scaled_style,
                color,
                TextAlign::Left,
                TextBaseline::Middle,
            ));
        }
        EqNode::Row { children, .. } => {
            let mut cx = x;
            for child in children {
                render_node(
                    child,
                    cx,
                    center_y,
                    scale,
                    color,
                    lit,
                    palette,
                    scene,
                    tess,
                    layout,
                    interactive,
                );
                cx += child.width() * scale;
            }
        }
        EqNode::Term {
            param,
            child,
            width,
            height,
        } => {
            let ink = param_color(*param, palette);
            let rect = Rect::new(
                x,
                center_y - 0.5 * height * scale,
                width * scale,
                height * scale,
            );
            if lit.contains(param) {
                tess.fill_round_rect(rect, RADIUS_CARD * scale, tint_alpha(ink, 0.18));
                let underline_h = 2.0 * scale;
                tess.fill_rect(
                    Rect::new(rect.x, rect.bottom() - underline_h, rect.w, underline_h),
                    ink,
                );
                flush_mesh(scene, tess);
            }
            if interactive {
                layout.push_hit(
                    rect,
                    ControlId::EquationTerm(*param),
                    CursorKind::Default,
                    HIT_LAYER_CONTROL,
                );
            }
            render_node(
                child,
                x + 3.0 * scale,
                center_y,
                scale,
                ink,
                lit,
                palette,
                scene,
                tess,
                layout,
                interactive,
            );
        }
        EqNode::Fraction {
            num,
            den,
            bar_h,
            gap,
            width,
            height,
        } => {
            let total_w = width * scale;
            let total_h = height * scale;
            let top = center_y - 0.5 * total_h;
            let num_h = num.height() * scale;
            let gap_s = gap * scale;
            let bar_s = (bar_h * scale).max(1.25);

            let num_x = x + 0.5 * (total_w - num.width() * scale);
            let num_cy = top + 0.5 * num_h;
            render_node(
                num,
                num_x,
                num_cy,
                scale,
                color,
                lit,
                palette,
                scene,
                tess,
                layout,
                interactive,
            );

            let bar_y = top + num_h + gap_s;
            let bar_pad = 3.0 * scale;
            tess.fill_rect(
                Rect::new(
                    x + bar_pad,
                    bar_y,
                    (total_w - 2.0 * bar_pad).max(1.0),
                    bar_s,
                ),
                color,
            );
            flush_mesh(scene, tess);

            let den_x = x + 0.5 * (total_w - den.width() * scale);
            let den_cy = bar_y + bar_s + gap_s + 0.5 * den.height() * scale;
            render_node(
                den,
                den_x,
                den_cy,
                scale,
                color,
                lit,
                palette,
                scene,
                tess,
                layout,
                interactive,
            );
        }
        EqNode::Superscript {
            text, style, raise, ..
        } => {
            let scaled_style = style.with_size((style.size_px * scale).max(8.0));
            scene.push_text(TextCmd::new(
                text.clone(),
                [x + 1.0 * scale, center_y - raise * scale],
                scaled_style,
                color,
                TextAlign::Left,
                TextBaseline::Middle,
            ));
        }
    }
}

/// Renders the live transformed equation inside `rect`, auto-fitting horizontally to `rect.w`.
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless render entry point for desktop and mobile function readouts"
)]
pub fn draw_live_equation(
    rect: Rect,
    func: BaseFunction,
    transform: TransformParams,
    lit: &[TransformParam],
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    layout: &mut LayoutCache,
) {
    let base_size = 28.0_f32;
    let a_term = ((transform.a - 1.0).abs() > 1e-9).then(|| {
        term_node(
            TransformParam::A,
            text_node(format_number(transform.a), math_num(base_size), te),
        )
    });
    let b_term = ((transform.b - 1.0).abs() > 1e-9).then(|| {
        term_node(
            TransformParam::B,
            text_node(format_number(transform.b), math_num(base_size), te),
        )
    });
    let h_term = (transform.h.abs() > 1e-9).then(|| {
        term_node(
            TransformParam::H,
            text_node(signed_term(transform.h, true), math_num(base_size), te),
        )
    });
    let k_term = (transform.k.abs() > 1e-9).then(|| {
        term_node(
            TransformParam::K,
            text_node(signed_term(transform.k, false), math_num(base_size), te),
        )
    });

    let tree = build_equation(func, base_size, a_term, b_term, h_term, k_term, te);
    let pad_x = 4.0;
    let max_w = (rect.w - 2.0 * pad_x).max(20.0);
    let scale = if tree.width() > max_w {
        (max_w / tree.width()).clamp(0.45, 1.0)
    } else {
        1.0
    };
    render_node(
        &tree,
        rect.x + pad_x,
        rect.y + 0.5 * rect.h,
        scale,
        palette.foreground,
        lit,
        palette,
        scene,
        tess,
        layout,
        true,
    );
}

/// Renders the muted general template form (`f(x) = a sin((x − h) / b) + k`) below the live readout.
#[expect(
    clippy::too_many_arguments,
    reason = "Direct stateless render entry point matching FunctionReadout.tsx"
)]
pub fn draw_form_equation(
    rect: Rect,
    func: BaseFunction,
    lit: &[TransformParam],
    palette: &ThemePalette,
    te: &mut TextEngine,
    scene: &mut SceneList,
    tess: &mut FringeTessellator,
    layout: &mut LayoutCache,
) {
    let base_size = 20.0_f32;
    let a_term = Some(term_node(
        TransformParam::A,
        text_node("a", math_var(base_size), te),
    ));
    let b_term = Some(term_node(
        TransformParam::B,
        text_node("b", math_var(base_size), te),
    ));
    let h_term = Some(row_node(vec![
        text_node(format!("{MINUS} "), math_upright(base_size), te),
        term_node(TransformParam::H, text_node("h", math_var(base_size), te)),
    ]));
    let k_term = Some(term_node(
        TransformParam::K,
        row_node(vec![
            text_node("+ ", math_upright(base_size), te),
            text_node("k", math_var(base_size), te),
        ]),
    ));

    let tree = build_equation(func, base_size, a_term, b_term, h_term, k_term, te);
    let pad_x = 4.0;
    let max_w = (rect.w - 2.0 * pad_x).max(20.0);
    let scale = if tree.width() > max_w {
        (max_w / tree.width()).clamp(0.5, 1.0)
    } else {
        1.0
    };
    render_node(
        &tree,
        rect.x + pad_x,
        rect.y + 0.5 * rect.h,
        scale,
        palette.foreground_muted,
        lit,
        palette,
        scene,
        tess,
        layout,
        true,
    );
}
