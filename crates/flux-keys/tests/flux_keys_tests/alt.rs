use flux_input::{KeyInput, Modifiers};
use flux_keys::{Asked, Keyboard, key_bytes};

use crate::key_bytes::{
    ALL, ALT, ALT_SHIFT, APART, APP_CURSOR, CTRL, CTRL_ALT, CTRL_SHIFT, KEYBOARDS, LINUX, MAC,
    MAC_BOTH, MAC_LEFT, MAC_RIGHT, NONE, OLD, SHIFT, WITH_TEXT, space, text_of, typed_key,
};

// The bare key and what the press typed, or the space bar and what
// it typed.
#[derive(Clone, Copy, Debug)]
enum Pressed {
    Typed(&'static str, &'static str),
    Space(&'static str),
}
use Pressed::{Space, Typed};

impl Pressed {
    fn key(self) -> KeyInput {
        match self {
            Typed(plain, text) => typed_key(plain, text),
            Space(text) => space(text),
        }
    }
}

// What one press sends by who reads Alt how. Where Alt is always
// Alt: Linux, and a Mac with both Option keys as Alt. Where it never
// is: a Mac whose Option keys type. And a Mac with one Option as
// Alt, which the encoder is not told the side of: the two are held
// to the same bytes.
#[derive(Debug)]
struct Row {
    pressed: Pressed,
    held: Modifiers,
    asked: Asked,
    always: &'static str,
    never: &'static str,
    one_side: &'static str,
}

const fn row(
    pressed: Pressed,
    (held, asked): (Modifiers, Asked),
    [always, never, one_side]: [&'static str; 3],
) -> Row {
    Row {
        pressed,
        held,
        asked,
        always,
        never,
        one_side,
    }
}

fn sent_on(keyboard: Keyboard, row: &Row) -> String {
    let key = row.pressed.key();
    text_of(key_bytes(&key, row.held, keyboard, row.asked), &key)
}

fn check(rows: &[Row]) {
    for row in rows {
        for (keyboard, want) in [
            (LINUX, row.always),
            (MAC_BOTH, row.always),
            (MAC, row.never),
            (MAC_LEFT, row.one_side),
            (MAC_RIGHT, row.one_side),
        ] {
            assert_eq!(sent_on(keyboard, row), want, "{keyboard:?}: {row:?}");
        }
    }
}

// The system has left out what Option would have typed: the text is
// the key's own, and with one Option as Alt that says it was the
// one.
#[test]
fn alt_with_a_key_that_types_its_own_character_is_an_escape_and_the_character() {
    check(&[
        row(Typed("b", "b"), (ALT, OLD), ["\x1bb", "b", "\x1bb"]),
        row(Typed("b", "B"), (ALT_SHIFT, OLD), ["\x1bB", "B", "\x1bB"]),
        row(Typed("1", "1"), (ALT, OLD), ["\x1b1", "1", "\x1b1"]),
        row(Typed("/", "/"), (ALT, OLD), ["\x1b/", "/", "\x1b/"]),
        row(Space(" "), (ALT, OLD), ["\x1b ", " ", "\x1b "]),
        // The cursor-key mode is the arrows' and no letter's.
        row(Typed("b", "b"), (ALT, APP_CURSOR), ["\x1bb", "b", "\x1bb"]),
        // Caps Lock: a capital with no Shift held, and the small
        // letter with it. The Option that types gives a key's own
        // letter in neither case, so it is the key's own in both.
        row(Typed("b", "B"), (ALT, OLD), ["\x1bB", "B", "\x1bB"]),
        row(Typed("b", "b"), (ALT_SHIFT, OLD), ["\x1bb", "b", "\x1bb"]),
        row(
            Typed("b", "B"),
            (ALT, APART),
            ["\x1b[98;3u", "B", "\x1b[98;3u"],
        ),
    ]);
}

// What a Mac's Option types (`∫` with B, `ı` with Shift too, `¡`
// with 1, a space that does not break): with one Option as Alt it
// was the other one's, and is sent as it is.
#[test]
fn a_character_option_typed_is_sent_as_it_is_but_where_alt_is_always_alt() {
    check(&[
        row(Typed("b", "∫"), (ALT, OLD), ["\x1b∫", "∫", "∫"]),
        row(Typed("b", "ı"), (ALT_SHIFT, OLD), ["\x1bı", "ı", "ı"]),
        row(Typed("1", "¡"), (ALT, OLD), ["\x1b¡", "¡", "¡"]),
        row(
            Space("\u{a0}"),
            (ALT, OLD),
            ["\x1b\u{a0}", "\u{a0}", "\u{a0}"],
        ),
    ]);
}

// With Control held the system leaves nothing out for either Option,
// and neither types a character: the text is the control character
// whichever is down, so with one Option as Alt either is Alt.
#[test]
fn ctrl_and_alt_with_a_letter_is_an_escape_and_the_control_character() {
    check(&[
        row(
            Typed("c", "\x03"),
            (CTRL_ALT, OLD),
            ["\x1b\x03", "\x03", "\x1b\x03"],
        ),
        row(Space("\0"), (CTRL_ALT, OLD), ["\x1b\0", "\0", "\x1b\0"]),
        // A character all the same is some layout's own, and is
        // sent as it is.
        row(Typed("c", "ç"), (CTRL_ALT, OLD), ["\x1bç", "ç", "ç"]),
        // The control character says nothing with no Control held.
        row(Typed("c", "\x03"), (ALT, OLD), ["\x1b\x03", "\x03", "\x03"]),
    ]);
}

#[test]
fn told_apart_alt_is_in_the_number_where_it_is_alt_and_left_out_where_it_is_not() {
    check(&[
        row(
            Typed("b", "b"),
            (ALT, APART),
            ["\x1b[98;3u", "b", "\x1b[98;3u"],
        ),
        row(
            Typed("b", "B"),
            (ALT_SHIFT, APART),
            ["\x1b[98;4u", "B", "\x1b[98;4u"],
        ),
        row(
            Typed("c", "\x03"),
            (CTRL_ALT, APART),
            ["\x1b[99;7u", "\x1b[99;5u", "\x1b[99;7u"],
        ),
        row(Space(" "), (ALT, APART), ["\x1b[32;3u", " ", "\x1b[32;3u"]),
        row(Typed("b", "∫"), (ALT, APART), ["\x1b[98;3u", "∫", "∫"]),
    ]);
}

#[test]
fn every_key_the_new_way_alt_is_in_the_number_where_it_is_alt_and_left_out_where_it_is_not() {
    check(&[
        row(
            Typed("b", "b"),
            (ALT, ALL),
            ["\x1b[98;3u", "\x1b[98u", "\x1b[98;3u"],
        ),
        row(
            Typed("b", "B"),
            (ALT_SHIFT, ALL),
            ["\x1b[98;4u", "\x1b[98;2u", "\x1b[98;4u"],
        ),
        row(
            Typed("c", "\x03"),
            (CTRL_ALT, ALL),
            ["\x1b[99;7u", "\x1b[99;5u", "\x1b[99;7u"],
        ),
        // Where Alt is Alt the key is a chord, said as the key
        // whatever the system gave as its text.
        row(Typed("b", "∫"), (ALT, ALL), ["\x1b[98;3u", "∫", "∫"]),
    ]);
}

// A chord with Alt types nothing, so no text goes with it. Where
// Option typed the character, it goes along as any typed text does.
#[test]
fn text_goes_with_a_key_only_where_alt_is_not_alt() {
    check(&[
        row(
            Typed("b", "b"),
            (ALT, WITH_TEXT),
            ["\x1b[98;3u", "\x1b[98;;98u", "\x1b[98;3u"],
        ),
        row(
            Typed("b", "∫"),
            (ALT, WITH_TEXT),
            ["\x1b[98;3u", "\x1b[98;;8747u", "\x1b[98;;8747u"],
        ),
    ]);
}

#[test]
fn with_no_alt_held_every_keyboard_sends_the_same() {
    let keys = [
        Typed("b", "b"),
        Typed("b", "B"),
        Typed("b", "∫"),
        Typed("c", "\x03"),
        Typed("1", "1"),
        Space(" "),
        Space("\0"),
    ];
    for pressed in keys {
        let key = pressed.key();
        for held in [NONE, SHIFT, CTRL, CTRL_SHIFT] {
            for asked in [OLD, APP_CURSOR, APART, ALL, WITH_TEXT] {
                let on_linux = key_bytes(&key, held, LINUX, asked);
                assert!(on_linux.is_some(), "{pressed:?}, {held:?}, {asked:?}");
                for keyboard in KEYBOARDS {
                    assert_eq!(
                        key_bytes(&key, held, keyboard, asked),
                        on_linux,
                        "{keyboard:?}: {pressed:?}, {held:?}, {asked:?}"
                    );
                }
            }
        }
    }
    assert_eq!(
        key_bytes(&typed_key("b", "b"), NONE, LINUX, OLD),
        Some(b"b".to_vec())
    );
    assert_eq!(
        key_bytes(&typed_key("c", "\x03"), CTRL, MAC_BOTH, OLD),
        Some(vec![3])
    );
}

// Alt adds nothing to a key that sent nothing.
#[test]
fn alt_with_a_key_that_typed_nothing_sends_nothing_the_old_way() {
    for keyboard in KEYBOARDS {
        for text in [typed_key("b", ""), space("")] {
            assert_eq!(key_bytes(&text, ALT, keyboard, OLD), None, "{keyboard:?}");
        }
    }
}
