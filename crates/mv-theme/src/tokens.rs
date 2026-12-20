//! Spacing, radii, sizing, breakpoint, motion, and typography tokens matching `style_vars.module.css`.

// Spacing (1rem = 16px).
/// Tight spacing between text elements (`0.25rem`).
pub const SPACE_TEXT: f32 = 4.0;
/// Inline gap between adjacent controls (`0.5rem`).
pub const SPACE_INLINE: f32 = 8.0;
/// Standard inset padding inside cards and panels (`0.75rem`).
pub const SPACE_INSET: f32 = 12.0;
/// Section gap / outer viewer padding (`1rem`).
pub const SPACE_SECTION: f32 = 16.0;
/// Card spacing (`1.25rem`).
pub const SPACE_CARD: f32 = 20.0;

// Radii.
/// Standard card corner radius (`4px`).
pub const RADIUS_CARD: f32 = 4.0;
/// Inset radius inside a card (`max(0, RADIUS_CARD - 4px)`).
pub const RADIUS_CARD_INSET: f32 = 0.0;
/// Pill radius (`999px`).
pub const RADIUS_PILL: f32 = 999.0;
/// Circle marker (`50%`).
pub const RADIUS_CIRCLE_RATIO: f32 = 0.5;

// Typography sizes (1rem = 16px).
/// Wordmark font size (`1.5rem`).
pub const TEXT_WORDMARK: f32 = 24.0;
/// Page / topbar title font size (`1.25rem`).
pub const TEXT_TITLE: f32 = 20.0;
/// Section heading font size (`1.0625rem`).
pub const TEXT_HEADING: f32 = 17.0;
/// Body text font size (`1rem`).
pub const TEXT_BODY: f32 = 16.0;
/// Control text font size (`0.875rem`).
pub const TEXT_CONTROL: f32 = 14.0;
/// Helper / caption text font size (`0.8125rem`).
pub const TEXT_HELP: f32 = 13.0;
/// Micro label font size (`0.75rem`).
pub const TEXT_LABEL: f32 = 12.0;

// Typography weights.
/// Regular weight (`400`).
pub const WEIGHT_REGULAR: f32 = 400.0;
/// Medium weight (`500`).
pub const WEIGHT_MEDIUM: f32 = 500.0;
/// Strong weight (`600`).
pub const WEIGHT_STRONG: f32 = 600.0;
/// Heading weight (`700`).
pub const WEIGHT_HEADING: f32 = 700.0;
/// Label / display weight (`800`).
pub const WEIGHT_LABEL: f32 = 800.0;

/// Letter tracking for uppercase micro labels (`0.08em`).
pub const TRACKING_LABEL_EM: f32 = 0.08;

// Shadows.
/// Card drop-shadow horizontal offset (`0px`).
pub const SHADOW_OFFSET_X: f32 = 0.0;
/// Card drop-shadow vertical offset (`6px`).
pub const SHADOW_OFFSET_Y: f32 = 6.0;
/// Card drop-shadow blur radius (`18px`).
pub const SHADOW_BLUR: f32 = 18.0;
/// Alpha used for `shadow_color = foreground @ 0.12` on light themes.
pub const SHADOW_ALPHA_LIGHT: f32 = 0.12;

// Motion durations (ms).
/// Fast transition (`160ms`).
pub const DURATION_FAST_MS: f32 = 160.0;
/// Base transition (`240ms`).
pub const DURATION_BASE_MS: f32 = 240.0;
/// Slow transition (`320ms`).
pub const DURATION_SLOW_MS: f32 = 320.0;

// Z-index layers.
/// Dropdown popover z-index.
pub const Z_DROPDOWN: i32 = 100;
/// Sticky bar z-index.
pub const Z_STICKY: i32 = 200;
/// Modal dialog z-index.
pub const Z_MODAL: i32 = 300;
/// Toast notification z-index.
pub const Z_TOAST: i32 = 400;
/// Tooltip z-index.
pub const Z_TOOLTIP: i32 = 500;

// Opacities and focus ring.
/// Disabled control opacity.
pub const OPACITY_DISABLED: f32 = 0.5;
/// Muted text/icon opacity.
pub const OPACITY_MUTED: f32 = 0.7;
/// Focus ring stroke width (`2px`).
pub const FOCUS_RING_WIDTH: f32 = 2.0;
/// Focus ring offset (`2px`).
pub const FOCUS_RING_OFFSET: f32 = 2.0;

