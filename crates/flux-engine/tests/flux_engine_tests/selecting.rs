// What the pointer selects in a pane, in its output and in its box, and what
// is copied of it.

use std::time::Duration;

use flux_clipboard::Held;
use flux_input::{Button, Input, Modifiers, NamedKey, Press};
use flux_keys::Action;
use flux_math::Point;
use flux_testlog::logged;
use flux_testscene::{CELL, named, typed};

use crate::box_pane::{ASKS_AFTER, Pane, ends, opens, replies, runs};
use crate::drive::{WINDOW, chord_of, handed, places};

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
const A_MOMENT: Duration = Duration::from_millis(600);

// A pane whose output is these rows, at its foot over the box.
fn showing(rows: &str) -> Pane {
    let mut pane = Pane::at_a_prompt();
    pane.writes(&[&*runs(), rows, &ends()].concat());
    pane.passes(ASKS_AFTER);
    pane.writes(&replies(2, None, "line="));
    let _asked = pane.sent();
    pane
}

fn button(press: Press) -> Input {
    Input::Button {
        button: Button::Left,
        press,
    }
}

// Where a column of the output's row is, counted up from the last, which is
// nought. The box has 35 points under it.
fn on_row(pane: &Pane, up: f32, column: f32) -> Point {
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    Point::new(
        place.origin.x + column * CELL.width,
        place.bottom() - 35.0 - (up + 0.5) * CELL.height,
    )
}

fn in_the_box(pane: &Pane, column: f32) -> Point {
    let (_, place) = pane.boxes().pop().expect("a box");
    let (left, top) = (place.origin.x, place.origin.y);
    Point::new(left + column * CELL.width, top + 8.0)
}

fn presses(pane: &mut Pane, at: Point) {
    pane.gives(Input::PointerMoved(at));
    pane.gives(button(Press::Pressed));
}

fn clicks(pane: &mut Pane, at: Point) {
    presses(pane, at);
    pane.gives(button(Press::Released));
}

fn clicks_the_box(pane: &mut Pane, column: f32) {
    let at = in_the_box(pane, column);
    clicks(pane, at);
}

fn clicks_a_row(pane: &mut Pane, up: f32, column: f32) {
    let at = on_row(pane, up, column);
    clicks(pane, at);
}

fn drags(pane: &mut Pane, from: Point, to: Point) {
    pane.passes(A_MOMENT);
    presses(pane, from);
    pane.gives(Input::PointerMoved(to));
    pane.gives(button(Press::Released));
}

fn copied(pane: &mut Pane) -> Option<String> {
    pane.board.hold(Held::Nothing);
    pane.presses_action(Action::Copy);
    pane.board.text()
}

fn is_marked(pane: &Pane) -> bool {
    let mark = pane.router.theme().ui.selection;
    let list = pane.router.draw_list(handed(pane.now));
    list.cell_grids()
        .any(|grid| grid.fills.iter().any(|fill| fill.color == mark))
}

#[test]
fn a_drag_over_the_output_marks_what_cmd_c_copies_and_a_press_clears_it() {
    let mut pane = showing("one two  \r\nthree four\r\n");
    let (from, to) = (on_row(&pane, 1.0, 4.0), on_row(&pane, 0.0, 5.0));
    drags(&mut pane, from, to);
    assert!(is_marked(&pane));
    assert_eq!(copied(&mut pane).as_deref(), Some("two\nthree"));
    assert_eq!(pane.sent(), [b""; 0]);
    pane.passes(A_MOMENT);
    clicks(&mut pane, from);
    assert!(!is_marked(&pane));
    assert_eq!(
        copied(&mut pane).as_deref(),
        Some("one two\nthree four"),
        "nothing is selected, and the block that was clicked is copied whole"
    );
}

#[test]
fn two_presses_take_a_word_three_a_line_and_one_with_shift_goes_on_to_there() {
    let mut pane = showing("cat a-b/c.rs now\r\nnext\r\n");
    let on_the_path = on_row(&pane, 1.0, 6.2);
    // One press selects nothing and picks its block, which is then copied.
    let block = "cat a-b/c.rs now\nnext";
    let all = [
        Some(block),
        Some("a-b/c.rs"),
        Some("cat a-b/c.rs now\n"),
        Some(block),
    ];
    for taken in all {
        clicks(&mut pane, on_the_path);
        assert_eq!(copied(&mut pane).as_deref(), taken);
    }
    pane.passes(A_MOMENT);
    clicks_a_row(&mut pane, 1.0, 4.0);
    pane.gives(Input::Modifiers(SHIFT));
    clicks_a_row(&mut pane, 1.0, 7.0);
    clicks_a_row(&mut pane, 0.0, 2.0);
    pane.gives(Input::Modifiers(NONE));
    assert_eq!(copied(&mut pane).as_deref(), Some("a-b/c.rs now\nne"));
}

#[test]
fn a_drag_past_the_top_scrolls_until_it_is_let_go_and_takes_what_comes_into_view() {
    let rows: Vec<String> = (0..80_u8).map(|row| format!("row {row}\r\n")).collect();
    let mut pane = showing(&rows.concat());
    let from = on_row(&pane, 0.0, 6.0);
    presses(&mut pane, from);
    pane.gives(Input::PointerMoved(Point::new(from.x, 1.0)));
    let before = copied(&mut pane).expect("some").lines().count();
    for _ in 0..4_u8 {
        assert!(pane.router.next_wake(pane.now).is_some());
        assert!(pane.passes(Duration::from_millis(30)));
    }
    let after = copied(&mut pane).expect("more");
    assert!(after.lines().count() >= before + 8, "{before}: {after}");
    assert!(after.ends_with("row 79"));
    pane.gives(button(Press::Released));
    pane.passes(A_MOMENT);
    assert_eq!(copied(&mut pane), Some(after), "it stays as it was");
}

