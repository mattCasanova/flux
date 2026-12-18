//! The bytes a key press sends to the program in the terminal.
//!
//! Two ways of saying a key. The old one (xterm's): plain keys as
//! their characters, the keys that have no character as escape
//! sequences, a modifier held with one of those as a number in the
//! sequence (`CSI 1;5C` is Ctrl+Right). It cannot say Shift+Enter
//! apart from Enter, or Ctrl+I apart from Tab.
//!
//! The newer one, the Kitty keyboard protocol, which a program turns
//! on when it wants it: `CSI code ; modifiers u`. Flux speaks the two
//! parts of it that programs ask for in practice — "tell keys apart"
//! and "say every key this way" — and not key releases or alternate
//! layouts.
//!
//! Keys in, bytes out; nothing here knows of the window or the pty.

use flux_types::{Key, Modifiers, NamedKey};

/// What the program has asked of the keyboard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each field is a separate thing the program may ask of the keyboard, set on its own"
)]
pub(crate) struct Asked {
    /// Arrow keys as `ESC O A`, not `ESC [ A` (DECCKM).
    pub app_cursor: bool,
    /// Kitty protocol: keys that the old way cannot tell apart are
    /// sent the new way.
    pub tell_apart: bool,
    /// Kitty protocol: every key is sent the new way, characters too.
    pub all_keys: bool,
    /// Kitty protocol: with `all_keys`, the text a key types is sent
    /// along with it.
    pub with_text: bool,
}

/// The Kitty protocol's modifier number less one: shift 1, alt 2,
/// ctrl 4. (Cmd is Flux's own and is never sent.)
fn held(mods: Modifiers) -> u8 {
    u8::from(mods.shift_key()) | u8::from(mods.alt_key()) << 1 | u8::from(mods.control_key()) << 2
}

/// How a key with no character of its own is written the old way:
/// `CSI number ~`, or `CSI 1 letter` (`SS3 letter` unmodified, for
/// the ones that have that form).
#[derive(Clone, Copy)]
enum Old {
    Tilde(u8),
    Letter(u8),
}

/// A character key's code for the new way: the bare key's character,
/// lower case.
fn code_of(plain: &Key) -> Option<char> {
    match plain {
        Key::Character(c) => c
            .chars()
            .next()
            .map(|c| c.to_lowercase().next().unwrap_or(c)),
        Key::Named(NamedKey::Space) => Some(' '),
        // A named key other than Space, a dead key, and a key with
        // no name have no character code.
        Key::Named(_) | Key::Dead(_) | Key::Unidentified => None,
    }
}

const fn old_form(key: NamedKey) -> Option<Old> {
    Some(match key {
        NamedKey::ArrowUp => Old::Letter(b'A'),
        NamedKey::ArrowDown => Old::Letter(b'B'),
        NamedKey::ArrowRight => Old::Letter(b'C'),
        NamedKey::ArrowLeft => Old::Letter(b'D'),
        NamedKey::Home => Old::Letter(b'H'),
        NamedKey::End => Old::Letter(b'F'),
        NamedKey::F1 => Old::Letter(b'P'),
        NamedKey::F2 => Old::Letter(b'Q'),
        NamedKey::F3 => Old::Letter(b'R'),
        NamedKey::F4 => Old::Letter(b'S'),
        NamedKey::Insert => Old::Tilde(2),
        NamedKey::Delete => Old::Tilde(3),
        NamedKey::PageUp => Old::Tilde(5),
        NamedKey::PageDown => Old::Tilde(6),
        NamedKey::F5 => Old::Tilde(15),
        NamedKey::F6 => Old::Tilde(17),
        NamedKey::F7 => Old::Tilde(18),
        NamedKey::F8 => Old::Tilde(19),
        NamedKey::F9 => Old::Tilde(20),
        NamedKey::F10 => Old::Tilde(21),
        NamedKey::F11 => Old::Tilde(23),
        NamedKey::F12 => Old::Tilde(24),
        // No old form: the four control characters, Space, modifiers,
        // locks, and a named key Flux does not use.
        NamedKey::Enter
        | NamedKey::Tab
        | NamedKey::Space
        | NamedKey::Backspace
        | NamedKey::Escape
        | NamedKey::Shift
        | NamedKey::Control
        | NamedKey::Alt
        | NamedKey::AltGraph
        | NamedKey::Super
        | NamedKey::Meta
        | NamedKey::Hyper
        | NamedKey::CapsLock
        | NamedKey::Fn
        | NamedKey::FnLock
        | NamedKey::NumLock
        | NamedKey::ScrollLock
        | NamedKey::Symbol
        | NamedKey::SymbolLock
        | NamedKey::Other => return None,
    })
}

