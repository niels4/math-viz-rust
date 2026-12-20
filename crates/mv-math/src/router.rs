//! URL hash and query-parameter router matching `router-util.ts` and `FunctionViewer` params.

use crate::format::{parse_nonzero_number, parse_number};
use crate::functions::{BaseFunction, TransformParams};
use crate::grid::{DEFAULT_CENTER, DEFAULT_SCALE, MAX_SCALE, MIN_SCALE};

/// Default x-coordinate for point `P`.
pub const DEFAULT_P: f64 = 2.0;

/// Parsed application route from the URL hash.
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// Landing page (`""`, `"#"`, `"#/"`).
    Welcome,
    /// Interactive function viewer (`#function-viewer?...`).
    FunctionViewer(FunctionViewerQuery),
}

/// Validated query parameters for `FunctionViewer`.
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionViewerQuery {
    pub func: BaseFunction,
    pub transform: TransformParams,
    pub p: f64,
    pub center: [f64; 2],
    pub scale: f64,
}

impl Default for FunctionViewerQuery {
    fn default() -> Self {
        Self {
            func: BaseFunction::default(),
            transform: TransformParams::IDENTITY,
            p: DEFAULT_P,
            center: DEFAULT_CENTER,
            scale: DEFAULT_SCALE,
        }
    }
}

