use std::rc::Rc;

use flux_config::Config;
use flux_drawlist::Item;
use flux_engine::Router;
use flux_input::{Composed, Input, Modifiers, NamedKey, Wheel};
use flux_keys::Action;
use flux_math::{Point, RowsUp, Size};
use flux_mux::{PaneId, Tab};
use flux_testscene::{HalfItsSize, named, typed};

use crate::drive::{
    Drive as _, LEFT_PRESS, ON_THE_BUTTON, ON_THE_EDGE, ON_THE_FIRST_ROW, WINDOW, any_moment,
    chord_of, every_pane, noting, on_a_desk, press, told,
};
use crate::fakes::{Desk, ShellsRecord};
use crate::terminals::lines;

// The main area is 770 points wide from 230, under a title bar of
// 34: split across, its left pane is under the first and its right
// pane under the second.
const ON_THE_LEFT_PANE: Point = Point::new(400.0, 300.0);
const ON_THE_RIGHT_PANE: Point = Point::new(900.0, 300.0);
const THE_PANES_TOP: f32 = 34.0;

fn notches(y: f32) -> Input {
    Input::Wheel(Wheel::Lines { x: 0.0, y })
}

// As a trackpad says it: how far, in points. The made-up cell is 16
// points tall.
fn points(y: f32) -> Input {
    Input::Wheel(Wheel::Distance { x: 0.0, y })
}

fn wheel_at(router: &mut Router, at: Point, wheel: Input) -> bool {
    let _marked = router.given(Input::PointerMoved(at));
    router.given(wheel)
}

fn in_focus(router: &Router) -> PaneId {
    router
        .tabs()
        .current_tab()
        .map_or_else(|| panic!("no tab is in front"), Tab::focus)
}

// Two panes side by side, the right one in focus, their shells
// noting what they are asked.
fn two_noting() -> (Router, Rc<ShellsRecord>, [PaneId; 2]) {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    assert_eq!(in_focus(&router), panes[1]);
    (router, shells, [panes[0], panes[1]])
}

#[test]
fn the_wheel_scrolls_the_pane_under_the_pointer_and_no_other_and_the_focus_stays() {
    let (mut router, shells, [left, right]) = two_noting();
    let _moved = wheel_at(&mut router, ON_THE_LEFT_PANE, notches(3.0));
    assert_eq!(shells.scrolled(), [(left, RowsUp::new(3.0))]);
    assert_eq!(in_focus(&router), right, "the focus is where it was");
    let _moved_too = wheel_at(&mut router, ON_THE_RIGHT_PANE, notches(-1.0));
    assert_eq!(shells.scrolled(), [(right, RowsUp::new(-1.0))]);
    assert_eq!(shells.sent(), [], "a wheel sends a shell's program nothing");
    assert_eq!(shells.rested(), [], "and is no typing");
}

// Up on a wheel is more than none from the window, and shows older
// lines. A notch is a row; a trackpad's points are that far in rows
// of the cell, 16 points tall here. Only up and down scroll: a
// swipe sideways is no scroll at all, and its pane's shell is asked
// nothing for it.
#[test]
fn a_notch_is_a_row_and_a_distance_is_that_far_in_rows_of_the_cell() {
    let (mut router, shells, [left, _]) = two_noting();
    let _pointer = router.given(Input::PointerMoved(ON_THE_LEFT_PANE));
    for wheel in [
        notches(1.0),
        notches(-2.0),
        notches(0.5),
        points(40.0),
        points(-8.0),
        Input::Wheel(Wheel::Lines { x: 5.0, y: 0.0 }),
        Input::Wheel(Wheel::Distance { x: 64.0, y: 4.0 }),
    ] {
        let _moved = router.given(wheel);
    }
    let rows: Vec<RowsUp> = shells.scrolled().into_iter().map(|(_, by)| by).collect();
    assert_eq!(
        rows,
        [1.0, -2.0, 0.5, 2.5, -0.5, 0.25].map(RowsUp::new),
        "all to the pane under the pointer, and nothing for the swipe sideways"
    );
    assert_eq!(every_pane(&router)[0], left);
}

#[test]
fn the_wheel_over_anything_but_a_pane_scrolls_nothing() {
    let (mut router, shells, _) = two_noting();
    for (at, what) in [
        (ON_THE_BUTTON, "the title bar's button"),
        (ON_THE_FIRST_ROW, "a row of the sidebar"),
        (ON_THE_EDGE, "the sidebar's edge"),
        (Point::new(615.0, 300.0), "the gap between the panes"),
    ] {
        assert!(!wheel_at(&mut router, at, notches(3.0)), "{what}");
        assert_eq!(shells.scrolled(), [], "{what}");
    }
    let _left = router.given(Input::PointerLeft);
    assert!(!router.given(notches(3.0)));
    assert_eq!(shells.scrolled(), [], "the pointer is off the window");
}

