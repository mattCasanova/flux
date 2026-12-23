use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use flux_config::Config;
use flux_engine::{EngineShell, MakeShell, News, NoShell, ShellStart, State};
use flux_keys::{Action, Keymap};
use flux_math::{GridSize, Size};
use flux_mux::PaneId;
use flux_paneframe::Latest;
use flux_terminal::Terminal;
use flux_testlog::{at, logged, logged_by};
use flux_testscene::HalfItsSize;
use log::Level;

use crate::drive::{Drive as _, WINDOW, any_moment, every_pane, noting, start_with};
use crate::terminals::{line, lines};

// Terminals with no thread and no lock that a test goes on feeding
// once the state holds them, as a shell's own thread would: what is
// fed is on the terminal's screen, and the state knows nothing of it
// until it takes a frame. Each take is noted.
#[derive(Debug, Default)]
struct Desk {
    terminals: RefCell<HashMap<PaneId, Rc<RefCell<Terminal>>>>,
    takes: RefCell<Vec<PaneId>>,
}

impl Desk {
    fn terminal(&self, pane: PaneId) -> Rc<RefCell<Terminal>> {
        Rc::clone(&self.terminals.borrow()[&pane])
    }

    fn feed(&self, pane: PaneId, written: &[u8]) {
        // No program is there to be answered.
        let _answers = self.terminal(pane).borrow_mut().feed(written);
    }

    fn end(&self, pane: PaneId) {
        self.terminal(pane).borrow_mut().end();
    }

    // The panes a frame was taken of since the last look.
    fn takes(&self) -> Vec<PaneId> {
        self.takes.take()
    }
}

#[derive(Debug)]
struct OnTheDesk {
    pane: PaneId,
    terminal: Rc<RefCell<Terminal>>,
    desk: Rc<Desk>,
}

impl EngineShell for OnTheDesk {
    fn resize(&mut self, size: GridSize) {
        self.terminal.borrow_mut().resize(size);
    }

    fn show(&mut self, _shown: bool) {}

    fn latest(&mut self) -> Latest {
        self.desk.takes.borrow_mut().push(self.pane);
        self.terminal.borrow_mut().latest()
    }
}

#[derive(Debug)]
struct DeskShells(Rc<Desk>);

impl MakeShell for DeskShells {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let terminal = Rc::new(RefCell::new(Terminal::new(start.size)));
        self.0
            .terminals
            .borrow_mut()
            .insert(start.pane, Rc::clone(&terminal));
        Ok(Box::new(OnTheDesk {
            pane: start.pane,
            terminal,
            desk: Rc::clone(&self.0),
        }))
    }
}

// A state whose one pane's first frame is taken, with nothing on it.
fn on_a_desk() -> (State, Rc<Desk>) {
    let desk = Rc::new(Desk::default());
    let sidebar = Config::default().sidebar;
    let shells = Box::new(DeskShells(Rc::clone(&desk)));
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, shells);
    let state = State::new(start, any_moment());
    let _the_first = desk.takes();
    (state, desk)
}

fn told(state: &mut State, pane: PaneId) -> bool {
    state.hear(News::Shell(pane), any_moment())
}

#[test]
fn news_of_a_pane_takes_what_its_shell_has_and_the_pane_draws_it() {
    let (mut state, desk) = on_a_desk();
    let pane = every_pane(&state)[0];
    desk.feed(pane, b"$ ls\r\nsrc");
    assert_eq!(lines(&state.drawn()), [], "nothing is taken unasked");
    assert_eq!(desk.takes(), []);

    assert!(told(&mut state, pane), "what is drawn changed");
    assert_eq!(desk.takes(), [pane], "one take");
    assert_eq!(lines(&state.drawn()), [line(0, "$ ls"), line(1, "src")]);
}

// A wake is always answered by a take: one wake too many is a take
// that finds nothing.
#[test]
fn news_of_a_pane_with_nothing_new_is_a_take_that_changes_nothing_drawn() {
    let (mut state, desk) = on_a_desk();
    let pane = every_pane(&state)[0];
    desk.feed(pane, b"kept");
    assert!(told(&mut state, pane));
    let _the_first = desk.takes();
    assert!(!told(&mut state, pane), "nothing new to draw");
    assert_eq!(desk.takes(), [pane], "taken all the same");
    assert_eq!(lines(&state.drawn()), [line(0, "kept")]);
}

