use std::rc::Rc;
use std::time::Instant;

use flux_config::Config;
use flux_engine::Router;
use flux_keys::{Action, Keymap};
use flux_math::Size;
use flux_mux::{Mux, PaneId};
use flux_notices::SHOWN_FOR;
use flux_testlog::{at, logged};
use flux_testscene::HalfItsSize;
use log::Level;

use crate::drive::{Drive as _, WINDOW, any_moment, every_pane, handed, noting, said, start_with};
use crate::fakes::{NotingShells, ShellsRecord};
use crate::terminals::{line, lines};

// What the system says once no PTY is left.
const NO_PTY: &str = "no PTY is left";
const NOT_STARTED: &str = "no shell could be started: no PTY is left";

fn running() -> (Router, Rc<ShellsRecord>) {
    noting(WINDOW, Config::default().sidebar, &HalfItsSize)
}

fn with_no_shell_from_the_start() -> (Router, Rc<ShellsRecord>) {
    let (shells, record) = NotingShells::new();
    record.fail(NO_PTY);
    let sidebar = Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
    (Router::new(start, any_moment()), record)
}

fn tabs(router: &Router) -> usize {
    router.tabs().tabs().len()
}

fn panes_of(mux: &Mux) -> Vec<PaneId> {
    mux.tabs()
        .iter()
        .flat_map(flux_mux::Tab::pane_ids)
        .collect()
}

#[test]
fn a_split_whose_shell_cannot_start_leaves_no_pane_and_says_why() {
    let (mut router, shells) = running();
    let before = every_pane(&router);
    shells.fail(NO_PTY);
    let ((), lines) = logged(|| router.act(Action::SplitRight));
    assert_eq!(every_pane(&router), before, "the pane is not kept");
    assert_eq!(
        router.tabs().current_tab().map(flux_mux::Tab::focus),
        Some(before[0]),
        "and the focus is back on the pane that was cut"
    );
    assert_eq!(shells.refused().len(), 1, "asked for once");
    assert_eq!(shells.alive(), before);
    assert!(said(&router).contains(&NOT_STARTED.to_owned()), "a notice");
    let closed = shells.refused()[0];
    assert_eq!(
        at(&lines, Level::Warn),
        [format!("{closed:?} is closed: {NOT_STARTED}")],
        "in the log once"
    );
    assert_eq!(at(&lines, Level::Error), Vec::<&str>::new());
    assert!(!router.quitting());
}

#[test]
fn a_new_tab_whose_shell_cannot_start_leaves_no_tab_and_says_why() {
    let (mut router, shells) = running();
    let before = every_pane(&router);
    shells.fail(NO_PTY);
    let ((), lines) = logged(|| router.act(Action::NewTab));
    assert_eq!(tabs(&router), 1, "the tab is not kept");
    assert_eq!(every_pane(&router), before);
    assert!(said(&router).contains(&NOT_STARTED.to_owned()), "a notice");
    let closed = shells.refused()[0];
    assert_eq!(
        at(&lines, Level::Warn),
        [format!("{closed:?} is closed: {NOT_STARTED}")]
    );
    assert!(!router.quitting());
}

fn focus(router: &Router) -> Option<PaneId> {
    router.tabs().current_tab().map(flux_mux::Tab::focus)
}

// A beside B, and A in focus. The pane a split of A opens lies
// between them: closed as any pane is, it would hand the focus to B,
// the pane after it.
#[test]
fn a_split_that_failed_leaves_the_focus_on_the_pane_that_was_cut() {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    router.act(Action::FocusPaneLeft);
    let panes = every_pane(&router);
    assert_eq!(focus(&router), Some(panes[0]), "A");
    shells.fail(NO_PTY);
    for split in [Action::SplitRight, Action::SplitDown] {
        router.act(split);
        assert_eq!(every_pane(&router), panes, "{split:?}");
        assert_eq!(focus(&router), Some(panes[0]), "{split:?}: still A");
    }
    assert_eq!(shells.refused().len(), 2);
}

// Three tabs, and the first in front. The new tab is the fourth:
// closed as any tab is, it would leave the third in front.
#[test]
fn a_new_tab_that_failed_leaves_the_tab_that_was_in_front_in_front() {
    let (mut router, shells) = running();
    router.act(Action::SplitRight);
    router.act(Action::FocusPaneLeft);
    router.act(Action::NewTab);
    router.act(Action::NewTab);
    router.act(Action::NextTab);
    let before = router.tabs().clone();
    assert_eq!((tabs(&router), before.current()), (3, 0));
    shells.fail(NO_PTY);
    router.act(Action::NewTab);
    assert_eq!(router.tabs().current(), 0, "the first, as before");
    assert_eq!(tabs(&router), 3);
    assert_eq!(
        focus(&router),
        before.current_tab().map(flux_mux::Tab::focus)
    );
    assert_eq!(every_pane(&router), panes_of(&before));
}

