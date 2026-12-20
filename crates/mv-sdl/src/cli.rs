//! Command-line argument parsing for desktop runs, `--shot`, and `--selftest`.

use std::path::PathBuf;

use mv_math::{BaseFunction, FunctionViewerQuery, Route};
use mv_theme::{SystemScheme, ThemeId};
use mv_ui::{AppConfig, Viewport};

/// Parsed CLI options for `math-viz-rust`.
#[derive(Debug, Clone, PartialEq)]
pub struct CliArgs {
    /// Initial route override (`Welcome` or `FunctionViewer`).
    pub route: Route,
    /// Optional explicit theme slug override.
    pub theme: Option<ThemeId>,
    /// Force mobile layout regardless of viewport size.
    pub mobile: bool,
    /// Logical viewport width in CSS pixels.
    pub width: u32,
    /// Logical viewport height in CSS pixels.
    pub height: u32,
    /// Device pixel ratio (`--dpr` or `--scale`).
    pub dpr: f32,
    /// Optional PNG output path for headless `--shot`.
    pub shot: Option<PathBuf>,
    /// Run headless renderer + layout + state self-test and exit.
    pub selftest: bool,
}

impl Default for CliArgs {
    fn default() -> Self {
        let mobile_os = cfg!(any(target_os = "ios", target_os = "android"));
        Self {
            route: if mobile_os {
                Route::FunctionViewer(FunctionViewerQuery::default())
            } else {
                Route::Welcome
            },
            theme: None,
            mobile: mobile_os,
            width: 1280,
            height: 800,
            dpr: 1.0,
            shot: None,
            selftest: false,
        }
    }
}

impl CliArgs {
    /// Converts parsed CLI flags into an [`AppConfig`].
    #[must_use]
    pub fn to_app_config(&self, system_scheme: SystemScheme, reduced_motion: bool) -> AppConfig {
        AppConfig {
            initial_route: self.route.clone(),
            initial_theme: self.theme,
            system_scheme,
            reduced_motion,
            force_mobile: self.mobile,
        }
    }

    /// Converts parsed size and DPR into a logical [`Viewport`].
    #[must_use]
    pub fn to_viewport(&self) -> Viewport {
        let w = u32_to_f32(self.width.max(1));
        let h = u32_to_f32(self.height.max(1));
        let dpr = if self.dpr.is_finite() && self.dpr >= 1.0 {
            self.dpr
        } else {
            1.0
        };
        Viewport::new(w, h, dpr)
    }
}

