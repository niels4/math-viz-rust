# MathViz Core, Cartesian Plane, Interaction & Routing Spec

## 1. Base Functions & Defaults

Slugs: `["x1", "x2", "x3", "sinx"]`. Default function: **`sinx`**.

| Slug | Button label | `g(x)` | `unit_x` (`u`) | `g(u)` | General form |
|---|---|---|---|---|---|
| `x1` | `x` | `x` | `1.0` | `1.0` | `f(x) = a((x − h) / b) + k` |
| `x2` | `x²` | `x * x` | `1.0` | `1.0` | `f(x) = a((x − h) / b)² + k` |
| `x3` | `x³` | `x * x * x` | `1.0` | `1.0` | `f(x) = a((x − h) / b)³ + k` |
| `sinx` | `sin x` | `x.sin()` | `PI / 2.0` | `1.0` | `f(x) = a sin((x − h) / b) + k` |

- **Transform formula (DIVIDES by `b`):** `f(x) = a * g((x - h) / b) + k`.
- **Defaults:** `func = "sinx"`, `a = 1.0`, `b = 1.0`, `h = 0.0`, `k = 0.0`, `p = 2.0`, `center = [0.0, 0.0]`, `scale = 0.5`.
- **Identity check:** `a == 1.0 && b == 1.0 && h == 0.0 && k == 0.0`.
- **Quantization & formatting:**
  - `QUANTUM = 0.01`, `SCI_THRESHOLD = 1e5`, `EXACT_EPS = 1e-9`, `MINUS = '−'` (`U+2212`).
  - `format_number(v)`: `|v|` to 2 decimals; prefix `−` only when `v < 0.0 && digits != "0.00"` (never `"-0.00"`).
  - `parse_number(s)`: accepts ASCII `-` and Unicode `−` (`U+2212`) plus scientific notation; for `a` and `b` rejects `0.0` and non-finite values.
  - When `|quantize(v)| >= 1e5`, `PointReadout` displays scientific notation (`mantissa×10` + superscript exponent) with `≈` (`U+2248`). Use `≈` when `|exact - rounded| > 1e-9`.

## 2. Curves, Anchors & Transform Guide Lines

- When non-identity, draw base `g(x)` dashed first, then transformed `f(x)` solid.
- Anchor points:
  - `shift = (h, k)`
  - `unit = (h + b * u, a * g(u) + k)`
  - `corner = (unit.x, k)`
  - `y_corner = (h, unit.y)`
- Guide lines emitted from `lit` set (active scrub overrides hover/focus):
  - `a` or `b` lit: 4 dashed rectangle edges `shift->corner->unit->y_corner->shift` (`look: dashed`).
  - `k` lit: arrow `(h, 0) -> shift` (`look: arrow`).
  - `h` lit: arrow `(0, k) -> shift` (`look: arrow`).
  - `a` lit: measured `corner -> unit` (`look: measured`).
  - `b` lit: measured `shift -> corner` (`look: measured`).
- Curve sampling: 1 sample per integer CSS pixel `px = 0..=ceil(width)`, `x = (px - origin_x) / px_per_unit`; non-finite `y` lifts pen; screen `py` clamped to `[-10_000, height + 10_000]`.
- `draw_to < 1.0` (function switch animation): sums visible segment lengths (0 if both endpoints `< 0` or both `> height`), draws up to `total_visible * draw_to` with linear partial final segment.

## 3. Cartesian Plane Grid, Axes & Scale Legend

- `unscaled_unit_size = 25.0`, `default_center = [0.0, 0.0]`, `default_scale = 0.5` (`px_per_unit = 50.0`), `min_scale = 0.01`, `max_scale = 100.0`, `label_margin = 64.0`.
- `px_per_unit = 25.0 / scale`, `center_x = floor(width / 2)`, `center_y = floor(height / 2)`.
- `origin = [center_x - cx * px_per_unit, center_y + cy * px_per_unit]`.
- `step125(min)`: `power = 10f64.powf(min.log10().floor())`, first `factor in [1, 2, 5, 10]` with `factor * power >= min * (1 - 1e-9)`.
- `minor = step125(20.0 / px_per_unit)`, `major = step125(minor * 1.5)`.
- Major lines: `|unit / major - round(unit / major)| < 1e-6`, skipping `i == 0`.
- Axes: `line_width = 2.0`, `tick_half = 5.0` (major ticks only along visible axes).
- Axis tick labels: `Roboto Mono` weight `500`, `14px`, color `foreground_muted`, right-aligned, top-baseline (`min_label_gap = 12`, `label_gap_x = 6`, `label_gap_y = 6`, `label_edge_pad = 8`). Thin X labels to `major * 2` when `widest + 12 > major * px_per_unit`. Draw `"0"` at `(x_origin - 6, x_top)`. Skip Y labels within `font_size` of `x_top`.
- **Scale legend:** bottom-right (`right: 11, bottom: 11`), height `34` (`pad_x = 14, pad_y = 8, radius = 4`), `25x5` U-bracket (`foreground`, `2px`), `8px` gap, `"{scale:.2} u"` (`foreground_muted`, `14px` mono). Filled `background`, stroked `chart_grid` (`1px`), drop shadow `0 6px 18px shadow_color` (light themes only).