/// `CSI code ; modifiers u`, the modifiers left out when none is held.
fn new_form(code: u32, held: u8, text: Option<&str>) -> Vec<u8> {
    let mut out = format!("\x1b[{code}");
    let text: Vec<String> = text
        .into_iter()
        .flat_map(str::chars)
        .map(|c| u32::from(c).to_string())
        .collect();
    if held != 0 || !text.is_empty() {
        out.push(';');
        if held != 0 {
            out.push_str(&(held + 1).to_string());
        }
    }
    if !text.is_empty() {
        out.push(';');
        out.push_str(&text.join(":"));
    }
    out.push('u');
    out.into_bytes()
}

/// The bytes for one key press. `logical` is the key with its
/// modifiers applied, `plain` the same key with none, `text` what the
/// press types (control characters included). `None` when the key
/// sends nothing (a modifier on its own, a key Flux has no word for).
pub(crate) fn bytes(
    logical: &Key,
    plain: &Key,
    text: Option<&str>,
    mods: Modifiers,
    asked: Asked,
) -> Option<Vec<u8>> {
    if let Key::Named(named) = logical {
        if let Some(sent) = control_key_bytes(*named, mods, asked) {
            return Some(sent);
        }
        // (A named key with neither — Space, which types a
        // character — is handled below with the keys that do.)
        if let Some(form) = old_form(*named) {
            return Some(named_key_bytes(*named, form, held(mods), asked));
        }
    }
    character_key_bytes(plain, text, mods, asked)
}

/// Enter, Tab, Backspace and Escape: a code and the old bytes.
///
/// Every other named key has none.
fn control_pair(named: NamedKey) -> Option<(u32, &'static [u8])> {
    Some(match named {
        NamedKey::Enter => (13, &b"\r"[..]),
        NamedKey::Tab => (9, &b"\t"[..]),
        NamedKey::Backspace => (127, &b"\x7f"[..]),
        NamedKey::Escape => (27, &b"\x1b"[..]),
        NamedKey::Space
        | NamedKey::Delete
        | NamedKey::Insert
        | NamedKey::Home
        | NamedKey::End
        | NamedKey::PageUp
        | NamedKey::PageDown
        | NamedKey::ArrowUp
        | NamedKey::ArrowDown
        | NamedKey::ArrowLeft
        | NamedKey::ArrowRight
        | NamedKey::F1
        | NamedKey::F2
        | NamedKey::F3
        | NamedKey::F4
        | NamedKey::F5
        | NamedKey::F6
        | NamedKey::F7
        | NamedKey::F8
        | NamedKey::F9
        | NamedKey::F10
        | NamedKey::F11
        | NamedKey::F12
        | NamedKey::Shift
        | NamedKey::Control
        | NamedKey::Alt
        | NamedKey::AltGraph
        | NamedKey::Super
        | NamedKey::Meta
        | NamedKey::Hyper
        | NamedKey::CapsLock
        | NamedKey::Fn
        | NamedKey::FnLock
        | NamedKey::NumLock
        | NamedKey::ScrollLock
        | NamedKey::Symbol
        | NamedKey::SymbolLock
        | NamedKey::Other => return None,
    })
}

/// The bytes for one of the four keys that are also control
/// characters: Enter, Tab, Backspace, Escape. `None` for any other.
fn control_key_bytes(named: NamedKey, mods: Modifiers, asked: Asked) -> Option<Vec<u8>> {
    let (code, old) = control_pair(named)?;
    let held = held(mods);
    // Told apart: Escape always (it starts every sequence),
    // the others when a modifier is held — Shift+Enter is not
    // Enter.
    let escape = named == NamedKey::Escape;
    if asked.all_keys || (asked.tell_apart && (escape || held != 0)) {
        return Some(new_form(code, held, None));
    }
    Some(match (named, mods.shift_key(), mods.alt_key()) {
        // The old way has a word for just one of these.
        (NamedKey::Tab, true, _) => b"\x1b[Z".to_vec(),
        // Alt is said with an Escape in front.
        (_, _, true) if !escape => [b"\x1b", old].concat(),
        _ => old.to_vec(),
    })
}

