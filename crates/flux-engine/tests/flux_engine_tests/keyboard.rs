use std::rc::Rc;

use flux_config::Config;
use flux_engine::{Router, StateStart};
use flux_input::{Composed, Input, Key, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::{Keyboard, Keymap, OptionAsAlt};
use flux_testscene::{named, typed};

use crate::drive::{Drive as _, WINDOW, any_moment, start_with};
use crate::fakes::{NotingShells, ShellsRecord};

const ALT: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: true,
    super_key: false,
};

const KEYBOARDS: [Keyboard; 5] = [
    Keyboard::Linux,
    Keyboard::Mac(OptionAsAlt::Neither),
    Keyboard::Mac(OptionAsAlt::Left),
    Keyboard::Mac(OptionAsAlt::Right),
    Keyboard::Mac(OptionAsAlt::Both),
];

// A router handed `keyboard`, whatever machine runs the test, with
// Alt held. No key is a chord of Flux's: the default keymap is the
// platform's, and has chords with Alt in them.
fn with_alt_held_on(keyboard: Keyboard) -> (Router, Rc<ShellsRecord>) {
    let (shells, record) = NotingShells::new();
    let start = StateStart {
        keyboard,
        ..start_with(
            WINDOW,
            Keymap::new(&[]),
            Config::default().sidebar,
            Box::new(shells),
        )
    };
    let mut router = Router::new(start, any_moment());
    assert!(!router.given(Input::Modifiers(ALT)));
    (router, record)
}

// What the shell of the one pane was sent for `input`.
fn sent_for(router: &mut Router, shells: &ShellsRecord, input: Input) -> String {
    assert!(
        !router.given(input),
        "what is typed draws nothing by itself"
    );
    let bytes: Vec<u8> = shells
        .sent()
        .into_iter()
        .flat_map(|(_, bytes)| bytes)
        .collect();
    String::from_utf8(bytes).unwrap_or_else(|error| panic!("{error}"))
}

// The B key with a Mac's Option that types.
fn b_typing_an_integral() -> KeyInput {
    KeyInput {
        logical: Key::Character("∫".to_owned()),
        unmodified: Key::Character("b".to_owned()),
        text: Some("∫".to_owned()),
        press: Press::Pressed,
        repeat: false,
    }
}

// Before the keyboard was a value handed in, the engine named the
// platform it was built for, and this could be asked of one only.
#[test]
fn a_panes_key_is_turned_into_bytes_by_the_keyboard_the_router_was_handed() {
    for (keyboard, alt_left, alt_b, option_b) in [
        (Keyboard::Linux, "\x1b[1;3D", "\x1bb", "\x1b∫"),
        (Keyboard::Mac(OptionAsAlt::Neither), "\x1bb", "b", "∫"),
        (Keyboard::Mac(OptionAsAlt::Left), "\x1bb", "\x1bb", "∫"),
        (Keyboard::Mac(OptionAsAlt::Right), "\x1bb", "\x1bb", "∫"),
        (Keyboard::Mac(OptionAsAlt::Both), "\x1bb", "\x1bb", "\x1b∫"),
    ] {
        let (mut router, shells) = with_alt_held_on(keyboard);
        let left = Input::Key(named(NamedKey::ArrowLeft));
        assert_eq!(
            sent_for(&mut router, &shells, left),
            alt_left,
            "{keyboard:?}"
        );
        let b = Input::Key(typed("b"));
        assert_eq!(sent_for(&mut router, &shells, b), alt_b, "{keyboard:?}");
        let integral = Input::Key(b_typing_an_integral());
        assert_eq!(
            sent_for(&mut router, &shells, integral),
            option_b,
            "{keyboard:?}"
        );
    }
}

#[test]
fn text_an_input_method_made_is_never_alt_whatever_the_keyboard_and_whatever_is_held() {
    for keyboard in KEYBOARDS {
        let (mut router, shells) = with_alt_held_on(keyboard);
        let composed = Input::Composed(Composed {
            text: "b".to_owned(),
        });
        assert_eq!(
            sent_for(&mut router, &shells, composed),
            "b",
            "{keyboard:?}"
        );
    }
}

#[test]
fn with_no_alt_held_a_key_is_sent_the_same_whatever_the_keyboard() {
    for keyboard in KEYBOARDS {
        let (mut router, shells) = with_alt_held_on(keyboard);
        assert!(!router.given(Input::Modifiers(Modifiers::default())));
        let b = Input::Key(typed("b"));
        assert_eq!(sent_for(&mut router, &shells, b), "b", "{keyboard:?}");
        let left = Input::Key(named(NamedKey::ArrowLeft));
        assert_eq!(
            sent_for(&mut router, &shells, left),
            "\x1b[D",
            "{keyboard:?}"
        );
    }
}
