//! All six MathViz themes, appearance preferences, and resolved semantic palettes.

use crate::color::{Color, Oklch, color_mix_oklch};
use crate::tokens::SHADOW_ALPHA_LIGHT;

/// OS color scheme reported by the platform (`SDL_GetSystemTheme`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SystemScheme {
    /// Dark OS appearance.
    #[default]
    Dark,
    /// Light OS appearance.
    Light,
}

/// User appearance selection in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppearanceMode {
    /// Follow `SystemScheme`.
    #[default]
    System,
    /// Always use the selected dark theme.
    Dark,
    /// Always use the selected light theme.
    Light,
}

/// Identifier for each of the six built-in MathViz themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ThemeId {
    /// Default dark theme (`arctic-ice`).
    #[default]
    ArcticIce,
    /// Dark cyan/orange theme (`electric-cyan`).
    ElectricCyan,
    /// Dark violet/pink theme (`midnight-violet`).
    MidnightViolet,
    /// Default light theme (`educational-warm`).
    EducationalWarm,
    /// Light teal/amber theme (`clean-teal`).
    CleanTeal,
    /// Light editorial green theme (`sage-editorial`).
    SageEditorial,
}

/// All dark themes in SettingsMenu display order.
pub const DARK_THEMES: [ThemeId; 3] = [
    ThemeId::ArcticIce,
    ThemeId::ElectricCyan,
    ThemeId::MidnightViolet,
];

/// All light themes in SettingsMenu display order.
pub const LIGHT_THEMES: [ThemeId; 3] = [
    ThemeId::EducationalWarm,
    ThemeId::CleanTeal,
    ThemeId::SageEditorial,
];

/// All six themes in canonical order (dark first, then light).
pub const ALL_THEMES: [ThemeId; 6] = [
    ThemeId::ArcticIce,
    ThemeId::ElectricCyan,
    ThemeId::MidnightViolet,
    ThemeId::EducationalWarm,
    ThemeId::CleanTeal,
    ThemeId::SageEditorial,
];

impl ThemeId {
    /// Stable kebab-case slug matching `math-viz`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::ArcticIce => "arctic-ice",
            Self::ElectricCyan => "electric-cyan",
            Self::MidnightViolet => "midnight-violet",
            Self::EducationalWarm => "educational-warm",
            Self::CleanTeal => "clean-teal",
            Self::SageEditorial => "sage-editorial",
        }
    }

    /// Human-readable display name matching `slugToLabel(slug)`.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::ArcticIce => "Arctic Ice",
            Self::ElectricCyan => "Electric Cyan",
            Self::MidnightViolet => "Midnight Violet",
            Self::EducationalWarm => "Educational Warm",
            Self::CleanTeal => "Clean Teal",
            Self::SageEditorial => "Sage Editorial",
        }
    }

    /// Looks up a theme by its kebab-case slug.
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "arctic-ice" => Some(Self::ArcticIce),
            "electric-cyan" => Some(Self::ElectricCyan),
            "midnight-violet" => Some(Self::MidnightViolet),
            "educational-warm" => Some(Self::EducationalWarm),
            "clean-teal" => Some(Self::CleanTeal),
            "sage-editorial" => Some(Self::SageEditorial),
            _ => None,
        }
    }

    /// Returns `true` for dark themes.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(
            self,
            Self::ArcticIce | Self::ElectricCyan | Self::MidnightViolet
        )
    }

    /// Returns `true` for light themes.
    #[must_use]
    pub const fn is_light(self) -> bool {
        !self.is_dark()
    }

    /// Returns this theme's polarity (`Dark` or `Light`).
    #[must_use]
    pub const fn polarity(self) -> SystemScheme {
        if self.is_dark() {
            SystemScheme::Dark
        } else {
            SystemScheme::Light
        }
    }

    /// Returns the raw OKLCH token definitions for this theme.
    #[must_use]
    pub const fn tokens(self) -> &'static ThemeTokens {
        match self {
            Self::ArcticIce => &TOKENS_ARCTIC_ICE,
            Self::ElectricCyan => &TOKENS_ELECTRIC_CYAN,
            Self::MidnightViolet => &TOKENS_MIDNIGHT_VIOLET,
            Self::EducationalWarm => &TOKENS_EDUCATIONAL_WARM,
            Self::CleanTeal => &TOKENS_CLEAN_TEAL,
            Self::SageEditorial => &TOKENS_SAGE_EDITORIAL,
        }
    }

    /// Resolves this theme's OKLCH tokens into gamut-mapped sRGB colors.
    #[must_use]
    pub fn palette(self) -> ThemePalette {
        ThemePalette::from_tokens(self, self.tokens())
    }
}

