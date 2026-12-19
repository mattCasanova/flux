#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Key(KeyInput),
    Modifiers(Modifiers),
    PointerMoved(PixelPosition),
    PointerLeft,
    Button { button: Button, press: Press },
    Wheel(Wheel),
    FocusGained,
    FocusLost,
    // Whether the window can be seen at all: covered, minimized, or not
    // yet on screen counts as hidden.
    Shown,
    Hidden,
    Scale(f64),
    // The close button; later the menu's Quit and Cmd+Q too. A request:
    // the app may ask first, or say no.
    QuitRequested,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    Pressed,
    Released,
}

// From the window's top left; y grows downward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelPosition {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wheel {
    Lines { x: f32, y: f32 },
    // A trackpad reports pixels, not notches.
    Pixels { x: f32, y: f32 },
}
