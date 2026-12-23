use std::rc::Rc;

use flux_config::Config;
use flux_engine::Router;
use flux_input::Input;
use flux_keys::{Action, Keymap};
use flux_math::Size;
use flux_mux::{PaneId, Tab, TabId};
use flux_testlog::{at, logged};
use flux_testscene::{HalfItsSize, typed};
use log::Level;

use crate::drive::{
    Drive as _, WINDOW, any_moment, cells, every_pane, ids, noting, on_a_desk, start_with, told,
};
use crate::fakes::{NotingShells, ShellsRecord};
use crate::terminals::{line, lines};

// The main area of the default window holds 96 columns and 35 rows;
// each of two panes side by side, 47 columns.
fn running() -> (Router, Rc<ShellsRecord>) {
    noting(WINDOW, Config::default().sidebar, &HalfItsSize)
}

// A beside B over C, with C in focus.
fn three_panes() -> (Router, Rc<ShellsRecord>, [PaneId; 3]) {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    router.act(Action::SplitDown);
    let panes = every_pane(&router);
    let panes = [panes[0], panes[1], panes[2]];
    assert_eq!(focus(&router), Some(panes[2]));
    let _the_splits = shells.told();
    let _none_yet = shells.shown();
    (router, shells, panes)
}

fn focus(router: &Router) -> Option<PaneId> {
    router.tabs().current_tab().map(Tab::focus)
}

fn in_front(router: &Router) -> Option<TabId> {
    router.tabs().current_tab().map(Tab::id)
}

// No pill is drawn, in a warning's color or in a piece of
// information's.
fn no_notice(router: &Router) -> bool {
    let ui = &router.theme().ui;
    !router
        .drawn()
        .rects()
        .any(|(_, color)| color == ui.notice_bg || color == ui.popup_selected_bg)
}

// A shell's end as it usually comes: the shell ends, and its wake
// brings news of its pane. True when what is drawn changed.
fn ends(router: &mut Router, shells: &ShellsRecord, pane: PaneId) -> bool {
    shells.end(pane);
    told(router, pane)
}

#[test]
fn a_pane_whose_shell_ends_is_closed_and_no_other_and_nothing_is_said_on_screen() {
    let (mut router, shells, [a, b, c]) = three_panes();
    let (changed, said) = logged(|| ends(&mut router, &shells, b));
    assert!(changed, "what is drawn changed");
    assert_eq!(every_pane(&router), [a, c]);
    assert_eq!(shells.dropped(), [b], "its shell is dropped with it");
    assert_eq!(shells.alive(), [a, c]);
    assert!(no_notice(&router), "whoever typed `exit` needs no telling");
    assert!(!router.quitting());
    assert_eq!(
        at(&said, Level::Info),
        [format!("the shell of {b:?} has ended")],
        "in the log once, by the pane's id"
    );
    assert_eq!(at(&said, Level::Warn), Vec::<&str>::new());
    assert_eq!(at(&said, Level::Error), Vec::<&str>::new());
}

#[test]
fn the_focus_stays_where_it_was_when_another_panes_shell_ends() {
    let (mut router, shells, [a, b, c]) = three_panes();
    assert!(ends(&mut router, &shells, a));
    assert_eq!(focus(&router), Some(c));
    assert!(ends(&mut router, &shells, b));
    assert_eq!(focus(&router), Some(c));
    assert_eq!(every_pane(&router), [c]);
}

// The mux's rule: to the pane after it, else the one before.
#[test]
fn the_focus_moves_by_the_muxs_rule_when_the_shell_of_the_pane_in_focus_ends() {
    let (mut router, shells, [a, b, c]) = three_panes();
    router.act(Action::FocusPaneUp);
    assert_eq!(focus(&router), Some(b));
    assert!(ends(&mut router, &shells, b));
    assert_eq!(focus(&router), Some(c), "the pane after it");
    assert!(ends(&mut router, &shells, c));
    assert_eq!(focus(&router), Some(a), "none after it: the one before");
}

#[test]
fn a_tabs_only_pane_takes_its_tab_with_it_when_its_shell_ends() {
    let (mut router, shells) = running();
    router.act(Action::NewTab);
    let tabs = ids(&router);
    let panes = every_pane(&router);
    let _the_new_tabs = shells.shown();
    assert!(ends(&mut router, &shells, panes[1]));
    assert_eq!(ids(&router), [tabs[0]], "the tab in front went");
    assert_eq!(every_pane(&router), [panes[0]]);
    assert_eq!(shells.shown(), [(panes[0], true)], "the other is on screen");
    assert_eq!(shells.dropped(), [panes[1]]);
    assert!(!router.quitting());
}

