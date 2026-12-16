//! Tests of the bytes a key press sends, in the old form and the new.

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
        String::from_utf8(bytes(&space, &space, Some(text), mods, asked).expect("bytes")).unwrap()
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
            "\x1bOP", "\x1bOQ", "\x1bOR", "\x1bOS", "\x1b[15~", "\x1b[17~", "\x1b[18~", "\x1b[19~",
            "\x1b[20~", "\x1b[21~", "\x1b[23~", "\x1b[24~", "\x1b[2~"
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
