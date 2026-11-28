//! The app's own picture of input and of the surface it draws on.
//!
//! winit's `KeyEvent` cannot be built outside winit, and a `Window`
//! needs a display. Handlers take these small types instead, filled in
//! from winit at the edge (`App::window_event`), so every key and
//! mouse path can be driven by a test with no window at all.

use winit::keyboard::Key;

/// One key press, as the handlers need it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeyInput {
    /// The key as typed, modifiers applied (`!`, `A`, `Enter`).
    pub logical: Key,
    /// The same physical key with no modifiers (`1`, `a`) — winit's
    /// `key_without_modifiers()`. Chords are matched against it.
    pub unmodified: Key,
    /// The text the press produces with every modifier applied, if
    /// any — winit's `text_with_all_modifiers()`. Control characters
    /// included (`Ctrl+C` is `"\x03"`).
    pub text: Option<String>,
}

impl KeyInput {
    /// Capture a winit key press.
    pub fn from_event(event: &winit::event::KeyEvent) -> Self {
        use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
        Self {
            logical: event.logical_key.clone(),
            unmodified: event.key_without_modifiers(),
            text: event.text_with_all_modifiers().map(str::to_string),
        }
    }
}

/// The surface the app draws on: its size in physical pixels and the
/// display's scale factor. Kept by the app (updated from window
/// events) so layout never has to ask a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Screen {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            scale: 1.0,
        }
    }
}