// A pane behind is told no size: its tab is laid out when it next
// comes in front.
#[test]
fn a_pane_of_a_tab_behind_is_closed_without_its_tab_coming_in_front() {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    router.act(Action::NewTab);
    let tabs = ids(&router);
    let panes = every_pane(&router);
    let _so_far = (shells.told(), shells.shown());

    assert!(ends(&mut router, &shells, panes[0]));
    assert_eq!(every_pane(&router), [panes[1], panes[2]]);
    assert_eq!(ids(&router), tabs, "its tab has a pane yet, and stays");
    assert_eq!(in_front(&router), Some(tabs[1]), "the tab in front stays");
    assert_eq!(shells.told(), [], "a pane behind is told no size");
    assert_eq!(shells.shown(), [], "and nothing came on screen");

    router.act(Action::PrevTab);
    assert_eq!(shells.size_of(panes[1]), Some(cells(96, 35)), "all of it");
}

#[test]
fn the_only_pane_of_a_tab_behind_takes_that_tab_and_the_tab_in_front_stays() {
    let (mut router, shells) = running();
    router.act(Action::NewTab);
    router.act(Action::NewTab);
    let tabs = ids(&router);
    let panes = every_pane(&router);
    let _so_far = shells.shown();
    assert!(ends(&mut router, &shells, panes[0]), "a row has gone");
    assert_eq!(ids(&router), [tabs[1], tabs[2]]);
    assert_eq!(in_front(&router), Some(tabs[2]));
    assert_eq!(shells.shown(), [], "nothing came on screen or left it");
    assert_eq!(shells.dropped(), [panes[0]]);
}

#[test]
fn the_last_pane_of_the_last_tab_ending_is_a_way_out_of_flux() {
    let (mut router, shells) = running();
    let pane = every_pane(&router)[0];
    let (_changed, said) = logged(|| ends(&mut router, &shells, pane));
    assert!(router.quitting());
    assert_eq!(every_pane(&router), []);
    assert_eq!(shells.dropped(), [pane]);
    assert_eq!(
        at(&said, Level::Info),
        [
            format!("the shell of {pane:?} has ended"),
            "quitting".to_owned()
        ],
        "by the way out every other closing takes"
    );
}

// The news is still on its way: the end is found by the take that
// follows the new size, and the pane left is told all of the room
// in that same change.
#[test]
fn an_end_found_at_the_take_after_a_new_size_closes_the_pane() {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    shells.end(panes[1]);
    assert_eq!(every_pane(&router), panes, "nobody has asked it yet");
    router.resize(Size::new(900.0, 500.0), any_moment());
    assert_eq!(every_pane(&router), [panes[0]]);
    assert_eq!(shells.dropped(), [panes[1]]);
    assert_eq!(
        shells.size_of(panes[0]),
        Some(cells(83, 29)),
        "670 by 466 points, all the one pane's"
    );
}

#[test]
fn an_end_found_when_a_tab_comes_in_front_and_its_pane_is_shown_again_closes_the_pane() {
    let (mut router, shells) = running();
    router.act(Action::NewTab);
    let tabs = ids(&router);
    let panes = every_pane(&router);
    shells.end(panes[0]);
    router.act(Action::FocusPaneLeft);
    assert_eq!(every_pane(&router), panes, "a pane behind is asked nothing");
    let _the_new_tabs = shells.told();

    router.act(Action::PrevTab);
    assert_eq!(shells.told(), [], "its size is as it was: only shown again");
    assert_eq!(every_pane(&router), [panes[1]]);
    assert_eq!(ids(&router), [tabs[1]], "its tab went with it");
    assert!(shells.is_shown(panes[1]), "the tab left is on screen again");
    assert_eq!(shells.dropped(), [panes[0]]);
    assert!(!router.quitting());
}