// While a part holds the pointer nothing is under it, and a drag
// that crosses a pane scrolls none.
#[test]
fn while_the_sidebars_edge_is_held_the_wheel_scrolls_nothing() {
    let (mut router, shells, _) = two_noting();
    let _on_the_edge = router.given(Input::PointerMoved(ON_THE_EDGE));
    let _held = router.given(LEFT_PRESS);
    let _dragged = router.given(Input::PointerMoved(ON_THE_LEFT_PANE));
    assert!(!router.given(notches(3.0)));
    assert_eq!(shells.scrolled(), []);
}

// Whatever is sent a program as typed puts the view of its pane at
// rest first, where the wheel has turned it. What sends nothing
// leaves the view where it is.
#[test]
fn what_is_typed_to_a_pane_puts_its_view_at_rest_and_what_sends_nothing_does_not() {
    let (mut router, shells, [_, right]) = two_noting();
    let _pointer = router.given(Input::PointerMoved(ON_THE_RIGHT_PANE));
    let turn_the_wheel = |turned_in: &mut Router| {
        let _moved = turned_in.given(notches(2.0));
    };

    turn_the_wheel(&mut router);
    let _typed = router.given(Input::Key(typed("a")));
    assert_eq!(shells.rested(), [right], "a key that types");
    turn_the_wheel(&mut router);
    let _entered = router.given(Input::Key(named(NamedKey::Enter)));
    assert_eq!(shells.rested(), [right], "a key that does not type");
    turn_the_wheel(&mut router);
    let _composed = router.given(Input::Composed(Composed {
        text: "é".to_owned(),
    }));
    assert_eq!(shells.rested(), [right], "text an input method made");
    let _sent = shells.sent();

    turn_the_wheel(&mut router);
    let _nothing_made = router.given(Input::Composed(Composed {
        text: String::new(),
    }));
    let _a_chord = press(&mut router, chord_of(Action::ToggleSidebar));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
    assert_eq!(shells.sent(), [], "none of these is sent");
    assert_eq!(shells.rested(), [], "so the view is left where it is");
}

// A key typed with no wheel turned asks its shell nothing: it is
// sent, and that is all.
#[test]
fn with_no_wheel_turned_a_key_typed_tells_no_view_to_rest_and_takes_no_frame() {
    let (mut router, desk, pane) = a_hundred_lines();
    let _taken_so_far = desk.takes();
    desk.feed(pane, b"\r\nmore");
    assert!(!router.given(Input::Key(typed("a"))));
    assert_eq!(desk.sent(), [(pane, b"a".to_vec())]);
    assert_eq!(desk.takes(), [], "what was written waits for news of it");

    let _up = wheel_at(&mut router, ON_THE_LEFT_PANE, notches(1.0));
    let _typed = router.given(Input::Key(typed("b")));
    let _both = desk.takes();
    assert!(!router.given(Input::Key(typed("c"))));
    assert_eq!(desk.takes(), [], "at rest again, the next key asks nothing");
}

// A swipe sideways is no scroll: the pane's shell is asked nothing
// for it, not what it has, and a key typed after it finds no view
// to put at rest.
#[test]
fn a_swipe_sideways_asks_the_panes_shell_nothing_and_turns_no_view() {
    let (mut router, desk, pane) = a_hundred_lines();
    let _pointer = router.given(Input::PointerMoved(ON_THE_LEFT_PANE));
    let _taken_so_far = desk.takes();
    desk.feed(pane, b"\r\nmore");
    assert!(!router.given(Input::Wheel(Wheel::Lines { x: 3.0, y: 0.0 })));
    assert!(!router.given(Input::Wheel(Wheel::Distance { x: 40.0, y: 0.0 })));
    assert_eq!(desk.takes(), [], "not asked what it has");

    let (mut noted, shells, [_, right]) = two_noting();
    let _over = noted.given(Input::PointerMoved(ON_THE_RIGHT_PANE));
    let _sideways = noted.given(Input::Wheel(Wheel::Lines { x: 3.0, y: 0.0 }));
    let _typed = noted.given(Input::Key(typed("a")));
    assert_eq!(shells.scrolled(), []);
    assert_eq!(shells.sent(), [(right, b"a".to_vec())]);
    assert_eq!(shells.rested(), [], "no wheel turned its view");
}

// A hundred numbered lines in a pane of 35 rows and no part of one, the
// cursor after the last: the pane shows 66 to 100.
const LINES: u16 = 100;
const ROWS: u16 = 35;
const WHOLE_ROWS: Size = Size::new(1000.0, 594.0);

