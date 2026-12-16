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

use winit::keyboard::{Key, ModifiersState, NamedKey};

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
fn held(mods: ModifiersState) -> u8 {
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
        _ => None,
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
        _ => return None,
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
    mods: ModifiersState,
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

/// The bytes for one of the four keys that are also control
/// characters: Enter, Tab, Backspace, Escape. `None` for any other.
fn control_key_bytes(named: NamedKey, mods: ModifiersState, asked: Asked) -> Option<Vec<u8>> {
    let (code, old) = match named {
        NamedKey::Enter => (13, &b"\r"[..]),
        NamedKey::Tab => (9, &b"\t"[..]),
        NamedKey::Backspace => (127, &b"\x7f"[..]),
        NamedKey::Escape => (27, &b"\x1b"[..]),
        _ => return None,
    };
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

/// The bytes for a key with no character of its own (an arrow, a
/// function key), whose old form is `form`, with the modifiers
/// `held`.
fn named_key_bytes(named: NamedKey, form: Old, held: u8, asked: Asked) -> Vec<u8> {
    let new_way = asked.tell_apart || asked.all_keys;
    // Option with Left or Right, the old way, on a Mac: the
    // shell's own "back a word" and "forward a word", as
    // Terminal.app sends them. Readline and zsh know these
    // out of the box, and do not know `CSI 1;3D`.
    if cfg!(target_os = "macos") && !new_way && held == 0b10 {
        match named {
            NamedKey::ArrowLeft => return b"\x1bb".to_vec(),
            NamedKey::ArrowRight => return b"\x1bf".to_vec(),
            _ => {}
        }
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
    mods: ModifiersState,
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
mod tests {
    use super::*;

    const NONE: ModifiersState = ModifiersState::empty();
    const SHIFT: ModifiersState = ModifiersState::SHIFT;
    const CTRL: ModifiersState = ModifiersState::CONTROL;
    const ALT: ModifiersState = ModifiersState::ALT;

    fn named(key: NamedKey, mods: ModifiersState, asked: Asked) -> String {
        let key = Key::Named(key);
        String::from_utf8(bytes(&key, &key, None, mods, asked).expect("bytes")).unwrap()
    }

    fn typed(plain: &str, text: &str, mods: ModifiersState, asked: Asked) -> String {
        let logical = Key::Character(text.into());
        let plain = Key::Character(plain.into());
        String::from_utf8(bytes(&logical, &plain, Some(text), mods, asked).expect("bytes")).unwrap()
    }

    const OLD: Asked = Asked {
        app_cursor: false,
        tell_apart: false,
        all_keys: false,
        with_text: false,
    };
    const APART: Asked = Asked {
        tell_apart: true,
        ..OLD
    };
    const ALL: Asked = Asked {
        tell_apart: true,
        all_keys: true,
        ..OLD
    };

    /// A key press to try: a named key, or a character key (the bare
    /// key, then what the press types).
    #[derive(Debug)]
    enum Press {
        Named(NamedKey),
        Typed(&'static str, &'static str),
    }
    use Press::{Named, Typed};

    /// Each press sends what is wanted of it.
    fn check_sent(cases: &[(Press, ModifiersState, Asked, &str)]) {
        for (press, mods, asked, want) in cases {
            let sent = match press {
                Named(key) => named(*key, *mods, *asked),
                Typed(plain, text) => typed(plain, text, *mods, *asked),
            };
            assert_eq!(sent, *want, "{press:?} with {mods:?}, {asked:?}");
        }
    }

    #[test]
    fn the_old_way_plain_keys() {
        let app = Asked {
            app_cursor: true,
            ..OLD
        };
        check_sent(&[
            (Named(NamedKey::Enter), NONE, OLD, "\r"),
            (Named(NamedKey::Tab), NONE, OLD, "\t"),
            (Named(NamedKey::Backspace), NONE, OLD, "\x7f"),
            (Named(NamedKey::Escape), NONE, OLD, "\x1b"),
            (Named(NamedKey::ArrowUp), NONE, OLD, "\x1b[A"),
            (Named(NamedKey::End), NONE, OLD, "\x1b[F"),
            (Named(NamedKey::PageDown), NONE, OLD, "\x1b[6~"),
            (Named(NamedKey::Delete), NONE, OLD, "\x1b[3~"),
            (Named(NamedKey::F1), NONE, OLD, "\x1bOP"),
            (Named(NamedKey::F5), NONE, OLD, "\x1b[15~"),
            (Named(NamedKey::F12), NONE, OLD, "\x1b[24~"),
            (Typed("a", "a"), NONE, OLD, "a"),
            (Typed("a", "A"), SHIFT, OLD, "A"),
            (Typed("c", "\x03"), CTRL, OLD, "\x03"),
            // Option types a character.
            (Typed("3", "#"), ALT, OLD, "#"),
            (Named(NamedKey::ArrowUp), NONE, app, "\x1bOA"),
            (Named(NamedKey::Home), NONE, app, "\x1bOH"),
            (Named(NamedKey::PageUp), NONE, app, "\x1b[5~"),
        ]);
    }

    #[test]
    fn the_old_way_with_a_modifier_held() {
        assert_eq!(named(NamedKey::Tab, SHIFT, OLD), "\x1b[Z");
        assert_eq!(named(NamedKey::ArrowRight, CTRL, OLD), "\x1b[1;5C");
        assert_eq!(named(NamedKey::ArrowLeft, SHIFT, OLD), "\x1b[1;2D");
        assert_eq!(named(NamedKey::ArrowUp, ALT, OLD), "\x1b[1;3A");
        assert_eq!(named(NamedKey::ArrowUp, CTRL | SHIFT, OLD), "\x1b[1;6A");
        assert_eq!(named(NamedKey::Delete, CTRL, OLD), "\x1b[3;5~");
        assert_eq!(named(NamedKey::F5, SHIFT, OLD), "\x1b[15;2~");
        assert_eq!(named(NamedKey::F2, CTRL, OLD), "\x1b[1;5Q");
        assert_eq!(named(NamedKey::Enter, ALT, OLD), "\x1b\r");
        assert_eq!(named(NamedKey::Backspace, ALT, OLD), "\x1b\x7f");
        // A modified arrow has one form whatever the cursor-key mode.
        let app = Asked {
            app_cursor: true,
            ..OLD
        };
        assert_eq!(named(NamedKey::ArrowRight, CTRL, app), "\x1b[1;5C");
        // What the old way cannot say is said as the plain key.
        assert_eq!(named(NamedKey::Enter, SHIFT, OLD), "\r");
        assert_eq!(named(NamedKey::Enter, CTRL, OLD), "\r");
    }

    #[test]
    fn told_apart_when_the_program_asks() {
        check_sent(&[
            (Named(NamedKey::Enter), SHIFT, APART, "\x1b[13;2u"),
            (Named(NamedKey::Enter), CTRL, APART, "\x1b[13;5u"),
            (Named(NamedKey::Tab), SHIFT, APART, "\x1b[9;2u"),
            (Named(NamedKey::Backspace), CTRL, APART, "\x1b[127;5u"),
            (Named(NamedKey::Escape), NONE, APART, "\x1b[27u"),
            // Not Tab.
            (Typed("i", "\t"), CTRL, APART, "\x1b[105;5u"),
            (Typed("c", "\x03"), CTRL, APART, "\x1b[99;5u"),
            (Typed("a", "\x01"), CTRL | SHIFT, APART, "\x1b[97;6u"),
            // What was never in doubt is said as before.
            (Named(NamedKey::Enter), NONE, APART, "\r"),
            (Named(NamedKey::Tab), NONE, APART, "\t"),
            (Named(NamedKey::Backspace), NONE, APART, "\x7f"),
            (Named(NamedKey::ArrowUp), NONE, APART, "\x1b[A"),
            (Named(NamedKey::ArrowUp), CTRL, APART, "\x1b[1;5A"),
            (Typed("a", "a"), NONE, APART, "a"),
            (Typed("a", "A"), SHIFT, APART, "A"),
            (Typed("3", "#"), ALT, APART, "#"),
        ]);
    }

    #[test]
    fn every_key_the_new_way_when_the_program_asks() {
        assert_eq!(named(NamedKey::Enter, NONE, ALL), "\x1b[13u");
        assert_eq!(named(NamedKey::Tab, NONE, ALL), "\x1b[9u");
        assert_eq!(named(NamedKey::Backspace, NONE, ALL), "\x1b[127u");
        assert_eq!(typed("a", "a", NONE, ALL), "\x1b[97u");
        assert_eq!(typed("a", "A", SHIFT, ALL), "\x1b[97;2u");
        assert_eq!(typed("c", "\x03", CTRL, ALL), "\x1b[99;5u");
        // Arrows keep their own sequences.
        assert_eq!(named(NamedKey::ArrowDown, NONE, ALL), "\x1b[B");

        let with_text = Asked {
            with_text: true,
            ..ALL
        };
        assert_eq!(typed("a", "a", NONE, with_text), "\x1b[97;;97u");
        assert_eq!(typed("a", "A", SHIFT, with_text), "\x1b[97;2;65u");
        assert_eq!(typed("c", "\x03", CTRL, with_text), "\x1b[99;5u", "no text");
    }

    #[test]
    fn space_is_a_named_key_that_types_a_character() {
        let space = Key::Named(NamedKey::Space);
        let send = |mods, text: &str, asked| {
            String::from_utf8(bytes(&space, &space, Some(text), mods, asked).expect("bytes"))
                .unwrap()
        };
        assert_eq!(send(NONE, " ", OLD), " ");
        assert_eq!(send(CTRL, "\0", OLD), "\0", "Ctrl+Space is NUL");
        assert_eq!(send(NONE, " ", APART), " ");
        assert_eq!(send(CTRL, "\0", APART), "\x1b[32;5u");
        assert_eq!(send(NONE, " ", ALL), "\x1b[32u");
    }

    #[test]
    fn option_and_the_arrows_the_old_way() {
        // Up and Down have no word of the shell's own.
        assert_eq!(named(NamedKey::ArrowUp, ALT, OLD), "\x1b[1;3A");
        if cfg!(target_os = "macos") {
            assert_eq!(named(NamedKey::ArrowLeft, ALT, OLD), "\x1bb", "back a word");
            assert_eq!(named(NamedKey::ArrowRight, ALT, OLD), "\x1bf");
        } else {
            assert_eq!(named(NamedKey::ArrowLeft, ALT, OLD), "\x1b[1;3D");
        }
        // A program that asked for the new way gets the key itself.
        assert_eq!(named(NamedKey::ArrowLeft, ALT, APART), "\x1b[1;3D");
        assert_eq!(named(NamedKey::ArrowLeft, ALT | SHIFT, OLD), "\x1b[1;4D");
        // Escape is never doubled.
        assert_eq!(named(NamedKey::Escape, ALT, OLD), "\x1b");
    }

    #[test]
    fn every_function_key_has_its_number() {
        let plain: Vec<String> = [
            NamedKey::F1,
            NamedKey::F2,
            NamedKey::F3,
            NamedKey::F4,
            NamedKey::F5,
            NamedKey::F6,
            NamedKey::F7,
            NamedKey::F8,
            NamedKey::F9,
            NamedKey::F10,
            NamedKey::F11,
            NamedKey::F12,
            NamedKey::Insert,
        ]
        .into_iter()
        .map(|key| named(key, NONE, OLD))
        .collect();
        assert_eq!(
            plain,
            [
                "\x1bOP", "\x1bOQ", "\x1bOR", "\x1bOS", "\x1b[15~", "\x1b[17~", "\x1b[18~",
                "\x1b[19~", "\x1b[20~", "\x1b[21~", "\x1b[23~", "\x1b[24~", "\x1b[2~"
            ]
        );
        assert_eq!(named(NamedKey::F3, CTRL, OLD), "\x1b[1;5R");
        assert_eq!(
            named(NamedKey::F3, CTRL, APART),
            "\x1b[13;5~",
            "not a cursor report"
        );
        assert_eq!(named(NamedKey::F4, CTRL, APART), "\x1b[1;5S");
    }

    #[test]
    fn a_character_that_is_not_the_keys_own_is_not_sent_as_the_key() {
        // Option+a types `å`; Caps Lock gives `A` with no Shift held.
        assert_eq!(typed("a", "å", ALT, ALL), "å");
        assert_eq!(typed("3", "#", ALT, ALL), "#");
        assert_eq!(typed("a", "A", NONE, ALL), "A");
        let with_text = Asked {
            with_text: true,
            ..ALL
        };
        assert_eq!(typed("a", "å", ALT, with_text), "\x1b[97;;229u");
        // The code is the bare key's, lower case, whatever case the
        // system reports it in.
        assert_eq!(typed("A", "\x01", CTRL, APART), "\x1b[97;5u");
        // Option is not sent as Alt for a key that types.
        assert_eq!(typed("a", "\x01", CTRL | ALT, APART), "\x1b[97;5u");
    }

    #[test]
    fn keys_that_send_nothing() {
        let shift = Key::Named(NamedKey::Shift);
        assert_eq!(bytes(&shift, &shift, None, SHIFT, OLD), None);
        let dead = Key::Dead(None);
        assert_eq!(bytes(&dead, &dead, None, NONE, ALL), None);
        let a = Key::Character("a".into());
        assert_eq!(bytes(&a, &a, Some(""), NONE, OLD), None);
    }
}
