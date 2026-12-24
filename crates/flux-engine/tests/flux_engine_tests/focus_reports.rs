use std::rc::Rc;

use flux_engine::Router;
use flux_input::{Input, NamedKey, Wheel};
use flux_keys::Action;
use flux_mux::{PaneId, Tab};
use flux_testscene::{named, typed};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, IN_THE_RIGHT_PANE, ON_THE_SEARCH, click, every_pane, on_a_desk,
    told,
};
use crate::fakes::Desk;

const ASK: &[u8] = b"\x1b[?1004h";
const TAKE_BACK: &[u8] = b"\x1b[?1004l";
const GAINED: &[u8] = b"\x1b[I";
const LOST: &[u8] = b"\x1b[O";

fn in_focus(router: &Router) -> PaneId {
    router
        .tabs()
        .current_tab()
        .map_or_else(|| panic!("no tab is in front"), Tab::focus)
}

// The program in `pane` asks to be told of the keyboard gained and
// lost, and the state hears of it.
fn asks(router: &mut Router, desk: &Desk, pane: PaneId) {
    desk.feed(pane, ASK);
    let _nothing_drawn = told(router, pane);
}

fn gained(pane: PaneId) -> (PaneId, Vec<u8>) {
    (pane, GAINED.to_vec())
}

fn lost(pane: PaneId) -> (PaneId, Vec<u8>) {
    (pane, LOST.to_vec())
}

// Two panes side by side, the right one in focus, each program
// asking to be told.
fn two_that_ask() -> (Router, Rc<Desk>, [PaneId; 2]) {
    let (mut router, desk) = on_a_desk();
    let left = in_focus(&router);
    router.act(Action::SplitRight);
    let right = in_focus(&router);
    asks(&mut router, &desk, left);
    asks(&mut router, &desk, right);
    assert_eq!(desk.sent(), [], "asking is answered nothing");
    (router, desk, [left, right])
}

#[test]
fn a_program_that_asked_is_told_when_the_window_loses_the_keyboard_and_gains_it() {
    let (mut router, desk) = on_a_desk();
    let pane = in_focus(&router);
    asks(&mut router, &desk, pane);
    assert_eq!(desk.sent(), [], "it had the keyboard when it asked");

    let _a_border = router.given(Input::FocusLost);
    assert_eq!(desk.sent(), [lost(pane)]);
    let _solid = router.given(Input::FocusGained);
    assert_eq!(desk.sent(), [gained(pane)]);
}

#[test]
fn told_the_same_twice_the_program_is_told_once() {
    let (mut router, desk) = on_a_desk();
    let pane = in_focus(&router);
    asks(&mut router, &desk, pane);
    let _a_border = router.given(Input::FocusLost);
    assert!(!router.given(Input::FocusLost));
    assert_eq!(desk.sent(), [lost(pane)]);
    let _solid = router.given(Input::FocusGained);
    assert!(!router.given(Input::FocusGained));
    assert_eq!(desk.sent(), [gained(pane)]);
}

#[test]
fn a_program_that_did_not_ask_or_took_the_asking_back_is_told_nothing() {
    let (mut router, desk) = on_a_desk();
    let pane = in_focus(&router);
    let _a_border = router.given(Input::FocusLost);
    let _solid = router.given(Input::FocusGained);
    assert_eq!(desk.sent(), [], "it never asked");

    asks(&mut router, &desk, pane);
    desk.feed(pane, TAKE_BACK);
    let _nothing_drawn = told(&mut router, pane);
    let _a_border_again = router.given(Input::FocusLost);
    let _solid_again = router.given(Input::FocusGained);
    assert_eq!(desk.sent(), [], "it took the asking back");
}

// Only the pane a key typed now would go to has the keyboard: the
// pane beside it was told it lost the keyboard when the focus left
// it, and is told nothing when the window loses it too.
#[test]
fn the_focus_moving_between_panes_tells_one_it_lost_the_keyboard_and_the_other_it_gained_it() {
    let (mut router, desk, [left, right]) = two_that_ask();
    router.act(Action::FocusPaneLeft);
    assert_eq!(desk.sent(), [lost(right), gained(left)]);

    let _a_border = router.given(Input::FocusLost);
    assert_eq!(desk.sent(), [lost(left)], "the right one had lost it");
    let _solid = router.given(Input::FocusGained);
    assert_eq!(desk.sent(), [gained(left)]);

    let _to_the_right = click(&mut router, IN_THE_RIGHT_PANE);
    assert_eq!(in_focus(&router), right);
    assert_eq!(desk.sent(), [lost(left), gained(right)]);
}

