use flux_engine::State;
use flux_input::{Input, Key, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::{Action, Chord, KeySpec};
use flux_math::{Point, Rect};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, IN_THE_RIGHT_PANE, LEFT_PRESS, ON_THE_EDGE, ON_THE_FIRST_ROW,
    ON_THE_SEARCH, PLACEHOLDER, click, flux, in_front, press, said, with_tabs,
};

fn type_key(state: &mut State, text: &str) -> bool {
    state.given(Input::Key(KeyInput {
        logical: Key::Character(text.to_owned()),
        unmodified: Key::Character(text.to_lowercase()),
        text: Some(text.to_owned()),
        press: Press::Pressed,
        repeat: false,
    }))
}

fn press_named(state: &mut State, key: NamedKey) -> bool {
    state.given(Input::Key(KeyInput {
        logical: Key::Named(key),
        unmodified: Key::Named(key),
        text: None,
        press: Press::Pressed,
        repeat: false,
    }))
}

// The search field's caret, told by its color: nothing else is
// drawn as a rect in the cursor's.
fn caret(state: &State) -> Option<Rect> {
    state
        .drawn()
        .rects()
        .find(|&(_, color)| color == state.theme().cursor)
        .map(|(rect, _)| rect)
}

fn searching() -> State {
    let mut state = flux();
    assert!(click(&mut state, ON_THE_SEARCH), "the caret comes");
    state
}

#[test]
fn a_press_on_the_search_field_puts_the_caret_in_it_before_its_placeholder() {
    let state = searching();
    assert_eq!(caret(&state), Some(Rect::new(29.0, 43.0, 1.5, 16.0)));
    assert_eq!(said(&state), [PLACEHOLDER, "~"]);
}

#[test]
fn a_second_press_on_the_search_field_draws_nothing_new() {
    let mut state = searching();
    assert!(!state.given(LEFT_PRESS));
    assert!(caret(&state).is_some());
}

#[test]
fn what_is_typed_takes_the_placeholder_s_place_and_the_caret_follows_it() {
    let mut state = searching();
    assert!(type_key(&mut state, "f"));
    assert!(type_key(&mut state, "l"));
    assert_eq!(said(&state), ["fl", "~"]);
    assert_eq!(caret(&state).map(|caret| caret.origin.x), Some(42.0));
    assert!(press_named(&mut state, NamedKey::Backspace));
    assert_eq!(said(&state), ["f", "~"]);
    assert!(press_named(&mut state, NamedKey::Backspace));
    assert_eq!(said(&state), [PLACEHOLDER, "~"]);
    assert!(!press_named(&mut state, NamedKey::Backspace), "none left");
}

#[test]
fn what_is_typed_leaves_no_row_out_yet() {
    let mut state = with_tabs(3);
    assert!(click(&mut state, ON_THE_SEARCH));
    assert!(type_key(&mut state, "zzz"));
    assert_eq!(in_front(&state), [false, false, true]);
}

#[test]
fn the_pointer_coming_onto_the_search_field_or_off_it_draws_nothing_new() {
    let mut state = flux();
    assert!(!state.given(Input::PointerMoved(ON_THE_SEARCH)));
    let along_it = Point::new(60.0, 45.0);
    assert!(!state.given(Input::PointerMoved(along_it)));
    assert!(!state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert!(!state.given(Input::PointerMoved(ON_THE_SEARCH)));
    assert!(state.given(Input::PointerMoved(ON_THE_FIRST_ROW)), "a row");
    assert!(state.given(Input::PointerMoved(ON_THE_SEARCH)), "off it");
}

#[test]
fn a_press_on_the_edge_takes_the_caret_from_the_search_field() {
    let mut state = searching();
    assert!(click(&mut state, ON_THE_EDGE));
    assert_eq!(caret(&state), None);
}

#[test]
fn a_click_on_a_pane_takes_the_keys_from_the_search_field() {
    let mut state = flux();
    state.act(Action::SplitRight);
    assert!(click(&mut state, ON_THE_SEARCH));
    assert!(
        click(&mut state, IN_THE_RIGHT_PANE),
        "the pane has the focus already, and the caret still goes"
    );
    let typed = state.drawn();
    let _typing = press(
        &mut state,
        Chord::new(Modifiers::default(), KeySpec::Char('a')),
    );
    assert_eq!(state.drawn(), typed, "the field no longer has the keys");
}
