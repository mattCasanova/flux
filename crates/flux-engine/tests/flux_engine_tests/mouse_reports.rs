// A program that asked to be told of the mouse, on the alternate screen:
// what it is sent for a press, a drag, a move and the wheel.

use std::rc::Rc;

use flux_engine::Router;
use flux_input::{Input, Modifiers, Wheel};
use flux_math::Point;
use flux_mux::PaneId;

use crate::drive::{Drive as _, LEFT_PRESS, LEFT_RELEASE, told};
use crate::fakes::Desk;
use crate::wheel::a_hundred_lines;

// The pane's rows begin at 230 across and 34 down, and the made-up cell
// is 8 points by 16: this is in the 22nd cell of the 17th row.
const AT: Point = Point::new(400.0, 300.0);
const SAME_CELL: Point = Point::new(405.0, 305.0);
const NEXT_CELL: Point = Point::new(408.0, 316.0);
const ON_THE_SIDEBAR: Point = Point::new(100.0, 316.0);
const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};

// On the alternate screen, having asked for this.
fn asked(modes: &str) -> (Router, Rc<Desk>, PaneId) {
    let (mut router, desk, pane) = a_hundred_lines();
    desk.feed(pane, format!("\x1b[?1049h{modes}").as_bytes());
    let _taken = told(&mut router, pane);
    assert_eq!(desk.sent(), []);
    (router, desk, pane)
}

const PRESSES: &str = "\x1b[?1000h\x1b[?1006h";
const DRAGS: &str = "\x1b[?1002h\x1b[?1006h";
const MOVES: &str = "\x1b[?1003h\x1b[?1006h";

// What its program was sent since the last look, as text.
fn sent(desk: &Desk, pane: PaneId) -> Vec<String> {
    let sent = desk.sent().into_iter();
    sent.map(|(to, bytes)| {
        assert_eq!(to, pane);
        String::from_utf8_lossy(&bytes).replace('\x1b', "^")
    })
    .collect()
}

fn moves(router: &mut Router, to: Point) {
    let _drawn = router.given(Input::PointerMoved(to));
}

#[test]
fn a_press_and_its_release_are_sent_with_their_cells_and_nothing_between() {
    let (mut router, desk, pane) = asked(PRESSES);
    moves(&mut router, AT);
    assert_eq!(sent(&desk, pane), [""; 0], "it asked for no moves");
    let _pressed = router.given(LEFT_PRESS);
    assert_eq!(sent(&desk, pane), ["^[<0;22;17M"]);
    moves(&mut router, NEXT_CELL);
    assert_eq!(sent(&desk, pane), [""; 0], "nor for a drag");
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), ["^[<0;23;18m"]);
    let _again = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), [""; 0], "a release is sent once");
}

#[test]
fn a_drag_is_told_once_a_cell_to_one_that_asked_and_held_to_the_pane() {
    let (mut router, desk, pane) = asked(DRAGS);
    moves(&mut router, AT);
    let _pressed = router.given(LEFT_PRESS);
    moves(&mut router, SAME_CELL);
    assert_eq!(sent(&desk, pane), ["^[<0;22;17M"]);
    moves(&mut router, NEXT_CELL);
    moves(&mut router, NEXT_CELL);
    assert_eq!(sent(&desk, pane), ["^[<32;23;18M"]);
    // The press was the program's: so is the drag, wherever it goes.
    moves(&mut router, ON_THE_SIDEBAR);
    assert_eq!(sent(&desk, pane), ["^[<32;1;18M"]);
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), ["^[<0;1;18m"]);
    moves(&mut router, AT);
    assert_eq!(sent(&desk, pane), [""; 0], "with no button, no move");
}

#[test]
fn every_move_is_told_once_a_cell_to_one_that_asked_but_with_shift_held() {
    let (mut router, desk, pane) = asked(MOVES);
    moves(&mut router, AT);
    moves(&mut router, SAME_CELL);
    assert_eq!(sent(&desk, pane), ["^[<35;22;17M"]);
    moves(&mut router, NEXT_CELL);
    assert_eq!(sent(&desk, pane), ["^[<35;23;18M"]);
    let _held = router.given(Input::Modifiers(SHIFT));
    moves(&mut router, AT);
    assert_eq!(sent(&desk, pane), [""; 0]);
    moves(&mut router, ON_THE_SIDEBAR);
    let _let_go = router.given(Input::Modifiers(NONE));
    moves(&mut router, ON_THE_SIDEBAR);
    assert_eq!(sent(&desk, pane), [""; 0], "it is over no pane");
}

