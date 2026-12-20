//! Translation from `SDL_Event` to platform-independent `mv_ui::InputEvent`.

use std::ffi::CStr;

use mv_math::PointerKind;
use mv_theme::SystemScheme;
use mv_ui::{InputEvent, Key, Modifiers, MouseButton, Viewport};
use sdl3_sys::events::{
    SDL_EVENT_FINGER_CANCELED, SDL_EVENT_FINGER_DOWN, SDL_EVENT_FINGER_MOTION, SDL_EVENT_FINGER_UP,
    SDL_EVENT_KEY_DOWN, SDL_EVENT_KEY_UP, SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_EVENT_MOUSE_BUTTON_UP,
    SDL_EVENT_MOUSE_MOTION, SDL_EVENT_MOUSE_WHEEL, SDL_EVENT_SYSTEM_THEME_CHANGED,
    SDL_EVENT_TEXT_INPUT, SDL_EVENT_WINDOW_MOUSE_LEAVE, SDL_Event, SDL_EventType,
};
use sdl3_sys::keyboard::SDL_GetModState;
use sdl3_sys::keycode::{
    SDL_KMOD_ALT, SDL_KMOD_CTRL, SDL_KMOD_GUI, SDL_KMOD_SHIFT, SDL_Keycode, SDL_Keymod, SDLK_A,
    SDLK_BACKSPACE, SDLK_DELETE, SDLK_DOWN, SDLK_END, SDLK_ESCAPE, SDLK_HOME, SDLK_KP_ENTER,
    SDLK_LEFT, SDLK_RETURN, SDLK_RIGHT, SDLK_SPACE, SDLK_TAB, SDLK_UP,
};
use sdl3_sys::mouse::{
    SDL_BUTTON_LEFT, SDL_BUTTON_MIDDLE, SDL_BUTTON_RIGHT, SDL_MouseWheelDirection,
};

use crate::raii::system_theme;

/// Sentinel `PointerId` used for the mouse pointer (touch finger IDs are offset away from 0).
const MOUSE_POINTER_ID: u64 = 1;
const TOUCH_ID_BASE: u64 = 1_000;

