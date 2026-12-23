use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};

use crate::constants::{
    ALT_HELD, CONTROL_HELD, CONTROL_KEYS, CSI, CSI_LEAD, CURSOR_KEY_LETTERS, ESCAPE, F3_LETTER,
    F3_NUMBER, MAC_OPTION_ARROWS, OLD_FORMS, SHIFT_HELD, SHIFT_TAB, SPACE_TYPED, SS3_LEAD,
};
use crate::keyboard::{Keyboard, OptionAsAlt};

// What the program in a terminal has asked of the keyboard. There
// are two ways of saying a key. The old one (xterm's) sends a key
// that types as its character and a key that does not as an escape
// sequence, a modifier held with it as a number in the sequence
// (`CSI 1 ; 5 C` is Ctrl+Right). It cannot tell Shift+Enter from
// Enter, or Ctrl+I from Tab. The newer one, the Kitty keyboard
// protocol, a program turns on when it wants it:
// `CSI code ; modifiers u`. Flux speaks the two parts of it that
// programs ask for in practice, "tell keys apart" and "say every key
// this way", and neither key releases nor alternate layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate thing a program may ask of the keyboard, set on its own"
)]
pub struct Asked {
    // The arrows, Home and End as `ESC O A`, not `ESC [ A` (DECCKM).
    pub app_cursor: bool,
    // Keys the old way cannot tell apart are sent the new way.
    pub tell_apart: bool,
    // Every key is sent the new way, a key that types too.
    pub all_keys: bool,
    // With `all_keys`, the text a key types is sent along with it.
    pub with_text: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Old {
    // `CSI number ~`.
    Tilde(u8),
    // `CSI 1 ; modifiers letter`, and `CSI letter` or `SS3 letter`
    // with no modifier held.
    Letter(u8),
}

// The bytes one key sends the program, with `held` held, or none: a
// modifier by itself, a key Flux has no word for.
#[must_use]
pub fn key_bytes(
    key: &KeyInput,
    held: Modifiers,
    keyboard: Keyboard,
    asked: Asked,
) -> Option<Vec<u8>> {
    // Cmd is Flux's own: nothing of a chord with it reaches vim or a
    // running command. A key let go sends nothing, as Flux speaks no
    // part of the newer way that says one was.
    if held.super_key || key.press == Press::Released {
        return None;
    }
    if let Key::Named(named) = &key.logical {
        if let Some(byte) = control_byte(*named) {
            return Some(control_key(*named, byte, held, asked));
        }
        if let Some(form) = old_form(*named) {
            return Some(named_key(*named, form, number_of(held), keyboard, asked));
        }
    }
    // A named key with neither comes this far: Space, which types a
    // character as a letter does.
    character_key(&key.unmodified, key.text.as_deref(), held, keyboard, asked)
}

const fn number_of(held: Modifiers) -> u8 {
    let mut number = 0_u8;
    if held.shift {
        number |= SHIFT_HELD;
    }
    if held.alt {
        number |= ALT_HELD;
    }
    if held.control {
        number |= CONTROL_HELD;
    }
    number
}

fn control_byte(named: NamedKey) -> Option<u8> {
    CONTROL_KEYS
        .iter()
        .find(|(key, _)| *key == named)
        .map(|&(_, byte)| byte)
}

fn old_form(named: NamedKey) -> Option<Old> {
    OLD_FORMS
        .iter()
        .find(|(key, _)| *key == named)
        .map(|&(_, form)| form)
}

fn mac_option_arrow(named: NamedKey) -> Option<&'static [u8]> {
    MAC_OPTION_ARROWS
        .iter()
        .find(|(key, _)| *key == named)
        .map(|&(_, bytes)| bytes)
}