/// Persisted theme preferences mirroring `selectedLightDarkAtom`, `selectedDarkThemeAtom`,
/// and `selectedLightThemeAtom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThemePreferences {
    /// Appearance mode (`System`, `Dark`, or `Light`).
    pub appearance: AppearanceMode,
    /// Selected dark theme (must be dark; defaults to `ArcticIce`).
    pub dark_theme: ThemeId,
    /// Selected light theme (must be light; defaults to `EducationalWarm`).
    pub light_theme: ThemeId,
}

impl Default for ThemePreferences {
    fn default() -> Self {
        Self {
            appearance: AppearanceMode::System,
            dark_theme: ThemeId::ArcticIce,
            light_theme: ThemeId::EducationalWarm,
        }
    }
}

impl ThemePreferences {
    /// Returns the effective color scheme given the OS `system_scheme`.
    #[must_use]
    pub const fn resolved_scheme(self, system_scheme: SystemScheme) -> SystemScheme {
        match self.appearance {
            AppearanceMode::System => system_scheme,
            AppearanceMode::Dark => SystemScheme::Dark,
            AppearanceMode::Light => SystemScheme::Light,
        }
    }

    /// Resolves the active `ThemeId` given the OS `system_scheme`.
    #[must_use]
    pub const fn resolve(self, system_scheme: SystemScheme) -> ThemeId {
        match self.resolved_scheme(system_scheme) {
            SystemScheme::Dark => self.dark_theme,
            SystemScheme::Light => self.light_theme,
        }
    }

    /// Updates `appearance` and returns the new preferences.
    #[must_use]
    pub const fn with_appearance(self, appearance: AppearanceMode) -> Self {
        Self { appearance, ..self }
    }

    /// Updates `dark_theme` only if `theme.is_dark()`.
    #[must_use]
    pub const fn with_dark_theme(self, theme: ThemeId) -> Self {
        if theme.is_dark() {
            Self {
                dark_theme: theme,
                ..self
            }
        } else {
            self
        }
    }

    /// Updates `light_theme` only if `theme.is_light()`.
    #[must_use]
    pub const fn with_light_theme(self, theme: ThemeId) -> Self {
        if theme.is_light() {
            Self {
                light_theme: theme,
                ..self
            }
        } else {
            self
        }
    }

    /// Sets the selected theme for its matching polarity slot, matching `useAppTheme.setThemeSlug`.
    pub const fn set_theme(&mut self, theme: ThemeId, system_scheme: SystemScheme) {
        match self.resolved_scheme(system_scheme) {
            SystemScheme::Dark if theme.is_dark() => self.dark_theme = theme,
            SystemScheme::Light if theme.is_light() => self.light_theme = theme,
            _ => {}
        }
    }
}

