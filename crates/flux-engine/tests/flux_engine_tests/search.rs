use flux_engine::Switchboard;
use flux_input::{Input, Modifiers, NamedKey};
use flux_keys::{Action, Chord, KeySpec};
use flux_math::{Point, Rect};
use flux_testscene::{named, typed};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, IN_THE_RIGHT_PANE, LEFT_PRESS, ON_THE_EDGE, ON_THE_FIRST_ROW,
    ON_THE_PLUS, ON_THE_SEARCH, ON_THE_WINDOWS_BUTTONS, PLACEHOLDER, chord_of, click, flux, ids,
    in_front, press, said, with_tabs,
};

fn type_key(state: &mut Switchboard, text: &str) -> bool {
    state.given(Input::Key(typed(text)))
}

fn press_named(state: &mut Switchboard, key: NamedKey) -> bool {
    state.given(Input::Key(named(key)))
}

// The search field's caret, told by its color: nothing else is
// drawn as a rect in the cursor's.
fn caret(state: &Switchboard) -> Option<Rect> {
    state
        .drawn()
        .rects()
        .find(|&(_, color)| color == state.theme().cursor)
        .map(|(rect, _)| rect)
}

fn searched(state: &Switchboard) -> &str {
    state.sidebar().search().text()
}

fn searching() -> Switchboard {
    let mut state = flux();
    assert!(click(&mut state, ON_THE_SEARCH), "the caret comes");
    state
}

#[test]
fn typing_goes_nowhere_until_the_search_field_is_pressed() {
    let mut state = flux();
    assert_eq!(caret(&state), None);
    assert!(!type_key(&mut state, "a"));
    assert_eq!(searched(&state), "");
    assert_eq!(said(&state), [PLACEHOLDER, "~"]);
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

#[test]
fn a_capital_typed_with_shift_held_goes_in_as_a_capital() {
    let mut state = searching();
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    assert!(!state.given(Input::Modifiers(shift)));
    assert!(type_key(&mut state, "F"));
    assert_eq!(searched(&state), "F");
}

#[test]
fn a_chord_runs_its_action_while_searching_and_types_nothing() {
    let mut state = searching();
    assert!(type_key(&mut state, "a"));
    assert!(press(&mut state, chord_of(Action::NewTab)));
    assert_eq!(in_front(&state), [false, true], "a tab opened");
    assert_eq!(searched(&state), "a", "the chord's letter was not typed");
    assert!(
        caret(&state).is_some(),
        "and the keys are still the field's"
    );
    assert!(!state.given(Input::Modifiers(Modifiers::default())));
    assert!(type_key(&mut state, "b"));
    assert_eq!(searched(&state), "ab");
}

#[test]
fn escape_takes_the_caret_away_and_keeps_what_was_typed() {
    let mut state = searching();
    assert!(type_key(&mut state, "a"));
    assert!(press_named(&mut state, NamedKey::Escape));
    assert_eq!(caret(&state), None);
    assert_eq!(said(&state), ["a", "~"]);
    assert!(!type_key(&mut state, "b"), "typing goes nowhere again");
    assert_eq!(searched(&state), "a");
    assert!(
        !press_named(&mut state, NamedKey::Escape),
        "nothing to leave"
    );
    assert!(!state.quitting());
}

#[test]
fn a_press_anywhere_else_takes_the_caret_away() {
    for elsewhere in [IN_THE_MAIN_AREA, ON_THE_WINDOWS_BUTTONS, ON_THE_FIRST_ROW] {
        let mut state = searching();
        assert!(click(&mut state, elsewhere), "{elsewhere:?}");
        assert_eq!(caret(&state), None, "{elsewhere:?}");
        assert!(!type_key(&mut state, "a"));
        assert_eq!(searched(&state), "");
    }
}

#[test]
fn a_press_on_the_plus_takes_the_caret_away_and_opens_its_tab() {
    let mut state = searching();
    assert!(click(&mut state, ON_THE_PLUS));
    assert_eq!(caret(&state), None);
    assert_eq!(ids(&state).len(), 2);
}

#[test]
fn hiding_the_sidebar_takes_the_keys_from_its_search_field() {
    let mut state = searching();
    state.act(Action::ToggleSidebar);
    assert!(!type_key(&mut state, "a"), "into a field no one can see");
    state.act(Action::ToggleSidebar);
    assert_eq!(searched(&state), "");
    assert_eq!(caret(&state), None, "shown again, it waits for a press");
}