// The pane that was cut is told no size for a split that never came
// to be, half its room and then the whole again, and a tab is not
// told it is hidden and then shown for a tab that never was: a
// program is told a new size by a signal, and draws itself again.
#[test]
fn the_shells_that_run_are_told_nothing_of_a_pane_that_never_came_to_be() {
    let (mut router, shells) = running();
    let only = every_pane(&router)[0];
    let whole = shells.size_of(only);
    shells.fail(NO_PTY);
    for action in [Action::SplitRight, Action::SplitDown, Action::NewTab] {
        router.act(action);
        assert_eq!(shells.told(), [], "{action:?}: no size");
        assert_eq!(shells.shown(), [], "{action:?}: neither hidden nor shown");
    }
    assert_eq!(shells.size_of(only), whole);
    let card = lines(&router.drawn());
    assert_eq!(card.len(), 35, "it draws at its whole room: {card:?}");
}

#[test]
fn the_notice_of_a_shell_that_did_not_start_is_said_at_the_moment_of_the_action() {
    let (mut router, shells) = running();
    shells.fail(NO_PTY);
    let t0 = Instant::now();
    router.run(Action::SplitRight, handed(t0));
    assert_eq!(router.next_wake(t0), Some(t0 + SHOWN_FOR));
}

// Flux never closes without saying why: the pane stays, and the
// reason is in it where its shell would be, a line a cause.
#[test]
fn the_only_pane_of_the_only_tab_stays_open_and_shows_why_it_has_no_shell() {
    let ((router, shells), logged) = logged(with_no_shell_from_the_start);
    let panes = every_pane(&router);
    assert_eq!((tabs(&router), panes.len()), (1, 1));
    assert!(!router.quitting());
    assert_eq!(
        lines(&router.drawn()),
        [line(0, "no shell could be started"), line(1, NO_PTY)]
    );
    assert_eq!(shells.refused(), panes, "asked for once");
    assert_eq!(shells.alive(), [], "and it has no shell");
    assert_eq!(
        at(&logged, Level::Warn),
        [format!(
            "{:?} stays open to say why it has no shell: {NOT_STARTED}",
            panes[0]
        )],
        "in the log once"
    );
    assert!(
        !said(&router).contains(&NOT_STARTED.to_owned()),
        "no notice"
    );
}

// 96 columns hold each line whole; in a window whose main area is
// 16 columns wide each goes on to the next row.
#[test]
fn a_pane_that_shows_why_lays_the_reason_out_again_at_a_new_size() {
    let (mut router, _shells) = with_no_shell_from_the_start();
    router.resize(Size::new(360.0, 600.0), any_moment());
    assert_eq!(
        lines(&router.drawn()),
        [
            line(0, "no shell could b"),
            line(1, "e started"),
            line(2, NO_PTY)
        ]
    );
}

#[test]
fn a_pane_that_shows_why_is_closed_as_any_pane_is() {
    let (mut router, shells) = with_no_shell_from_the_start();
    shells.start_again();
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    assert_eq!(panes.len(), 2, "a shell starts now");
    assert_eq!(shells.alive(), [panes[1]]);
    assert_eq!(shells.refused(), [panes[0]], "the first is not tried again");
    router.act(Action::FocusPaneLeft);
    router.act(Action::ClosePane);
    assert_eq!(every_pane(&router), [panes[1]]);
    assert!(!router.quitting());

    let (mut alone, _shells) = with_no_shell_from_the_start();
    alone.act(Action::ClosePane);
    assert!(alone.quitting(), "the last pane of the last tab");
}

// Each pane that cannot be filled is closed, or is the one that
// stays, so keeping the panes ends however often a shell is asked
// for: once for each pane opened, and never again for the same one.
#[test]
fn a_maker_that_never_starts_a_shell_is_asked_once_for_each_pane_and_no_more() {
    let (mut router, shells) = with_no_shell_from_the_start();
    let actions = [
        Action::NewTab,
        Action::SplitRight,
        Action::SplitDown,
        Action::NewTab,
        Action::ToggleSidebar,
        Action::NextTab,
        Action::SplitRight,
    ];
    for action in actions {
        router.act(action);
        assert_eq!(
            (tabs(&router), every_pane(&router).len()),
            (1, 1),
            "{action:?}"
        );
        assert!(!router.quitting(), "{action:?}");
    }
    router.resize(Size::new(800.0, 500.0), any_moment());
    let refused = shells.refused();
    assert_eq!(
        refused.len(),
        6,
        "the first pane and five more: {refused:?}"
    );
    let mut once = refused.clone();
    once.sort_by_key(|pane| format!("{pane:?}"));
    once.dedup();
    assert_eq!(once.len(), refused.len(), "none twice");
}

// Two tabs, the first in front, each pane with a shell; then a
// third whose shell cannot start.
#[test]
fn the_shells_that_run_are_untouched_by_one_that_could_not_start() {
    let (mut router, shells) = running();
    router.act(Action::NewTab);
    router.act(Action::PrevTab);
    let before = every_pane(&router);
    let made = shells.made();
    shells.fail(NO_PTY);
    router.act(Action::NewTab);
    assert_eq!(every_pane(&router), before);
    assert_eq!(shells.made(), made, "none made");
    assert_eq!(shells.dropped(), [], "none dropped");
    assert_eq!(shells.alive(), before);
}