## 4. Exact 11-Step Draw Order

1. Minor grid (`chart_grid`, `1px`)
2. Major grid (`chart_grid_major`, `1px`)
3. Axes & major tick marks (`chart_axis`, `2px`, `tick_half = 5`)
4. Axis tick labels
5. Dashed curves (`foreground_muted`, `width = 2.0`, round cap/join, dash `[6, 6]`, offset `3`, `alpha = 0.75`)
6. Transform lines (`primary`, butt cap): `arrow` (`w=2.5`, `start_tick=9`, arrowhead `9.8x9.8`), `dashed` (`w=1.5`, `[5,4]`, offset `2.5`, `alpha=0.8`), `measured` (`w=3.0`, `start_tick=7`, `end_tick=7`); tick `w=2.0`.
7. Solid curves (`chart_line`, `width = 3.0`, butt cap, round join, `alpha = 1.0`)
8. Inactive markers (`P` when not dragging) + pill label
9. Handles (`fill = background`, `stroke = primary`, `w = 2.5`, round join):
   - Shift `diamond` at `(h, k)`: radius `10.0`.
   - Scale `square` at `unit`: outer side `16.0` (inset `13.5`, corner radius `3.0`).
10. Active markers (`Q` always; `P` while dragging):
    - `drop_lines` to X and Y axes (`marker.ink`, `w=1.5`, dash `[5,4]`, offset `2.5`)
    - `guide` full vertical line (`foreground_muted`, `w=1.0`, dash `[4,6]`, offset `2`)
    - Marker (`r=12` `background` backing circle): `bullseye` (`P`, `ordinal_05`: `2.5px` `foreground` ring + `r=6` `ordinal_05` core), `ring` (`Q`, `ordinal_02`: `3.0px` `ordinal_02` ring + `r=3` `foreground` core)
    - Pill label (`h = 41`, `pad_x = 12, pad_y = 6, border = 2, run_gap = 6, gap = 22, rise = 0.6, edge_margin = 12`, radius `(h-2)/2`, fill `card`, stroke `ink` `2px`; `STIX Two Text` italic `20px` letter + `Roboto Mono` `500 17px` coords; clamped inside `[12, size - 12]` with `10px` directional `ink` arrow when off-edge, `lead = 16`).
11. Scale legend.

## 5. Interaction, Camera Physics, Scrubbing & Animations

- **Hit testing** (reverse order of `[handles..., markers...]` so markers win):
  - Touch: `max(|dx|, |dy|) <= 24` for all items.
  - Mouse: marker `max(|dx|, |dy|) <= 24`; diamond `|dx| + |dy| <= 10`; square `max(|dx|, |dy|) <= 8`.
- **Camera (`useCamera`):**
  - Wheel zoom: `target_scale = clamp(target_scale * exp(delta_y * 0.001), 0.01, 100)`, smooth `next = prev + (target - prev) * (1 - exp(-0.012 * dt_ms))`, snap at `0.001 * target`, anchor fixed at pointer offset from center.
  - Pan & flick: 1 pointer drags camera (disabled when dragging handle/marker); `flick_window = 80ms`, `min_flick_speed = 0.15 px/ms`, `friction = 0.0045 /ms`, `stop_speed = 0.02 px/ms`, `max_frame_dt = 50ms`.
  - Two-finger pinch: `new_scale = clamp(old_scale * spread_before / spread_after)`, anchor midpoint.
  - Reset button (visible when `center != [0,0] || scale != 0.5`): animated via `spring_at` over `1000ms` with log-space scale interpolation.
- **Scrubbing (`scrub.ts`):** `SHIFT_PER_PX = 0.02`, `SCALE_PER_PX = 0.002`, `DRAG_THRESHOLD = 3px`, `WHEEL_PX = 15`. Coarse step `0.01`; snap (`Ctrl`/`Meta`) step `0.25` (scale) / `1.0` (shift). `raw = if is_scale { from * 1.002f64.powf(dx) } else { from + dx * 0.02 }`. Scale never snaps to `0` (clamped to `sign * step`). Double-click / double-tap (`<= 350ms`, `<= 12px`) triggers spring reset.
- **Spring (`spring.ts`):** `SPRING_DURATION_MS = 1000.0`, `t = ((ms / 1000.0) * 702.0) / 1000.0`, `spring_at(ms) = 1.0 - (-13.0 * t).exp() * (t.cos() + 13.0 * t.sin())`.
- **Function switch:** `fade_ms = 160.0` (old curve fades linearly), `draw_ms = 900.0` (cubic ease-in-out `draw_to`). Instant when reduced motion is active.

## 6. Hash Routes & Query Params (Web)

- Routes: `""` / `#` -> `WelcomePage`, `#function-viewer` -> `FunctionViewer`.
- Params (200ms debounce, omit defaults, unescape `%2C` -> `,`):
  - `func`: `x1|x2|x3|sinx` (default `sinx`)
  - `a`, `b`: finite `!= 0` (default `1`, 3 decimals trimmed)
  - `h`, `k`: finite (default `0`, 3 decimals trimmed)
  - `p`: finite (default `2`, 3 decimals trimmed)
  - `center`: `x,y` (default `0,0`, 4 decimals)
  - `scale`: `0.01..=100` (default `0.5`, 3 sig figs)
