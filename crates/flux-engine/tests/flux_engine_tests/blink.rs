// `[cursor] blink`: the cursor that typing goes to is drawn for a turn and
// not for the next, counted from the last key. The router is handed every
// moment, so a test says how long has passed.

use std::time::Duration;

use flux_drawlist::{FillKind, Item};
use flux_engine::Live;
use flux_input::Input;

use crate::box_pane::Pane;
use crate::box_rules::the_file_has;
use crate::drive::handed;
use crate::live::at_the_start;

// The old Flux's.
const TURN: Duration = Duration::from_millis(530);
const ALMOST_A_TURN: Duration = Duration::from_millis(529);
const A_MOMENT: Duration = Duration::from_millis(1);

// The kind of each fill in the cursor's color, at the pane's moment.
fn cursors(pane: &Pane) -> Vec<FillKind> {
    let color = pane.router.theme().ui.cursor;
    let list = pane.router.draw_list(handed(pane.now));
    let mut kinds = Vec::new();
    for item in list.items() {
        if let Item::CellGrid(grid) = item {
            let its = grid.fills.iter().filter(|fill| fill.color == color);
            kinds.extend(its.map(|fill| fill.kind));
        }
    }
    kinds
}

// The settings file says the cursor blinks, the notice of the read has come
// down, and a key was pressed at the pane's moment.
fn blinking(mut pane: Pane) -> Pane {
    let live = Live {
        terminal: at_the_start().terminal.with_cursor_blinks(true),
        ..at_the_start()
    };
    let _noticed = the_file_has(&mut pane, live);
    pane.passes(Duration::from_secs(60));
    pane.types("a");
    pane
}

const ON: [FillKind; 1] = [FillKind::Whole];
const OFF: [FillKind; 0] = [];

#[test]
fn where_the_settings_say_nothing_no_cursor_blinks_and_nothing_wakes_for_one() {
    let mut pane = Pane::new();
    pane.types("a");
    assert_eq!(pane.router.next_wake(pane.now), None);
    assert!(!pane.passes(TURN));
    assert_eq!(cursors(&pane), ON);
    assert!(!pane.passes(TURN));
    assert_eq!(cursors(&pane), ON);
}

#[test]
fn a_cursor_that_blinks_is_drawn_for_a_turn_and_not_for_the_next() {
    let mut pane = blinking(Pane::new());
    assert_eq!(cursors(&pane), ON);
    assert_eq!(pane.router.next_wake(pane.now), Some(pane.now + TURN));
    assert!(!pane.passes(ALMOST_A_TURN), "nothing is drawn again");
    assert_eq!(cursors(&pane), ON);
    assert!(pane.passes(A_MOMENT));
    assert_eq!(cursors(&pane), OFF);
    assert_eq!(pane.router.next_wake(pane.now), Some(pane.now + TURN));
    assert!(pane.passes(TURN));
    assert_eq!(cursors(&pane), ON);
}

#[test]
fn a_key_shows_it_at_once_and_starts_its_count_again() {
    let mut pane = blinking(Pane::new());
    assert!(pane.passes(TURN));
    assert_eq!(cursors(&pane), OFF);
    pane.passes(TURN / 2);
    pane.types("b");
    assert_eq!(cursors(&pane), ON);
    assert!(!pane.passes(ALMOST_A_TURN), "a whole turn from the key");
    assert_eq!(cursors(&pane), ON);
    assert!(pane.passes(A_MOMENT));
    assert_eq!(cursors(&pane), OFF);
}

// A window that was not woken in time: the turns are counted from the key,
// not from the tick that came late.
#[test]
fn a_tick_that_comes_late_leaves_the_next_on_its_beat() {
    let mut pane = blinking(Pane::new());
    let key = pane.now;
    assert!(pane.passes(TURN + TURN / 2));
    assert_eq!(cursors(&pane), OFF);
    assert_eq!(pane.router.next_wake(pane.now), Some(key + TURN * 2));
    pane.passes(TURN * 2);
    assert_eq!(cursors(&pane), OFF, "three turns and a half from the key");
    assert_eq!(pane.router.next_wake(pane.now), Some(key + TURN * 4));
}

#[test]
fn the_caret_of_a_pane_s_box_blinks_as_a_shell_s_cursor_does() {
    let mut pane = blinking(Pane::at_a_prompt());
    assert_eq!(pane.caret(), Some(1));
    assert!(pane.passes(TURN));
    assert_eq!(pane.caret(), None);
    assert_eq!(pane.text(), "a", "its text stays");
    assert!(pane.passes(TURN));
    assert_eq!(pane.caret(), Some(1));
}

// The border a pane's cursor is where typing does not go there says where
// it is, and stays.
#[test]
fn a_window_without_the_keyboard_keeps_its_cursor_and_is_not_woken_for_it() {
    let mut pane = blinking(Pane::new());
    assert!(pane.gives(Input::FocusLost));
    let [FillKind::Border { .. }] = cursors(&pane)[..] else {
        panic!("a border: {:?}", cursors(&pane));
    };
    assert_eq!(pane.router.next_wake(pane.now), None);
    assert!(!pane.passes(TURN));
    assert_eq!(cursors(&pane).len(), 1);
    // Back, it is drawn at once and for a whole turn, whatever was left of
    // the one it was in.
    assert!(pane.gives(Input::FocusGained));
    assert_eq!(cursors(&pane), ON);
    assert!(!pane.passes(ALMOST_A_TURN));
    assert_eq!(cursors(&pane), ON);
    assert!(pane.passes(A_MOMENT));
    assert_eq!(cursors(&pane), OFF);
}
