use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::{Asked, Keyboard, OptionAsAlt, key_bytes};

// A Mac's as the default settings have it: Option types characters.
pub(crate) const MAC: Keyboard = Keyboard::Mac(OptionAsAlt::Neither);
pub(crate) const MAC_LEFT: Keyboard = Keyboard::Mac(OptionAsAlt::Left);
pub(crate) const MAC_RIGHT: Keyboard = Keyboard::Mac(OptionAsAlt::Right);
pub(crate) const MAC_BOTH: Keyboard = Keyboard::Mac(OptionAsAlt::Both);
pub(crate) const LINUX: Keyboard = Keyboard::Linux;
pub(crate) const MACS: [Keyboard; 4] = [MAC, MAC_LEFT, MAC_RIGHT, MAC_BOTH];
pub(crate) const KEYBOARDS: [Keyboard; 5] = [LINUX, MAC, MAC_LEFT, MAC_RIGHT, MAC_BOTH];

pub(crate) const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
pub(crate) const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
pub(crate) const CTRL: Modifiers = Modifiers {
    control: true,
    ..NONE
};
pub(crate) const ALT: Modifiers = Modifiers { alt: true, ..NONE };
const CMD: Modifiers = Modifiers {
    super_key: true,
    ..NONE
};
pub(crate) const CTRL_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..CTRL
};
pub(crate) const CTRL_ALT: Modifiers = Modifiers { alt: true, ..CTRL };
pub(crate) const ALT_SHIFT: Modifiers = Modifiers { shift: true, ..ALT };

pub(crate) const OLD: Asked = Asked {
    app_cursor: false,
    tell_apart: false,
    all_keys: false,
    with_text: false,
};
pub(crate) const APP_CURSOR: Asked = Asked {
    app_cursor: true,
    ..OLD
};
pub(crate) const APART: Asked = Asked {
    tell_apart: true,
    ..OLD
};
pub(crate) const ALL: Asked = Asked {
    tell_apart: true,
    all_keys: true,
    ..OLD
};
pub(crate) const WITH_TEXT: Asked = Asked {
    with_text: true,
    ..ALL
};

fn pressed(logical: Key, unmodified: Key, text: Option<&str>) -> KeyInput {
    KeyInput {
        logical,
        unmodified,
        text: text.map(str::to_owned),
        press: Press::Pressed,
        repeat: false,
    }
}

fn named_key(key: NamedKey) -> KeyInput {
    pressed(Key::Named(key), Key::Named(key), None)
}

// The bare key, then what the press types.
pub(crate) fn typed_key(plain: &str, text: &str) -> KeyInput {
    pressed(
        Key::Character(text.to_owned()),
        Key::Character(plain.to_owned()),
        Some(text),
    )
}

pub(crate) fn space(text: &str) -> KeyInput {
    pressed(
        Key::Named(NamedKey::Space),
        Key::Named(NamedKey::Space),
        Some(text),
    )
}

// What a key sends on every keyboard, a Mac's with each choice of
// its Option keys and Linux's: every test that goes through here
// holds them all to the same bytes, whatever machine runs it. What
// differs is asked for by keyboard: Option with Left or Right
// (`sent_on`), and Alt with a key that types (`typed_on`, and
// `alt.rs`).
fn bytes(key: &KeyInput, held: Modifiers, asked: Asked) -> Option<Vec<u8>> {
    let on_linux = key_bytes(key, held, LINUX, asked);
    for mac in MACS {
        let on_a_mac = key_bytes(key, held, mac, asked);
        assert_eq!(on_a_mac, on_linux, "{mac:?}: {key:?}, {held:?}, {asked:?}");
    }
    on_linux
}

pub(crate) fn text_of(bytes: Option<Vec<u8>>, key: &KeyInput) -> String {
    let bytes = bytes.unwrap_or_else(|| panic!("{key:?} sends nothing"));
    String::from_utf8(bytes).unwrap_or_else(|error| panic!("{error}"))
}