/// Raw OKLCH tokens matching `mathviz_*.module.css`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeTokens {
    pub background: Oklch,
    pub background_muted: Oklch,
    pub card: Oklch,
    pub foreground: Oklch,
    pub foreground_muted: Oklch,
    pub primary: Oklch,
    pub primary_foreground: Oklch,
    pub secondary: Oklch,
    pub secondary_foreground: Oklch,
    pub border: Oklch,
    pub accent: Oklch,
    pub accent_foreground: Oklch,
    pub success: Oklch,
    pub warning: Oklch,
    pub destructive: Oklch,
    pub chart_grid: Oklch,
    pub chart_line: Oklch,
    pub chart_accent: Oklch,
    pub chart_glow: Oklch,
    pub ordinal_01: Oklch,
    pub ordinal_02: Oklch,
    pub ordinal_03: Oklch,
    pub ordinal_04: Oklch,
    pub ordinal_05: Oklch,
    pub ordinal_06: Oklch,
    pub ordinal_07: Oklch,
    pub ordinal_08: Oklch,
    pub ordinal_09: Oklch,
    pub ordinal_10: Oklch,
    pub ordinal_11: Oklch,
    pub ordinal_12: Oklch,
}

/// Resolved gamut-mapped sRGB palette for a theme, including derived semantic tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePalette {
    /// Theme identifier.
    pub id: ThemeId,
    /// `true` for dark themes, `false` for light themes.
    pub is_dark: bool,
    pub background: Color,
    pub background_muted: Color,
    pub card: Color,
    /// Derived card section surface (`color-mix(foreground 10%, background_muted)` on dark, `card` on light).
    pub section: Color,
    pub foreground: Color,
    pub foreground_muted: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub secondary: Color,
    pub secondary_foreground: Color,
    pub border: Color,
    pub accent: Color,
    pub accent_foreground: Color,
    pub success: Color,
    pub warning: Color,
    pub destructive: Color,
    pub chart_grid: Color,
    /// Derived major gridline (`color-mix(foreground_muted 35%, chart_grid)`).
    pub chart_grid_major: Color,
    /// Derived coordinate axis (`color-mix(foreground_muted 75%, background)`).
    pub chart_axis: Color,
    pub chart_line: Color,
    pub chart_accent: Color,
    pub chart_glow: Color,
    /// Drop shadow color (`TRANSPARENT` on dark themes, `foreground @ 0.12` on light themes).
    pub shadow_color: Color,
    pub ordinal_01: Color,
    pub ordinal_02: Color,
    pub ordinal_03: Color,
    pub ordinal_04: Color,
    pub ordinal_05: Color,
    pub ordinal_06: Color,
    pub ordinal_07: Color,
    pub ordinal_08: Color,
    pub ordinal_09: Color,
    pub ordinal_10: Color,
    pub ordinal_11: Color,
    pub ordinal_12: Color,
    /// Semantic alias for vertical scale parameter `a` (`ordinal_03`).
    pub param_a: Color,
    /// Semantic alias for vertical shift parameter `k` (`ordinal_07`).
    pub param_k: Color,
    /// Semantic alias for horizontal scale parameter `b` (`ordinal_06`).
    pub param_b: Color,
    /// Semantic alias for horizontal shift parameter `h` (`ordinal_08`).
    pub param_h: Color,
    /// Semantic alias for point marker `P` (`ordinal_05`).
    pub p_ink: Color,
    /// Semantic alias for point marker `Q` (`ordinal_02`).
    pub q_ink: Color,
}