// The way past a program that asked for the mouse, as in xterm: asked
// about at the press alone, and the release goes where the press went.
#[test]
fn a_press_with_shift_selects_and_the_program_is_told_nothing_of_it() {
    let (mut router, desk, pane) = asked(DRAGS);
    moves(&mut router, AT);
    let _held = router.given(Input::Modifiers(SHIFT));
    let _pressed = router.given(LEFT_PRESS);
    let _let_go = router.given(Input::Modifiers(NONE));
    assert!(router.given(Input::PointerMoved(NEXT_CELL)), "it selects");
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), [""; 0]);
}

#[test]
fn the_old_form_is_sent_to_one_that_asked_for_no_other() {
    let (mut router, desk, pane) = asked("\x1b[?1000h");
    moves(&mut router, AT);
    let _pressed = router.given(LEFT_PRESS);
    let _released = router.given(LEFT_RELEASE);
    let bytes: Vec<Vec<u8>> = desk.sent().into_iter().map(|(_, bytes)| bytes).collect();
    assert_eq!(pane, pane);
    assert_eq!(
        bytes,
        [
            [0x1b, b'[', b'M', 32, 32 + 22, 32 + 17],
            [0x1b, b'[', b'M', 35, 32 + 22, 32 + 17]
        ]
    );
}

// Its rows are among the lines kept, under strips it knows nothing of.
#[test]
fn a_program_on_the_main_screen_is_told_nothing_and_a_press_there_selects() {
    let (mut router, desk, pane) = a_hundred_lines();
    desk.feed(pane, MOVES.as_bytes());
    let _taken = told(&mut router, pane);
    moves(&mut router, AT);
    let _pressed = router.given(LEFT_PRESS);
    assert!(router.given(Input::PointerMoved(NEXT_CELL)), "it selects");
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), [""; 0]);
}

// A program gone between a press and its release is owed none, and the
// shell's prompt is sent no report: the next press asks again.
#[test]
fn one_that_asks_no_more_is_told_no_more() {
    let (mut router, desk, pane) = asked(PRESSES);
    moves(&mut router, AT);
    let _pressed = router.given(LEFT_PRESS);
    assert_eq!(sent(&desk, pane).len(), 1);
    desk.feed(pane, b"\x1b[?1000l\x1b[?1049l");
    let _taken = told(&mut router, pane);
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), [""; 0]);
    // News of its going is on its way still at the next press.
    desk.feed(pane, b"\x1b[?1049h\x1b[?1000h");
    assert!(told(&mut router, pane));
    desk.feed(pane, b"\x1b[?1000l");
    let _selects = router.given(LEFT_PRESS);
    let _let_go = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), [""; 0]);
}

#[test]
fn the_window_losing_the_keyboard_sends_the_release_a_press_is_owed() {
    let (mut router, desk, pane) = asked(PRESSES);
    moves(&mut router, AT);
    let _pressed = router.given(LEFT_PRESS);
    let _lost = router.given(Input::FocusLost);
    assert_eq!(sent(&desk, pane), ["^[<0;22;17M", "^[<0;22;17m"]);
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(sent(&desk, pane), [""; 0]);
}

// The pointer may be let go outside the window.
#[test]
fn a_release_with_the_pointer_gone_is_told_at_the_cell_last_told() {
    let (mut router, desk, pane) = asked(DRAGS);
    moves(&mut router, AT);
    let _pressed = router.given(LEFT_PRESS);
    moves(&mut router, NEXT_CELL);
    let _left = router.given(Input::PointerLeft);
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(
        sent(&desk, pane),
        ["^[<0;22;17M", "^[<32;23;18M", "^[<0;23;18m"]
    );
}

// A report for each whole row, at the cell under the pointer: half a row
// is carried to the next turn, as where the wheel is arrows.
#[test]
fn the_wheel_is_told_as_the_mouse_a_report_a_row() {
    for modes in [PRESSES, DRAGS, MOVES] {
        let (mut router, desk, pane) = asked(modes);
        moves(&mut router, AT);
        let _moved = sent(&desk, pane);
        let wheel = |y| Input::Wheel(Wheel::Lines { x: 0.0, y });
        assert!(!router.given(wheel(2.0)), "nothing is drawn anew");
        assert_eq!(sent(&desk, pane), ["^[<64;22;17M^[<64;22;17M"]);
        let _down = router.given(wheel(-1.0));
        assert_eq!(sent(&desk, pane), ["^[<65;22;17M"]);
        let half = Input::Wheel(Wheel::Distance { x: 0.0, y: 8.0 });
        let _half = router.given(half.clone());
        assert_eq!(sent(&desk, pane), [""; 0], "half a row is no report yet");
        let _another = router.given(half);
        assert_eq!(sent(&desk, pane), ["^[<64;22;17M"]);
    }
}