fn sent(key: &KeyInput, held: Modifiers, asked: Asked) -> String {
    text_of(bytes(key, held, asked), key)
}

fn sent_on(keyboard: Keyboard, key: NamedKey, held: Modifiers, asked: Asked) -> String {
    let key = named_key(key);
    text_of(key_bytes(&key, held, keyboard, asked), &key)
}

fn named(key: NamedKey, held: Modifiers, asked: Asked) -> String {
    sent(&named_key(key), held, asked)
}

fn typed(plain: &str, text: &str, held: Modifiers, asked: Asked) -> String {
    sent(&typed_key(plain, text), held, asked)
}

pub(crate) fn typed_on(
    keyboard: Keyboard,
    (plain, text): (&str, &str),
    held: Modifiers,
    asked: Asked,
) -> String {
    let key = typed_key(plain, text);
    text_of(key_bytes(&key, held, keyboard, asked), &key)
}

#[derive(Debug)]
enum Pressed {
    Named(NamedKey),
    Typed(&'static str, &'static str),
}
use Pressed::{Named, Typed};

fn check_sent(cases: &[(Pressed, Modifiers, Asked, &str)]) {
    for (press, held, asked, want) in cases {
        let sent = match press {
            Named(key) => named(*key, *held, *asked),
            Typed(plain, text) => typed(plain, text, *held, *asked),
        };
        assert_eq!(sent, *want, "{press:?} with {held:?}, {asked:?}");
    }
}

#[test]
fn the_old_way_plain_keys() {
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
        (Named(NamedKey::ArrowUp), NONE, APP_CURSOR, "\x1bOA"),
        (Named(NamedKey::Home), NONE, APP_CURSOR, "\x1bOH"),
        (Named(NamedKey::PageUp), NONE, APP_CURSOR, "\x1b[5~"),
    ]);
    // A Mac's Option types a character.
    assert_eq!(typed_on(MAC, ("3", "#"), ALT, OLD), "#");
}

#[test]
fn every_arrow_home_and_end_follow_the_cursor_key_mode_and_no_other_key_does() {
    let cursor_keys = [
        (NamedKey::ArrowUp, 'A'),
        (NamedKey::ArrowDown, 'B'),
        (NamedKey::ArrowRight, 'C'),
        (NamedKey::ArrowLeft, 'D'),
        (NamedKey::Home, 'H'),
        (NamedKey::End, 'F'),
    ];
    for (key, letter) in cursor_keys {
        assert_eq!(named(key, NONE, OLD), format!("\x1b[{letter}"), "{key:?}");
        assert_eq!(
            named(key, NONE, APP_CURSOR),
            format!("\x1bO{letter}"),
            "{key:?}"
        );
    }
    for key in [
        NamedKey::F1,
        NamedKey::F4,
        NamedKey::F5,
        NamedKey::Insert,
        NamedKey::Delete,
        NamedKey::PageDown,
        NamedKey::Enter,
        NamedKey::Tab,
        NamedKey::Backspace,
        NamedKey::Escape,
    ] {
        assert_eq!(
            named(key, NONE, APP_CURSOR),
            named(key, NONE, OLD),
            "{key:?}"
        );
    }
    assert_eq!(typed("a", "a", NONE, APP_CURSOR), "a");
}

