use std::time::{Duration, Instant};

use crate::drive::{Drive as _, WINDOW, chord_of, flux, flux_with, handed, key_of, press};
use flux_config::Config;
use flux_engine::SAME_PRESS;
use flux_input::Input;
use flux_keys::{Action, Keymap};

// While a program has the keys, the key of each of these is the program's,
// and the line says why it did nothing (`block_keys.rs` holds what each
// does).
const SAY_WHY_NOT: [Action; 3] = [
    Action::CopyBlockOutput,
    Action::RerunBlock,
    Action::ClearPane,
];

#[test]
fn a_line_picked_in_the_menu_bar_does_what_its_key_does() {
    for action in Action::ALL {
        let mut by_key = flux();
        let _drawn = press(&mut by_key, chord_of(*action));
        let mut by_menu = flux();
        assert!(
            by_menu.pick(*action, handed(Instant::now())),
            "{action:?} draws"
        );
        if SAY_WHY_NOT.contains(action) {
            assert_ne!(by_menu.drawn(), by_key.drawn(), "{action:?} says why");
            continue;
        }
        assert_eq!(by_menu.drawn(), by_key.drawn(), "{action:?}");
        assert_eq!(by_menu.quitting(), by_key.quitting(), "{action:?}");
        assert_eq!(by_menu.tabs(), by_key.tabs(), "{action:?}");
    }
}

#[test]
fn a_line_whose_key_is_unbound_still_runs_from_the_menu_bar() {
    let (keymap, _problems) =
        Keymap::defaults().with_overrides(&[("new_tab".to_owned(), String::new())]);
    assert_eq!(keymap.chord_for(Action::NewTab), None);
    let mut router = flux_with(WINDOW, keymap, Config::default().sidebar);
    assert!(router.pick(Action::NewTab, handed(Instant::now())));
    assert_eq!(router.tabs().tabs().len(), 2);
}

// The system may send one press of Cmd+T as the key, as the
// menu's pick, or as both.
#[test]
fn a_chord_sent_as_a_key_and_as_a_pick_runs_its_action_once() {
    let pressed = Instant::now();
    let soon = pressed + Duration::from_millis(5);
    let chord = chord_of(Action::NewTab);

    let mut key_first = flux();
    assert!(!key_first.given(Input::Modifiers(chord.modifiers)));
    assert!(key_first.input(key_of(chord), handed(pressed)));
    assert!(
        !key_first.pick(Action::NewTab, handed(soon)),
        "nothing new to draw"
    );
    assert_eq!(key_first.tabs().tabs().len(), 2, "one press, one tab");

    let mut pick_first = flux();
    assert!(!pick_first.given(Input::Modifiers(chord.modifiers)));
    assert!(pick_first.pick(Action::NewTab, handed(pressed)));
    assert!(!pick_first.input(key_of(chord), handed(soon)));
    assert_eq!(pick_first.tabs().tabs().len(), 2, "one press, one tab");
}

#[test]
fn the_same_chord_pressed_again_later_runs_again() {
    let pressed = Instant::now();
    let chord = chord_of(Action::NewTab);
    let mut router = flux();
    assert!(!router.given(Input::Modifiers(chord.modifiers)));
    assert!(router.input(key_of(chord), handed(pressed)));
    assert!(router.pick(Action::NewTab, handed(pressed + SAME_PRESS)));
    assert_eq!(router.tabs().tabs().len(), 3);
}