impl ThemePalette {
    /// Builds a resolved palette from raw OKLCH tokens using exact CSS Color 4 gamut mapping.
    #[must_use]
    pub fn from_tokens(id: ThemeId, t: &ThemeTokens) -> Self {
        let is_dark = id.is_dark();
        let foreground = t.foreground.to_srgb();
        let card = t.card.to_srgb();

        let section = if is_dark {
            color_mix_oklch(t.foreground, 0.10, t.background_muted).to_srgb()
        } else {
            card
        };
        let chart_axis = color_mix_oklch(t.foreground_muted, 0.75, t.background).to_srgb();
        let chart_grid_major = color_mix_oklch(t.foreground_muted, 0.35, t.chart_grid).to_srgb();
        let shadow_color = if is_dark {
            Color::TRANSPARENT
        } else {
            foreground.with_alpha(SHADOW_ALPHA_LIGHT)
        };

        let ordinal_02 = t.ordinal_02.to_srgb();
        let ordinal_03 = t.ordinal_03.to_srgb();
        let ordinal_05 = t.ordinal_05.to_srgb();
        let ordinal_06 = t.ordinal_06.to_srgb();
        let ordinal_07 = t.ordinal_07.to_srgb();
        let ordinal_08 = t.ordinal_08.to_srgb();

        Self {
            id,
            is_dark,
            background: t.background.to_srgb(),
            background_muted: t.background_muted.to_srgb(),
            card,
            section,
            foreground,
            foreground_muted: t.foreground_muted.to_srgb(),
            primary: t.primary.to_srgb(),
            primary_foreground: t.primary_foreground.to_srgb(),
            secondary: t.secondary.to_srgb(),
            secondary_foreground: t.secondary_foreground.to_srgb(),
            border: t.border.to_srgb(),
            accent: t.accent.to_srgb(),
            accent_foreground: t.accent_foreground.to_srgb(),
            success: t.success.to_srgb(),
            warning: t.warning.to_srgb(),
            destructive: t.destructive.to_srgb(),
            chart_grid: t.chart_grid.to_srgb(),
            chart_grid_major,
            chart_axis,
            chart_line: t.chart_line.to_srgb(),
            chart_accent: t.chart_accent.to_srgb(),
            chart_glow: t.chart_glow.to_srgb(),
            shadow_color,
            ordinal_01: t.ordinal_01.to_srgb(),
            ordinal_02,
            ordinal_03,
            ordinal_04: t.ordinal_04.to_srgb(),
            ordinal_05,
            ordinal_06,
            ordinal_07,
            ordinal_08,
            ordinal_09: t.ordinal_09.to_srgb(),
            ordinal_10: t.ordinal_10.to_srgb(),
            ordinal_11: t.ordinal_11.to_srgb(),
            ordinal_12: t.ordinal_12.to_srgb(),
            param_a: ordinal_03,
            param_k: ordinal_07,
            param_b: ordinal_06,
            param_h: ordinal_08,
            p_ink: ordinal_05,
            q_ink: ordinal_02,
        }
    }
}

const fn c(l: f32, ch: f32, h: f32) -> Oklch {
    Oklch::opaque(l, ch, h)
}

const fn ca(l: f32, ch: f32, h: f32, a: f32) -> Oklch {
    Oklch::new(l, ch, h, a)
}

/// Exact tokens for `arctic-ice` (dark, default).
pub const TOKENS_ARCTIC_ICE: ThemeTokens = ThemeTokens {
    background: c(0.155, 0.0147, 242.71),
    background_muted: c(0.2086, 0.0208, 245.84),
    card: c(0.2301, 0.0203, 245.67),
    foreground: c(0.9724, 0.0053, 197.07),
    foreground_muted: c(0.717, 0.0246, 213.67),
    primary: c(0.7472, 0.0924, 166.32),
    primary_foreground: c(0.1307, 0.0129, 241.44),
    secondary: c(0.34, 0.05, 242.0),
    secondary_foreground: c(0.9514, 0.0096, 197.0),
    border: c(0.2885, 0.0208, 248.55),
    accent: c(0.8532, 0.0589, 177.1),
    accent_foreground: c(0.1307, 0.0129, 241.44),
    success: c(0.7729, 0.1535, 163.22),
    warning: c(0.8369, 0.1644, 84.43),
    destructive: c(0.7106, 0.1661, 22.22),
    chart_grid: c(0.2885, 0.0208, 248.55),
    chart_line: c(0.7472, 0.0924, 166.32),
    chart_accent: c(0.8532, 0.0589, 177.1),
    chart_glow: ca(0.7472, 0.0924, 166.32, 0.4),
    ordinal_01: c(0.7472, 0.0924, 166.32),
    ordinal_02: c(0.8276, 0.1013, 230.32),
    ordinal_03: c(0.8291, 0.1185, 41.18),
    ordinal_04: c(0.8532, 0.0589, 177.1),
    ordinal_05: c(0.8228, 0.1095, 346.02),
    ordinal_06: c(0.8112, 0.1013, 293.57),
    ordinal_07: c(0.879, 0.1534, 91.61),
    ordinal_08: c(0.711, 0.0835, 250.44),
    ordinal_09: c(0.8549, 0.1251, 181.07),
    ordinal_10: c(0.8712, 0.1363, 154.45),
    ordinal_11: c(0.833, 0.1322, 321.43),
    ordinal_12: c(0.9842, 0.0034, 247.86),
};

