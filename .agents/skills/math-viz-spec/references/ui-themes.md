# MathViz Themes, Fonts, Icons & UI Layout Spec

## 1. Six Themes (Exact OKLCH Tokens)

All colors are defined in `oklch(L C H)` and mapped via CSS Color 4 OKLCH chroma reduction into `SDL_COLORSPACE_SRGB` (for perceptual-gamma blending matching Canvas2D/CSS across all 6 targets).
- Polarity defaults: `"system"` -> dark defaults to **`arctic-ice`**, light defaults to **`educational-warm`**.
- Semantic mappings:
  - `param_a = ordinal_03`, `param_k = ordinal_07`, `param_b = ordinal_06`, `param_h = ordinal_08`
  - `p_ink = ordinal_05`, `q_ink = ordinal_02`
  - `chart_axis = color_mix_oklch(foreground_muted, 0.75, background)`
  - `chart_grid_major = color_mix_oklch(foreground_muted, 0.35, chart_grid)`
  - Dark themes: `section = color_mix_oklch(foreground, 0.10, background_muted)`, `shadow_color = transparent`
  - Light themes: `section = card`, `shadow_color = foreground` at `alpha = 0.12` (`0 6px 18px`)

### `arctic-ice` (dark, default)
- `background`: `(0.155, 0.0147, 242.71)`, `background_muted`: `(0.2086, 0.0208, 245.84)`, `card`: `(0.2301, 0.0203, 245.67)`
- `foreground`: `(0.9724, 0.0053, 197.07)`, `foreground_muted`: `(0.717, 0.0246, 213.67)`
- `primary`: `(0.7472, 0.0924, 166.32)`, `primary_foreground`: `(0.1307, 0.0129, 241.44)`
- `secondary`: `(0.34, 0.05, 242.0)`, `secondary_foreground`: `(0.9514, 0.0096, 197.0)`
- `border`: `(0.2885, 0.0208, 248.55)`, `accent`: `(0.8532, 0.0589, 177.1)`, `accent_foreground`: `(0.1307, 0.0129, 241.44)`
- `success`: `(0.7729, 0.1535, 163.22)`, `warning`: `(0.8369, 0.1644, 84.43)`, `destructive`: `(0.7106, 0.1661, 22.22)`
- `chart_grid`: `(0.2885, 0.0208, 248.55)`, `chart_line`: `(0.7472, 0.0924, 166.32)`, `chart_accent`: `(0.8532, 0.0589, 177.1)`, `chart_glow`: `(0.7472, 0.0924, 166.32, 0.4)`
- Ordinals: `02: (0.8276, 0.1013, 230.32)`, `03(a): (0.8291, 0.1185, 41.18)`, `05(P): (0.8228, 0.1095, 346.02)`, `06(b): (0.8112, 0.1013, 293.57)`, `07(k): (0.879, 0.1534, 91.61)`, `08(h): (0.711, 0.0835, 250.44)`

### `electric-cyan` (dark)
- `background`: `(0.137, 0.02, 228.74)`, `background_muted`: `(0.1817, 0.0213, 224.39)`, `card`: `(0.2073, 0.0257, 228.29)`
- `foreground`: `(0.9753, 0.0206, 211.76)`, `foreground_muted`: `(0.7083, 0.0317, 220.75)`
- `primary`: `(0.8442, 0.1457, 209.29)`, `primary_foreground`: `(0.2481, 0.0422, 216.06)`
- `secondary`: `(0.3242, 0.049, 216.41)`, `secondary_foreground`: `(0.9483, 0.042, 213.24)`
- `border`: `(0.3396, 0.0423, 220.01)`, `accent`: `(0.7487, 0.173, 53.99)`, `accent_foreground`: `(0.2187, 0.0475, 59.25)`
- `success`: `(0.7729, 0.1535, 163.22)`, `warning`: `(0.8537, 0.1572, 84.13)`, `destructive`: `(0.7045, 0.1885, 17.64)`
- `chart_grid`: `(0.3396, 0.0423, 220.01)`, `chart_line`: `(0.8442, 0.1457, 209.29)`, `chart_accent`: `(0.7487, 0.173, 53.99)`, `chart_glow`: `(0.8442, 0.1457, 209.29, 0.4)`
- Ordinals: `02(Q): (0.7487, 0.173, 53.99)`, `03(a): (0.6816, 0.2415, 353.18)`, `05(P): (0.6056, 0.2189, 292.72)`, `06(b): (0.7729, 0.1535, 163.22)`, `07(k): (0.8788, 0.1628, 91.08)`, `08(h): (0.6623, 0.1786, 264.64)`