// While the window has not the keyboard no pane has it: the focus
// moved then tells nobody, and the pane it came to is the one told
// once the window has the keyboard again.
#[test]
fn the_focus_moved_while_the_window_has_no_keyboard_is_told_when_the_window_gains_it() {
    let (mut router, desk, [left, right]) = two_that_ask();
    let _a_border = router.given(Input::FocusLost);
    assert_eq!(desk.sent(), [lost(right)]);
    router.act(Action::FocusPaneLeft);
    assert_eq!(desk.sent(), []);
    let _solid = router.given(Input::FocusGained);
    assert_eq!(desk.sent(), [gained(left)]);
}

// The search field's keys are not the pane's: its program is told
// as its cursor shows, a border while the field is typed in.
#[test]
fn the_search_field_taking_the_keys_tells_the_pane_it_lost_them_and_giving_them_back_that_it_gained_them()
 {
    let (mut router, desk) = on_a_desk();
    let pane = in_focus(&router);
    asks(&mut router, &desk, pane);
    assert!(click(&mut router, ON_THE_SEARCH));
    assert_eq!(desk.sent(), [lost(pane)]);
    assert!(router.given(Input::Key(typed("a"))));
    assert_eq!(desk.sent(), [], "typed in the field");
    assert!(router.given(Input::Key(named(NamedKey::Escape))));
    assert_eq!(desk.sent(), [gained(pane)]);
}

#[test]
fn a_tab_going_behind_tells_its_pane_it_lost_the_keyboard_and_coming_back_that_it_gained_it() {
    let (mut router, desk) = on_a_desk();
    let first = in_focus(&router);
    asks(&mut router, &desk, first);
    router.act(Action::NewTab);
    let second = in_focus(&router);
    assert_eq!(desk.sent(), [lost(first)], "the new pane never asked");

    asks(&mut router, &desk, second);
    router.act(Action::PrevTab);
    assert_eq!(desk.sent(), [lost(second), gained(first)]);
}

// A pane that closes is told nothing: its program is gone, or on
// its way. The pane the focus comes to is told it has the keyboard.
#[test]
fn a_pane_closed_with_the_keyboard_is_told_nothing_and_the_one_the_focus_comes_to_gains_it() {
    let (mut router, desk, [left, _right]) = two_that_ask();
    router.act(Action::ClosePane);
    assert_eq!(in_focus(&router), left);
    assert_eq!(desk.sent(), [gained(left)]);
}

// A report is no typing: a view the wheel turned stays where it
// is, and the next key puts it at rest.
#[test]
fn a_report_of_the_keyboard_leaves_a_scrolled_view_where_the_wheel_put_it() {
    let (mut router, desk) = on_a_desk();
    let pane = in_focus(&router);
    asks(&mut router, &desk, pane);
    let _over_the_pane = router.given(Input::PointerMoved(IN_THE_MAIN_AREA));
    let _scrolled = router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 }));
    let _a_border = router.given(Input::FocusLost);
    let _solid = router.given(Input::FocusGained);
    assert_eq!(desk.sent(), [lost(pane), gained(pane)]);
    assert_eq!(desk.rested(), [], "no report rests a view");

    let _typed = router.given(Input::Key(typed("k")));
    assert_eq!(desk.rested(), [pane], "the wheel had turned it");
}

// Whether a program asked is asked of its shell at the moment, and
// not read as the last news of it left it: a program that asked
// just before the window lost the keyboard, with that news still on
// its way, is told, and one that just took the asking back is not.
#[test]
fn a_report_goes_by_what_the_program_asks_now_with_news_of_it_still_on_its_way() {
    let (mut router, desk) = on_a_desk();
    let pane = in_focus(&router);
    desk.feed(pane, ASK);
    let _a_border = router.given(Input::FocusLost);
    assert_eq!(desk.sent(), [lost(pane)]);

    desk.feed(pane, TAKE_BACK);
    let _solid = router.given(Input::FocusGained);
    assert_eq!(desk.sent(), [], "it no longer asks");
}

// The take that asks is a take as any other, and may be the first
// to learn that the shell has ended: its pane is closed in the same
// change, as at any take, and the pane the focus then comes to has
// the keyboard.
#[test]
fn a_shell_found_ended_by_the_take_before_a_report_has_its_pane_closed_in_that_change() {
    let (mut router, desk, [left, right]) = two_that_ask();
    desk.end(left);
    router.act(Action::FocusPaneLeft);
    assert_eq!(every_pane(&router), [right]);
    assert_eq!(in_focus(&router), right);
    assert_eq!(desk.sent(), [lost(right), gained(right)]);
}
