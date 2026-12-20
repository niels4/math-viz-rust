//! Pure sans-IO OKLCH color math, all six MathViz themes, layout tokens, and vector icons.

pub mod color;
pub mod icons;
pub mod palette;
pub mod tokens;

pub use color::{Color, ColorP3, Oklch, color_mix_oklch};
pub use icons::{
    ALL_ICONS, IconDef, IconId, IconPrimitive, LineCap, LineJoin, PaintMode, PathCommand, Point2,
    StrokeStyle,
};
pub use palette::{
    ALL_THEMES, AppearanceMode, DARK_THEMES, LIGHT_THEMES, SystemScheme, TOKENS_ARCTIC_ICE,
    TOKENS_CLEAN_TEAL, TOKENS_EDUCATIONAL_WARM, TOKENS_ELECTRIC_CYAN, TOKENS_MIDNIGHT_VIOLET,
    TOKENS_SAGE_EDITORIAL, ThemeId, ThemePalette, ThemePreferences, ThemeTokens,
};
pub use tokens::*;