/// Exact tokens for `electric-cyan` (dark).
pub const TOKENS_ELECTRIC_CYAN: ThemeTokens = ThemeTokens {
    background: c(0.137, 0.02, 228.74),
    background_muted: c(0.1817, 0.0213, 224.39),
    card: c(0.2073, 0.0257, 228.29),
    foreground: c(0.9753, 0.0206, 211.76),
    foreground_muted: c(0.7083, 0.0317, 220.75),
    primary: c(0.8442, 0.1457, 209.29),
    primary_foreground: c(0.2481, 0.0422, 216.06),
    secondary: c(0.3242, 0.049, 216.41),
    secondary_foreground: c(0.9483, 0.042, 213.24),
    border: c(0.3396, 0.0423, 220.01),
    accent: c(0.7487, 0.173, 53.99),
    accent_foreground: c(0.2187, 0.0475, 59.25),
    success: c(0.7729, 0.1535, 163.22),
    warning: c(0.8537, 0.1572, 84.13),
    destructive: c(0.7045, 0.1885, 17.64),
    chart_grid: c(0.3396, 0.0423, 220.01),
    chart_line: c(0.8442, 0.1457, 209.29),
    chart_accent: c(0.7487, 0.173, 53.99),
    chart_glow: ca(0.8442, 0.1457, 209.29, 0.4),
    ordinal_01: c(0.8442, 0.1457, 209.29),
    ordinal_02: c(0.7487, 0.173, 53.99),
    ordinal_03: c(0.6816, 0.2415, 353.18),
    ordinal_04: c(0.8493, 0.2073, 128.85),
    ordinal_05: c(0.6056, 0.2189, 292.72),
    ordinal_06: c(0.7729, 0.1535, 163.22),
    ordinal_07: c(0.8788, 0.1628, 91.08),
    ordinal_08: c(0.6623, 0.1786, 264.64),
    ordinal_09: c(0.7116, 0.1812, 22.84),
    ordinal_10: c(0.7845, 0.1325, 181.91),
    ordinal_11: c(0.7477, 0.207, 322.16),
    ordinal_12: c(0.9683, 0.0069, 247.9),
};