/// Parses an iterator of CLI arguments (excluding `argv[0]`).
pub fn parse_cli_args<I, S>(args: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut cfg = CliArgs::default();
    let mut query = FunctionViewerQuery::default();
    let mut route_name: Option<String> = None;
    let mut iter = args.into_iter().map(Into::into);

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--selftest" => cfg.selftest = true,
            "--mobile" => cfg.mobile = true,
            "--route" => {
                let v = next_val(&mut iter, "--route")?;
                match v.as_str() {
                    "welcome" | "function-viewer" => route_name = Some(v),
                    _ => return Err(format!("invalid --route value: {v}")),
                }
            }
            "--func" => {
                let v = next_val(&mut iter, "--func")?;
                query.func =
                    BaseFunction::from_slug(&v).ok_or_else(|| format!("invalid --func: {v}"))?;
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--a" => {
                query.transform.a = parse_nonzero_f64(&next_val(&mut iter, "--a")?, "--a")?;
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--b" => {
                query.transform.b = parse_nonzero_f64(&next_val(&mut iter, "--b")?, "--b")?;
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--h" => {
                query.transform.h = parse_finite_f64(&next_val(&mut iter, "--h")?, "--h")?;
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--k" => {
                query.transform.k = parse_finite_f64(&next_val(&mut iter, "--k")?, "--k")?;
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--p" => {
                query.p = parse_finite_f64(&next_val(&mut iter, "--p")?, "--p")?;
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--center" => {
                let v = next_val(&mut iter, "--center")?;
                query.center = parse_center(&v)?;
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--view-scale" => {
                let s = parse_finite_f64(&next_val(&mut iter, "--view-scale")?, "--view-scale")?;
                query.scale = mv_math::clamp_scale(s);
                route_name.get_or_insert_with(|| "function-viewer".to_owned());
            }
            "--theme" => {
                let v = next_val(&mut iter, "--theme")?;
                cfg.theme = Some(
                    ThemeId::from_slug(&v).ok_or_else(|| format!("unknown --theme slug: {v}"))?,
                );
            }
            "--size" => {
                let v = next_val(&mut iter, "--size")?;
                let (w, h) = parse_size(&v)?;
                cfg.width = w;
                cfg.height = h;
            }
            "--dpr" | "--scale" => {
                let v = next_val(&mut iter, &arg)?;
                let dpr = v
                    .parse::<f32>()
                    .map_err(|e| format!("invalid {arg} value: {v} ({e})"))?;
                if !dpr.is_finite() || dpr < 1.0 || dpr > 8.0 {
                    return Err(format!("{arg} must be finite in [1.0, 8.0], got {v}"));
                }
                cfg.dpr = dpr;
            }
            "--shot" => {
                let v = next_val(&mut iter, "--shot")?;
                if v.is_empty() {
                    return Err("--shot path must not be empty".to_owned());
                }
                cfg.shot = Some(PathBuf::from(v));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    if let Some(name) = route_name {
        cfg.route = if name == "function-viewer" {
            Route::FunctionViewer(query)
        } else {
            Route::Welcome
        };
    }

    Ok(cfg)
}

fn next_val<I: Iterator<Item = String>>(iter: &mut I, flag: &str) -> Result<String, String> {
    iter.next()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn parse_finite_f64(raw: &str, flag: &str) -> Result<f64, String> {
    let val = raw
        .parse::<f64>()
        .map_err(|e| format!("invalid {flag} number: {raw} ({e})"))?;
    if !val.is_finite() {
        return Err(format!("{flag} must be finite: {raw}"));
    }
    Ok(val)
}

fn parse_nonzero_f64(raw: &str, flag: &str) -> Result<f64, String> {
    let val = parse_finite_f64(raw, flag)?;
    if val == 0.0 {
        return Err(format!("{flag} must be non-zero"));
    }
    Ok(val)
}

fn parse_center(raw: &str) -> Result<[f64; 2], String> {
    let (xs, ys) = raw
        .split_once(',')
        .ok_or_else(|| format!("invalid --center (expected X,Y): {raw}"))?;
    let x = parse_finite_f64(xs.trim(), "--center X")?;
    let y = parse_finite_f64(ys.trim(), "--center Y")?;
    Ok([x, y])
}

fn parse_size(raw: &str) -> Result<(u32, u32), String> {
    let (ws, hs) = raw
        .split_once('x')
        .or_else(|| raw.split_once('X'))
        .ok_or_else(|| format!("invalid --size (expected WxH): {raw}"))?;
    let w = ws
        .trim()
        .parse::<u32>()
        .map_err(|e| format!("invalid --size width: {ws} ({e})"))?;
    let h = hs
        .trim()
        .parse::<u32>()
        .map_err(|e| format!("invalid --size height: {hs} ({e})"))?;
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return Err(format!("--size out of range [1, 8192]: {raw}"));
    }
    Ok((w, h))
}

fn u32_to_f32(v: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Viewport dimensions are <= 8192, exact in f32"
    )]
    {
        v as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_function_viewer_flags() {
        let args = parse_cli_args([
            "--route",
            "function-viewer",
            "--func",
            "x3",
            "--a",
            "0.4",
            "--b",
            "1.5",
            "--h",
            "-1",
            "--k",
            "1.5",
            "--p",
            "2",
            "--center",
            "1.5,-2.5",
            "--view-scale",
            "0.75",
            "--theme",
            "electric-cyan",
            "--size",
            "1280x800",
            "--scale",
            "2",
            "--shot",
            "/opt/dev/tmp/math-viz-rust/test.png",
        ]);
        assert!(args.is_ok());
        let Ok(cfg) = args else {
            return;
        };
        assert_eq!(cfg.theme, Some(ThemeId::ElectricCyan));
        assert_eq!(cfg.width, 1280);
        assert_eq!(cfg.height, 800);
        assert!((cfg.dpr - 2.0).abs() < 1e-6);
        assert_eq!(
            cfg.shot,
            Some(PathBuf::from("/opt/dev/tmp/math-viz-rust/test.png"))
        );
        match cfg.route {
            Route::FunctionViewer(q) => {
                assert_eq!(q.func, BaseFunction::X3);
                assert!((q.transform.a - 0.4).abs() < 1e-9);
                assert!((q.transform.b - 1.5).abs() < 1e-9);
                assert!((q.transform.h + 1.0).abs() < 1e-9);
                assert!((q.transform.k - 1.5).abs() < 1e-9);
                assert!((q.p - 2.0).abs() < 1e-9);
                assert!((q.center[0] - 1.5).abs() < 1e-9);
                assert!((q.center[1] + 2.5).abs() < 1e-9);
                assert!((q.scale - 0.75).abs() < 1e-9);
            }
            Route::Welcome => panic!("expected FunctionViewer route"),
        }
    }

    #[test]
    fn rejects_invalid_arguments() {
        assert!(parse_cli_args(["--a", "0"]).is_err());
        assert!(parse_cli_args(["--b", "0"]).is_err());
        assert!(parse_cli_args(["--theme", "nope"]).is_err());
        assert!(parse_cli_args(["--size", "0x800"]).is_err());
        assert!(parse_cli_args(["--dpr", "0.5"]).is_err());
        assert!(parse_cli_args(["--bogus"]).is_err());
    }

    #[test]
    fn parses_selftest_and_mobile() {
        let cfg = parse_cli_args(["--selftest", "--mobile"]);
        assert!(cfg.is_ok());
        if let Ok(c) = cfg {
            assert!(c.selftest);
            assert!(c.mobile);
        }
    }
}
