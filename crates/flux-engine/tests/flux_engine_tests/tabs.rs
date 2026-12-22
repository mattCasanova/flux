use flux_input::Input;
use flux_keys::Action;
use flux_math::{Point, Rect};

use crate::drive::{
    Drive as _, LEFT_PRESS, ON_THE_FIRST_ROW, PLACEHOLDER, chord_of, click, flux, hovered,
    in_front, press, rows, said, with_tabs,
};

#[test]
fn the_first_tab_starts_at_home_and_is_called_by_it() {
    let list = flux().drawn();
    let titles: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
    assert_eq!(titles, [PLACEHOLDER, "~"]);
}

#[test]
fn with_the_sidebar_hidden_no_title_is_drawn() {
    let mut state = flux();
    state.act(Action::ToggleSidebar);
    assert_eq!(state.drawn().texts().count(), 0);
}

#[test]
fn the_new_tab_chord_adds_a_row_under_the_last_and_brings_it_in_front() {
    let mut state = flux();
    assert_eq!(in_front(&state), [true]);
    assert!(press(&mut state, chord_of(Action::NewTab)));
    assert_eq!(in_front(&state), [false, true]);
    let tops: Vec<f32> = rows(&state).into_iter().map(|(top, _)| top).collect();
    assert!(tops[0] < tops[1], "{tops:?}");
    assert_eq!(
        said(&state),
        [PLACEHOLDER, "~", "~"],
        "it starts where the first is"
    );
}

#[test]
fn next_and_previous_tab_go_round_the_rows() {
    let mut state = with_tabs(3);
    state.act(Action::NextTab);
    assert_eq!(in_front(&state), [true, false, false]);
    state.act(Action::PrevTab);
    assert_eq!(in_front(&state), [false, false, true]);
    state.act(Action::PrevTab);
    assert_eq!(in_front(&state), [false, true, false]);
}

#[test]
fn closing_the_last_tab_quits() {
    let mut state = with_tabs(2);
    state.act(Action::CloseTab);
    assert!(!state.quitting());
    state.act(Action::CloseTab);
    assert!(state.quitting());
    assert_eq!(rows(&state), [], "no row is left to draw");
}

const ON_THE_PLUS: Point = Point::new(209.0, 51.0);
const ON_THE_SECOND_ROW: Point = Point::new(100.0, 110.0);

#[test]
fn a_press_on_the_row_in_front_draws_nothing_new() {
    let mut state = with_tabs(2);
    assert!(
        state.given(Input::PointerMoved(ON_THE_SECOND_ROW)),
        "the pointer came onto a row"
    );
    assert_eq!(hovered(&state), [], "the row in front has its own mark");
    assert!(!state.given(LEFT_PRESS));
    assert_eq!(in_front(&state), [false, true]);
}

#[test]
fn a_press_on_the_plus_opens_a_tab() {
    let mut state = flux();
    assert!(click(&mut state, ON_THE_PLUS));
    assert!(state.given(Input::PointerLeft), "its tooltip goes");
    assert_eq!(in_front(&state), [false, true]);
}

#[test]
fn the_pointer_on_a_row_marks_it_and_the_next_row_takes_the_mark() {
    let mut state = with_tabs(3);
    assert_eq!(hovered(&state), []);
    assert!(state.given(Input::PointerMoved(ON_THE_FIRST_ROW)));
    assert_eq!(hovered(&state), [Rect::new(6.0, 74.0, 218.0, 32.0)]);
    let along_it = Point::new(150.0, 90.0);
    assert!(!state.given(Input::PointerMoved(along_it)), "the same row");
    assert!(state.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
    assert_eq!(hovered(&state), [Rect::new(6.0, 107.0, 218.0, 32.0)]);
    assert!(state.given(Input::PointerLeft));
    assert_eq!(hovered(&state), []);
}

// Nothing is kept of what the pointer was on: the hit is worked
// out from the rows as they are now, so neither a mark nor a press
// can land on a row that has gone.
#[test]
fn a_row_that_closes_under_a_still_pointer_leaves_nothing_there_to_press() {
    let mut state = with_tabs(2);
    assert!(state.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
    state.act(Action::CloseTab);
    assert_eq!(in_front(&state), [true], "one row, above the pointer");
    assert_eq!(hovered(&state), []);
    assert!(!state.given(LEFT_PRESS), "no row is under it now");
    assert_eq!(in_front(&state), [true]);
}

#[test]
fn the_pointer_on_the_plus_shows_new_tab_and_its_keys() {
    let mut state = flux();
    assert!(state.given(Input::PointerMoved(ON_THE_PLUS)));
    let keys = chord_of(Action::NewTab).to_symbols();
    assert_eq!(said(&state), [PLACEHOLDER, "~", "New tab", &keys]);
}
