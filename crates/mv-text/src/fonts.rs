//! Embedded font faces, style descriptors, and explicit fallback routing.

use swash::{CacheKey, FontRef};

/// Embedded bytes for `WorkSans-Variable.ttf` (upright, `wght` 100..900).
const WORK_SANS: &[u8] = include_bytes!("../../../assets/fonts/WorkSans-Variable.ttf");
/// Embedded bytes for `WorkSans-Italic-Variable.ttf` (italic, `wght` 100..900).
const WORK_SANS_ITALIC: &[u8] =
    include_bytes!("../../../assets/fonts/WorkSans-Italic-Variable.ttf");
/// Embedded bytes for `STIXTwoText-Variable.ttf` (upright, `wght` 400..700).
const STIX_TWO_TEXT: &[u8] = include_bytes!("../../../assets/fonts/STIXTwoText-Variable.ttf");
/// Embedded bytes for `STIXTwoText-Italic-Variable.ttf` (italic, `wght` 400..700).
const STIX_TWO_TEXT_ITALIC: &[u8] =
    include_bytes!("../../../assets/fonts/STIXTwoText-Italic-Variable.ttf");
/// Embedded bytes for `STIXTwoMath-Symbols.ttf` (upright, `U+2248` `≈`).
const STIX_TWO_MATH_SYMBOLS: &[u8] =
    include_bytes!("../../../assets/fonts/STIXTwoMath-Symbols.ttf");
/// Embedded bytes for `RobotoMono-Variable.ttf` (upright, `wght` 100..700).
const ROBOTO_MONO: &[u8] = include_bytes!("../../../assets/fonts/RobotoMono-Variable.ttf");
/// Embedded bytes for `RobotoMono-Italic-Variable.ttf` (italic, `wght` 100..700).
const ROBOTO_MONO_ITALIC: &[u8] =
    include_bytes!("../../../assets/fonts/RobotoMono-Italic-Variable.ttf");
/// Embedded bytes for `RobotoMono-Symbols-Variable.ttf` (upright, `U+2248` `≈`).
const ROBOTO_MONO_SYMBOLS: &[u8] =
    include_bytes!("../../../assets/fonts/RobotoMono-Symbols-Variable.ttf");
/// Embedded bytes for `RobotoMono-Italic-Symbols-Variable.ttf` (italic, `U+2248` `≈`).
const ROBOTO_MONO_ITALIC_SYMBOLS: &[u8] =
    include_bytes!("../../../assets/fonts/RobotoMono-Italic-Symbols-Variable.ttf");

/// Code point for the approximation sign `≈`, routed to dedicated symbol fallbacks.
pub const APPROX_CHAR: char = '\u{2248}';

/// Logical font family matching the CSS variables in `math-viz`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontFamily {
    /// UI sans-serif (`Work Sans`).
    #[default]
    Sans,
    /// Mathematical serif (`STIX Two Text` + `STIX Two Math` symbols).
    Math,
    /// Tabular/numeric monospace (`Roboto Mono` + symbol fallbacks).
    Mono,
}

/// Identifier for one of the 9 embedded `.ttf` font faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FaceId {
    /// `WorkSans-Variable.ttf`.
    WorkSans = 0,
    /// `WorkSans-Italic-Variable.ttf`.
    WorkSansItalic = 1,
    /// `STIXTwoText-Variable.ttf`.
    StixTwoText = 2,
    /// `STIXTwoText-Italic-Variable.ttf`.
    StixTwoTextItalic = 3,
    /// `STIXTwoMath-Symbols.ttf`.
    StixTwoMathSymbols = 4,
    /// `RobotoMono-Variable.ttf`.
    RobotoMono = 5,
    /// `RobotoMono-Italic-Variable.ttf`.
    RobotoMonoItalic = 6,
    /// `RobotoMono-Symbols-Variable.ttf`.
    RobotoMonoSymbols = 7,
    /// `RobotoMono-Italic-Symbols-Variable.ttf`.
    RobotoMonoItalicSymbols = 8,
}