/// Translates an `SDL_Event` into an [`InputEvent`], or `None` if unhandled.
///
/// `win_to_logical` converts SDL window coordinates (mouse/wheel) into logical CSS pixels.
#[must_use]
pub fn translate_event(
    event: &SDL_Event,
    viewport: Viewport,
    win_to_logical: (f32, f32),
) -> Option<InputEvent> {
    let (sx, sy) = win_to_logical;
    // SAFETY: `event.r#type` is the common leading discriminant field across all `SDL_Event` union variants.
    let event_type = SDL_EventType(unsafe { event.r#type });

    match event_type {
        SDL_EVENT_MOUSE_BUTTON_DOWN => {
            // SAFETY: Discriminant verified as `SDL_EVENT_MOUSE_BUTTON_DOWN`, so `event.button` is the active variant.
            let b = unsafe { event.button };
            Some(InputEvent::PointerDown {
                id: MOUSE_POINTER_ID,
                x: b.x * sx,
                y: b.y * sy,
                kind: PointerKind::Mouse,
                button: map_button(b.button),
                modifiers: current_modifiers(),
                time_ms: ns_to_ms(b.timestamp),
            })
        }
        SDL_EVENT_MOUSE_BUTTON_UP => {
            // SAFETY: Discriminant verified as `SDL_EVENT_MOUSE_BUTTON_UP`, so `event.button` is the active variant.
            let b = unsafe { event.button };
            Some(InputEvent::PointerUp {
                id: MOUSE_POINTER_ID,
                x: b.x * sx,
                y: b.y * sy,
                kind: PointerKind::Mouse,
                button: map_button(b.button),
                modifiers: current_modifiers(),
                time_ms: ns_to_ms(b.timestamp),
            })
        }
        SDL_EVENT_MOUSE_MOTION => {
            // SAFETY: Discriminant verified as `SDL_EVENT_MOUSE_MOTION`, so `event.motion` is the active variant.
            let m = unsafe { event.motion };
            Some(InputEvent::PointerMove {
                id: MOUSE_POINTER_ID,
                x: m.x * sx,
                y: m.y * sy,
                kind: PointerKind::Mouse,
                modifiers: current_modifiers(),
                time_ms: ns_to_ms(m.timestamp),
            })
        }
        SDL_EVENT_WINDOW_MOUSE_LEAVE => Some(InputEvent::PointerLeave),
        SDL_EVENT_MOUSE_WHEEL => {
            // SAFETY: Discriminant verified as `SDL_EVENT_MOUSE_WHEEL`, so `event.wheel` is the active variant.
            let w = unsafe { event.wheel };
            let sign = if w.direction == SDL_MouseWheelDirection::FLIPPED {
                -1.0_f32
            } else {
                1.0_f32
            };
            // SDL wheel positive Y is away from user; CSS positive dy is downward (zoom out).
            Some(InputEvent::Wheel {
                x: w.mouse_x * sx,
                y: w.mouse_y * sy,
                dx: w.x * sign,
                dy: -w.y * sign,
                line_mode: true,
                modifiers: current_modifiers(),
            })
        }
        SDL_EVENT_FINGER_DOWN => {
            // SAFETY: Discriminant verified as `SDL_EVENT_FINGER_DOWN`, so `event.tfinger` is the active variant.
            let f = unsafe { event.tfinger };
            Some(InputEvent::PointerDown {
                id: TOUCH_ID_BASE.wrapping_add(f.fingerID.0),
                x: f.x * viewport.width,
                y: f.y * viewport.height,
                kind: PointerKind::Touch,
                button: MouseButton::Left,
                modifiers: current_modifiers(),
                time_ms: ns_to_ms(f.timestamp),
            })
        }
        SDL_EVENT_FINGER_MOTION => {
            // SAFETY: Discriminant verified as `SDL_EVENT_FINGER_MOTION`, so `event.tfinger` is the active variant.
            let f = unsafe { event.tfinger };
            Some(InputEvent::PointerMove {
                id: TOUCH_ID_BASE.wrapping_add(f.fingerID.0),
                x: f.x * viewport.width,
                y: f.y * viewport.height,
                kind: PointerKind::Touch,
                modifiers: current_modifiers(),
                time_ms: ns_to_ms(f.timestamp),
            })
        }
        SDL_EVENT_FINGER_UP => {
            // SAFETY: Discriminant verified as `SDL_EVENT_FINGER_UP`, so `event.tfinger` is the active variant.
            let f = unsafe { event.tfinger };
            Some(InputEvent::PointerUp {
                id: TOUCH_ID_BASE.wrapping_add(f.fingerID.0),
                x: f.x * viewport.width,
                y: f.y * viewport.height,
                kind: PointerKind::Touch,
                button: MouseButton::Left,
                modifiers: current_modifiers(),
                time_ms: ns_to_ms(f.timestamp),
            })
        }
        SDL_EVENT_FINGER_CANCELED => {
            // SAFETY: Discriminant verified as `SDL_EVENT_FINGER_CANCELED`, so `event.tfinger` is the active variant.
            let f = unsafe { event.tfinger };
            Some(InputEvent::PointerCancel {
                id: TOUCH_ID_BASE.wrapping_add(f.fingerID.0),
                time_ms: ns_to_ms(f.timestamp),
            })
        }
        SDL_EVENT_KEY_DOWN => {
            // SAFETY: Discriminant verified as `SDL_EVENT_KEY_DOWN`, so `event.key` is the active variant.
            let k = unsafe { event.key };
            Some(InputEvent::KeyDown {
                key: map_key(k.key),
                modifiers: map_modifiers(k.r#mod),
                repeat: k.repeat,
            })
        }
        SDL_EVENT_KEY_UP => {
            // SAFETY: Discriminant verified as `SDL_EVENT_KEY_UP`, so `event.key` is the active variant.
            let k = unsafe { event.key };
            Some(InputEvent::KeyUp {
                key: map_key(k.key),
                modifiers: map_modifiers(k.r#mod),
            })
        }
        SDL_EVENT_TEXT_INPUT => {
            // SAFETY: Discriminant verified as `SDL_EVENT_TEXT_INPUT`, so `event.text` is the active variant.
            let t = unsafe { event.text };
            if t.text.is_null() {
                return None;
            }
            // SAFETY: `t.text` is a valid NUL-terminated UTF-8 pointer managed by SDL for the duration of the event.
            let text = unsafe { CStr::from_ptr(t.text) }
                .to_string_lossy()
                .into_owned();
            Some(InputEvent::TextInput { text })
        }
        SDL_EVENT_SYSTEM_THEME_CHANGED => {
            let scheme: SystemScheme = system_theme();
            Some(InputEvent::SystemSchemeChanged(scheme))
        }
        _ => None,
    }
}

fn current_modifiers() -> Modifiers {
    // SAFETY: SDL_GetModState takes no pointers and is safe on the main thread.
    let keymod = unsafe { SDL_GetModState() };
    map_modifiers(keymod)
}

const fn map_modifiers(m: SDL_Keymod) -> Modifiers {
    Modifiers {
        ctrl: (m.0 & SDL_KMOD_CTRL.0) != 0,
        meta: (m.0 & SDL_KMOD_GUI.0) != 0,
        shift: (m.0 & SDL_KMOD_SHIFT.0) != 0,
        alt: (m.0 & SDL_KMOD_ALT.0) != 0,
    }
}

const fn map_button(button: u8) -> MouseButton {
    match button as i32 {
        SDL_BUTTON_LEFT => MouseButton::Left,
        SDL_BUTTON_MIDDLE => MouseButton::Middle,
        SDL_BUTTON_RIGHT => MouseButton::Right,
        _ => MouseButton::Left,
    }
}

const fn map_key(key: SDL_Keycode) -> Key {
    match key {
        SDLK_ESCAPE => Key::Escape,
        SDLK_RETURN | SDLK_KP_ENTER => Key::Enter,
        SDLK_BACKSPACE => Key::Backspace,
        SDLK_DELETE => Key::Delete,
        SDLK_TAB => Key::Tab,
        SDLK_LEFT => Key::ArrowLeft,
        SDLK_RIGHT => Key::ArrowRight,
        SDLK_UP => Key::ArrowUp,
        SDLK_DOWN => Key::ArrowDown,
        SDLK_HOME => Key::Home,
        SDLK_END => Key::End,
        SDLK_A => Key::KeyA,
        SDLK_SPACE => Key::Space,
        _ => Key::Other,
    }
}

fn ns_to_ms(ns: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Monotonic millisecond timestamps fit comfortably within f64 53-bit precision"
    )]
    {
        (ns as f64) * 1e-6
    }
}