/// Trims leading, trailing, and duplicate slashes from a route segment.
#[must_use]
pub fn trim_slashes(route: &str) -> String {
    route
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Splits a hash fragment (with or without leading `#`) into `(route, search)`.
#[must_use]
pub fn split_route_and_search(hash: &str) -> (&str, &str) {
    let body = hash.strip_prefix('#').unwrap_or(hash);
    body.split_once('?').unwrap_or((body, ""))
}

/// Combines a route and search string into a hash fragment without leading `#`.
#[must_use]
pub fn create_full_hash(route: &str, search: &str) -> String {
    if search.is_empty() {
        route.to_owned()
    } else {
        format!("{route}?{search}")
    }
}

/// Minimal percent-decoder handling `%2C`/`%2c` and standard `%XX` sequences plus `+` -> space.
#[must_use]
pub fn unescape_param(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'%'
            && let (Some(&hi), Some(&lo)) = (bytes.get(i + 1), bytes.get(i + 2))
            && let (Some(h), Some(l)) = (hex_val(hi), hex_val(lo))
        {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        if b == b'+' {
            out.push(b' ');
        } else {
            out.push(b);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_finite(raw: &str) -> Option<f64> {
    let n = raw.trim().parse::<f64>().ok()?;
    n.is_finite().then_some(n)
}

fn parse_center(raw: &str) -> Option<[f64; 2]> {
    let (xs, ys) = raw.split_once(',')?;
    let x = parse_finite(xs)?;
    let y = parse_finite(ys)?;
    Some([x, y])
}

fn parse_scale(raw: &str) -> Option<f64> {
    let s = parse_finite(raw)?;
    (MIN_SCALE..=MAX_SCALE).contains(&s).then_some(s)
}

/// Parses a URL hash string into a validated `Route`.
#[must_use]
pub fn parse_hash(hash: &str) -> Route {
    let (raw_route, search) = split_route_and_search(hash);
    let route = trim_slashes(raw_route);
    match route.as_str() {
        "function-viewer" => Route::FunctionViewer(parse_query(search)),
        _ => Route::Welcome,
    }
}

fn parse_query(search: &str) -> FunctionViewerQuery {
    let mut query = FunctionViewerQuery::default();
    if search.is_empty() {
        return query;
    }
    for pair in search.split('&') {
        if pair.is_empty() {
            continue;
        }
        let Some((raw_k, raw_v)) = pair.split_once('=') else {
            continue;
        };
        let key = unescape_param(raw_k);
        let val = unescape_param(raw_v);
        match key.as_str() {
            "func" => {
                if let Some(f) = BaseFunction::from_slug(&val) {
                    query.func = f;
                }
            }
            "a" => {
                if let Some(v) = parse_nonzero_number(&val) {
                    query.transform.a = v;
                }
            }
            "b" => {
                if let Some(v) = parse_nonzero_number(&val) {
                    query.transform.b = v;
                }
            }
            "h" => {
                if let Some(v) = parse_number(&val) {
                    query.transform.h = v;
                }
            }
            "k" => {
                if let Some(v) = parse_number(&val) {
                    query.transform.k = v;
                }
            }
            "p" => {
                if let Some(v) = parse_number(&val) {
                    query.p = v;
                }
            }
            "center" => {
                if let Some(c) = parse_center(&val) {
                    query.center = c;
                }
            }
            "scale" => {
                if let Some(s) = parse_scale(&val) {
                    query.scale = s;
                }
            }
            _ => {}
        }
    }
    query
}

/// Formats a float to at most `decimals` fractional digits with trailing zeros trimmed.
fn format_trimmed(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    let trimmed = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s.as_str()
    };
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Formats a float to fixed 4 decimal places, normalizing `-0.0000` to `0.0000`.
fn format_fixed4(v: f64) -> String {
    let s = format!("{v:.4}");
    if s == "-0.0000" {
        "0.0000".to_owned()
    } else {
        s
    }
}

/// Formats a center coordinate pair with fixed 4 decimal places.
fn format_center(center: [f64; 2]) -> String {
    format!("{},{}", format_fixed4(center[0]), format_fixed4(center[1]))
}

/// Formats a non-zero scale parameter (`a` or `b`), preventing tiny non-zero values
/// (e.g. `0.0004`) from rounding to `"0"` and failing `parse_hash`.
fn format_scale_param(v: f64) -> String {
    let rounded = format_trimmed(v, 3);
    if rounded != "0" {
        return rounded;
    }
    let sci = format!("{v:.2e}");
    let parsed = sci.parse::<f64>().unwrap_or(v);
    let fixed = format_trimmed(parsed, 9);
    if fixed != "0" { fixed } else { sci }
}

/// Formats a scale to 3 significant figures, avoiding scientific notation for `[0.01, 100]`.
fn format_sig3(v: f64) -> String {
    let clamped = v.clamp(MIN_SCALE, MAX_SCALE);
    let sci = format!("{clamped:.2e}");
    let parsed = sci.parse::<f64>().unwrap_or(clamped);
    format_trimmed(parsed, 6)
}

/// Serializes non-default `FunctionViewerQuery` fields into a query string.
///
/// Each parameter is omitted whenever its serialized form matches the serialized default.
#[must_use]
pub fn format_query(q: &FunctionViewerQuery) -> String {
    let defaults = FunctionViewerQuery::default();
    let mut parts = Vec::new();
    if q.func != defaults.func {
        parts.push(format!("func={}", q.func.slug()));
    }
    if q.transform.a.is_finite() && q.transform.a != 0.0 {
        let s = format_scale_param(q.transform.a);
        if s != format_scale_param(defaults.transform.a) {
            parts.push(format!("a={s}"));
        }
    }
    if q.transform.b.is_finite() && q.transform.b != 0.0 {
        let s = format_scale_param(q.transform.b);
        if s != format_scale_param(defaults.transform.b) {
            parts.push(format!("b={s}"));
        }
    }
    if q.transform.h.is_finite() {
        let s = format_trimmed(q.transform.h, 3);
        if s != format_trimmed(defaults.transform.h, 3) {
            parts.push(format!("h={s}"));
        }
    }
    if q.transform.k.is_finite() {
        let s = format_trimmed(q.transform.k, 3);
        if s != format_trimmed(defaults.transform.k, 3) {
            parts.push(format!("k={s}"));
        }
    }
    if q.p.is_finite() {
        let s = format_trimmed(q.p, 3);
        if s != format_trimmed(defaults.p, 3) {
            parts.push(format!("p={s}"));
        }
    }
    if q.center[0].is_finite() && q.center[1].is_finite() {
        let s = format_center(q.center);
        if s != format_center(defaults.center) {
            parts.push(format!("center={s}"));
        }
    }
    if q.scale.is_finite() {
        let s = format_sig3(q.scale);
        if s != format_sig3(defaults.scale) {
            parts.push(format!("scale={s}"));
        }
    }
    parts.join("&")
}

/// Serializes a `Route` into a URL hash string with leading `#`.
#[must_use]
pub fn format_hash(route: &Route) -> String {
    match route {
        Route::Welcome => "#".to_owned(),
        Route::FunctionViewer(q) => {
            let full = create_full_hash("function-viewer", &format_query(q));
            format!("#{full}")
        }
    }
}