fn a_hundred_lines() -> (Router, Rc<Desk>, PaneId) {
    let (mut router, desk) = on_a_desk();
    router.resize(WHOLE_ROWS, any_moment());
    let _as_tall = desk.takes();
    let pane = every_pane(&router)[0];
    let written: Vec<String> = (1..=LINES).map(|number| format!("line {number}")).collect();
    desk.feed(pane, written.join("\r\n").as_bytes());
    assert!(told(&mut router, pane));
    assert_eq!(lines(&router.drawn()), numbered(66, ROWS));
    (router, desk, pane)
}

fn numbered(from: u16, rows: u16) -> Vec<(u16, String)> {
    (0..rows)
        .map(|row| (row, format!("line {}", from + row)))
        .collect()
}

// How far above the pane's top its grid starts, in points.
fn above_the_pane(router: &Router) -> f32 {
    let list = router.drawn();
    let tops: Vec<f32> = list
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::CellGrid(grid) => Some(THE_PANES_TOP - grid.origin.y),
            Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect();
    assert_eq!(tops.len(), 1, "one pane");
    tops[0]
}

#[test]
fn the_wheel_turned_up_draws_the_lines_that_had_left_the_screen_and_down_the_newest_again() {
    let (mut router, desk, _) = a_hundred_lines();
    assert!(
        wheel_at(&mut router, ON_THE_LEFT_PANE, notches(3.0)),
        "the view moved, which is drawn"
    );
    assert_eq!(lines(&router.drawn()), numbered(63, ROWS));
    assert!(router.given(notches(-1.0)));
    assert_eq!(lines(&router.drawn()), numbered(64, ROWS));
    assert!(router.given(notches(-9.0)), "past the rest is the rest");
    assert_eq!(lines(&router.drawn()), numbered(66, ROWS));
    assert!(
        !router.given(notches(-1.0)),
        "and no further: nothing drawn"
    );
    assert_eq!(desk.sent(), [], "none of it sent the program anything");
}

// Half a row up: the row above is half in view at the pane's top,
// so the grid starts half a cell above the pane and holds a row
// more.
#[test]
fn a_trackpad_moves_the_view_a_part_of_a_row_and_the_grid_starts_that_part_above_the_pane() {
    let (mut router, _, _) = a_hundred_lines();
    assert!(wheel_at(&mut router, ON_THE_LEFT_PANE, points(8.0)));
    assert_eq!(lines(&router.drawn()), numbered(65, ROWS + 1));
    assert!((above_the_pane(&router) - 8.0).abs() < 0.001);
    assert!(router.given(points(4.0)));
    assert!((above_the_pane(&router) - 4.0).abs() < 0.001);
    assert!(router.given(points(4.0)), "a whole row up");
    assert_eq!(lines(&router.drawn()), numbered(65, ROWS));
    assert!(above_the_pane(&router).abs() < 0.001);
}

#[test]
fn the_wheel_stops_at_the_oldest_line_kept() {
    let (mut router, _, _) = a_hundred_lines();
    assert!(wheel_at(&mut router, ON_THE_LEFT_PANE, notches(500.0)));
    assert_eq!(lines(&router.drawn()), numbered(1, ROWS));
    assert!(!router.given(notches(1.0)));
}

#[test]
fn a_key_typed_brings_a_scrolled_view_back_to_rest_and_that_is_drawn() {
    let (mut router, desk, pane) = a_hundred_lines();
    let _up = wheel_at(&mut router, ON_THE_LEFT_PANE, notches(10.0));
    assert_eq!(lines(&router.drawn()), numbered(56, ROWS));
    assert!(router.given(Input::Key(typed("l"))), "the view moved");
    assert_eq!(desk.sent(), [(pane, b"l".to_vec())]);
    assert_eq!(lines(&router.drawn()), numbered(66, ROWS));
    assert!(
        !router.given(Input::Key(typed("s"))),
        "at rest already, a key draws nothing by itself"
    );
    assert_eq!(desk.sent(), [(pane, b"s".to_vec())]);
}

// A view scrolled up stays on its lines while the program writes.
#[test]
fn a_scrolled_view_stays_on_its_lines_while_the_program_writes_on() {
    let (mut router, desk, pane) = a_hundred_lines();
    let _up = wheel_at(&mut router, ON_THE_LEFT_PANE, notches(10.0));
    desk.feed(pane, b"\r\nline 101\r\nline 102");
    let _taken = told(&mut router, pane);
    assert_eq!(lines(&router.drawn()), numbered(56, ROWS));
}