// A shell whose start-up file says `exit`: it has ended before
// anyone looked.
#[test]
fn an_end_found_at_a_shells_first_take_closes_the_pane_it_was_made_for() {
    let (mut router, shells) = running();
    let before = every_pane(&router);
    shells.end_at_once(true);
    for open in [Action::SplitRight, Action::NewTab] {
        let tabs = ids(&router);
        let (changed, said) = logged(|| router.pick(open, any_moment()));
        assert!(changed, "{open:?}");
        assert_eq!(every_pane(&router), before, "{open:?}: the pane is gone");
        assert_eq!(ids(&router), tabs, "{open:?}");
        assert_eq!(focus(&router), Some(before[0]), "{open:?}");
        assert_eq!(at(&said, Level::Warn), Vec::<&str>::new(), "{open:?}");
        assert!(no_notice(&router), "{open:?}");
    }
    assert_eq!(shells.made().len(), 3, "each was started");
    assert_eq!(shells.dropped().len(), 2, "and dropped");
    assert_eq!(shells.told(), [], "the pane left was told of no half");
    assert_eq!(shells.shown(), [], "nor that it was behind");
    assert!(!router.quitting());
}

// A beside B, with A in focus.
fn a_beside_b() -> (Router, Rc<ShellsRecord>, [PaneId; 2]) {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    router.act(Action::FocusPaneLeft);
    let panes = every_pane(&router);
    let panes = [panes[0], panes[1]];
    assert_eq!(focus(&router), Some(panes[0]));
    (router, shells, panes)
}

// The pane a split of A opens lies between A and B, and its shell
// has ended by its first take. It is closed as a pane whose shell
// ends a moment later is (the test after this one): the focus goes
// on to B, the pane after it, and not back to A, where a pane whose
// shell could not start would leave it. The two ends are one race,
// and where the focus goes does not turn on who won it.
#[test]
fn a_split_whose_shell_ended_at_once_hands_the_focus_on_and_not_back_to_the_pane_that_was_cut() {
    let (mut router, shells, [a, b]) = a_beside_b();
    shells.end_at_once(true);
    router.act(Action::SplitRight);
    assert_eq!(every_pane(&router), [a, b], "the new pane is gone");
    assert_eq!(focus(&router), Some(b), "the pane after it");
}

#[test]
fn a_split_whose_shell_ends_a_moment_later_hands_the_focus_on_the_same_way() {
    let (mut router, shells, [a, b]) = a_beside_b();
    router.act(Action::SplitRight);
    let new = every_pane(&router)[1];
    assert_eq!(focus(&router), Some(new), "between A and B");
    assert!(ends(&mut router, &shells, new));
    assert_eq!(every_pane(&router), [a, b]);
    assert_eq!(focus(&router), Some(b));
}

// The pane comes on screen at another size than it had: its shell is
// asked what it has as it is shown, and again after the new size,
// and says both times that it has ended.
#[test]
fn an_end_is_said_once_though_its_shell_says_it_twice_in_the_change_that_found_it() {
    let (mut router, shells) = running();
    router.act(Action::NewTab);
    let panes = every_pane(&router);
    shells.end(panes[0]);
    router.act(Action::ToggleSidebar);
    let _the_tab_in_front = shells.told();
    let ((), said) = logged(|| router.act(Action::PrevTab));
    assert_eq!(
        shells.told().len(),
        1,
        "it was told a size, and asked again"
    );
    assert_eq!(
        at(&said, Level::Info),
        [format!("the shell of {:?} has ended", panes[0])]
    );
    assert_eq!(every_pane(&router), [panes[1]]);
}

// As in the old Flux: nothing is left, so nothing is kept open to
// say so.
#[test]
fn the_first_shell_ending_before_anyone_looked_is_a_way_out_from_the_start() {
    let (shells, record) = NotingShells::new();
    record.end_at_once(true);
    let sidebar = Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
    let router = Router::new(start, any_moment());
    assert!(router.quitting());
    assert_eq!(every_pane(&router), []);
    assert_eq!(record.dropped().len(), 1);
}

#[test]
fn the_panes_left_are_told_their_new_sizes_in_the_change_that_closed_the_pane() {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    assert_eq!(shells.size_of(panes[0]), Some(cells(47, 35)));
    let _the_split = shells.told();
    assert!(ends(&mut router, &shells, panes[1]));
    assert_eq!(shells.told(), [(panes[0], cells(96, 35))], "told once");
}