impl FaceId {
    /// All 9 embedded font faces in index order.
    pub const ALL: [Self; 9] = [
        Self::WorkSans,
        Self::WorkSansItalic,
        Self::StixTwoText,
        Self::StixTwoTextItalic,
        Self::StixTwoMathSymbols,
        Self::RobotoMono,
        Self::RobotoMonoItalic,
        Self::RobotoMonoSymbols,
        Self::RobotoMonoItalicSymbols,
    ];

    /// Total number of embedded font faces.
    pub const COUNT: usize = Self::ALL.len();

    /// Zero-based index into `FaceId::ALL`.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Raw embedded `.ttf` bytes for this face.
    #[must_use]
    pub const fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::WorkSans => WORK_SANS,
            Self::WorkSansItalic => WORK_SANS_ITALIC,
            Self::StixTwoText => STIX_TWO_TEXT,
            Self::StixTwoTextItalic => STIX_TWO_TEXT_ITALIC,
            Self::StixTwoMathSymbols => STIX_TWO_MATH_SYMBOLS,
            Self::RobotoMono => ROBOTO_MONO,
            Self::RobotoMonoItalic => ROBOTO_MONO_ITALIC,
            Self::RobotoMonoSymbols => ROBOTO_MONO_SYMBOLS,
            Self::RobotoMonoItalicSymbols => ROBOTO_MONO_ITALIC_SYMBOLS,
        }
    }

    /// Human-readable file name of this face.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::WorkSans => "WorkSans-Variable.ttf",
            Self::WorkSansItalic => "WorkSans-Italic-Variable.ttf",
            Self::StixTwoText => "STIXTwoText-Variable.ttf",
            Self::StixTwoTextItalic => "STIXTwoText-Italic-Variable.ttf",
            Self::StixTwoMathSymbols => "STIXTwoMath-Symbols.ttf",
            Self::RobotoMono => "RobotoMono-Variable.ttf",
            Self::RobotoMonoItalic => "RobotoMono-Italic-Variable.ttf",
            Self::RobotoMonoSymbols => "RobotoMono-Symbols-Variable.ttf",
            Self::RobotoMonoItalicSymbols => "RobotoMono-Italic-Symbols-Variable.ttf",
        }
    }

    /// Whether this face is a dedicated `U+2248` symbol fallback font.
    #[must_use]
    pub const fn is_symbol_fallback(self) -> bool {
        matches!(
            self,
            Self::StixTwoMathSymbols | Self::RobotoMonoSymbols | Self::RobotoMonoItalicSymbols
        )
    }

    /// Supported variable weight (`wght`) range `(min, max)` for this face.
    #[must_use]
    pub const fn weight_range(self) -> (f32, f32) {
        match self {
            Self::WorkSans | Self::WorkSansItalic => (100.0, 900.0),
            Self::StixTwoText | Self::StixTwoTextItalic | Self::StixTwoMathSymbols => {
                (400.0, 700.0)
            }
            Self::RobotoMono
            | Self::RobotoMonoItalic
            | Self::RobotoMonoSymbols
            | Self::RobotoMonoItalicSymbols => (100.0, 700.0),
        }
    }

    /// Clamp a requested weight to the axis range supported by this face.
    #[must_use]
    pub fn clamp_weight(self, weight: f32) -> f32 {
        let (min_w, max_w) = self.weight_range();
        if !weight.is_finite() {
            return 400.0;
        }
        weight.clamp(min_w, max_w)
    }
}

/// Complete typographic specification for shaping, measuring, and rasterization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontStyle {
    /// Target font family.
    pub family: FontFamily,
    /// Italic style toggle.
    pub italic: bool,
    /// Variable `wght` axis value (e.g. `400.0`, `600.0`, `700.0`, `800.0`).
    pub weight: f32,
    /// Font size in logical pixels.
    pub size_px: f32,
    /// Enable OpenType `tnum` (tabular lining figures) feature.
    pub tabular_nums: bool,
}