// Desktop FunctionViewer sizing.
/// Outer padding around FunctionViewer grid (`16px`).
pub const VIEWER_PADDING: f32 = 16.0;
/// Gap between FunctionViewer grid cells (`12px`).
pub const VIEWER_GAP: f32 = 12.0;
/// TopBar height (`64px`).
pub const TOPBAR_HEIGHT: f32 = 64.0;
/// Desktop sidebar width (`360px`).
pub const SIDEBAR_WIDTH: f32 = 360.0;
/// Gap between elements inside sidebar cards (`12px`).
pub const CARD_GAP: f32 = 12.0;
/// Card horizontal padding (`12px`).
pub const CARD_PADDING_X: f32 = 12.0;
/// Card top padding (`12px`).
pub const CARD_PADDING_TOP: f32 = 12.0;
/// Card bottom padding (`16px`).
pub const CARD_PADDING_BOTTOM: f32 = 16.0;
/// Settings menu popover width (`304px`).
pub const SETTINGS_MENU_WIDTH: f32 = 304.0;
/// Circular TopBar icon button size (`40px`).
pub const ICON_BUTTON_SIZE: f32 = 40.0;
/// Minimum height of the live equation readout (`78px`).
pub const FUNCTION_READOUT_MIN_HEIGHT: f32 = 78.0;
/// Transform row height (`44px`).
pub const TRANSFORM_ROW_HEIGHT: f32 = 44.0;
/// ScrubValue control width (`107px`).
pub const SCRUB_VALUE_WIDTH: f32 = 107.0;
/// ScrubValue control height (`32px`).
pub const SCRUB_VALUE_HEIGHT: f32 = 32.0;
/// ScrubValue dropdown ruler height (`32px`).
pub const RULER_HEIGHT: f32 = 32.0;
/// Parameter letter chip size (`26px`).
pub const CHIP_SIZE: f32 = 26.0;
/// Mobile on-plane parameter tag width (`52px`).
pub const MOBILE_TAG_WIDTH: f32 = 52.0;
/// Mobile landscape sidebar width (`260px`).
pub const MOBILE_LANDSCAPE_SIDEBAR_WIDTH: f32 = 260.0;

// WelcomePage design sizes.
/// Wide WelcomePage design width (`1440px`).
pub const WELCOME_WIDE_WIDTH: f32 = 1440.0;
/// Wide WelcomePage design height (`900px`).
pub const WELCOME_WIDE_HEIGHT: f32 = 900.0;
/// Stacked WelcomePage design width (`920px`).
pub const WELCOME_STACKED_WIDTH: f32 = 920.0;
/// Stacked WelcomePage design height (`1500px`).
pub const WELCOME_STACKED_HEIGHT: f32 = 1500.0;
/// Left hero column width (`380px`).
pub const WELCOME_LEFT_WIDTH: f32 = 380.0;
/// Right hero column width (`840px`).
pub const WELCOME_RIGHT_WIDTH: f32 = 840.0;
/// Hero plane height (`520px`).
pub const WELCOME_HERO_HEIGHT: f32 = 520.0;

// Responsive breakpoints.
/// WelcomePage stacks vertically when `height > width && width < 1440`.
pub const WELCOME_STACK_MAX_WIDTH: f32 = 1440.0;
/// Mobile portrait threshold (`width <= 700`).
pub const MOBILE_PORTRAIT_MAX_WIDTH: f32 = 700.0;
/// Mobile landscape threshold (`height < 600`).
pub const MOBILE_LANDSCAPE_MAX_HEIGHT: f32 = 600.0;

/// Returns `true` when the viewport is portrait (`height >= width`).
#[must_use]
pub const fn is_portrait(width: f32, height: f32) -> bool {
    height >= width
}

/// Returns `true` when FunctionViewer should use the mobile layout.
#[must_use]
pub const fn is_mobile_layout(width: f32, height: f32) -> bool {
    if is_portrait(width, height) {
        width <= MOBILE_PORTRAIT_MAX_WIDTH
    } else {
        height < MOBILE_LANDSCAPE_MAX_HEIGHT
    }
}

/// Returns `true` when WelcomePage should use the stacked single-column layout.
#[must_use]
pub const fn is_welcome_stacked(width: f32, height: f32) -> bool {
    height > width && width < WELCOME_STACK_MAX_WIDTH
}
