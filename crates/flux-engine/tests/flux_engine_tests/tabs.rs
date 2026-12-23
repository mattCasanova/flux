use flux_input::Input;
use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_mux::Tab;
use flux_testlog::{at, logged};
use log::Level;

use crate::drive::{
    Drive as _, LEFT_PRESS, ON_THE_FIRST_ROW, ON_THE_PLUS, PLACEHOLDER, chord_of, click, flux,
    hovered, ids, in_front, press, rows, said, with_tabs,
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

#[test]
fn the_close_tab_chord_closes_the_tab_in_front_and_flux_stays_open() {
    let mut state = with_tabs(3);
    state.act(Action::PrevTab);
    let before = ids(&state);
    assert!(press(&mut state, chord_of(Action::CloseTab)));
    assert_eq!(ids(&state), [before[0], before[2]], "the middle one");
    assert_eq!(in_front(&state), [false, true]);
    assert!(!state.quitting());
}

#[test]
fn closing_the_pane_of_a_tab_closes_the_tab_while_others_are_open() {
    let mut state = with_tabs(2);
    let before = ids(&state);
    state.act(Action::ClosePane);
    assert_eq!(ids(&state), [before[0]], "the one in front went");
    assert_eq!(in_front(&state), [true]);
    assert!(!state.quitting());
}

#[test]
fn the_sixty_fifth_tab_is_refused_and_the_log_says_why() {
    let mut state = with_tabs(64);
    let ((), lines) = logged(|| state.act(Action::NewTab));
    assert_eq!(
        at(&lines, Level::Warn),
        ["no new tab: 64 tabs are open, the most there may be"]
    );
    assert_eq!(ids(&state).len(), 64);
}

const ON_THE_SECOND_ROW: Point = Point::new(100.0, 110.0);

#[test]
fn a_press_on_a_row_brings_its_tab_in_front() {
    let mut state = with_tabs(3);
    let before = ids(&state);
    assert!(click(&mut state, ON_THE_FIRST_ROW));
    assert_eq!(in_front(&state), [true, false, false]);
    assert_eq!(ids(&state), before, "no tab opened, closed or moved");
}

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

// The tab that was under the pointer slides up from under it. The
// mark, and a press, belong to the row that is there now.
#[test]
fn rows_that_slide_under_a_still_pointer_leave_the_mark_on_the_row_now_there() {
    let mut state = with_tabs(3);
    state.act(Action::NextTab);
    assert_eq!(in_front(&state), [true, false, false]);
    let before = ids(&state);
    let second_row = Rect::new(6.0, 107.0, 218.0, 32.0);
    assert!(state.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
    assert_eq!(hovered(&state), [second_row]);
    state.act(Action::CloseTab);
    assert_eq!(ids(&state), [before[1], before[2]]);
    assert_eq!(in_front(&state), [true, false], "the second slid up");
    assert_eq!(hovered(&state), [second_row], "on what was the third");
    assert!(state.given(LEFT_PRESS));
    assert_eq!(in_front(&state), [false, true]);
    assert_eq!(state.tabs().current_tab().map(Tab::id), Some(before[2]));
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
