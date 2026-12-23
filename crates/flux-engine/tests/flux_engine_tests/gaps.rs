use flux_engine::State;
use flux_input::{Input, PointerShape};
use flux_keys::Action;
use flux_math::{Point, Rect, Size};
use flux_testscene::HalfItsSize;

use crate::drive::{
    Drive as _, IN_THE_RIGHT_PANE, LEFT_PRESS, LEFT_RELEASE, ON_THE_BUTTON, ON_THE_FIRST_ROW,
    ON_THE_SEARCH, WASH, click, flux, hovered, outline_sides, said, washes, with_tabs,
};

// The gap of a split right is from 608 to 622.
const IN_THE_GAP: Point = Point::new(612.0, 300.0);

fn holding_the_gap() -> State {
    let mut state = flux();
    state.act(Action::SplitRight);
    let _taken = click(&mut state, IN_THE_GAP);
    state
}

// True when the move drew something new.
fn moved_to(state: &mut State, at: Point) -> bool {
    state.given(Input::PointerMoved(at))
}

#[test]
fn a_press_in_the_gap_between_panes_moves_no_focus_and_draws_nothing_new() {
    let mut state = flux();
    state.act(Action::SplitRight);
    let before = state.drawn();
    assert!(!click(&mut state, IN_THE_GAP));
    assert_eq!(state.drawn(), before);
}

// Moved 100 to the right: the right pane, in focus, starts 100
// further right, and so does the left side of its outline.
#[test]
fn a_gap_pressed_and_moved_follows_the_pointer_until_the_button_is_let_go() {
    let mut state = holding_the_gap();
    assert_eq!(outline_sides(&state)[0].origin.x, 614.0);
    assert!(moved_to(&mut state, Point::new(712.0, 300.0)));
    assert_eq!(outline_sides(&state)[0].origin.x, 714.0);
    assert!(
        !moved_to(&mut state, Point::new(712.0, 500.0)),
        "along the gap: nothing new to draw"
    );
    assert!(moved_to(&mut state, Point::new(512.0, 80.0)));
    assert_eq!(outline_sides(&state)[0].origin.x, 514.0);
    assert!(state.given(LEFT_RELEASE));
    assert!(!moved_to(&mut state, Point::new(800.0, 300.0)));
    assert_eq!(outline_sides(&state)[0].origin.x, 514.0, "let go: it stays");
}

#[test]
fn a_dragged_gap_stays_where_it_was_put_while_panes_split_and_the_window_grows() {
    let mut state = holding_the_gap();
    let _moved = moved_to(&mut state, Point::new(712.0, 300.0));
    let _let_go = state.given(LEFT_RELEASE);
    state.act(Action::SplitDown);
    assert_eq!(outline_sides(&state)[0].origin.x, 714.0);
    state.resize(Size::new(2000.0, 600.0), &HalfItsSize);
    let left = outline_sides(&state)[0].origin.x;
    assert!(left > 1300.0, "the same share of a wider room: {left}");
}

#[test]
fn while_a_gap_is_held_nothing_else_is_under_the_pointer() {
    let mut state = holding_the_gap();
    assert!(moved_to(&mut state, ON_THE_BUTTON), "the gap moved");
    assert!(
        !said(&state).contains(&"Toggle sidebar".to_owned()),
        "no tooltip is shown under a drag"
    );
    assert_eq!(washes(&state), [WASH], "the sidebar shows, and no more");
    assert!(!state.given(LEFT_PRESS), "a second press is no one's");
}

#[test]
fn the_window_losing_the_keyboard_lets_a_gap_go() {
    let mut state = holding_the_gap();
    assert!(state.given(Input::FocusLost));
    assert!(!moved_to(&mut state, Point::new(712.0, 300.0)));
    assert_eq!(outline_sides(&state)[0].origin.x, 614.0);
}

#[test]
fn a_pane_closed_by_a_key_while_its_gap_is_held_ends_the_drag() {
    let mut state = holding_the_gap();
    state.act(Action::ClosePane);
    assert!(!moved_to(&mut state, Point::new(712.0, 300.0)));
    assert_eq!(state.shape(), PointerShape::Arrow);
    assert!(
        click(&mut state, ON_THE_SEARCH),
        "the pointer is free again"
    );
}

// The move that finds the gap gone is also the one that brings
// the pointer, free again, onto the row.
#[test]
fn a_drag_ended_by_its_pane_closing_marks_what_the_pointer_comes_free_on() {
    let mut state = with_tabs(2);
    state.act(Action::SplitRight);
    let _taken = click(&mut state, IN_THE_GAP);
    state.act(Action::ClosePane);
    assert!(
        moved_to(&mut state, ON_THE_FIRST_ROW),
        "the row's mark is new"
    );
    assert_eq!(hovered(&state), [Rect::new(6.0, 74.0, 218.0, 32.0)]);
    assert!(!moved_to(&mut state, ON_THE_FIRST_ROW), "and drawn once");
}

#[test]
fn the_pointer_is_resize_arrows_over_a_gap_the_way_the_gap_moves() {
    let mut state = flux();
    state.act(Action::SplitRight);
    assert!(!moved_to(&mut state, IN_THE_GAP), "nothing new to draw");
    assert_eq!(state.shape(), PointerShape::SplitAcross);
    assert!(!moved_to(&mut state, IN_THE_RIGHT_PANE));
    assert_eq!(state.shape(), PointerShape::Arrow);
    state.act(Action::SplitDown);
    // The right side's gap is from 310 to 324 down.
    assert!(!moved_to(&mut state, Point::new(800.0, 315.0)));
    assert_eq!(state.shape(), PointerShape::SplitDown);
}

#[test]
fn a_held_gap_keeps_its_arrows_wherever_the_pointer_goes_until_let_go() {
    let mut state = holding_the_gap();
    let _moved = moved_to(&mut state, ON_THE_FIRST_ROW);
    assert_eq!(state.shape(), PointerShape::SplitAcross);
    let _let_go = state.given(LEFT_RELEASE);
    assert_eq!(state.shape(), PointerShape::Arrow, "on a row now");
}
