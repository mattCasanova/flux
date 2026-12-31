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
    let mut router = flux();
    router.act(Action::ToggleSidebar);
    assert_eq!(router.drawn().texts().count(), 0);
}

#[test]
fn the_new_tab_chord_adds_a_row_under_the_last_and_brings_it_in_front() {
    let mut router = flux();
    assert_eq!(in_front(&router), [true]);
    assert!(press(&mut router, chord_of(Action::NewTab)));
    assert_eq!(in_front(&router), [false, true]);
    let tops: Vec<f32> = rows(&router).into_iter().map(|(top, _)| top).collect();
    assert!(tops[0] < tops[1], "{tops:?}");
    assert_eq!(
        said(&router),
        [PLACEHOLDER, "~", "~"],
        "it starts where the first is"
    );
}

#[test]
fn next_and_previous_tab_go_round_the_rows() {
    let mut router = with_tabs(3);
    router.act(Action::NextTab);
    assert_eq!(in_front(&router), [true, false, false]);
    router.act(Action::PrevTab);
    assert_eq!(in_front(&router), [false, false, true]);
    router.act(Action::PrevTab);
    assert_eq!(in_front(&router), [false, true, false]);
}

#[test]
fn a_digit_brings_the_tab_of_its_number_in_front_and_the_ninth_the_last() {
    let mut router = with_tabs(4);
    assert_eq!(in_front(&router), [false, false, false, true]);
    assert!(press(&mut router, chord_of(Action::Tab1)));
    assert_eq!(in_front(&router), [true, false, false, false]);
    router.act(Action::Tab3);
    assert_eq!(in_front(&router), [false, false, true, false]);
    router.act(Action::Tab3);
    assert_eq!(
        in_front(&router),
        [false, false, true, false],
        "it is there"
    );
    assert!(press(&mut router, chord_of(Action::LastTab)));
    assert_eq!(in_front(&router), [false, false, false, true]);
    router.act(Action::Tab2);
    assert_eq!(in_front(&router), [false, true, false, false]);
}

#[test]
fn a_digit_past_the_last_tab_changes_nothing_and_says_nothing() {
    let mut router = with_tabs(2);
    router.act(Action::Tab1);
    let before = ids(&router);
    let ((), heard) = logged(|| {
        for action in [Action::Tab3, Action::Tab8] {
            router.act(action);
        }
    });
    assert_eq!(in_front(&router), [true, false]);
    assert_eq!(ids(&router), before);
    assert!(at(&heard, Level::Warn).is_empty(), "{heard:?}");
    assert!(at(&heard, Level::Error).is_empty(), "{heard:?}");
}

#[test]
fn closing_the_last_tab_quits() {
    let mut router = with_tabs(2);
    router.act(Action::CloseTab);
    assert!(!router.quitting());
    router.act(Action::CloseTab);
    assert!(router.quitting());
    assert_eq!(rows(&router), [], "no row is left to draw");
}

#[test]
fn the_close_tab_chord_closes_the_tab_in_front_and_flux_stays_open() {
    let mut router = with_tabs(3);
    router.act(Action::PrevTab);
    let before = ids(&router);
    assert!(press(&mut router, chord_of(Action::CloseTab)));
    assert_eq!(ids(&router), [before[0], before[2]], "the middle one");
    assert_eq!(in_front(&router), [false, true]);
    assert!(!router.quitting());
}

#[test]
fn closing_the_pane_of_a_tab_closes_the_tab_while_others_are_open() {
    let mut router = with_tabs(2);
    let before = ids(&router);
    router.act(Action::ClosePane);
    assert_eq!(ids(&router), [before[0]], "the one in front went");
    assert_eq!(in_front(&router), [true]);
    assert!(!router.quitting());
}

#[test]
fn the_sixty_fifth_tab_is_refused_and_the_log_says_why() {
    let mut router = with_tabs(64);
    let ((), lines) = logged(|| router.act(Action::NewTab));
    assert_eq!(
        at(&lines, Level::Warn),
        ["no new tab: 64 tabs are open, the most there may be"]
    );
    assert_eq!(ids(&router).len(), 64);
}