// The modifiers are left out when none is held.
fn new_form(code: u32, number: u8, text: Option<&str>) -> Vec<u8> {
    let mut out = format!("{CSI}{code}");
    let text: Vec<String> = text
        .into_iter()
        .flat_map(str::chars)
        .map(|typed| u32::from(typed).to_string())
        .collect();
    if number != 0 || !text.is_empty() {
        out.push(';');
        if number != 0 {
            out.push_str(&(number + 1).to_string());
        }
    }
    if !text.is_empty() {
        out.push(';');
        out.push_str(&text.join(":"));
    }
    out.push('u');
    out.into_bytes()
}

fn control_key(named: NamedKey, byte: u8, held: Modifiers, asked: Asked) -> Vec<u8> {
    let number = number_of(held);
    // Told apart: Escape always, as it starts every sequence, and
    // the others when a modifier is held, as Shift+Enter is not
    // Enter.
    let escape = named == NamedKey::Escape;
    if asked.all_keys || (asked.tell_apart && (escape || number != 0)) {
        return new_form(u32::from(byte), number, None);
    }
    match (named, held.shift, held.alt) {
        (NamedKey::Tab, true, _) => SHIFT_TAB.to_vec(),
        // Alt is said with an escape in front, and Escape is never
        // doubled. What the old way cannot say besides is said as
        // the plain key.
        (_, _, true) if !escape => vec![ESCAPE, byte],
        _ => vec![byte],
    }
}

fn named_key(named: NamedKey, form: Old, number: u8, keyboard: Keyboard, asked: Asked) -> Vec<u8> {
    let new_way = asked.tell_apart || asked.all_keys;
    if matches!(keyboard, Keyboard::Mac(_))
        && !new_way
        && number == ALT_HELD
        && let Some(bytes) = mac_option_arrow(named)
    {
        return bytes.to_vec();
    }
    match form {
        Old::Tilde(tilde) if number == 0 => format!("{CSI}{tilde}~").into_bytes(),
        Old::Tilde(tilde) => format!("{CSI}{tilde};{}~", number + 1).into_bytes(),
        Old::Letter(letter) if number == 0 => {
            let lead = if CURSOR_KEY_LETTERS.contains(&letter) && !asked.app_cursor {
                CSI_LEAD
            } else {
                SS3_LEAD
            };
            vec![ESCAPE, lead, letter]
        }
        Old::Letter(F3_LETTER) if new_way => {
            format!("{CSI}{F3_NUMBER};{}~", number + 1).into_bytes()
        }
        // A modified arrow has this one form whatever the cursor-key
        // mode.
        Old::Letter(letter) => format!("{CSI}1;{}{}", number + 1, char::from(letter)).into_bytes(),
    }
}

// The new way names a key by the character of the bare key, lower
// case: Ctrl+Shift+A is `a` with two modifiers.
fn code_of(plain: &Key) -> Option<char> {
    match plain {
        Key::Character(typed) => typed
            .chars()
            .next()
            .map(|first| first.to_lowercase().next().unwrap_or(first)),
        Key::Named(NamedKey::Space) => Some(SPACE_TYPED),
        Key::Named(_) | Key::Dead(_) | Key::Unidentified => None,
    }
}

fn character_key(
    plain: &Key,
    text: Option<&str>,
    held: Modifiers,
    keyboard: Keyboard,
    asked: Asked,
) -> Option<Vec<u8>> {
    let code = code_of(plain);
    let alt = held.alt && alt_is_alt(keyboard, code, text, held);
    // Alt that is not Alt is left out, and the character typed is
    // sent as itself: a Mac's Option types characters (Option+3 is
    // `#` on some layouts).
    let chord = number_of(Modifiers { alt, ..held });
    if let Some(code) = code {
        if asked.all_keys {
            let typed = text.filter(|text| !text.chars().any(char::is_control));
            // A character that is not this key's own, plain or
            // shifted (Option+a types `å`; a composed `é`; Caps
            // Lock): the code would name the wrong key. With its
            // text alongside, the program has it; without, the
            // character is sent as itself. With Alt held as Alt the
            // key is a chord, and is said as the key.
            if let Some(typed) = typed
                && !alt
                && !types_its_own(typed, code, held.shift)
                && !asked.with_text
            {
                return Some(typed.as_bytes().to_vec());
            }
            // A chord with Alt types nothing, so no text goes with
            // it, as none goes with one with Ctrl.
            let alongside = typed.filter(|_| asked.with_text && !alt);
            return Some(new_form(u32::from(code), chord, alongside));
        }
        // Ctrl+I is not Tab, Ctrl+M is not Enter, and Alt+B is not
        // Escape and then B.
        if asked.tell_apart && (held.control || alt) {
            return Some(new_form(u32::from(code), chord, None));
        }
    }
    let text = text.filter(|text| !text.is_empty())?;
    // The old way says Alt with an escape in front, as a key that
    // does not type says it (`control_key`).
    let mut bytes = if alt { vec![ESCAPE] } else { Vec::new() };
    bytes.extend_from_slice(text.as_bytes());
    Some(bytes)
}