// The frame taken while the pane is behind is kept: when its tab
// comes back in front the shell has nothing new to give, and what
// is drawn is that frame.
#[test]
fn news_of_a_pane_behind_is_taken_all_the_same_and_is_drawn_when_its_tab_comes_in_front() {
    let (mut state, desk) = on_a_desk();
    let behind = every_pane(&state)[0];
    state.act(Action::NewTab);
    let _the_new_tabs = desk.takes();
    desk.feed(behind, b"while behind");

    assert!(!told(&mut state, behind), "nothing on screen changed");
    assert_eq!(desk.takes(), [behind], "taken, shown or not");
    assert_eq!(lines(&state.drawn()), [], "the tab in front is empty");

    state.act(Action::PrevTab);
    assert_eq!(lines(&state.drawn()), [line(0, "while behind")]);
}

#[test]
fn news_of_a_pane_that_is_gone_is_nothing() {
    let (mut state, desk) = on_a_desk();
    state.act(Action::SplitRight);
    let gone = every_pane(&state)[1];
    desk.feed(gone, b"too late");
    state.act(Action::ClosePane);
    let _so_far = desk.takes();
    let tabs = state.tabs().clone();

    let (changed, said) = logged(|| told(&mut state, gone));
    assert!(!changed);
    assert_eq!(desk.takes(), [], "nothing is taken");
    assert_eq!(state.tabs(), &tabs);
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
    let (mut state, desk) = on_a_desk();
    let behind = every_pane(&state)[0];
    state.act(Action::NewTab);
    let in_front = every_pane(&state)[1];
    desk.feed(behind, b"printed unseen");
    let _the_new_tabs = desk.takes();

    state.act(Action::PrevTab);
    assert_eq!(desk.takes(), [behind], "the pane that came on screen");
    assert_eq!(lines(&state.drawn()), [line(0, "printed unseen")]);

    state.act(Action::ToggleSidebar);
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
    let (mut state, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let first = every_pane(&state)[0];
    assert_eq!(shells.shown(), [], "at the start");

    state.act(Action::NewTab);
    assert_eq!(shells.shown(), [(first, false)], "its tab went behind");
    for unmoved in [
        Action::SplitRight,
        Action::ToggleSidebar,
        Action::FocusPaneLeft,
        Action::SplitDown,
    ] {
        state.act(unmoved);
        assert_eq!(shells.shown(), [], "{unmoved:?}");
    }
    state.resize(Size::new(900.0, 500.0), any_moment());
    assert_eq!(shells.shown(), [], "a resize");
    let panes = every_pane(&state);
    assert_eq!(panes.len(), 4, "one behind and three in front");

    state.act(Action::PrevTab);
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
    state.act(Action::PrevTab);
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
    let (mut state, desk) = on_a_desk();
    let pane = every_pane(&state)[0];
    desk.feed(pane, b"$ exit");
    desk.end(pane);

    let (changed, said) = logged(|| told(&mut state, pane));
    assert!(changed, "its last frame is new");
    assert_eq!(
        at(&said, Level::Info),
        [format!("the shell of {pane:?} has ended")]
    );
    assert_eq!(lines(&state.drawn()), [line(0, "$ exit")]);

    let ((), again) = logged(|| {
        let _nothing_new = told(&mut state, pane);
        state.resize(Size::new(900.0, 500.0), any_moment());
        state.act(Action::ToggleSidebar);
    });
    assert_eq!(at(&again, Level::Info), Vec::<&str>::new(), "said once");
    assert_eq!(
        lines(&state.drawn()),
        [line(0, "$ exit")],
        "the frame stays"
    );
    assert_eq!(every_pane(&state), [pane], "and so does the pane");
    assert!(!state.quitting());
}

// The terminal's library says a title at trace, under its own name:
// the screen's tests hold it to that, and the log writes nothing of
// the library's below a warning. Every other line is Flux's own.
#[test]
fn no_line_the_engine_logs_holds_what_a_shell_printed() {
    let (mut state, desk) = on_a_desk();
    let pane = every_pane(&state)[0];
    let ((), said) = logged_by(|| {
        desk.feed(
            pane,
            b"PRINTEDSECRET\x1b]0;TITLESECRET\x07\x1b]7;file:///SECRET\x07",
        );
        let _drawn = told(&mut state, pane);
        state.resize(Size::new(900.0, 500.0), any_moment());
        state.act(Action::NewTab);
        desk.feed(pane, b"MORESECRET");
        let _behind = told(&mut state, pane);
        state.act(Action::PrevTab);
        desk.end(pane);
        let _ended = told(&mut state, pane);
        let _list = state.drawn();
        state.act(Action::ClosePane);
    });
    assert!(said.len() > 5, "the engine logged what it did: {said:?}");
    for line in said {
        let the_librarys =
            line.target.starts_with("alacritty_terminal") || line.target.starts_with("vte");
        assert!(the_librarys || !line.text.contains("SECRET"), "{line:?}");
    }
}