### `midnight-violet` (dark)
- `background`: `(0.1566, 0.0759, 270.51)`, `background_muted`: `(0.1663, 0.0262, 269.37)`, `card`: `(0.2489, 0.0695, 274.42)`
- `foreground`: `(0.96, 0.019, 276.35)`, `foreground_muted`: `(0.7166, 0.0559, 276.73)`
- `primary`: `(0.6056, 0.2189, 292.72)`, `primary_foreground`: `(0.1718, 0.0688, 284.78)`
- `secondary`: `(0.2778, 0.1093, 283.05)`, `secondary_foreground`: `(0.9383, 0.0299, 279.62)`
- `border`: `(0.3327, 0.0827, 274.63)`, `accent`: `(0.664, 0.2355, 338.51)`, `accent_foreground`: `(0.1755, 0.0472, 342.88)`
- `success`: `(0.7729, 0.1535, 163.22)`, `warning`: `(0.8369, 0.1644, 84.43)`, `destructive`: `(0.7192, 0.169, 13.43)`
- `chart_grid`: `(0.3327, 0.0827, 274.63)`, `chart_line`: `(0.6056, 0.2189, 292.72)`, `chart_accent`: `(0.664, 0.2355, 338.51)`, `chart_glow`: `(0.6056, 0.2189, 292.72, 0.4)`
- Ordinals: `02(Q): (0.664, 0.2355, 338.51)`, `03(a): (0.7487, 0.173, 53.99)`, `05(P): (0.8442, 0.1457, 209.29)`, `06(b): (0.7729, 0.1535, 163.22)`, `07(k): (0.908, 0.1757, 98.54)`, `08(h): (0.7137, 0.1434, 254.62)`

### `educational-warm` (light, default)
- `background`: `(0.9945, 0.0057, 84.57)`, `background_muted`: `(0.9693, 0.0209, 72.15)`, `card`: `(1.0, 0.0, 0.0)`
- `foreground`: `(0.287, 0.0419, 281.49)`, `foreground_muted`: `(0.4891, 0.0274, 277.44)`
- `primary`: `(0.5106, 0.195, 276.97)`, `primary_foreground`: `(1.0, 0.0, 0.0)`
- `secondary`: `(0.939, 0.0163, 278.5)`, `secondary_foreground`: `(0.287, 0.0419, 281.49)`
- `border`: `(0.9095, 0.0236, 82.12)`, `accent`: `(0.7049, 0.1867, 47.6)`, `accent_foreground`: `(0.3239, 0.06, 47.6)`
- `success`: `(0.6002, 0.1038, 184.7)`, `warning`: `(0.6658, 0.1574, 58.32)`, `destructive`: `(0.5771, 0.18, 27.33)`
- `chart_grid`: `(0.9095, 0.0236, 82.12)`, `chart_line`: `(0.5106, 0.195, 276.97)`, `chart_accent`: `(0.7049, 0.1867, 47.6)`, `chart_glow`: `(0.5106, 0.195, 276.97, 0.4)`
- Ordinals: `02(Q): (0.5198, 0.0936, 223.13)`, `03(a): (0.5672, 0.2039, 354.25)`, `05(P): (0.5538, 0.1207, 66.44)`, `06(b): (0.518, 0.2258, 323.95)`, `07(k): (0.5322, 0.1405, 131.59)`, `08(h): (0.4165, 0.1285, 272.19)`

