use crate::input::Press;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Character(String),
    Named(NamedKey),
    // Held for the character that follows it (´ then e is é).
    Dead(Option<char>),
    Unidentified,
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