impl Default for FontStyle {
    fn default() -> Self {
        Self::sans(16.0)
    }
}

impl FontStyle {
    /// Create an upright `Work Sans` style at weight `400.0`.
    #[must_use]
    pub const fn sans(size_px: f32) -> Self {
        Self {
            family: FontFamily::Sans,
            italic: false,
            weight: 400.0,
            size_px,
            tabular_nums: false,
        }
    }

    /// Create an upright `STIX Two Text` style at weight `400.0`.
    #[must_use]
    pub const fn math(size_px: f32) -> Self {
        Self {
            family: FontFamily::Math,
            italic: false,
            weight: 400.0,
            size_px,
            tabular_nums: false,
        }
    }

    /// Create an upright `Roboto Mono` style at weight `400.0` with `tnum` enabled.
    #[must_use]
    pub const fn mono(size_px: f32) -> Self {
        Self {
            family: FontFamily::Mono,
            italic: false,
            weight: 400.0,
            size_px,
            tabular_nums: true,
        }
    }

    /// Set italic style.
    #[must_use]
    pub const fn with_italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// Set variable `wght` axis value.
    #[must_use]
    pub const fn with_weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// Set font size in pixels.
    #[must_use]
    pub const fn with_size(mut self, size_px: f32) -> Self {
        self.size_px = size_px;
        self
    }

    /// Toggle OpenType `tnum` feature.
    #[must_use]
    pub const fn with_tabular_nums(mut self, tabular_nums: bool) -> Self {
        self.tabular_nums = tabular_nums;
        self
    }

    /// Sanitized finite non-negative pixel size.
    #[must_use]
    pub fn safe_size_px(self) -> f32 {
        if self.size_px.is_finite() && self.size_px > 0.0 {
            self.size_px
        } else {
            0.0
        }
    }

    /// Sanitized finite weight.
    #[must_use]
    pub fn safe_weight(self) -> f32 {
        if self.weight.is_finite() {
            self.weight.clamp(100.0, 900.0)
        } else {
            400.0
        }
    }

    /// Primary embedded face for this style before fallback routing.
    #[must_use]
    pub const fn primary_face(self) -> FaceId {
        match (self.family, self.italic) {
            (FontFamily::Sans, false) => FaceId::WorkSans,
            (FontFamily::Sans, true) => FaceId::WorkSansItalic,
            (FontFamily::Math, false) => FaceId::StixTwoText,
            (FontFamily::Math, true) => FaceId::StixTwoTextItalic,
            (FontFamily::Mono, false) => FaceId::RobotoMono,
            (FontFamily::Mono, true) => FaceId::RobotoMonoItalic,
        }
    }

    /// Dedicated symbol fallback face for `U+2248` (`≈`).
    #[must_use]
    pub const fn approx_fallback_face(self) -> FaceId {
        match (self.family, self.italic) {
            (FontFamily::Math | FontFamily::Sans, _) => FaceId::StixTwoMathSymbols,
            (FontFamily::Mono, false) => FaceId::RobotoMonoSymbols,
            (FontFamily::Mono, true) => FaceId::RobotoMonoItalicSymbols,
        }
    }
}

/// Cached handle metadata for one embedded font face.
#[derive(Debug, Clone, Copy)]
struct FaceEntry {
    bytes: &'static [u8],
    offset: u32,
    key: CacheKey,
    valid: bool,
}

impl FaceEntry {
    fn from_bytes(bytes: &'static [u8]) -> Self {
        match FontRef::from_index(bytes, 0) {
            Some(font) => Self {
                bytes,
                offset: font.offset,
                key: font.key,
                valid: true,
            },
            None => Self {
                bytes,
                offset: 0,
                key: CacheKey::new(),
                valid: false,
            },
        }
    }

    const fn as_font_ref(self) -> Option<FontRef<'static>> {
        if !self.valid {
            return None;
        }
        Some(FontRef {
            data: self.bytes,
            offset: self.offset,
            key: self.key,
        })
    }
}