/// Exact tokens for `midnight-violet` (dark).
pub const TOKENS_MIDNIGHT_VIOLET: ThemeTokens = ThemeTokens {
    background: c(0.1566, 0.0759, 270.51),
    background_muted: c(0.1663, 0.0262, 269.37),
    card: c(0.2489, 0.0695, 274.42),
    foreground: c(0.96, 0.019, 276.35),
    foreground_muted: c(0.7166, 0.0559, 276.73),
    primary: c(0.6056, 0.2189, 292.72),
    primary_foreground: c(0.1718, 0.0688, 284.78),
    secondary: c(0.2778, 0.1093, 283.05),
    secondary_foreground: c(0.9383, 0.0299, 279.62),
    border: c(0.3327, 0.0827, 274.63),
    accent: c(0.664, 0.2355, 338.51),
    accent_foreground: c(0.1755, 0.0472, 342.88),
    success: c(0.7729, 0.1535, 163.22),
    warning: c(0.8369, 0.1644, 84.43),
    destructive: c(0.7192, 0.169, 13.43),
    chart_grid: c(0.3327, 0.0827, 274.63),
    chart_line: c(0.6056, 0.2189, 292.72),
    chart_accent: c(0.664, 0.2355, 338.51),
    chart_glow: ca(0.6056, 0.2189, 292.72, 0.4),
    ordinal_01: c(0.6056, 0.2189, 292.72),
    ordinal_02: c(0.664, 0.2355, 338.51),
    ordinal_03: c(0.7487, 0.173, 53.99),
    ordinal_04: c(0.8131, 0.165, 75.04),
    ordinal_05: c(0.8442, 0.1457, 209.29),
    ordinal_06: c(0.7729, 0.1535, 163.22),
    ordinal_07: c(0.908, 0.1757, 98.54),
    ordinal_08: c(0.7137, 0.1434, 254.62),
    ordinal_09: c(0.7116, 0.1812, 22.84),
    ordinal_10: c(0.7845, 0.1325, 181.91),
    ordinal_11: c(0.9683, 0.0069, 247.9),
    ordinal_12: c(0.8493, 0.2073, 128.85),
};

/// Exact tokens for `educational-warm` (light, default).
pub const TOKENS_EDUCATIONAL_WARM: ThemeTokens = ThemeTokens {
    background: c(0.9945, 0.0057, 84.57),
    background_muted: c(0.9693, 0.0209, 72.15),
    card: c(1.0, 0.0, 0.0),
    foreground: c(0.287, 0.0419, 281.49),
    foreground_muted: c(0.4891, 0.0274, 277.44),
    primary: c(0.5106, 0.195, 276.97),
    primary_foreground: c(1.0, 0.0, 0.0),
    secondary: c(0.939, 0.0163, 278.5),
    secondary_foreground: c(0.287, 0.0419, 281.49),
    border: c(0.9095, 0.0236, 82.12),
    accent: c(0.7049, 0.1867, 47.6),
    accent_foreground: c(0.3239, 0.06, 47.6),
    success: c(0.6002, 0.1038, 184.7),
    warning: c(0.6658, 0.1574, 58.32),
    destructive: c(0.5771, 0.18, 27.33),
    chart_grid: c(0.9095, 0.0236, 82.12),
    chart_line: c(0.5106, 0.195, 276.97),
    chart_accent: c(0.7049, 0.1867, 47.6),
    chart_glow: ca(0.5106, 0.195, 276.97, 0.4),
    ordinal_01: c(0.5106, 0.2301, 276.97),
    ordinal_02: c(0.5198, 0.0936, 223.13),
    ordinal_03: c(0.5672, 0.2039, 354.25),
    ordinal_04: c(0.5771, 0.2152, 27.33),
    ordinal_05: c(0.5538, 0.1207, 66.44),
    ordinal_06: c(0.518, 0.2258, 323.95),
    ordinal_07: c(0.5322, 0.1405, 131.59),
    ordinal_08: c(0.4165, 0.1285, 272.19),
    ordinal_09: c(0.6002, 0.1038, 184.7),
    ordinal_10: c(0.5273, 0.1371, 150.07),
    ordinal_11: c(0.7049, 0.1867, 47.6),
    ordinal_12: c(0.5413, 0.2466, 293.01),
};