### `clean-teal` (light)
- `background`: `(0.992, 0.0034, 67.78)`, `background_muted`: `(0.9478, 0.008, 73.74)`, `card`: `(1.0, 0.0, 0.0)`
- `foreground`: `(0.2681, 0.0299, 209.98)`, `foreground_muted`: `(0.5283, 0.0245, 218.88)`
- `primary`: `(0.5262, 0.0935, 178.34)`, `primary_foreground`: `(1.0, 0.0, 0.0)`
- `secondary`: `(0.941, 0.0153, 171.04)`, `secondary_foreground`: `(0.3846, 0.0605, 182.1)`
- `border`: `(0.9009, 0.0133, 71.32)`, `accent`: `(0.7001, 0.1508, 68.7)`, `accent_foreground`: `(0.2226, 0.0327, 85.74)`
- `success`: `(0.5273, 0.1371, 150.07)`, `warning`: `(0.5553, 0.1455, 49.0)`, `destructive`: `(0.5771, 0.2152, 27.33)`
- `chart_grid`: `(0.9009, 0.0133, 71.32)`, `chart_line`: `(0.5262, 0.0935, 178.34)`, `chart_accent`: `(0.7001, 0.1508, 68.7)`, `chart_glow`: `(0.5262, 0.0935, 178.34, 0.4)`
- Ordinals: `02(Q): (0.5771, 0.2152, 27.33)`, `03(a): (0.5431, 0.1898, 337.99)`, `05(P): (0.5876, 0.1389, 241.97)`, `06(b): (0.5575, 0.2525, 302.32)`, `07(k): (0.5138, 0.1368, 100.22)`, `08(h): (0.4882, 0.2172, 264.38)`

### `sage-editorial` (light)
- `background`: `(0.9813, 0.004, 106.47)`, `background_muted`: `(0.9502, 0.0054, 117.93)`, `card`: `(0.9943, 0.0028, 84.56)`
- `foreground`: `(0.2408, 0.0119, 145.19)`, `foreground_muted`: `(0.4996, 0.0179, 145.3)`
- `primary`: `(0.4352, 0.0769, 149.96)`, `primary_foreground`: `(0.9813, 0.004, 106.47)`
- `secondary`: `(0.9102, 0.0177, 131.88)`, `secondary_foreground`: `(0.2408, 0.0119, 145.19)`
- `border`: `(0.8683, 0.0042, 121.57)`, `accent`: `(0.5655, 0.1453, 44.65)`, `accent_foreground`: `(0.9943, 0.0028, 84.56)`
- `success`: `(0.5266, 0.1168, 149.47)`, `warning`: `(0.5446, 0.1159, 70.23)`, `destructive`: `(0.5013, 0.1783, 28.7)`
- `chart_grid`: `(0.8683, 0.0042, 121.57)`, `chart_line`: `(0.4352, 0.0769, 149.96)`, `chart_accent`: `(0.5655, 0.1453, 44.65)`, `chart_glow`: `(0.4352, 0.0769, 149.96, 0.4)`
- Ordinals: `02(Q): (0.5655, 0.1453, 44.65)`, `03(a): (0.5222, 0.1809, 359.51)`, `05(P): (0.5109, 0.0861, 186.39)`, `06(b): (0.4244, 0.1809, 265.64)`, `07(k): (0.4383, 0.1078, 61.05)`, `08(h): (0.5299, 0.2222, 306.49)`

## 2. Fonts & `swash` Fallback Rules

Bundled under `assets/fonts/`:
- `WorkSans-Variable.ttf`, `WorkSans-Italic-Variable.ttf` (`wght 100..900`)
- `STIXTwoText-Variable.ttf`, `STIXTwoText-Italic-Variable.ttf` (`wght 400..700`) + `STIXTwoMath-Symbols.ttf` (upright, **only** `U+2248` `≈`)
- `RobotoMono-Variable.ttf`, `RobotoMono-Italic-Variable.ttf` (`wght 100..700`) + `RobotoMono-Symbols-Variable.ttf` + `RobotoMono-Italic-Symbols-Variable.ttf` (**only** `U+2248` `≈`)

Critical rules:
- Always pass identical `variations(&[("wght", weight)])` to BOTH `ShapeContext` and `ScaleContext`, and `.features(&[("tnum", 1)])` for tabular numbers.
- Route `U+2248` (`≈`) explicitly to the matching symbol fallback font.
- `WorkSans` does NOT include `→` (`U+2192`) or `←`; render arrows using `ArrowRightIcon` vector geometry, never literal Unicode arrows.

## 3. Layouts