#[test]
fn the_old_way_with_a_modifier_held() {
    assert_eq!(named(NamedKey::Tab, SHIFT, OLD), "\x1b[Z");
    assert_eq!(named(NamedKey::ArrowRight, CTRL, OLD), "\x1b[1;5C");
    assert_eq!(named(NamedKey::ArrowLeft, SHIFT, OLD), "\x1b[1;2D");
    assert_eq!(named(NamedKey::ArrowUp, ALT, OLD), "\x1b[1;3A");
    assert_eq!(named(NamedKey::ArrowUp, CTRL_SHIFT, OLD), "\x1b[1;6A");
    assert_eq!(named(NamedKey::Delete, CTRL, OLD), "\x1b[3;5~");
    assert_eq!(named(NamedKey::F5, SHIFT, OLD), "\x1b[15;2~");
    assert_eq!(named(NamedKey::F2, CTRL, OLD), "\x1b[1;5Q");
    assert_eq!(named(NamedKey::Enter, ALT, OLD), "\x1b\r");
    assert_eq!(named(NamedKey::Backspace, ALT, OLD), "\x1b\x7f");
    // A modified arrow has one form whatever the cursor-key mode.
    assert_eq!(named(NamedKey::ArrowRight, CTRL, APP_CURSOR), "\x1b[1;5C");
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
        (Typed("a", "\x01"), CTRL_SHIFT, APART, "\x1b[97;6u"),
        // What was never in doubt is said as before.
        (Named(NamedKey::Enter), NONE, APART, "\r"),
        (Named(NamedKey::Tab), NONE, APART, "\t"),
        (Named(NamedKey::Backspace), NONE, APART, "\x7f"),
        (Named(NamedKey::ArrowUp), NONE, APART, "\x1b[A"),
        (Named(NamedKey::ArrowUp), CTRL, APART, "\x1b[1;5A"),
        (Typed("a", "a"), NONE, APART, "a"),
        (Typed("a", "A"), SHIFT, APART, "A"),
    ]);
    assert_eq!(typed_on(MAC, ("3", "#"), ALT, APART), "#");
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

    assert_eq!(typed("a", "a", NONE, WITH_TEXT), "\x1b[97;;97u");
    assert_eq!(typed("a", "A", SHIFT, WITH_TEXT), "\x1b[97;2;65u");
    assert_eq!(typed("c", "\x03", CTRL, WITH_TEXT), "\x1b[99;5u", "no text");
}

#[test]
fn space_is_a_named_key_that_types_a_character() {
    assert_eq!(sent(&space(" "), NONE, OLD), " ");
    assert_eq!(sent(&space("\0"), CTRL, OLD), "\0", "Ctrl+Space is NUL");
    assert_eq!(sent(&space(" "), NONE, APART), " ");
    assert_eq!(sent(&space("\0"), CTRL, APART), "\x1b[32;5u");
    assert_eq!(sent(&space(" "), NONE, ALL), "\x1b[32u");
}

#[test]
fn option_and_the_arrows_the_old_way() {
    // Up and Down have no word of the shell's own.
    assert_eq!(named(NamedKey::ArrowUp, ALT, OLD), "\x1b[1;3A");
    assert_eq!(named(NamedKey::ArrowDown, ALT, OLD), "\x1b[1;3B");
    // Escape is never doubled.
    assert_eq!(named(NamedKey::Escape, ALT, OLD), "\x1b");
}

