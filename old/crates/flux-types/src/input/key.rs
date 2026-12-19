//! Flux's own names for keys. The operating system is read at the
//! edge of the app and turned into these. Nothing past that edge
//! names the system's keys.

use bitflags::bitflags;

/// A key as Flux knows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    /// The text the key types, as the platform reported it.
    Character(String),
    /// A key with a Flux name.
    Named(NamedKey),
    /// A dead key, held for the character that follows it.
    ///
    /// `None` when the platform gave no character for it.
    Dead(Option<char>),
    /// A key Flux has no name for.
    Unidentified,
}

/// A key that is not a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamedKey {
    /// Enter.
    Enter,
    /// Tab.
    Tab,
    /// Space.
    Space,
    /// Backspace.
    Backspace,
    /// Escape.
    Escape,
    /// Delete, forward.
    Delete,
    /// Insert.
    Insert,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Up arrow.
    ArrowUp,
    /// Down arrow.
    ArrowDown,
    /// Left arrow.
    ArrowLeft,
    /// Right arrow.
    ArrowRight,
    /// F1.
    F1,
    /// F2.
    F2,
    /// F3.
    F3,
    /// F4.
    F4,
    /// F5.
    F5,
    /// F6.
    F6,
    /// F7.
    F7,
    /// F8.
    F8,
    /// F9.
    F9,
    /// F10.
    F10,
    /// F11.
    F11,
    /// F12.
    F12,
    /// Shift.
    Shift,
    /// Control.
    Control,
    /// Alt, or Option.
    Alt,
    /// Alt Graph.
    AltGraph,
    /// The command key, or the Windows key.
    Super,
    /// Meta, where the platform reports it apart from Super.
    Meta,
    /// Hyper.
    Hyper,
    /// Caps Lock.
    CapsLock,
    /// Fn.
    Fn,
    /// Fn Lock.
    FnLock,
    /// Num Lock.
    NumLock,
    /// Scroll Lock.
    ScrollLock,
    /// Symbol.
    Symbol,
    /// Symbol Lock.
    SymbolLock,
    /// A named key the platform reported that Flux does not use.
    Other,
}

bitflags! {
    /// Which modifier keys are held.
    ///
    /// Each flag is set when that key is down. A chord matches the
    /// set exactly.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct Modifiers: u8 {
        /// Shift is held.
        const SHIFT = 0b0001;
        /// Control is held.
        const CONTROL = 0b0010;
        /// Alt, or Option, is held.
        const ALT = 0b0100;
        /// Command, or the Windows key, is held.
        const SUPER = 0b1000;
    }
}

impl Modifiers {
    /// Shift is held.
    #[must_use]
    pub const fn shift_key(self) -> bool {
        self.contains(Self::SHIFT)
    }

    /// Control is held.
    #[must_use]
    pub const fn control_key(self) -> bool {
        self.contains(Self::CONTROL)
    }

    /// Alt, or Option, is held.
    #[must_use]
    pub const fn alt_key(self) -> bool {
        self.contains(Self::ALT)
    }

    /// Command, or the Windows key, is held.
    #[must_use]
    pub const fn super_key(self) -> bool {
        self.contains(Self::SUPER)
    }
}