const ON_THE_SECOND_ROW: Point = Point::new(100.0, 130.0);

#[test]
fn a_press_on_a_row_brings_its_tab_in_front() {
    let mut router = with_tabs(3);
    let before = ids(&router);
    assert!(click(&mut router, ON_THE_FIRST_ROW));
    assert_eq!(in_front(&router), [true, false, false]);
    assert_eq!(ids(&router), before, "no tab opened, closed or moved");
}

#[test]
fn a_press_on_the_row_in_front_draws_nothing_new() {
    let mut router = with_tabs(2);
    assert!(
        router.given(Input::PointerMoved(ON_THE_SECOND_ROW)),
        "the pointer came onto a row"
    );
    assert_eq!(hovered(&router), [], "the row in front has its own mark");
    assert!(!router.given(LEFT_PRESS));
    assert_eq!(in_front(&router), [false, true]);
}

#[test]
fn a_press_on_the_plus_opens_a_tab() {
    let mut router = flux();
    assert!(click(&mut router, ON_THE_PLUS));
    assert!(router.given(Input::PointerLeft), "its tooltip goes");
    assert_eq!(in_front(&router), [false, true]);
}

#[test]
fn the_pointer_on_a_row_marks_it_and_the_next_row_takes_the_mark() {
    let mut router = with_tabs(3);
    assert_eq!(hovered(&router), []);
    assert!(router.given(Input::PointerMoved(ON_THE_FIRST_ROW)));
    assert_eq!(hovered(&router), [Rect::new(6.0, 74.0, 218.0, 44.0)]);
    let along_it = Point::new(150.0, 90.0);
    assert!(!router.given(Input::PointerMoved(along_it)), "the same row");
    assert!(router.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
    assert_eq!(hovered(&router), [Rect::new(6.0, 120.0, 218.0, 44.0)]);
    assert!(router.given(Input::PointerLeft));
    assert_eq!(hovered(&router), []);
}

// The tab that was under the pointer slides up from under it. The
// mark, and a press, belong to the row that is there now.
#[test]
fn rows_that_slide_under_a_still_pointer_leave_the_mark_on_the_row_now_there() {
    let mut router = with_tabs(3);
    router.act(Action::NextTab);
    assert_eq!(in_front(&router), [true, false, false]);
    let before = ids(&router);
    let second_row = Rect::new(6.0, 120.0, 218.0, 44.0);
    assert!(router.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
    assert_eq!(hovered(&router), [second_row]);
    router.act(Action::CloseTab);
    assert_eq!(ids(&router), [before[1], before[2]]);
    assert_eq!(in_front(&router), [true, false], "the second slid up");
    assert_eq!(hovered(&router), [second_row], "on what was the third");
    assert!(router.given(LEFT_PRESS));
    assert_eq!(in_front(&router), [false, true]);
    assert_eq!(router.tabs().current_tab().map(Tab::id), Some(before[2]));
}

// Nothing is kept of what the pointer was on: the hit is worked
// out from the rows as they are now, so neither a mark nor a press
// can land on a row that has gone.
#[test]
fn a_row_that_closes_under_a_still_pointer_leaves_nothing_there_to_press() {
    let mut router = with_tabs(2);
    assert!(router.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
    router.act(Action::CloseTab);
    assert_eq!(in_front(&router), [true], "one row, above the pointer");
    assert_eq!(hovered(&router), []);
    assert!(!router.given(LEFT_PRESS), "no row is under it now");
    assert_eq!(in_front(&router), [true]);
}

#[test]
fn the_pointer_on_the_plus_shows_new_tab_and_its_keys() {
    let mut router = flux();
    assert!(router.given(Input::PointerMoved(ON_THE_PLUS)));
    let keys = chord_of(Action::NewTab).to_symbols();
    assert_eq!(said(&router), [PLACEHOLDER, "~", "New tab", &keys]);
}