#[test]
fn two_shells_ending_in_one_change_both_close() {
    let (mut router, shells, [a, b, c]) = three_panes();
    shells.end(b);
    shells.end(c);
    router.resize(Size::new(900.0, 500.0), any_moment());
    assert_eq!(every_pane(&router), [a]);
    assert_eq!(focus(&router), Some(a));
    let mut dropped = shells.dropped();
    dropped.sort_by_key(|pane| [b, c].iter().position(|ended| ended == pane));
    assert_eq!(dropped, [b, c]);
    assert_eq!(shells.size_of(a), Some(cells(83, 29)));
    assert!(!router.quitting());
}

// Three tabs, the third in front. Its shell ends, and so has the
// second's, whose news is still on its way: closing the third brings
// the second in front, its pane is shown again and says so, and it
// is closed too, in the same change. The first is left in front.
#[test]
fn an_end_found_as_a_closed_panes_tab_gives_way_closes_that_pane_too() {
    let (mut router, shells) = running();
    router.act(Action::NewTab);
    router.act(Action::NewTab);
    let tabs = ids(&router);
    let panes = every_pane(&router);
    shells.end(panes[1]);
    assert!(ends(&mut router, &shells, panes[2]));
    assert_eq!(every_pane(&router), [panes[0]]);
    assert_eq!(ids(&router), [tabs[0]]);
    assert!(shells.is_shown(panes[0]), "and it is on screen");
    assert_eq!(shells.dropped(), [panes[2], panes[1]], "in that order");
    assert!(!router.quitting());

    shells.end(panes[0]);
    assert!(told(&mut router, panes[0]));
    assert!(router.quitting(), "the last of them");
}

#[test]
fn a_shell_that_ended_is_dropped_once_and_sent_nothing_after() {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    assert_eq!(focus(&router), Some(panes[1]));
    assert!(ends(&mut router, &shells, panes[1]));
    assert_eq!(shells.sent(), [], "its end sends nothing");

    let _nothing_drawn = router.given(Input::Key(typed("x")));
    assert_eq!(shells.sent(), [(panes[0], b"x".to_vec())], "the pane left");
    router.resize(Size::new(900.0, 500.0), any_moment());
    router.act(Action::SplitDown);
    assert_eq!(shells.dropped(), [panes[1]], "once");
}

// One more wake may come as the shell's threads end.
#[test]
fn news_of_a_pane_closed_for_its_shells_end_is_nothing_and_is_said_at_debug() {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    assert!(ends(&mut router, &shells, panes[1]));
    let tabs = router.tabs().clone();
    let (changed, said) = logged(|| told(&mut router, panes[1]));
    assert!(!changed);
    assert_eq!(router.tabs(), &tabs);
    assert_eq!(
        said,
        [(
            Level::Debug,
            format!("{:?} is gone: nothing of it is taken", panes[1])
        )]
    );
}

// A pane that shows why it has no shell has none to end. It is the
// only pane, and stays.
#[test]
fn the_only_pane_with_no_shell_has_none_to_end_and_stays() {
    let (shells, record) = NotingShells::new();
    record.fail("no PTY is left");
    let sidebar = Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
    let mut router = Router::new(start, any_moment());
    let pane = every_pane(&router)[0];
    record.end(pane);
    assert!(!told(&mut router, pane), "there is no shell to ask");
    router.resize(Size::new(900.0, 500.0), any_moment());
    assert_eq!(every_pane(&router), [pane]);
    assert!(!router.quitting());
}

// A terminal with no thread, ended as a shell's reader ends it: what
// it printed last is taken with its end, and the pane beside it
// draws on.
#[test]
fn a_real_terminals_end_closes_its_pane_and_the_pane_beside_it_draws_on() {
    let (mut router, desk) = on_a_desk();
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    desk.feed(panes[0], b"stays");
    assert!(told(&mut router, panes[0]));
    desk.feed(panes[1], b"$ exit");
    desk.end(panes[1]);

    let (changed, said) = logged(|| told(&mut router, panes[1]));
    assert!(changed);
    assert_eq!(
        at(&said, Level::Info),
        [format!("the shell of {:?} has ended", panes[1])]
    );
    assert_eq!(every_pane(&router), [panes[0]]);
    assert_eq!(lines(&router.drawn()), [line(0, "stays")]);

    desk.feed(panes[0], b" on");
    assert!(told(&mut router, panes[0]));
    assert_eq!(lines(&router.drawn()), [line(0, "stays on")]);
}
