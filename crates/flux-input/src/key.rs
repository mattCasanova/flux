use std::fmt::{self, Debug, Formatter};

use crate::input::Press;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct KeyInput {
    pub logical: Key,
    // The same key with no modifiers held (`1` for `!`): what a
    // shortcut is matched against, whatever the keyboard layout.
    pub unmodified: Key,
    // Every modifier applied, so Ctrl+C is "\x03".
    pub text: Option<String>,
    pub press: Press,
    // The system repeating a held key (holding Backspace keeps
    // deleting), not a second press.
    pub repeat: bool,
}

// What was typed is never printed: a line of the log that holds a
// key cannot hold a password. Each field is named here, so a new one
// does not compile until it is said whether it may be printed.
impl Debug for KeyInput {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            logical,
            unmodified,
            text,
            press,
            repeat,
        } = self;
        f.debug_struct("KeyInput")
            .field("logical", logical)
            .field("unmodified", unmodified)
            .field("text", &text.as_deref().map(Hidden))
            .field("press", press)
            .field("repeat", repeat)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Character(String),
    Named(NamedKey),
    // Held for the character that follows it (´ then e is é).
    Dead(Option<char>),
    Unidentified,
}

impl Debug for Key {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character(typed) => write!(f, "Character({:?})", Hidden(typed)),
            // The system names Space, but it types a character as a
            // letter does: printed as one, so a log cannot show where
            // the words of a passphrase end.
            Self::Named(NamedKey::Space) => write!(f, "Character({:?})", Hidden(" ")),
            Self::Named(named) => write!(f, "Named({named:?})"),
            Self::Dead(_) => f.write_str("Dead(hidden)"),
            Self::Unidentified => f.write_str("Unidentified"),
        }
    }
}

// Typed text as a log may show it: how long it is, in characters.
struct Hidden<'typed>(&'typed str);

impl Debug for Hidden<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "hidden, length {}", self.0.chars().count())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NamedKey {
    Enter,
    Tab,
    Space,
    Backspace,
    Escape,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Shift,
    Control,
    Alt,
    AltGraph,
    Super,
    Meta,
    Hyper,
    CapsLock,
    Fn,
    FnLock,
    NumLock,
    ScrollLock,
    Symbol,
    SymbolLock,
    Other,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "four keys, each held or not: no state to fold them into"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub super_key: bool,
}
