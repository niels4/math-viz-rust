//! Emscripten web bridge event queue and JS outbound hooks.

use std::sync::Mutex;

use mv_theme::SystemScheme;
use mv_ui::InputEvent;

#[derive(Debug)]
enum PendingWebEvent {
    HashChanged(String),
    ColorScheme(SystemScheme),
    ReducedMotion(bool),
}

static PENDING_WEB_EVENTS: Mutex<Vec<PendingWebEvent>> = Mutex::new(Vec::new());

/// Queues a browser URL hash change event received from `web/bridge.js`.
pub fn push_hash_change(hash: String) {
    if let Ok(mut queue) = PENDING_WEB_EVENTS.lock() {
        queue.push(PendingWebEvent::HashChanged(hash));
    }
}

/// Queues a `prefers-color-scheme` update received from `web/bridge.js`.
pub fn push_color_scheme(is_dark: bool) {
    let scheme = if is_dark {
        SystemScheme::Dark
    } else {
        SystemScheme::Light
    };
    if let Ok(mut queue) = PENDING_WEB_EVENTS.lock() {
        queue.push(PendingWebEvent::ColorScheme(scheme));
    }
}

/// Queues a `prefers-reduced-motion` update received from `web/bridge.js`.
pub fn push_reduced_motion(reduced: bool) {
    if let Ok(mut queue) = PENDING_WEB_EVENTS.lock() {
        queue.push(PendingWebEvent::ReducedMotion(reduced));
    }
}

/// Drains all queued web bridge events as [`InputEvent`] values.
#[must_use]
pub fn drain_web_events() -> Vec<InputEvent> {
    let drained = match PENDING_WEB_EVENTS.lock() {
        Ok(mut queue) => std::mem::take(&mut *queue),
        Err(_) => return Vec::new(),
    };
    drained
        .into_iter()
        .map(|ev| match ev {
            PendingWebEvent::HashChanged(hash) => InputEvent::HashChanged(hash),
            PendingWebEvent::ColorScheme(scheme) => InputEvent::SystemSchemeChanged(scheme),
            PendingWebEvent::ReducedMotion(reduced) => InputEvent::ReducedMotionChanged(reduced),
        })
        .collect()
}

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn mv_js_set_hash(ptr: *const core::ffi::c_char);
    fn mv_js_open_url(ptr: *const core::ffi::c_char);
    fn mv_js_init_bridge();
}

/// Initializes the Emscripten JS bridge (`hashchange`, media queries, WebGL2 P3).
pub fn init_web_bridge() {
    #[cfg(target_os = "emscripten")]
    {
        // SAFETY: `mv_js_init_bridge` is provided by `web/bridge.js` and takes no arguments.
        unsafe { mv_js_init_bridge() };
    }
}

/// Pushes a hash fragment update to `window.location.hash` on Web targets.
pub fn set_browser_hash(hash: &str) {
    #[cfg(target_os = "emscripten")]
    {
        if let Ok(c_hash) = std::ffi::CString::new(hash) {
            // SAFETY: `c_hash` is a valid NUL-terminated UTF-8 string live for the call.
            unsafe { mv_js_set_hash(c_hash.as_ptr()) };
        }
    }
    #[cfg(not(target_os = "emscripten"))]
    let _ = hash;
}

/// Opens an external URL via `window.open` on Web targets (returns `true` if handled).
#[must_use]
pub fn open_browser_url(url: &str) -> bool {
    #[cfg(target_os = "emscripten")]
    {
        if let Ok(c_url) = std::ffi::CString::new(url) {
            // SAFETY: `c_url` is a valid NUL-terminated UTF-8 string live for the call.
            unsafe { mv_js_open_url(c_url.as_ptr()) };
            return true;
        }
    }
    let _ = url;
    false
}