/// Option+Left and Option+Right, the old Mac bytes.
///
/// Every other named key has none.
const fn mac_option_arrow(named: NamedKey) -> Option<&'static [u8]> {
    match named {
        NamedKey::ArrowLeft => Some(b"\x1bb".as_slice()),
        NamedKey::ArrowRight => Some(b"\x1bf".as_slice()),
        NamedKey::Enter
        | NamedKey::Tab
        | NamedKey::Space
        | NamedKey::Backspace
        | NamedKey::Escape
        | NamedKey::Delete
        | NamedKey::Insert
        | NamedKey::Home
        | NamedKey::End
        | NamedKey::PageUp
        | NamedKey::PageDown
        | NamedKey::ArrowUp
        | NamedKey::ArrowDown
        | NamedKey::F1
        | NamedKey::F2
        | NamedKey::F3
        | NamedKey::F4
        | NamedKey::F5
        | NamedKey::F6
        | NamedKey::F7
        | NamedKey::F8
        | NamedKey::F9
        | NamedKey::F10
        | NamedKey::F11
        | NamedKey::F12
        | NamedKey::Shift
        | NamedKey::Control
        | NamedKey::Alt
        | NamedKey::AltGraph
        | NamedKey::Super
        | NamedKey::Meta
        | NamedKey::Hyper
        | NamedKey::CapsLock
        | NamedKey::Fn
        | NamedKey::FnLock
        | NamedKey::NumLock
        | NamedKey::ScrollLock
        | NamedKey::Symbol
        | NamedKey::SymbolLock
        | NamedKey::Other => None,
    }
}

/// The bytes for a key with no character of its own (an arrow, a
/// function key), whose old form is `form`, with the modifiers
/// `held`.
fn named_key_bytes(named: NamedKey, form: Old, held: u8, asked: Asked) -> Vec<u8> {
    let new_way = asked.tell_apart || asked.all_keys;
    // Option with Left or Right, the old way, on a Mac: the
    // shell's own "back a word" and "forward a word", as
    // Terminal.app sends them. Readline and zsh know these
    // out of the box, and do not know `CSI 1;3D`.
    if cfg!(target_os = "macos")
        && !new_way
        && held == 0b10
        && let Some(bytes) = mac_option_arrow(named)
    {
        return bytes.to_vec();
    }
    match form {
        Old::Tilde(number) if held == 0 => format!("\x1b[{number}~").into_bytes(),
        Old::Tilde(number) => format!("\x1b[{number};{}~", held + 1).into_bytes(),
        Old::Letter(letter) if held == 0 => {
            // Arrows, Home and End follow the cursor-key mode;
            // F1 to F4 are always the SS3 form.
            let cursor_key = matches!(letter, b'A'..=b'D' | b'H' | b'F');
            let lead = if cursor_key && !asked.app_cursor {
                b'['
            } else {
                b'O'
            };
            vec![0x1b, lead, letter]
        }
        // A modified F3 the old way is `CSI 1;5R`, the shape
        // of a cursor-position report; the new way has its
        // own form for it.
        Old::Letter(b'R') if new_way => format!("\x1b[13;{}~", held + 1).into_bytes(),
        Old::Letter(letter) => format!("\x1b[1;{}{}", held + 1, char::from(letter)).into_bytes(),
    }
}

/// The bytes for a key with a character: `plain` is the bare key,
/// `text` what the press types.
fn character_key_bytes(
    plain: &Key,
    text: Option<&str>,
    mods: Modifiers,
    asked: Asked,
) -> Option<Vec<u8>> {
    // Its code is the character of the bare key, lower case:
    // Ctrl+Shift+A is `a` with two modifiers.
    let code = code_of(plain);
    // Option on a Mac types characters (`Option+3` is `#` on some
    // layouts): it is not sent as Alt, and the character it types is
    // sent as itself.
    let chord = held(mods) & !0b10;
    if let Some(code) = code {
        if asked.all_keys {
            let typed = text.filter(|text| !text.chars().any(char::is_control));
            // A character that is not this key's own, plain or
            // shifted (Option+a types `å`; a composed `é`; Caps
            // Lock): the code would name the wrong key. With its text
            // alongside, the program has it; without, the character
            // is sent as itself.
            if let Some(typed) = typed
                && !types_its_own(typed, code, mods.shift_key())
                && !asked.with_text
            {
                return Some(typed.as_bytes().to_vec());
            }
            return Some(new_form(
                u32::from(code),
                chord,
                typed.filter(|_| asked.with_text),
            ));
        }
        // Ctrl with a key: `Ctrl+I` is not Tab, `Ctrl+M` is not Enter.
        if asked.tell_apart && mods.control_key() {
            return Some(new_form(u32::from(code), chord, None));
        }
    }
    text.filter(|text| !text.is_empty())
        .map(|text| text.as_bytes().to_vec())
}

/// True when `typed` is the one character of the key whose code is
/// `code`: that character, or with Shift held, its capital.
fn types_its_own(typed: &str, code: char, shift: bool) -> bool {
    let mut chars = typed.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => c == code || (shift && c.to_lowercase().next() == Some(code)),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
