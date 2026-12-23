use std::rc::Rc;

use flux_config::Config;
use flux_engine::Router;
use flux_input::{Composed, Composing, Input, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::{Action, Chord, Keymap};
use flux_mux::{PaneId, Tab};
use flux_testlog::logged;
use flux_testscene::{HalfItsSize, named, typed};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, IN_THE_RIGHT_PANE, ON_THE_SEARCH, WINDOW, any_moment, chord_of,
    click, every_pane, noting, on_a_desk, press, start_with, told,
};
use crate::fakes::{NotingShells, ShellsRecord};

const NOTHING_HELD: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};

fn running() -> (Router, Rc<ShellsRecord>) {
    noting(WINDOW, Config::default().sidebar, &HalfItsSize)
}

fn in_focus(router: &Router) -> PaneId {
    router
        .tabs()
        .current_tab()
        .map_or_else(|| panic!("no tab is in front"), Tab::focus)
}

fn key(router: &mut Router, key: KeyInput) {
    assert!(
        !router.given(Input::Key(key)),
        "a key sent to a shell draws nothing by itself"
    );
}

fn type_text(router: &mut Router, text: &str) {
    for character in text.chars() {
        key(router, typed(&character.to_string()));
    }
}

fn let_go_of_every_modifier(router: &mut Router) {
    assert!(!router.given(Input::Modifiers(NOTHING_HELD)));
}

// What each shell was sent, as text, one run for each stretch sent
// to the same pane.
fn runs(sent: Vec<(PaneId, Vec<u8>)>) -> Vec<(PaneId, String)> {
    let mut runs: Vec<(PaneId, String)> = Vec::new();
    for (pane, bytes) in sent {
        let text = String::from_utf8(bytes).unwrap_or_else(|error| panic!("{error}"));
        match runs.last_mut() {
            Some((last, run)) if *last == pane => run.push_str(&text),
            _ => runs.push((pane, text)),
        }
    }
    runs
}

fn run(pane: PaneId, text: &str) -> (PaneId, String) {
    (pane, text.to_owned())
}

#[test]
fn what_is_typed_goes_to_the_shell_of_the_pane_in_focus_a_key_at_a_time() {
    let (mut router, shells) = running();
    let pane = in_focus(&router);
    type_text(&mut router, "ls");
    key(&mut router, named(NamedKey::Enter));
    assert_eq!(
        shells.sent(),
        [
            (pane, b"l".to_vec()),
            (pane, b"s".to_vec()),
            (pane, b"\r".to_vec())
        ]
    );
}

#[test]
fn of_two_panes_only_the_one_in_focus_is_sent_what_is_typed_and_the_other_once_the_focus_moves() {
    let (mut router, shells) = running();
    let left = in_focus(&router);
    router.act(Action::SplitRight);
    let right = in_focus(&router);
    assert_ne!(left, right);
    type_text(&mut router, "ls");
    key(&mut router, named(NamedKey::Enter));
    assert_eq!(runs(shells.sent()), [run(right, "ls\r")]);

    router.act(Action::FocusPaneLeft);
    type_text(&mut router, "pwd");
    key(&mut router, named(NamedKey::Enter));
    assert_eq!(runs(shells.sent()), [run(left, "pwd\r")]);
}

#[test]
fn a_tab_behind_is_sent_nothing() {
    let (mut router, shells) = running();
    let behind = in_focus(&router);
    router.act(Action::NewTab);
    let in_front = in_focus(&router);
    type_text(&mut router, "a");
    assert_eq!(runs(shells.sent()), [run(in_front, "a")]);
    router.act(Action::PrevTab);
    type_text(&mut router, "b");
    assert_eq!(runs(shells.sent()), [run(behind, "b")]);
}

// A chord goes to the keymap first and runs: none of its keys is the
// shell's. Nor is any key with Cmd held, an action's or not: Cmd is
// Flux's own.
#[test]
fn a_chord_of_fluxs_runs_its_action_and_sends_the_shell_nothing() {
    let (mut router, shells) = running();
    assert!(press(&mut router, chord_of(Action::NewTab)));
    assert_eq!(router.tabs().tabs().len(), 2, "the tab is opened");
    assert_eq!(shells.sent(), []);

    let cmd = Modifiers {
        super_key: true,
        ..NOTHING_HELD
    };
    assert!(!router.given(Input::Modifiers(cmd)));
    key(&mut router, typed("k"));
    key(&mut router, named(NamedKey::Backspace));
    assert_eq!(router.tabs().tabs().len(), 2, "no action of Flux's");
    assert_eq!(shells.sent(), [], "with Cmd held");

    let_go_of_every_modifier(&mut router);
    type_text(&mut router, "k");
    assert_eq!(runs(shells.sent()), [run(in_focus(&router), "k")]);
}