/// Pure sans-IO registry of all 9 embedded MathViz fonts with explicit fallback routing.
#[derive(Debug, Clone)]
pub struct FontStack {
    faces: [FaceEntry; FaceId::COUNT],
}

impl Default for FontStack {
    fn default() -> Self {
        Self::new()
    }
}

impl FontStack {
    /// Construct a `FontStack` referencing all 9 embedded `.ttf` fonts.
    #[must_use]
    pub fn new() -> Self {
        Self {
            faces: [
                FaceEntry::from_bytes(WORK_SANS),
                FaceEntry::from_bytes(WORK_SANS_ITALIC),
                FaceEntry::from_bytes(STIX_TWO_TEXT),
                FaceEntry::from_bytes(STIX_TWO_TEXT_ITALIC),
                FaceEntry::from_bytes(STIX_TWO_MATH_SYMBOLS),
                FaceEntry::from_bytes(ROBOTO_MONO),
                FaceEntry::from_bytes(ROBOTO_MONO_ITALIC),
                FaceEntry::from_bytes(ROBOTO_MONO_SYMBOLS),
                FaceEntry::from_bytes(ROBOTO_MONO_ITALIC_SYMBOLS),
            ],
        }
    }

    /// Look up a `swash::FontRef` for the given embedded face.
    #[must_use]
    pub fn font_ref(&self, face: FaceId) -> Option<FontRef<'static>> {
        self.faces
            .get(face.index())
            .copied()
            .and_then(FaceEntry::as_font_ref)
    }

    /// Ordered fallback chain for a character under `style`.
    ///
    /// Routes `U+2248` (`≈`) explicitly to the matching symbol fallback font first.
    #[must_use]
    pub const fn fallback_chain(ch: char, style: FontStyle) -> [FaceId; 9] {
        let primary = style.primary_face();
        if ch == APPROX_CHAR {
            return match (style.family, style.italic) {
                (FontFamily::Math, _) => [
                    FaceId::StixTwoMathSymbols,
                    primary,
                    FaceId::StixTwoText,
                    FaceId::StixTwoTextItalic,
                    FaceId::RobotoMonoSymbols,
                    FaceId::RobotoMonoItalicSymbols,
                    FaceId::WorkSans,
                    FaceId::WorkSansItalic,
                    FaceId::RobotoMono,
                ],
                (FontFamily::Mono, false) => [
                    FaceId::RobotoMonoSymbols,
                    primary,
                    FaceId::RobotoMonoItalicSymbols,
                    FaceId::StixTwoMathSymbols,
                    FaceId::RobotoMonoItalic,
                    FaceId::StixTwoText,
                    FaceId::StixTwoTextItalic,
                    FaceId::WorkSans,
                    FaceId::WorkSansItalic,
                ],
                (FontFamily::Mono, true) => [
                    FaceId::RobotoMonoItalicSymbols,
                    primary,
                    FaceId::RobotoMonoSymbols,
                    FaceId::StixTwoMathSymbols,
                    FaceId::RobotoMono,
                    FaceId::StixTwoTextItalic,
                    FaceId::StixTwoText,
                    FaceId::WorkSansItalic,
                    FaceId::WorkSans,
                ],
                (FontFamily::Sans, false) => [
                    FaceId::WorkSans,
                    FaceId::StixTwoMathSymbols,
                    FaceId::RobotoMonoSymbols,
                    FaceId::WorkSansItalic,
                    FaceId::StixTwoText,
                    FaceId::StixTwoTextItalic,
                    FaceId::RobotoMono,
                    FaceId::RobotoMonoItalic,
                    FaceId::RobotoMonoItalicSymbols,
                ],
                (FontFamily::Sans, true) => [
                    FaceId::WorkSansItalic,
                    FaceId::StixTwoMathSymbols,
                    FaceId::RobotoMonoItalicSymbols,
                    FaceId::WorkSans,
                    FaceId::StixTwoTextItalic,
                    FaceId::StixTwoText,
                    FaceId::RobotoMonoItalic,
                    FaceId::RobotoMono,
                    FaceId::RobotoMonoSymbols,
                ],
            };
        }

        match (style.family, style.italic) {
            (FontFamily::Sans, false) => [
                FaceId::WorkSans,
                FaceId::WorkSansItalic,
                FaceId::StixTwoText,
                FaceId::RobotoMono,
                FaceId::StixTwoTextItalic,
                FaceId::RobotoMonoItalic,
                FaceId::StixTwoMathSymbols,
                FaceId::RobotoMonoSymbols,
                FaceId::RobotoMonoItalicSymbols,
            ],
            (FontFamily::Sans, true) => [
                FaceId::WorkSansItalic,
                FaceId::WorkSans,
                FaceId::StixTwoTextItalic,
                FaceId::RobotoMonoItalic,
                FaceId::StixTwoText,
                FaceId::RobotoMono,
                FaceId::StixTwoMathSymbols,
                FaceId::RobotoMonoItalicSymbols,
                FaceId::RobotoMonoSymbols,
            ],
            (FontFamily::Math, false) => [
                FaceId::StixTwoText,
                FaceId::StixTwoMathSymbols,
                FaceId::StixTwoTextItalic,
                FaceId::WorkSans,
                FaceId::RobotoMono,
                FaceId::WorkSansItalic,
                FaceId::RobotoMonoItalic,
                FaceId::RobotoMonoSymbols,
                FaceId::RobotoMonoItalicSymbols,
            ],
            (FontFamily::Math, true) => [
                FaceId::StixTwoTextItalic,
                FaceId::StixTwoMathSymbols,
                FaceId::StixTwoText,
                FaceId::WorkSansItalic,
                FaceId::RobotoMonoItalic,
                FaceId::WorkSans,
                FaceId::RobotoMono,
                FaceId::RobotoMonoItalicSymbols,
                FaceId::RobotoMonoSymbols,
            ],
            (FontFamily::Mono, false) => [
                FaceId::RobotoMono,
                FaceId::RobotoMonoSymbols,
                FaceId::RobotoMonoItalic,
                FaceId::WorkSans,
                FaceId::StixTwoText,
                FaceId::WorkSansItalic,
                FaceId::StixTwoTextItalic,
                FaceId::StixTwoMathSymbols,
                FaceId::RobotoMonoItalicSymbols,
            ],
            (FontFamily::Mono, true) => [
                FaceId::RobotoMonoItalic,
                FaceId::RobotoMonoItalicSymbols,
                FaceId::RobotoMono,
                FaceId::WorkSansItalic,
                FaceId::StixTwoTextItalic,
                FaceId::WorkSans,
                FaceId::StixTwoText,
                FaceId::StixTwoMathSymbols,
                FaceId::RobotoMonoSymbols,
            ],
        }
    }

    /// Resolve a character to the first embedded face containing a non-zero glyph ID.
    ///
    /// Returns `None` if no embedded font contains the glyph.
    #[must_use]
    pub fn resolve_glyph(&self, ch: char, style: FontStyle) -> Option<(FaceId, u16)> {
        let chain = Self::fallback_chain(ch, style);
        for face in chain {
            if let Some(font) = self.font_ref(face) {
                let glyph_id = font.charmap().map(ch);
                if glyph_id != 0 {
                    return Some((face, glyph_id));
                }
            }
        }
        None
    }

    /// Check whether a single face directly maps `ch` to a non-zero glyph ID.
    #[must_use]
    pub fn face_glyph_id(&self, face: FaceId, ch: char) -> u16 {
        self.font_ref(face).map_or(0, |font| font.charmap().map(ch))
    }

    /// Return `true` if every character in `text` resolves to a non-zero glyph ID.
    #[must_use]
    pub fn covers_all(&self, text: &str, style: FontStyle) -> bool {
        text.chars()
            .all(|ch| self.resolve_glyph(ch, style).is_some())
    }
}