### WelcomePage (Desktop & Web)
- Wide (`1440x900`): 2 columns `380px` + `840px` (`gap: 28px 60px`), quantized `fit = floor(min(1, w/dw, h/dh) * 50 * dpr + 1e-9) / (50 * dpr)`. Stacked when `h > w && w < 1440` (`920x1500`).
- Backdrop: 50px faded `paper_x` (`1600px`) / `paper_y` (`1100px`) grid + two procedural Gaussian ellipse glows (`light_top` `1320x640` gradient `param_a -> param_b -> param_h` @ `0.3` alpha; `light_body` `1600x1240` `chart_glow` @ `0.35` alpha).
- Left: `MathViz` (`96px`/800 `primary`), description (`22px` `foreground_muted`), orange/accent CTA `"Open the Function Viewer"` + `ArrowRightIcon` (`18px`/600, `radius: 4px`), hint `"Pick a function, then change [a][k][b][h] to apply shifting and scaling transforms"` (`26x26` chips).
- Right: `840x520` clickable `HeroPlane` running the 24fps keyframed `welcomeLoop` (`welcomeStill` `{sinx, a:3, k:0, b:1.48, h:1}` if reduced motion).
- Footer: `"Developer pages"` + `ArrowRightIcon` -> opens dismissible `"About MathViz"` modal.

### FunctionViewer Desktop
- Outer grid: `padding: 16px`, `gap: 12px`, columns `360px 1fr`, rows `64px 1fr`.
- **TopBar (`64px`):** `Logo` (`28x28`) + `MathViz` (`24px`/700) | `28px` divider | `Function Viewer` (`20px`/700) + `FUNCTIONS · TRANSFORMATIONS` (`12px`/600 uppercase) | right `40x40` circular GitHub & Settings gear buttons.
- **SettingsMenu popover (`304px` wide):** `Appearance` (`System` / `Dark` / `Light` segmented control + status text), `<Dark|Light> theme` (3 rows with `30x20` mini-curve `ThemeSwatch`, display name, `CheckIcon`), footer `"Developer pages"`.
- **Sidebar (`360px` wide, 3 cards with `radius: 4px`, `padding: 12px 12px 16px`, `gap: 12px`):**
  1. **Function:** title `"Function"`, `FunctionReadout` (`min-height: 78px`, `EquationLayout` box tree with stacked fraction when `b != 1`, big parens, superscripts, color-coded hoverable terms, auto-fit scaling + muted general form below), 4-column radio grid (`x`, `x²`, `x³`, `sin x`).
  2. **Transform:** title `"Transform"` + `"Reset all"`, 4 rows (`44px` tall): `a` (y scale, `FlipIcon` + reset + `107x32` `ScrubValue`), `k` (y shift), `1px` divider, `b` (x scale, `FlipIcon`), `h` (x shift). Dragging renders dropdown `Ruler` (`height: 32px`); clicking focuses text input (`SDL_StartTextInput`).
  3. **Points:** title `"Points"`, `PRow` (bullseye mark, italic `P`, off-view warning arrow, `"pinned"` / moved badge, `PointReadout` + inline editable `XField`, `PointSlider` with floating tip), `QRow` (ring mark, italic `Q`, `"point at the plane"`, `PointReadout`).

### FunctionViewer Mobile (`portrait = h >= w`, `mobile = portrait ? w <= 700 : h < 600`; forced on iOS/Android)
- Pad outer container on iOS/Android by `SDL_GetWindowSafeArea()` insets while filling the full window with `background`.
- **Portrait (`mobile && portrait`):** hides TopBar and Transform card; vertical stack `plane (1fr)` / `function` (live equation only + `4x1` buttons) / `points` (`P pinned` + compact `"Reset all"` + `PointSlider`).
- **Landscape (`mobile && !portrait`):** `260px` left column (`header` with Logo + `MathViz` + Settings gear only, then live equation + **`2x2`** function buttons + `P` + `"Reset all"` + `PointSlider`) + `1fr` right `plane`.
- **On-plane `TransformTags` (both mobile orientations):**
  - Left edge vertical group (centered vertically, `gap: 70px`): **`k` above `a`** (`52px` wide cards, `20x20` chip + `13px` mono value, vertical drag `start_y - y`, upright `40x160` `Tape` `5px` to the right).
  - Bottom edge horizontal group (centered horizontally, `gap: 68px`): **`h` left of `b`** (horizontal drag `x - start_x`, `240x32` `Tape` `12px` above).
  - Double-tap (`<= 350ms`, `<= 12px`) resets parameter with spring animation.