// A chord with no Cmd in it, as Linux's are and as the settings may
// bind one on a Mac: held down, it runs once, and what the system
// sends again for it is no typing. Nor is its key let go.
#[test]
fn a_chord_held_down_runs_once_and_what_it_repeats_is_sent_to_no_shell() {
    let chord = Chord::parse("ctrl+shift+enter").unwrap_or_else(|error| panic!("{error}"));
    let (shells, record) = NotingShells::new();
    let keymap = Keymap::new(&[(Action::NewTab, chord)]);
    let start = start_with(WINDOW, keymap, Config::default().sidebar, Box::new(shells));
    let mut router = Router::new(start, any_moment());
    assert!(press(&mut router, chord));
    key(
        &mut router,
        KeyInput {
            repeat: true,
            ..named(NamedKey::Enter)
        },
    );
    key(
        &mut router,
        KeyInput {
            press: Press::Released,
            ..named(NamedKey::Enter)
        },
    );
    assert_eq!(router.tabs().tabs().len(), 2, "the tab is opened once");
    assert_eq!(record.sent(), []);

    key(&mut router, named(NamedKey::Tab));
    assert_eq!(
        record.sent(),
        [(in_focus(&router), b"\x1b[Z".to_vec())],
        "a key that is no chord's is typed with the same modifiers held"
    );
}

// Enter in the field is the field's, and Escape is: neither is tried
// on the shell after it. Escape lets the keys go, and the next key
// is the shell's.
#[test]
fn while_the_search_field_has_the_keys_the_shell_is_sent_nothing() {
    let (mut router, shells) = running();
    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(router.given(Input::Key(typed("l"))), "the field shows it");
    assert!(router.given(Input::Key(typed("s"))));
    let _enter = router.given(Input::Key(named(NamedKey::Enter)));
    let _arrow = router.given(Input::Key(named(NamedKey::ArrowLeft)));
    assert!(router.given(Input::Composed(Composed {
        text: "é".to_owned()
    })));
    assert_eq!(router.sidebar().search().text(), "lés");
    assert_eq!(shells.sent(), []);

    assert!(router.given(Input::Key(named(NamedKey::Escape))));
    assert_eq!(shells.sent(), [], "Escape was the field's");
    type_text(&mut router, "x");
    assert_eq!(runs(shells.sent()), [run(in_focus(&router), "x")]);
    assert_eq!(router.sidebar().search().text(), "lés", "and stays");
}

#[test]
fn a_press_on_a_pane_takes_the_keys_from_the_search_field_and_typing_then_reaches_that_pane() {
    let (mut router, shells) = running();
    let left = in_focus(&router);
    router.act(Action::SplitRight);
    let right = in_focus(&router);
    router.act(Action::FocusPaneLeft);
    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(router.given(Input::Key(typed("a"))));
    assert_eq!(shells.sent(), []);

    assert!(click(&mut router, IN_THE_RIGHT_PANE));
    type_text(&mut router, "ls");
    assert_eq!(runs(shells.sent()), [run(right, "ls")]);

    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(click(&mut router, IN_THE_MAIN_AREA));
    type_text(&mut router, "b");
    assert_eq!(runs(shells.sent()), [run(left, "b")]);
    assert_eq!(router.sidebar().search().text(), "a");
}

#[test]
fn hiding_the_sidebar_gives_the_keys_its_field_had_to_the_pane_in_focus() {
    let (mut router, shells) = running();
    assert!(click(&mut router, ON_THE_SEARCH));
    router.act(Action::ToggleSidebar);
    type_text(&mut router, "a");
    assert_eq!(runs(shells.sent()), [run(in_focus(&router), "a")]);
}

// The router knows no key's bytes: what fills the pane turns the key
// into them by what its program asked for, as the last take said.
#[test]
fn an_arrow_is_sent_in_the_form_the_panes_program_asked_for_at_the_take_before() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    key(&mut router, named(NamedKey::ArrowUp));
    assert_eq!(desk.sent(), [(pane, b"\x1b[A".to_vec())]);

    desk.feed(pane, b"\x1b[?1h");
    key(&mut router, named(NamedKey::ArrowUp));
    assert_eq!(
        desk.sent(),
        [(pane, b"\x1b[A".to_vec())],
        "what the program asked is not known before the take"
    );
    let _taken = told(&mut router, pane);
    key(&mut router, named(NamedKey::ArrowUp));
    key(&mut router, named(NamedKey::Home));
    key(&mut router, named(NamedKey::PageUp));
    assert_eq!(
        desk.sent(),
        [
            (pane, b"\x1bOA".to_vec()),
            (pane, b"\x1bOH".to_vec()),
            (pane, b"\x1b[5~".to_vec())
        ]
    );

    desk.feed(pane, b"\x1b[?1l");
    let _taken_again = told(&mut router, pane);
    key(&mut router, named(NamedKey::ArrowUp));
    assert_eq!(desk.sent(), [(pane, b"\x1b[A".to_vec())]);
}

#[test]
fn what_one_panes_program_asked_for_changes_no_other_panes_keys() {
    let (mut router, desk) = on_a_desk();
    let asked = in_focus(&router);
    desk.feed(asked, b"\x1b[?1h");
    let _taken = told(&mut router, asked);
    router.act(Action::SplitRight);
    let other = in_focus(&router);
    key(&mut router, named(NamedKey::ArrowDown));
    router.act(Action::FocusPaneLeft);
    key(&mut router, named(NamedKey::ArrowDown));
    assert_eq!(
        desk.sent(),
        [(other, b"\x1b[B".to_vec()), (asked, b"\x1bOB".to_vec())]
    );
}