#[test]
fn typing_in_the_box_and_an_escape_let_go_of_what_is_selected_over_it() {
    let let_go: [fn(&mut Pane); 4] = [
        |pane| pane.types("x"),
        |pane| {
            pane.presses(named(NamedKey::Escape), NONE);
        },
        |pane| {
            pane.enters();
        },
        |pane| clicks_the_box(pane, 0.0),
    ];
    for does in let_go {
        let mut pane = showing("one\r\n");
        let (from, to) = (on_row(&pane, 0.0, 0.4), on_row(&pane, 0.0, 3.0));
        drags(&mut pane, from, to);
        assert!(is_marked(&pane));
        pane.presses(named(NamedKey::ArrowLeft), NONE);
        assert!(is_marked(&pane), "a move of the caret does not");
        does(&mut pane);
        assert!(!is_marked(&pane));
        assert_eq!(copied(&mut pane), None);
    }
}

#[test]
fn a_press_in_the_box_puts_the_caret_there_and_a_drag_selects_what_a_key_replaces() {
    let mut pane = Pane::at_a_prompt();
    pane.types("git log main");
    clicks_the_box(&mut pane, 4.0);
    assert_eq!(pane.caret(), Some(4));
    let (from, to) = (in_the_box(&pane, 4.0), in_the_box(&pane, 7.0));
    drags(&mut pane, from, to);
    assert_eq!(copied(&mut pane).as_deref(), Some("log"));
    pane.types("diff");
    assert_eq!(pane.text(), "git diff main");
    pane.passes(A_MOMENT);
    for taken in [None, Some("main"), Some("git diff main")] {
        clicks_the_box(&mut pane, 10.5);
        assert_eq!(copied(&mut pane).as_deref(), taken);
    }
    pane.presses_action(Action::Cut);
    assert_eq!(
        (pane.text().as_str(), pane.board.text()),
        ("", Some("git diff main".to_owned()))
    );
    pane.presses_action(Action::Undo);
    assert_eq!(pane.text(), "git diff main");
    pane.router.run(Action::Redo, handed(pane.now));
    assert_eq!(pane.text(), "");
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn an_interrupts_line_can_be_had_again_and_one_that_ran_cannot() {
    let mut pane = Pane::at_a_prompt();
    pane.types("rm -r x");
    pane.presses(typed("c"), crate::box_pane::ctrl());
    assert_eq!(pane.sent(), [b"\x03"]);
    pane.writes(&["\r\n", &*opens()].concat());
    pane.presses_action(Action::Undo);
    assert_eq!(pane.text(), "rm -r x");
    pane.enters();
    pane.writes(&[crate::box_pane::takes(3), runs(), ends()].concat());
    pane.presses_action(Action::Undo);
    assert_eq!(pane.text(), "", "the shell has it");
}

#[test]
fn the_line_s_ends_are_the_boxs_with_one_pane_and_the_focus_chord_is_the_focuss_with_two() {
    let mut pane = Pane::at_a_prompt();
    pane.types("one two");
    // On a Mac the focus chord is Cmd+arrow, and with one pane that
    // chord is the box's: it goes to the line's end. On Linux the
    // box uses Home and End, and the focus chord is Ctrl+Shift+arrow.
    if cfg!(target_os = "macos") {
        pane.presses(
            named(NamedKey::ArrowLeft),
            chord_of(Action::FocusPaneLeft).modifiers,
        );
        assert_eq!(pane.caret(), Some(0));
        pane.presses(
            named(NamedKey::ArrowRight),
            chord_of(Action::FocusPaneRight).modifiers,
        );
    } else {
        pane.presses(named(NamedKey::Home), NONE);
        assert_eq!(pane.caret(), Some(0));
        pane.presses(named(NamedKey::End), NONE);
    }
    assert_eq!(pane.caret(), Some(7));
    pane.router.run(Action::SplitRight, handed(pane.now));
    let focus = |of: &Pane| of.router.tabs().current_tab().map(flux_mux::Tab::focus);
    let right = focus(&pane);
    pane.presses_action(Action::FocusPaneLeft);
    assert_ne!(focus(&pane), right);
}

#[test]
fn nothing_copied_is_in_the_log_and_a_clipboard_that_takes_nothing_is_said_on_screen() {
    let mut pane = Pane::at_a_prompt();
    pane.types("secret");
    let ((), lines) = logged(|| {
        clicks_the_box(&mut pane, 2.0);
        clicks_the_box(&mut pane, 2.0);
        assert_eq!(copied(&mut pane).as_deref(), Some("secret"));
        pane.board.fail("in use");
        pane.presses_action(Action::Cut);
        assert!(!format!("{:?}", pane.router).contains("secret"));
    });
    assert!(
        !lines.iter().any(|(_, line)| line.contains("secret")),
        "{lines:?}"
    );
    assert_eq!(pane.text(), "secret", "and it is not cut");
    let list = pane.router.draw_list(handed(pane.now));
    assert!(list.texts().any(|text| text.content.contains("in use")));
}