// vim, less: nothing is kept above the alternate screen, and the
// wheel is sent as the arrows that move such a program, one a row,
// in the form the program asked its cursor keys in.
#[test]
fn on_the_alternate_screen_the_wheel_is_sent_as_arrows_in_the_form_the_program_asked_for() {
    let (mut router, desk, pane) = a_hundred_lines();
    desk.feed(pane, b"\x1b[?1049h");
    let _taken = told(&mut router, pane);
    let before = lines(&router.drawn());
    assert!(
        !wheel_at(&mut router, ON_THE_LEFT_PANE, notches(2.0)),
        "nothing is drawn for it: the program draws what it does with the keys"
    );
    assert_eq!(desk.sent(), [(pane, b"\x1b[A\x1b[A".to_vec())]);
    assert!(!router.given(notches(-1.0)));
    assert_eq!(desk.sent(), [(pane, b"\x1b[B".to_vec())]);
    assert_eq!(lines(&router.drawn()), before);

    desk.feed(pane, b"\x1b[?1h");
    let _asked = told(&mut router, pane);
    assert!(!router.given(notches(1.0)));
    assert!(!router.given(notches(-3.0)));
    assert_eq!(
        desk.sent(),
        [
            (pane, b"\x1bOA".to_vec()),
            (pane, b"\x1bOB\x1bOB\x1bOB".to_vec())
        ],
        "the application form"
    );
}

// A wheel goes on turning a moment after the hand has left it. A
// turn that comes once `less` has gone, with news of that still on
// its way, goes by what the program asks now: the shell's prompt
// is sent no arrows, and the main screen's view moves.
#[test]
fn a_wheel_goes_by_what_the_program_asks_now_and_not_by_the_last_news_of_it() {
    let (mut router, desk, pane) = a_hundred_lines();
    desk.feed(pane, b"\x1b[?1049h");
    assert!(
        wheel_at(&mut router, ON_THE_LEFT_PANE, notches(1.0)),
        "what the shell was asked for came with the program's new screen, which is drawn"
    );
    assert_eq!(lines(&router.drawn()), [], "the alternate screen, blank");
    assert_eq!(
        desk.sent(),
        [(pane, b"\x1b[A".to_vec())],
        "an arrow, though no news said the program had switched"
    );
    let _news = told(&mut router, pane);

    desk.feed(pane, b"\x1b[?1049l");
    assert!(router.given(notches(10.0)), "the main screen's view moves");
    assert_eq!(desk.sent(), [], "and the prompt is sent no arrows");
    assert_eq!(lines(&router.drawn()), numbered(56, ROWS));
}

#[test]
fn parts_of_a_row_on_the_alternate_screen_are_carried_until_they_come_to_an_arrow() {
    let (mut router, desk, pane) = a_hundred_lines();
    desk.feed(pane, b"\x1b[?1049h");
    let _taken = told(&mut router, pane);
    let _half = wheel_at(&mut router, ON_THE_LEFT_PANE, points(8.0));
    assert_eq!(desk.sent(), [], "half a row is no arrow yet");
    let _another_half = router.given(points(8.0));
    assert_eq!(desk.sent(), [(pane, b"\x1b[A".to_vec())]);
}

// A program that asked to be told of the mouse is not sent arrows,
// and until mouse reports are built it is sent nothing. Nor is one
// that asked for the wheel not to be arrows (mode 1007 reset).
#[test]
fn a_program_that_asked_for_mouse_reports_or_for_no_arrows_is_sent_nothing_by_the_wheel() {
    for asks in [
        &b"\x1b[?1000h"[..],
        b"\x1b[?1002h",
        b"\x1b[?1003h",
        b"\x1b[?1007l",
    ] {
        let (mut router, desk, pane) = a_hundred_lines();
        desk.feed(pane, b"\x1b[?1049h");
        desk.feed(pane, asks);
        let _taken = told(&mut router, pane);
        assert!(!wheel_at(&mut router, ON_THE_LEFT_PANE, notches(3.0)));
        assert!(!router.given(points(-40.0)));
        assert_eq!(desk.sent(), [], "{asks:?}");
    }
}

// The main screen's view was scrolled when the program switched,
// and is where it was once the program has gone: the wheel over
// the alternate screen moved nothing of it.
#[test]
fn the_wheel_over_the_alternate_screen_leaves_the_main_screens_view_where_it_was() {
    let (mut router, desk, pane) = a_hundred_lines();
    let _up = wheel_at(&mut router, ON_THE_LEFT_PANE, notches(10.0));
    desk.feed(pane, b"\x1b[?1049h\x1b[?1007l");
    let _taken = told(&mut router, pane);
    let _nothing = router.given(notches(5.0));
    desk.feed(pane, b"\x1b[?1049l");
    let _back = told(&mut router, pane);
    assert_eq!(lines(&router.drawn()), numbered(56, ROWS));
}
