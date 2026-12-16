//! The app's own picture of input and of the surface it draws on.
//!
//! winit's `KeyEvent` cannot be built outside winit, and a `Window`
//! needs a display. Handlers take these small types instead, filled in
//! from winit at the edge (`App::window_event`), so every key and
//! mouse path can be driven by a test with no window at all.

use winit::keyboard::Key;

/// One key press, as the handlers need it.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// The key is held down and this is the system repeating it, not
    /// a press.
    pub repeat: bool,
}

impl KeyInput {
    /// Capture a winit key press.
    pub(crate) fn from_event(event: &winit::event::KeyEvent) -> Self {
        use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
        Self {
            repeat: event.repeat,
            ..Self::new(
                event.logical_key.clone(),
                event.key_without_modifiers(),
                event.text_with_all_modifiers(),
            )
        }
    }

    /// The key press that `chord` stands for, as a US keyboard would
    /// report it: for a menu item to do what its key does.
    pub(crate) fn from_chord(chord: &crate::keys::Chord) -> Self {
        use crate::keys::KeySpec;
        match chord.key {
            KeySpec::Named(named) => Self::new(Key::Named(named), Key::Named(named), None),
            KeySpec::Char(c) => {
                let typed = if chord.shift {
                    c.to_ascii_uppercase()
                } else {
                    c
                };
                // Ctrl turns a letter into its control byte.
                let text = match u8::try_from(c.to_ascii_lowercase()) {
                    Ok(byte) if chord.ctrl && c.is_ascii_alphabetic() => char::from(byte & 0x1f),
                    _ => typed,
                };
                Self::new(
                    Key::Character(typed.to_string().as_str().into()),
                    Key::Character(c.to_string().as_str().into()),
                    Some(text.to_string().as_str()),
                )
            }
        }
    }

    /// Build a key press from its parts, as the platform reported them.
    ///
    /// Text made of private-use characters is dropped: macOS reports
    /// arrows, Home/End, Page Up/Down and the F-keys as characters in
    /// U+F700–F8FF, which are key codes, not text. Left in, an arrow
    /// pressed in the search bar or an unbound F-key at the prompt
    /// would be "typed" as an unprintable glyph.
    pub(crate) fn new(logical: Key, unmodified: Key, text: Option<&str>) -> Self {
        let is_key_code = |c: char| ('\u{e000}'..='\u{f8ff}').contains(&c);
        Self {
            logical,
            unmodified,
            text: text
                .filter(|text| !text.chars().any(is_key_code))
                .map(str::to_string),
            repeat: false,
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