/// Exact tokens for `clean-teal` (light).
pub const TOKENS_CLEAN_TEAL: ThemeTokens = ThemeTokens {
    background: c(0.992, 0.0034, 67.78),
    background_muted: c(0.9478, 0.008, 73.74),
    card: c(1.0, 0.0, 0.0),
    foreground: c(0.2681, 0.0299, 209.98),
    foreground_muted: c(0.5283, 0.0245, 218.88),
    primary: c(0.5262, 0.0935, 178.34),
    primary_foreground: c(1.0, 0.0, 0.0),
    secondary: c(0.941, 0.0153, 171.04),
    secondary_foreground: c(0.3846, 0.0605, 182.1),
    border: c(0.9009, 0.0133, 71.32),
    accent: c(0.7001, 0.1508, 68.7),
    accent_foreground: c(0.2226, 0.0327, 85.74),
    success: c(0.5273, 0.1371, 150.07),
    warning: c(0.5553, 0.1455, 49.0),
    destructive: c(0.5771, 0.2152, 27.33),
    chart_grid: c(0.9009, 0.0133, 71.32),
    chart_line: c(0.5262, 0.0935, 178.34),
    chart_accent: c(0.7001, 0.1508, 68.7),
    chart_glow: ca(0.5262, 0.0935, 178.34, 0.4),
    ordinal_01: c(0.5262, 0.0935, 178.34),
    ordinal_02: c(0.5771, 0.2152, 27.33),
    ordinal_03: c(0.5431, 0.1898, 337.99),
    ordinal_04: c(0.7001, 0.1508, 68.7),
    ordinal_05: c(0.5876, 0.1389, 241.97),
    ordinal_06: c(0.5575, 0.2525, 302.32),
    ordinal_07: c(0.5138, 0.1368, 100.22),
    ordinal_08: c(0.4882, 0.2172, 264.38),
    ordinal_09: c(0.5916, 0.218, 0.58),
    ordinal_10: c(0.6482, 0.1754, 131.68),
    ordinal_11: c(0.6461, 0.1943, 41.12),
    ordinal_12: c(0.5106, 0.2301, 276.97),
};

/// Exact tokens for `sage-editorial` (light).
pub const TOKENS_SAGE_EDITORIAL: ThemeTokens = ThemeTokens {
    background: c(0.9813, 0.004, 106.47),
    background_muted: c(0.9502, 0.0054, 117.93),
    card: c(0.9943, 0.0028, 84.56),
    foreground: c(0.2408, 0.0119, 145.19),
    foreground_muted: c(0.4996, 0.0179, 145.3),
    primary: c(0.4352, 0.0769, 149.96),
    primary_foreground: c(0.9813, 0.004, 106.47),
    secondary: c(0.9102, 0.0177, 131.88),
    secondary_foreground: c(0.2408, 0.0119, 145.19),
    border: c(0.8683, 0.0042, 121.57),
    accent: c(0.5655, 0.1453, 44.65),
    accent_foreground: c(0.9943, 0.0028, 84.56),
    success: c(0.5266, 0.1168, 149.47),
    warning: c(0.5446, 0.1159, 70.23),
    destructive: c(0.5013, 0.1783, 28.7),
    chart_grid: c(0.8683, 0.0042, 121.57),
    chart_line: c(0.4352, 0.0769, 149.96),
    chart_accent: c(0.5655, 0.1453, 44.65),
    chart_glow: ca(0.4352, 0.0769, 149.96, 0.4),
    ordinal_01: c(0.4352, 0.0769, 149.96),
    ordinal_02: c(0.5655, 0.1453, 44.65),
    ordinal_03: c(0.5222, 0.1809, 359.51),
    ordinal_04: c(0.5538, 0.1207, 66.44),
    ordinal_05: c(0.5109, 0.0861, 186.39),
    ordinal_06: c(0.4244, 0.1809, 265.64),
    ordinal_07: c(0.4383, 0.1078, 61.05),
    ordinal_08: c(0.5299, 0.2222, 306.49),
    ordinal_09: c(0.45, 0.0771, 224.28),
    ordinal_10: c(0.5143, 0.1978, 16.93),
    ordinal_11: c(0.5322, 0.1405, 131.59),
    ordinal_12: c(0.4455, 0.0374, 257.28),
};