#[test]
fn a_modifier_held_with_a_key_is_in_what_the_key_sends() {
    let (mut router, shells) = running();
    let pane = in_focus(&router);
    let control = Modifiers {
        control: true,
        ..NOTHING_HELD
    };
    assert!(!router.given(Input::Modifiers(control)));
    key(&mut router, named(NamedKey::ArrowRight));
    key(
        &mut router,
        KeyInput {
            text: Some("\x03".to_owned()),
            ..typed("c")
        },
    );
    assert_eq!(
        shells.sent(),
        [(pane, b"\x1b[1;5C".to_vec()), (pane, b"\x03".to_vec())]
    );
}

// A modifier's own press, and a key let go.
#[test]
fn a_key_that_gives_no_bytes_sends_nothing() {
    let (mut router, shells) = running();
    key(&mut router, named(NamedKey::Shift));
    key(&mut router, named(NamedKey::CapsLock));
    key(
        &mut router,
        KeyInput {
            press: Press::Released,
            ..typed("a")
        },
    );
    key(
        &mut router,
        KeyInput {
            press: Press::Released,
            ..named(NamedKey::Enter)
        },
    );
    assert_eq!(shells.sent(), []);
}

// What an input method sends for a dead key's accent and the letter
// after it: text being composed, its end, and the text it made. The
// keys it took are no key inputs, so the shell is sent `é` once.
#[test]
fn text_an_input_method_made_is_sent_as_its_utf8_and_nothing_is_sent_while_it_is_composed() {
    let (mut router, shells) = running();
    let pane = in_focus(&router);
    assert!(!router.given(Input::Composing(Composing {
        text: "´".to_owned(),
        marked: Some(2..2),
    })));
    assert_eq!(shells.sent(), [], "not typed yet");
    assert!(!router.given(Input::Composing(Composing::ended())));
    assert_eq!(shells.sent(), []);
    assert!(!router.given(Input::Composed(Composed {
        text: "é".to_owned()
    })));
    assert_eq!(shells.sent(), [(pane, "é".as_bytes().to_vec())]);

    assert!(!router.given(Input::Composed(Composed {
        text: "\u{4f60}\u{597d}".to_owned()
    })));
    assert_eq!(
        shells.sent(),
        [(pane, "\u{4f60}\u{597d}".as_bytes().to_vec())],
        "as one write"
    );
    assert!(!router.given(Input::Composed(Composed {
        text: String::new()
    })));
    assert_eq!(shells.sent(), [], "no text is nothing to send");
}

// With no PTY left at the start the only pane stays open and shows
// why. No program is there to type to.
#[test]
fn a_pane_that_shows_why_it_has_no_shell_takes_no_key_and_says_nothing() {
    let (shells, record) = NotingShells::new();
    record.fail("no PTY is left");
    let sidebar = Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
    let mut router = Router::new(start, any_moment());
    assert_eq!(record.alive(), [], "no shell");
    let ((), lines) = logged(|| {
        type_text(&mut router, "ls");
        key(&mut router, named(NamedKey::Enter));
        assert!(!router.given(Input::Composed(Composed {
            text: "é".to_owned()
        })));
    });
    assert_eq!(lines, []);
    assert_eq!(record.sent(), []);
}

// Its pane closed with it, and it was the last: nobody has the keys
// from then until the window's loop ends.
#[test]
fn once_the_last_shell_has_ended_what_is_typed_goes_nowhere_and_nothing_is_said() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    type_text(&mut router, "a");
    assert_eq!(desk.sent(), [(pane, b"a".to_vec())], "while it runs");
    desk.end(pane);
    let _taken = told(&mut router, pane);
    assert!(router.quitting());
    let ((), lines) = logged(|| {
        type_text(&mut router, "ls");
        key(&mut router, named(NamedKey::Enter));
        assert!(!router.given(Input::Composed(Composed {
            text: "é".to_owned()
        })));
    });
    assert_eq!(desk.sent(), []);
    assert_eq!(lines, []);
}

// From the input to the shell's `send`, at every level: typed as
// keys, held down, with a modifier, and as text composed.
#[test]
fn nothing_typed_to_a_shell_is_in_any_line_of_the_log() {
    const TYPED: &str = "hunter2";
    let (mut router, shells) = running();
    let pane = in_focus(&router);
    let ((), lines) = logged(|| {
        type_text(&mut router, TYPED);
        key(
            &mut router,
            KeyInput {
                repeat: true,
                ..typed("z")
            },
        );
        key(&mut router, named(NamedKey::Enter));
        let _composing = router.given(Input::Composing(Composing {
            text: TYPED.to_owned(),
            marked: None,
        }));
        let _composed = router.given(Input::Composed(Composed {
            text: TYPED.to_owned(),
        }));
    });
    assert_eq!(
        runs(shells.sent()),
        [run(pane, "hunter2z\rhunter2")],
        "it was all sent"
    );
    assert_eq!(lines, [], "and none of it said, nor that a key came");
}