// Readline and zsh know `ESC b` and `ESC f` out of the box, as
// Terminal.app sends them. Only a Mac's Option, alone, with Left or
// Right, the old way, is said so, whichever Option keys the settings
// make Alt: every other case is the key itself, the same on both
// platforms.
#[test]
fn option_with_left_or_right_is_back_and_forward_a_word_on_a_mac_and_the_key_itself_on_linux() {
    for mac in MACS {
        assert_eq!(sent_on(mac, NamedKey::ArrowLeft, ALT, OLD), "\x1bb");
        assert_eq!(sent_on(mac, NamedKey::ArrowRight, ALT, OLD), "\x1bf");
        assert_eq!(sent_on(mac, NamedKey::ArrowLeft, ALT, APP_CURSOR), "\x1bb");
    }
    assert_eq!(sent_on(LINUX, NamedKey::ArrowLeft, ALT, OLD), "\x1b[1;3D");
    assert_eq!(sent_on(LINUX, NamedKey::ArrowRight, ALT, OLD), "\x1b[1;3C");
    for arrow in [NamedKey::ArrowLeft, NamedKey::ArrowRight] {
        // A program that asked for the new way gets the key itself.
        for asked in [APART, ALL, WITH_TEXT] {
            assert!(
                named(arrow, ALT, asked).starts_with("\x1b[1;3"),
                "{arrow:?}"
            );
        }
        for held in [ALT_SHIFT, CTRL_ALT, NONE, SHIFT, CTRL] {
            let _same_on_both = named(arrow, held, OLD);
        }
    }
    assert_eq!(named(NamedKey::ArrowLeft, ALT_SHIFT, OLD), "\x1b[1;4D");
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
    assert_eq!(typed_on(MAC, ("a", "å"), ALT, ALL), "å");
    assert_eq!(typed_on(MAC, ("3", "#"), ALT, ALL), "#");
    assert_eq!(typed("a", "A", NONE, ALL), "A");
    assert_eq!(typed_on(MAC, ("a", "å"), ALT, WITH_TEXT), "\x1b[97;;229u");
    // The code is the bare key's, lower case, whatever case the
    // system reports it in.
    assert_eq!(typed("A", "\x01", CTRL, APART), "\x1b[97;5u");
    // Option that types is not sent as Alt for a key that types.
    assert_eq!(typed_on(MAC, ("a", "\x01"), CTRL_ALT, APART), "\x1b[97;5u");
}

#[test]
fn keys_that_send_nothing() {
    let shift = named_key(NamedKey::Shift);
    assert_eq!(bytes(&shift, SHIFT, OLD), None);
    let dead = pressed(Key::Dead(None), Key::Dead(None), None);
    assert_eq!(bytes(&dead, NONE, ALL), None);
    assert_eq!(bytes(&typed_key("a", ""), NONE, OLD), None);
    let unnamed = pressed(Key::Unidentified, Key::Unidentified, None);
    assert_eq!(bytes(&unnamed, NONE, OLD), None);
    for lock in [NamedKey::CapsLock, NamedKey::Control, NamedKey::Other] {
        assert_eq!(bytes(&named_key(lock), NONE, ALL), None, "{lock:?}");
    }
}

// Cmd is Flux's own: a chord with it is an action or nothing, and
// no part of it reaches the program.
#[test]
fn nothing_is_sent_with_cmd_held_whatever_the_key_and_whatever_was_asked() {
    let keys = [
        typed_key("k", "k"),
        typed_key("c", "\x03"),
        space(" "),
        named_key(NamedKey::Enter),
        named_key(NamedKey::Backspace),
        named_key(NamedKey::Escape),
        named_key(NamedKey::ArrowLeft),
        named_key(NamedKey::F5),
    ];
    for key in &keys {
        for asked in [OLD, APP_CURSOR, APART, ALL, WITH_TEXT] {
            for with in [NONE, SHIFT, CTRL, ALT, CTRL_SHIFT] {
                let held = Modifiers {
                    super_key: true,
                    ..with
                };
                assert_eq!(bytes(key, held, asked), None, "{key:?}, {held:?}");
            }
            assert_eq!(bytes(key, CMD, asked), None, "{key:?}");
            assert!(bytes(key, NONE, asked).is_some(), "{key:?} with none");
        }
    }
}

#[test]
fn a_key_let_go_sends_nothing_and_a_key_held_down_sends_again() {
    for key in [typed_key("a", "a"), named_key(NamedKey::ArrowUp)] {
        let let_go = KeyInput {
            press: Press::Released,
            ..key.clone()
        };
        let held_down = KeyInput {
            repeat: true,
            ..key.clone()
        };
        for asked in [OLD, ALL] {
            assert_eq!(bytes(&let_go, NONE, asked), None);
            assert_eq!(bytes(&held_down, NONE, asked), bytes(&key, NONE, asked));
        }
    }
}

#[test]
fn nothing_is_asked_until_a_program_asks() {
    assert_eq!(Asked::default(), OLD);
}