// Whether Alt, held with a key that types, is Alt to the program.
fn alt_is_alt(keyboard: Keyboard, code: Option<char>, text: Option<&str>, held: Modifiers) -> bool {
    match keyboard {
        Keyboard::Linux | Keyboard::Mac(OptionAsAlt::Both) => true,
        Keyboard::Mac(OptionAsAlt::Neither) => false,
        // The encoder is told that an Option is held and not
        // which. The window has the system leave out what the
        // Option that is Alt would have typed, so that one is known
        // by the text: the key's own character, in either case
        // whatever Shift is, as Caps Lock gives a capital with none
        // held and the Option that types gives a key's own letter
        // in neither (Option+B is `∫`, with Shift `ı`). The limit:
        // on a layout where the other Option types a key's own
        // character, that one is sent as Alt for it too. With
        // Control held the system leaves nothing out for either,
        // and neither types a character: the text is the control
        // character whichever is down, so either is Alt.
        Keyboard::Mac(OptionAsAlt::Left | OptionAsAlt::Right) => {
            code.zip(text).is_some_and(|(code, typed)| {
                is_its_own_in_either_case(typed, code)
                    || (held.control && is_a_control_character(typed))
            })
        }
    }
}

// Whether `typed` is the one character of the key whose code is
// `code`: that character, or with Shift held its capital.
fn types_its_own(typed: &str, code: char, shift: bool) -> bool {
    let mut characters = typed.chars();
    match (characters.next(), characters.next()) {
        (Some(only), None) => only == code || (shift && only.to_lowercase().next() == Some(code)),
        _ => false,
    }
}

fn is_its_own_in_either_case(typed: &str, code: char) -> bool {
    types_its_own(typed, code, true)
}

fn is_a_control_character(typed: &str) -> bool {
    let mut characters = typed.chars();
    matches!((characters.next(), characters.next()), (Some(only), None) if only.is_control())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use flux_input::{Modifiers, NamedKey};

    use super::number_of;
    use crate::constants::{CONTROL_KEYS, MAC_OPTION_ARROWS, OLD_FORMS};

    // The tables are searched from their first row, so a key in one
    // twice, or in both, would have a row that is never read.
    #[test]
    fn no_key_has_two_rows_in_the_tables_of_what_a_key_sends() {
        let keys: Vec<NamedKey> = CONTROL_KEYS
            .iter()
            .map(|&(key, _)| key)
            .chain(OLD_FORMS.iter().map(|&(key, _)| key))
            .collect();
        let apart: HashSet<NamedKey> = keys.iter().copied().collect();
        assert_eq!(apart.len(), keys.len());
        for (arrow, _) in MAC_OPTION_ARROWS {
            assert!(OLD_FORMS.iter().any(|&(key, _)| key == arrow));
        }
    }

    #[test]
    fn cmd_has_no_part_in_the_number_of_the_modifiers_held() {
        let all = Modifiers {
            shift: true,
            control: true,
            alt: true,
            super_key: true,
        };
        assert_eq!(number_of(all), 7);
        let cmd = Modifiers {
            super_key: true,
            ..Modifiers::default()
        };
        assert_eq!(number_of(cmd), 0);
    }
}
