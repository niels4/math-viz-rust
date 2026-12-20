//! Number formatting, parsing, quantization, and scientific-notation decomposition.

use crate::grid::VisibleRange;

/// Unicode minus sign (`U+2212`).
pub const MINUS: char = '−';

/// Unicode approximately-equal sign (`U+2248`).
pub const APPROX: char = '≈';

/// Quantization step for displayed point coordinates.
pub const QUANTUM: f64 = 0.01;

/// Threshold above which `number_parts` switches to scientific notation.
pub const SCI_THRESHOLD: f64 = 1e5;

/// Tolerance below which a rounded value is considered exact.
pub const EXACT_EPS: f64 = 1e-9;

/// Formats a floating-point number to 2 decimal places using Unicode `−` (`U+2212`).
///
/// Negative zero and values rounding to `0.00` always format as `"0.00"` (never `"−0.00"`).
#[must_use]
pub fn format_number(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_owned();
    }
    if v.is_infinite() {
        return if v.is_sign_negative() {
            format!("{MINUS}Infinity")
        } else {
            "Infinity".to_owned()
        };
    }
    let digits = if v.abs() < 1e10 {
        // Round ties half-away-from-zero to match JS `Math.abs(v).toFixed(2)` and `quantize`.
        let cents = clean_precision12(v.abs() / QUANTUM).round();
        format!("{:.2}", cents * QUANTUM)
    } else {
        format!("{:.2}", v.abs())
    };
    if v < 0.0 && digits != "0.00" {
        format!("{MINUS}{digits}")
    } else {
        digits
    }
}

/// Formats a signed change value, prefixing `+` for positive non-zero displays.
#[must_use]
pub fn format_change(v: f64) -> String {
    let text = format_number(v);
    if v > 0.0 && text != "0.00" {
        format!("+{text}")
    } else {
        text
    }
}

/// Formats `n` with `precision` decimal places.
#[must_use]
pub fn format_fixed(precision: usize, n: f64) -> String {
    format!("{n:.precision$}")
}

/// Parses a finite number from text, accepting ASCII `-` and Unicode `−` (`U+2212`)
/// as well as scientific notation (e.g. `1.5e-3`, `−2E4`).
#[must_use]
pub fn parse_number(text: &str) -> Option<f64> {
    let normalized = text.trim().replace(MINUS, "-");
    if !is_valid_number_syntax(&normalized) {
        return None;
    }
    let n = normalized.parse::<f64>().ok()?;
    n.is_finite().then_some(n)
}

/// Parses a finite non-zero number (used for scale parameters `a` and `b`).
#[must_use]
pub fn parse_nonzero_number(text: &str) -> Option<f64> {
    let n = parse_number(text)?;
    (n != 0.0).then_some(n)
}

/// Matches `/^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i` without regex dependencies.
fn is_valid_number_syntax(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;

    if let Some(b) = bytes.get(i)
        && matches!(b, b'+' | b'-')
    {
        i += 1;
    }

    let mut int_digits = 0usize;
    while let Some(b) = bytes.get(i)
        && b.is_ascii_digit()
    {
        int_digits += 1;
        i += 1;
    }

    let mut frac_digits = 0usize;
    if let Some(b'.') = bytes.get(i) {
        i += 1;
        while let Some(b) = bytes.get(i)
            && b.is_ascii_digit()
        {
            frac_digits += 1;
            i += 1;
        }
    }

    if int_digits == 0 && frac_digits == 0 {
        return false;
    }

    if let Some(b) = bytes.get(i)
        && matches!(b, b'e' | b'E')
    {
        i += 1;
        if let Some(sb) = bytes.get(i)
            && matches!(sb, b'+' | b'-')
        {
            i += 1;
        }
        let mut exp_digits = 0usize;
        while let Some(eb) = bytes.get(i)
            && eb.is_ascii_digit()
        {
            exp_digits += 1;
            i += 1;
        }
        if exp_digits == 0 {
            return false;
        }
    }

    i == bytes.len()
}

/// Rounds `v` to the nearest `QUANTUM` (`0.01`), normalizing `-0.0` to `0.0`.
#[must_use]
pub fn quantize(v: f64) -> f64 {
    if !v.is_finite() {
        return v;
    }
    let sign = if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        return 0.0;
    };
    let scaled = clean_precision12(v.abs() / QUANTUM);
    let q = sign * scaled.round() * QUANTUM;
    if q == 0.0 { 0.0 } else { clean_precision12(q) }
}

/// Equivalent of JavaScript `Number(n.toPrecision(12))`.
#[must_use]
pub(crate) fn clean_precision12(n: f64) -> f64 {
    if n == 0.0 || !n.is_finite() {
        return if n == 0.0 { 0.0 } else { n };
    }
    let s = format!("{n:.11e}");
    let parsed = s.parse::<f64>().unwrap_or(n);
    if parsed == 0.0 { 0.0 } else { parsed }
}

/// Structured number representation for `PointReadout` and coordinate pills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberParts {
    /// Fixed-point display with 2 decimals.
    Fixed { text: String, exact: bool },
    /// Scientific notation display (`mantissa × 10^exponent`).
    Sci {
        mantissa: String,
        exponent: String,
        exact: bool,
    },
}

/// Breaks a number into fixed or scientific display parts and an `exact` flag.
///
/// Switches to scientific notation when `|quantize(v)| >= 1e5`.
/// `exact` is `true` when `|v - displayed| < 1e-9`.
#[must_use]
pub fn number_parts(v: f64) -> NumberParts {
    if !v.is_finite() {
        return NumberParts::Fixed {
            text: format_number(v),
            exact: false,
        };
    }
    let rounded = quantize(v);
    if rounded.abs() < SCI_THRESHOLD {
        return NumberParts::Fixed {
            text: format_number(v),
            exact: (v - rounded).abs() < EXACT_EPS,
        };
    }
    let sci = format!("{v:.2e}");
    let (raw_mantissa, raw_exponent) = sci.split_once('e').unwrap_or(("0.00", "0"));
    let mantissa = raw_mantissa
        .strip_prefix('-')
        .map_or_else(|| raw_mantissa.to_owned(), |rest| format!("{MINUS}{rest}"));
    let exponent = raw_exponent
        .strip_prefix('-')
        .map_or_else(|| raw_exponent.to_owned(), |rest| format!("{MINUS}{rest}"));
    let exact = sci
        .parse::<f64>()
        .is_ok_and(|parsed| (v - parsed).abs() < EXACT_EPS);
    NumberParts::Sci {
        mantissa,
        exponent,
        exact,
    }
}

/// Maximum character widths reserved for X and Y readout slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadoutSlots {
    pub x: usize,
    pub y: usize,
}

/// Computes reserved readout character widths for a visible plane range.
#[must_use]
pub fn readout_slots(range: Option<VisibleRange>) -> Option<ReadoutSlots> {
    range.map(|r| ReadoutSlots {
        x: format_number(r.min_x)
            .chars()
            .count()
            .max(format_number(r.max_x).chars().count()),
        y: format_number(r.min_y)
            .chars()
            .count()
            .max(format_number(r.max_y).chars().count()),
    })
}
