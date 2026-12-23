use flux_input::{Key, KeyInput, NamedKey, Press};

// A key that types `text`, as the window sends one: what it would
// type with no modifier held is the small letter.
#[must_use]
pub fn typed(text: &str) -> KeyInput {
    KeyInput {
        logical: Key::Character(text.to_owned()),
        unmodified: Key::Character(text.to_lowercase()),
        text: Some(text.to_owned()),
        press: Press::Pressed,
        repeat: false,
    }
}

#[must_use]
pub const fn named(key: NamedKey) -> KeyInput {
    KeyInput {
        logical: Key::Named(key),
        unmodified: Key::Named(key),
        text: None,
        press: Press::Pressed,
        repeat: false,
    }
}
