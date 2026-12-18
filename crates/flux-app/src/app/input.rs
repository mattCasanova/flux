//! The app's own picture of input and of the surface it draws on.
//!
//! A key event cannot be built from the operating system's own type
//! in a test, and a window needs a display. Handlers take these small
//! types instead, filled in at the edge (`os_input`), so every key
//! and pointer path can be driven by a test with no window at all.

use flux_types::Key;

/// One key press, as the handlers need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyInput {
    /// The key as typed, modifiers applied (`!`, `A`, `Enter`).
    pub logical: Key,
    /// The same physical key with no modifiers (`1`, `a`).
    ///
    /// Chords are matched against it.
    pub unmodified: Key,
    /// The text the press produces with every modifier applied, if
    /// any. Control characters included (`Ctrl+C` is `"\x03"`).
    pub text: Option<String>,
    /// The key is held down and this is the system repeating it, not
    /// a press.
    pub repeat: bool,
}

impl KeyInput {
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
