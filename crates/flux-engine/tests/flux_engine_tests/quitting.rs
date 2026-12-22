use flux_input::{Input, Modifiers};
use flux_keys::{Action, Chord, KeySpec};

use crate::drive::{Drive as _, chord_of, flux, press};

#[test]
fn flux_opens_not_quitting() {
    assert!(!flux().quitting());
}

#[test]
fn the_close_pane_chord_closes_the_last_pane_and_quits() {
    let mut state = flux();
    assert!(press(&mut state, chord_of(Action::ClosePane)));
    assert!(state.quitting());
}

#[test]
fn w_alone_is_typing_and_does_not_quit() {
    let mut state = flux();
    assert!(!press(
        &mut state,
        Chord::new(Modifiers::default(), KeySpec::Char('w'))
    ));
    assert!(!state.quitting());
}

#[test]
fn the_close_button_quits_while_nothing_runs() {
    let mut state = flux();
    assert!(!state.given(Input::QuitRequested));
    assert!(state.quitting());
}

#[test]
fn the_quit_chord_quits() {
    let mut state = flux();
    let _drawn = press(&mut state, chord_of(Action::Quit));
    assert!(state.quitting());
}
