use flux_config::Config;
use flux_keys::Action;
use flux_math::Size;
use flux_mux::PaneId;
use flux_testlog::{at, logged, logged_by};
use flux_testscene::HalfItsSize;
use log::Level;

use crate::drive::{Drive as _, WINDOW, any_moment, every_pane, noting, on_a_desk, told};
use crate::terminals::{line, lines};

#[test]
fn news_of_a_pane_takes_what_its_shell_has_and_the_pane_draws_it() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"$ ls\r\nsrc");
    assert_eq!(lines(&router.drawn()), [], "nothing is taken unasked");
    assert_eq!(desk.takes(), []);

    assert!(told(&mut router, pane), "what is drawn changed");
    assert_eq!(desk.takes(), [pane], "one take");
    assert_eq!(lines(&router.drawn()), [line(0, "$ ls"), line(1, "src")]);
}

// A wake is always answered by a take: one wake too many is a take
// that finds nothing.
#[test]
fn news_of_a_pane_with_nothing_new_is_a_take_that_changes_nothing_drawn() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"kept");
    assert!(told(&mut router, pane));
    let _the_first = desk.takes();
    assert!(!told(&mut router, pane), "nothing new to draw");
    assert_eq!(desk.takes(), [pane], "taken all the same");
    assert_eq!(lines(&router.drawn()), [line(0, "kept")]);
}

// The frame taken while the pane is behind is kept: when its tab
// comes back in front the shell has nothing new to give, and what
// is drawn is that frame.
#[test]
fn news_of_a_pane_behind_is_taken_all_the_same_and_is_drawn_when_its_tab_comes_in_front() {
    let (mut router, desk) = on_a_desk();
    let behind = every_pane(&router)[0];
    router.act(Action::NewTab);
    let _the_new_tabs = desk.takes();
    desk.feed(behind, b"while behind");

    assert!(!told(&mut router, behind), "nothing on screen changed");
    assert_eq!(desk.takes(), [behind], "taken, shown or not");
    assert_eq!(lines(&router.drawn()), [], "the tab in front is empty");

    router.act(Action::PrevTab);
    assert_eq!(lines(&router.drawn()), [line(0, "while behind")]);
}

#[test]
fn news_of_a_pane_that_is_gone_is_nothing() {
    let (mut router, desk) = on_a_desk();
    router.act(Action::SplitRight);
    let gone = every_pane(&router)[1];
    desk.feed(gone, b"too late");
    router.act(Action::ClosePane);
    let _so_far = desk.takes();
    let tabs = router.tabs().clone();

    let (changed, said) = logged(|| told(&mut router, gone));
    assert!(!changed);
    assert_eq!(desk.takes(), [], "nothing is taken");
    assert_eq!(router.tabs(), &tabs);
    assert_eq!(
        said,
        [(
            Level::Debug,
            format!("{gone:?} is gone: nothing of it is taken")
        )]
    );
}

// What a shell printed while its pane was behind woke nobody: it is
// taken when the pane is shown again, with no news of it.
#[test]
fn a_pane_shown_again_has_what_is_new_taken_at_once() {
    let (mut router, desk) = on_a_desk();
    let behind = every_pane(&router)[0];
    router.act(Action::NewTab);
    let in_front = every_pane(&router)[1];
    desk.feed(behind, b"printed unseen");
    let _the_new_tabs = desk.takes();

    router.act(Action::PrevTab);
    assert_eq!(desk.takes(), [behind], "the pane that came on screen");
    assert_eq!(lines(&router.drawn()), [line(0, "printed unseen")]);

    router.act(Action::ToggleSidebar);
    let taken = desk.takes();
    assert!(
        !taken.contains(&in_front),
        "one that is behind is not: {taken:?}"
    );
}

fn sorted(mut shown: Vec<(PaneId, bool)>) -> Vec<(PaneId, bool)> {
    shown.sort_by_key(|(pane, shown)| (format!("{pane:?}"), *shown));
    shown
}

// A shell is shown from its making, so a new pane in the tab in
// front is told nothing.
#[test]
fn a_shell_is_told_whether_its_pane_is_on_screen_when_its_tab_comes_or_goes_and_only_then() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let first = every_pane(&router)[0];
    assert_eq!(shells.shown(), [], "at the start");

    router.act(Action::NewTab);
    assert_eq!(shells.shown(), [(first, false)], "its tab went behind");
    for unmoved in [
        Action::SplitRight,
        Action::ToggleSidebar,
        Action::FocusPaneLeft,
        Action::SplitDown,
    ] {
        router.act(unmoved);
        assert_eq!(shells.shown(), [], "{unmoved:?}");
    }
    router.resize(Size::new(900.0, 500.0), any_moment());
    assert_eq!(shells.shown(), [], "a resize");
    let panes = every_pane(&router);
    assert_eq!(panes.len(), 4, "one behind and three in front");

    router.act(Action::PrevTab);
    assert_eq!(
        sorted(shells.shown()),
        sorted(vec![
            (first, true),
            (panes[1], false),
            (panes[2], false),
            (panes[3], false)
        ]),
        "each pane of both tabs, once"
    );
    router.act(Action::PrevTab);
    assert_eq!(
        sorted(shells.shown()),
        sorted(vec![
            (first, false),
            (panes[1], true),
            (panes[2], true),
            (panes[3], true)
        ])
    );
}

// The pane's closing on its shell's end is a later step.
#[test]
fn a_shell_that_has_ended_is_said_once_and_its_pane_keeps_its_last_frame() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"$ exit");
    desk.end(pane);

    let (changed, said) = logged(|| told(&mut router, pane));
    assert!(changed, "its last frame is new");
    assert_eq!(
        at(&said, Level::Info),
        [format!("the shell of {pane:?} has ended")]
    );
    assert_eq!(lines(&router.drawn()), [line(0, "$ exit")]);

    let ((), again) = logged(|| {
        let _nothing_new = told(&mut router, pane);
        router.resize(Size::new(900.0, 500.0), any_moment());
        router.act(Action::ToggleSidebar);
    });
    assert_eq!(at(&again, Level::Info), Vec::<&str>::new(), "said once");
    assert_eq!(
        lines(&router.drawn()),
        [line(0, "$ exit")],
        "the frame stays"
    );
    assert_eq!(every_pane(&router), [pane], "and so does the pane");
    assert!(!router.quitting());
}

// The terminal's library says a title at trace, under its own name:
// the screen's tests hold it to that, and the log writes nothing of
// the library's below a warning. Every other line is Flux's own.
#[test]
fn no_line_the_engine_logs_holds_what_a_shell_printed() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    let ((), said) = logged_by(|| {
        desk.feed(
            pane,
            b"PRINTEDSECRET\x1b]0;TITLESECRET\x07\x1b]7;file:///SECRET\x07",
        );
        let _drawn = told(&mut router, pane);
        router.resize(Size::new(900.0, 500.0), any_moment());
        router.act(Action::NewTab);
        desk.feed(pane, b"MORESECRET");
        let _behind = told(&mut router, pane);
        router.act(Action::PrevTab);
        desk.end(pane);
        let _ended = told(&mut router, pane);
        let _list = router.drawn();
        router.act(Action::ClosePane);
    });
    assert!(said.len() > 5, "the engine logged what it did: {said:?}");
    for line in said {
        let the_librarys =
            line.target.starts_with("alacritty_terminal") || line.target.starts_with("vte");
        assert!(the_librarys || !line.text.contains("SECRET"), "{line:?}");
    }
}
